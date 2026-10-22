# Phase 0B: Public Export Visibility and Gate Trace

Date: 2026-10-21. Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.
Status: source classification; product API choices remain pending.

This fresh Claude source investigation resolves module parents, aliases,
feature/test/path gates and known workspace use for all 350 re-export records.
It did not run tools outside Read/Grep/Glob or delegate. Codex reconciles the
CAP range with the annex; independent semantic review is a separate fresh Codex
read of these Claude-authored findings. No removal is approved or implemented.

## Coverage check
- `crates/*/src` has 418 line-leading `pub use` lines in 75 files. Taking out the 68 in `patches/mod.rs` (already CAP-0440–0507) leaves exactly **350 lines in 74 files**. The reported per-file ranges reconcile with CAP-0565–0914; Codex checked that the table covers every allocated annex identifier. This is bounded declaration/parent-chain coverage, not a proof of all possible public API behavior or macro expansion.
- For each of the 74 files I read every `mod`/`pub use`/`cfg`/`#[path]` line and each parent up to the crate root. I did not read every function body.
- Rustdoc under `target/doc` was used only to check default-feature exposure. Where I checked, it matched the source: `lowering` and the `mixed-transfer-rehearsal` items are absent, and the default `simulated-ingress` items are present.
- No manifest has `publish = false`, so external consumers are **unknown for every public route**. The visualizer imports no annex route.

## Legend
**Role:** **R** = the only public path to the item; **A** = an alias of a path that is already public; **P** = private supplier with no public path of its own.

**Gates:**
- **all**: unconditional
- **G**: `gui-egui`
- **L**: `v2-lowering`
- **M**: `v2-mixed-app`
- **SI**: v2 `simulated-ingress` (on by default, and always on when L is)
- **RH**: v2 `mixed-transfer-rehearsal` (opt-in; M turns it on)

Totals: **26 P rows** and **69 gated rows** (20 G, 6 L, 9 M, 22 SI, 12 RH); the other 281 are ungated.

**Consumers** are named only where code uses that exact re-export path. "Not named" does not mean unused: an item can still appear as an unnamed return or field type.

