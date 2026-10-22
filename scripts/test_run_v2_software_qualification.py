"""Controls for collection refusal, coverage and preservation of failed artifacts."""
import contextlib
import io
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from scripts import run_v2_software_qualification as runner
from scripts import qualification_process


def output_for(arm):
    prefix = f"test fixture::{arm.test} ... "
    if arm.name == "six_producer_load":
        body = "environment os=test\n" + "\n".join(
            f"fixture_sha256=fixture rate={rate} cpu_cost_model=excludes-clears qualification=software-only"
            for rate in sorted(runner.RATES))
    elif arm.name == "mixed_application_load":
        body = "mixed_application_environment " + json.dumps({
            "build": "release", "qualification": "synthetic-software-only"}) + "\n"
        body += "\n".join("mixed_application_load " + json.dumps({"rate_hz": rate})
                          for rate in sorted(runner.RATES))
    elif arm.name == "identity_endurance":
        body = "software_only=true production_qualified=false cycles=65540"
    else:
        body = ""
    return prefix + body + "\nok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 50 filtered out\n"


class OutputTests(unittest.TestCase):
    def test_all_declared_arms_have_distinct_commands_and_validate_libtest_prefix_shape(self):
        self.assertEqual(len({tuple(arm.command()) for arm in runner.ARMS}), 4)
        for arm in runner.ARMS:
            runner.validate_output(arm, output_for(arm))
            self.assertEqual("--release" in arm.command(), arm.ignored)
            self.assertEqual("--ignored" in arm.command(), arm.ignored)

    def test_zero_tests_or_wrong_named_test_cannot_count_as_coverage(self):
        for arm in runner.ARMS:
            for output in [output_for(arm).replace("1 passed", "0 passed"),
                           output_for(arm).replace("1 passed", "2 passed"),
                           output_for(arm).replace("0 ignored", "1 ignored"),
                           output_for(arm).replace(arm.test, "another_test")]:
                with self.assertRaises(ValueError):
                    runner.validate_output(arm, output)

    def test_missing_rate_and_wrong_qualification_scope_are_rejected(self):
        for arm in runner.ARMS[:2]:
            output = output_for(arm)
            with self.assertRaises(ValueError):
                runner.validate_output(arm, "\n".join(line for line in output.splitlines()
                                                     if "192000" not in line))
            with self.assertRaises(ValueError):
                runner.validate_output(arm, output.replace("software-only", "production"))
            with self.assertRaises(ValueError):
                runner.validate_output(arm, output.replace("192000", "96000"))

    def test_non_object_application_records_are_rejected(self):
        arm = runner.ARMS[1]
        output = output_for(arm)
        for line in [line for line in output.splitlines() if line.startswith("mixed_application_load ")]:
            with self.assertRaises(ValueError):
                runner.validate_output(arm, output.replace(line, "mixed_application_load null"))


