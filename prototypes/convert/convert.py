#!/usr/bin/env python3
"""Convert detekt rule modules to Rust, build them, and compare their findings with the Kotlin's.

  convert.py MODULES --jars DIR [--jmod FILE] [--over SRC ...] [--only KEY]
             [--greenlight BIN] [--patched] [--work DIR] [--reuse]

MODULES     a folder of projects; every detekt rule module below each is converted. A MODULES.txt in a
            project names its rule modules instead, one folder a line
--jars      holds detekt-cli-1.23.8-all.jar and detekt-cli-2.0.0-alpha.7-all.jar
--jmod      java.base.jmod of a JDK 21; without it, the one in JAVA_HOME
--over      Kotlin sources to compare on; without it nothing is compared
--greenlight  the greenlight that runs the Kotlin, for example a released one. Default: this tree's
--patched   run the Kotlin with the two fixes to source mode (static type of a null `.orEmpty()`,
            `Char + String`) that the converted rules already have
--reuse     convert and build nothing: compare again with what the last run left in --work
"""
import argparse, collections, json, os, pathlib, re, shutil, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("modules", type=pathlib.Path)
ap.add_argument("--jars", type=pathlib.Path, required=True)
ap.add_argument("--jmod", type=pathlib.Path)
ap.add_argument("--over", type=pathlib.Path, nargs="*", default=[])
ap.add_argument("--only", default="")
ap.add_argument("--greenlight", type=pathlib.Path)
ap.add_argument("--patched", action="store_true")
ap.add_argument("--work", type=pathlib.Path, default=HERE / "work")
ap.add_argument("--reuse", action="store_true")
A = ap.parse_args()
A.work, A.modules = A.work.resolve(), A.modules.resolve()
if not (A.reuse or A.jmod or os.environ.get("JAVA_HOME")):
    sys.exit("set JAVA_HOME to a JDK 21, or pass --jmod")
if miss := [p for p in [A.modules, *A.over] if not p.exists()]:
    sys.exit(f"not found: {miss[0]}")
GEN, RULES = A.work / "gen", HERE / "runner/src/rules"
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))


def index():
    """index.tsv: file, module key, project, module folders, rule set, V1|V2, rule id, class, holes, ..., aliases."""
    rows = [l.split("\t") for l in (GEN / "index.tsv").read_text().splitlines()]
    return [x for x in rows if x[2] not in ambiguous(rows)]


def ambiguous(rows):
    """Projects where two modules give the same rule set and id. greenlight runs neither from the Kotlin."""
    n = collections.Counter((x[2], x[4], x[5], x[6]) for x in rows)
    return {k[0]: f"{k[1]}:{k[3]}" for k, c in n.items() if c > 1}


def generate():
    jmod = A.jmod or pathlib.Path(os.environ["JAVA_HOME"]) / "jmods/java.base.jmod"
    cp = [f"{A.jars}/detekt-cli-{v}-all.jar:{jmod}" for v in ("1.23.8", "2.0.0-alpha.7")]
    for d in ("rules", "holes", "oracle"):
        shutil.rmtree(GEN / d, ignore_errors=True)
        (GEN / d).mkdir(parents=True)
    subprocess.run(["cargo", "build", "--quiet", "--example", "typegen"], cwd=ROOT, check=True, stderr=subprocess.DEVNULL)
    with open(A.work / "typegen.log", "w") as log:
        subprocess.run([TARGET / "debug/examples/typegen", A.modules, *cp, HERE / "facade/facade.tsv", GEN], check=True, stdout=log, stderr=log)
    rs = [str(p) for p in (GEN / "rules").glob("*.rs")]
    if rs:
        subprocess.run(["rustfmt", "--edition", "2024", "--config", "max_width=140,use_small_heuristics=Max", *rs], capture_output=True)


def bundled_config(x):
    """The module's own config/config.yml, which detekt reads from the plugin's jar."""
    fs = [f for d in x[3].split() for f in (A.modules / x[2] / d).rglob("config/config.yml") if {"main", "resources"} & set(f.parts)]
    if not fs:
        return ""
    shutil.copy(fs[0], RULES / f"{x[1]}.yml")
    return f'.config_yml(include_str!("{x[1]}.yml"))'