## pertylizer (CAP-0565–0644)
| CAP | Source | Public path (gate) | Role / how it differs | Who uses this path | Proposed owner |
|---|---|---|---|---|---|
|0565–0569|analysis/mod.rs|`pertylizer::analysis::*` (all)|A of 5 public submodules. 10 names (BassDrumAlignment, BassPitchStability, the 6 Drum*, FunctionDistribution, TensionStats) are **different types** from the same-named `synth_mcp` DTOs|MCP impl (shipping) uses 10 of 35 names (`infer_all_profiles`, InstrumentProfile, Role, DrumComponent, DrumNote, KickOnset, BassOnset, KeyMode, ChordInput, CadenceKind). The other 25 are not named|0B-09: make internal|
|0570–0571|audio/backends/mod.rs|`audio::backends::{CpalBackend,NullBackend}` (all)|R (private backend files)|none|0B-09|
|0572–0574|audio/mod.rs|`audio::{…}` (all)|A of backends and `synth_core`|`main.rs` (shipping): AudioHostTrait, BufferSize, ChannelCount, DeviceSampleRate, StreamConfig. GUI and `mcp_bridge`: AudioHostTrait, StreamConfig. 9 names not named|0B-09: host lifecycle is a facade candidate|
|0575; 0576–0577|audio/traits.rs; audio/types.rs|none (private modules)|P → 0573/0574. Also used inside the crate by the backends, `retirement` (L) and `input`. 0577 exists separately because `DeviceSampleRate` is not at the `synth_core` root|crate only|implementation detail|
|0578–0580|compare/mod.rs|`compare::*` (all)|A|`main.rs` (shipping): COMPARE_PROTOCOL_VERSION, CompareCommand, run_compare_command. Tests: ComparisonReport. EVD examples: Signal|CLI contract (CAP-0509) / 0B-09 jobs|
|0581–0584; 0585|composition/mod.rs; quantize_scale.rs|`composition::*`; `composition::quantize_scale::ScaleTieBreak` (all)|A. 0585 aliases the external `synth_sequencer::ScaleTieBreak`|`composition_impl` (shipping MCP) uses 10 names; 5 result/error types not named|0B-09: make internal|
|0586, 0587, 0591|gui/app/mod.rs, app/state.rs, views/mod.rs|`MasterEffectParams` and `MasterEffectUiState` at `views::master_effects`, `views`, `app::state`, `app` (G)|A ×3: four paths to two types|none|**0B-15 remove**|
|0589, 0590, 0592|gui/panels/mod.rs, views/meters.rs, views/mod.rs|`draw_meter*` at `panels::meters`, `panels`, `views::meters`, `views` (G)|A ×3|none, and no call site anywhere|**0B-15 remove**|
|0588|gui/mod.rs|`gui::EguiBackend` (G)|A|none (`create_backend` uses the `egui_backend::` path)|0B-09|
|0593|gui/widgets/mod.rs|`widgets::{Theme,set_theme,theme,with_theme_mut}` (G)|A of public `gui::theme`|none (all 47 users import `gui::theme`)|0B-09: drop alias|
|0594–0605|gui/widgets/mod.rs|`gui::widgets::*` (G)|R (12 private submodules)|GUI views (shipping). Not named outside `widgets/`: InlineEdit, icon_text_button, log_suffix_slider, paint_marker_corners, EnvelopeChanges, draw_adsr_curve, ModuleFrame, blend_rgb, draw_module_footer, Meter, draw_level_meter, ModMarker, ParamChange, the 3 tooltip functions, the 3 Waveform types|0B-09: `pub(crate)`|
|0606–0610|io/mod.rs|`io::*` (all)|0606 and 0610 are A. 0607–0609 are R (private modules)|`main.rs` (shipping): AppSettings. `patch.rs`: AtomicWriteError. GUI: GroupTemplate* (3), MidiHandler, PatchManager. MidiError and PatchInfo not named|0B-16 (PatchManager); 0B-01 (settings); otherwise 0B-09|
|0611–0615|lib.rs|`pertylizer::{synth_core,…}` whole-crate re-exports (all)|R: exposes every item of five crates, including 0B-14/15 targets|`synth_core`: `main.rs`, bins, EVD examples. `synth_engine`: `main.rs`. `synth_sequencer`: `evd_0013` only. `synth_dsp`, `synth_modules`: none|0B-09: replace with facade|
|0616–0618|lib.rs|`pertylizer::{Patch, engine items ×15, core items ×10}` (all)|A|**none anywhere**|0B-09. 0B-14 covers EngineCommand/EngineEvent variants; 0B-09 / ADR-0039 covers EngineHub|
|0628–0633|lowering/mod.rs|`lowering::*` (**L**; the `cfg(test)` build is crate-internal only)|A|none via this root path|standing V2 approval / 0B-09|
|0619–0622|lowering/app.rs|`lowering::app::{mixed_resources, Mixed* ×14, SoftwareSource}` (**M**); `NativePcm* ×4` (**M + Linux**)|R: `mixed` is `pub(crate)`. The `mixed_resources` alias is the only public path to `mixed::resources`|GUI `v2_flow` (G+M); lowering tests|ADR-0088 opt-in / 0B-09|
|0623–0626; 0627|lowering/mixed/mod.rs; mixed/pcm/mod.rs|none|P (M). 0627 renames InputReport, PcmError, PcmTake to MixedPcm*. Its source is `#[path="../../pcm.rs"]` (= `lowering/pcm.rs`), which `examples/support/v2_pcm.rs` also compiles|crate only|implementation detail|
|0635–0637; 0634|mcp_bridge.rs; mcp_bridge/analysis_impl.rs|`mcp_bridge::*` (**all**; ungated, which confirms audit finding F6)|R via globs: 36 names (31 analysis, 4 composition, 1 discovery). **20 are `#[doc(hidden)]`**, so rustdoc undercounts. 0634 is P|`gui/analyze.rs` (G): `analyze_rendered_buffer`. 13 integration tests use 25 more. The shipping MCP calls them module-locally, not via this path|0B-17: `pub(crate)` plus a test-support seam|
|0638–0639|patch.rs|`patch::{categorized_group_templates, categorized_patches, example_patches}` (all)|A|`group_template_manager`; GUI. `example_patches` has no caller anywhere|0B-07 / 0B-09|
|0640–0644|render/mod.rs|`render::*` (all)|A (0640 aliases `audio::wav_format`)|`main.rs` (shipping): 6 names. Bins, examples, MCP impl, corpus. AppliedMix, MixSelectionError, RenderReceipt, WavRenderOutcome not named|CLI render contract (CAP-0042/0509)|

