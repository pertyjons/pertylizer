"""Malformed-run controls for the EVD-0029 normalizer."""
import json
from pathlib import Path
import unittest
from history_retention_summary import summarize


class SummaryControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.log = Path(__file__).with_name("history-retention-exploratory.txt").read_text()
        cls.line = next(line for line in cls.log.splitlines() if line.startswith("HISTORY_RETENTION "))

    def test_complete_run_has_all_coordinates(self):
        result = summarize(self.log)
        self.assertEqual(len(result["rows"]), 27)
        self.assertEqual(result["repetitions"], 3)

    def test_missing_observation_refuses(self):
        with self.assertRaisesRegex(ValueError, "repetitions"):
            summarize(self.log.replace(self.line + "\n", "", 1))

    def test_duplicate_observation_refuses(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            summarize(self.log + self.line + "\n")

    def test_failed_test_refuses(self):
        with self.assertRaisesRegex(ValueError, "successfully"):
            summarize(self.log.replace("test result: ok.", "test result: FAILED."))

    def test_unknown_observation_field_refuses(self):
        value = json.loads(self.line.removeprefix("HISTORY_RETENTION "))
        value["case"]["observations"][0]["retained_byte"] = 1
        changed = "HISTORY_RETENTION " + json.dumps(value)
        with self.assertRaisesRegex(ValueError, "schema"):
            summarize(self.log.replace(self.line, changed, 1))

    def test_changed_repetition_refuses(self):
        value = json.loads(self.line.removeprefix("HISTORY_RETENTION "))
        value["case"]["observations"][0]["allocations"] += 1
        changed = "HISTORY_RETENTION " + json.dumps(value)
        with self.assertRaisesRegex(ValueError, "nonidentical"):
            summarize(self.log.replace(self.line, changed, 1))

    def test_boolean_byte_value_refuses(self):
        value = json.loads(self.line.removeprefix("HISTORY_RETENTION "))
        value["case"]["observations"][0]["retained_bytes"] = False
        changed = "HISTORY_RETENTION " + json.dumps(value)
        with self.assertRaisesRegex(ValueError, "value"):
            summarize(self.log.replace(self.line, changed, 1))

    def mutate_records(self, prefix, transform):
        lines = []
        for line in self.log.splitlines():
            if line.startswith(prefix):
                value = json.loads(line.removeprefix(prefix))
                transform(value)
                line = prefix + json.dumps(value)
            lines.append(line)
        return "\n".join(lines)

    def test_cycle_growth_control_refuses(self):
        def mutate(value):
            rows = value["case"]["observations"]
            rows[4]["retained_bytes"] += 1
            rows[4]["peak_bytes"] += 1
        log = self.mutate_records("HISTORY_RETENTION ", mutate)
        with self.assertRaisesRegex(ValueError, "cycle control"):
            summarize(log)

    def test_lost_custody_control_refuses(self):
        def mutate(value):
            value["observations"][5]["retained_bytes"] = 8 * 1024 * 1024 - 1
            value["observations"][6]["retained_bytes"] = 8 * 1024 * 1024 - 1
        log = self.mutate_records("HISTORY_ASSET_LIFETIME ", mutate)
        with self.assertRaisesRegex(ValueError, "custody"):
            summarize(log)

    def test_nonidentical_asset_repetitions_refuse(self):
        def mutate(value):
            if value["repetition"] == 1:
                value["observations"][0]["allocations"] += 1
        log = self.mutate_records("HISTORY_ASSET_LIFETIME ", mutate)
        with self.assertRaisesRegex(ValueError, "asset lifetime control"):
            summarize(log)

    def test_log_digest_mismatch_refuses_before_analysis(self):
        import tempfile
        from unittest.mock import patch
        from history_retention_summary import main
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "changed.txt"
            log.write_text(self.log + "extra line\n")
            receipt = Path(__file__).with_name("history-retention-exploratory-source.json")
            with patch("sys.argv", ["summary", str(log), str(receipt)]):
                with self.assertRaisesRegex(ValueError, "digest"):
                    main()
