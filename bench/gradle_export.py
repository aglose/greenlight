#!/usr/bin/env python3
"""bench/gradle_export.py: real Gradle export benchmark and verification harness for issue #253.

Generates a self-contained, offline multi-module Gradle build alongside `bench/synth` featuring:
  - convention plugins in `includeBuild("build-logic")`
  - shared external and transitive dependencies in a local Maven repository (`local-repo/`)
  - main and test classpaths (unit tests + android tests)
  - multiple Android variants (`freeDebug`, `freeRelease`, `paidDebug`, `paidRelease`) with
    variant compile/runtime classpaths, `lintChecks`/`lintPublish`, `bootClasspath`, `sourceSets`,
    and lazy variant `Detekt` tasks
  - Kotlin sources so `greenlight check --require-model` runs typed checks on the exported model

Compares BASE and HEAD in alternating paired rounds across:
  1. `cold-export`    : fresh `.gradle` / `--no-daemon` / `--no-build-cache` export (`--build-type debug`) + check
  2. `warm-export`    : warm Gradle daemon + configuration-cache export (`--build-type debug`) + check
  3. `cc-fallback`    : build with a CC-incompatible plugin exercising automatic `--no-configuration-cache` fallback
  4. `only-stale`     : real dependency edit on one module, followed by `model --only-stale --build-type debug` + check

Reports median and p95 export time and export-and-check time, including failures and retries.
Verifies normalized model records, ordered classpaths, unresolved inputs, and exact diagnostics
against a fresh complete export — including a changed transitive dependency and a removed module.
An incomplete model never counts as a faster successful run.

Python 3 standard library only.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent


def pct(values, p):
    v = sorted(values)
    if not v:
        return 0.0
    pos = p * (len(v) - 1)
    i = int(pos)
    return v[i] + (pos - i) * (v[min(i + 1, len(v) - 1)] - v[i])


def write(root: Path, rel: str, text: str):
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding="utf-8")


def write_tiny_jar(path: Path, marker_class: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_STORED) as zf:
        zf.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\n")
        zf.writestr(f"META-INF/{marker_class}.txt", marker_class)


def publish_maven_artifact(repo: Path, group: str, artifact: str, version: str, jar_src: Path | None = None, deps=()):
    gdir = repo.joinpath(*group.split("."), artifact, version)
    gdir.mkdir(parents=True, exist_ok=True)
    jar_dst = gdir / f"{artifact}-{version}.jar"
    if jar_src is not None and jar_src.is_file():
        shutil.copyfile(jar_src, jar_dst)
    else:
        write_tiny_jar(jar_dst, f"{group}_{artifact}_{version}")
    dep_xml = []
    for dg, da, dv in deps:
        dep_xml.append(
            f"    <dependency><groupId>{dg}</groupId><artifactId>{da}</artifactId><version>{dv}</version><scope>compile</scope></dependency>"
        )
    deps_block = f"  <dependencies>\n" + "\n".join(dep_xml) + "\n  </dependencies>\n" if dep_xml else ""
    pom = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<project xmlns="http://maven.apache.org/POM/4.0.0">\n'
        "  <modelVersion>4.0.0</modelVersion>\n"
        f"  <groupId>{group}</groupId>\n"
        f"  <artifactId>{artifact}</artifactId>\n"
        f"  <version>{version}</version>\n"
        f"{deps_block}"
        "</project>\n"
    )
    (gdir / f"{artifact}-{version}.pom").write_text(pom, encoding="utf-8")


def build_local_repo(repo: Path, libs_dir: Path):
    """Create a deterministic offline Maven repository using real CI jars + synthetic transitive chains."""
    stdlib = next(libs_dir.glob("kotlin-stdlib-*.jar"), None)
    coro = next(libs_dir.glob("kotlinx-coroutines-core-jvm-*.jar"), None)
    ann = next(libs_dir.glob("annotation-jvm-*.jar"), None)
    coll = next(libs_dir.glob("collection-jvm-*.jar"), None)

    publish_maven_artifact(repo, "org.jetbrains.kotlin", "kotlin-stdlib", "2.4.21", stdlib)
    publish_maven_artifact(repo, "org.jetbrains.kotlinx", "kotlinx-coroutines-core-jvm", "1.9.0", coro,
                           deps=[("org.jetbrains.kotlin", "kotlin-stdlib", "2.4.21")])
    publish_maven_artifact(repo, "androidx.annotation", "annotation-jvm", "1.9.1", ann)
    publish_maven_artifact(repo, "androidx.collection", "collection-jvm", "1.6.0", coll,
                           deps=[("androidx.annotation", "annotation-jvm", "1.9.1")])
    # Transitive dependency chain + test library + v1.1 for real dependency edits
    publish_maven_artifact(repo, "com.bench", "shared-leaf", "1.0.0")
    publish_maven_artifact(repo, "com.bench", "shared-leaf", "1.1.0")
    publish_maven_artifact(repo, "com.bench", "shared-mid", "1.0.0",
                           deps=[("com.bench", "shared-leaf", "1.0.0"), ("androidx.collection", "collection-jvm", "1.6.0")])
    publish_maven_artifact(repo, "com.bench", "shared-mid", "1.1.0",
                           deps=[("com.bench", "shared-leaf", "1.1.0"), ("androidx.collection", "collection-jvm", "1.6.0")])
    publish_maven_artifact(repo, "com.bench", "shared-extra", "1.0.0")
    publish_maven_artifact(repo, "com.bench", "test-kit", "1.0.0",
                           deps=[("org.jetbrains.kotlin", "kotlin-stdlib", "2.4.21")])


def generate_gradle_project(root: Path, libs_dir: Path, android_jar: Path, num_features: int = 8, cc_broken: bool = False):
    """Generate a realistic multi-module Android-shaped Gradle project with convention plugins and 4 variants."""
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True)
    repo = root / "local-repo"
    build_local_repo(repo, libs_dir)

    # build-logic convention plugins (offline java-gradle-plugin build)
    write(root, "build-logic/settings.gradle.kts", 'rootProject.name = "build-logic"\n')
    write(
        root,
        "build-logic/build.gradle.kts",
        """plugins {
    `java-gradle-plugin`
}
gradlePlugin {
    plugins {
        create("androidVariant") {
            id = "bench.android.module"
            implementationClass = "BenchAndroidModulePlugin"
        }
        create("jvmModule") {
            id = "bench.jvm.module"
            implementationClass = "BenchJvmModulePlugin"
        }
    }
}
""",
    )
    android_jar_escaped = str(android_jar).replace("\\", "\\\\")
    cc_break_snippet = (
        """
        // Intentionally break Gradle configuration cache before task execution (typical legacy plugin pattern)
        if (p == p.getRootProject().getSubprojects().iterator().next()) {
            p.getGradle().buildFinished(r -> {});
        }