## synth_core, synth_dsp, synth_engine (CAP-0645–0751)
| CAP | Source | Public path | Role / how it differs | Who uses this path | Owner |
|---|---|---|---|---|---|
|0645–0646|audio/mod.rs|`synth_core::audio::*`|R. The only path to `DeviceSampleRate`|everywhere|keep (domain crate)|
|0647–0652|lib.rs|root|A. 0647 omits DeviceSampleRate. 0650 adds 5 types defined in `params/mod.rs`. 0652 adds Clampable and Interpolate|every crate|keep|
|0653–0654|lib.rs, inline `prelude`|`synth_core::prelude::*`|A|1 use (`synth_modules/oscillator.rs:926`)|0B-09|
|0655–0656|module_traits.rs|`module_traits::{Hertz…, Waveform…}`|A, and doubles as the module's own import|none|0B-09: change to a private `use`|
|0657–0697|params/mod.rs|`synth_core::params::*`|R (41 private submodules); root re-exports them again|everywhere|keep|
|0698–0702|script/mod.rs|`synth_core::script::*` (not at root)|A|95 path uses in 6 crates|keep|
|0703–0717|types/mod.rs|`synth_core::types::*`|R; root re-exports them again|everywhere|keep|
|0718–0726|synth_dsp/lib.rs|root|A. 0726 is the external type `realfft::…::Complex`|4 crates. DelayLine, FdnStereoOutput, StereoBiquad, StereoSvf not named; Downsampler and poly_blep used only via their module paths|internal|
|0727–0728|synth_engine/instrument.rs|`instrument::{InstrumentId, InstrumentCategory}`|A of the external `synth_core` and `synth_osc_protocol` types|pertylizer (8 files)|0B-09 / 0B-10|
|0729–0747|synth_engine/lib.rs|root|A|pertylizer (shipping), `synth_osc`. Audit §3 already lists exported-only 0731, 0733, 0735, 0744, 0745, EffectType and engine ModuleTypeId|0B-09; **0B-14** for 0729 variants; **0B-15** for 0731, 0733, 0745, EffectType|
|0748|synth_engine/lib.rs|34 `synth_core` param aliases|A|1 (`synth_engine::ModuleType` in `egui_backend`)|0B-09: drop|
|0749–0751|visualizers/mod.rs|`visualizers::*` (not at root)|R|`module_factory` (shipping)|0B-09|

## synth_engine_v2 (CAP-0752–0795)
All of these are experimental. The standing clean-break approval is confined to this crate and repo-local development/test consumers, not arbitrary application consumers or persisted/wire contracts; pertylizer reaches the crate only through L/M or dev-dependencies.

