import itertools
import subprocess
import unittest
from pathlib import Path
from unittest.mock import patch

import check


class GateTest(unittest.TestCase):
    def test_any_unmeasured_suffix_gives_the_same_gate(self):
        # Include ties, and split votes where averaging the two middle
        # ratios could still send the gate either way.
        for times in itertools.product((60, 80, 90), repeat=8):
            pairs = [(100, x) for x in times]
            if check.decided(pairs[:6], 8):
                self.assertEqual(check.summarize(pairs[:6])["passed"], check.summarize(pairs)["passed"])
        for value in (80, 81):
            self.assertFalse(check.decided([(100, value)] * 16, 32))
            self.assertTrue(check.decided([(100, value)] * 17, 32))

    @patch("check.snapshot")
    @patch("check.verify", return_value=(b"clean", 1, "digest"))
    @patch("check.check")
    def test_only_decided_snapshots_stop_and_order_stays_balanced(self, invoke, verify, snapshot):
        times = {"1": [80] * 32, "2": [81] * 32, "3": [70, 92] * 16, "4": [95] * 4 + [74] * 28}

        def measure(binary, path):
            return (100 if binary == "base" else times[path.name].pop(0)), b"clean"

        invoke.side_effect = measure
        with patch("builtins.print"):
            results = check.run(Path("repo"), ["base", "candidate"], 32, Path("out"),
                                {i: str(i) for i in range(1, 5)}, stop_when_decided=True)
        for pr, count, passed in [(1, 18, True), (2, 18, False), (3, 32, False), (4, 22, True)]:
            self.assertEqual(len(results[pr]["pairs_ns"]), count)
            self.assertEqual(results[pr]["passed"], passed)
            calls = [c.args[0] for c in invoke.call_args_list if c.args[1].name == str(pr)]
            self.assertEqual(calls[::2], (["base", "candidate"] if pr % 2 else ["candidate", "base"]) * (count // 2))

    @patch("check.snapshot")
    @patch("check.verify", return_value=(b"clean", 1, "digest"))
    @patch("check.check")
    def test_even_last_output_in_deciding_block_is_checked(self, invoke, verify, snapshot):
        invoke.side_effect = [(10, b"clean")] * 35 + [(10, b"drift")]
        with self.assertRaisesRegex(ValueError, "output changed"):
            check.run(Path("repo"), ["base", "candidate"], 32, Path("out"), {1: "a"}, stop_when_decided=True)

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
