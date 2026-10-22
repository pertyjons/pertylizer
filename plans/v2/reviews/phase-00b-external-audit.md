# Phase 0B: External Surfaces and Export Source Inspection

Date: 2026-10-21. Status: source inspection, not a phase exit.
Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.

The accompanying CAP ledger and export annex own member names and current status.
Codex reconciled this Claude source investigation with actual file enumeration,
the OSC sender/receiver arms and the current inventory. Final review is separate.
A no-caller observation means no repository caller found in the stated search,
not proof that external consumers do not exist. Proposed removals remain pending.


This is authoring research, not an independent review. I modified no files, ran no shell, build or MCP commands, and delegated nothing. Every reachability claim below comes from reading source, manifests and CI/packaging scripts and searching for callers. I executed nothing.

Reachability codes used in the tables:

- **S**: reached at runtime by the release package. Release builds use `cargo build --release` with the default features `gui-egui`, `mcp` and `osc`. The package contains `pertylizer`, `pertylizer-visualizer`, `assets/examples`, `pertylizer.toml`, the MCP configs and `.ai/README.md` (`packaging/assemble.sh`, `assemble.ps1`).
- **S-opt**: shipping code behind a non-default feature or runtime flag.
- **X**: exported only. It is public, but no shipping caller exists in the repo.
- **T**: test-only.
- **D**: developer or evidence target that is not packaged.

Dispositions are proposals only. No removal is approved; each one cites its pending decision.

## 1. Defects and contradictions to fix first

| # | Finding | Evidence | Consequence |
|---|---|---|---|
| F1 | **No note-on event ever reaches the visualizer.** The sender writes `instrument_id` as `OscType::Long`. The visualizer only accepts four `OscType::Int` arguments, so every message fails the match and is dropped. | `crates/synth_osc/src/sender.rs` (`NoteEvent::On` arm) vs `visualizer/src/osc_receiver.rs` (`handle_message`, `EVENT_NOTE_ON`) | Shipping wire mismatch inside protocol version 1. No sender, receiver or protocol test exists in `synth_osc`, `synth_osc_protocol` or the visualizer receiver. |
| F2 | `/synth/engine/cpu` is always 0 in release builds. | `EngineState::cpu_usage` is "zero when `rt-profiling` is disabled" (`synth_engine/src/state.rs`), and release does not enable `rt-profiling`. | The visualizer HUD shows a false 0 %, with no "unavailable" representation. This is a 0B-24 item. |
| F3 | Concurrent authoring initially had a missing source-audit link. | CAP-0511..0564 and CAP-0046 | Reconciled: `phase-00b-source-audit.md` now exists; no missing-evidence claim remains. |
| F4 | The visualizer is never checked by CI. | `quality.yml` has no visualizer step. Only tag-triggered `build.yml` builds it, in release, with no tests or clippy. | Protocol drift such as F1 is caught only at release time, and then only if it breaks compilation. |
| F5 | The visualizer README protocol table is stale. | `visualizer/README.md` § OSC Protocol | It omits the 4 cumulative engine counters. It says `/viz/ping` is 30 Hz (actually every 5 s, with meta). It lists `/synth/meta` as two arguments (actually three). It says Bevy 0.18 (manifest pins 0.19). |
| F6 | The `mcp` feature does not remove the MCP stack. | `synth_mcp` is a non-optional dependency of `pertylizer` (it pulls in rmcp, axum and tokio), and `pub mod mcp_bridge` is ungated. `mcp` gates the direct Tokio dependency/server startup and GUI reconciliation, project-refresh draining, layout publication, snapshot servicing and related V2 observation integration. | Disabling it does not remove the dependency stack, but does change these runtime mirror/GUI behaviors; default next-frame reconciliation must not be generalized to no-mcp builds. |
| F7 | A crate-level doc claim is stale. | The `synth_engine_v2` lib doc says "No other workspace crate depends on this one", but `pertylizer` has an optional edge through `v2-lowering`. `crate_boundary` tests the default-build half. | Doc contradiction, not a boundary breach. |
| F8 | First launch shows a false warning. | `AppSettings::load` sets `load_warning` for a missing file as well as a corrupt one, and `SynthApp::new` shows it as a status toast. | Low severity, but false error reporting. |

## 2. Public Rust exposure per crate