| CAP | Source | Public path (gate) | Role | Who uses this path |
|---|---|---|---|---|
|0763|host.rs|`host::input` module alias (SI)|R: the only path, because `…loop_capture::ordered` is `pub(crate)`. 26 items (9 capture, 4 clock, 11 types, 2 local); rustdoc agrees|pertylizer V2 examples|
|0764; 0765|host.rs|`host::NoteCaptureControl` (SI); `host::*` 15 types (all)|R|0764 not named; 0765 used by V2 tests and pertylizer lowering/examples|
|0752–0753|host/live.rs|`host::live::*` (SI)|R|`v2_live_session`, V2 tests|
|0758–0762; 0754|host/session.rs; session/source.rs|`host::session::{SessionCaptureControl, 6 SessionSource*, 10 Session*, loop_transfer (9 items), 3 Loop*}` (SI)|R (only paths to `ordered::transfer`). 0754 is P|examples, `mixed_source_bridge`. SessionCaptureControl and LoopSessionPrepareError not named|
|0757; 0755–0756|session/transfer.rs; transfer/replacement.rs|`…::transfer::ContinuationLimits`; `…::replacement::{4}` (SI)|R|pertylizer `lowering/live*.rs` (L)|
|0766|ingress.rs|`ingress::{ReleaseCause, ReleaseGroup}` (all)|R|ReleaseCause used; ReleaseGroup not named|
|0767|ir.rs|`ir::{5}` (all)|R from private `ir/producer_programs.rs`, which is a different file from the crate-root private module the audit mentions|`tests/admission`; 4 names not named|
|0768, 0770, 0771, 0782, 0795|observe, profile, publish (`#[path]` hot), script, time|module paths (all)|R|0768, 0770, 0771 (Publication) and 0795 used; SealedBatch and 0782 not named|
|0769, 0777, 0781|plan, notes/projection, render migration|(SI)|R|0781 used by lowering/live; 0769 and 0777 not named|
|0778; 0779|recording/notes.rs; recording.rs|`recording::notes::*` 13 (SI) **plus SoftwareSoundKind/Outcome (RH only, absent from rustdoc)**; `recording::*` 10 (all)|R|lowering/mixed (M), examples, tests|
|0772–0776|…/ordered/input{,/capture,/capture/transfer}.rs|none|P → 0763 (SI)|—|
|0780|render.rs|`render::Rehearsal*` (RH)|R|V2 tests|
|0793; 0794|stream.rs|`stream::Mixed*` (RH); 14 `Mixed*` names (**all**)|R|lowering/mixed (M), V2 tests. In 0794 only MixedJoined* are named|
|0783–0792|stream/mixed{,/reset,/transfer,/transfer/publication}.rs|none|P (RH)|—|

## synth_mcp, synth_modules, synth_osc, synth_sampler, synth_script, synth_sequencer (CAP-0796–0914)
| CAP | Source | Public path | Role | Who uses this path | Owner |
|---|---|---|---|---|---|
|0796|synth_mcp/bridge.rs|`bridge::{AnalysisScope,RenderQuality}`|A of external `synth_core` types|synth_mcp tools via `crate::bridge::`|0B-17|
|0797–0800|synth_mcp/lib.rs|root|A|pertylizer `mcp_shared`, `mcp_bridge`, tests. AnalysisScope/RenderQuality at root: none|0B-17|
|0801–0826|synth_modules/effects/mod.rs|`effects::*`|A|`module_factory` (shipping)|internal / 0B-07|
|0827–0870; 0871; 0872|synth_modules/lib.rs|root|A. 0871 covers only 18 effects; **9 effects are omitted at root** (CrossoverSplitter, EnsembleChorus, GranularFx, ModalResonator, ReverseGateReverb, ShimmerReverb, SpectralBlur, TransientShaper, Vocoder). 0872 aliases external `synth_core` types|`module_factory`, `synth_engine`, benches. 0872: none|internal; 0B-09 drop 0872|
|0873; 0874|synth_osc addresses.rs; lib.rs|`addresses::*` (A of external `synth_osc_protocol`); `OscConfig` (A)|A|sender uses addresses internally; the visualizer bypasses them. `main.rs` (osc) uses OscConfig|0B-10|
|0875–0880; 0881|synth_sampler lib.rs; types.rs|root is the **only** path (all modules private); 0881 is P|R / P|`synth_modules`, pertylizer|keep|
|0882; 0883–0887|synth_script ast.rs; lib.rs|`ast::DurationUnit` (A of `lexer::`); root (A)|A|`fmt.rs` internally. Root: pertylizer uses compile, CompileOptions, format; 7 names not named at root|internal|
|0888; 0914|synth_sequencer ids.rs; pitch.rs|aliases of `synth_core::InstrumentId` / `Velocity`|A|via the root, widely|0B-09|
|0889–0903 (except 0893)|synth_sequencer/lib.rs|root|A|`synth_engine`, `synth_mcp`, pertylizer|internal|
|0893; 0904–0913|lib.rs; inline `prelude`|`input::*` at root; `prelude::*`|A|**none** (only a doc comment mentions input)|**0B-15** (0893, 0907); 0B-09 for the prelude|