def assemble(skip):
    shutil.rmtree(RULES, ignore_errors=True)
    RULES.mkdir(parents=True)
    mods, sets = [], collections.OrderedDict()
    for x in index():
        if x[8] != "0" or x[0] in skip:
            continue
        shutil.copy(GEN / "rules" / f"{x[0]}.rs", RULES)
        mods.append(x[0])
        sets.setdefault(x[1], collections.OrderedDict()).setdefault((x[4], x[5]), []).append(x)
    o = "".join(f"mod {m};\n" for m in mods) + "use crate::kt::*;\n\npub fn register(registry: &mut Registry, module: &str) {\n    match module {\n"
    for key, by_set in sets.items():
        o += f'        "{key}" => {{\n'
        for (name, api), rules in by_set.items():
            o += f'            RuleSet::{api.lower()}("{name}"){bundled_config(rules[0])}'
            for x in rules:
                o += f'.rule("{x[6]}", {x[0]}::{x[7]}::new)'
                if len(x) > 14 and x[14]:
                    o += f".aliases(&{json.dumps(x[14].split(','))})"
            o += ".register(registry);\n"
        o += "        }\n"
    (RULES / "mod.rs").write_text(o + "        _ => {}\n    }\n}\n")


def build():
    """Builds the rules that came out complete; one that does not compile is reported and left out."""
    bad = {}
    for _ in range(6):
        assemble(bad)
        r = subprocess.run(["cargo", "build", "--profile", "spike", "--message-format", "short"], cwd=HERE / "runner", capture_output=True, text=True)
        errs = [l for l in r.stderr.splitlines() if re.search(r"error(\[|:)", l)]
        found = {m[1]: m[2] for l in errs if (m := re.match(r"src/rules/(\w+)\.rs:\d+:\d+: (error.*)", l)) and m[1] != "mod"}
        if not found:
            if errs or r.returncode:
                sys.exit("the runner does not build:\n" + "\n".join(errs[:20] or r.stderr.splitlines()[-20:]))
            shutil.copy(pathlib.Path(os.environ.get("CARGO_TARGET_DIR", HERE / "runner/target")) / "spike/converted-rules", A.work)
            return bad
        bad.update(found)
    sys.exit("the runner still does not build after 6 tries")


def check(binary, cwd, rules, env):
    t = time.time()
    r = subprocess.run([str(binary), "check", ".", "--only", ",".join(rules), "--format", "json"], cwd=cwd, env={**os.environ, **env}, capture_output=True)
    try:
        j = json.loads(r.stdout)
    except ValueError:
        sys.exit(f"{binary} gave no JSON: {r.stderr.decode()[:1500]}")
    fs = collections.defaultdict(list)
    for f in j if isinstance(j, list) else j["findings"]:
        fs[re.split("[/:]", f["rule"])[-1]].append(json.dumps(f, sort_keys=True))
    return fs, dict(re.findall(r"(\w+) stopped on ([^;]*)", r.stderr.decode())), time.time() - t


def register(mod, key, api):
    """greenlight runs no rule whose provider is registered nowhere, since detekt may not load it. Register it in the copy."""
    text = {f: f.read_text(errors="replace") for f in mod.rglob("*.kt")}
    if any(mod.rglob("META-INF/services/*RuleSetProvider")) or any("@AutoService" in t for t in text.values()):
        return
    names = ["".join(p + "." for p in re.findall(r"(?m)^package\s+([\w.]+)", t)) + c for t in text.values() for c in re.findall(r"class\s+(\w+)[^{]*?\bRuleSetProvider\b", t)]
    f = mod / "src/main/resources/META-INF/services" / ("dev.detekt.api.RuleSetProvider" if api == "V2" else "io.gitlab.arturbosch.detekt.api.RuleSetProvider")
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text("\n".join(names) + "\n")
    print(f"{key}: registers no provider, so the test copy got a services file for {', '.join(names)}")


