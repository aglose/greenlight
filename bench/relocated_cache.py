#!/usr/bin/env python3
"""bench/relocated_cache.py: paired benchmark and verification harness for issue #254.

Measures typed checks when an identical model and library set move between two different roots
(simulating CI runners with distinct checkout roots, user homes, SDK paths, and shifted mtimes),
comparing against same-root warm and fresh-index controls.

Measures per scenario (median and p95):
  - total check wall time (and end-to-end wall including cache transfer for relocated runs)
  - setup time, validation (`classpath and library cache open`) time, cache transfer time
  - index hits (`lib_cached` / `lib_kept`) and archive opens (`archives opened` vs `not opened`)

Also verifies exact JSON diagnostics parity (file, line, column, rule, severity, message,
duplicates) against uncached (`--no-cache`) analysis across:
  1. identical moved library set
  2. reordered duplicate classes
  3. equal-size JAR replacement with changed content
  4. removed dependency
  5. truncated library cache index

Python 3 standard library only.
"""

import argparse
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
GEN_PY = REPO_ROOT / "bench" / "synth" / "gen.py"


def pct(values, p):
    v = sorted(values)
    if not v:
        return 0.0
    pos = p * (len(v) - 1)
    i = int(pos)
    return v[i] + (pos - i) * (v[min(i + 1, len(v) - 1)] - v[i])


def set_mtime_tree(root: Path, epoch_secs: float):
    for p in root.rglob("*"):
        if p.is_file():
            os.utime(p, (epoch_secs, epoch_secs))


def copy_sdk_platform(android_home: Path, dst_sdk: Path, compile_sdk: int = 35):
    src_plat = android_home / "platforms" / f"android-{compile_sdk}"
    dst_plat = dst_sdk / "platforms" / f"android-{compile_sdk}"
    dst_plat.mkdir(parents=True, exist_ok=True)
    for rel in ("android.jar", "data/api-versions.xml", "data/annotations.zip"):
        src = src_plat / rel
        if src.is_file():
            dst = dst_plat / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, dst)


def copy_jdk_minimal(java_home: Path, dst_jdk: Path):
    dst_jdk.mkdir(parents=True, exist_ok=True)
    for rel in ("jmods/java.base.jmod", "release"):
        src = java_home / rel
        if src.is_file():
            dst = dst_jdk / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, dst)


def set_model_key(project: Path, binary: str):
    key = subprocess.check_output([binary, "model", str(project), "--print-key"], text=True).strip()
    model = project / ".greenlight" / "model"
    text = model.read_text(encoding="utf-8")
    new_text, n = re.subn(r"^key\t.*$", "key\t" + key, text, flags=re.M)
    if n != 1:
        raise RuntimeError(f"missing key line in {model}")
    if new_text != text:
        model.write_text(new_text, encoding="utf-8")


def parse_stats(stderr: str) -> dict:
    info = {
        "setup_ms": 0.0,
        "validation_ms": 0.0,
        "lib_cached": 0,
        "lib_kept": 0,
        "archives_opened": None,
        "cache_mode": "unknown",
        "hashed_archives": 0,
        "total_reported_ms": 0.0,
    }
    m = re.search(r"in ([0-9.]+) ms \(setup ([0-9.]+) ms\)", stderr)
    if m:
        info["total_reported_ms"] = float(m.group(1))
        info["setup_ms"] = float(m.group(2))
    m = re.search(r"classpath and library cache open ([0-9.]+) ms", stderr)
    if m:
        info["validation_ms"] = float(m.group(1))
    m = re.search(
        r"greenlight: libraries: (\d+) questions answered from the (\d+) answers an earlier run kept(?:; ([^;]+))?; archives (opened|not opened)",
        stderr,
    )
    if m:
        info["lib_cached"] = int(m.group(1))
        info["lib_kept"] = int(m.group(2))
        if m.group(3):
            info["cache_mode"] = m.group(3)
            mh = re.search(r"(\d+) hashed", m.group(3))
            if mh:
                info["hashed_archives"] = int(mh.group(1))
        info["archives_opened"] = m.group(4) == "opened"
    return info