## Cases outside the annex, or that rustdoc can't show
1. **Macros:** six `#[macro_export]` macros in `synth_core/types/macros.rs` are public at the `synth_core` root. They are not `pub use`, so the annex misses them; only `synth_core` uses them.
2. **Rustdoc artifacts:** rustdoc renders pages under `recording/notes/loop_capture/ordered/{input,transfer}/`, but `ordered` is `pub(crate)`, so those paths can't be named. The real paths are 0763 and 0760. Separately, `loop_capture` itself publicly exposes 7 items that are outside the annex.
3. **Rustdoc blind spots:** 20 `doc(hidden)` names in `mcp_bridge` and all RH items. Their exposure comes from reading source, not compiling.
4. **Glob shadowing:** none under default features. The rustdoc item counts for `mcp_bridge` (17), `host` (17) and `host::session` (20) match the glob expansions. Shadowing under RH or M is untested.
5. **Stale doc paths:** `synth_dsp/oscillators.rs:15` and `synth_core/params/oscillators.rs:586–587` reference `pertylizer::dsp`, `pertylizer::engine` and `pertylizer::types`, which don't exist. Both blocks are ```` ```ignore ````, so nothing compiles them.
6. **Facade naming hazards:**
   - `synth_sampler::BitDepth` (an enum) and `synth_core::BitDepth` (a newtype) are different types with the same name.
   - Ten `analysis` names collide with `synth_mcp` DTOs (listed in the CAP-0565–0569 row).
   - These look like separate types but are the same `synth_core` type: `synth_sequencer::{Velocity, InstrumentId}`, `synth_sampler::SampleId`, `synth_engine::InstrumentId`.
7. **Corrections to the external audit:**
   - The "private `producer_programs`" note doesn't cover `ir::producer_programs`, whose items are public through 0767.
   - The `lowering` "test" gate is not an external path.
   - `pertylizer`'s root item re-exports (0616–0618) have zero consumers in the workspace.

## What remains
- **Product API selection** under 0B-09/14/15 (and 0B-07/10/16/17): untouched, and no removal is approved.
- **Compile check of the opt-in gates:** RH, M and M+Linux exposure, plus doc-hidden exposure, are established by reading source only. Building docs with `--features v2-mixed-app` and with v2 `--features mixed-transfer-rehearsal` would confirm them. I don't know how fresh `target/doc` is, though it matched source wherever I checked.
- **Per-name consumer census** for the large flat lists, needed only if the annex becomes a drift gate: `synth_core` root and params, `synth_engine` root, `synth_sequencer` root, `synth_mcp::types` (~150 DTOs), CAP-0793, and `synth_modules` root.
- **Public items that aren't re-exports** (ordinary `pub` items in public modules) are outside this annex and not censused.
- **Annex text:** the rows still say "Investigating" because I didn't edit anything. Moving these findings into the annex is a normative evidence change, so it needs an independent semantic review by a different model family (for example `codex review --uncommitted`) before acceptance.

## Delivery reconciliation

Codex checked every annex CAP identifier against the parent-chain table: all
350 are covered, with the synth_sequencer 0893 exception assigned to its explicit
input/prelude row rather than the surrounding range. Twenty-six private supplier
records are distinguished from public routes in the annex. The six root macro
exports are now separate CAP members. Unknown external callers remain unknown.

The delivery additionally compiled `cargo doc --workspace --all-features --no-deps`
and `cargo doc -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --no-deps`.
Both completed locally; the default workspace documentation command also belongs
to the complete gate. These build checks corroborate the source-defined cfg
surfaces, not a per-symbol consumer or public API compatibility test. Generated
rustdoc is regenerable build output, not a retained supported-API manifest.