| Crate | Public module roots (count) | Crate-root `pub use` exposure | Reachability | Proposed disposition / owner |
|---|---|---|---|---|
| `pertylizer` (lib) | Root public modules include feature-gated `lowering` (`v2-lowering`/test) and `activity_log`/`gui` (`gui-egui`); exact declarations are in the export annex. `app_services`, `dirty` and `undo` are `pub(crate)`. Notable: `corpus` (V2 reference corpus) and `mcp_bridge` are public in the shipping library. | Re-exports whole crates `synth_core`, `synth_dsp`, `synth_engine`, `synth_modules`, `synth_sequencer`. Items: `Patch`; from `synth_engine`: `CommandSender, EffectChain, EngineCommand, EngineEvent, EngineHandle, EngineHub, Instrument, InstrumentId, MidiChannelSelection, ModuleGraph, ModuleId, PlayState, SequencerEngine, SynthEngine, VoiceAllocator`; from `synth_core`: `AudioBackend, AudioCallbackContext, AudioError, AudioProcessor, AudioStream, ModuleType, NormalizedValue, Param, SampleRate, StreamInfo`. | Root exports are available to Rust consumers; shipping calls come through the application binary, and external callers are not observable here. | Replace with a small Application facade (0B-09; ADR-0030; 10E). |
| `synth_engine` | 22 `pub mod` (`audio_input` and `control_snapshot` are private) plus `pub fn shared_song` | `commands`, `connectivity`, `cpu_tracker`, `effect_chain`, `event_priority`, `graph`, `hub`, `instrument`, `metering`, `recording`, `return_bus`, `sequencer_engine`, `shared_state`, `state`, `synth_engine`, `transactions`, `visual_state`, `voice`, `voice_allocator`, plus 30 `synth_core` param types. Line 48 onward of `lib.rs`. | Mixed: see §3. | Internal behind the facade (0B-09). |
| `synth_core` | 10 + `prelude` | audio (15), display (1), module_traits (29), params (~120), render (2), types (~80) | S (domain types) | Retain as an internal/domain crate. Newtypes migrate per ADR. |
| `synth_sequencer` | 14 + `prelude` | ids, automation, mod_grid, note, note_graph, note_processor, pattern, pitch, shared_song, song, time, track, and `input::{InputCommand, InputMultiplexer, InputSource, KeyboardInputSource}` (also in `prelude`) | S, except `input`, which is X | Internal; `input` per 0B-15. |
| `synth_modules` | 50 (`math`, 45 module files, 4 physical-modeling modules, `effects`) | One type per module, plus `effects::*` and 3 `synth_core` enums | S | Internal. Catalog scope per 0B-07. |
| `synth_dsp` | 8 | Filters, FFT/STFT, convolver, waveguide, and a **foreign type** `realfft::num_complex::Complex` | S | Internal. The foreign re-export becomes part of any facade it leaks into. |
| `synth_script` | 8 | `compile`, `parse`, `format`, `Diagnostic`, `Severity`, `Span`, `LineCol`, `CompileOptions`, `CompiledProgram`, `SourceInput`, `REFERENCE` (embedded `assets/yams.md`) | S | Internal. `REFERENCE` is an MCP content surface. |
| `synth_sampler` | 0 (all 6 modules private) | `Sample`, `SampleLibrary`, `SamplePlayer`, `load_wav`, `save_wav`, metadata types | S | Already the narrow-crate model. |
| `synth_mcp` | `bridge`, `error`, `server`, `types`, `v2_playback` | `SynthBridge`, `SynthMcpServer` (+`with_filter`), `McpSessionRegistry`, about 150 result DTOs, `serve_stdio`, `serve_http` | S | 10E MCP adapter (0B-17). |
| `synth_osc` | `addresses` (re-export shim), `config` | `OscTelemetry`, `OscSharedState`, `OscStatus`, `OscConfig` | S (GUI mode only) | 10E observation facade (0B-10). |
| `synth_osc_protocol` | `addresses` | 23 address constants, `PROTOCOL_VERSION`=1, network defaults, `InstrumentCategory` (re-exported as `synth_engine::InstrumentCategory`) | S, shared with the visualizer | 0B-10/0B-25. |
| `synth_config` | none | `RuntimeConfig`, `McpConfig`, `OscNetConfig`, `CONFIG_FILE_NAME`, `DEFAULT_MCP_PORT` | S (app and visualizer) | 0B-18. |
| `synth_engine_v2` | 33 `pub mod`, no root re-exports. `arena` and `producer_programs` are private. | — | S-opt (`v2-lowering`/`v2-mixed-app`); dev harnesses | Experimental; covered by the standing approval in AGENTS.md. |
| `pertylizer-visualizer` | binary only | — | S (packaged) | 0B-10 explicit consumer row. |

