"""Regression tests for the synthetic project and benchmark gate (standard library only)."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import gen
import run


class BenchmarkTest(unittest.TestCase):
    def test_module_count(self):
        for n in [*range(12, 45), 50, 100, 400]:
            self.assertEqual(len(gen.plan(n, 1)), n)

    def test_strict_generation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "project"
            p = subprocess.run([sys.executable, gen.__file__, "--out", root, "--modules", "12",
                                "--strict", "--libs", tmp, "--no-build-dirs"], capture_output=True)
            self.assertEqual(p.returncode, 2, p.stderr)
            self.assertIn(b"library jars not found", p.stderr)
            changed = subprocess.check_output(["git", "status", "--porcelain"], cwd=root, text=True)
            picks = (root / ".synth/narrow-files.txt").read_text().splitlines()
            self.assertEqual(sorted(changed.splitlines()), sorted(" M " + f for f in picks))

    def test_quartiles(self):
        self.assertEqual(run.pct(range(5), .25), 1)
        self.assertEqual(run.pct(range(8), .25), 1.75)
        self.assertEqual(run.pct(range(8), .75), 5.25)

    def test_timeout(self):
        result = run.run_measured([sys.executable, "-c", "import time; time.sleep(20)"],
                                  os.environ, os.getcwd(), timeout=.1)
        self.assertNotEqual(result[5], 0)
        self.assertIn("timed out", result[7])

    def test_missing_key(self):
        with tempfile.TemporaryDirectory() as tmp:
            model = Path(tmp) / ".greenlight/model"
            model.parent.mkdir()
            model.write_text("model 1\n")
            with self.assertRaises(SystemExit):
                run.set_key(tmp, "a" * 32)

    def gate(self, base, head, scenarios="full", fail_delta=False):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / ".greenlight").mkdir()
            (root / ".greenlight/model").write_text("key\tunset\n")
            (root / ".synth").mkdir()
            (root / ".synth/narrow-files.txt").touch()
            for name, mode in (("base", base), ("head", head)):
                binary = root / name
                binary.write_text("""#!/usr/bin/env python3
import json, sys
from pathlib import Path
mode = %r
if sys.argv[1] == "version":
    print("test")
elif sys.argv[1] == "model":
    print("a" * 32)
elif sys.argv[1] == "baseline":
    Path("unexpected-baseline").touch()
elif mode == "fail" or (mode == "typed-fail" and "--no-types" not in sys.argv):
    sys.exit(2)
else:
    report = Path(sys.argv[sys.argv.index("--output") + 1])
    report.write_text(json.dumps([{"file": mode + "/File.kt", "rule": mode}]))
""" % mode)
                binary.chmod(0o755)
            p = subprocess.run([sys.executable, run.__file__, "--base", root / "base", "--head", root / "head",
                                "--rounds", "1", "--warmup", "0", "--scenarios", scenarios, "--out", root / "output",
                                "--project", root, "--json", root / "result.json", "--min-abs-ms", "10000"],
                               env=dict(os.environ, PERF_FAIL_ON_FINDINGS_DELTA=str(int(fail_delta))),
                               cwd=root, capture_output=True)
            self.assertFalse((root / "unexpected-baseline").exists())
            self.assertTrue((root / "result.json").exists(), p.stderr)
            result = json.loads((root / "result.json").read_text())
            self.assertEqual(p.returncode, result["status"])
            return result

    def test_no_pairs_or_missing_required_scenario_fails(self):
        self.assertEqual(self.gate("fail", "src", "narrow")["status"], 1)
        self.assertEqual(self.gate("typed-fail", "src", "full,no-types")["status"], 1)
        self.assertEqual(self.gate("typed-fail", "src", "narrow,no-types")["status"], 0)

    def test_only_head_build_findings_fail(self):
        self.assertEqual(self.gate("build", "src")["status"], 0)
        self.assertEqual(self.gate("src", "build")["status"], 1)

    def test_cancelling_rule_changes(self):
        result = self.gate("one", "two", fail_delta=True)
        self.assertEqual(result["status"], 1)
        self.assertEqual(result["scenarios"][0]["findings_delta"], {"?:one": -1, "?:two": 1})
