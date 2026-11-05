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

class CommittedSourceControls(unittest.TestCase):
    def test_modified_dependency_refuses(self):
        import tempfile
        from unittest.mock import patch
        from collect_history_retention import require_committed_sources
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source.rs"
            source.write_bytes(b"modified")
            with patch("collect_history_retention.ROOT", root), patch(
                "collect_history_retention.subprocess.check_output", return_value=b"committed"
            ):
                with self.assertRaisesRegex(ValueError, "differs"):
                    require_committed_sources([source], "revision")

    def test_identical_committed_dependency_passes(self):
        import tempfile
        from unittest.mock import patch
        from collect_history_retention import require_committed_sources
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source.rs"
            source.write_bytes(b"committed")
            with patch("collect_history_retention.ROOT", root), patch(
                "collect_history_retention.subprocess.check_output", return_value=b"committed"
            ):
                require_committed_sources([source], "revision")

class CommittedCollectionControls(unittest.TestCase):
    def collect(self, *, changed_head=False, changed_source=False):
        import contextlib
        import io
        import tempfile
        from unittest.mock import patch
        import collect_history_retention as collector
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source.rs"
            source.write_text("source")
            old_log = root / "history-retention-exploratory.txt"
            old_log.write_text("unchanged exploratory log")
            def check_output(command, **kwargs):
                if command[:3] == ["git", "rev-parse", "HEAD"]:
                    return ("b" if changed_head and checks.call_count == 2 else "a") * 40
                return "test environment"
            def run(command, **kwargs):
                self.assertEqual(checks.call_count, 1)
                from types import SimpleNamespace
                kwargs["stdout"].write("collected observations")
                return SimpleNamespace(returncode=0)
            def check_sources(paths, revision):
                if changed_source and checks.call_count == 2:
                    raise ValueError("changed measured source")
            with patch.object(collector, "ROOT", root), patch.object(collector, "HERE", root), patch.object(
                collector, "source_paths", return_value={source}
            ), patch.object(collector, "require_committed_sources", side_effect=check_sources) as checks, patch.object(
                collector.subprocess, "check_output", side_effect=check_output
            ), patch.object(collector.subprocess, "run", side_effect=run), patch(
                "sys.argv", ["collect", "--committed"]
            ), contextlib.redirect_stdout(io.StringIO()):
                if changed_head or changed_source:
                    with self.assertRaisesRegex(ValueError, "HEAD changed|changed measured source"):
                        collector.main()
                    self.assertFalse((root / "history-retention-committed-source.json").exists())
                    self.assertEqual((root / "history-retention-committed.txt").read_text(), "collected observations")
                else:
                    self.assertEqual(collector.main(), 0)
                    receipt = json.loads((root / "history-retention-committed-source.json").read_text())
                    self.assertEqual(receipt["source_revision"], "a" * 40)
                    self.assertEqual(receipt["head"], "a" * 40)
                    self.assertTrue(receipt["source_unchanged"])
                    self.assertEqual((root / "history-retention-committed.txt").read_text(), "collected observations")
                self.assertEqual(checks.call_count, 2)
                self.assertEqual(old_log.read_text(), "unchanged exploratory log")

    def test_committed_collection_checks_twice_and_preserves_exploration(self):
        self.collect()

    def test_head_change_after_collection_refuses(self):
        self.collect(changed_head=True)

    def test_source_change_after_collection_refuses(self):
        self.collect(changed_source=True)


class CommittedSummaryControls(unittest.TestCase):
    def normalize(self, **overrides):
        import contextlib
        import io
        import tempfile
        from unittest.mock import patch
        from history_retention_summary import main
        base = Path(__file__).parent
        receipt = json.loads((base / "history-retention-exploratory-source.json").read_text())
        receipt.update(status="committed-source observation; acceptance requires independent review",
                       source_revision="a" * 40, head="a" * 40)
        receipt.update(overrides)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "source.json"
            path.write_text(json.dumps(receipt))
            output = io.StringIO()
            with patch("sys.argv", ["summary", str(base / "history-retention-exploratory.txt"), str(path)]), contextlib.redirect_stdout(output):
                main()
            return json.loads(output.getvalue())

    def test_valid_committed_observation_retains_revision_without_acceptance(self):
        report = self.normalize()
        self.assertEqual(report["source_revision"], "a" * 40)
        self.assertIn("acceptance requires independent review", report["status"])

    def test_bad_committed_revision_refuses(self):
        for revision in [None, "bad", "z" * 40]:
            with self.subTest(revision=revision), self.assertRaisesRegex(ValueError, "provenance"):
                self.normalize(source_revision=revision)

    def test_committed_head_mismatch_refuses(self):
        with self.assertRaisesRegex(ValueError, "provenance"):
            self.normalize(head="b" * 40)

    def test_committed_status_mismatch_refuses(self):
        with self.assertRaisesRegex(ValueError, "provenance"):
            self.normalize(status="exploratory; no acceptance evidence")
