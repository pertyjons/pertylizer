# Phase 0B: Autonomous Source Audit

Date: 2026-10-21. Status: **Working audit; not a phase exit**.

Source inspected: `064cd8bc337589ffe49dd52f625448cac4a03759`.
New tests/checker and the decision/contract proposals are the accompanying
uncommitted change until their delivery commit is recorded. Their local results
are working-tree validation, not an accepted migration or phase-exit result.

The maintainer requested all feasible autonomous Phase 0B work and a single
[decision inbox](../phase-00b-decisions.md), allowing proposals that simplify or
replace APIs and functionality. No specific removal or format break is assumed.
The [contract proposals](../phase-00b-contract-proposals.md) make the initial
operation-result/state/format questions concrete without declaring them Current.

## Method and stopping rule

Codex traced persistence suppliers and added omission fixtures and a bounded
registration checker. Separate read-only Claude invocations investigated
capabilities and representative mutation/reconstruction paths. They used
Read/Grep/Glob, no shell, MCP, mutation tools, slash commands or subagents. Those
invocations supply source observations; they are not the independent final review
of the resulting change.

The falsifier for a source classification is an actual producer, consumer,
persisted field or failure path inconsistent with its recorded rule. A count is
not reachability evidence. New registrations must appear as uncovered names;
replacing one registration with another at the same total must fail the census.
A proposed migration is not verified implementation. An accepted product choice
is needed before a removal/defer proposal becomes a decided disposition.

For P00B-T004, inspect each named representative path from frontend entry through
its current state owner and persistence supplier; identify dirty/history and
partial/failure behavior. A cited test establishes only its executed assertions,
not every behavior mentioned in a source table. A false claim, contradiction,
unsupported evidence conclusion or unfillable contract hole blocks acceptance;
optional implementation detail does not.

## Registered capability census

Run from the repository root:

```text
python3 -B -m unittest scripts/test_check_capability_coverage.py
python3 -B scripts/check_capability_coverage.py
```

The checker derives names from current tool annotations, enum declarations,
patch exports and template registrations rather than expecting a fixed total.
It compares those names with stable CAP rows and checks current MCP behavior
annotations. It rejects added/missing/duplicate names and annotation drift.
It does not equate a present row with classified or verified migration.

Bounded surfaces: MCP registrations; EngineCommand, EngineEvent, InstrumentParam,
NoteEvent and ModuleType; programmatic patch exports and group templates;
AppShortcut, AppView, FileDialogMode and WelcomeAction. The lexer ignores comments
and quoted/raw literals and handles nested delimiters. It is intentionally not a
Rust type checker or macro expander. Generic/macro-generated declarations outside
those named source shapes need an explicit extractor extension and review.

This is not an exhaustive GUI-action, public-export, file/protocol or background
job checker. Those require the semantic census below; the checker explicitly
prints this limitation. Its controls test same-count replacement, duplicate
ledger keys, annotation changes, fake declarations in comments/literals and
unterminated input before the actual repository baseline.

At the inspected source, MCP has 220 registrations: 72 read, 97 mutating and 51
destructive. The older 219-tool baseline remains historical. The added
`get_v2_playback_status` delegates through the existing observation bridge; it is
not a canonical project revision or evidence of physical device liveness.

## Corrections to the old census

| Surface | Source observation | Consequence |
|---|---|---|
| Event delivery | `synth_engine/src/synth_engine.rs` constructs an ordinary EngineEvent ring and a separate NoteEvent ring. `event_priority` is exported/tested infrastructure rather than the shipping path | Do not describe every event as delivered to GUI/MCP/OSC through prioritized rings |
| Engine events | `gui/egui_backend/engine_events.rs::poll_engine_events` is a consumer; OSC reads NoteEvent separately | Producer-less declarations are not shipping features; ignored events are not surfaced diagnostics |
| Commands | `commands.rs::EngineCommand` names handled commands, not proof that every adapter sends each command | Remove blanket GUI/MCP/render reachability from the generated rows |
| Payloads | `InstrumentParam` has its own variants; `NoteEvent` is a separate protocol payload | Enumerate them separately rather than hiding them in one command/event rollup |
| OSC | `synth_osc_protocol/src/lib.rs::addr` declares 23 addresses including four loss counters | The old 19-address summary is stale |
| Visualizer | `visualizer/` exists outside the workspace and is included by the release packaging | An out-of-workspace consumer is still a migration obligation |
| Schemas | `gen_schemas` also publishes `schemas/descriptors.json` | The three JSON schema names alone do not cover every generated external artifact |
| Features | `v2-lowering`/`v2-mixed-app` add explicit opt-in surfaces; default V1 remains separate | Experimental controls and their refusal states need classification |
| GUI | AppShortcut has seven entries, but Analyze and view-local shortcuts/actions exist separately | Closed shortcut coverage is not complete GUI coverage |
| Templates | `categorized_group_templates` registers twelve templates | Add individual entries rather than treating a rollup as a per-item census |
| Public API | Root exports expose implementation crates and tested-only infrastructure | Unknown external consumers stay unknown; no workspace caller is not permission to remove an API |