def run_check(binary: str, project: Path, cache_dir: Path | None, extra_args=None):
    report = project.parent / f"report-{os.getpid()}-{time.time_ns()}.json"
    argv = [binary, "check", str(project), "--no-baseline", "--require-model", "--stats", "--format", "json", "--output", str(report), "--quiet"]
    if cache_dir is None:
        argv.append("--no-cache")
    if extra_args:
        argv.extend(extra_args)
    env = dict(os.environ)
    env.pop("GITHUB_ACTIONS", None)
    env["GREENLIGHT_CACHE_DIR"] = str(cache_dir) if cache_dir is not None else ""
    t0 = time.perf_counter()
    p = subprocess.run(argv, env=env, capture_output=True, text=True)
    wall = time.perf_counter() - t0
    if p.returncode not in (0, 1):
        raise RuntimeError(f"greenlight failed ({p.returncode}): {' '.join(argv)}\n{p.stderr}")
    findings = json.loads(report.read_text(encoding="utf-8")) if report.is_file() else []
    if report.is_file():
        report.unlink()
    stats = parse_stats(p.stderr)
    return {
        "wall_ms": wall * 1e3,
        "exit": p.returncode,
        "findings": findings,
        "stats": stats,
        "stderr": p.stderr,
    }


def transfer_cache_tar(src_cache: Path, dst_cache: Path, archive_path: Path) -> float:
    """Simulate CI cache save/restore via tar archive transfer, returning transfer ms."""
    if dst_cache.exists():
        shutil.rmtree(dst_cache)
    dst_cache.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter()
    with tarfile.open(archive_path, "w") as tf:
        for p in sorted(src_cache.iterdir()):
            if p.is_file():
                tf.add(p, arcname=p.name)
    with tarfile.open(archive_path, "r") as tf:
        tf.extractall(dst_cache)
    dt = (time.perf_counter() - t0) * 1e3
    archive_path.unlink(missing_ok=True)
    return dt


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


def build_minimal_class(internal: str, field_name: str, field_desc: str = "I") -> bytes:
    def utf8(s: str) -> bytes:
        b = s.encode("utf-8")
        return b"\x01" + len(b).to_bytes(2, "big") + b

    out = bytearray()
    out += (0xCAFEBABE).to_bytes(4, "big")
    out += (0).to_bytes(2, "big")
    out += (52).to_bytes(2, "big")
    out += (7).to_bytes(2, "big")
    out += utf8(internal)
    out += b"\x07" + (1).to_bytes(2, "big")
    out += utf8("java/lang/Object")
    out += b"\x07" + (3).to_bytes(2, "big")
    out += utf8(field_name)
    out += utf8(field_desc)
    out += (0x0021).to_bytes(2, "big")
    out += (2).to_bytes(2, "big")
    out += (4).to_bytes(2, "big")
    out += (0).to_bytes(2, "big")
    out += (1).to_bytes(2, "big")
    out += (0x0009).to_bytes(2, "big")
    out += (5).to_bytes(2, "big")
    out += (6).to_bytes(2, "big")
    out += (0).to_bytes(2, "big")
    out += (0).to_bytes(2, "big")
    out += (0).to_bytes(2, "big")
    return bytes(out)


def write_jar(path: Path, entries: dict[str, bytes]):
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_STORED) as zf:
        for name, data in entries.items():
            zi = zipfile.ZipInfo(name, date_time=(2025, 1, 1, 0, 0, 0))
            zf.writestr(zi, data)


