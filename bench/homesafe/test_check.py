import subprocess
import unittest
from pathlib import Path
from unittest.mock import patch

import check


class GateTest(unittest.TestCase):
    def test_inclusive_limit_and_no_rounding(self):
        self.assertTrue(check.summarize([(100, 80)])["passed"])
        self.assertFalse(check.summarize([(100000, 80001)])["passed"])

    def test_ratio_of_medians_would_hide_regression(self):
        self.assertFalse(check.summarize([(10, 9), (100, 70), (200, 180)])["passed"])

    @patch("check.check")
    def test_missing_diagnostics_and_baseline_changes_fail(self, invoke):
        for reports in ([b"[]", b"[]"], [b"[1]", b"[2]"], [b"[1]", b"[1]", b"a", b"b"]):
            invoke.side_effect = [(10, x) for x in reports]
            with self.assertRaises(ValueError):
                check.verify(Path("snapshot"), ["base", "candidate"])

    @patch("check.subprocess.run")
    def test_failed_command_is_never_a_timing(self, command):
        command.return_value = subprocess.CompletedProcess([], 2, b"", b"fatal")
        with self.assertRaisesRegex(RuntimeError, "fatal"):
            check.check("candidate", Path("snapshot"))

    @patch("check.snapshot")
    @patch("check.verify", return_value=(b"clean", 1, "digest"))
    @patch("check.check")
    def test_one_slow_pr_cannot_hide_behind_other_improvements(self, invoke, verify, snapshot):
        def measure(binary, path):
            return (100 if binary == "base" else (81 if path.name == "2" else 30)), b"clean"

        invoke.side_effect = measure
        with patch("builtins.print"):
            results = check.run(Path("repo"), ["base", "candidate"], 8, Path("out"), {1: "a", 2: "b"})
        self.assertTrue(results[1]["passed"])
        self.assertFalse(results[2]["passed"])
        self.assertEqual(len(results[1]["pairs_ns"]), 8)
        for name in ("1", "2"):
            calls = [c.args[0] for c in invoke.call_args_list if c.args[1].name == name]
            self.assertEqual(calls[::2].count("base"), 4)
