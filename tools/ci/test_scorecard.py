import json
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch

import oss_scorecard
import scorecard


class ScorecardTest(unittest.TestCase):
    @patch("oss_scorecard.fetch")
    @patch("oss_scorecard.subprocess.check_output", return_value="detekt.jar")
    def test_parallel_reports_are_isolated_and_fail_closed(self, jar, fetch):
        def unpack(work, name):
            root = work / name
            source = root / "libraries/designsystem/src/main"
            source.mkdir(parents=True)
            (source / "File.kt").write_text("class Original")
            return root

        def source_reports(source, work, detekt):
            started.set()
            self.assertTrue(changed.wait(5))
            self.assertEqual((source / "File.kt").read_text(), "class Original")
            if failure == "source":
                raise ValueError("source")

        def android_report(root, module, variant, work, binary):
            self.assertTrue(started.wait(5))
            (root / module / "src/main/File.kt").write_text("class Generated")
            changed.set()
            if failure == "android":
                raise ValueError("android")

        with patch.multiple(oss_scorecard, unpack=unpack, source_reports=source_reports, android_report=android_report):
            for failure in ("source", "android", None):
                started, changed = threading.Event(), threading.Event()
                with self.subTest(failure=failure), tempfile.TemporaryDirectory() as temp:
                    if failure:
                        with self.assertRaisesRegex(ValueError, failure):
                            oss_scorecard.generate("element", Path(temp), "binary")
                    else:
                        self.assertEqual(oss_scorecard.generate("element", Path(temp), "binary"), Path(temp) / "source")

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