def compare(bad):
    runner = A.work / "converted-rules"
    d = A.work / "cmp"
    shutil.rmtree(d, ignore_errors=True)
    for i, src in enumerate(A.over):
        shutil.copytree(src, d / "src" / str(i), copy_function=os.link if os.stat(src).st_dev == os.stat(A.work).st_dev else shutil.copy2)
    mods = collections.OrderedDict()
    for x in index():
        if x[8] == "0" and x[0] not in bad and A.only in x[1]:
            mods.setdefault(x[1], []).append(x)
    total = collections.Counter()
    for key, v in mods.items():
        shutil.rmtree(d / "mod", ignore_errors=True)
        dirs = v[0][3].split()
        for m in [*dirs, "shared"]:
            if (A.modules / v[0][2] / m).is_dir():
                shutil.copytree(A.modules / v[0][2] / m, d / "mod" / (m if m != "." else ""), dirs_exist_ok=True)
        for f in (A.modules / v[0][2]).glob("*.kts"):
            shutil.copy(f, d / "mod")
        if v[0][5] == "V2":  # a module on detekt 2 that still names its provider under the 1.x interface
            for f in list((d / "mod").rglob("META-INF/services/io.gitlab.arturbosch.detekt.api.RuleSetProvider")):
                f.rename(f.with_name("dev.detekt.api.RuleSetProvider"))
        register(d / "mod", key, v[0][5])
        y = ""
        for s in dict.fromkeys(x[4] for x in v):
            y += f"{s}:\n  active: true\n" + "".join(f"  {x[6]}:\n    active: true\n" for x in v if x[4] == s)
        (d / "detekt.yml").write_text(y)
        base = 'exclude = ["mod/**", "*.yml"]\n\n[detekt]\nconfig = "detekt.yml"\nbuild-upon-default-config = false\n'
        base += "" if v[0][5] == "V1" else 'config-version = "2.0.0-alpha.7"\n'
        ids = [x[6] for x in v]
        (d / "greenlight.toml").write_text(base + f"rule-sources = {json.dumps(['mod/' + m if m != '.' else 'mod' for m in dirs])}\n")
        oracle = GEN / "oracle" / key
        env = {"RULES": "", **({"ORACLE": str(oracle if oracle.exists() else "/dev/null")} if A.patched else {})}
        kotlin, stops, tk = check(A.greenlight.resolve() if A.greenlight else runner, d, ids, env)
        (d / "greenlight.toml").write_text(base)
        rust, _, tr = check(runner, d, ids, {"RULES": key})
        print(f"{key}: {len(ids)} rules, Kotlin {sum(map(len, kotlin.values()))} findings in {tk:.1f} s, Rust {sum(map(len, rust.values()))} in {tr:.1f} s", flush=True)
        for r in ids:
            k, n = kotlin[r], rust[r]
            state = "Kotlin stopped" if r in stops else "never fired" if not k and not n else "same" if k == n else "DIFFERS"
            total[state] += 1
            total["findings"] += len(k)
            total["findings of stopped rules"] += len(n) if r in stops else 0
            print(f"  {state:15} {r}  Kotlin {len(k)}, Rust {len(n)}" + (f"  ({stops[r][:110]})" if r in stops else ""))
            if state == "DIFFERS":
                for sign, z in [("only Kotlin", set(k) - set(n)), ("only Rust", set(n) - set(k))]:
                    [print(f"      {sign}: {q[:240]}") for q in sorted(z)[:3]]
    print(dict(total))


A.work.mkdir(parents=True, exist_ok=True)
if not A.reuse:
    generate()
    if not index():
        sys.exit(f"source mode accepts no detekt rule below {A.modules}: see {A.work / 'typegen.log'}")
    (A.work / "bad.json").write_text(json.dumps(build()))
for p, r in ambiguous([l.split("\t") for l in (GEN / "index.tsv").read_text().splitlines()]).items():
    print(f"left out {p}: several of its modules have a rule {r}, so pass them as separate projects")
x, bad = index(), json.loads((A.work / "bad.json").read_text())
print(f"{len(x)} rules accepted by source mode, {sum(r[8] == '0' for r in x)} converted completely, {sum(r[8] == '0' for r in x) - len(bad)} compile")
for f, e in bad.items():
    print(f"  does not compile: {f}: {e}")
if A.over:
    compare(bad)
