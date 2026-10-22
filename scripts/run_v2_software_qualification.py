#!/usr/bin/env python3
"""Retain software qualification controls without selecting production limits."""
from __future__ import annotations

import argparse
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys

if __package__:
    from .qualification_process import managed_signals, ignore_interruptions, run_logged
else:
    from qualification_process import managed_signals, ignore_interruptions, run_logged


@dataclass(frozen=True)
class Arm:
    name: str
    package: str
    feature: str
    test: str
    ignored: bool = False
    release: bool = False

    def command(self) -> list[str]:
        command = ["cargo", "test", "--locked", *(["--release"] if self.release else []), "-p", self.package,
                   "--no-default-features", "--features", self.feature, "--lib", self.test,
                   "--", "--nocapture", "--test-threads=1"]
        if self.ignored:
            command.append("--ignored")
        return command


ARMS = (
    Arm("six_producer_load", "synth_engine_v2", "mixed-transfer-rehearsal",
        "calibrate_real_six_producer_software_load", ignored=True, release=True),
    Arm("mixed_application_load", "pertylizer", "v2-mixed-app",
        "calibrate_combined_mixed_application_load", ignored=True, release=True),
    Arm("identity_endurance", "synth_engine_v2", "mixed-transfer-rehearsal",
        "repeated_live_identity_and_credit_reuse_recovers_from_overload_with_partition_invariant_audio"),
    Arm("pcm_recovery", "pertylizer", "v2-mixed-app",
        "pcm_recovers_fresh_monitoring_after_output_overrun_and_input_starvation"),
)
RATES = {44_100, 48_000, 96_000, 192_000}
ONE_TEST = re.compile(r"^test result: ok\. 1 passed; 0 failed; 0 ignored;.*$", re.MULTILINE)


def capture(command: list[str], root: Path) -> bytes:
    return subprocess.run(command, cwd=root, check=True, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, timeout=30).stdout


def source_state(root: Path) -> dict:
    return {
        "commit": capture(["git", "rev-parse", "HEAD"], root).decode().strip(),
        "status": capture(["git", "status", "--porcelain=v1", "--untracked-files=all"], root).decode(),
    }


def validate_output(arm: Arm, output: str) -> None:
    """A successful cargo exit with no selected test is not successful evidence."""
    if len(ONE_TEST.findall(output)) != 1:
        raise ValueError(f"{arm.name}: expected exactly one passed, non-ignored test")
    if not re.search(rf"^test [^\n]*::{re.escape(arm.test)} \.\.\.", output, re.MULTILINE):
        raise ValueError(f"{arm.name}: the named control did not run")
    # libtest prints a test prefix without a newline before the first captured print.
    lines = [re.sub(r"^test [\w:]+ \.\.\. ", "", line) for line in output.splitlines()]
    if arm.name == "six_producer_load":
        rows = [line for line in lines if line.startswith("fixture_sha256=")]
        rates = [int(match.group(1)) for line in rows
                 if (match := re.search(r"\brate=(\d+)\b", line))]
        if len(rows) != 4 or len(rates) != 4 or set(rates) != RATES:
            raise ValueError("six producer load: incomplete or duplicated rate population")
        if any("qualification=software-only" not in line or
               "cpu_cost_model=excludes-clears" not in line for line in rows):
            raise ValueError("six producer load: missing qualification/cost exclusions")
    elif arm.name == "mixed_application_load":
        rows = [json.loads(line.removeprefix("mixed_application_load "))
                for line in lines if line.startswith("mixed_application_load ")]
        environments = [json.loads(line.removeprefix("mixed_application_environment "))
                        for line in lines
                        if line.startswith("mixed_application_environment ")]
        if len(rows) != 4 or any(not isinstance(row, dict) for row in rows) or {row.get("rate_hz") for row in rows} != RATES:
            raise ValueError("mixed application load: incomplete or duplicated rate population")
        if len(environments) != 1 or not isinstance(environments[0], dict) or environments[0].get("build") != "release" or \
                environments[0].get("qualification") != "synthetic-software-only":
            raise ValueError("mixed application load: wrong build or qualification scope")
    elif arm.name == "identity_endurance":
        if "software_only=true production_qualified=false cycles=65540" not in output:
            raise ValueError("identity endurance: missing finite software workload declaration")


def atomic_manifest(path: Path, manifest: dict) -> None:
    temporary = path.with_suffix(".tmp")
    with temporary.open("w") as output:
        output.write(json.dumps(manifest, indent=2, sort_keys=True, allow_nan=False) + "\n")
        output.flush()
        os.fsync(output.fileno())
    os.replace(temporary, path)


def collect(root: Path, destination: Path) -> int:
    with managed_signals() as request:
        return collect_managed(root, destination, request)


