"""Check instruction discovery and gate selection without compiling Rust."""

from contextlib import redirect_stderr
from io import StringIO
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from scripts import check_workflow as workflow


class InstructionTests(unittest.TestCase):
    def test_missing_root_guide_reports_errors_and_continues(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "plans").mkdir()
            (root / "plans/README.md").touch()
            (root / "plans/example.md").write_text("# Missing status")
            errors = StringIO()
            with patch.object(workflow.docs, "REPO_ROOT", root), redirect_stderr(errors):
                self.assertEqual(workflow.main(), 1)
            self.assertIn("CLAUDE.md: expected a regular instruction file", errors.getvalue())
            self.assertIn("example.md: missing status", errors.getvalue())

    def test_links_must_point_to_local_guide(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            (folder / "CLAUDE.md").write_text("Guide")
            (folder / "AGENTS.md").symlink_to("CLAUDE.md")
            errors = []
            workflow.check_instructions(folder, errors)
            self.assertEqual(len(errors), 1)
            (folder / "GEMINI.md").symlink_to("CLAUDE.md")
            errors.clear()
            workflow.check_instructions(folder, errors)
            self.assertEqual(errors, [])

    def test_plan_header(self):
        for text in ("## Status\n\nProposed", "> **Status:** Completed", "- **Status:** Draft"):
            self.assertTrue(workflow.has_status(text))
        for text in ("## Status\n\n## Scope", "```\n**Status:** Demo\n```", "**Status:** "):
            self.assertFalse(workflow.has_status(text))


class GateTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.bin = Path(temp.name)
        for name in ("cargo", "python3"):
            stub = self.bin / name
            stub.write_text('#!/bin/bash\necho "${0##*/} $*"\nexit "${STUB_EXIT:-0}"\n')
            stub.chmod(0o755)
        self.root = Path(__file__).resolve().parents[1]

    def gate(self, *args, fail=0, expected=0):
        result = subprocess.run(
            [self.root / "scripts/gate.sh", *args], cwd=self.bin,
            env=dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}", STUB_EXIT=str(fail)),
            capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, expected, result.stderr)
        return result.stdout.splitlines()

    def test_reject_arguments_before_running(self):
        for args in ((), ("bad",), ("core",), ("full", "json")):
            self.assertEqual(self.gate(*args, expected=2), [])

    def test_stop_on_failure(self):
        self.assertEqual(len(self.gate("full", fail=7, expected=7)), 1)

    def test_commands_match_documentation(self):
        guide = (self.root / "docs/workflow/gates.md").read_text()
        for profile, heading in (
            ("docs", "Fast Core V2 documentation gate"),
            ("evidence", "Core V2 evidence gate"),
            ("studio", "Targeted Rust gate"),
            ("v2", "V2 gate"),
            ("json", "JSON feature-union matrix gate"),
            ("full", "Complete repository gate"),
        ):
            with self.subTest(profile=profile):
                block = guide.split(f"\n## {heading}\n")[1].split("```bash\n")[1].split("```")[0]
                if profile == "studio":
                    block = block.replace("<pkg1> [-p <pkg2> ...]", "pertylizer-studio")
                self.assertEqual(self.gate(profile), block.splitlines())

    def test_isolated_matrix(self):
        for profile in ("docs", "evidence", "studio", "v2", "ci-studio", "full"):
            commands = self.gate(profile)
            self.assertTrue(commands)
            self.assertFalse(any("--ignored" in command for command in commands))
