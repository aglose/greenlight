#!/usr/bin/env python3
"""Prints the SINCE table of src/lint_handoff.rs: for each lint issue greenlight knows that the
floor's lint (AGP 8.13) does not, the first AGP minor line whose lint has it, and the name an
older lint gave it (one of the issue's aliases), if any.

usage: tools/lint/handoff-since.py [JARS-DIR]

Paste what it prints between the `BEGIN SINCE` and `END SINCE` lines of src/lint_handoff.rs.

Each line is measured on the `.0` release of the line (31.13.0 is AGP 8.13.0's lint, 32.3.0 AGP
9.3.0's: lint's Maven version is AGP's plus 23 in the major), so an id said to be "since 9.3" is in
every 9.3.x; the last line is the lint the repo's inventory was taken from (docs/PORTING-LINT.md).
When that target moves, add the new lines to VERSIONS (the last one being the new target) and run
this again; then update `TARGET` in src/lint_handoff.rs.

A lint's issue ids are read from its `lint-checks` and `lint-api` jars (the built-in registry and
lint's own issues, `UnknownIssueId` among them) with greenlight's own reader of lint check jars,
`greenlight::classpath::lint_jar_ids` (the ids `Issue.create` is called with), through a throwaway
Cargo program built against this checkout; greenlight's issues and their aliases come from
`greenlight::rules::lint::known()` through the same program. The jars are taken from the Gradle
cache when they are there, and otherwise downloaded from Google's Maven into JARS-DIR (default: a
temporary directory). Needs python3, cargo and network access for the jars not cached.

An id whose history is not "absent up to a line, then present in every later one" is printed as a
`// ODD:` comment to look at by hand; so is an alias that was not present in every line before the
id. Neither was the case when the table was last made.
"""
import os
import subprocess
import sys
import tempfile
import urllib.request

# (AGP minor line, lint version measured): the floor first, the target last.
VERSIONS = [
    ((8, 13), "31.13.0"),
    ((9, 0), "32.0.0"),
    ((9, 1), "32.1.0"),
    ((9, 2), "32.2.0"),
    ((9, 3), "32.3.0"),
    ((9, 4), "32.4.0"),
    ((9, 5), "32.5.0"),
    ((9, 6), "32.6.0-alpha02"),
]
ARTIFACTS = ["lint-checks", "lint-api"]
MAVEN = "https://dl.google.com/android/maven2/com/android/tools/lint"

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

PROGRAM = r"""
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("known") {
        for (m, _) in greenlight::rules::lint::known() {
            println!("{}\t{}", m.id, m.aliases.join(","));
        }
        return;
    }
    for jar in &args {
        match greenlight::classpath::lint_jar_ids(std::path::Path::new(jar)) {
            Some((ids, _)) => ids.iter().for_each(|i| println!("{i}")),
            None => {
                eprintln!("cannot read {jar}");
                std::process::exit(1);
            }
        }
    }
}
"""


def jar(artifact, version, into):
    cache = os.path.expanduser(f"~/.gradle/caches/modules-2/files-2.1/com.android.tools.lint/{artifact}/{version}")
    name = f"{artifact}-{version}.jar"
    if os.path.isdir(cache):
        for d, _, files in os.walk(cache):
            if name in files:
                return os.path.join(d, name)
    path = os.path.join(into, name)
    if not os.path.isfile(path):
        url = f"{MAVEN}/{artifact}/{version}/{name}"
        print(f"downloading {url}", file=sys.stderr)
        with urllib.request.urlopen(url) as r, open(path + ".part", "wb") as out:
            out.write(r.read())
        os.rename(path + ".part", path)
    return path


def main():
    jars = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="greenlight-lint-jars-")
    os.makedirs(jars, exist_ok=True)
    work = tempfile.mkdtemp(prefix="greenlight-handoff-since-")
    os.makedirs(os.path.join(work, "src"))
    with open(os.path.join(work, "Cargo.toml"), "w") as f:
        f.write(f'[package]\nname = "lint-issue-ids"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\ngreenlight = {{ path = "{REPO}" }}\n\n[workspace]\n')
    with open(os.path.join(work, "src", "main.rs"), "w") as f:
        f.write(PROGRAM)
    env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(work, "target"))
    subprocess.run(["cargo", "build", "--release", "-q"], cwd=work, env=env, check=True)
    program = os.path.join(work, "target", "release", "lint-issue-ids")

    def run(*args):
        return subprocess.run([program, *args], check=True, capture_output=True, text=True).stdout.split("\n")

    known = {}
    for line in run("known"):
        if line:
            id, aliases = line.split("\t")
            known[id] = [a for a in aliases.split(",") if a]
    present = []
    for _, version in VERSIONS:
        present.append(set(i for i in run(*(jar(a, version, jars) for a in ARTIFACTS)) if i))
    floor, target = present[0], present[-1]
    rows = []
    for id in sorted(known):
        if id in floor or id not in target:
            continue
        history = [id in p for p in present]
        first = history.index(True)
        odd = not all(history[first:])
        older = ""
        for alias in known[id]:
            if alias in floor:
                if not all(alias in p for p in present[:first]):
                    odd = True
                older = alias
        line, version = VERSIONS[first]
        row = f'    ("{id}", ({line[0]}, {line[1]}), "{older}"),'
        if odd:
            seen = " ".join("X" if h else "." for h in history)
            rows.append(f"    // ODD: {id} in {seen} ({', '.join(v for _, v in VERSIONS)})")
        rows.append(row)
    print("\n".join(rows))


if __name__ == "__main__":
    main()
