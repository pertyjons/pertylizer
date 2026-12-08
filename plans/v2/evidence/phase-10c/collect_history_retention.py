"""Collect exploratory EVD-0029 data; never promote it to accepted evidence."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
COMMAND = ["cargo", "test", "-p", "synth_project_v2", "--test", "history_retention",
           "history_retention_matrix", "--", "--ignored", "--nocapture"]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require_committed_sources(paths, revision):
    """Hash every dependency against Git; unrelated worktree files may remain."""
    for path in paths:
        relative = str(path.relative_to(ROOT))
        committed = subprocess.check_output(["git", "show", f"{revision}:{relative}"], cwd=ROOT)
        if hashlib.sha256(committed).hexdigest() != digest(path):
            raise ValueError(f"measurement source differs from {revision}: {relative}")


def source_paths():
    sources = set()
    for crate in ("synth_project_v2", "synth_core", "synth_script"):
        sources.update((ROOT / "crates" / crate / "src").rglob("*.rs"))
        sources.add(ROOT / "crates" / crate / "Cargo.toml")
    sources.update(ROOT / path for path in (
        "Cargo.toml", "Cargo.lock", ".cargo/config.toml", "crates/synth_script/assets/yams.md",
        "crates/synth_project_v2/tests/history_retention.rs",
        "crates/synth_project_v2/tests/support/history_retention_fixture.rs",
        "crates/synth_project_v2/tests/support/note_rack_fixture.rs"))
    sources.update(HERE.glob("*.py"))
    return sources


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--committed", action="store_true",
                        help="require all measured sources to match HEAD and retain a separate run")
    args = parser.parse_args()
    sources = source_paths()
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    if args.committed:
        require_committed_sources(sources, revision)
    record = dict(
        status="exploratory; no acceptance evidence", source_revision="Pending",
        head=revision,
        captured_utc=datetime.now(timezone.utc).isoformat(),
        rustc=subprocess.check_output(["rustc", "-Vv"], cwd=ROOT, text=True),
        platform=subprocess.check_output(["uname", "-srm"], cwd=ROOT, text=True).strip(),
        profile={"workspace_default": "Cargo test profile inheriting dev opt-level=1, debug=line-tables-only (external dependencies debug=0)",
                 "build_environment": {key: value for key, value in os.environ.items()
                     if key in {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET", "RUSTUP_TOOLCHAIN"}
                     or key.startswith("CARGO_PROFILE_TEST_") or key.startswith("CARGO_PROFILE_DEV_")}},
        command=COMMAND,
        source_sha256={str(path.relative_to(ROOT)): digest(path) for path in sorted(sources)},
    )
    suffix = "committed" if args.committed else "exploratory"
    log = HERE / f"history-retention-{suffix}.txt"
    with log.open("w") as output:
        result = subprocess.run(COMMAND, cwd=ROOT, stdout=output, stderr=subprocess.STDOUT, check=False)
    record.update(exit_code=result.returncode, output_sha256=digest(log),
                  source_unchanged=all(digest(ROOT / path) == value
                                       for path, value in record["source_sha256"].items()))
    if args.committed:
        require_committed_sources(sources, revision)
        if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip() != revision:
            raise ValueError("HEAD changed during measurement")
        record.update(status="committed-source observation; acceptance requires independent review",
                      source_revision=revision)
    (HERE / f"history-retention-{suffix}-source.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")
    print(f"Matrix exit: {result.returncode}; source unchanged: {record['source_unchanged']}")
    return result.returncode if result.returncode else (0 if record["source_unchanged"] else 1)


if __name__ == "__main__":
    sys.exit(main())
