import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import scorecard


class ScorecardTest(unittest.TestCase):
    def run_tool(self, summary, status=0):
        text = json.dumps({"summary": summary})
        code = f"import sys; print({text!r}); sys.exit({status})"
        return scorecard.measure("app", "lint", [sys.executable, "-c", code])

    def test_diff_status_is_data(self):
        result = self.run_tool(dict(matched=4, missed=1, extra=4, rules_compared=3, rules_exact=1), 1)
        self.assertEqual(result["recall_pct"], 80)
        self.assertEqual(result["precision_pct"], 50)
        self.assertGreater(result["peak_rss_mb"], 0)
        self.assertIn("1/3", scorecard.markdown(result))

    def test_empty_report_has_no_percentage(self):
        row = self.run_tool(dict(matched=0, missed=0, extra=0, rules_compared=0, rules_exact=0))
        self.assertIsNone(row["recall_pct"])
        self.assertIsNone(row["precision_pct"])
        self.assertNotIn("%", scorecard.markdown(row))

    def test_invalid_data_or_failed_tool_does_not_make_a_score(self):
        for data, status in [({}, 2), ({"matched": 10}, 0),
                             (dict(matched=1, missed=-1, extra=0, rules_compared=0, rules_exact=0), 0)]:
            with self.assertRaises(ValueError):
                self.run_tool(data, status)

    def test_missing_reports_are_fatal_and_visible(self):
        with tempfile.TemporaryDirectory() as temp:
            out = Path(temp) / "results.json"
            for args in ([], ["--lint-report", "missing.xml"]):
                cmd = [Path(scorecard.__file__).with_suffix(".sh"), "--repo", temp, "--json", out, *args]
                result = subprocess.run(cmd, capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(b"report", result.stderr)
                self.assertFalse(out.exists())
