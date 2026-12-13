#!/usr/bin/env python3
"""Regression tests for the Core V2 documentation checker."""

from __future__ import annotations

import importlib.util
import hashlib
import runpy
import subprocess
import tempfile
import unittest
from contextlib import ExitStack
from pathlib import Path
from unittest import mock


SCRIPT = Path(__file__).with_name("check_v2_docs.py")
SPEC = importlib.util.spec_from_file_location("check_v2_docs", SCRIPT)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError(f"cannot load {SCRIPT}")
CHECKER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKER)


class StudioCoverageTests(unittest.TestCase):
    def test_workspace_plan_covers_gui_inventory_once(self) -> None:
        studio = SCRIPT.resolve().parents[1] / "crates/pertylizer-studio"
        coverage = runpy.run_path(str(studio / "check_workspace_coverage.py"))
        ledger = coverage["LEDGER"].read_text(encoding="utf-8")
        plan = coverage["PLAN"].read_text(encoding="utf-8")
        check = coverage["check"]
        self.assertEqual(
            check(ledger, plan),
            {"GUI": 9, "GUI action": 7, "GUI route": 23, "GUI workflow": 197},
        )
        for invalid in ("", plan + "\n" + plan):
            with self.assertRaises(ValueError):
                check(ledger, invalid)


class DocumentationCheckerTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary_directory.cleanup)
        self.root = Path(self.temporary_directory.name)
        self.v2_root = self.root / "plans" / "v2"
        self.v2_root.mkdir(parents=True)
        self.old_repo_root = CHECKER.REPO_ROOT
        self.old_v2_root = CHECKER.V2_ROOT
        CHECKER.REPO_ROOT = self.root
        CHECKER.V2_ROOT = self.v2_root
        self.addCleanup(self.restore_roots)

    def restore_roots(self) -> None:
        CHECKER.REPO_ROOT = self.old_repo_root
        CHECKER.V2_ROOT = self.old_v2_root

    def write(self, relative: str, text: str) -> Path:
        path = self.v2_root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def write_pertylizer_manifest(self, dependency: str = "cpal = { workspace = true }") -> Path:
        manifest = self.root / "crates/pertylizer/Cargo.toml"
        manifest.parent.mkdir(parents=True, exist_ok=True)
        manifest.write_text(f"{dependency}\n", encoding="utf-8")
        (self.root / "Cargo.lock").write_text(
            '[[package]]\nname = "cpal"\nversion = "0.18.2"\n',
            encoding="utf-8",
        )
        return manifest

    def test_evidence_simulator_is_opt_in(self) -> None:
        self.assertFalse(CHECKER.parse_args([]).evidence)
        self.assertTrue(CHECKER.parse_args(["--evidence"]).evidence)
        ordinary_checks = (
            "check_control_plane",
            "check_links",
            "check_decision_index",
            "check_evidence_ids",
            "check_evidence_harnesses",
            "check_clock_observability",
            "check_clock_interval_fit",
            "check_software_qualification_controls",
            "check_evidence_dependency_pins",
            "check_midi_evidence_controls",
            "check_midi_evidence_dependencies",
            "check_spec_prefixes",
            "check_inventory_coverage",
            "check_active_document_width",
            "check_derived_source_citations",
        )
        with ExitStack() as stack:
            for check in ordinary_checks:
                stack.enter_context(mock.patch.object(CHECKER, check))
            simulator = stack.enter_context(
                mock.patch.object(CHECKER, "check_evidence_simulators")
            )
            retained_audit = stack.enter_context(
                mock.patch.object(CHECKER, "check_retained_f7_audit")
            )
            stack.enter_context(mock.patch("builtins.print"))
            self.assertEqual(CHECKER.main([]), 0)
            simulator.assert_not_called()
            retained_audit.assert_not_called()
            self.assertEqual(CHECKER.main(["--evidence"]), 0)
            simulator.assert_called_once()
            retained_audit.assert_called_once()

    def test_retained_f7_audit_requires_both_inputs(self) -> None:
        errors: list[str] = []
        CHECKER.check_retained_f7_audit(errors)
        self.assertEqual(
            errors,
            [
                f"{CHECKER.EVD_0016_F7_AUDIT}: required retained F7 audit input is missing",
                f"{CHECKER.EVD_0016_F7_ARTIFACT}: required retained F7 audit input is missing",
            ],
        )

    def test_clock_observability_requires_both_control_files(self) -> None:
        errors: list[str] = []
        CHECKER.check_clock_observability(errors)
        self.assertEqual(len(errors), 2)
        self.assertTrue(all("required clock observability control is missing" in e for e in errors))

    def test_software_qualification_controls_are_mandatory_and_run_the_named_suite(self) -> None:
        errors: list[str] = []
        CHECKER.check_software_qualification_controls(errors)
        self.assertEqual(len(errors), 2)
        scripts = self.root / "scripts"
        scripts.mkdir()
        for name in ("run_v2_software_qualification.py", "test_run_v2_software_qualification.py"):
            (scripts / name).write_text("", encoding="utf-8")
        for code, summary in ((0, "Ran 10 tests\nOK"), (1, "failure"), (0, "Ran 0 tests")):
            errors = []
            with mock.patch.object(CHECKER.subprocess, "run", return_value=subprocess.CompletedProcess([], code, "", summary)) as run:
                CHECKER.check_software_qualification_controls(errors)
            self.assertIn("scripts.test_run_v2_software_qualification", run.call_args.args[0])
            self.assertEqual(bool(errors), code != 0 or summary.startswith("Ran 0 tests"))

    def test_interval_fit_controls_are_required_and_use_their_own_nonempty_suite(self) -> None:
        errors: list[str] = []
        CHECKER.check_clock_interval_fit(errors)
        self.assertEqual(len(errors), 2)
        scripts = self.root / "scripts"
        scripts.mkdir()
        for name in ("clock_interval_fit.py", "test_clock_interval_fit.py"):
            (scripts / name).write_text("", encoding="utf-8")
        for code, summary, expected in ((1, "failed", "controls failed"), (0, "Ran 0 tests", "nonempty"),
                                        (0, "Ran 20 tests\nOK", None),
                                        (0, "Ran 20 tests\nOK (skipped=20)", "skipped required"),
                                        (0, "Ran 20 tests\nOK (skipped=1)", "skipped required"),
                                        (0, "Ran 20 tests\nOK (expected failures=1)", "skipped required")):
            errors = []
            with mock.patch.object(CHECKER.subprocess, "run", return_value=subprocess.CompletedProcess([], code, "", summary)) as run:
                CHECKER.check_clock_interval_fit(errors)
            self.assertIn("scripts.test_clock_interval_fit", run.call_args.args[0])
            if expected is None:
                self.assertEqual(errors, [])
            else:
                self.assertEqual(len(errors), 1)
                self.assertIn(expected, errors[0])

    def test_clock_observability_propagates_failure_and_rejects_empty_suite(self) -> None:
        scripts = self.root / "scripts"
        scripts.mkdir()
        for name in ("clock_observability.py", "test_clock_observability.py"):
            (scripts / name).write_text("", encoding="utf-8")
        for code, stderr, expected in (
            (1, "mutation failed", "controls failed"),
            (0, "Ran 0 tests", "nonempty test summary"),
            (0, "OK", "nonempty test summary"),
            (0, "Ran 9 tests\nOK", None),
            (0, "Ran 9 tests\nOK (skipped=9)", "skipped required"),
        ):
            with self.subTest(code=code, stderr=stderr):
                errors: list[str] = []
                result = subprocess.CompletedProcess([], code, "", stderr)
                with mock.patch.object(CHECKER.subprocess, "run", return_value=result):
                    CHECKER.check_clock_observability(errors)
                if expected is None:
                    self.assertEqual(errors, [])
                else:
                    self.assertEqual(len(errors), 1)
                    self.assertIn(expected, errors[0])

    def test_retained_f7_audit_accepts_only_recorded_populations(self) -> None:
        for relative in (CHECKER.EVD_0016_F7_AUDIT, CHECKER.EVD_0016_F7_ARTIFACT):
            path = self.root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fixture", encoding="utf-8")
        record = self.write(
            "evidence/phase-03/EVD-0016-host-time-mapping.md",
            "## Retained Linux fixed-buffer diagnostic, 2026-09-26\n"
            "| Direction | Callbacks | Bridges | Backward | Xruns | Losses |\n"
            "|---|---:|---:|---:|---:|---:|\n"
            "| Input | 12,515 | 1,010 | 315 | 8,898 | 0 |\n"
            "| Output | 16,838 | 1,010 | 127 | 6,472 | 0 |\n",
        )
        complete = subprocess.CompletedProcess(
            [], 0, CHECKER.EVD_0016_F7_AUDIT_SUCCESS, ""
        )
        with mock.patch.object(CHECKER.subprocess, "run", return_value=complete):
            errors: list[str] = []
            CHECKER.check_retained_f7_audit(errors)
        self.assertEqual(errors, [])

        changed = subprocess.CompletedProcess([], 0, "different populations\n", "")
        with mock.patch.object(CHECKER.subprocess, "run", return_value=changed):
            CHECKER.check_retained_f7_audit(errors)
        self.assertEqual(
            errors,
            [f"{CHECKER.EVD_0016_F7_AUDIT}: retained audit populations changed"],
        )

        record.write_text(record.read_text().replace("16,838", "16,839"))
        with mock.patch.object(CHECKER.subprocess, "run", return_value=complete):
            errors = []
            CHECKER.check_retained_f7_audit(errors)
        self.assertEqual(
            errors,
            [f"{CHECKER.EVD_0016_RECORD}: F7 table differs from retained audit"],
        )

        failed = subprocess.CompletedProcess([], 1, "", "bad row")
        with mock.patch.object(CHECKER.subprocess, "run", return_value=failed):
            errors = []
            CHECKER.check_retained_f7_audit(errors)
        self.assertEqual(
            errors,
            [f"{CHECKER.EVD_0016_F7_AUDIT}: retained audit failed: bad row"],
        )

    def test_identity_coverage_failure_reaches_documentation_gate(self) -> None:
        def completed(command, **kwargs):
            failed = command[-1] == "scripts/check_identity_coverage.py"
            return subprocess.CompletedProcess(command, int(failed), "", "changed declaration" if failed else "")

        with mock.patch.object(CHECKER.subprocess, "run", side_effect=completed) as run:
            errors: list[str] = []
            CHECKER.check_inventory_coverage(errors)
        self.assertEqual(errors, ["identity coverage failed: changed declaration"])
        self.assertTrue(any("scripts/test_check_identity_coverage.py" in call.args[0]
                            for call in run.call_args_list))

    def test_capability_failures_reach_gate_and_controls_precede_baseline(self) -> None:
        def completed(command, **kwargs):
            failed = command[-1] == "scripts/check_capability_coverage.py"
            return subprocess.CompletedProcess(command, int(failed), "", "uncovered registration" if failed else "")

        with mock.patch.object(CHECKER.subprocess, "run", side_effect=completed) as run:
            errors: list[str] = []
            CHECKER.check_inventory_coverage(errors)
        self.assertEqual(errors, ["registered capability census failed: uncovered registration"])
        commands = [call.args[0][-1] for call in run.call_args_list]
        self.assertLess(commands.index("scripts/test_check_capability_coverage.py"),
                        commands.index("scripts/check_capability_coverage.py"))

    def test_module_parameter_field_failures_reach_documentation_gate(self) -> None:
        for failing, label in [("scripts/check_module_parameter_fields.py", "typed module parameter fields"),
                               ("scripts/test_check_module_parameter_fields.py", "module parameter field controls")]:
            def completed(command, **kwargs):
                return subprocess.CompletedProcess(command, int(command[-1] == failing), "", "uncovered typed field")

            with self.subTest(failing=failing), mock.patch.object(CHECKER.subprocess, "run", side_effect=completed) as run:
                errors: list[str] = []
                CHECKER.check_inventory_coverage(errors)
                self.assertEqual(errors, [f"{label} failed: uncovered typed field"])
                commands = [call.args[0][-1] for call in run.call_args_list]
                self.assertLess(commands.index("scripts/test_check_module_parameter_fields.py"),
                                commands.index("scripts/check_module_parameter_fields.py"))

    def test_note_mod_graph_field_failures_reach_documentation_gate(self) -> None:
        for failing, label in [("scripts/check_note_mod_graph_fields.py", "note/mod graph field addresses"),
                               ("scripts/test_check_note_mod_graph_fields.py", "note/mod graph field controls")]:
            def completed(command, **kwargs):
                return subprocess.CompletedProcess(command, int(command[-1] == failing), "", "uncovered graph field")

            with self.subTest(failing=failing), mock.patch.object(CHECKER.subprocess, "run", side_effect=completed) as run:
                errors: list[str] = []
                CHECKER.check_inventory_coverage(errors)
                self.assertEqual(errors, [f"{label} failed: uncovered graph field"])
                commands = [call.args[0][-1] for call in run.call_args_list]
                self.assertLess(commands.index("scripts/test_check_note_mod_graph_fields.py"),
                                commands.index("scripts/check_note_mod_graph_fields.py"))

    def test_project_source_field_failures_reach_documentation_gate(self) -> None:
        for failing, label in [("scripts/check_project_source_fields.py", "project source field routes"),
                               ("scripts/test_check_project_source_fields.py", "project source field controls")]:
            def completed(command, **kwargs):
                return subprocess.CompletedProcess(command, int(command[-1] == failing), "", "uncovered project field")
            with self.subTest(failing=failing), mock.patch.object(CHECKER.subprocess, "run", side_effect=completed) as run:
                errors: list[str] = []
                CHECKER.check_inventory_coverage(errors)
                self.assertEqual(errors, [f"{label} failed: uncovered project field"])
                commands = [call.args[0][-1] for call in run.call_args_list]
                self.assertLess(commands.index("scripts/test_check_project_source_fields.py"),
                                commands.index("scripts/check_project_source_fields.py"))

    def test_same_document_fragments_are_checked(self) -> None:
        self.write(
            "README.md",
            "# Real heading\n\n[valid](#real-heading)\n[invalid](#missing-heading)\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(
            errors,
            ["plans/v2/README.md: missing link fragment: #missing-heading"],
        )

    def test_heading_slug_matches_github_whitespace_behavior(self) -> None:
        heading = "Phase 0A — baseline and render contracts"
        self.assertEqual(
            CHECKER.heading_slug(heading),
            "phase-0a--baseline-and-render-contracts",
        )

    def test_generated_heading_slugs_share_one_collision_namespace(self) -> None:
        anchors = CHECKER.markdown_anchors("# Foo\n# Foo-1\n# Foo\n")
        self.assertEqual(anchors, {"foo", "foo-1", "foo-2"})

    def test_fenced_links_and_headings_are_not_scanned(self) -> None:
        source = self.write(
            "README.md",
            "# Repeated\n\n```markdown\n# Repeated\n[example](missing.md)\n```\n\n"
            "[second](#repeated-1)\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(
            errors,
            [f"{source.relative_to(self.root)}: missing link fragment: #repeated-1"],
        )

    def test_fenced_blocks_inside_markdown_containers_are_not_scanned(self) -> None:
        self.write(
            "README.md",
            "> ```markdown\n> [quoted](missing-quoted.md)\n> # Quoted heading\n> ```\n\n"
            "10. ```markdown\n    [listed](missing-listed.md)\n    # Listed heading\n    ```\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(errors, [])

    def test_fence_on_a_list_continuation_line_is_not_scanned(self) -> None:
        self.write(
            "README.md",
            "10. Item\n\n    ```markdown\n    [listed](missing-listed.md)\n"
            "    # Listed heading\n    ```\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(errors, [])

    def test_reference_links_support_spaces_and_empty_self_targets(self) -> None:
        self.write("target with spaces.md", "# Section one\n")
        self.write(
            "README.md",
            "[full][target]\n[collapsed][]\n[self][]\n\n"
            "[target]: <target with spaces.md#section-one>\n"
            "[collapsed]: <target with spaces.md>\n"
            "[self]: <>\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(errors, [])

    def test_inline_code_link_syntax_is_not_scanned(self) -> None:
        self.write(
            "README.md",
            "Use `[example](not-a-file.md)` to demonstrate inline link syntax.\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(errors, [])

    def test_escaped_backticks_do_not_hide_a_real_link(self) -> None:
        self.write(
            "README.md",
            "\\` [real](missing.md) \\`\n",
        )
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(
            errors,
            ["plans/v2/README.md: missing link target: missing.md"],
        )

    def test_inline_link_destination_supports_balanced_parentheses(self) -> None:
        self.write("target_(v2).md", "# Target\n")
        self.write("README.md", "[target](target_(v2).md)\n")
        errors: list[str] = []
        CHECKER.check_links(errors)
        self.assertEqual(errors, [])

    def test_width_check_ignores_fenced_code_inside_a_blockquote(self) -> None:
        self.write(
            "README.md",
            "> ```text\n> " + ("x" * 140) + "\n> ```\n",
        )
        errors: list[str] = []
        CHECKER.check_active_document_width(errors)
        self.assertEqual(errors, [])

    def test_missing_control_plane_files_are_diagnostics_not_exceptions(self) -> None:
        errors: list[str] = []
        CHECKER.check_control_plane(errors)
        self.assertEqual(len(errors), 7)
        self.assertIn("plans/v2/ADR.md: required control-plane file is missing", errors)
        self.assertIn(
            "plans/v2/WORKING-AGREEMENT.md: required control-plane file is missing",
            errors,
        )

        CHECKER.check_decision_index(errors)
        self.assertEqual(len(errors), 7)

    def test_record_and_register_status_must_match(self) -> None:
        self.write(
            "ADR.md",
            "| ID | Topic | Status | Phase | Record | Note |\n"
            "|---|---|---|---|---|---|\n"
            "| ADR-0001 | Example | Proposed | 1 | [ADR](decisions/ADR-0001-example.md) | — |\n",
        )
        self.write(
            "decisions/ADR-0001-example.md",
            "# ADR-0001: Example\n\n| Field | Value |\n|---|---|\n| ID | ADR-0001 |\n"
            "| Status | Accepted |\n",
        )
        errors: list[str] = []
        CHECKER.check_decision_index(errors)
        self.assertIn(
            "plans/v2/ADR.md: ADR-0001 status Proposed does not match record status Accepted",
            errors,
        )

    def test_active_document_set_covers_all_specs_glossary_and_readmes(self) -> None:
        expected = {
            self.write("glossary.md", "# Glossary\n"),
            self.write("specs/spec-first.md", "# First\n"),
            self.write("specs/spec-second.md", "# Second\n"),
            self.write("evidence/README.md", "# Evidence\n"),
            self.write("inventories/README.md", "# Inventories\n"),
            self.write("evidence/nested/README.md", "# Nested evidence\n"),
        }
        self.assertTrue(expected.issubset(set(CHECKER.active_documents())))

    def test_source_line_citations_are_checked_in_the_active_set(self) -> None:
        self.write("NOW.md", "Current behavior is in `state.rs:123`.\n")
        errors: list[str] = []
        CHECKER.check_derived_source_citations(errors)
        self.assertEqual(
            errors,
            ["plans/v2/NOW.md:1: active derived document copies a source-line citation"],
        )

    def test_evidence_harness_self_test_failure_is_reported(self) -> None:
        analyzer = self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            "import sys\nprint('negative control failed', file=sys.stderr)\n"
            "raise SystemExit(1)\n",
        )
        errors: list[str] = []
        CHECKER.check_evidence_harnesses(errors)
        self.assertEqual(
            errors,
            [
                f"{analyzer.relative_to(self.root)}: self-test failed: "
                "negative control failed"
            ],
        )

    def test_evidence_harness_self_test_success_is_accepted(self) -> None:
        summary = (
            "EVD-0016 analyzer controls passed (legacy and current "
            "single-direction/duplex positives + 30 classified mutations + "
            "2 F4 negative outcomes + RealtimeDenied warning + release coverage + "
            "15 endpoint cases)."
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            f"print({summary!r})\n",
        )
        errors: list[str] = []
        CHECKER.check_evidence_harnesses(errors)
        self.assertEqual(errors, [])

    def test_missing_evidence_harness_does_not_pass_vacuously(self) -> None:
        errors: list[str] = []
        CHECKER.check_evidence_harnesses(errors)
        self.assertEqual(
            errors,
            [
                "plans/v2/evidence/phase-03/evd_0016_analyse.py: "
                "required evidence self-test is missing"
            ],
        )

    def test_zero_exit_without_control_summary_is_rejected(self) -> None:
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            "print('not the declared controls')\n",
        )
        errors: list[str] = []
        CHECKER.check_evidence_harnesses(errors)
        self.assertEqual(
            errors,
            [
                "plans/v2/evidence/phase-03/evd_0016_analyse.py: "
                "self-test omitted its control summary"
            ],
        )

    def test_evidence_simulator_control_success_is_accepted(self) -> None:
        simulator = self.root / CHECKER.EVD_0016_SIMULATOR
        simulator.parent.mkdir(parents=True)
        simulator.write_text("fn main() {}\n", encoding="utf-8")
        output = "matrix output\n"
        digest = hashlib.sha256(output.encode()).hexdigest()
        self.write(
            "evidence/phase-03/EVD-0016-host-time-mapping.md",
            f"The provisional simulator CSV has SHA-256\n`{digest}`.\n",
        )
        completed = subprocess.CompletedProcess(
            [], 0, stdout=output.encode(), stderr=b""
        )
        with mock.patch.object(CHECKER.subprocess, "run", return_value=completed):
            errors: list[str] = []
            CHECKER.check_evidence_simulators(errors)
        self.assertEqual(errors, [])

    def test_evidence_simulator_control_failure_is_reported(self) -> None:
        simulator = self.root / CHECKER.EVD_0016_SIMULATOR
        simulator.parent.mkdir(parents=True)
        simulator.write_text("fn main() {}\n", encoding="utf-8")
        completed = subprocess.CompletedProcess(
            [], 1, stdout=b"", stderr=b"F1 failed"
        )
        with mock.patch.object(CHECKER.subprocess, "run", return_value=completed):
            errors: list[str] = []
            CHECKER.check_evidence_simulators(errors)
        self.assertEqual(
            errors,
            [f"{CHECKER.EVD_0016_SIMULATOR}: control run failed: F1 failed"],
        )

    def test_missing_evidence_simulator_does_not_pass_vacuously(self) -> None:
        errors: list[str] = []
        CHECKER.check_evidence_simulators(errors)
        self.assertEqual(
            errors,
            [f"{CHECKER.EVD_0016_SIMULATOR}: required evidence simulator is missing"],
        )

    def test_missing_cargo_is_reported_as_a_simulator_diagnostic(self) -> None:
        simulator = self.root / CHECKER.EVD_0016_SIMULATOR
        simulator.parent.mkdir(parents=True)
        simulator.write_text("fn main() {}\n", encoding="utf-8")
        with mock.patch.object(
            CHECKER.subprocess,
            "run",
            side_effect=FileNotFoundError("cargo not found"),
        ):
            errors: list[str] = []
            CHECKER.check_evidence_simulators(errors)
        self.assertEqual(
            errors,
            [
                f"{CHECKER.EVD_0016_SIMULATOR}: cannot execute control: "
                "cargo not found"
            ],
        )

    def test_stale_evidence_simulator_digest_is_reported(self) -> None:
        simulator = self.root / CHECKER.EVD_0016_SIMULATOR
        simulator.parent.mkdir(parents=True)
        simulator.write_text("fn main() {}\n", encoding="utf-8")
        stale = "0" * 64
        self.write(
            "evidence/phase-03/EVD-0016-host-time-mapping.md",
            f"The provisional simulator CSV has SHA-256\n`{stale}`.\n",
        )
        completed = subprocess.CompletedProcess(
            [], 0, stdout=b"matrix output\n", stderr=b""
        )
        observed = hashlib.sha256(completed.stdout).hexdigest()
        with mock.patch.object(CHECKER.subprocess, "run", return_value=completed):
            errors: list[str] = []
            CHECKER.check_evidence_simulators(errors)
        self.assertEqual(
            errors,
            [
                f"{CHECKER.EVD_0016_RECORD}: simulator SHA-256 is stale "
                f"(recorded {stale}, observed {observed})"
            ],
        )

    def test_missing_simulator_record_is_reported(self) -> None:
        simulator = self.root / CHECKER.EVD_0016_SIMULATOR
        simulator.parent.mkdir(parents=True)
        simulator.write_text("fn main() {}\n", encoding="utf-8")
        completed = subprocess.CompletedProcess([], 0, stdout=b"matrix\n", stderr=b"")
        with mock.patch.object(CHECKER.subprocess, "run", return_value=completed):
            errors: list[str] = []
            CHECKER.check_evidence_simulators(errors)
        self.assertEqual(len(errors), 1)
        self.assertIn("cannot read simulator digest", errors[0])

    def test_missing_simulator_digest_is_reported(self) -> None:
        simulator = self.root / CHECKER.EVD_0016_SIMULATOR
        simulator.parent.mkdir(parents=True)
        simulator.write_text("fn main() {}\n", encoding="utf-8")
        self.write(
            "evidence/phase-03/EVD-0016-host-time-mapping.md",
            "No simulator digest here.\n",
        )
        completed = subprocess.CompletedProcess([], 0, stdout=b"matrix\n", stderr=b"")
        with mock.patch.object(CHECKER.subprocess, "run", return_value=completed):
            errors: list[str] = []
            CHECKER.check_evidence_simulators(errors)
        self.assertEqual(
            errors,
            [f"{CHECKER.EVD_0016_RECORD}: expected one simulator SHA-256"],
        )

    def test_evidence_cpal_version_must_match_requirement_and_lock(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18.3", features = ["realtime"] }\n',
            encoding="utf-8",
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.2"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(
            errors,
            [
                "EVD-0016 CPAL version declarations disagree: "
                "workspace CPAL dependency requirement=0.18.3, "
                "resolved CPAL dependency=0.18.2, "
                "EVD-0016 probe CPAL version=0.18.2, "
                "EVD-0016 analyzer CPAL version=0.18.2"
            ],
        )

    def test_matching_evidence_cpal_versions_are_accepted(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18.2", features = ["realtime"] }\n',
            encoding="utf-8",
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.2"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(errors, [])

    def test_resolved_cpal_update_requires_new_evidence_versions(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18.2", features = ["realtime"] }\n',
            encoding="utf-8",
        )
        (self.root / "Cargo.lock").write_text(
            '[[package]]\nname = "cpal"\nversion = "0.18.3"\n',
            encoding="utf-8",
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.2"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(
            errors,
            [
                "EVD-0016 CPAL version declarations disagree: "
                "workspace CPAL dependency requirement=0.18.2, "
                "resolved CPAL dependency=0.18.3, "
                "EVD-0016 probe CPAL version=0.18.2, "
                "EVD-0016 analyzer CPAL version=0.18.2"
            ],
        )

    def test_broad_evidence_cpal_requirement_is_rejected(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18", features = ["realtime"] }\n',
            encoding="utf-8",
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.2"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(
            errors,
            [
                "EVD-0016 CPAL version declarations disagree: "
                "workspace CPAL dependency requirement=0.18, "
                "resolved CPAL dependency=0.18.2, "
                "EVD-0016 probe CPAL version=0.18.2, "
                "EVD-0016 analyzer CPAL version=0.18.2"
            ],
        )

    def test_version_disagreement_is_reported_when_requirement_is_missing(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = "0.18.2"\n',
            encoding="utf-8",
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True, exist_ok=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.3"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(
            errors,
            [
                "Cargo.toml: expected one workspace CPAL dependency requirement declaration",
                "EVD-0016 CPAL version declarations disagree: "
                "resolved CPAL dependency=0.18.2, "
                "EVD-0016 probe CPAL version=0.18.2, "
                "EVD-0016 analyzer CPAL version=0.18.3",
            ],
        )

    def test_missing_probe_version_file_is_reported(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18.2" }\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.2"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(len(errors), 1)
        self.assertIn(
            "cannot read EVD-0016 probe CPAL version",
            errors[0],
        )

    def test_member_must_inherit_the_workspace_cpal_pin(self) -> None:
        self.write_pertylizer_manifest('cpal = "0.18.2"')
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18.2" }\n', encoding="utf-8"
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True, exist_ok=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n', encoding="utf-8"
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            'CPAL_VERSION = "0.18.2"\n',
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(
            errors,
            [
                "crates/pertylizer/Cargo.toml: expected one CPAL workspace dependency"
            ],
        )

    def test_duplicate_probe_and_missing_analyzer_versions_are_reported(self) -> None:
        self.write_pertylizer_manifest()
        (self.root / "Cargo.toml").write_text(
            'cpal = { version = "0.18.2" }\n', encoding="utf-8"
        )
        probe = self.root / "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs"
        probe.parent.mkdir(parents=True, exist_ok=True)
        probe.write_text(
            'const CPAL_VERSION: &str = "0.18.2";\n' * 2,
            encoding="utf-8",
        )
        self.write(
            "evidence/phase-03/evd_0016_analyse.py",
            "print('no version declaration')\n",
        )
        errors: list[str] = []
        CHECKER.check_evidence_dependency_pins(errors)
        self.assertEqual(
            errors,
            [
                "crates/pertylizer/examples/evd_0016_cpal_timestamps.rs: "
                "expected one EVD-0016 probe CPAL version declaration",
                "plans/v2/evidence/phase-03/evd_0016_analyse.py: "
                "expected one EVD-0016 analyzer CPAL version declaration",
            ],
        )


    MIDI_SUMMARY = "EVD-0016 MIDI analyzer controls passed (52 controls, 0 skipped)."

    def write_midi_controls(self, analyzer: str) -> None:
        self.write("evidence/phase-03/evd_0016_midi_analyse.py", analyzer)
        self.write("evidence/phase-03/evd_0016_midi_synthetic_fixture.jsonl", "{}\n")
        self.write("evidence/phase-03/evd_0016_midi_synthetic_handler_panic_fixture.jsonl", "{}\n")
        self.write("evidence/phase-03/evd_0016_midi_synthetic_pre_binding_panic_fixture.jsonl", "{}\n")

    def test_midi_controls_are_mandatory_and_not_vacuous(self) -> None:
        errors: list[str] = []
        CHECKER.check_midi_evidence_controls(errors)
        self.assertEqual(
            errors,
            [
                f"{CHECKER.EVD_0016_MIDI_ANALYZER}: required MIDI evidence control input is missing",
                f"{CHECKER.EVD_0016_MIDI_FIXTURE}: required MIDI evidence control input is missing",
                f"{CHECKER.EVD_0016_MIDI_HANDLER_PANIC_FIXTURE}: "
                "required MIDI evidence control input is missing",
                f"{CHECKER.EVD_0016_MIDI_PRE_BINDING_PANIC_FIXTURE}: "
                "required MIDI evidence control input is missing",
            ],
        )

    def test_midi_controls_accept_only_the_declared_passing_summary(self) -> None:
        cases = (
            (f"print({self.MIDI_SUMMARY!r})\n", None),
            ("import sys\nprint('mutation survived', file=sys.stderr)\nraise SystemExit(1)\n",
             "self-test failed: mutation survived"),
            ("print('all good')\n", "omitted its control summary"),
            (f"print({self.MIDI_SUMMARY.replace('52', '51')!r})\n", "omitted its control summary"),
            (f"print({self.MIDI_SUMMARY.replace('0 skipped', '1 skipped')!r})\n",
             "omitted its control summary"),
        )
        for analyzer, expected in cases:
            with self.subTest(expected=expected):
                self.write_midi_controls(analyzer)
                errors: list[str] = []
                CHECKER.check_midi_evidence_controls(errors)
                if expected is None:
                    self.assertEqual(errors, [])
                else:
                    self.assertEqual(len(errors), 1)
                    self.assertIn(expected, errors[0])

    def write_midi_dependency_inputs(
        self,
        lock_midir: str = "0.11.0",
        probe_alsa: str = "0.11.0",
        analyzer_rustix: str = "1.1.4",
        member_tables: str = '[target.\'cfg(target_os = "linux")\'.dev-dependencies]\n'
        'alsa = { workspace = true }\nrustix = { workspace = true }\n',
        v2_tables: str = "[dev-dependencies]\nsha2 = { workspace = true }\n",
    ) -> None:
        crates = self.root / "crates"
        (crates / "synth_engine_v2").mkdir(parents=True, exist_ok=True)
        (crates / "synth_engine_v2/Cargo.toml").write_text(v2_tables, encoding="utf-8")
        (crates / "pertylizer").mkdir(parents=True, exist_ok=True)
        (crates / "pertylizer/Cargo.toml").write_text(
            "[dependencies]\nmidir = { workspace = true }\n" + member_tables, encoding="utf-8"
        )
        (self.root / "Cargo.lock").write_text(
            f'[[package]]\nname = "midir"\nversion = "{lock_midir}"\n\n'
            '[[package]]\nname = "alsa"\nversion = "0.11.0"\n\n'
            '[[package]]\nname = "rustix"\nversion = "0.38.44"\n\n'
            '[[package]]\nname = "rustix"\nversion = "1.1.4"\n\n'
            '[[package]]\nname = "pertylizer"\nversion = "0.1.0"\n'
            'dependencies = [\n "alsa",\n "midir",\n "rustix 1.1.4",\n]\n',
            encoding="utf-8",
        )
        model = self.root / CHECKER.EVD_0016_MIDI_MODEL
        model.parent.mkdir(parents=True, exist_ok=True)
        model.write_text(
            'pub(crate) const REVIEWED_MIDIR: &str = "0.11.0";\n'
            f'pub(crate) const REVIEWED_ALSA: &str = "{probe_alsa}";\n'
            'pub(crate) const REVIEWED_RUSTIX: &str = "1.1.4";\n',
            encoding="utf-8",
        )
        self.write(
            "evidence/phase-03/evd_0016_midi_analyse.py",
            'REVIEWED_LIBRARIES = {"midir": "0.11.0", "alsa": "0.11.0", '
            f'"rustix": "{analyzer_rustix}"}}\n',
        )

    def test_midi_dependency_versions_agree_and_edges_stay_dev_only(self) -> None:
        self.write_midi_dependency_inputs()
        errors: list[str] = []
        CHECKER.check_midi_evidence_dependencies(errors)
        self.assertEqual(errors, [])

    def test_midi_dependency_drift_is_reported_per_source(self) -> None:
        for arguments, fragment in (
            ({"lock_midir": "0.11.1"}, "midir versions disagree: resolved=0.11.1, probe=0.11.0"),
            ({"probe_alsa": "0.10.0"}, "alsa versions disagree: resolved=0.11.0, probe=0.10.0"),
            ({"analyzer_rustix": "1.1.5"}, "rustix versions disagree"),
        ):
            with self.subTest(arguments=arguments):
                self.write_midi_dependency_inputs(**arguments)
                errors: list[str] = []
                CHECKER.check_midi_evidence_dependencies(errors)
                self.assertEqual(len(errors), 1)
                self.assertIn(fragment, errors[0])

    def test_native_midi_edges_cannot_reach_the_experimental_crate_or_ship(self) -> None:
        for arguments, fragment in (
            ({"v2_tables": "[dev-dependencies]\nalsa = \"0.11.0\"\n"},
             "synth_engine_v2/Cargo.toml: [dev-dependencies] names alsa"),
            ({"v2_tables": "[target.'cfg(unix)'.dev-dependencies]\nmidir = \"0.11.0\"\n"},
             "[target.cfg(unix).dev-dependencies] names midir"),
            ({"v2_tables": "[build-dependencies]\nrustix = \"1.1.4\"\n"},
             "[build-dependencies] names rustix"),
            ({"member_tables": "alsa = { workspace = true }\n"},
             "pertylizer/Cargo.toml: [dependencies] names alsa"),
            ({"member_tables": "[dev-dependencies]\nrustix = { workspace = true }\n"},
             "[dev-dependencies] names rustix"),
        ):
            with self.subTest(fragment=fragment):
                self.write_midi_dependency_inputs(**arguments)
                errors: list[str] = []
                CHECKER.check_midi_evidence_dependencies(errors)
                self.assertTrue(any(fragment in error for error in errors), errors)

    def test_missing_midi_version_declarations_are_reported(self) -> None:
        self.write_midi_dependency_inputs()
        (self.root / CHECKER.EVD_0016_MIDI_MODEL).write_text("", encoding="utf-8")
        self.write("evidence/phase-03/evd_0016_midi_analyse.py", "")
        errors: list[str] = []
        CHECKER.check_midi_evidence_dependencies(errors)
        self.assertEqual(
            errors,
            [
                f"{CHECKER.EVD_0016_MIDI_MODEL}: expected one reviewed version per MIDI dependency",
                f"{CHECKER.EVD_0016_MIDI_ANALYZER}: expected one reviewed MIDI dependency table",
            ],
        )

if __name__ == "__main__":
    unittest.main()
