#!/usr/bin/env python3
"""Measure the complete Greenlight source check on successive HomeSafe merge snapshots."""

import argparse
import hashlib
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile
import time

# Public immutable inputs. Run no build scripts, actions or tests from these archives.
SNAPSHOTS = {
    410: "55b71192d6965c424eb42055c441f6f315c01631",
    411: "b3fca04fa2ee851e0670813d36e477f5883a4ccd",
    413: "d98c2b6340891ba54a7a02f1df0823784ca5bf5f",
    412: "868e029029685e0dd7374b06cb574a963e51843d",
    384: "174eaaae7a71576d75bef6e98da7f548ce75a2cb",
    416: "4497008db5c502fa4ac7ab2f2e0ad5e1899cb508",
    417: "2412bc57bea5c43778374ce0bf86f9de798adc23",
}
LIMIT = 0.8


def snapshot(repo, sha, directory):
    directory.mkdir()
    with tempfile.TemporaryFile() as archive:
        subprocess.run(["git", "-C", repo, "archive", "--format=tar", sha], stdout=archive, check=True)
        archive.seek(0)
        subprocess.run(["tar", "-xf", "-", "-C", directory], stdin=archive, check=True)
    for required in ("greenlight.toml", "config/greenlight/baseline.txt"):
        if not (directory / required).is_file():
            raise ValueError(f"{sha} is missing {required}")


def check(binary, directory, *args):
    started = time.perf_counter_ns()
    result = subprocess.run([binary, "check", *args], cwd=directory, capture_output=True)
    elapsed = time.perf_counter_ns() - started
    if result.returncode:
        raise RuntimeError(f"{directory.name} {binary} exited {result.returncode}\n{result.stderr.decode()}")
    return elapsed, result.stdout


def verify(directory, binaries):
    reports = [check(b, directory, "--format", "json", "--no-baseline", "--exit-zero")[1] for b in binaries]
    diagnostics = json.loads(reports[0])
    if not isinstance(diagnostics, list) or not diagnostics or reports[0] != reports[1]:
        raise ValueError(f"{directory.name}: empty or differing unfiltered findings")
    outputs = [check(b, directory)[1] for b in binaries]
    if outputs[0] != outputs[1]:
        raise ValueError(f"{directory.name}: baseline-filtered findings differ")
    return outputs[0], len(diagnostics), hashlib.sha256(reports[0]).hexdigest()


def summarize(pairs):
    # Ratios are paired in time. Do not let one large improvement offset a regression.
    ratio = median(after / before for before, after in pairs)
    return dict(base_ms=median(x for x, _ in pairs) / 1e6,
                candidate_ms=median(x for _, x in pairs) / 1e6,
                saved_pct=100 * (1 - ratio), passed=ratio <= LIMIT)


def decided(pairs, rounds):
    # With 32 observations the median averages ranks 16 and 17. Once 17
    # ratios lie on the same side of the gate, both middle ranks must be
    # there even if every remaining observation goes the other way.
    passed = sum(after / before <= LIMIT for before, after in pairs)
    return max(passed, len(pairs) - passed) > rounds // 2


def run(repo, binaries, rounds, root, snapshots, *, stop_when_decided=False):
    expected, results = {}, {}
    for pr, sha in snapshots.items():
        directory = root / str(pr)
        snapshot(repo, sha, directory)
        expected[pr], total, digest = verify(directory, binaries)
        results[pr] = dict(commit=sha, findings=total, sha256=digest, rounds=rounds, pairs_ns=[])
    prs = list(enumerate(results))
    for r in range(rounds):
        for position, pr in prs:
            pair = [0, 0]
            first = (r + position) % 2
            for index in (first, 1 - first):
                elapsed, output = check(binaries[index], root / str(pr))
                if output != expected[pr]:
                    raise ValueError(f"#{pr}: output changed during measurement")
                pair[index] = elapsed
            results[pr]["pairs_ns"].append(pair)
        # Stop only after complete AB/BA blocks. Keep each original position
        # attached to its PR so retiring another PR never changes its order.
        if stop_when_decided and r % 2:
            prs = [(i, pr) for i, pr in prs if not decided(results[pr]["pairs_ns"], rounds)]
            if not prs:
                break
        # Rotate project order independently of which binary goes first.
        prs = prs[2:] + prs[:2]
    print("| HomeSafe PR | Findings | Pairs | Base | Candidate | Time saved | Gate |")
    print("|---|---:|---:|---:|---:|---:|---|")
    for pr, row in results.items():
        row.update(summarize(row["pairs_ns"]))
        status = "pass" if row["passed"] else "FAIL"
        print(f"| #{pr} | {row['findings']} | {len(row['pairs_ns'])}/{rounds} | {row['base_ms']:.1f} ms | "
              f"{row['candidate_ms']:.1f} ms | {row['saved_pct']:.2f}% | {status} |")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True, help="HomeSafe git checkout containing the pinned commits")
    parser.add_argument("--base", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--current-pr", type=int, help="measure this HomeSafe PR at the checkout's HEAD instead of the pinned panel")
    parser.add_argument("--rounds", type=int, default=32)
    parser.add_argument("--stop-when-decided", action="store_true",
                        help="stop each PR after a balanced block if no remaining ratio can change its gate")
    parser.add_argument("--json", type=Path, required=True)
    args = parser.parse_args()
    if args.rounds < 8 or args.rounds % 2:
        parser.error("use an even number of rounds, at least eight")
    binaries = [p.resolve(strict=True) for p in (args.base, args.candidate)]
    versions = [subprocess.check_output([b, "--version"], text=True).strip() for b in binaries]
    if not versions[0].startswith("greenlight 0.5.1 "):
        parser.error("use HomeSafe's v0.5.1 release as the baseline")
    snapshots = SNAPSHOTS
    if args.current_pr is not None:
        if args.current_pr <= 0:
            parser.error("--current-pr expects a positive PR number")
        head = subprocess.check_output(["git", "-C", args.repo, "rev-parse", "--verify", "HEAD"], text=True)
        snapshots = {args.current_pr: head.strip()}
    os.environ["GITHUB_ACTIONS"] = "true"
    with tempfile.TemporaryDirectory() as temp:
        os.environ["GREENLIGHT_CACHE_DIR"] = str(Path(temp) / "cache")
        results = run(args.repo, binaries, args.rounds, Path(temp), snapshots,
                      stop_when_decided=args.stop_when_decided)
    args.json.write_text(json.dumps(dict(versions=versions, snapshots=results), indent=2) + "\n")
    return 0 if all(row["passed"] for row in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
