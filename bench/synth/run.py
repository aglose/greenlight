#!/usr/bin/env python3
"""bench/synth/run.py: compare two greenlight binaries on a project bench/synth/gen.py made.

    python3 bench/synth/run.py --base BASE_BIN --head HEAD_BIN --project DIR
        [--rounds 10] [--warmup 1] [--budget-seconds 0] [--threshold 0.05] [--floor 0.025]
        [--min-abs-ms 20] [--scenarios full,no-types,...] [--out DIR] [--markdown FILE] [--json FILE]

Every round runs every scenario once with each binary, back to back (which binary goes first
alternates by round), so each round gives one HEAD/BASE wall-time ratio per scenario measured
seconds apart: drift of the machine (thermal state, other tenants of a CI runner) cancels in the
ratio, as in bench/paired.sh. The first --warmup rounds are discarded.

Per run: wall time, user + system CPU and peak RSS (from wait4's rusage of that one process),
the exit status and the findings of the JSON report.

A scenario REGRESSES when, over the measured rounds,
  - the median of its same-round wall ratios exceeds 1 + threshold (default 5%), and
  - the 25th percentile of those ratios exceeds 1 + floor (default threshold / 2), and
  - the best-of ratio (HEAD's fastest run over BASE's fastest run) exceeds 1 + floor, and
  - the median absolute slowdown is more than --min-abs-ms (default 20 ms).
The median alone moves past 5% when a few rounds of a noisy runner land the wrong way; the p25
condition asks that three rounds in four are slower by more than half the threshold, which a
shift of the whole distribution does and scattered noise does not; the best-of ratio compares
the two binaries' least-disturbed runs, which contention only ever slows. The absolute floor
keeps short scenarios from failing on a few milliseconds of scheduler jitter. A scenario that
fails all four gets --confirm-rounds (default 6) more rounds of its own and is judged again over
all of its rounds, so one unlucky stretch of a shared runner does not fail the job.

Correctness guards, checked on every run:
  - no finding may be in a file under a `build/` directory (exit 1 if any is);
  - HEAD must not crash or exit 2 in any scenario (exit 1); a scenario BASE cannot run (a flag it
    lacks) is reported and left out of the gate;
  - the finding counts of BASE and HEAD should be equal: a difference is reported loudly, with the
    rules whose counts moved, and fails the run only with PERF_FAIL_ON_FINDINGS_DELTA=1 (a PR that
    changes rules changes counts on purpose).

The model's staleness `key` is each binary's own (`greenlight model --print-key`): when the two
differ (a release that hashes build files differently), the key line is rewritten before each run.

Exit status: 0 no regression, 1 a regression or a failed guard, 2 usage or setup error.
Python 3 standard library only.
"""

import argparse
import json
import os
import platform
import random
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from collections import Counter

SCENARIOS = {
    # name: (description, typed, argv builder)
    "full": ("check: detekt + lint, typed, warm library cache", True),
    "full-ktlint": ("check --ktlint: detekt + lint + ktlint, typed", True),
    "full-cold": ("check --no-cache: typed, library cache cold", True),
    "no-types": ("check --no-types: the syntactic path", False),
    "no-types-ktlint": ("check --no-types --ktlint: syntactic path with ktlint", False),
    "narrow": ("check --files-from: 10 files, typed", True),
    "narrow-no-types": ("check --files-from: 10 files, --no-types", False),
    "changed": ("check --changed-since HEAD: 10 edited files, typed", True),
    "baseline": ("check with a baseline holding every finding, typed", True),
    "fix-dry-run": ("fix --dry-run: ktlint formatters over every file", False),
}
DEFAULT_SCENARIOS = ["full", "full-ktlint", "full-cold", "no-types", "no-types-ktlint", "narrow", "narrow-no-types",
                     "changed", "baseline", "fix-dry-run"]


def die(msg, code=2):
    print("run.py: " + msg, file=sys.stderr)
    sys.exit(code)


