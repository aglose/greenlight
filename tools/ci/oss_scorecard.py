#!/usr/bin/env python3
"""Measure one pinned public Android module in an isolated JDK 21 runner."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from xml.etree import ElementTree

import scorecard

HERE = Path(__file__).resolve().parent
# Repository, commit, source archive SHA-256, module, variant.
PROJECTS = {
    "commons": ("FossifyOrg/Commons", "dc33ebc5ed3c2871b670098d40f93b1f9a20c32d",
                "1fa6a67d17c1a6f704144982d65f402a8593c5e0f5818e123131c094c22539e2", "commons", "debug"),
    "files": ("FossifyOrg/File-Manager", "80b4f729c806a988db91a154e4dd7707f848e6c0",
              "b2f51e95bc1203332ac24825c21e27491b7d055aab85a7472cfdf71fa6f14266", "app", "fossDebug"),
    "element": ("element-hq/element-x-android", "79b83b25962c3c209395c9f0e85010cdece2ff1b",
                "a0d84b8a7593bfe0b1ef4df12a27ca7e59956c03a68ee786c1bb2df23c46ccf9",
                "libraries/designsystem", "debug"),
}
KTLINT = "https://repo.maven.apache.org/maven2/com/pinterest/ktlint/ktlint-cli/1.8.0/ktlint-cli-1.8.0-all.jar"
KTLINT_SHA = "369ad2b789f95a011f807e1fcb690ccef80bd7cd014fd139e73ae82dcc0baeab"


def fetch(url, path, sha):
    subprocess.run(["curl", "-fsSL", "--retry", "3", url, "-o", path], check=True)
    if hashlib.sha256(path.read_bytes()).hexdigest() != sha:
        raise ValueError(f"SHA-256 mismatch for {url}")


def unpack(work, name):
    root = work / name
    root.mkdir()
    subprocess.run(["tar", "-xzf", work / "source.tgz", "--strip-components=1", "-C", root], check=True)
    return root


def generate(key, work, binary):
    repo, revision, sha, module, variant = PROJECTS[key]
    fetch(f"https://codeload.github.com/{repo}/tar.gz/{revision}", work / "source.tgz", sha)
    root = unpack(work, "source")
    source = root / module / "src/main"
    if not any(source.rglob("*.kt")):
        raise ValueError(f"no Kotlin source in {source}")
    # Both builds hide existing issues. Change only lint configuration in the temporary archive.
    if key in ("commons", "files"):
        build = root / module / "build.gradle.kts"
        text = build.read_text()
        for before, after in [('baseline = file("lint-baseline.xml")', ''),
                              ('abortOnError = true', 'abortOnError = false')]:
            if text.count(before) != 1:
                raise ValueError(f"unexpected lint config in {build}")
            text = text.replace(before, after)
        build.write_text(text)

    fetch(KTLINT, work / "ktlint.jar", KTLINT_SHA)
    detekt = subprocess.check_output([HERE.parent / "rulesrc/fetch.sh", "2.0.0-alpha.7"], text=True).strip()
    # Keep the source-only tools on the original tree, including parent
    # .editorconfig files. Gradle can create or change sources as it runs.
    pristine = unpack(work, "pristine")
    with ThreadPoolExecutor(max_workers=1) as pool:
        reports = pool.submit(source_reports, pristine / module / "src/main", work, detekt)
        android_report(root, module, variant, work, binary)
        reports.result()
    return root


def source_reports(source, work, detekt):
    java = ["java", "-XX:ActiveProcessorCount=3", "-Xmx1500m", "-jar"]
    subprocess.run([*java, detekt, "--input", source, "--excludes", "**/build/**,**/*.kts", "--all-rules",
                    "--base-path", source, "--report", f"checkstyle:{work}/detekt.xml",
                    "--fail-on-severity", "Never", "--parallel"], cwd=source, check=True, stdout=subprocess.DEVNULL)
    ktlint = subprocess.run([*java, work / "ktlint.jar", "--relative",
                             f"--reporter=checkstyle,output={work}/ktlint.xml", "**/*.kt"], cwd=source)
    if ktlint.returncode not in (0, 1):
        ktlint.check_returncode()
    for tool in ("ktlint", "detekt"):
        report = ElementTree.parse(work / f"{tool}.xml").getroot()
        if report.tag != "checkstyle" or (not report.findall(".//error") and
                                          (tool != "ktlint" or ktlint.returncode != 0)):
            raise ValueError(f"{tool} did not produce a valid report")


def android_report(root, module, variant, work, binary):
    init = work / "init.gradle"
    init.write_bytes(subprocess.check_output([binary, "model", "--print-init-script"]))
    path = ":" + module.replace("/", ":")
    task = "lint" + variant[0].upper() + variant[1:]
    subprocess.run([os.environ.get("GRADLE", "gradle"), "--max-workers=3", "-Dorg.gradle.jvmargs=-Xmx2900m",
                    "-Dorg.gradle.unsafe.isolated-projects=false", "--no-configuration-cache",
                    f"{path}:{task}", f"{path}:greenlightModel", "-I", init,
                    "-Dgreenlight.piggyback=false", f"-Dgreenlight.only={path}",
                    f"-Dgreenlight.variants={variant}", "-Dgreenlight.noTests=true",
                    f"-Dgreenlight.outDir={work}/model", "--console=plain"], cwd=root, check=True)
    subprocess.run([binary, "model", "--ingest", work / "model"], cwd=root, check=True)


def evaluate(key, binary, root, work):
    repo, revision, _, module, variant = PROJECTS[key]
    model = (root / ".greenlight/model").read_text().splitlines()
    if not any(line.startswith(f"classpath\t{variant}CompileClasspath\t") for line in model):
        raise ValueError(f"{repo}: no compile classpath for {variant}")
    lint = root / module / f"build/reports/lint-results-{variant}.xml"
    report = ElementTree.parse(lint).getroot()
    if not report.findall("issue") or any(i.get("id") in ("LintError", "LintBaseline") for i in report):
        raise ValueError(f"{repo}: empty, failed or baseline-filtered lint report")
    rows = []
    for tool in scorecard.TOOLS:
        cmd = [binary, "parity", "--json"]
        if tool == "lint":
            cmd += [root / module, "--root", root, "--require-model", "--lint-report", lint]
        else:
            source = work / "pristine" / module / "src/main"
            cmd += [source, "--root", source, f"--{tool}-report", work / f"{tool}.xml"]
            if tool == "detekt":
                cmd += ["--all-rules", "--detekt-type-resolution", "off"]
        result = scorecard.measure(repo, tool, cmd)
        if not result["matched"] + result["missed"] and (tool != "ktlint" or
                ElementTree.parse(work / "ktlint.xml").findall(".//error")):
            raise ValueError(f"{repo}: no upstream findings compared for {tool}")
        rows.append(result)
    return dict(repo=repo, commit=revision, module=module, variant=variant, lint=report.get("by"),
                binary=subprocess.check_output([binary, "--version"], text=True).strip(), rows=rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", choices=PROJECTS)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    binary = args.bin.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp).resolve()
        root = generate(args.project, work, binary)
        data = evaluate(args.project, binary, root, work)
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / f"{args.project}.json").write_text(json.dumps(data, indent=2) + "\n")
    lines = [f"### {data['repo']} @ {data['commit']} ({data['module']}, {data['variant']})",
             data["binary"], "", scorecard.HEADER, *map(scorecard.markdown, data["rows"])]
    (args.out / f"{args.project}.md").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