## 3. Named subsystems and exported-only surfaces

| Surface | Exact symbol / path | Consumers found | Reach | Proposed disposition / owner |
|---|---|---|---|---|
| Input multiplexer | `synth_sequencer::input::{InputMultiplexer, InputSource, InputCommand, KeyboardInputSource}`, exported at the root and in `prelude` | Only a stale doc comment in `gui/sequencer/mod.rs` | X | Remove at cutover (0B-15). |
| Transaction helpers | `synth_engine::transactions::{CommandBatch, BatchBuilder, TransactionalCommand, BatchResult, TransactionId}`; `TransactionId(pub u64)` has a public field | None outside `transactions.rs`. `synth_mcp::BatchResult` is an unrelated type with the same name. | X | Replace with the operation-result contract (0B-04/0B-09; CAP-0510). |
| Multi-client hub | `synth_engine::hub::{EngineHub, ClientHandle, ClientId, ClientPermissions, ClientType, HubError}`, also `pertylizer::EngineHub` | None. `CommandSync` docs warn that the hub pushes without bumping `enqueued`. | X | Remove from initial V2 (0B-09; ADR-0039; CAP-0017). |
| Priority event channel | `synth_engine::event_priority::*` | Only `hub.rs` | X | Remove (0B-15). |
| Visual state | `synth_engine::visual_state::{CableVisualState, MiniMeter, ModuleStyle, ModuleVisualState, Point}` | None | X | Remove (0B-15). |
| Per-module CPU tracker | `synth_engine::cpu_tracker::{ModuleCpuTracker, ModuleCpuStats, ModuleTiming, TimingBuffer}` | None | X | Remove (0B-15). |
| Stage profiling | `rt-profiling` feature; `EngineHandle::cpu_breakdown` → `CpuStageBreakdown` | GUI status-bar tooltip and Mod Grid view (`egui_backend.rs`, `mod_grid_view.rs`). OSC CPU is 0 without the feature (F2). | S (stub) / S-opt | Keep if useful; report "unavailable" honestly (0B-24). |
| Obsolete `gui::views` | `gui/views/{master_effects,meters}.rs` → `MasterEffectParams`, `MasterEffectUiState`, re-exported via `gui::app::state`; `draw_meter*` also re-exported from `gui::panels` | No constructor or caller. `draw_meter` and `draw_meter_horizontal` have no call site anywhere. | X | Remove (0B-15). |
| `EffectType` | `synth_engine::commands::EffectType` | Only `gui::views::master_effects` | X | Remove (0B-15). |
| Duplicate `ModuleTypeId` | `synth_engine::ModuleTypeId(pub String)` vs `synth_core::ModuleTypeId(String)` | The `synth_engine` one has no user | X | Remove the engine copy (0B-09). Newly found. |
| `PatchManager` | `pertylizer::io::PatchManager` (`list_patches`, `load_patch`, `save_patch`, `delete_patch`, `patch_exists`) | Shipping code uses only `PatchManager::default_patches_dir()` for dialog start directories. The instance methods are only unit-tested. | X (methods) / S (dir) | Remove the methods unless a user-library workflow is chosen (0B-16). |
| Directory settings | `DirectorySettings::{patches_dir, projects_dir}` | Read as fallback dialog directories. The GUI only resets them to `None`; no UI sets them, so a custom value requires hand-editing `settings.json`. | S (read) | 0B-16. |
| `default_patch()` | `pertylizer::patches::default_patch` (doc says "loaded on startup") | No caller | X | Remove or correct the doc. Newly found. |
| MCP tool filter | `SynthMcpServer::with_filter`, `with_registry_and_filter` | Only called with `&[]` | X | 0B-17. |
| Other engine root exports with no consumer outside `synth_engine` | `VoiceStealReason`, `PortVisualState`, `ModuleConnectivityStatus`, `MeteringSystem`, `ReturnBusChannel`, `SharedMeterState`, `SharedTransportState`, `NotePriority` | None in `pertylizer`, `synth_mcp` or `synth_osc` (internal use not checked) | X at the export | Confirm internal use per symbol; this belongs to the 0B-09 export audit. |