def pct(values, p):
    """Nearest-rank percentile, as bench/paired.sh computes it."""
    v = sorted(values)
    if not v:
        return float("nan")
    i = int(p * len(v) + 0.5)
    i = min(max(i, 1), len(v))
    return v[i - 1]


class Side:
    def __init__(self, label, binary, out):
        self.label = label
        self.binary = os.path.abspath(binary)
        self.cache = os.path.join(out, "cache-" + label)
        self.key = None
        self.version = None


def run_measured(argv, env, cwd):
    """Run argv; return (wall seconds, user+sys seconds, user, sys, peak RSS bytes, exit code, stdout, stderr)."""
    out_f = tempfile.TemporaryFile()
    err_f = tempfile.TemporaryFile()
    t0 = time.perf_counter()
    p = subprocess.Popen(argv, stdout=out_f, stderr=err_f, env=env, cwd=cwd)
    _, status, ru = os.wait4(p.pid, 0)
    wall = time.perf_counter() - t0
    p.returncode = os.waitstatus_to_exitcode(status) if hasattr(os, "waitstatus_to_exitcode") else (status >> 8)
    out_f.seek(0)
    err_f.seek(0)
    stdout = out_f.read().decode("utf-8", "replace")
    stderr = err_f.read().decode("utf-8", "replace")
    out_f.close()
    err_f.close()
    rss = ru.ru_maxrss if sys.platform == "darwin" else ru.ru_maxrss * 1024
    return wall, ru.ru_utime + ru.ru_stime, ru.ru_utime, ru.ru_stime, rss, p.returncode, stdout, stderr


def set_key(project, key):
    path = os.path.join(project, ".greenlight", "model")
    with open(path, encoding="utf-8") as f:
        text = f.read()
    new = re.sub(r"^key\t.*$", "key\t" + key, text, count=1, flags=re.M)
    if new != text:
        with open(path, "w", encoding="utf-8") as f:
            f.write(new)


def under_build(path):
    return "build" in path.replace("\\", "/").split("/")[:-1]


def scenario_argv(name, side, project, ctx, report):
    common = ["--format", "json", "--output", report, "--quiet"]
    if name == "full":
        return ["check", project, "--no-baseline", "--require-model"] + common
    if name == "full-ktlint":
        return ["check", project, "--no-baseline", "--require-model", "--ktlint"] + common
    if name == "full-cold":
        return ["check", project, "--no-baseline", "--require-model", "--no-cache"] + common
    if name == "no-types":
        return ["check", project, "--no-baseline", "--no-types"] + common
    if name == "no-types-ktlint":
        return ["check", project, "--no-baseline", "--no-types", "--ktlint"] + common
    if name == "narrow":
        return ["check", "--root", project, "--files-from", ctx["narrow"], "--no-baseline", "--require-model"] + common
    if name == "narrow-no-types":
        return ["check", "--root", project, "--files-from", ctx["narrow"], "--no-baseline", "--no-types"] + common
    if name == "changed":
        return ["check", project, "--changed-since", "HEAD", "--no-baseline", "--require-model"] + common
    if name == "baseline":
        return ["check", project, "--baseline", ctx["baseline"], "--require-model"] + common
    if name == "fix-dry-run":
        return ["fix", project, "--dry-run", "--exit-zero"]
    raise KeyError(name)


def read_findings(name, report, stdout, project):
    """(count, files under build/, Counter by rule) of a run's report."""
    if name == "fix-dry-run":
        files = [l.strip()[len("would fix:"):].strip() for l in stdout.splitlines() if l.startswith("would fix:")]
        bad = [f for f in files if under_build(os.path.relpath(f, project) if os.path.isabs(f) else f)]
        return len(files), bad, Counter()
    try:
        with open(report, encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, ValueError):
        return None, [], Counter()
    bad = sorted({d.get("file", "") for d in data if under_build(d.get("file", ""))})
    return len(data), bad, Counter("%s:%s" % (d.get("origin", "?"), d.get("rule", "?")) for d in data)