All abbreviated Rust source paths in this audit are relative to `crates/` unless
they begin with `visualizer/`, `scripts/`, `schemas/` or `packaging/`.

## P00B-T004: Representative mutation paths

The entries below record V1 behavior. Their recommended replacement is the common
Application boundary in 10B, with model/identity in 10A, history in 10C and adapter
conformance in 10E/11. No row asserts that those replacements exist.

| Required path | Entry and owner/supplier chain | Dirty/history and failure observations | Required future falsifier |
|---|---|---|---|
| Module add | `gui/patch_bridge.rs::create_editor_module` and `SynthSession::add_module`; MCP InstrumentBridge delegates to the session | Session registry/shared graph mirror command submission. GUI quick/context add records rack undo; visualizers can be editor-only | Failed admission cannot publish a module, ID or history entry in one adapter only |
| Module removal | Rack removal and MCP `InstrumentBridge::remove_module` delegate to `SynthSession::remove_module` | GUI checks automation references; the MCP route does not have the same guard. Registry removal precedes command-send success | Rejected removal preserves references, published content and registry |
| Connection | Rack interaction; MCP `connect`; `SynthSession::connect`; `control_snapshot::publish`; engine `handle_connect` | Port checks and engine graph validation differ. Mirror publication does not prove engine acceptance; engine graph rejection is not returned synchronously to the frontend | A cycle/invalid endpoint cannot be saved as an accepted connection |
| Parameter | Rack parameter action and `SynthSession::set_parameter`; SampleSelect also needs sample data | GUI records/coalesces parameter undo. Shared graph/control snapshots are distinct from applied DSP state | Same typed target and validation through GUI/MCP; compilation/activation remains separately observable |
| Instrument creation | `SynthApp::add_new_instrument`; MCP create; `SynthSession::add_instrument` | Engine/session/UI mirrors; instrument metadata has its own revision term. Deletion can leave references needing validation | Create/delete never publishes dangling canonical references or reuses committed IDs |
| Track creation | Arrangement create and MCP sequencer bridge; `Song::create_track` | Song-owned; writes bump SharedSong revision. Default instrument assignment is not evidence of a valid retained target | New track binding is explicit and validated; undo restores identity and order |
| Automation edit | Piano-roll/tracker actions; `mcp_bridge/automation.rs`; Pattern automation lanes | Song-owned. GUI history records point edits; MCP does not share that history. Overwrite/undo requires exact old-point preservation | Add/replace/move/delete and undo restore exact lane content, including preexisting points |
| Mixer/return/master | `gui/mixer_view.rs`; `mcp_bridge/mixing.rs`; Song routing/faders plus EngineState master/return chains | Song/global fingerprints cover different suppliers. A mutation can precede a failing command send; unknown effect IDs can produce success without an effect | Result effect matches actual committed state; chain owner/order and referential integrity are common |
| Sample import | File dialog or `mcp_bridge/samples.rs`; SampleLibrary | Library revision and GUI sample undo; engine samplers separately retain audio Arcs | The canonical asset and each current live consumer follow the declared publication policy |
| Destructive sample edit | GUI normalize/reverse/crop/loop or sample bridge; SampleLibrary | Library replacement is not automatically the same as replacing already installed sampler data | Save, undo and live playback follow one explicit immutable-asset/edit policy |
| GUI layout | PatchEditor positions/groups/exposed endpoints; `overlay_ui_metadata` supplies saves | Layout fingerprint; no common canonical owner. Content-size restoration and visualizer persistence use editor state | Headless/GUI/remote save one revision with identical approved editor intent |

### Save, reconstruction and job paths