## 4. OSC addresses: producers, payloads and consumers (23)

The synth telemetry producer is the `osc-telemetry` thread (`synth_osc/src/sender.rs`). It is started only by `run_gui` unless `--no-osc` is passed. `--headless` never starts it, so CAP-0044 should say "GUI mode only". The synth telemetry consumer is the visualizer (`visualizer/src/osc_receiver.rs::handle_message`). Transport is UDP multicast 239.0.0.1:9000; `/viz/pong` goes back by unicast.

| Address | Sender payload and cadence | Visualizer handling | Gap |
|---|---|---|---|
| `/synth/meta` | i32 version, f32 sample rate, f32 rate; at start and every 5 s | Stores; warns on version mismatch | README lists only 2 args |
| `/synth/meta/seq` | i32; every tick, including idle | HUD | — |
| `/synth/meta/fft_freqs` | 128×f32; with meta | Band frequencies | — |
| `/viz/ping` | empty; with meta (every 5 s) | **Ignored** (falls through to `_`); pong is driven by any received packet | Producer-only signal; README says 30 Hz |
| `/viz/pong` | Visualizer → sender, at most every 2 s | Sender: idle/active switch and GUI `OscStatus` | — |
| `/viz/camera/mode` | **No in-repo producer** | Sets camera mode | Unauthenticated control input from any sender on the group/port (0B-10/0B-11) |
| `/synth/audio/rms` | f32×2; only when a client is active | Used | — |
| `/synth/audio/peak` | f32×2; active only | Used | — |
| `/synth/audio/fft` | 128×f32 from `master_scope`; active only | Used | — |
| `/synth/audio/centroid` | f32 | Used | — |
| `/synth/audio/flux` | f32 | Used | — |
| `/synth/event/note_on` | i32, i32, **i64**, i32; from `handle_note_on` and sequencer NoteOn | **Never matches (F1)** | Defect |
| `/synth/event/note_off` | i32, **i64**, i32 | Explicit no-op | Consumer-less |
| `/synth/event/cc` | i32 cc, f32, i32 channel; **only** pitch bend (128), mod wheel (1) and aftertouch (129) | 128 and 129 mapped; others go to `last_cc` | Generic `ControlChange` and `PolyAftertouch` are never emitted |
| `/synth/transport/state` | i32 playing, f32 tempo, f32 beats | Used | — |
| `/synth/transport/phase` | f32 | Used | — |
| `/synth/engine/voice_count` | i32 | Used | — |
| `/synth/engine/cpu` | f32 percent | Used | Always 0 in release (F2) |
| `/synth/engine/event_drops` | i32 delta (swap-to-zero), sent only when >0 | Used | Counts only OSC `NoteEvent` ring pushes. In `--headless`/`--no-osc` nobody takes the consumer, so the ring fills and the count grows unread. |
| `/synth/engine/recorded_flush_losses` | i64, cumulative | Used | Missing from README |
| `/synth/engine/send_truncations` | i64 | Used | Missing from README |
| `/synth/engine/deferred_drop_failures` | i64 | Used | Missing from README |
| `/synth/engine/seq_buffer_growths` | i64 | Used | Missing from README |

Proposed disposition for the whole family: Replace through the ADR-0027 observation facade, with an explicit schema and conformance test per retained address (0B-10, 10E). F1 should be repaired as an ordinary correctness fix; it does not need 0B-10.

## 5. File, schema, config, import/export and resource surfaces

