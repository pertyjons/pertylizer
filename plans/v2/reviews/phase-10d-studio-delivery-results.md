# Phase 10D Studio delivery qualification

## Studio and filesystem

The Studio build, Clippy and tests used Linux x86_64 and the locked
Studio workspace with the README's adjacent pert-ui revision `71cffaf`.
The commands below used the Studio manifest. The test binary reported 97
passes and three ignored tests.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

The Studio binary's headless capture mounted the native Stockholm project
and produced a 1280 × 820 PNG. The compiler reported the arrangement's observation-tap requirement
(520 against a limit of 128) while the editor retained the project. The
Studio CLI exported the native subtractive example at 48 kHz. The job
reported 192068 prepared bytes, synced publication and temporary-file
removal. The WAV publication SHA-256 was
`2d090d67823cc88531c698be7929e66e6f0092af3d194939eb1a52c7d9755fcc`.

The shared file library's 84 tests passed. Manual Save and Save As tests
kill a child at each of eight publication cuts, reopen the file in another
process and check the surviving recovery capture. The Studio restart test
uses its production Linux recovery constructor with a private cache.
The arrangement integration test exercises the shared compiler at two sample
rates.

`cargo +stable check --locked -p synth_native_files -p synth_native_render
--target x86_64-pc-windows-msvc` passed. The maintainer deferred Windows and
macOS runtime checks. Guarded Studio recovery is enabled on Linux x86_64.
Per Jonsson, the repository maintainer, owns local identity, replacement
durability and restart testing before the first supported file workflow on
each deferred platform. Windows native writes and recovery refuse. macOS
manual saves use the Unix writer. Studio labels their durability as unverified. Studio recovery is disabled there.

## Independent review

Claude Code reviewed the uncommitted changes authored by Codex and reread the
repaired recovery and publication boundaries. The reviewed repairs cover
staged same-path opens, recovery ownership, uncertain replacement witnesses,
subsequent saves to independent paths and retained WAV output ownership.
The uncertainty ledger lasts for the live writer session. An unresolved
filesystem alias or missing parent can conservatively refuse an operation.

A separate corpus read compared the producer and the 28 checked-in native
archives against the frozen V1 inputs. The follow-up read verified the
corrupt/aliased WAV controls for both supported V1 versions, the independent
source-leaf comparisons and repeat report digest. The feature-matrix target
count was corrected from 32 to 33 after adding the control.

The final source inventory check includes two whole-value operations in the
sample-library interpreter and the sampler's sixth dispatch reference. The
reader checked these against the invalid-compound, typed-region and sampler
controls. The error-order fixture now authors a note probability, so it
exercises the missing-seed path. The final platform reread verified both
manual save messages and the per-platform deadline.

## Repository gate

All 32 commands in the [complete repository gate](../../../docs/workflow/gates.md#complete-repository-gate)
passed on Linux x86_64. The workspace run reported 8191 passing tests and 31
ignored across 278 test summaries. The separately invoked JSON matrix checked
all eight serde_json feature combinations. Tests ran with incremental builds
disabled and debug information disabled for the development and test profiles.

| Step | Command | Result |
|---:|---|---|
| 1 | `python3 -B scripts/check_v2_docs.py --evidence` | Pass |
| 2 | `python3 -B -m unittest scripts/test_check_v2_docs.py` | Pass |
| 3 | `cargo fmt --check` | Pass |
| 4 | `cargo build --workspace` | Pass |
| 5 | `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| 6 | `cargo clippy -p pertylizer --all-targets --features v2-lowering -- -D warnings` | Pass |
| 7 | `cargo test --workspace` | Pass |
| 8 | `cargo test -p synth_engine_v2 --test crate_boundary -- --ignored` | Pass |
| 9 | `cargo test -p pertylizer --no-default-features --features v2-lowering --lib audio::backends::retirement::tests::` | Pass |
| 10 | `cargo test -p pertylizer --features v2-lowering --lib gui::egui_backend::v2_flow::` | Pass |
| 11 | `cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --test mixed_transfer_rehearsal --test mixed_source_bridge --lib` | Pass |
| 12 | `cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --doc` | Pass |
| 13 | `cargo clippy -p synth_engine_v2 --all-targets --no-default-features --features mixed-transfer-rehearsal -- -D warnings` | Pass |
| 14 | `cargo clippy -p synth_project_v2 --all-targets --features mixed-source-rehearsal -- -D warnings` | Pass |
| 15 | `cargo clippy -p synth_v1_import --all-targets --features mixed-source-rehearsal -- -D warnings` | Pass |
| 16 | `cargo test -p synth_project_v2 --features mixed-source-rehearsal --test sampler_runtime_bridge --test recording_exact` | Pass |
| 17 | `cargo test -p synth_engine --release resource_limit_probe_oversized_callback_exposes_build_mode_failure` | Pass |
| 18 | `cargo doc --workspace --no-deps` | Pass |
| 19 | `cargo check --workspace --all-targets --no-default-features` | Pass |
| 20 | `cargo check --workspace --all-targets --all-features` | Pass |
| 21 | `cargo check -p pertylizer --no-default-features --features v2-lowering` | Pass |
| 22 | `cargo check -p pertylizer --no-default-features --features v2-mixed-app` | Pass |
| 23 | `cargo clippy -p pertylizer --all-targets --no-default-features --features v2-mixed-app -- -D warnings` | Pass |
| 24 | `cargo test -p pertylizer --no-default-features --features v2-mixed-app --lib lowering::` | Pass |
| 25 | `cargo test -p pertylizer --features v2-mixed-app --lib gui::egui_backend::v2_flow::` | Pass |
| 26 | `cargo +1.100.1 check --workspace` | Pass |
| 27 | `cargo +1.100.1 check -p synth_project_v2 --all-targets --features mixed-source-rehearsal` | Pass |
| 28 | `cargo +1.100.1 check -p synth_v1_import --all-targets --features mixed-source-rehearsal` | Pass |
| 29 | `cargo clippy --locked --manifest-path crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml --all-targets -- -D warnings` | Pass |
| 30 | `cargo +1.100.1 check --locked --manifest-path crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml --all-targets` | Pass |
| 31 | `cargo clippy --locked --manifest-path crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml --all-targets -- -D warnings` | Pass |
| 32 | `cargo +1.100.1 check --locked --manifest-path crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml --all-targets` | Pass |