def collect_managed(root: Path, destination: Path, request) -> int:
    root = root.resolve()
    destination = destination.resolve()
    if destination.is_relative_to(root):
        raise ValueError("write the collection outside the checkout to keep source identity stable")
    before = source_state(root)
    if before["status"]:
        raise ValueError("collection requires a clean, reviewed source revision; commit intended work first")
    destination.mkdir(parents=True, exist_ok=False)
    manifest = {
        "schema_version": 1,
        "status": "running",
        "production_qualified": False,
        "physical_qualified": False,
        "build_configuration_attested": False,
        "source_before": before,
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "platform": platform.platform(),
        "machine": platform.machine(),
        "cpu_count": os.cpu_count(),
        "build_environment": {name: value for name, value in os.environ.items()
                              if name in {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTUP_TOOLCHAIN"}
                              or name.startswith(("CARGO_PROFILE_", "CARGO_BUILD_", "CARGO_TARGET_"))},
        "arms": [],
        "limits": ["finite synthetic workloads", "no production partition selection",
                   "no physical timing or device fences", "uncalibrated CPU costs remain unqualified",
                   "separate arms are not simultaneous occupancy or additive timing",
                   "effective compiler and ignored/global Cargo configuration are not attested",
                   "process-group fencing does not attest detached writers; recheck log hashes before evidence use",
                   "source identity is checked before and after, not an atomic filesystem snapshot"],
    }

    def retain() -> None:
        atomic_manifest(destination / "manifest.json", manifest)

    try:
        retain()
        request.check()
        manifest["path_rustc"] = capture(["rustc", "--version", "--verbose"], root).decode()
        manifest["path_cargo"] = capture(["cargo", "--version"], root).decode().strip()
        for arm in ARMS:
            request.check()
            log = destination / f"{arm.name}.log"
            record = {"name": arm.name, "command": arm.command(), "log": log.name,
                      "exit_code": None, "status": "running", "log_stable": False,
                      "log_stability_scope": "observed process group; hash is a byte snapshot"}
            manifest["arms"].append(record)
            retain()
            print(f"Running {arm.name}; log: {log}", flush=True)
            result = run_logged(arm.command(), root, log, request)
            record["exit_code"] = result.returncode
            record["log_stable"] = result.fenced
            if not result.fenced:
                raise ValueError(f"{arm.name}: process shutdown not fenced; no log hash is claimed")
            raw = log.read_bytes()
            record["sha256"] = hashlib.sha256(raw).hexdigest()
            if result.error:
                raise ValueError(f"{arm.name}: {result.error}")
            if result.returncode:
                raise ValueError(f"{arm.name}: command exited {result.returncode}")
            validate_output(arm, raw.decode("utf-8", errors="strict"))
            record["status"] = "software_control_passed"
            retain()
        manifest["status"] = "software_controls_passed"
    except (Exception, KeyboardInterrupt) as error:
        ignore_interruptions()
        manifest["status"] = "incomplete"
        manifest["error"] = str(error) or type(error).__name__
        if manifest["arms"] and manifest["arms"][-1]["status"] == "running":
            record = manifest["arms"][-1]
            record["status"] = "incomplete"
            log = destination / record["log"]
            if log.is_file() and record["log_stable"]:
                record["sha256"] = hashlib.sha256(log.read_bytes()).hexdigest()
    finally:
        ignore_interruptions()
        if request.number is not None:
            manifest["interruption"] = request.number
            if manifest["status"] == "software_controls_passed":
                manifest["status"] = "incomplete"
        try:
            after = source_state(root)
            manifest["source_after"] = after
            manifest["source_changed"] = after != before
            if after != before:
                if manifest["status"] == "software_controls_passed":
                    manifest["status"] = "source_changed"
        except (Exception, KeyboardInterrupt) as error:
            manifest["status"] = "incomplete"
            manifest["source_error"] = str(error) or type(error).__name__
        manifest["finished_utc"] = datetime.now(timezone.utc).isoformat()
        retain()
    print(f"{manifest['status']}: {destination / 'manifest.json'}", flush=True)
    return 0 if manifest["status"] == "software_controls_passed" else 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="new artifact directory outside the checkout")
    parser.add_argument("--plan", action="store_true", help="show commands without running or writing")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps([{"name": arm.name, "command": arm.command()} for arm in ARMS], indent=2))
        return 0
    if args.output is None:
        parser.error("--output is required unless --plan is used")
    if sys.platform != "linux":
        parser.error("collection currently requires Linux process-group observation; --plan is portable")
    try:
        return collect(Path(__file__).resolve().parents[1], args.output)
    except Exception as error:
        parser.exit(1, f"Collection refused: {error}\n")


if __name__ == "__main__":
    sys.exit(main())