| Surface | Symbol / path | Producers → consumers | Version and strictness | Reach | Proposed owner |
|---|---|---|---|---|---|
| Project `.ptz` / legacy `.json` | `project::ProjectFile`; `FORMAT_VERSION="1.1"`; `file_type:"project"` | GUI save/open, MCP save/load, render CLI, autosave | Project/Patch decoding is lenient; no V2 closed/versioned contract is established by these V1 readers | S | 10D converter input (0B-03) |
| Bundle `.ptz.zip` | `bundle::{save_bundle, load_bundle, BundleMetadata, BundleSampleEntry}`; `project.json`, `metadata.json`, `samples/{id}.wav` | GUI, MCP, recovery | `metadata.json` has no version. The module doc names the file `project.pertylizer` (stale). Omits sample description/source (0B-03). | S | 10D |
| Patch `.json` | `patch::Patch`; `version` defaults to `"1.0"` when missing | GUI open/save, MCP `save_patch`, render CLI | `#[serde(default)]` on a version field | S | 10D / 0B-20 |
| Group template `.json` | `patch::GroupTemplate`; `GroupTemplateManager` (`~/…/pertylizer/group-templates`) | GUI save/insert/open | No version or `file_type` field | S | 10D / 0B-07 |
| `settings.json` | `io::settings::AppSettings` (+ `gui-egui`-only `theme` and `font`) | GUI | Lenient; defaults on any error (F8) | S | User-settings store (0B-01) |
| Window persistence | `WindowSettings` written in `egui_backend.rs`; also eframe `persistence` with default `NativeOptions` and `app_id "pertylizer"` | GUI | Resolved by the source audit framework-preference trace: eframe 0.35.0 attempts window/egui Memory persistence in app.ron when storage is available; STATE-0065 | S | 11 |
| Recovery snapshots | `recovery::{RecoveryStore, RecoveryMeta}` (`…/pertylizer/recovery`, sidecar `.json`, at most 20 snapshots / 30 days) | Autosave thread → startup offer | Lenient sidecar | S | 10C/10D (0B-13) |
| Crash reports | `panic_hook::install` → `…/pertylizer/crashes/` | Any panic | Text | S | Host/service config |
| Runtime config | `pertylizer.toml` (`synth_config::RuntimeConfig`), next to the exe, then the CWD | App and visualizer | `#[serde(default)]`; parse error silently falls back to defaults (0B-18) | S | 10E |
| Render receipt / compare report | `render::RenderReceipt`, `compare::ComparisonReport`; `PROTOCOL_VERSION`=1 | CLI stdout or `--result-json` | Versioned | S | CAP-0042/0509 |
| WAV import/export | `synth_sampler::{load_wav, save_wav}`; `FileDialogMode::{ImportSample, ExportSample, ExportWav}`; `audio/export.rs` (`wav-export` thread) | GUI, MCP | — | S | 10D/11 |
| **Analyze window "Save WAV…"** | `gui/analyze.rs::AnalyzeWindow::wav_dialog` (separate from `FileDialogMode`) | GUI | — | S | **Missing from CAP-0519..0527** |
| Activity-log export | `FileDialogMode::ExportActivityLog` (`.txt`/`.log`) | GUI | — | S | 11 |
| Committed schemas | `schemas/{project,patch,bundle-metadata}.schema.json`, `descriptors.json`, `bundle.md` (from `bin/gen_schemas`) | `project.schema.json` is embedded via `include_str!` in `mcp_bridge.rs` for `get_project_schema` | **Not packaged** in the release zip | S (embedded) / D | 10D/10E |
| MCP resources | `synth://module-types/{type_key}`, `synth://patches/{name}`; `list_resources` silently drops bridge errors (`if let Ok`) | MCP clients | — | S | 0B-17 |
| Corpus manifest | `corpus::MANIFEST_VERSION=2`, `manifest.json` (`deny_unknown_fields`) | `bin/gen_corpus`, tests | Strict | D (but `pub mod corpus` is in the shipping lib) | Phase 0A utility |

## 6. Built-in and shipped content

| Content | Source | Reach | Notes / gap |
|---|---|---|---|
| 68 programmatic patches | `pertylizer::patches::categorized_patches` | S | CAP-0440..0507 have no disposition (0B-07) |
| 12 group templates (voice 3, effect 3, utility 4, tutorial 2) | `group_templates::categorized_group_templates` | S | Rows exist as CAP-0552..0563; their catalog disposition remains pending and their source-audit link now resolves. GUI identity is `GroupTemplateSource::BuiltIn(usize)`, i.e. position-based (session-only, not persisted). |
| 4 file patches | `assets/examples/patches/` (`hybrid_resonator`, `moog_resonant_sweep`, `robot-from-hell-audio-input`, `spatial_orbit`) | S (packaged; reached only by file-open) | The first two share names with built-ins (0B-20). No CAP rows. |
| 17 `.ptz` + 1 `.ptz.zip` example projects | `assets/examples/projects/` | S (packaged; file-open only) | No CAP rows. `resave_examples` rewrites them. |
| 7 bundled monospace fonts | `crates/pertylizer/assets/fonts/*.ttf` → `build.rs` `BUNDLED_FONTS` | S | CAP-0038 covers this; no per-font rows |
| Remix icon font | `third_party/egui-remixicon` (vendored fork) | S | — |
| Welcome logo | `assets/images/pertylizer.png` (`include_image!`) | S | — |
| YAMS reference | `synth_script::REFERENCE` | S (MCP `get_yams_reference`) | — |
| Packaged configs | `packaging/pertylizer.toml`, `packaging/mcp/{claude-code,codex,gemini,antigravity}`, `.mcp.json`, `.gemini/settings.json`, `.ai/README.md`, `README.md` | S | No CAP rows. Every config hardcodes port 9850. |
| `THIRD-PARTY-LICENSES.md` | repo root | **Not packaged** | Possible attribution gap in the release zip; worth checking. |

