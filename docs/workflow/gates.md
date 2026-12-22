# Repository gates

## Gate selection

Use the strongest applicable base gate and add the JSON matrix only when
[its selection rule](#json-feature-union-matrix-gate)
applies. This rule also governs merges, repairs and the complete repository
gate. The complete gate includes core and evidence checks. The core gate
includes the fast documentation gate and adds `--evidence` when the EVD-0016
closure or evidence changes.

| Change | Required verification before commit |
|---|---|
| Mechanical documentation, status, links, or indexes | `git diff --check`; for Core V2, run the fast documentation gate |
| Documentation-checker behavior | The fast documentation gate plus author diff review; use the evidence gate when simulator selection, validation or dependency controls change |
| Normative documentation, ADRs, specifications, process rules, or evidence conclusions | The fast documentation gate plus one independent semantic review |
| Evidence method, harness, digest, phase exit, or Core V2 code in the EVD-0016 simulator dependency closure | The evidence gate plus the review required by the change's other risk |
| Ordinary Studio and other Rust changes outside the `synth_engine_v2` and boundary-sensitive rows | The targeted Rust gate on every affected package plus author review of the complete diff |
| Ordinary `synth_engine_v2` behavior | The V2 gate and targeted Rust gate on `pertylizer` plus author diff review |
| Admission, scheduling, identity, concurrency, persistence, protocol, real-time boundaries, or production-facing APIs | The core Rust gate (plus only the affected feature-gated checks) plus one independent uncommitted review |
| JSON-sensitive code, probes and pinned tests listed in the [matrix rule](#json-feature-union-matrix-gate) | The core Rust gate plus the JSON feature-union matrix gate plus one independent uncommitted review |
| Studio-only pert-ui revision update, including matching lockfile sources, with unchanged features and dependency edges | Targeted Rust gate on Studio, fast `crate_boundary`, affected UI checks and one independent uncommitted review. Apply stronger rows for other changes in the diff. |
| Other feature, dependency or build configuration changes, phase exit, or release | The complete repository gate plus one independent uncommitted review |
| Merge to `main` | The core Rust gate plus affected feature checks, adding the JSON feature-union matrix or complete repository gate when its row above applies. Reuse passing branch checks for an identical staged tree and completed reviews for unchanged content as described below |

The core Rust gate includes the V2 gate. For changes to any shared crate
listed in [the core gate](#core-rust-gate), also
verify the V1 application. Keep all applicable feature and review checks.

Use the core Rust gate instead of the targeted Rust gate when a diff touches
admission, scheduling, identity, concurrency, persistence, a protocol, a
real-time boundary, or a production-facing API. A change does not become
boundary-sensitive merely because it crosses two packages for ordinary UI,
tests, formatting, diagnostic wording, or isolated non-real-time logic; run the
targeted Rust gate over every affected package (adding fast `crate_boundary`
when V2/V1 crate boundaries or manifests are touched).

### Merging a branch to `main`

Work completed on a branch is always squash-merged so the feature lands on
`main` as one commit. Before switching branches, ensure all intended branch work
is committed and unrelated worktree changes are safe.

```bash
git switch main
git merge --squash <branch>
```

Inspect the staged squash and select the required checks from the merge row
above. When the staged Git tree matches the verified branch tree, reuse passing
local checks under [Squash merge reuse](#squash-merge-reuse)
and run only missing, failed or invalidated checks. Otherwise run the selected
merge gate. Always inspect the staged diff and resolve any
`git diff --cached --check` failures before proceeding.

See [CI selection](#ci-selection). Reuse the branch's completed
independent reviews for unchanged reviewed content. A squash merge
alone does not require another independent review. New changes and conflict resolutions follow the risk-selected
verification and review rules above. A prior review waiver does not become a
qualifying independent review through merging.

Then:

```bash
git commit -m "<summary of the whole branch>"
git branch -D <branch>
```

Delete the branch only after the squash commit succeeds. Never use a plain or
fast-forward merge for completed branch work.

## Gate commands

Use [scripts/gate.sh](../../scripts/gate.sh) for the common command groups.
Select the scope from the table first. The script stops at the first failure.

| Argument | Scope |
|---|---|
| `docs` | Fast documentation and workflow checks |
| `evidence` | Documentation with the simulator |
| `studio` | Targeted Rust checks on Studio |
| `v2` | V2 gate |
| `json` | Separate eight-way matrix |
| `full` | Complete repository gate excluding the separate JSON matrix |
| `ci-studio` | Narrow CI build after evidence and formatting |

For partial reuse, run individual missing commands below. For the
[core gate](#core-rust-gate), combine V2 with the V1, evidence and feature
checks required by the diff.

## Fast edit/test iteration

While iterating before a commit, run only the narrowest test target or filter
that exercises the edited code — for example:

```bash
cargo test -p <package> --lib <module>::
cargo test -p <package> --test <integration_test> <filter>
```

Do not run `--workspace`, MSRV checks, or feature-matrix builds on every edit.
Run the risk-selected gate below when preparing a commit. For implementation
and preview requests, verify the affected behavior without starting a commit
or merge gate by default.

## Squash merge reuse

Select the merge gate from the full staged diff against `main`, including
applicable feature, evidence and JSON matrix checks. Reuse passing local
branch checks individually when the verified branch tree, branch tip and
staged squash match and the check's other inputs are unchanged.

**On the branch**, inspect the diff and stage only the intended paths
before the gate. Run `verified_tree=$(git write-tree)` to capture the tree
before the commit exists. Record each passing command with the tree ID it
actually tested. Never assign an earlier result to a repaired tree.

**On both the branch and the staged squash**, inspect the index and resolve
conflicts and whitespace errors before proceeding.

```bash
git status --short --untracked-files=all &&
  git diff --cached &&
  git diff --cached --check
```

Unrelated unstaged work can stay in place during the tree comparison.
When running checks, use `git diff --exit-code` and review untracked inputs
such as auto-discovered tests to ensure the worktree matches the staged
contents. If necessary, run checks in a separate worktree detached at
the matching commit, leaving unrelated edits untouched.

Keep the command results and relevant inputs in the current session or
saved test output. Include toolchain versions, dependency resolution,
configuration, environment and relevant untracked inputs. Avoid logging
secrets. A continuous session with unchanged inputs suffices. Rerun any
command whose evidence is missing or whose inputs changed, including
commands that depend on a changed branch or diff base.

**After a successful squash**, set `branch` to the source branch and
`verified_tree` to the ID recorded for the results being reused. Every reused
result must match `staged_tree`. This comparison checks tree identity only.
Repeat it immediately before committing if reusing results.

```bash
staged_tree=$(git write-tree) &&
  branch_tree=$(git rev-parse --verify "${branch}^{tree}") &&
  test "$staged_tree" = "$branch_tree" &&
  test "$staged_tree" = "$verified_tree"
```

If tree identity is uncertain or differs, run the selected merge gate on
the actual staged contents. Otherwise run only missing, failed or
invalidated checks. A targeted branch gate usually leaves additional core
checks. Even the complete gate leaves the JSON matrix separate when required.
Report which checks ran and which results were reused. The existing rules
for repairs, local JSON matrix reuse, independent review, CI and releases
still apply.

## Fast Core V2 documentation gate

```bash
python3 -B -m scripts.check_workflow
python3 -B scripts/check_v2_docs.py
python3 -B -m unittest scripts.test_check_v2_docs scripts.test_workflow
```

Checks structure, links, registers, Python evidence controls, specification
coverage, and active-document style without compiling Rust.

## Core V2 evidence gate

Adds the deterministic EVD-0016 simulator (~11.5 million observations):

```bash
python3 -B -m scripts.check_workflow
python3 -B scripts/check_v2_docs.py --evidence
python3 -B -m unittest scripts.test_check_v2_docs scripts.test_workflow
```

Run locally only when an evidence method, harness, digest, phase exit, or any
code in the EVD-0016 simulator's dependency closure changes (and in CI /
release). The simulator must remain in `synth_engine_v2`'s system-library-free
dependency closure because CI runs it before installing Linux system libraries.

## Targeted Rust gate

Use for ordinary Studio and other non-boundary changes outside `synth_engine_v2`.
Run these commands for every affected package.
The [placement check](../../scripts/check_test_placement.py) needs `ast-grep` and
covers the packages it lists.

```bash
python3 -B scripts/check_test_placement.py
cargo fmt --all --check
cargo clippy -p <pkg1> [-p <pkg2> ...] --all-targets -- -D warnings
cargo test -p <pkg1> [-p <pkg2> ...]
```

For a Studio-only pert-ui revision bump, verify that the manifest changes
only the matching Git revisions of pert-ui, pert-ui-extras and
pert-ui-noto, and the lockfile changes only their source revisions. A package version change does not qualify.
Check upstream dependency and feature changes as well.
Run the targeted gate on Studio and the affected [UI checks](../../crates/pertylizer-studio/README.md#ui-review).
Changes to other dependencies, features or build behavior use the complete gate.

Run the fast boundary suite for that revision bump and whenever a change
touches V2/V1 crate boundaries or `crate_boundary`. This skips the ignored
eight-way JSON matrix.

```bash
cargo test -p synth_engine_v2 --test crate_boundary
```

When editing feature-gated code (`v2-lowering`, `v2-mixed-app`,
`mixed-transfer-rehearsal`, `mixed-source-rehearsal`), also run the matching
feature commands listed under the Core Rust gate below.

## V2 gate

Run the following commands, including the documentation checks.
For ordinary `synth_engine_v2` changes also run the [targeted Rust gate](#targeted-rust-gate)
on `pertylizer` because its tests and optional features use the engine.

```bash
python3 -B -m scripts.check_workflow
python3 -B scripts/check_v2_docs.py
python3 -B -m unittest scripts.test_check_v2_docs scripts.test_workflow
cargo fmt --all --check
python3 -B scripts/check_test_placement.py
cargo check-v2
cargo clippy-v2
cargo test-v2
```

The aliases in `.cargo/config.toml` select Studio, the four `*_v2` crates,
native files, native render and V1 import. Bare `cargo test` selects only Studio.

## Core Rust gate

For boundary-sensitive changes and ordinary merges to `main`, run the
[V2 gate](#v2-gate) and apply the following checks.

- Changes to any of `synth_core_v2`, `synth_script_v2`, `synth_engine_v2`,
  `synth_project_v2`, `synth_native_files` or `synth_v1_import` also require
  the targeted Rust gate on `pertylizer`. V1 uses them through shipping,
  optional or test dependencies. Include feature commands below when the
  affected consumer uses those features.
- For legacy changes run the targeted Rust gate on all affected V1 packages
  and consumers. This includes `pertylizer` for `native_project_parameters`.
  Use workspace Clippy and tests if the affected set is unclear.

Add `--evidence` to `check_v2_docs.py` only when the EVD-0016 simulator
dependency closure or evidence files changed.

Add **only** the feature-gated commands whose surface was touched by the diff:

- **`v2-lowering` / backend retirement / V2 GUI flow:**
  ```bash
  cargo clippy -p pertylizer --all-targets --features v2-lowering -- -D warnings
  cargo test -p pertylizer --no-default-features --features v2-lowering --lib audio::backends::retirement::tests::
  cargo test -p pertylizer --features v2-lowering --lib gui::egui_backend::v2_flow::
  ```
- **`v2-mixed-app` / mixed lowering:**
  ```bash
  cargo clippy -p pertylizer --all-targets --no-default-features --features v2-mixed-app -- -D warnings
  cargo test -p pertylizer --no-default-features --features v2-mixed-app --lib lowering::
  cargo test -p pertylizer --features v2-mixed-app --lib gui::egui_backend::v2_flow::
  ```
- **`synth_engine_v2` `mixed-transfer-rehearsal`:**
  ```bash
  cargo clippy -p synth_engine_v2 --all-targets --no-default-features --features mixed-transfer-rehearsal -- -D warnings
  cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --test mixed_transfer_rehearsal --test mixed_source_bridge --lib
  cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --doc
  ```
- **`synth_project_v2` / `synth_v1_import` `mixed-source-rehearsal`:**
  ```bash
  cargo clippy -p synth_project_v2 --all-targets --features mixed-source-rehearsal -- -D warnings
  cargo clippy -p synth_v1_import --all-targets --features mixed-source-rehearsal -- -D warnings
  cargo test -p synth_project_v2 --features mixed-source-rehearsal --test sampler_runtime_bridge --test recording_exact
  ```
- **V1 `synth_engine` RT resource-limit probe (`#[cfg(not(debug_assertions))]`):**
  ```bash
  cargo test -p synth_engine --release resource_limit_probe_oversized_callback_exposes_build_mode_failure
  ```

## CI selection

[Quality CI](../../.github/workflows/quality.yml) uses the V2 aliases for PRs
confined to Studio sources, tests and Markdown or `synth_native_render/src`.
It checks MSRV for the alias packages and runs rustdoc and feature variants
for Studio and the renderer. All other PRs, pushes to main and manual runs
include the full workspace job and workspace MSRV. Both paths check evidence, standalone probes,
mixed transfer and mixed source.

Run `python3 -B -m unittest scripts.test_json_matrix` when changing the
selector or its workflow wiring. The tests use temporary Git repositories.

Quality CI selects the JSON step separately. [The selector](../../scripts/json_matrix.py)
compares the PR merge to its first parent or a push to its previous tip.
It skips changes confined to Studio sources, tests, visual references and
Markdown, native renderer sources, Markdown under `docs/workflow/`, and
the root `README.md` and agent files (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`)
at repository or crate roots (`crates/<name>/`).
An empty diff also skips the matrix. Changes under `.github/workflows/` run it.
It also recognizes a matching Studio pert-ui revision substitution in the
manifest and lockfile. Any other path, unavailable base or failed comparison
keeps the matrix. Manual Quality runs and tagged releases always run it.
Tagged releases continue to test the workspace on all three platforms.
Release builds select `-p pertylizer` explicitly and build the visualizer
separately. A future Studio distribution should omit the V1 visualizer.

## JSON feature-union matrix gate

Run the eight-way matrix locally only for the following risks, including
when preparing a merge or running the complete repository gate.

- JSON or serde numeric encoding or decoding, tagged tuning readers, relevant
  V1 import parsers, or changes to the behavior under different JSON features.
- The serialization probe, the matrix harness, its fixtures or the tests and
  counts it pins in `synth_v1_import`, `project_fresh_root` and
  `native_project_parameters`.
- Changes to serde, serde_json or their effective dependency or feature
  resolution for a tested consumer. Inspect manifests, the lockfile and
  relevant Cargo feature trees if uncertain. Run the matrix if an impact
  cannot be ruled out.
- Phase exit, release or an explicit request for the matrix.

Ordinary UI, audio, documentation or tooling edits and unrelated dependency
updates can skip it. Run it for manifest or lockfile edits only when
the risks above apply.
For example, the Studio pert-ui revision bump above needs the fast boundary
suite. Adding `serde_json/preserve_order` to a matrix consumer needs the
matrix too. Keep this command separate from unconditional command lists.

```bash
cargo test -p synth_engine_v2 --test crate_boundary -- --ignored
```

This builds `serialization_probe`, `synth_project_v2`, `synth_v1_import`, and
selected `pertylizer` controls across all eight `serde_json` feature unions
(with `CARGO_PROFILE_DEV_DEBUG=0` to keep disk usage bounded).

## Complete repository gate

Use for features, dependencies and build configuration outside the Studio
revision exception, plus phase exits and releases. Add the
[JSON matrix](#json-feature-union-matrix-gate) separately when its rule
applies. Local Clippy runs with `-D warnings`.

```bash
python3 -B -m scripts.check_workflow
python3 -B scripts/check_v2_docs.py --evidence
python3 -B -m unittest scripts.test_check_v2_docs scripts.test_workflow
cargo fmt --all --check
cargo build
python3 -B scripts/check_test_placement.py
cargo check-v2
cargo clippy-v2
cargo test-v2
cargo doc -p pertylizer-studio -p synth_native_render --no-deps
cargo check -p pertylizer-studio -p synth_native_render --all-targets --no-default-features
cargo check -p pertylizer-studio -p synth_native_render --all-targets --all-features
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
```

The standalone probes (`serialization_probe`, `sample_map_editor_probe`) have
their own Cargo workspaces, so their explicit `--locked` Clippy and MSRV
commands remain required in the complete gate.