"""
        if cc_broken
        else ""
    )
    write(
        root,
        "build-logic/src/main/java/BenchAndroidModulePlugin.java",
        f"""import java.io.File;
import java.util.*;
import org.gradle.api.*;
import org.gradle.api.artifacts.Configuration;
import org.gradle.api.attributes.Usage;

public class BenchAndroidModulePlugin implements Plugin<Project> {{
    public static class BenchDetektTask extends DefaultTask {{
        private List<File> config = new ArrayList<>();
        private List<String> excludes = new ArrayList<>();
        public List<File> getConfig() {{ return config; }}
        public void setConfig(List<File> c) {{ this.config = c; }}
        public List<String> getExcludes() {{ return excludes; }}
        public void setExcludes(List<String> e) {{ this.excludes = e; }}
    }}

    public static class BenchDefaultConfig {{
        public Integer minSdk = 26;
        public Integer targetSdk = 35;
    }}

    public static class BenchNamed {{
        public final String name;
        public Integer minSdk = null;
        public Integer targetSdk = null;
        public BenchNamed(String name) {{ this.name = name; }}
        public String getName() {{ return name; }}
    }}

    public static class BenchAndroidExtension {{
        public Integer compileSdk = 35;
        public String namespace = "dev.bench";
        public BenchDefaultConfig defaultConfig = new BenchDefaultConfig();
        public List<File> bootClasspath = Collections.singletonList(new File("{android_jar_escaped}"));
        public List<BenchNamed> buildTypes = Arrays.asList(new BenchNamed("debug"), new BenchNamed("release"));
        public List<BenchNamed> productFlavors = Arrays.asList(new BenchNamed("free"), new BenchNamed("paid"));
    }}