def summarize(name, rows, failed, rule_counts, a, floor):
    """Medians, same-round ratios and the verdict of one scenario over its measured rounds."""
    by = {}
    for r in rows:
        if r["scenario"] == name and not r["warmup"]:
            by.setdefault(r["round"], {})[r["side"]] = r
    pairs = [v for v in by.values() if "base" in v and "head" in v]
    entry = {"scenario": name, "description": SCENARIOS[name][0], "rounds": len(pairs)}
    for side in ("base", "head"):
        runs = [r for v in by.values() for k, r in v.items() if k == side]
        if runs:
            entry[side] = {
                "wall_median": statistics.median(r["wall"] for r in runs),
                "wall_min": min(r["wall"] for r in runs),
                "cpu_median": statistics.median(r["cpu"] for r in runs),
                "user_median": statistics.median(r["user"] for r in runs),
                "sys_median": statistics.median(r["sys"] for r in runs),
                "rss_max": max(r["rss"] for r in runs),
                "rss_median": statistics.median(r["rss"] for r in runs),
                "findings": sorted(set(r["findings"] for r in runs)),
            }
        if (name, side) in failed:
            entry[side + "_error"] = failed[(name, side)]
    if pairs:
        ratios = [v["head"]["wall"] / v["base"]["wall"] for v in pairs]
        cpu_ratios = [v["head"]["cpu"] / v["base"]["cpu"] for v in pairs if v["base"]["cpu"] > 0]
        abs_ms = statistics.median((v["head"]["wall"] - v["base"]["wall"]) * 1000 for v in pairs)
        min_ratio = min(v["head"]["wall"] for v in pairs) / min(v["base"]["wall"] for v in pairs)
        entry.update({"ratio_p25": pct(ratios, 0.25), "ratio_median": pct(ratios, 0.5), "ratio_p75": pct(ratios, 0.75),
                      "min_ratio": min_ratio, "cpu_ratio_median": pct(cpu_ratios, 0.5) if cpu_ratios else None,
                      "delta_ms_median": abs_ms, "ratios": ratios})
        reg = (entry["ratio_median"] > 1 + a.threshold and entry["ratio_p25"] > 1 + floor and min_ratio > 1 + floor
               and abs_ms > a.min_abs_ms)
        better = (entry["ratio_median"] < 1 - a.threshold and entry["ratio_p75"] < 1 - floor and min_ratio < 1 - floor
                  and -abs_ms > a.min_abs_ms)
        entry["verdict"] = "REGRESSION" if reg else ("faster" if better else "ok")
    else:
        entry["verdict"] = "n/a"
    bf = entry.get("base", {}).get("findings")
    hf = entry.get("head", {}).get("findings")
    if bf and hf and bf != hf:
        rb, rh = rule_counts.get((name, "base"), Counter()), rule_counts.get((name, "head"), Counter())
        entry["findings_delta"] = {k: rh.get(k, 0) - rb.get(k, 0) for k in sorted(set(rb) | set(rh)) if rh.get(k, 0) != rb.get(k, 0)}
    return entry