| Required path | Current suppliers and lifecycle | Failure/partial boundary | Existing executed test target or future check |
|---|---|---|---|
| GUI save | `create_project_from_app` calls `build_project_from_engine`, passes ProjectBuildOptions, then `overlay_ui_metadata`; `save_current_project_outcome` writes | Builder reads song, graph/instrument/control mirrors and GUI fields at different moments. An atomic file write does not establish an atomic content capture | Existing project file round trips; future captured-revision save versus a concurrent edit |
| MCP save | `AppSynthBridge::do_save_project` → `build_project_for_persistence`; prefer GUI request, otherwise engine reconstruction | GUI timeout fallback loses overlay data and logs a warning. The project I/O lock does not serialize all GUI/MCP mutations | `mcp_gui_project_snapshot` executes the two existing supplier choices; it uses a simulated GUI |
| Load | Decode then `project_apply::apply_project`; GUI `apply_and_refresh_project`, MCP `do_load_project` | Existing apply tears down/rebuilds through commands. An error after teardown does not mean the old document/runtime is unchanged | `project_apply_engine_state`, `mcp_project_load`; future all-or-none replacement includes path/baseline/history/assets |
| Bundle load/save | `bundle::load_bundle`/`save_bundle`; project JSON + metadata + WAV | The loader clears the supplied sample library before fully validating its input. Metadata/decode failure handling differs from strict V2 requirements | Existing example round trips plus new explicit PCM/editor sentinels; future corrupt-load preservation control |
| Autosave/recovery | `autosave_flow::write_recovery_snapshot` captures the GUI-built project and cloned library; worker writes RecoveryStore | Store persistence is separate from successful application of the recovered content. Store-only tests cannot establish a safe GUI replacement | `recovery_lifecycle`; new JSON/bundle recovery sentinels; future GUI failed-apply path |
| Rollback | MCP `capture_snapshot`/`restore_snapshot` in `mcp_bridge/analysis.rs` use the persistence build and apply | ProjectFile capture contains no SampleLibrary PCM. Reconstruction rollback is not an atomic canonical transaction and can itself fail after effects | Existing headless batch tests are bounded; future canonical transaction leaves no partial document/assets/history |
| GUI export | `audio/export.rs::build_loaded_export_engine`/`load_project_into_engine` | A separate engine reconstruction with different warning/send handling | Existing export chain test; future shared canonical renderer and explicit revision capture |
| CLI offline render | `run_render_command`, headless load, `OfflineEngineSession::new_with_scope` | Current render rebuilds from engine/session mirrors, rather than proving all source fidelity by the input-file digest alone | Existing render command/arrangement tests; ADR-0028/P04-R004 still gates the revisioned common job surface |

### Source findings requiring separate repair or qualification

These are source-level findings, not newly reproduced failure results. The audit
does not weaken an existing gate to make them disappear. A concrete reproduction
may narrow or disprove a finding; repairs require their own affected tests/review.

| Finding | Source boundary | Owner / falsifiable check |
|---|---|---|
| A partial GUI load can continue path/clean-state handling after apply reports failure | `project_flow::apply_and_refresh_project`; dialog load caller | Project lifecycle repair or 10B replacement: rejected load preserves document, path, dirty state, undo and recovery |
| MCP refresh/rollback does not have a single common history/path/baseline transition | `engine_events` project refresh; `mcp_bridge/analysis` rollback | 10B/10C: failed batches and replacement never apply stale refresh or mark previously unsaved work clean |
| Failed bundle open can clear existing samples before decode completes | `bundle::load_bundle` | Persistence repair or 10D open: invalid/missing archive leaves supplied library unchanged |
| Engine-rejected graph edges can remain in submission mirrors | `control_snapshot::publish`; engine `handle_connect` | 10A/10B: rejected connect followed by save contains no accepted edge |
| Sample edits/rollback cover different data than live sampler consumers | SampleLibrary edits, LoadSampleData sites, snapshot rollback | 10B/10D: edit and rollback PCM fixture checks both canonical assets and live publication policy |
| Discard/Open-cancel and patch-open paths can conflate discarded/modified/saved state | `project_flow` pending unsaved action; dialog patch load | 10C/11: cancelling the later picker does not falsely clean retained edits; patch import is an edit |
| Automation overwrite undo needs to restore the displaced point | Piano-roll point creation and `undo_flow` | History repair or 10C: replace point, undo, serialize exact original lane |
| V1 bundle metadata omits sample description and source | `BundleSampleEntry`; SampleMeta | 0B-03/10D: approved authored metadata has explicit persistence/conversion disposition |
| Save baseline is read after writing rather than supplied solely by a captured canonical revision | GUI save and `mark_saved` | 10C: edit during slow save remains dirty and is not claimed persisted |
| Existing decoding does not enforce the proposed V2 closed/versioned contract | `ProjectFile::load`, Patch and bundle decoders | 0B-03/10D: version/unknown-field changes require the selected explicit break before enabling |
| Export and other submission paths discard command outcomes | `audio/export.rs` and session/frontend send sites | Existing state-error invariant; repair with actual exhaustion/failed-send tests before asserting full apply |

