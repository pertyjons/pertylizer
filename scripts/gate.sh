#!/usr/bin/env bash
# Run from any directory. Select scope before running any checks.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
    echo 'Usage: scripts/gate.sh docs|evidence|studio|v2|json|full|ci-studio' >&2
    exit 2
}

docs() {
    python3 -B -m scripts.check_workflow
    python3 -B scripts/check_v2_docs.py "$@"
    python3 -B -m unittest scripts.test_check_v2_docs scripts.test_workflow
}

test_placement() {
    python3 -B scripts/check_test_placement.py
}

v2() {
    test_placement
    cargo check-v2
    cargo clippy-v2
    cargo test-v2
}

studio_build() {
    cargo build
    v2
    cargo doc -p pertylizer-studio -p synth_native_render --no-deps
    cargo check -p pertylizer-studio -p synth_native_render --all-targets --no-default-features
    cargo check -p pertylizer-studio -p synth_native_render --all-targets --all-features
}

[[ $# == 1 ]] || usage
case "$1" in
  docs) docs ;;
  evidence) docs --evidence ;;
  studio)
    test_placement
    cargo fmt --all --check
    cargo clippy -p pertylizer-studio --all-targets -- -D warnings
    cargo test -p pertylizer-studio
    ;;
  v2)
    docs
    cargo fmt --all --check
    v2
    ;;
  ci-studio) studio_build ;;
  json) cargo test -p synth_engine_v2 --test crate_boundary -- --ignored ;;
  full)
    docs --evidence
    cargo fmt --all --check
    studio_build
    cargo build --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p pertylizer --all-targets --features v2-lowering -- -D warnings
    cargo test --workspace
    cargo test -p pertylizer --no-default-features --features v2-lowering --lib audio::backends::retirement::tests::
    cargo test -p pertylizer --features v2-lowering --lib gui::egui_backend::v2_flow::
    cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --test mixed_transfer_rehearsal --test mixed_source_bridge --lib
    cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --doc
    cargo clippy -p synth_engine_v2 --all-targets --no-default-features --features mixed-transfer-rehearsal -- -D warnings
    cargo clippy -p synth_project_v2 --all-targets --features mixed-source-rehearsal -- -D warnings
    cargo clippy -p synth_v1_import --all-targets --features mixed-source-rehearsal -- -D warnings
    cargo test -p synth_project_v2 --features mixed-source-rehearsal --test sampler_runtime_bridge --test recording_exact
    cargo test -p synth_engine --release resource_limit_probe_oversized_callback_exposes_build_mode_failure
    cargo doc --workspace --no-deps
    cargo check --workspace --all-targets --no-default-features
    cargo check --workspace --all-targets --all-features
    cargo check -p pertylizer --no-default-features --features v2-lowering
    cargo check -p pertylizer --no-default-features --features v2-mixed-app
    cargo clippy -p pertylizer --all-targets --no-default-features --features v2-mixed-app -- -D warnings
    cargo test -p pertylizer --no-default-features --features v2-mixed-app --lib lowering::
    cargo test -p pertylizer --features v2-mixed-app --lib gui::egui_backend::v2_flow::
    cargo +1.100.1 check-v2
    cargo +1.100.1 check --workspace
    cargo +1.100.1 check -p synth_project_v2 --all-targets --features mixed-source-rehearsal
    cargo +1.100.1 check -p synth_v1_import --all-targets --features mixed-source-rehearsal
    cargo clippy --locked --manifest-path crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml --all-targets -- -D warnings
    cargo +1.100.1 check --locked --manifest-path crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml --all-targets
    cargo clippy --locked --manifest-path crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml --all-targets -- -D warnings
    cargo +1.100.1 check --locked --manifest-path crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml --all-targets
    ;;
  *) usage ;;
esac