def main():
    ap = argparse.ArgumentParser(description="Compare two greenlight binaries on a bench/synth project (see the module docstring).")
    ap.add_argument("--base", required=True, help="the BASE greenlight binary")
    ap.add_argument("--head", required=True, help="the HEAD greenlight binary")
    ap.add_argument("--project", required=True, help="a project bench/synth/gen.py wrote")
    ap.add_argument("--rounds", type=int, default=10, help="measured rounds (default 10)")
    ap.add_argument("--min-rounds", type=int, default=5, help="rounds always run, whatever --budget-seconds says (default 5)")
    ap.add_argument("--warmup", type=int, default=1, help="rounds run first and discarded (default 1)")
    ap.add_argument("--budget-seconds", type=float, default=0, help="stop adding rounds past this many seconds (0: no budget)")
    ap.add_argument("--threshold", type=float, default=float(os.environ.get("PERF_THRESHOLD", "0.05")),
                    help="median same-round wall ratio above 1+THRESHOLD regresses (default 0.05, or $PERF_THRESHOLD)")
    ap.add_argument("--floor", type=float, default=None, help="... and the p25 ratio above 1+FLOOR (default THRESHOLD/2)")
    ap.add_argument("--min-abs-ms", type=float, default=20.0, help="... and the median slowdown above this many ms (default 20)")
    ap.add_argument("--confirm-rounds", type=int, default=6,
                    help="extra rounds of a scenario that fails the gate, judged again over all its rounds (default 6)")
    ap.add_argument("--scenarios", default=",".join(DEFAULT_SCENARIOS), help="comma-separated (default: all): " + ", ".join(SCENARIOS))
    ap.add_argument("--threads", type=int, default=0, help="pass --threads N to every run (default: greenlight's own default)")
    ap.add_argument("--out", default=None, help="working directory for reports and caches (default: a temporary one)")
    ap.add_argument("--markdown", default=None, help="write the markdown summary here")
    ap.add_argument("--json", default=None, help="write raw and summary results here")
    ap.add_argument("--base-label", default="BASE")
    ap.add_argument("--head-label", default="HEAD")
    ap.add_argument("--seed", type=int, default=1, help="seed of the per-round scenario order shuffle")
    a = ap.parse_args()

    floor = a.floor if a.floor is not None else a.threshold / 2
    project = os.path.abspath(a.project)
    if not os.path.isfile(os.path.join(project, ".greenlight", "model")):
        die("%s has no .greenlight/model: generate it with bench/synth/gen.py" % project)
    names = [s.strip() for s in a.scenarios.split(",") if s.strip()]
    for n in names:
        if n not in SCENARIOS:
            die("unknown scenario %r (known: %s)" % (n, ", ".join(SCENARIOS)))
    if "changed" in names and not os.path.isdir(os.path.join(project, ".git")):
        print("run.py: %s is not a git repository: skipping the `changed` scenario" % project, file=sys.stderr)
        names.remove("changed")
    out = os.path.abspath(a.out) if a.out else tempfile.mkdtemp(prefix="synth-bench-")
    os.makedirs(out, exist_ok=True)
    sides = [Side("base", a.base, out), Side("head", a.head, out)]
    env = dict(os.environ)
    env.pop("GITHUB_ACTIONS", None)  # keep the report format what we ask for

    # Setup: versions, keys, warm caches, the narrow list, the baseline.
    for s in sides:
        if not os.access(s.binary, os.X_OK):
            die("%s is not an executable" % s.binary)
        p = subprocess.run([s.binary, "version"], capture_output=True, text=True)
        s.version = (p.stdout or p.stderr).strip()
        p = subprocess.run([s.binary, "model", project, "--print-key"], capture_output=True, text=True)
        key = p.stdout.strip().splitlines()[-1] if p.returncode == 0 and p.stdout.strip() else ""
        if not re.fullmatch(r"[0-9a-f]{32}", key):
            die("%s model --print-key failed: %s" % (s.binary, (p.stderr or p.stdout).strip()))
        s.key = key
        shutil.rmtree(s.cache, ignore_errors=True)
        os.makedirs(s.cache)
    same_key = sides[0].key == sides[1].key
    ctx = {}
    narrow_src = os.path.join(project, ".synth", "narrow-files.txt")
    ctx["narrow"] = os.path.join(out, "narrow-files.txt")
    with open(narrow_src, encoding="utf-8") as f, open(ctx["narrow"], "w", encoding="utf-8") as g:
        for line in f:
            if line.strip():
                g.write(os.path.join(project, line.strip()) + "\n")
    ctx["baseline"] = os.path.join(out, "baseline.txt")
    set_key(project, sides[0].key)
    p = subprocess.run([sides[0].binary, "baseline", project, "--baseline", ctx["baseline"], "--quiet"],
                       capture_output=True, text=True, env=dict(env, GREENLIGHT_CACHE_DIR=sides[0].cache))
    if p.returncode != 0 and "baseline" in names:
        print("run.py: BASE could not write the baseline (%s): skipping the `baseline` scenario" % p.stderr.strip()[:300], file=sys.stderr)
        names.remove("baseline")

    print("run.py: %s = %s" % (a.base_label, sides[0].version), file=sys.stderr)
    print("run.py: %s = %s" % (a.head_label, sides[1].version), file=sys.stderr)
    print("run.py: scenarios: %s; %d warmup + up to %d rounds%s" % (", ".join(names), a.warmup, a.rounds,
          (", budget %.0fs" % a.budget_seconds) if a.budget_seconds else ""), file=sys.stderr)

    rows = []
    failed = {}   # (scenario, side) -> message
    rule_counts = {}  # (scenario, side) -> Counter of the first measured run
    build_hits = []
    rng = random.Random(a.seed)
    t_start = time.time()

    def run_round(rnd, scenarios, warm):
        order = list(scenarios)
        rng.shuffle(order)
        for name in order:
            pair = sides if rnd % 2 == 0 else sides[::-1]
            for s in pair:
                if (name, s.label) in failed:
                    continue
                if not same_key:
                    set_key(project, s.key)
                report = os.path.join(out, "report-%s-%s.json" % (name, s.label))
                if os.path.exists(report):
                    os.remove(report)
                argv = [s.binary] + scenario_argv(name, s, project, ctx, report)
                if a.threads:
                    argv += ["--threads", str(a.threads)]
                wall, cpu, ut, st, rss, code, stdout, stderr = run_measured(argv, dict(env, GREENLIGHT_CACHE_DIR=s.cache), project)
                ok = code in (0, 1)
                count, bad, rules = read_findings(name, report, stdout, project) if ok else (None, [], Counter())
                if ok and count is None:
                    ok = False
                if not ok:
                    failed[(name, s.label)] = "exit %d: %s" % (code, stderr.strip()[-500:])
                    print("run.py: %s %s failed (exit %d): %s" % (name, s.label, code, stderr.strip()[-300:]), file=sys.stderr)
                    continue
                if bad:
                    build_hits.append((name, s.label, bad[:5]))
                if not warm:
                    rule_counts.setdefault((name, s.label), rules)
                rows.append({"round": rnd, "warmup": warm, "scenario": name, "side": s.label, "wall": wall, "cpu": cpu,
                             "user": ut, "sys": st, "rss": rss, "exit": code, "findings": count})

    measured = 0
    rnd = 0
    while measured < a.rounds:
        warm = rnd < a.warmup
        run_round(rnd, names, warm)
        if not warm:
            measured += 1
        rnd += 1
        elapsed = time.time() - t_start
        print("run.py: round %d%s done, %.0fs elapsed" % (rnd, " (warmup)" if warm else "", elapsed), file=sys.stderr)
        if a.budget_seconds and not warm and measured >= a.min_rounds and elapsed > a.budget_seconds:
            print("run.py: past the %.0fs budget after %d measured rounds: stopping" % (a.budget_seconds, measured), file=sys.stderr)
            break

    # A scenario that fails the gate gets --confirm-rounds more rounds of its own, and is judged
    # again over all of its rounds: one unlucky stretch of a shared runner does not fail a PR.
    summary = [summarize(n, rows, failed, rule_counts, a, floor) for n in names]
    suspects = [e["scenario"] for e in summary if e["verdict"] == "REGRESSION"]
    confirmed = 0
    if suspects and a.confirm_rounds > 0:
        print("run.py: %s over the threshold: %d confirmation rounds" % (", ".join(suspects), a.confirm_rounds), file=sys.stderr)
        for _ in range(a.confirm_rounds):
            run_round(rnd, suspects, False)
            rnd += 1
            confirmed += 1
        summary = [summarize(n, rows, failed, rule_counts, a, floor) for n in names]
    if not same_key:
        set_key(project, sides[1].key)
    regressions = [e["scenario"] for e in summary if e["verdict"] == "REGRESSION"]
    deltas = [(e["scenario"], e["base"]["findings"], e["head"]["findings"], e["findings_delta"]) for e in summary if "findings_delta" in e]

    head_failed = sorted(n for (n, s) in failed if s == "head")
    base_failed = sorted(n for (n, s) in failed if s == "base")
    fail_on_delta = os.environ.get("PERF_FAIL_ON_FINDINGS_DELTA", "") not in ("", "0", "false")
    status = 0
    reasons = []
    if regressions:
        status = 1
        reasons.append("wall-time regression in: " + ", ".join(regressions))
    if build_hits:
        status = 1
        reasons.append("findings under build/: " + "; ".join("%s/%s %s" % (n, s, ", ".join(b)) for n, s, b in build_hits[:5]))
    if head_failed:
        status = 1
        reasons.append("HEAD failed in: " + ", ".join(head_failed))
    if deltas and fail_on_delta:
        status = 1
        reasons.append("finding counts differ (PERF_FAIL_ON_FINDINGS_DELTA is set) in: " + ", ".join(d[0] for d in deltas))

    synth = {}
    try:
        with open(os.path.join(project, ".synth", "summary.json"), encoding="utf-8") as f:
            synth = json.load(f)
    except (OSError, ValueError):
        pass
    meta = {"base": {"label": a.base_label, "version": sides[0].version, "binary": sides[0].binary},
            "head": {"label": a.head_label, "version": sides[1].version, "binary": sides[1].binary},
            "same_model_key": same_key, "threshold": a.threshold, "floor": floor, "min_abs_ms": a.min_abs_ms,
            "measured_rounds": measured, "confirmation_rounds": confirmed, "warmup": a.warmup, "seconds": round(time.time() - t_start, 1),
            "machine": {"platform": platform.platform(), "machine": platform.machine(), "cpus": os.cpu_count(),
                        "python": platform.python_version()},
            "project": {k: synth.get(k) for k in ("modules", "seed", "hand_written_files", "generated_source_files",
                                                   "generated_source_lines", "hand_written_kotlin_lines", "files", "model")}}
    result = {"meta": meta, "status": status, "reasons": reasons, "scenarios": summary, "raw": rows,
              "build_findings": build_hits, "failed": {"%s/%s" % k: v for k, v in failed.items()}}

    md = markdown(result, a)
    if a.markdown:
        with open(a.markdown, "w", encoding="utf-8") as f:
            f.write(md)
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=1, sort_keys=True)
            f.write("\n")
    print(md)
    for d in deltas:
        print("run.py: WARNING: %s: finding counts differ, %s %s vs %s %s: %s" % (d[0], a.base_label, d[1], a.head_label, d[2],
              ", ".join("%s %+d" % kv for kv in d[3].items())), file=sys.stderr)
    for n in base_failed:
        print("run.py: note: %s could not run `%s` (left out of the gate): %s" % (a.base_label, n, failed[(n, "base")][:300]), file=sys.stderr)
    for r in reasons:
        print("run.py: FAIL: " + r, file=sys.stderr)
    sys.exit(status)