    @Override
    public void apply(Project p) {{
        p.getPluginManager().apply("java-library");
        BenchAndroidExtension ext = p.getExtensions().create("android", BenchAndroidExtension.class);
        ext.namespace = "dev.bench." + p.getName().replace('-', '_');

        // Empty lintChecks / lintPublish resolvable configurations (matching AGP on every Android module)
        for (String ln : new String[]{{"lintChecks", "lintPublish"}}) {{
            Configuration lc = p.getConfigurations().create(ln);
            lc.setCanBeResolved(true);
            lc.setCanBeConsumed(false);
        }}

        Configuration impl = p.getConfigurations().getByName("implementation");
        Configuration api = p.getConfigurations().getByName("api");
        Configuration testImpl = p.getConfigurations().getByName("testImplementation");
        Usage javaApi = p.getObjects().named(Usage.class, Usage.JAVA_API);
        Usage javaRuntime = p.getObjects().named(Usage.class, Usage.JAVA_RUNTIME);

        // Create 4 Android variants: freeDebug, freeRelease, paidDebug, paidRelease
        String[] variants = {{"freeDebug", "freeRelease", "paidDebug", "paidRelease"}};
        for (String v : variants) {{
            String cap = Character.toUpperCase(v.charAt(0)) + v.substring(1);
            Configuration cc = p.getConfigurations().create(v + "CompileClasspath");
            cc.setCanBeResolved(true);
            cc.setCanBeConsumed(false);
            cc.extendsFrom(api, impl);
            cc.attributes(a -> a.attribute(Usage.USAGE_ATTRIBUTE, javaApi));

            Configuration rc = p.getConfigurations().create(v + "RuntimeClasspath");
            rc.setCanBeResolved(true);
            rc.setCanBeConsumed(false);
            rc.extendsFrom(api, impl);
            rc.attributes(a -> a.attribute(Usage.USAGE_ATTRIBUTE, javaRuntime));

            Configuration ut = p.getConfigurations().create(v + "UnitTestCompileClasspath");
            ut.setCanBeResolved(true);
            ut.setCanBeConsumed(false);
            ut.extendsFrom(api, impl, testImpl);
            ut.attributes(a -> a.attribute(Usage.USAGE_ATTRIBUTE, javaApi));

            Configuration at = p.getConfigurations().create(v + "AndroidTestCompileClasspath");
            at.setCanBeResolved(true);
            at.setCanBeConsumed(false);
            at.extendsFrom(api, impl, testImpl);
            at.attributes(a -> a.attribute(Usage.USAGE_ATTRIBUTE, javaApi));

            // Register lazy variant Detekt tasks (simulating detekt-gradle-plugin per-variant tasks)
            p.getTasks().register("detekt" + cap, BenchDetektTask.class, t -> {{
                t.setConfig(Collections.singletonList(p.getRootProject().file("detekt.yml")));
                t.setExcludes(Collections.singletonList("**/generated/**"));
            }});
            p.getTasks().register("detekt" + cap + "UnitTest", BenchDetektTask.class, t -> {{
                t.setConfig(Collections.singletonList(p.getRootProject().file("detekt.yml")));
            }});
        }}
        p.getTasks().register("detekt", BenchDetektTask.class, t -> {{
            t.setConfig(Collections.singletonList(p.getRootProject().file("detekt.yml")));
        }});
{cc_break_snippet}
    }}
}}
""",
    )
    write(
        root,
        "build-logic/src/main/java/BenchJvmModulePlugin.java",
        """import org.gradle.api.*;