class CollectionTests(unittest.TestCase):
    def collect(self, path, *, failure=False, changed=False, invalid=False, interrupted=False, fenced=True):
        before = {"commit": "fixture", "status": ""}
        after = {"commit": "changed" if changed else "fixture", "status": ""}
        calls = []

        def execute(command, root, log, request):
            arm = runner.ARMS[len(calls)]
            self.assertEqual(command, arm.command())
            calls.append(command)
            log.write_text("invalid output" if invalid else output_for(arm))
            return SimpleNamespace(returncode=7 if failure else 0, fenced=fenced,
                                   error="interrupted by SIGTERM" if interrupted else None)

        with patch.object(runner, "source_state", side_effect=[before, after]), \
                patch.object(runner, "capture", return_value=b"fixture toolchain"), \
                patch.object(runner.platform, "platform", return_value="fixture platform"), \
                patch.object(runner, "run_logged", side_effect=execute), \
                contextlib.redirect_stdout(io.StringIO()):
            code = runner.collect(Path("/fixture-checkout"), path)
        return code, json.loads((path / "manifest.json").read_text()), calls

    def test_complete_bundle_remains_unqualified_and_retains_commands_and_raw_hashes(self):
        with tempfile.TemporaryDirectory() as directory:
            code, report, calls = self.collect(Path(directory) / "collection")
            self.assertEqual(code, 0)
            self.assertEqual(report["status"], "software_controls_passed")
            self.assertEqual(report["source_before"], report["source_after"])
            self.assertEqual(len(calls), 4)
            self.assertFalse(report["production_qualified"])
            self.assertFalse(report["physical_qualified"])
            for arm in report["arms"]:
                self.assertEqual(arm["status"], "software_control_passed")
                self.assertEqual(len(arm["sha256"]), 64)
                self.assertTrue((Path(directory) / "collection" / arm["log"]).is_file())

    def test_failure_preserves_partial_output_and_stops_before_later_arms(self):
        with tempfile.TemporaryDirectory() as directory:
            code, report, calls = self.collect(Path(directory) / "collection", failure=True)
            self.assertEqual(code, 1)
            self.assertEqual(len(calls), 1)
            self.assertEqual(report["status"], "incomplete")
            self.assertEqual(report["arms"][0]["status"], "incomplete")
            self.assertEqual(report["arms"][0]["exit_code"], 7)
            self.assertEqual(len(report["arms"][0]["sha256"]), 64)

    def test_invalid_successful_output_and_interrupted_arm_preserve_partial_artifacts(self):
        for kwargs in ({"invalid": True}, {"interrupted": True}):
            with tempfile.TemporaryDirectory() as directory:
                code, report, calls = self.collect(Path(directory) / "collection", **kwargs)
                self.assertEqual(code, 1)
                self.assertEqual(report["status"], "incomplete")
                self.assertEqual(len(calls), 1)
                self.assertEqual(report["arms"][0]["status"], "incomplete")
                self.assertEqual(len(report["arms"][0]["sha256"]), 64)

    def test_failure_and_source_change_are_both_retained(self):
        with tempfile.TemporaryDirectory() as directory:
            code, report, _ = self.collect(Path(directory) / "collection", failure=True, changed=True)
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "incomplete")
            self.assertTrue(report["source_changed"])
            self.assertIn("command exited 7", report["error"])

    def test_unfenced_log_is_explicit_and_has_no_hash(self):
        with tempfile.TemporaryDirectory() as directory:
            code, report, calls = self.collect(Path(directory) / "collection", fenced=False)
            self.assertEqual(code, 1)
            self.assertEqual(len(calls), 1)
            self.assertFalse(report["arms"][0]["log_stable"])
            self.assertNotIn("sha256", report["arms"][0])

    def test_unexpected_validation_exception_cannot_leave_a_running_manifest(self):
        with tempfile.TemporaryDirectory() as directory, \
                patch.object(runner, "validate_output", side_effect=AttributeError("injected malformed result")):
            code, report, calls = self.collect(Path(directory) / "collection")
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "incomplete")
            self.assertEqual(report["arms"][0]["status"], "incomplete")
            self.assertEqual(len(calls), 1)

    def test_interrupted_atomic_write_keeps_the_previous_manifest(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "manifest.json"
            runner.atomic_manifest(path, {"status": "retained"})
            with patch.object(runner.os, "replace", side_effect=OSError("disk full")):
                with self.assertRaises(OSError):
                    runner.atomic_manifest(path, {"status": "replacement"})
            self.assertEqual(json.loads(path.read_text()), {"status": "retained"})

    def test_changed_source_invalidates_an_otherwise_passing_collection(self):
        with tempfile.TemporaryDirectory() as directory:
            code, report, _ = self.collect(Path(directory) / "collection", changed=True)
            self.assertEqual(code, 1)
            self.assertEqual(report["status"], "source_changed")
            self.assertFalse(report["production_qualified"])

    def test_dirty_checkout_existing_destination_and_in_checkout_output_are_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaises(ValueError):
                runner.collect(root, root / "artifacts")
            with patch.object(runner, "source_state", return_value={"commit": "x", "status": " M file"}):
                with self.assertRaises(ValueError):
                    runner.collect(Path("/fixture-checkout"), root / "artifacts")
            existing = root / "existing"
            existing.mkdir()
            (existing / "keep").write_text("retained")
            with patch.object(runner, "source_state", return_value={"commit": "x", "status": ""}):
                with self.assertRaises(FileExistsError):
                    runner.collect(Path("/fixture-checkout"), existing)
            self.assertEqual((existing / "keep").read_text(), "retained")


# This single-thread leaf never execs, forks or releases its kernel lease.
# Only termination closes it. A quiet log alone is not a death observation.
LEAF_WRITER = """
import fcntl, json, os, sys, time
from pathlib import Path
lease = open(sys.argv[1], 'w')
fcntl.flock(lease, fcntl.LOCK_EX)
ready = Path(sys.argv[2])
temporary = ready.with_suffix('.tmp')
temporary.write_text(json.dumps({'group': os.getppid(), 'writer': os.getpid()}))
temporary.replace(ready)
while True:
    print('writer heartbeat', flush=True)
    time.sleep(0.005)
"""


def descendant_command(mode):
    return f"""
import subprocess, sys, time
from pathlib import Path
child = subprocess.Popen([sys.executable, '-u', '-c', {LEAF_WRITER!r}, sys.argv[2], sys.argv[1]])
deadline = time.monotonic() + 3
while not Path(sys.argv[1]).exists() and child.poll() is None and time.monotonic() < deadline:
    time.sleep(0.001)
if not Path(sys.argv[1]).exists():
    raise RuntimeError('writer did not acquire its lease')
if {mode!r} == 'complete':
    child.terminate()
    child.wait(timeout=3)
elif {mode!r} == 'hold':
    time.sleep(30)
"""


class ProcessTests(unittest.TestCase):
    def assert_writer_terminated(self, lease):
        import fcntl
        # Fails while this fixture's writer is still alive, including a sleeping
        # or stopped writer. Zombie reaping is not required to release the lease.
        with lease.open('r+') as handle:
            try:
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                self.fail('the descendant writer survived group shutdown')

    @staticmethod
    def clean_group(marker):
        if marker.is_file():
            try:
                os.killpg(json.loads(marker.read_text())['group'], signal.SIGKILL)
            except ProcessLookupError:
                pass

    def test_only_kernel_group_absence_can_authorize_a_fence(self):
        # A successful probe includes zombie-only groups; no /proc snapshot can
        # distinguish their absence atomically from exec/fork transitions.
        for outcome, exists in ((None, True), (ProcessLookupError(), False),
                                (PermissionError(), True), (OSError("unknown"), True)):
            with patch.object(qualification_process.os, "killpg", side_effect=outcome) as probe:
                self.assertEqual(qualification_process.group_exists(100), exists)
                probe.assert_called_once_with(100, 0)

    def test_stop_requested_during_spawn_is_served_after_process_ownership_exists(self):
        if sys.platform != "linux":
            self.assertEqual(len(runner.ARMS), 4)
            return
        original = qualification_process.subprocess.Popen
        children = []

        def spawn(*args, **kwargs):
            process = original(*args, **kwargs)
            children.append(process.pid)
            os.kill(os.getpid(), signal.SIGTERM)
            return process

        with tempfile.TemporaryDirectory() as directory, qualification_process.managed_signals() as request, \
                patch.object(qualification_process.subprocess, "Popen", side_effect=spawn):
            result = qualification_process.run_logged(
                [sys.executable, "-c", "import time; time.sleep(30)"],
                Path.cwd(), Path(directory) / "raw.log", request)
        self.assertTrue(result.fenced)
        self.assertIn("SIGTERM", result.error)
        self.assertTrue(all(not qualification_process.group_exists(pid) for pid in children))

    def test_descendant_shutdown_refuses_outliving_writers_and_fences_reaped_groups(self):
        if sys.platform != "linux":
            self.assertEqual(len(runner.ARMS), 4)
            return
        for mode in ('outlive', 'complete'):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as directory:
                location = Path(directory)
                marker, lease = location / 'ready', location / 'lease'
                try:
                    with qualification_process.managed_signals() as request:
                        result = qualification_process.run_logged(
                            [sys.executable, '-u', '-c', descendant_command(mode), str(marker), str(lease)],
                            Path.cwd(), location / 'raw.log', request)
                    self.assertEqual(result.returncode, 0)
                    self.assertTrue(marker.is_file())
                    self.assert_writer_terminated(lease)
                    if mode == 'outlive':
                        # An unreaped orphan may still keep its group present.
                        self.assertEqual(result.error, 'descendants outlived the command')
                        if result.fenced:
                            self.assertFalse(qualification_process.group_exists(json.loads(marker.read_text())['group']))
                    else:
                        self.assertTrue(result.fenced)
                        self.assertIsNone(result.error)
                        self.assertFalse(qualification_process.group_exists(json.loads(marker.read_text())['group']))
                finally:
                    self.clean_group(marker)

    def test_parent_only_interruptions_fence_the_real_descendant_group_before_log_hashing(self):
        if sys.platform != "linux":
            result = subprocess.run([sys.executable, "-B", str(Path(runner.__file__)), "--plan"],
                                    check=True, capture_output=True, text=True)
            self.assertEqual(len(json.loads(result.stdout)), 4)
            return
        root = Path(__file__).resolve().parents[1]
        for number in qualification_process.INTERRUPTS:
            with self.subTest(signal=number), tempfile.TemporaryDirectory() as directory:
                location = Path(directory)
                marker = location / "ready"
                log = location / "raw.log"
                lease = location / "lease"
                child = descendant_command('hold')
                probe = (
                    "import json,sys; from pathlib import Path; "
                    "from types import SimpleNamespace; "
                    "from scripts import run_v2_software_qualification as r; "
                    "r.source_state=lambda root: {'commit':'fixture','status':''}; "
                    "r.capture=lambda *args: b'fixture toolchain'; "
                    "r.ARMS=(SimpleNamespace(name='signal_control',command=lambda: "
                    "[sys.executable,'-u','-c',sys.argv[1],sys.argv[2],sys.argv[3]]),); "
                    "sys.exit(r.collect(Path.cwd(),Path(sys.argv[4])))"
                )
                destination = location / "bundle"
                log = destination / "signal_control.log"
                process = subprocess.Popen([sys.executable, "-B", "-c", probe, child, str(marker), str(lease), str(destination)],
                                           cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                group = None
                try:
                    deadline = time.monotonic() + 5
                    while not marker.exists() and process.poll() is None and time.monotonic() < deadline:
                        time.sleep(0.01)
                    self.assertTrue(marker.is_file(), "child process did not publish readiness")
                    group = json.loads(marker.read_text())["group"]
                    os.kill(process.pid, number)
                    stdout, stderr = process.communicate(timeout=8)
                    self.assertEqual(process.returncode, 1, stderr + stdout)
                    result = json.loads((destination / "manifest.json").read_text())
                    self.assertEqual(result["status"], "incomplete")
                    self.assertEqual(result["interruption"], number)
                    arm = result["arms"][0]
                    if arm["log_stable"]:
                        self.assertFalse(qualification_process.group_exists(group))
                        self.assertIn("interrupted", result["error"])
                        self.assertEqual(len(arm["sha256"]), 64)
                    else:
                        self.assertNotIn("sha256", arm)
                        self.assertIn("not fenced", result["error"])
                    self.assert_writer_terminated(lease)
                    digest = log.read_bytes()
                    time.sleep(0.02)
                    self.assertEqual(log.read_bytes(), digest)
                finally:
                    if process.poll() is None:
                        process.terminate()
                        process.communicate(timeout=8)
                    self.clean_group(marker)


if __name__ == "__main__":
    unittest.main()