def fmt_s(x):
    return "%.3f s" % x if x is not None else "—"


def fmt_mb(x):
    return "%.0f MB" % (x / 1e6) if x else "—"


def markdown(res, a):
    m = res["meta"]
    lines = ["## greenlight synthetic benchmark", ""]
    verdict = "**FAIL**: " + "; ".join(res["reasons"]) if res["status"] else "**PASS**: no scenario regressed"
    lines.append(verdict)
    lines.append("")
    p = m["project"]
    files = p.get("files") or {}
    if p.get("modules"):
        lines.append("Project: %s modules (seed %s): %s main + %s test Kotlin files hand-written, %s generated sources under build/ (%s lines)."
                     % (p["modules"], p.get("seed"), files.get("main-kotlin", "?"), files.get("test-kotlin", "?"),
                        p.get("generated_source_files", "?"), p.get("generated_source_lines", "?")))
    lines.append("%s: `%s`; %s: `%s`. %d measured rounds (+%d warmup%s) in %.0f s on %s, %s CPUs."
                 % (m["base"]["label"], m["base"]["version"], m["head"]["label"], m["head"]["version"], m["measured_rounds"],
                    m["warmup"], (", +%d confirmation rounds of the scenarios over the threshold" % m["confirmation_rounds"])
                    if m["confirmation_rounds"] else "", m["seconds"], m["machine"]["platform"], m["machine"]["cpus"]))
    lines.append("")
    lines.append("| scenario | %s wall | %s wall | wall ratio median [p25, p75] | best-of ratio | CPU ratio | peak RSS %s → %s | findings %s / %s | verdict |"
                 % (m["base"]["label"], m["head"]["label"], m["base"]["label"], m["head"]["label"], m["base"]["label"], m["head"]["label"]))
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for e in res["scenarios"]:
        b, h = e.get("base", {}), e.get("head", {})
        ratio = ("%.3f [%.3f, %.3f]" % (e["ratio_median"], e["ratio_p25"], e["ratio_p75"])) if "ratio_median" in e else "—"
        cpu = "%.3f" % e["cpu_ratio_median"] if e.get("cpu_ratio_median") else "—"
        fb = "/".join(str(x) for x in b.get("findings", [])) or ("error" if "base_error" in e else "—")
        fh = "/".join(str(x) for x in h.get("findings", [])) or ("error" if "head_error" in e else "—")
        if "findings_delta" in e:
            fh += " ⚠"
        v = e["verdict"]
        v = "**%s**" % v if v == "REGRESSION" else v
        best = "%.3f" % e["min_ratio"] if "min_ratio" in e else "—"
        lines.append("| `%s` | %s | %s | %s | %s | %s | %s → %s | %s / %s | %s |" % (
            e["scenario"], fmt_s(b.get("wall_median")), fmt_s(h.get("wall_median")), ratio, best, cpu,
            fmt_mb(b.get("rss_max")), fmt_mb(h.get("rss_max")), fb, fh, v))
    lines.append("")
    lines.append("A scenario regresses when its median same-round wall ratio exceeds %.3f, and its p25 and best-of ratio (fastest HEAD run "
                 "over fastest BASE run) exceed %.3f, and the median slowdown is over %.0f ms; one that does gets more rounds and is "
                 "judged again on all of them. Walls are medians; CPU is user + system; RSS is the largest peak seen."
                 % (1 + m["threshold"], 1 + m["floor"], m["min_abs_ms"]))
    deltas = [e for e in res["scenarios"] if "findings_delta" in e]
    if deltas:
        lines += ["", "### ⚠ Finding counts differ between %s and %s" % (m["base"]["label"], m["head"]["label"]), ""]
        for e in deltas:
            moved = ", ".join("`%s` %+d" % kv for kv in list(e["findings_delta"].items())[:30])
            lines.append("- `%s`: %s → %s: %s" % (e["scenario"], e["base"]["findings"], e["head"]["findings"], moved))
        lines.append("")
        lines.append("Expected when the PR changes rules; otherwise a correctness bug. Set `PERF_FAIL_ON_FINDINGS_DELTA=1` to fail on it.")
    if res["build_findings"]:
        lines += ["", "### ✗ Findings under build/", ""]
        for n, s, b in res["build_findings"][:10]:
            lines.append("- `%s` (%s): %s" % (n, s, ", ".join("`%s`" % x for x in b)))
    errs = [(k, v) for k, v in res["failed"].items()]
    if errs:
        lines += ["", "### Runs that failed", ""]
        for k, v in errs:
            lines.append("- `%s`: %s" % (k, v.replace("\n", " ")[:400]))
    lines.append("")
    return "\n".join(lines)


if __name__ == "__main__":
    main()