public class BenchJvmModulePlugin implements Plugin<Project> {
    @Override
    public void apply(Project p) {
        p.getPluginManager().apply("java-library");
    }
}
""",
    )

    modules = [":core:common", ":core:ui", ":data:repo"]
    for i in range(1, num_features + 1):
        modules.append(f":feature:f{i:02d}:api")
        modules.append(f":feature:f{i:02d}:impl")
    modules.append(":app")

    includes = "\n".join(f'include("{m}")' for m in modules)
    write(
        root,
        "settings.gradle.kts",
        f"""pluginManagement {{
    includeBuild("build-logic")
}}
rootProject.name = "bench-gradle-export"
{includes}
""",
    )
    write(
        root,
        "gradle.properties",
        "org.gradle.configuration-cache=true\norg.gradle.configureondemand=true\norg.gradle.parallel=true\n",
    )
    write(root, "detekt.yml", "style:\n  MagicNumber:\n    active: true\n")
    write(root, "greenlight.toml", "[lint]\nenabled = false\n")

    repo_url = repo.as_uri()
    repo_block = f'repositories {{\n    maven {{ url = uri("{repo_url}") }}\n}}\n'

    # Core JVM module (pure project/stdlib)
    write(
        root,
        "core/common/build.gradle.kts",
        f"""plugins {{ id("bench.jvm.module") }}
{repo_block}
dependencies {{
    api("org.jetbrains.kotlin:kotlin-stdlib:2.4.21")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core-jvm:1.9.0")
    api("com.bench:shared-mid:1.0.0")
    testImplementation("com.bench:test-kit:1.0.0")
}}
""",
    )
    write(root, "core/common/src/main/kotlin/dev/bench/Common.kt", "package dev.bench\nfun commonAnswer(): Int = 42\n")

    # Core Android UI module (no extra external deps beyond project dep, exercises shared deps)
    write(
        root,
        "core/ui/build.gradle.kts",
        f"""plugins {{ id("bench.android.module") }}
{repo_block}
dependencies {{
    api(project(":core:common"))
    implementation("androidx.annotation:annotation-jvm:1.9.1")
    testImplementation("com.bench:test-kit:1.0.0")
}}
""",
    )
    write(root, "core/ui/src/main/kotlin/dev/bench/Ui.kt", "package dev.bench\nfun uiLabel(x: String): String = x.trim()\n")

    # Data repo module
    write(
        root,
        "data/repo/build.gradle.kts",
        f"""plugins {{ id("bench.android.module") }}
{repo_block}
dependencies {{
    api(project(":core:common"))
    implementation("androidx.collection:collection-jvm:1.6.0")
    testImplementation("com.bench:test-kit:1.0.0")
}}
""",
    )
    write(root, "data/repo/src/main/kotlin/dev/bench/Repo.kt", "package dev.bench\nclass Repo { fun value(): Int = commonAnswer() }\n")

    for i in range(1, num_features + 1):
        # api module: pure project-only / zero extra external deps in its own script, gets transitive via :core:common
        write(
            root,
            f"feature/f{i:02d}/api/build.gradle.kts",
            f"""plugins {{ id("bench.android.module") }}
{repo_block}
dependencies {{
    api(project(":core:common"))
}}
""",
        )
        write(
            root,
            f"feature/f{i:02d}/api/src/main/kotlin/dev/bench/F{i:02d}Api.kt",
            f"package dev.bench.f{i:02d}\ninterface F{i:02d}Api {{ fun run(): Int }}\n",
        )
        write(
            root,
            f"feature/f{i:02d}/impl/build.gradle.kts",
            f"""plugins {{ id("bench.android.module") }}
{repo_block}
dependencies {{
    api(project(":feature:f{i:02d}:api"))
    implementation(project(":core:ui"))
    implementation(project(":data:repo"))
    testImplementation("com.bench:test-kit:1.0.0")
}}
""",
        )
        # Deliberate magic number finding on odd features so diagnostics are non-empty and verified
        body = f"val magic = {100 + i}\n    return magic" if i % 2 == 1 else "return 1"
        write(
            root,
            f"feature/f{i:02d}/impl/src/main/kotlin/dev/bench/F{i:02d}Impl.kt",
            f"package dev.bench.f{i:02d}\nclass F{i:02d}Impl : F{i:02d}Api {{\n    override fun run(): Int {{\n        {body}\n    }}\n}}\n",
        )

    app_deps = "\n".join(f'    implementation(project(":feature:f{i:02d}:impl"))' for i in range(1, num_features + 1))
    write(
        root,
        "app/build.gradle.kts",
        f"""plugins {{ id("bench.android.module") }}
{repo_block}
dependencies {{
    implementation(project(":core:ui"))
    implementation(project(":data:repo"))
{app_deps}
    testImplementation("com.bench:test-kit:1.0.0")
}}
""",
    )
    write(root, "app/src/main/kotlin/dev/bench/App.kt", "package dev.bench\nfun appMain(): Int = commonAnswer()\n")
    return modules


def normalize_model(text: str) -> dict:
    """Normalize model text into structured records (preserving ordered classpaths and failed lines)."""
    artifacts = []
    lib_manifests = []
    lint_jars = []
    failed = []
    modules = {}
    cur = None
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        f = line.split("\t")
        tag = f[0]
        if tag == "artifact":
            artifacts.append((f[1], f[2]))
        elif tag == "lib-manifest":
            lib_manifests.append((f[1], f[2]))
        elif tag == "lint-jar":
            lint_jars.append((f[1], f[2]))
        elif tag == "failed":
            failed.append((f[1], f[2]))
        elif tag == "module":
            cur = f[1]
            modules[cur] = {"dir": f[2], "classpaths": {}, "project_deps": [], "test_project_deps": [], "boot": [], "detekt": []}
        elif cur is not None:
            if tag == "classpath":
                ids = []
                if len(f) > 2 and f[2]:
                    for tok in f[2].split():
                        if "-" in tok:
                            a, b = tok.split("-", 1)
                            ids.extend(range(int(a), int(b) + 1))
                        else:
                            ids.append(int(tok))
                modules[cur]["classpaths"][f[1]] = [artifacts[i] for i in ids]
            elif tag == "project-deps":
                modules[cur]["project_deps"] = f[1].split() if len(f) > 1 and f[1] else []
            elif tag == "test-project-deps":
                modules[cur]["test_project_deps"] = f[1].split() if len(f) > 1 and f[1] else []
            elif tag == "boot":
                modules[cur]["boot"].append(f[1])
            elif tag.startswith("detekt-"):
                modules[cur]["detekt"].append(tuple(f))
    return {"modules": modules, "failed": sorted(failed)}


def canonical_findings(findings):
    return sorted(
        (
            f.get("file", ""),
            f.get("line", 0),
            f.get("column", 0),
            f.get("rule", ""),
            f.get("severity", ""),
            f.get("message", ""),
        )
        for f in findings
    )


def run_export_and_check(binary: str, gradle: str, project: Path, model_args: list[str], gradle_extra: list[str], cache_dir: Path, gradle_user_home: Path | None = None):
    env = dict(os.environ)
    env.pop("GITHUB_ACTIONS", None)
    env["GREENLIGHT_CACHE_DIR"] = str(cache_dir)
    if gradle_user_home is not None:
        env["GRADLE_USER_HOME"] = str(gradle_user_home)

    argv_model = [binary, "model", str(project), "--gradlew", gradle] + model_args
    if gradle_extra:
        argv_model += ["--"] + gradle_extra
    t0 = time.perf_counter()
    pm = subprocess.run(argv_model, env=env, capture_output=True, text=True)
    export_ms = (time.perf_counter() - t0) * 1e3

    model_file = project / ".greenlight" / "model"
    model_text = model_file.read_text(encoding="utf-8") if model_file.is_file() else ""
    norm = normalize_model(model_text) if model_text else {"modules": {}, "failed": [("missing", "no model")]}
    complete = (pm.returncode == 0) and (len(norm["failed"]) == 0) and (len(norm["modules"]) > 0)

    report = project.parent / f"check-{os.getpid()}-{time.time_ns()}.json"
    t1 = time.perf_counter()
    pc = subprocess.run(
        [binary, "check", str(project), "--no-baseline", "--require-model", "--format", "json", "--output", str(report), "--quiet"],
        env=env,
        capture_output=True,
        text=True,
    )
    check_ms = (time.perf_counter() - t1) * 1e3
    findings = canonical_findings(json.loads(report.read_text(encoding="utf-8"))) if report.is_file() else None
    report.unlink(missing_ok=True)
    retried_cc = "retrying with --no-configuration-cache" in pm.stderr

    return {
        "export_ms": export_ms,
        "check_ms": check_ms,
        "total_ms": export_ms + check_ms,
        "model_exit": pm.returncode,
        "check_exit": pc.returncode,
        "complete": complete,
        "retried_cc": retried_cc,
        "model": norm,
        "findings": findings,
        "model_stderr": pm.stderr,
        "check_stderr": pc.stderr,
    }


def strip_detekt_release_tasks(norm: dict) -> dict:
    """Compare normalized models allowing filtered-out non-debug detekt variant tasks to be omitted."""
    out = {"failed": norm["failed"], "modules": {}}
    for mp, md in norm["modules"].items():
        md2 = dict(md)
        md2["detekt"] = sorted(
            rec for rec in md["detekt"]
            if len(rec) < 2 or ("Release" not in rec[1])
        )
        out["modules"][mp] = md2
    return out


def verify_mutations(head_bin: str, gradle: str, libs_dir: Path, android_jar: Path, work: Path):
    """Verify changed transitive dependency and removed module against a fresh complete export."""
    proj = work / "verify-mutations"
    cache = work / "verify-cache"
    cache.mkdir(parents=True, exist_ok=True)
    generate_gradle_project(proj, libs_dir, android_jar, num_features=4, cc_broken=False)

    # Initial complete export
    r0 = run_export_and_check(head_bin, gradle, proj, ["--build-type", "debug"], ["--no-daemon"], cache)
    assert r0["complete"], f"initial export incomplete:\n{r0['model_stderr']}"

    # 1. Changed transitive dependency: bump shared-mid 1.0.0 -> 1.1.0 (which transitively bumps shared-leaf 1.0.0 -> 1.1.0)
    common_build = proj / "core" / "common" / "build.gradle.kts"
    common_build.write_text(common_build.read_text(encoding="utf-8").replace("shared-mid:1.0.0", "shared-mid:1.1.0"), encoding="utf-8")
    r_stale = run_export_and_check(head_bin, gradle, proj, ["--build-type", "debug", "--only-stale"], ["--no-daemon"], cache)
    assert r_stale["complete"], f"only-stale after transitive bump incomplete:\n{r_stale['model_stderr']}"
    # Compare against a fresh complete export in a clean directory
    shutil.rmtree(proj / ".greenlight", ignore_errors=True)
    shutil.rmtree(proj / ".gradle", ignore_errors=True)
    r_fresh = run_export_and_check(head_bin, gradle, proj, ["--build-type", "debug"], ["--no-daemon"], cache)
    assert r_fresh["complete"], f"fresh export after transitive bump incomplete:\n{r_fresh['model_stderr']}"
    assert r_stale["model"] == r_fresh["model"], "only-stale model != fresh model after transitive dep change!"
    assert r_stale["findings"] == r_fresh["findings"], "only-stale findings != fresh findings after transitive dep change!"
    # Confirm the transitive artifact actually updated to 1.1.0 in :app's ordered classpath
    app_cp = r_fresh["model"]["modules"][":app"]["classpaths"]["freeDebugCompileClasspath"]
    assert any(c == "com.bench:shared-leaf:1.1.0" for c, _ in app_cp), f"transitive bump missing from :app classpath: {app_cp}"
    assert not any(c == "com.bench:shared-leaf:1.0.0" for c, _ in app_cp), f"old transitive dep still present: {app_cp}"

    # 2. Removed module: remove :feature:f04:api and :feature:f04:impl from settings & app, delete dirs
    settings = proj / "settings.gradle.kts"
    settings.write_text(
        "\n".join(l for l in settings.read_text(encoding="utf-8").splitlines() if "f04" not in l) + "\n",
        encoding="utf-8",
    )
    app_build = proj / "app" / "build.gradle.kts"
    app_build.write_text(
        "\n".join(l for l in app_build.read_text(encoding="utf-8").splitlines() if "f04" not in l) + "\n",
        encoding="utf-8",
    )
    shutil.rmtree(proj / "feature" / "f04")
    r_rem_stale = run_export_and_check(head_bin, gradle, proj, ["--build-type", "debug", "--only-stale"], ["--no-daemon"], cache)
    assert r_rem_stale["complete"], f"only-stale after module removal incomplete:\n{r_rem_stale['model_stderr']}"
    shutil.rmtree(proj / ".greenlight", ignore_errors=True)
    shutil.rmtree(proj / ".gradle", ignore_errors=True)
    r_rem_fresh = run_export_and_check(head_bin, gradle, proj, ["--build-type", "debug"], ["--no-daemon"], cache)
    assert r_rem_fresh["complete"], f"fresh export after module removal incomplete:\n{r_rem_fresh['model_stderr']}"
    assert r_rem_stale["model"] == r_rem_fresh["model"], "only-stale model != fresh model after module removal!"
    assert r_rem_stale["findings"] == r_rem_fresh["findings"], "only-stale findings != fresh findings after module removal!"
    assert ":feature:f04:impl" not in r_rem_fresh["model"]["modules"]
    shutil.rmtree(proj, ignore_errors=True)
    return {"changed_transitive_dep": "PASS", "removed_module": "PASS"}


def main():
    ap = argparse.ArgumentParser(description="Real Gradle export benchmark for issue #253")
    ap.add_argument("--base", required=True, help="Baseline greenlight binary")
    ap.add_argument("--head", required=True, help="Candidate greenlight binary")
    ap.add_argument("--gradle", default=shutil.which("gradle") or "", help="Path to gradle launcher")
    ap.add_argument("--libs", default=str(REPO_ROOT / "target" / "ci-libs"), help="Directory of CI library jars")
    ap.add_argument("--features", type=int, default=8, help="Feature pairs (total modules = 4 + 2*features)")
    ap.add_argument("--rounds", type=int, default=3, help="Measured paired rounds")
    ap.add_argument("--warmup", type=int, default=1, help="Warmup rounds")
    ap.add_argument("--out", default="", help="Scratch directory")
    ap.add_argument("--json", default="", help="Write JSON report")
    ap.add_argument("--markdown", default="", help="Write Markdown summary")
    args = ap.parse_args()

    if not args.gradle or not Path(args.gradle).is_file():
        sys.exit("gradle launcher not found; pass --gradle PATH")
    android_home = Path(os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT") or os.path.expanduser("~/Library/Android/sdk"))
    android_jar = android_home / "platforms" / "android-35" / "android.jar"
    if not android_jar.is_file():
        sys.exit(f"missing {android_jar}")
    libs_dir = Path(args.libs).resolve()

    tmp_ctx = tempfile.TemporaryDirectory(prefix="gl-gradle-export-") if not args.out else None
    work = Path(tmp_ctx.name) if tmp_ctx else Path(args.out).resolve()
    work.mkdir(parents=True, exist_ok=True)

    try:
        scenarios = ("cold-export", "warm-export", "cc-fallback", "only-stale")
        data = {s: {"base": [], "head": []} for s in scenarios}
        failures = {s: {"base": 0, "head": 0} for s in scenarios}
        retries = {s: {"base": 0, "head": 0} for s in scenarios}

        proj_main = work / "proj-main"
        proj_cc = work / "proj-cc-broken"
        generate_gradle_project(proj_main, libs_dir, android_jar, num_features=args.features, cc_broken=False)
        generate_gradle_project(proj_cc, libs_dir, android_jar, num_features=max(4, args.features // 2), cc_broken=True)

        # Reference complete export & diagnostics with BASE (full fresh export)
        ref_cache = work / "ref-cache"
        ref_cache.mkdir(exist_ok=True)
        ref = run_export_and_check(args.base, args.gradle, proj_main, ["--build-type", "debug"], ["--no-daemon"], ref_cache)
        assert ref["complete"], f"reference BASE export failed:\n{ref['model_stderr']}"
        ref_norm = strip_detekt_release_tasks(ref["model"])
        ref_findings = ref["findings"]

        total_rounds = args.warmup + args.rounds
        toggle_dep = False

        for rnd in range(total_rounds):
            order = [("base", args.base), ("head", args.head)] if rnd % 2 == 0 else [("head", args.head), ("base", args.base)]
            for scen in scenarios:
                for label, binary in order:
                    cache_dir = work / f"cache-{scen}-{label}"
                    cache_dir.mkdir(exist_ok=True)
                    if scen == "cold-export":
                        shutil.rmtree(proj_main / ".gradle", ignore_errors=True)
                        shutil.rmtree(proj_main / ".greenlight", ignore_errors=True)
                        res = run_export_and_check(
                            binary, args.gradle, proj_main, ["--build-type", "debug"], ["--no-daemon", "--no-build-cache"], cache_dir
                        )
                    elif scen == "warm-export":
                        res = run_export_and_check(binary, args.gradle, proj_main, ["--build-type", "debug"], [], cache_dir)
                    elif scen == "cc-fallback":
                        shutil.rmtree(proj_cc / ".gradle", ignore_errors=True)
                        shutil.rmtree(proj_cc / ".greenlight", ignore_errors=True)
                        res = run_export_and_check(
                            binary, args.gradle, proj_cc, ["--build-type", "debug"], ["--no-daemon", "--no-build-cache"], cache_dir
                        )
                    else:
                        # only-stale: seed fresh complete model first, then edit one feature module's dependency
                        f1_build = proj_main / "feature" / "f01" / "impl" / "build.gradle.kts"
                        base_text = f1_build.read_text(encoding="utf-8")
                        if 'api("com.bench:shared-extra:1.0.0")' in base_text:
                            clean_text = base_text.replace('    api("com.bench:shared-extra:1.0.0")\n', "")
                            f1_build.write_text(clean_text, encoding="utf-8")
                        seed = run_export_and_check(binary, args.gradle, proj_main, ["--build-type", "debug"], [], cache_dir)
                        assert seed["complete"], f"only-stale seed failed for {label}:\n{seed['model_stderr']}"
                        edited = f1_build.read_text(encoding="utf-8").replace(
                            '    testImplementation("com.bench:test-kit:1.0.0")',
                            '    api("com.bench:shared-extra:1.0.0")\n    testImplementation("com.bench:test-kit:1.0.0")',
                        )
                        f1_build.write_text(edited, encoding="utf-8")
                        res = run_export_and_check(binary, args.gradle, proj_main, ["--build-type", "debug", "--only-stale"], [], cache_dir)
                        # Restore for subsequent scenarios
                        f1_build.write_text(
                            f1_build.read_text(encoding="utf-8").replace('    api("com.bench:shared-extra:1.0.0")\n', ""),
                            encoding="utf-8",
                        )

                    if not res["complete"]:
                        failures[scen][label] += 1
                        if label == "head":
                            raise RuntimeError(
                                f"INCOMPLETE MODEL in {scen} ({label}): exit={res['model_exit']}, failed={res['model']['failed']}\n{res['model_stderr']}"
                            )
                        continue
                    if res["retried_cc"]:
                        retries[scen][label] += 1
                    if scen in ("cold-export", "warm-export"):
                        got_norm = strip_detekt_release_tasks(res["model"])
                        assert got_norm == ref_norm, f"model parity mismatch in {scen} ({label})"
                        assert res["findings"] == ref_findings, f"diagnostics mismatch in {scen} ({label})"
                    elif scen == "only-stale":
                        # Verify edited module & :app both received com.bench:shared-extra:1.0.0
                        for mp in (":feature:f01:impl", ":app"):
                            cp = res["model"]["modules"][mp]["classpaths"]["freeDebugCompileClasspath"]
                            assert any(c == "com.bench:shared-extra:1.0.0" for c, _ in cp), f"stale edit missing in {mp}"
                        assert res["findings"] == ref_findings, f"only-stale diagnostics mismatch ({label})"

                    if rnd >= args.warmup:
                        data[scen][label].append({
                            "export_ms": res["export_ms"],
                            "check_ms": res["check_ms"],
                            "total_ms": res["total_ms"],
                            "retried_cc": res["retried_cc"],
                            "stderr": res["model_stderr"],
                        })

        # Stop warm Gradle daemon started during benchmark
        subprocess.run([args.gradle, "--stop"], cwd=proj_main, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

        mutations = verify_mutations(args.head, args.gradle, libs_dir, android_jar, work)

        md_lines = [
            f"### Real Gradle Model Export Benchmark (#253, {4 + 2 * args.features} modules, 4 variants, {args.rounds} paired rounds)",
            "",
            "| Scenario | Side | Export median (s) | Export p95 (s) | Export+Check median (s) | Export+Check p95 (s) | Retries | Failures |",
            "|---|---|---:|---:|---:|---:|---:|---:|",
        ]
        summary = {"modules": 4 + 2 * args.features, "rounds": args.rounds, "scenarios": {}, "mutations": mutations}
        for scen in scenarios:
            summary["scenarios"][scen] = {}
            for label in ("base", "head"):
                rows = data[scen][label]
                exp = [r["export_ms"] / 1e3 for r in rows]
                tot = [r["total_ms"] / 1e3 for r in rows]
                entry = {
                    "export_median_s": round(pct(exp, 0.5), 2) if exp else None,
                    "export_p95_s": round(pct(exp, 0.95), 2) if exp else None,
                    "total_median_s": round(pct(tot, 0.5), 2) if tot else None,
                    "total_p95_s": round(pct(tot, 0.95), 2) if tot else None,
                    "retries": retries[scen][label],
                    "failures": failures[scen][label],
                }
                summary["scenarios"][scen][label] = entry
                fmt = lambda v: f"{v:.2f}" if v is not None else "FAIL"
                md_lines.append(
                    f"| `{scen}` | {label} | {fmt(entry['export_median_s'])} | {fmt(entry['export_p95_s'])} | "
                    f"{fmt(entry['total_median_s'])} | {fmt(entry['total_p95_s'])} | {entry['retries']} | {entry['failures']} |"
                )
        md_lines.append("")
        md_lines.append("Mutation verification vs fresh complete export: " + ", ".join(f"`{k}`={v}" for k, v in mutations.items()))
        # Print sample HEAD timing breakdown from cold-export
        sample_err = data["cold-export"]["head"][-1]["stderr"].strip()
        if sample_err:
            md_lines.append("")
            md_lines.append("Sample HEAD `cold-export` timing output:")
            md_lines.append("```")
            md_lines.append(sample_err)
            md_lines.append("```")
        md = "\n".join(md_lines) + "\n"
        print(md)
        if args.json:
            Path(args.json).write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
        if args.markdown:
            Path(args.markdown).write_text(md, encoding="utf-8")
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()


if __name__ == "__main__":
    main()