## 7. Bins, examples, benches, features

| Target | Path | Gate | Reach | Proposed disposition |
|---|---|---|---|---|
| `pertylizer` | `src/main.rs` | default | S | CAP-0040..0043, 0509 |
| `gen_schemas`, `gen_corpus`, `resave_examples`, `render_cost`, `render_profile` | `crates/pertylizer/src/bin/` (auto-discovered, no `required-features`) | none | D (built by `cargo build --release`, not packaged) | Keep as developer tools; add D rows |
| Examples `evd_0013_equivalence`, `evd_0014_cost`, `evd_0016_cpal_timestamps`, `evd_0016_midi_timestamps`, `v2_cpal_output`, `v2_live_session` | `crates/pertylizer/examples/` (four have `test = true`) | dev-deps incl. `synth_engine_v2`, Linux `alsa`/`rustix` | D | Evidence harnesses |
| V2 examples `evd_0009…`, `evd_0010…`, `evd_0016_host_time`, `evd_0017…`, `mono_path_cost`, `quantum_cost` | `crates/synth_engine_v2/examples/` | — | D | Experimental |
| `synth_script` example `demo` | `crates/synth_script/examples/demo.rs` | — | D | — |
| Benches `audio_profile`, `yams_audio` | `synth_engine/benches`, `synth_script/benches` | — | D | — |
| Features | `pertylizer`: `gui-egui`, `mcp`, `osc` (default), `v2-lowering`, `v2-mixed-app`, `rt-profiling`, `egui-inspection`. `synth_engine`: `rt-profiling`. `synth_engine_v2`: `simulated-ingress` (default), `mixed-transfer-rehearsal`. `synth_osc_protocol`: `serde`. | — | — | CAP-0047 **omits** the last three crates' features and misstates `mcp` (F6). Runtime environment variables: `RUST_LOG`, `EGUI_INSPECTION`. |

## 8. Background threads (shipping code)

| Thread | Spawn site | Mode |
|---|---|---|
| `mcp-server` (tokio multi-thread runtime + axum) | `main.rs::run_gui` | GUI + `mcp` |
| tokio runtime (stdio) | `main.rs::run_headless_mcp` | `--headless` |
| `osc-telemetry` | `synth_osc::OscTelemetry::start` | GUI + `osc`, unless `--no-osc` |
| `mcp-recording-drain` (10 ms poll) | `AppSynthBridge::new` (`mcp_bridge.rs`) | Every mode that constructs the bridge |
| `null-audio` | `audio/backends/null_backend.rs` | Headless, or GUI fallback |
| CPAL callback threads | `cpal_backend.rs` (owned by CPAL) | GUI |
| midir input thread | `io/midi.rs` (owned by midir) | GUI with MIDI |
| `pertylizer-autosave` | `gui/egui_backend/autosave_flow.rs` | GUI |
| `analyze-render` | `gui/analyze.rs` | GUI, on demand |
| `wav-export` | `audio/export.rs` | GUI/MCP export |
| `render-load` | `render/headless.rs` | Render paths |
| `convolver-ir` | `synth_modules/src/effects/convolver.rs` | IR preparation |
| rayon global pool (N−1 threads, minimum 2) | `main.rs` | All modes |
| `audio-retirement` | `audio/backends/retirement.rs` | S-opt `v2-lowering` |
| `osc-reader` | `visualizer/src/osc_receiver.rs` (panics via `expect`/`unwrap_or_else(panic!)` on socket errors) | Visualizer |

## Follow-up boundaries

The final delivery ledger/annex supplies newly enumerated member rows. Pending
source details (including the actual use of individual
exports) must remain explicit where the source investigation did not establish
them. Do not convert an X/proposed removal into an approved removal merely by
adding a row. Source findings F1/F2 and the configuration/schema limitations
remain separate from a future protocol or product simplification decision.