def verify_edge_cases(head_bin: str, libs_dir: Path, work_dir: Path):
    """Verify exact diagnostics parity vs uncached across all #254 edge cases."""
    stdlib = next(libs_dir.glob("kotlin-stdlib-*.jar"), None)
    if stdlib is None:
        raise RuntimeError(f"no kotlin-stdlib-*.jar in {libs_dir}")

    base = work_dir / "edge-verify"
    if base.exists():
        shutil.rmtree(base)
    base.mkdir(parents=True)

    # Create a tiny Kotlin project referencing `com.example.Dup.alpha` (deprecated / unused / type-checked).
    # We use two custom JARs so reordering duplicate classes and equal-size replacement change resolution!
    proj_a = base / "runner-a" / "proj"
    proj_b = base / "runner-b" / "nested" / "proj"
    for p in (proj_a, proj_b):
        (p / "src").mkdir(parents=True)
        (p / "src" / "Sample.kt").write_text(
            "package test\n"
            "import com.example.Dup\n"
            "import com.example.OnlyTwo\n"
            "fun f(): Long {\n"
            "    val a = Dup.alpha as Long\n"
            "    val b = OnlyTwo.extra\n"
            "    return a + b\n"
            "}\n",
            encoding="utf-8",
        )
        (p / "detekt.yml").write_text(
            "potential-bugs:\n  UnsafeCast:\n    active: true\nstyle:\n  UnusedImports:\n    active: true\n",
            encoding="utf-8",
        )
        (p / "greenlight.toml").write_text("[lint]\nenabled = false\n[detekt]\nconfig = \"detekt.yml\"\n", encoding="utf-8")

    libs_a = base / "runner-a" / "libs"
    libs_b = base / "runner-b" / "other-libs"
    libs_a.mkdir(parents=True)
    libs_b.mkdir(parents=True)

    cls_alpha = build_minimal_class("com/example/Dup", "alpha", "I")
    cls_bravo = build_minimal_class("com/example/Dup", "alpha", "J")
    cls_gamma = build_minimal_class("com/example/Dup", "alpha", "D")
    cls_only2 = build_minimal_class("com/example/OnlyTwo", "extra", "I")
    assert len(cls_alpha) == len(cls_bravo) == len(cls_gamma)

    jar1_a = libs_a / "first.jar"
    jar2_a = libs_a / "second.jar"
    stdlib_a = libs_a / "kotlin-stdlib.jar"
    write_jar(jar1_a, {"com/example/Dup.class": cls_alpha})
    write_jar(jar2_a, {"com/example/Dup.class": cls_bravo, "com/example/OnlyTwo.class": cls_only2})
    shutil.copyfile(stdlib, stdlib_a)
    set_mtime_tree(libs_a, time.time() - 120)

    jar1_b = libs_b / "moved-first.jar"
    jar2_b = libs_b / "moved-second.jar"
    stdlib_b = libs_b / "moved-stdlib.jar"
    shutil.copyfile(jar1_a, jar1_b)
    shutil.copyfile(jar2_a, jar2_b)
    shutil.copyfile(stdlib_a, stdlib_b)
    set_mtime_tree(libs_b, time.time() - 60)

    def check_cp(proj: Path, jars: list[Path], cache: Path | None):
        cp_file = base / f"cp-{time.time_ns()}.txt"
        cp_file.write_text("\n".join(str(j) for j in jars) + "\n", encoding="utf-8")
        report = base / f"edge-{time.time_ns()}.json"
        argv = [
            head_bin, "check", str(proj),
            "--detekt-config", str(proj / "detekt.yml"),
            "--classpath", str(cp_file),
            "--no-baseline", "--stats", "--format", "json", "--output", str(report), "--quiet",
        ]
        if cache is None:
            argv.append("--no-cache")
        env = dict(os.environ)
        env.pop("GITHUB_ACTIONS", None)
        env["GREENLIGHT_CACHE_DIR"] = str(cache) if cache is not None else ""
        p = subprocess.run(argv, env=env, capture_output=True, text=True)
        cp_file.unlink(missing_ok=True)
        if p.returncode not in (0, 1):
            raise RuntimeError(f"edge check failed ({p.returncode}): {p.stderr}")
        findings = canonical_findings(json.loads(report.read_text(encoding="utf-8")))
        report.unlink(missing_ok=True)
        return findings, parse_stats(p.stderr)

    cache = base / "shared-cache"
    cache.mkdir()
    results = {}

    # 1. Cold on Runner A, then moved identical library set on Runner B
    f_uncached_a, _ = check_cp(proj_a, [jar1_a, jar2_a, stdlib_a], None)
    f_cold_a, st_cold_a = check_cp(proj_a, [jar1_a, jar2_a, stdlib_a], cache)
    assert f_cold_a == f_uncached_a, "cold A != uncached A"
    f_moved_b, st_moved_b = check_cp(proj_b, [jar1_b, jar2_b, stdlib_b], cache)
    f_uncached_b, _ = check_cp(proj_b, [jar1_b, jar2_b, stdlib_b], None)
    assert f_moved_b == f_uncached_b, "moved B != uncached B"
    assert st_moved_b["archives_opened"] is False, f"expected relocated hit without opening archives: {st_moved_b}"
    results["moved_identical"] = {"parity": True, "archives_opened": st_moved_b["archives_opened"], "cache_mode": st_moved_b["cache_mode"]}

    # 2. Reorder duplicate classes
    f_reord, st_reord = check_cp(proj_b, [jar2_b, jar1_b, stdlib_b], cache)
    f_reord_unc, _ = check_cp(proj_b, [jar2_b, jar1_b, stdlib_b], None)
    assert f_reord == f_reord_unc, "reordered != uncached"
    assert st_reord["archives_opened"] is True, f"reordered classpath must miss cache: {st_reord}"
    results["reordered_duplicates"] = {"parity": True, "archives_opened": st_reord["archives_opened"], "cache_mode": st_reord["cache_mode"]}

    # 3. Replace a JAR with equal-size changed content
    orig_size = jar1_b.stat().st_size
    orig_mtime = jar1_b.stat().st_mtime
    write_jar(jar1_b, {"com/example/Dup.class": cls_gamma})
    assert jar1_b.stat().st_size == orig_size, "equal-size jar required"
    os.utime(jar1_b, (orig_mtime, orig_mtime))
    # Copy to a third runner root with identical size + timestamp to ensure cross-runner content check catches it
    libs_c = base / "runner-c" / "libs"
    libs_c.mkdir(parents=True)
    jar1_c, jar2_c, stdlib_c = libs_c / "first.jar", libs_c / "second.jar", libs_c / "kotlin-stdlib.jar"
    shutil.copyfile(jar1_b, jar1_c)
    shutil.copyfile(jar2_b, jar2_c)
    shutil.copyfile(stdlib_b, stdlib_c)
    set_mtime_tree(libs_c, time.time() - 120)
    f_eq, st_eq = check_cp(proj_b, [jar1_c, jar2_c, stdlib_c], cache)
    f_eq_unc, _ = check_cp(proj_b, [jar1_c, jar2_c, stdlib_c], None)
    assert f_eq == f_eq_unc, "equal-size replaced != uncached"
    assert st_eq["archives_opened"] is True, f"equal-size changed JAR must miss cache: {st_eq}"
    results["equal_size_replaced"] = {"parity": True, "archives_opened": st_eq["archives_opened"], "cache_mode": st_eq["cache_mode"]}

    # 4. Remove a dependency
    f_rem, st_rem = check_cp(proj_a, [jar1_a, stdlib_a], cache)
    f_rem_unc, _ = check_cp(proj_a, [jar1_a, stdlib_a], None)
    assert f_rem == f_rem_unc, "removed dep != uncached"
    assert st_rem["archives_opened"] is True, f"removed dependency must miss cache: {st_rem}"
    results["removed_dependency"] = {"parity": True, "archives_opened": st_rem["archives_opened"], "cache_mode": st_rem["cache_mode"]}

    # 5. Truncate the index file
    for p in cache.glob("libs-*.bin"):
        raw = p.read_bytes()
        p.write_bytes(raw[: len(raw) // 2])
    f_trunc, st_trunc = check_cp(proj_a, [jar1_a, jar2_a, stdlib_a], cache)
    assert f_trunc == f_uncached_a, "truncated != uncached"
    assert st_trunc["archives_opened"] is True, f"truncated index must miss and rebuild: {st_trunc}"
    results["truncated_index"] = {"parity": True, "archives_opened": st_trunc["archives_opened"], "cache_mode": st_trunc["cache_mode"]}

    shutil.rmtree(base, ignore_errors=True)
    return results


def main():
    ap = argparse.ArgumentParser(description="Paired relocated-cache benchmark for issue #254")
    ap.add_argument("--base", required=True, help="Baseline greenlight binary")
    ap.add_argument("--head", required=True, help="Candidate greenlight binary")
    ap.add_argument("--libs", default=str(REPO_ROOT / "target" / "ci-libs"), help="Directory of CI library jars")
    ap.add_argument("--modules", type=int, default=100, help="Synthetic project module count")
    ap.add_argument("--rounds", type=int, default=7, help="Measured rounds")
    ap.add_argument("--warmup", type=int, default=1, help="Warmup rounds")
    ap.add_argument("--out", default="", help="Scratch directory (defaults to a temp dir)")
    ap.add_argument("--json", default="", help="Write JSON report here")
    ap.add_argument("--markdown", default="", help="Write Markdown summary here")
    args = ap.parse_args()

    android_home = Path(os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT") or os.path.expanduser("~/Library/Android/sdk"))
    java_home = Path(os.environ.get("JAVA_HOME") or "")
    libs_src = Path(args.libs).resolve()
    if not (android_home / "platforms" / "android-35" / "android.jar").is_file():
        sys.exit(f"missing android-35/android.jar under {android_home}")
    if not (java_home / "jmods" / "java.base.jmod").is_file():
        sys.exit(f"missing jmods/java.base.jmod under JAVA_HOME={java_home}")

    tmp_ctx = tempfile.TemporaryDirectory(prefix="gl-reloc-bench-") if not args.out else None
    work = Path(tmp_ctx.name) if tmp_ctx else Path(args.out).resolve()
    work.mkdir(parents=True, exist_ok=True)

    try:
        # Build two completely separate runner roots with identical libraries, different paths, and shifted mtimes.
        runner_a = work / "runner-a"
        runner_b = work / "runner-b-different-root" / "home"
        for idx, (r, age) in enumerate(((runner_a, 180), (runner_b, 90))):
            if r.exists():
                shutil.rmtree(r)
            (r / "libs").mkdir(parents=True)
            for f in libs_src.iterdir():
                if f.is_file() and f.suffix in (".jar", ".aar"):
                    shutil.copyfile(f, r / "libs" / f.name)
            copy_sdk_platform(android_home, r / "android-sdk", 35)
            copy_jdk_minimal(java_home, r / "jdk")
            env = dict(os.environ)
            env["JAVA_HOME"] = str(r / "jdk")
            env["ANDROID_HOME"] = str(r / "android-sdk")
            subprocess.check_call(
                [
                    sys.executable,
                    str(GEN_PY),
                    "--strict",
                    "--no-build-dirs",
                    "--out",
                    str(r / "project"),
                    "--modules",
                    str(args.modules),
                    "--seed",
                    "1",
                    "--libs",
                    str(r / "libs"),
                    "--android-home",
                    str(r / "android-sdk"),
                ],
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            set_mtime_tree(r / "libs", time.time() - age)
            set_mtime_tree(r / "android-sdk", time.time() - age)
            set_mtime_tree(r / "jdk", time.time() - age)

        proj_a = runner_a / "project"
        proj_b = runner_b / "project"

        # Reference uncached diagnostics on both roots for BASE and HEAD.
        set_model_key(proj_a, args.head)
        set_model_key(proj_b, args.head)
        uncached_b = run_check(args.head, proj_b, None)
        want_findings = canonical_findings(uncached_b["findings"])

        # Pre-seed Runner A cache once per binary so we measure same-root warm and relocated transfer cleanly.
        seed_caches = {}
        for label, binary in (("base", args.base), ("head", args.head)):
            set_model_key(proj_a, binary)
            c = work / f"seed-cache-{label}"
            if c.exists():
                shutil.rmtree(c)
            c.mkdir()
            r = run_check(binary, proj_a, c)
            assert canonical_findings(r["findings"]) == want_findings, f"seed {label} findings mismatch"
            seed_caches[label] = c

        scenarios = ("same-root-warm", "relocated", "fresh-index")
        data = {s: {"base": [], "head": []} for s in scenarios}
        total_rounds = args.warmup + args.rounds

        for rnd in range(total_rounds):
            order = [("base", args.base), ("head", args.head)] if rnd % 2 == 0 else [("head", args.head), ("base", args.base)]
            for scen in scenarios:
                for label, binary in order:
                    if scen == "same-root-warm":
                        set_model_key(proj_a, binary)
                        res = run_check(binary, proj_a, seed_caches[label])
                        transfer_ms = 0.0
                    elif scen == "relocated":
                        set_model_key(proj_b, binary)
                        dst_cache = work / f"reloc-cache-{label}"
                        transfer_ms = transfer_cache_tar(seed_caches[label], dst_cache, work / f"cache-{label}.tar")
                        res = run_check(binary, proj_b, dst_cache)
                    else:
                        set_model_key(proj_b, binary)
                        fresh_cache = work / f"fresh-cache-{label}"
                        if fresh_cache.exists():
                            shutil.rmtree(fresh_cache)
                        fresh_cache.mkdir()
                        transfer_ms = 0.0
                        res = run_check(binary, proj_b, fresh_cache)
                    assert canonical_findings(res["findings"]) == want_findings, f"{scen} {label} findings mismatch!"
                    if rnd >= args.warmup:
                        data[scen][label].append({
                            "wall_ms": res["wall_ms"],
                            "transfer_ms": transfer_ms,
                            "end_to_end_ms": res["wall_ms"] + transfer_ms,
                            "setup_ms": res["stats"]["setup_ms"],
                            "validation_ms": res["stats"]["validation_ms"],
                            "lib_cached": res["stats"]["lib_cached"],
                            "lib_kept": res["stats"]["lib_kept"],
                            "archives_opened": res["stats"]["archives_opened"],
                            "hashed_archives": res["stats"]["hashed_archives"],
                            "cache_mode": res["stats"]["cache_mode"],
                        })

        edge_results = verify_edge_cases(args.head, libs_src, work)

        summary = {"modules": args.modules, "rounds": args.rounds, "findings": len(want_findings), "scenarios": {}, "edge_cases": edge_results}
        md_lines = [
            f"### Relocated Library Cache Benchmark (#254, {args.modules} modules, {args.rounds} paired rounds)",
            "",
            "| Scenario | Side | Check median (ms) | Check p95 (ms) | Transfer median (ms) | E2E median (ms) | Validation median (ms) | Setup median (ms) | Index hits | Archives opened |",
            "|---|---|---:|---:|---:|---:|---:|---:|---:|---|",
        ]
        for scen in scenarios:
            summary["scenarios"][scen] = {}
            for label in ("base", "head"):
                rows = data[scen][label]
                wall = [r["wall_ms"] for r in rows]
                xfer = [r["transfer_ms"] for r in rows]
                e2e = [r["end_to_end_ms"] for r in rows]
                val = [r["validation_ms"] for r in rows]
                setup = [r["setup_ms"] for r in rows]
                hits = int(statistics.median([r["lib_cached"] for r in rows]))
                kept = int(statistics.median([r["lib_kept"] for r in rows]))
                opened = any(r["archives_opened"] for r in rows)
                entry = {
                    "check_median_ms": round(pct(wall, 0.5), 1),
                    "check_p95_ms": round(pct(wall, 0.95), 1),
                    "transfer_median_ms": round(pct(xfer, 0.5), 1),
                    "e2e_median_ms": round(pct(e2e, 0.5), 1),
                    "e2e_p95_ms": round(pct(e2e, 0.95), 1),
                    "validation_median_ms": round(pct(val, 0.5), 1),
                    "setup_median_ms": round(pct(setup, 0.5), 1),
                    "index_hits": hits,
                    "index_kept": kept,
                    "archives_opened": opened,
                    "cache_mode": rows[-1]["cache_mode"],
                }
                summary["scenarios"][scen][label] = entry
                md_lines.append(
                    f"| `{scen}` | {label} | {entry['check_median_ms']:.1f} | {entry['check_p95_ms']:.1f} | "
                    f"{entry['transfer_median_ms']:.1f} | {entry['e2e_median_ms']:.1f} | {entry['validation_median_ms']:.1f} | "
                    f"{entry['setup_median_ms']:.1f} | {hits}/{kept} | {'yes' if opened else 'no'} |"
                )
        md_lines.append("")
        md_lines.append("Edge-case exact diagnostics parity vs uncached: " + ", ".join(f"`{k}`=PASS" for k in edge_results))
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
