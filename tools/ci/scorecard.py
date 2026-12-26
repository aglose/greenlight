"""Measure parity with upstream XML reports on macOS or Linux."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

TOOLS = ("detekt", "ktlint", "lint")
HEADER = """| Project | Tool | Matched | Missed | Extra | Precision | Recall | Exact rules | Wall | Peak RSS |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|"""


def row(name, tool, summary, elapsed, rss):
    counts = ("matched", "missed", "extra", "rules_exact", "rules_compared")
    if not isinstance(summary, dict) or any(type(summary.get(k)) is not int or summary[k] < 0 for k in counts):
        raise ValueError(f"{tool}: missing or invalid parity counts")
    matched, missed, extra, exact, compared = (summary[k] for k in counts)
    if exact > compared or (not compared and (matched or missed or extra)):
        raise ValueError(f"{tool}: inconsistent parity counts")

    def pct(total):
        return round(100 * matched / total, 2) if total else None

    return dict(repo=name, tool=tool, matched=matched, missed=missed, extra=extra,
                rules_exact=exact, rules_compared=compared,
                precision_pct=pct(matched + extra), recall_pct=pct(matched + missed),
                wall_ms=round(elapsed * 1000), peak_rss_mb=round(rss / (1024 ** 2), 1))


def markdown(r):
    def fmt(p):
        return "—" if p is None else f"{p:.2f}%"

    return (f"| {r['repo']} | {r['tool']} | {r['matched']} | {r['missed']} | {r['extra']} | "
            f"{fmt(r['precision_pct'])} | {fmt(r['recall_pct'])} | "
            f"{r['rules_exact']}/{r['rules_compared']} | {r['wall_ms']} ms | {r['peak_rss_mb']} MB |")


def measure(name, tool, command):
    # wait4 returns this child's peak, independent of preceding measurements.
    with tempfile.TemporaryFile() as out:
        started = time.monotonic()
        with subprocess.Popen(command, stdout=out) as child:
            _, status, usage = os.wait4(child.pid, 0)
            elapsed = time.monotonic() - started
            child.returncode = os.waitstatus_to_exitcode(status)
            if child.returncode not in (0, 1):  # exit 1 also means a parity difference
                raise ValueError(f"{tool}: parity exited {child.returncode}")
        out.seek(0)
        summary = json.load(out)["summary"]
    rss = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
    return row(name, tool, summary, elapsed, rss)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--repo", required=True, type=Path)
    parser.add_argument("--target")
    parser.add_argument("--name")
    parser.add_argument("--bin", default=os.environ.get("GREENLIGHT_BIN", "target/release/greenlight"))
    parser.add_argument("--json", type=Path)
    for tool in TOOLS:
        parser.add_argument(f"--{tool}-report", action="append", default=[])
    options = ("classpath", "detekt-type-resolution", "detekt-config", "lint-config", "config", "only",
               "lint-base", "variant", "include")
    flags = ("no-types", "all-rules", "ktlint", "require-model")
    for key in options:
        parser.add_argument("--" + key, action="append", default=[])
    for key in flags:
        parser.add_argument("--" + key, action="store_true")
    args = parser.parse_args()
    root = args.repo.resolve()
    target = root / args.target if args.target else root
    if not target.is_dir():
        parser.error(f"target not found: {target}")
    cmd = [args.bin, "parity", target, "--root", root, "--json"]
    for key in options:
        for value in getattr(args, key.replace("-", "_")):
            cmd.extend(["--" + key, value])
    for key in flags:
        if getattr(args, key.replace("-", "_")):
            cmd.append("--" + key)
    rows = []
    for tool in TOOLS:
        reports = getattr(args, tool + "_report")
        if not reports:
            continue
        command = cmd.copy()
        for report in reports:
            # parity expands globs relative to --root. Keep literal paths from
            # the caller's working directory working as well.
            if Path(report).is_file():
                report = str(Path(report).resolve())
            elif not any(c in report for c in "*?{"):
                report = str(root / report)
                if not Path(report).is_file():
                    parser.error(f"report not found: {report}")
            command.extend([f"--{tool}-report", report])
        rows.append(measure(args.name or root.name, tool, command))
    if not rows:
        parser.error("supply at least one upstream report")
    print(HEADER)
    for result in rows:
        print(markdown(result))
    if args.json:
        args.json.write_text(json.dumps(rows, indent=2) + "\n")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError) as exc:
        sys.exit(f"scorecard: {exc}")