These remain visible independently of product decisions. In particular, asking
whether to retain a feature does not establish that its current mutation is safe.

## P00B-T005: Omission fixtures

`crates/pertylizer/tests/phase_00b_omission_round_trip.rs` constructs explicit
non-default data for module positions, a visualizer module, groups/exposed ports,
canvas metadata, reversed effect order, master/return effect chains, persisted
focus, author, transport loop and automation. The named paths are checked before
the round trip, so a missing field cannot disappear from both expected/actual
payloads unnoticed. A deletion control removes each sentinel before decoding;
rejection or a changed decoded value establishes detection rather than silently
accepting its default. Controls precede the retained baseline in the test command
used for evidence collection.

The sample fixture checks the exact eight nonzero/zero PCM values, typed ID,
rate/channels/frame count, name, root note, crop and loop/crossfade across native
bundle and RecoveryStore bundle paths. It intentionally does not claim V1 retains
source/description, which BundleSampleEntry cannot encode.

The ordinary-file and RecoveryStore JSON paths compare the same project data.
These are persistence/store fixtures, not tests of GUI overlay extraction, a
real GUI timeout, transactional apply, V2 conversion or hardware behavior. Existing
MCP simulated-GUI tests likewise do not prove the full frontend capture path.

Commands:

```text
cargo test -p pertylizer --test phase_00b_omission_round_trip every_omission_sentinel_detects_a_dropped_field
cargo test -p pertylizer --test phase_00b_omission_round_trip
cargo test -p pertylizer --test project_io_round_trip --test project_apply_engine_state --test mcp_gui_project_snapshot --test recovery_lifecycle --test mcp_project_load
```

## Decision readiness and remaining work

T001/T003 have existing completed source/coverage records. This pass corrects
stale living summaries without rewriting their historical evidence. T004's table
records every named representative path at source-inspection depth; its findings
are limitations and future tests, not migration passes. T005 supplies new
file/store omission controls alongside the existing tests. T006/T007 are concrete
drafts whose unresolved acceptance points are explicit.

T002 now has source coverage for the current registered catalog/payloads, all
220 MCP names, interactive GUI boundaries, root/export/private suppliers,
protocols, formats, configuration, packaged content and worker/developer targets.
The [export visibility trace](phase-00b-export-visibility.md) resolves all 350
re-export parent chains, and the [final GUI coverage](phase-00b-gui-final-coverage.md)
closes the initially unread interaction spans. Explicitly unexecuted runtime
checks remain with their first consumers; they are not asserted as migration
verification or deferred source inspection.

Member dispositions still depend on the concrete product/API/catalog choices.
The 0B-07 candidate is an explicit proposed 22 retained / 4 observation replacements /
49 deferred type set, not a claim of current V2 lowering support. T006/T007 remain
Draft until the required canonical/revision/asset choices are accepted. T008 uses
PROCESS decision timing rather than accepting every historical ADR topic. T009
is the [Draft exit-readiness record](phase-00b-exit-review.md), not an accepted exit.

Phase 0B remains active and Phase 10 remains gated. The [delivery review](phase-00b-delivery-review.md) records qualified independent
reads, repairs and risk-selected quality results; source preparation does not
make the remaining product/contract approvals or migration tests pass. Full Phase 9 physical and production qualification remain
with their existing owners and are not part of this audit.

## Framework-managed preferences

The repository enables eframe 0.35.0's `persistence` feature. EguiBackend uses
default NativeOptions with app ID `pertylizer`. SynthApp overrides neither
`App::save` nor `persist_egui_memory`; a source search found no application
`insert_persisted`/`get_persisted` custom payload. The pinned upstream source
closes the formerly unverified storage question: native glow integration creates
storage from the viewport app ID, FileStorage uses the platform preference/data
directory's `app.ron`, and EpiIntegration saves window settings and egui Memory
when storage is available. The default `persist_egui_memory` returns true. This
is separate from AppSettings' explicitly saved window/preferences data.

Reproduce by checking `Cargo.lock` and Cargo.toml's eframe feature selection,
`EguiBackend::run` / `impl eframe::App for SynthApp`, and the exact resolved
package's `src/native/{glow_integration,epi_integration,file_storage}.rs` plus
`src/epi.rs::{App::save,App::persist_egui_memory}`. These are source observations,
not a GUI runtime persistence test. Storage creation or flushing can fail; the
audit does not promise a writable path. STATE-0065 records the whole framework
store at the inventory's existing section granularity, outside project schema
coverage. It is not a canonical project asset or authored musical field.
