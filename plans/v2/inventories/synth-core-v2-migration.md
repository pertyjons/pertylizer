# Stage 0 Slice 1 Inventory: `synth_core` Usage Across V2, Probes, and Studio

| Field | Value |
|---|---|
| Status | Active — Stage 0 slice 1 deliverable for review before writing `synth_core_v2` |
| Authority | [ADR-0104](../decisions/ADR-0104-v2-catalogue-and-crate-independence.md), [native-catalogue-completion.md](../native-catalogue-completion.md#stage-0-synthcorev2) |
| Audited revision | `903ab006` (2026-12-07) |
| Discovery method | Exhaustive Rust path extraction (comment/string-stripped `use` trees, inline paths, `use synth_core::params::*` glob expansion, and `#[path]` includes) cross-checked against `crates/synth_core/src/lib.rs` |
| Canonical `synth_core` items | **198** (every item classified exactly once below) |

## Summary of Scope and Totals

| Scope | Rust files naming `synth_core` | Notes |
|---|---:|---|
| `crates/synth_engine_v2/src/` | 64 | Production code and inline unit tests |
| `crates/synth_engine_v2/tests/` | 17 | 14 code + 2 active string-scan/audit tests (`crate_boundary.rs`, `render_loop_purity.rs`) + 1 comment-only (`inserts.rs`). **Mandatory slice 3–4 audit migration:** `render_loop_purity.rs` reads `../synth_core/src/script/{eval,bytecode}.rs` and `../synth_core/src/hash.rs` (lines 143–145, 220, 242, 364, 1983–2016) and pins 20+ `synth_core::*` call strings (lines 1279–1322); it must retarget `synth_script_v2` and migrated V2 kernel helpers to preserve real-time purity coverage |
| `crates/synth_engine_v2/examples/` | 1 | `evd_0016_host_time.rs` (`DeviceSampleRate`) |
| `crates/synth_project_v2/src/conversion/` | 60 | Out of 132 total Rust files; 131 (59 naming `synth_core`) move to `synth_v1_import`, while `conversion/project/fresh.rs` (no V1 import vocabulary; uses only 5 Group A units `Cents`, `Gain`, `Hertz`, `MidiNote`, `Seconds` for `ProjectFileRoot::create_initial` and Studio) relocates into native `synth_project_v2::authoring::save` and migrates to `synth_core_v2` in slice 3 |
| `crates/synth_project_v2/src/authoring/` | 51 | 50 code + 1 string literal (`parameter_domains/register.rs:454`); 25 move to `synth_v1_import` alongside 23 companion non-`synth_core` legacy files (48 moving total, incl. `save/root/import.rs` & `import/runtime.rs`), and 25 code files + `register.rs` stay native |
| `crates/synth_project_v2/src/` (other) | 32 | Native model, values, format types, tuning, assets, note shaping |
| `crates/synth_project_v2/tests/` (excl. fixtures) | 119 | Native tests migrate off `synth_core`; V1 import tests move to `synth_v1_import`; named V1 comparison oracles retain dev-only `synth_core` per ADR-0104 clause 7 |
| `crates/synth_project_v2/tests/fixtures/serialization_probe/` | 6 direct (+2 `#[path]`) | `legacy_parameters.rs` and one legacy-rounding test in `strict_json.rs` move with `synth_v1_import`; remainder migrates to `synth_core_v2` and `synth_project_v2` |
| `crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/` | 0 direct (+2 `#[path]`) | Uses `synth_core` solely through `#[path]` test fixtures `note_rack_fixture.rs` and `sample_map_fixture.rs` |
| `experiments/pertylizer-studio/src/` | 15 direct (+1 `#[path]` naming `synth_core`) | `native_configurations.rs` (`views/module/tests.rs:26`) names `synth_core`; a 2nd `#[path]`, `project_runtime_conversion_limits.rs` (`song.rs:2`, pulling `project_note_limits.rs`), imports `conversion::*` and `copy::legacy_modules::*` and migrates to `synth_v1_import`. Drops direct `synth_core` and `synth_script` |

### Destination Totals (198 Canonical Items)

| Group | Destination | Items |
|---|---|---:|
| A | `synth_core_v2` (shared unit / identity / count layer, no `serde`) | 18 |
| B | Engine-only types and kernels (`synth_engine_v2`) | 23 |
| C | Format / authoring-only types (`synth_project_v2`) | 5 |
| D | Catalogue choices and SID registers (split: format in `synth_project_v2`, executable in `synth_engine_v2`) | 42 |
| E | Tuning (ADR-0025 owners: `synth_project_v2::tuning` and `synth_engine_v2::tuning`) | 2 |
| F | Scripts (`synth_script_v2`, unchanged YAMS source text) | 11 |
| G | V1 vocabulary (`synth_v1_import` and gated dev-only V1 comparison oracles in `synth_project_v2`) | 96 |
| H | Special `unsafe`-bearing test fixture (`DenormalGuard` — test-only V2 helper approved 2026-12-07 under ADR-0104 clause 8) | 1 |
| **Total** | | **198** |

## 1. Complete `synth_core` Item Classification (198 Items)

### Group A — `synth_core_v2` (18 Items)

All 18 types satisfy Stage 0's seven standards: private fields, fallible `new`/`TryFrom` with a `thiserror` error naming type and value, no public `new_unchecked`, exact stored value (including the sign of zero), no `serde`, and `thiserror` as the crate's sole normal dependency. `NormalizedValue`, `BipolarValue`, and `Velocity` additionally provide a named `saturating` constructor (mapping `NaN` to `0.0`) for real-time audio/parameter paths where saturation is documented domain behavior.

| `synth_core` item | `synth_core_v2` representation and domain | V2 type replaced (and kept layer-up types) | Consumers |
|---|---|---|---|
| `synth_core::Hertz` | f32 (finite, signed) | synth_engine_v2::quantities::Frequency | eng/src:13, eng/tests:2, proj/src:3, proj/auth:5, proj/conv:3, proj/tests:9, ser-probe:1, ser-probe(path):1, map-probe(path):1 |
| `synth_core::Seconds` | f32 (finite, >= 0.0) | synth_engine_v2::quantities::Seconds | eng/src:4, eng/tests:2, proj/src:3, proj/auth:3, proj/conv:3, proj/tests:10, ser-probe:2, studio:4 |
| `synth_core::Milliseconds` | f32 (finite, >= 0.0) | — (wrapped by format types) | eng/src:7, eng/tests:3, proj/src:2, proj/conv:1, proj/tests:4 |
| `synth_core::Gain` | f32 (finite, signed) | synth_engine_v2::quantities::GainFactor | eng/src:2, eng/tests:5, proj/src:3, proj/auth:9, proj/conv:4, proj/tests:23, ser-probe:1, map-probe(path):1, studio:2 |
| `synth_core::Decibels` | f32 (finite, signed) | — (wrapped by format types) | eng/src:5, eng/tests:3, proj/src:1, proj/conv:1, proj/tests:1 |
| `synth_core::Cents` | f32 (finite, signed) | — (engine Cents stays ±12,000 bend domain) | eng/src:2, eng/tests:2, proj/src:4, proj/auth:5, proj/conv:3, proj/tests:13, ser-probe:2, ser-probe(path):1, map-probe(path):2 |
| `synth_core::Semitones` | f32 (finite, signed) | — (wrapped by format types) | eng/src:3, eng/tests:2, proj/src:5, proj/auth:3, proj/conv:1, proj/tests:7 |
| `synth_core::Ratio` | f32 (finite, > 0.0) | — (wrapped by CompressionRatio) | eng/src:2, eng/tests:1, proj/src:1, proj/tests:1 |
| `synth_core::NormalizedValue` | f32 (finite, [0.0, 1.0]; checked new + saturating) | synth_engine_v2::quantities::NormalizedLevel | eng/src:9, eng/tests:3, proj/src:2, proj/auth:4, proj/conv:7, proj/tests:7, ser-probe:1 |
| `synth_core::BipolarValue` | f32 (finite, [-1.0, 1.0]; checked new + saturating) | synth_engine_v2::controller::BipolarLevel (wrapped by BipolarAmount) | eng/src:5, eng/tests:6, proj/src:2, proj/auth:2, proj/conv:4, proj/tests:5 |
| `synth_core::SampleRate` | f32 (finite, > 0.0) | synth_engine_v2::quantities::SampleRate | eng/src:11, proj/tests:3 |
| `synth_core::audio::DeviceSampleRate` | u32 (> 0; MAX_SUPPORTED = 192_000) | — (wrapped by SourceSampleRate) | eng/src:2, eng/ex:1, proj/src:2, proj/auth:5, proj/conv:1, proj/tests:24, ser-probe:2, map-probe(path):1 |
| `synth_core::Bpm` | f64 (finite > 0.0, finite period per ADR-0049) | synth_engine_v2::tempo::Bpm | eng/src:2, eng/tests:2, proj/conv:1, proj/tests:7 |
| `synth_core::MidiNote` | u8 (0..=127) | synth_engine_v2::quantities::KeyIdentity | eng/src:6, eng/tests:2, proj/src:12, proj/auth:23, proj/conv:8, proj/tests:30, ser-probe:2, ser-probe(path):1, map-probe(path):2 |
| `synth_core::MidiChannel` | u8 (1..=16) | — | eng/src:23, eng/tests:2, proj/src:2, proj/auth:1, proj/conv:1, proj/tests:3 |
| `synth_core::MidiCcNumber` | u8 (0..=127) | synth_engine_v2::controller::MidiController | proj/src:2, proj/auth:1, proj/conv:1, proj/tests:3 |
| `synth_core::Velocity` | f32 (finite, [0.0, 1.0]; checked new + saturating) | synth_engine_v2::quantities::NoteVelocity | eng/src:3, proj/auth:1, proj/conv:1, proj/tests:2 |
| `synth_core::SampleCount` | usize | — | eng/src:4, proj/src:1, proj/tests:3 |

### Group B — Engine-Only Types and Kernels in `synth_engine_v2` (23 Items)

Items used only by `synth_engine_v2` (plus three split items: `DecayTrim` -> existing `ConvolverDecay` in `synth_project_v2` + new engine `ConvolverDecay`; `FrameCount` -> local counter in `math_oscillator.rs` + new `PreparedFrameCount` in `synth_project_v2::assets::preparation`; and `InstrumentId` -> new `SessionInstrumentId` in `synth_engine_v2::recording` while V1 `InstrumentId` moves to `synth_v1_import`). `VoiceCount` moves to the existing `synth_engine_v2::quantities::VoiceCount` (or a bounded node count).

| `synth_core` item | Destination | Consumers |
|---|---|---|
| `synth_core::AllpassState` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:2 |
| `synth_core::BufferIndex` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:4 |
| `synth_core::DecayTrim` | engine + format type (`ConvolverDecay` in `synth_project_v2` + engine `inserts::ConvolverDecay`) | eng/src:3, eng/tests:2, proj/src:1 |
| `synth_core::FilterState` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:3 |
| `synth_core::FrameCount` | new engine/format types (local `OscFrameCounter` in `math_oscillator.rs`; new `PreparedFrameCount` in `synth_project_v2::assets::preparation`) | eng/src:1, proj/src:2 |
| `synth_core::InstrumentId` | new engine type + `synth_v1_import` (new `SessionInstrumentId` in `synth_engine_v2::recording`; V1 ID in `synth_v1_import`) | eng/src:3, proj/auth:4, proj/conv:13, proj/tests:14 |
| `synth_core::Meters` | engine-local type (`synth_engine_v2::voice::spatial`) | eng/src:1 |
| `synth_core::MetersPerSecond` | engine-local type (`synth_engine_v2::voice::spatial`) | eng/src:1 |
| `synth_core::NoiseState` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:6 |
| `synth_core::OnePoleSmooth` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:1 |
| `synth_core::Phase` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:5 |
| `synth_core::Position3` | engine-local type (`synth_engine_v2::voice::spatial`) | eng/src:1 |
| `synth_core::SampleOffset` | engine-local type (`synth_engine_v2::voice::spatial`) | eng/src:1 |
| `synth_core::StepCount` | engine type (`synth_engine_v2::voice`) | eng/src:2, eng/tests:2, proj/conv:1, proj/tests:2 |
| `synth_core::StereoBalance` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:2 |
| `synth_core::StereoSample` | engine DSP primitive (`synth_engine_v2::dsp`) | eng/src:1 |
| `synth_core::VoiceCount` | engine type (`synth_engine_v2::inserts::NodeVoiceCount`, bounds validated by `prepare`) | eng/src:2, eng/tests:2, proj/auth:1, proj/conv:1, proj/tests:2 |
| `synth_core::easing_position` | engine DSP helper (`synth_engine_v2::dsp`) | eng/src:1 |
| `synth_core::formant::FORMANT_BW` | engine formant table (`synth_engine_v2::voice::types::formant`) | eng/src:2 |
| `synth_core::formant::FORMANT_FREQ` | engine formant table (`synth_engine_v2::voice::types::formant`) | eng/src:2 |
| `synth_core::formant::FORMANT_GAIN` | engine formant table (`synth_engine_v2::voice::types::formant`) | eng/src:2 |
| `synth_core::hash::RtRng` | engine RT RNG (`synth_engine_v2::hash`) | eng/src:3 |
| `synth_core::hash::splitmix64` | engine RT hash (`synth_engine_v2::hash`) | eng/src:2 |

### Group C — Format / Authoring-Only Types in `synth_project_v2` (5 Items)

Items used only by `synth_project_v2` (and Studio, which depends on `synth_project_v2`), with zero usage in `synth_engine_v2` today. (`BeatDivision` may be promoted to `synth_core_v2` later if Stage 6 LFO or Stage 10 Delay tempo sync shares it with the engine.)

| `synth_core` item | Destination | Consumers |
|---|---|---|
| `synth_core::BeatDivision` | format type (synth_project_v2::native::values::AuthoredBeatDivision) | proj/src:1, proj/auth:1, proj/tests:2 |
| `synth_core::Octaves` | format type (synth_project_v2::native::values::AuthoredOctaves) | proj/src:2, proj/conv:1 |
| `synth_core::PortDirection` | authoring type (synth_project_v2::authoring::presentation) | proj/auth:6, proj/conv:10, proj/tests:3, studio:8 |
| `synth_core::PortType` | authoring type (synth_project_v2::authoring::presentation) | proj/auth:2, proj/conv:3, proj/tests:1, studio:2 |
| `synth_core::PortValueDomain` | authoring type (synth_project_v2::authoring::presentation) | proj/auth:2, proj/conv:1, studio:1 |

### Group D — Catalogue Choices and SID Registers (42 Items)

Per ADR-0104 clause 4, per-module choice enums and SID chip register types stay out of `synth_core_v2`. `synth_project_v2` owns each choice's persisted native spelling and schema; `synth_engine_v2` owns the executable kernel variants; the owned-patch compiler maps one to the other.

| `synth_core` item | Destination | Consumers |
|---|---|---|
| `synth_core::AntiAliasMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:2, proj/tests:5, ser-probe:1 |
| `synth_core::ChaoticSystem` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::DelayMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:1, proj/tests:5, ser-probe(path):1, studio(path):1 |
| `synth_core::DistortionMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:1, proj/tests:5, ser-probe(path):1, studio(path):1 |
| `synth_core::EasingCurve` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:2, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::FftSizeOption` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:4, eng/tests:2, proj/src:2, proj/auth:1, proj/tests:1 |
| `synth_core::FilterMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:2, proj/tests:3, ser-probe(path):1, studio(path):1 |
| `synth_core::FilterModel` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:2, proj/tests:3, ser-probe(path):1, studio(path):1 |
| `synth_core::FmMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:3, proj/tests:6, ser-probe:1 |
| `synth_core::GrainSource` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:2, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::GrainWindow` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::ImpulseResponse` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::KineticLoopMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::LfoWaveform` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:2, proj/tests:4, ser-probe(path):1, studio:1, studio(path):1 |
| `synth_core::MacroSource` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/tests:4, studio:1 |
| `synth_core::MathAlgo` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:4, eng/tests:2, proj/src:2, proj/auth:1, proj/tests:1 |
| `synth_core::MechanicalNoiseType` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::ModMatrixGridSize` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:2, proj/conv:2, proj/tests:12, ser-probe:1, studio:1 |
| `synth_core::NoiseType` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:2, proj/tests:2, ser-probe(path):1, studio(path):1 |
| `synth_core::PlayDirection` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:4, proj/tests:11, ser-probe:1 |
| `synth_core::Polarity` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:2, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::ReverseGateMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1, proj/tests:1 |
| `synth_core::ReverseGateTrigger` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1, proj/tests:1 |
| `synth_core::SID_FREQ_REG_MAX` | catalogue constant (`synth_engine_v2` SID kernel) | eng/src:1 |
| `synth_core::SID_SEQ_STEPS` | catalogue constant (`synth_engine_v2` SID kernel) | eng/src:1 |
| `synth_core::SamplerPlayMode` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:4, proj/tests:11, ser-probe:1 |
| `synth_core::SidClock` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::SidFrequencyMask` | catalogue register (`synth_project_v2::native::values` persisted + `synth_engine_v2` SID kernel) | eng/src:2, eng/tests:2, proj/src:1 |
| `synth_core::SidFrequencyRegister` | catalogue register (`synth_project_v2::native::values` persisted + `synth_engine_v2` SID kernel) | eng/src:2, eng/tests:2, proj/src:1 |
| `synth_core::SidModel` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::SidNoiseSeed` | catalogue (`synth_project_v2::native::values::SidSeed` + `synth_engine_v2` SID kernel) | eng/src:2, eng/tests:2, proj/src:1, proj/tests:2 |
| `synth_core::SidPulseWidthRegister` | catalogue register (`synth_project_v2::native::values` persisted + `synth_engine_v2` SID kernel) | eng/src:2, eng/tests:2, proj/src:1 |
| `synth_core::SidQuality` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::SidSequenceLength` | catalogue register (`synth_project_v2::native::values` persisted + `synth_engine_v2` SID kernel) | eng/src:2, eng/tests:2, proj/src:1 |
| `synth_core::SidSequenceRate` | catalogue register (`synth_project_v2::native::values` persisted + `synth_engine_v2` SID kernel) | eng/src:2, eng/tests:2, proj/src:1 |
| `synth_core::SidWaveformMask` | catalogue register (`synth_project_v2::native::values` persisted + `synth_engine_v2` SID kernel) | eng/src:3, eng/tests:2, proj/src:1 |
| `synth_core::SubOscOctave` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::SubOscWaveform` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::TuringScale` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1 |
| `synth_core::Waveform` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:3, proj/auth:3, proj/tests:6, ser-probe:1 |
| `synth_core::WaveshaperCurve` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | eng/src:3, eng/tests:2, proj/src:2, proj/auth:1, proj/tests:1 |
| `synth_core::WavetableSelect` | catalogue choice (`synth_project_v2` persisted spelling + `synth_engine_v2` executable variant) | proj/src:2, proj/auth:1, proj/tests:1, ser-probe(path):1, studio(path):1 |

### Group E — Tuning (2 Items)

| `synth_core` item | Destination | Consumers |
|---|---|---|
| `synth_core::tuning::TuningPreset` | tuning (synth_project_v2::tuning) | proj/src:1, proj/tests:2 |
| `synth_core::tuning::TuningTable` | tuning (synth_engine_v2::tuning) | eng/src:6, eng/tests:2 |

### Group F — Scripts (`synth_script_v2`, 11 Items)

Replaced in Stage 0 slice 4 by `synth_script_v2` (compiler + real-time-safe VM built on `synth_core_v2`, keeping YAMS source text unchanged). Includes `ParameterUnit`, whose sole native consumer (`crates/synth_project_v2/src/authoring/parameter_fields.rs:284`) inspects `ScriptParamDecl::unit` returned by `synth_script::compile`.

| `synth_core` item | Destination | Consumers |
|---|---|---|
| `synth_core::ParameterUnit` | `synth_script_v2` | proj/auth:1 |
| `synth_core::script::AudioInputChannel` | `synth_script_v2` | eng/tests:2 |
| `synth_core::script::BoundScript` | `synth_script_v2` | proj/tests:1 |
| `synth_core::script::CompiledScript` | `synth_script_v2` | eng/src:2 |
| `synth_core::script::EvalContext` | `synth_script_v2` | eng/src:2 |
| `synth_core::script::MAX_SOURCES` | `synth_script_v2` | eng/src:7, proj/src:1 |
| `synth_core::script::MAX_SOURCE_LEN` | `synth_script_v2` | eng/src:1, proj/tests:1 |
| `synth_core::script::NoteField` | `synth_script_v2` | eng/src:3, proj/src:1 |
| `synth_core::script::Op` | `synth_script_v2` | eng/src:3, proj/src:1 |
| `synth_core::script::RegisterFile` | `synth_script_v2` | eng/src:4, proj/src:2 |
| `synth_core::script::ScriptParamDecl` | `synth_script_v2` | eng/src:1, proj/auth:1 |

### Group G — V1 Vocabulary (`synth_v1_import` and Gated Dev-Only V1 Oracles, 96 Items)

All 96 items belong to V1's module/parameter/descriptor vocabulary and move into `synth_v1_import` (with `AudioBuffer`, `AudioEffect`, `Describable`, `InputPorts`, `PolyModule`, `ProcessContext`, `TimeScale`, and descriptor/param types also retained strictly in `synth_project_v2`'s gated `[dev-dependencies]` V1 comparison-oracle modules under ADR-0104 clause 7).

**Single Studio call site to note:** `experiments/pertylizer-studio/src/script.rs:195` uses `serde_json::from_value::<synth_core::ModuleType>(...).map(|kind| kind.prefix())` solely to map a native variant string (`"oscillator"`, `"wavetable_oscillator"`, etc.) to its YAMS script prefix (`"osc"`, etc.). Stage 0 slice 3 replaces that lookup with a native variant-to-prefix table in `synth_project_v2` so Studio drops `synth_core::ModuleType`.

| `synth_core` item | Origin module | Destination | Consumers |
|---|---|---|---|
| `synth_core::AdditiveParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::AmFormantParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::AmplifierParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:3 |
| `synth_core::AudioBuffer` | `module_traits` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:1 |
| `synth_core::AudioEffect` | `module_traits` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:2 |
| `synth_core::BbdDelayParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:2 |
| `synth_core::BeatDetectorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::BodyResonanceParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::ChaoticOscParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:1 |
| `synth_core::ChorusParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::CompressorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::ConvolverParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::CrossoverParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::DelayParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:2, proj/conv:1, proj/tests:3 |
| `synth_core::Describable` | `module_traits` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:2 |
| `synth_core::DestAddr` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:3 |
| `synth_core::DistortionParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::DriftGeneratorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:2 |
| `synth_core::EnsembleChorusParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::EnvelopeFollowerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::EnvelopeParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:3 |
| `synth_core::EqParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::EuclideanParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::FilterParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:1 |
| `synth_core::FlangerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::FofParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::FooglersParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:1 |
| `synth_core::FormantFilterParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::FractalOscParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::FrequencyShifterParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::GranularFxParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::GranularParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::InputPorts` | `module_traits` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:1 |
| `synth_core::KeyboardPannerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::KineticParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:1 |
| `synth_core::LaSynthParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::LevelMeterParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::LfoParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::LimiterParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::MathOscillatorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::MechanicalNoiseParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::MidSideParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::MixerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:1 |
| `synth_core::ModDestination` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1, proj/tests:3 |
| `synth_core::ModMatrixParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:4, proj/tests:2 |
| `synth_core::ModSource` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1, proj/tests:3 |
| `synth_core::ModalResonatorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::ModuleCategory` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1 |
| `synth_core::ModuleDescriptor` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:3, proj/conv:2, proj/tests:2 |
| `synth_core::ModuleParam` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:7, proj/tests:7, ser-probe:1 |
| `synth_core::ModuleType` | `params` | `synth_v1_import` (+ Studio prefix table in `synth_project_v2`; V1 oracles) | proj/auth:10, proj/conv:28, proj/tests:32, ser-probe:1, studio:1 |
| `synth_core::ModuleTypeId` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1 |
| `synth_core::MsegParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:4, ser-probe:1 |
| `synth_core::NoiseParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:2 |
| `synth_core::OscillatorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:3 |
| `synth_core::OscilloscopeParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::PadSynthParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::Param` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:4, proj/conv:10, proj/tests:10, ser-probe:1 |
| `synth_core::ParamKind` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1 |
| `synth_core::ParameterDescriptor` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1 |
| `synth_core::PhaseVocoderParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::PhaserParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::PitchTrackerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::PolyModule` | `module_traits` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:3 |
| `synth_core::PortDescriptor` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1 |
| `synth_core::PortName` | `types` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:3, proj/tests:2 |
| `synth_core::ProcessContext` | `module_traits` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:3 |
| `synth_core::RandomGatesParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::ResponseCurve` | `module_traits` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1 |
| `synth_core::ReverbParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::ReverseGateReverbParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::RingModParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::SampleId` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:5, proj/conv:9, proj/tests:9 |
| `synth_core::SamplerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:2, proj/conv:7, proj/tests:7 |
| `synth_core::ShimmerReverbParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::SidOscillatorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::SignalMonitorParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::SpatialPannerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::SpectralBlurParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::SpectrumAnalyzerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::SrcAddr` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:2, proj/tests:3 |
| `synth_core::SubOscParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::TiltEqParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::TimeScale` | `types` | V1 test oracle only (`synth_project_v2` dev-dep) | proj/tests:1 |
| `synth_core::TransientShaperParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::TuringMachineParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::UnivibeParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::ValueRange` | `types` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1 |
| `synth_core::VectorMixerParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::VocalTractParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::VocoderParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::VoiceSynthParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::WaveshaperParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/tests:1 |
| `synth_core::WavetableParam` | `params` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/auth:1, proj/conv:1, proj/tests:1 |
| `synth_core::script::ScriptParams` | `script` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1 |
| `synth_core::script::knob_descriptor` | `script` | `synth_v1_import` (+ V1 oracles where used in tests) | proj/conv:1 |

### Group H — Special `unsafe`-Bearing Test Fixture (1 Item — Approved 2026-12-07)

| `synth_core` item | Usage sites | Disposition |
|---|---|---|
| `synth_core::DenormalGuard` | `crates/synth_engine_v2/tests/tempo_projection.rs:187`, `crates/synth_project_v2/tests/document.rs:7441`, `crates/synth_project_v2/tests/support/owned_patch_cases.rs:3735` (plus `crates/synth_script/tests/portable_note.rs:275` if ported in slice 4) | Uses `unsafe { core::arch::asm!(...) }` to set FTZ/DAZ on the test thread so IEEE-754 environment guards (`project_intervals`, `note_shaping`, owned-patch render, portable-note script eval) can be falsified. **Approved 2026-12-07 (ADR-0104 clause 8):** replace with a narrowly scoped, test-only `unsafe` FTZ/DAZ guard helper for V2's IEEE-754 environment tests before slice 5 drops `synth_core`. No production V2 code gains `unsafe`. |

## 2. Persisted Native Fields Holding `synth_core` Units or Choices

**Key finding for ADR-0104 clause 3 (no accepted-JSON change):** **Zero** native persisted fields rely on `synth_core`'s silently clamping `Deserialize` implementations (`NormalizedValue`, `BipolarValue`, `DecayTrim`, `SampleRate`, `Bpm`, `Velocity`, `VoiceCount`, `StereoBalance`, `Phase`). Every native persisted field holding one of those units is already wrapped in a `synth_project_v2` format type whose own `Deserialize` validates before constructing the inner unit.

### 2A. Direct `synth_core` Unit Fields on Persisted Native Structs/Enums (10 Sites)

Because `synth_core_v2` has no `serde`, Stage 0 slice 3 supplies field-level `#[serde(with = "...")]` helpers or format wrappers in `synth_project_v2` that preserve each field's exact wire representation and validation error domain:

| File and type | Field | Current `synth_core` type | Exact current JSON law to preserve |
|---|---|---|---|
| `document.rs` `MidiChannelSelection` | `Channel(MidiChannel)` | `synth_core::MidiChannel` | JSON integer `u8`; accepts `1..=16`, rejects `0` and `>= 17` |
| `mod_grid.rs` `ModGridConfig::MidiCc` | `cc` | `synth_core::MidiCcNumber` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `note_grid.rs` `NoteGridConfig` | `pitch` | `synth_core::MidiNote` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `notes.rs` `GlideFrom` | `Pitch(MidiNote)` | `synth_core::MidiNote` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `notes.rs` `Note` | `pitch` | `synth_core::MidiNote` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `sampling.rs` `KeyRange` / `KeyRangeFields` | `low`, `high` | `synth_core::MidiNote` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `sampling.rs` `SampleDefaults` / `DefaultsFields` | `root_key` | `Option<synth_core::MidiNote>` | `null` or JSON integer `u8` in `0..=127` |
| `sampling.rs` `SampleZoneSettings` / `ZoneSettingsFields` | `root_key` | `synth_core::MidiNote` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `tuning.rs` `TuningDefinition` / `TuningFields` | `reference_key` | `synth_core::MidiNote` | JSON integer `u8`; accepts `0..=127`, rejects `>= 128` |
| `native.rs` `WavetableOscillatorDefinition` | `octave` | `synth_core::Octaves` | Transparent JSON integer `i32` (replace with format-owned `AuthoredOctaves(i32)`) |

### 2B. Persisted Format Wrapper Types in `synth_project_v2` Wrapping `synth_core` Units

Every wrapper below moves its inner field from `synth_core` to `synth_core_v2` (or format-owned scalar) and keeps its exact existing `Serialize`/`Deserialize` and zero-sign law:

1. **Strict decimal (`RawValue`) wrappers (60 types + 3 `serialize_with` tokens):**
   - `sampling.rs` (1): `UnitValue(NormalizedValue)` (canonicalizes `-0.0 -> 0.0`, rejects nonzero underflow).
   - `values.rs` (9): `BipolarAmount(BipolarValue)` (canonicalizes `-0.0 -> 0.0`), plus 8 `scalar_unit!` types: `LinearGain(Gain)` (canonical `0.0`), `AuthoredCents(Cents)` (preserves `-0.0`), `Transpose(Semitones)` (preserves `-0.0`), `GlideTime(Seconds)` (canonical `0.0`), `Frequency(Hertz)` (`> 0.0`), `PitchOffset(Semitones)` (preserves `-0.0`), `NoteTime(Milliseconds)` (canonical `0.0`), `ModulationRate(Hertz)` (canonical `0.0`).
   - `native/values.rs` (50): 3 manual wrappers (`CompressionRatio(Ratio)` exact decimal `>= 1`, `MidSideGain(Decibels)` `-12..=12`, `TiltCenterFrequency(Hertz)` `100..=8000`), 7 `scalar_unit!` types (canonical `0.0`: `AuthoredSeconds`, `AuthoredMilliseconds`, `VoiceFrequency`, `AuthoredDecibels`, `SignedAmplitude`, `AuthoredSemitones`; strict `> 0.0` without zero canonicalization: `AuthoredBeatDivision`), and 40 `bounded_effect_value!` types (`TransientGain`, `TransientWindow`, `CrossoverFrequency`, `ShiftFrequency`, `VocoderWindow`, `BbdTime`, `ReverseWindow`, `ReverseThreshold`, `GateTime`, `GrainBufferTime`, `GrainSize`, `ShimmerPreDelay`, `ShimmerPitch`, `VoiceLevel`, `RingFrequency`, `LadderCutoff`, `FormantCutoff`, `FollowerAttack`, `FollowerRelease`, `DriftRate`, `SweepRate`, `SweepFeedback`, `PhaserCenter`, `VibeRate`, `VibeFeedback`, `FlangerDelay`, `EnsembleRate`, `EnsembleDepth`, `EnsembleDelay`, `DetectorFilter`, `DetectorHold`, `LaCrossfadeTime`, `ChaosRate`, `ConvolverDecay`, `FooglersTap`, `FooglersFeedback`, `KineticDuration`, `AttackTransient`, `TrackerMinimum`, `TrackerMaximum`), plus the 3 custom-precision serializer tokens `DriftHertzToken(Hertz)`, `BbdSecondsToken(Seconds)`, and `FooglersFractionToken(NormalizedValue)`.
   - *Boundary check note:* `bounded_effect_value!`, `scalar_unit!` (`values.rs:105, 123`), and the manual wrappers all call infallible `<$unit>::new(value)` after validating exact decimal bounds; in slice 3 each becomes `<$unit>::new(value).map_err(de::Error::custom)` (for `synth_core_v2` units) with zero change to accepted or rejected JSON.
2. **Plain `f32` deserialize-then-check wrappers (4 types — MUST preserve plain `f32` deserialization and signed zero):**
   - `sampling.rs`: `ZoneGain(Gain)` (finite `f32`, preserves `-0.0`), `ZoneFineTune(Cents)` (finite `f32`, preserves `-0.0`).
   - `tuning.rs` and `tuning/interval_json.rs`: `ScaleCents(Cents)` (finite `f32`, preserves `-0.0`; note `BufferedCents` at `tuning/interval_json.rs:27–44` also calls `Cents::deserialize` directly), `ReferenceFrequency(Hertz)` (finite `> 0.0`).
   - Because `synth_core_v2` has no `serde`, slice 3 replaces `Gain::deserialize`/`Cents::deserialize`/`Hertz::deserialize` (including `BufferedCents`) with `f32::deserialize(deserializer)` followed by `synth_core_v2::<Unit>::new(raw)` and the existing domain check, preserving both plain `f32` JSON acceptance (including `float_roundtrip` behavior) and exact `-0.0` bits.
3. **Direct re-exported SID register types (6 types in `native/values.rs`):**
   - `SidFrequencyRegister`, `SidPulseWidthRegister`, `SidSequenceLength`, `SidSequenceRate`, `SidWaveformMask`, `SidFrequencyMask` (currently `pub use synth_core::{...}`). Slice 3 defines format-owned equivalents in `synth_project_v2::native::values` keeping exact `#[serde(try_from = "u32"/"u8", into = "u32"/"u8")]` and bounds.
4. **Non-JSON asset header wrapper (1 type in `assets.rs`):**
   - `SourceSampleRate(DeviceSampleRate)` (binary PCM header `u32 > 0`; wraps `synth_core_v2::DeviceSampleRate`).

### 2C. Direct Persisted Catalogue Choice Enum and SID Register Fields (42 Logical Fields)

All 42 logical fields below serialize via `synth_core` enums or SID register types today; Stage 0 slice 3 replaces them with format-owned types in `synth_project_v2` having identical variant names and `serde` attributes:

- `graph.rs` (5 fields): `OscillatorDefinition.{waveform: Waveform, fm_mode: FmMode, anti_alias: AntiAliasMode}`; `SamplerDefinition.{play_mode: SamplerPlayMode, direction: PlayDirection}`.
- `mod_matrix.rs` (2 logical fields): `ModulationSource::Macro(#[serde(with = "macro_source")] MacroSource)`; `ModMatrixDefinition.grid_size: ModMatrixGridSize` (and its serde twin `ModMatrixFields.grid_size`).
- `native.rs` (35 fields): `DelayDefinition.mode` (`DelayMode`), `DistortionDefinition.mode` (`DistortionMode`), `FilterDefinition.{mode, model}` (`FilterMode`, `FilterModel`), `LfoDefinition.waveform` (`LfoWaveform`), `NoiseDefinition.noise_type` (`NoiseType`), `WavetableOscillatorDefinition.table` (`WavetableSelect`), `WaveshaperDefinition.curve` (`WaveshaperCurve`), `ReverseGateReverbDefinition.{mode, trigger}` (`ReverseGateMode`, `ReverseGateTrigger`), `SubOscillatorDefinition.{waveform, octave}` (`SubOscWaveform`, `SubOscOctave`), `MechanicalNoiseDefinition.noise_type` (`MechanicalNoiseType`), `RingModDefinition.carrier_wave` (`Waveform`), `ChaoticOscDefinition.system` (`ChaoticSystem`), `ConvolverDefinition.ir_type` (`ImpulseResponse`), `GranularOscDefinition.{window, source}` (`GrainWindow`, `GrainSource`), `KeyboardPannerDefinition.invert` (`Polarity`), `KineticModulatorDefinition.{curve, loop_mode}` (`EasingCurve`, `KineticLoopMode`), `MathOscillatorDefinition.algorithm` (`MathAlgo`), `PhaseVocoderDefinition.fft_size` (`FftSizeOption`), `SpectralBlurDefinition.fft_size` (`FftSizeOption`), `TuringMachineDefinition.scale` (`TuringScale`), and `SidOscillatorDefinition.{model, clock, quality, freq_reg, pw_reg, seq_len, seq_rate, waveform_steps, seq_freq_mask, frequency_steps}` (`SidModel`, `SidClock`, `SidQuality`, and the 6 SID register types).

### 2D. Non-Serde Snapshot-Storage Coupling (`snapshot_storage.rs`)

`crates/synth_project_v2/src/snapshot_storage.rs:175–211` implements `HeapBacking` via `scalar!` (which requires `Copy`) for 36 `synth_core` types (`MidiNote`, `MidiCcNumber`, `Octaves`, and 33 catalogue choice enums). Stage 0 slice 3 must carry these `scalar!` registrations over to the replacement `synth_core_v2` and format-owned types.

## 3. V2 Call Sites Depending on Silent Clamps, Replacements, or Unit DSP/12-TET Methods

### 3A. Runtime / Hot-Path Sites Genuinely Relying on Silent Clamping or Wrapping

Each site below passes live DSP, CV, or event values into a clamping/wrapping `synth_core` constructor. Stage 0 slice 3 must convert every site to an explicit documented policy (`saturating` constructor or explicit kernel clamp/wrap) and record it in the slice:

| Call | Count | Sites | Planned Stage 0 slice 3 disposition |
|---|---:|---|---|
| `BipolarValue::new` (live CV / spatial pan) | 12 | `crates/synth_engine_v2/src/node/kernels.rs` (10 sites: lines 6461, 6531, 6607, 6685, 6743, 7056, 7137, 7196, 7329, 7788) and `crates/synth_engine_v2/src/voice/spatial.rs` (2 sites: lines 241, 246) | Replace with `synth_core_v2::BipolarValue::saturating` (which explicitly maps `NaN -> 0.0`, fixing `f32::clamp`'s NaN pass-through) |
| `NormalizedValue::new` (live DSP state) | 4 | `crates/synth_engine_v2/src/node/kernels.rs` (lines 6808 `state.strength`, 7478 `quantize_to_scale`, 7644 & 7652 `clock_random`) | Replace with `synth_core_v2::NormalizedValue::saturating` (or explicit range proof + `saturating`) |
| `Velocity::new` (live trigger/control) | 2 | `crates/synth_engine_v2/src/node/kernels.rs` (lines 6832 `event.value.as_f32()`, 6851 `gate`) | Replace with `synth_core_v2::Velocity::saturating` (matching `NoteVelocity::saturating` under `SOUND-INV-021`) |
| `StereoBalance::new` (KeyboardPanner) | 1 | `crates/synth_engine_v2/src/node/kernels.rs:7425` | Replace with engine-local `StereoBalance::saturating` in `synth_engine_v2::dsp` |
| `Phase::new` / `Phase::new_unchecked` | 5 | `crates/synth_engine_v2/src/node/kernels.rs` (lines 1629, 1630, 6680, 6688) and `crates/synth_engine_v2/src/voice/tract.rs:371` (`new_unchecked`) | Replace with engine-local wrapping `Phase` helper in `synth_engine_v2::dsp` (`advance` / `advance_fract`, no `new_unchecked`) |
| `NoiseState::new` (zero-seed replacement) | 1 | `crates/synth_engine_v2/src/voice.rs:543` (`0x1234_5678`, non-zero constant) | Move `NoiseState` into `synth_engine_v2::dsp` with explicit non-zero seed handling |

### 3B. Constant, Pre-Validated, or Redundant-Bridge Sites (No Behavioural Change Needed)

- **`SampleRate::new(ctx.rate.as_f32())`** (45 sites in `crates/synth_engine_v2/src/node.rs`, plus 1 literal `48_000.0` at line 8419) and `From<V2::SampleRate> for synth_core::SampleRate` (`crates/synth_engine_v2/src/quantities.rs:455`): all vanish once `synth_engine_v2` uses `synth_core_v2::SampleRate` directly.
- **Literal defaults in `node.rs` / `voice.rs` / `voice/spatial.rs` / `convolution/tests.rs`:** 127 literal `NormalizedValue::new(...)` calls in `node.rs` (lines 7754–8160), 1 in `kernels.rs:6561` (`0.95`), 6 in `voice/spatial.rs` (2 literals + 4 already `.clamp()`ed before call), 2 in `convolution/tests.rs`, 4 literal `BipolarValue::new(...)` in `node.rs`, 3 `DecayTrim::new`, 3 `VoiceCount::new`, 3 `MidiNote::new` in `node.rs`, 2 literal `Velocity::new` (`1.0`, `0.5`), and 1 `Bpm::new(f32::from_bits(1))` in `node.rs:8569` (subnormal tempo boundary test). Replace with checked constructors or named constants.
- **Pre-bounds-checked MIDI constructions:** `MidiChannel::new((status & 0x0f) + 1)` (`crates/synth_engine_v2/src/recording/notes/types.rs:138`), `MidiChannel::new(one_based)` (`crates/synth_project_v2/src/mod_grid/midi.rs:52`), `MidiNote::from` (`crates/synth_project_v2/src/authoring/symbolic.rs:431`, explicitly checked `0..=127`), and `MidiNote::new` (`synth_engine_v2/src/tuning.rs:106`, `synth_engine_v2/src/tests/tuning.rs:158, 199`, `note_sources.rs:438`, `note_sources_original.rs:209`, `note_transforms.rs:1624` literal `0` and `:1838`, `note_script_math.rs:55`, `note_arpeggiator.rs:517`, `note_material_arp_original.rs:520`, `tuning.rs:519`, plus test literals in `note_material_tests.rs:79`, `note_material_fanout_tests.rs:71`, `note_source_tests.rs:134`, and `note_script_math.rs:160` — none relies on clamping). Replace with `TryFrom`/`new`.
- **Unit tests relying on `f32::clamp(NaN) == NaN`, unchecked `Milliseconds`, or asserting V1 clamping:**
  - `crates/synth_engine_v2/src/node.rs` lines 8637, 8641, 8667, 8673, 8679 construct `NormalizedValue::new(f32::NAN)` / `BipolarValue::new(f32::NAN)` (and lines 8709, 8909 construct `Milliseconds::new(-1.0)` / `Milliseconds::new(f32::NAN)`) to test preparation refusal; under `synth_core_v2` those invalid values are refused at unit construction instead.
  - `crates/synth_engine_v2/src/tests/tuning.rs` lines 37 and 133 assert V1 clamping (`synth_core::MidiNote::new(200).as_u8() == 127`, `synth_core::Velocity::new(1.5) == 1.0`); retired when `synth_core` leaves `synth_engine_v2` and replaced by `synth_core_v2` refusal tests.
- **V1-import clamping sites moving unchanged to `synth_v1_import`:** `authoring/copy/legacy_modules/library/instruments/headers.rs` (lines 61, 121, 128, 142–143), `authoring/copy/legacy_modules/library/instruments/mixer/stage.rs` (lines 60, 64), `authoring/copy/legacy_modules/library/instruments/mixer/song/timeline/stage.rs:51`, `authoring/saved_note_config/projection.rs:42`, and `conversion/` sites.

### 3C. Unit DSP and 12-TET Methods Replaced in `synth_engine_v2`

| Method on `synth_core` unit | Non-conversion hits | Destination in Stage 0 slice 3 |
|---|---:|---|
| `MidiNote::to_frequency` | 1 (`node/kernels.rs:4216`, ModalResonator) | **Hardcoded 12-TET outside ADR-0025**; replace with explicit kernel helper (preserving current render output in Stage 0 and documenting the 12-TET formula until tuning is threaded if needed) |
| `Hertz::from_midi` | 3 (2 in `src/tests/sampler.rs:359–360`, 1 in `src/tests/tuning.rs:185`) | Test-local 12-TET reference helper in `src/tests/` |
| `Hertz::apply_cv`, `Hertz::apply_fm`, `Hertz::to_tan_coeff`, `Hertz::phase_increment` | 7, 3, 1, 4 (`node/kernels.rs`, `voice/math_oscillator.rs:56`) | Free helper functions in scanned `synth_engine_v2::dsp_math` |
| `Milliseconds::to_exp_coeff`, `Hertz::to_exp_coeff` | 2 (`kernels.rs:6774–6775`), 1 (`kernels.rs:7214`) | Free helper functions in scanned `synth_engine_v2::dsp_math` |
| `Milliseconds::to_samples` | 4 (`node.rs:3582`, `kernels.rs:6811, 6972–6973`) | Free helper in scanned `synth_engine_v2::dsp_math` |
| `Decibels::to_linear`, `Semitones::to_ratio`, `Milliseconds::to_seconds`, `Seconds::from_millis` | 4 (`node.rs:7397`, `node/kernels.rs:4107, 4371, 6214`), 1 (`kernels.rs:4714`), 2 (`node.rs`), 1 (`voice/spatial.rs:32`) | Pure unit conversions (`to_seconds`, `from_millis`) live on `synth_core_v2` with documented laws; `db_to_linear*` and `semitones_to_ratio` move to scanned `synth_engine_v2::dsp_math` |
| `Gain::from_pan` | 4 test sites (`tests/output_stages.rs:131`, `tests/mix_channel.rs:125, 171`, `tests/sends.rs:172`) | Test-local equal-power pan reference helper in `synth_engine_v2/tests/` |
| `Phase::advance`/`sawtooth`/`triangle`, `BufferIndex::advance`/`delay_read`/`read_interpolated*`, `FilterState::one_pole`, `AllpassState::process`, `NoiseState::next_bipolar`, `StereoSample::apply_pan`, `OnePoleSmooth::process` | `node/kernels.rs`, `voice/`, `inserts.rs`, `convolution.rs` | Engine-local DSP state types in scanned `synth_engine_v2::dsp` |

## 4. File Partition for `synth_project_v2/src/authoring/`, Standalone Probes, and Studio

### 4A. `crates/synth_project_v2/src/authoring/` Partition and `ProjectFileRoot` Boundary

- **Move into `synth_v1_import` (48 legacy authoring files total: 25 naming `synth_core` + 23 companion non-`synth_core` legacy files, where `save/root/import.rs` and `import/runtime.rs` split out their native `ProjectFileRoot` hooks; plus V1 import tests in `save/tests/file_root.rs`):**
  - `copy/legacy_modules.rs` and all 20 submodules (9 naming `synth_core`, including `legacy_modules.rs`, + 12 companion non-`synth_core` files: `effects.rs`, `library/batch.rs`, `library/instruments/source.rs`, `library/instruments/mixer.rs`, `library/instruments/mixer/source.rs`, `library/instruments/mixer/song.rs`, `library/instruments/mixer/song/source.rs`, `library/instruments/mixer/song/stage.rs`, `library/instruments/mixer/song/timeline.rs`, `library/instruments/mixer/song/timeline/source.rs`, `library/instruments/mixer/song/timeline/note_pool.rs`, `library/instruments/mixer/song/timeline/note_pool/stage.rs`) — 21 files.
  - `copy/legacy_sampler.rs` — 1 file.
  - `legacy_sample_assets.rs`, `legacy_sample_assets/metadata.rs` — 2 files.
  - `native_parameters.rs` (provisional V1 snapshot parameter conversion using `synth_core::params::*`) — 1 file.
  - `saved_legacy_project.rs`, `saved_legacy_project/open.rs`, `saved_legacy_project/open/receipts.rs`, plus companion `saved_legacy_project/source.rs` — 4 files.
  - `saved_metadata.rs` (companion) — 1 file.
  - `saved_mod_import.rs` — 1 file.
  - `saved_mod_pool.rs`, `saved_mod_pool/target.rs`, plus companions `saved_mod_pool/source.rs` and `saved_mod_pool/topology.rs` — 4 files.
  - `saved_modules.rs` — 1 file.
  - `saved_note_config/projection.rs`, plus companions `saved_note_config.rs` and `saved_note_config/source.rs` — 3 files.
  - `saved_note_pool.rs`, `saved_note_pool/source.rs`, `saved_note_pool/topology.rs` (companions) — 3 files.
  - `saved_parameters.rs`, `saved_parameters/global_effects.rs`, `saved_parameters/matrix.rs` (including its `#[cfg(test)]` `owned_patch_matrix_contract.rs` include), `saved_parameters/sampler.rs` — 4 files.
  - `save/root/import.rs` and `save/root/import/runtime.rs` (companions, split with native residue on `ProjectFileRoot`) — 2 files, plus V1 import tests in `save/tests/file_root.rs`.
- **`ProjectFileRoot` decoupling boundary (ADR-0104 clause 5):**
  - `conversion/project/fresh.rs` (`FreshProjectRootError`, `prepare_fresh_project_root`; uses no V1 import vocabulary and only 5 Group A units `Cents`, `Gain`, `Hertz`, `MidiNote`, `Seconds`) relocates out of `conversion/` into native `synth_project_v2::authoring::save` and migrates those 5 units to `synth_core_v2` in slice 3, so `ProjectFileRoot::create_initial` has no dependency on `conversion/` or `synth_v1_import`.
  - `authoring/save/root/import.rs` and `import/runtime.rs` split: `ProjectFileRoot` in `authoring/save/root.rs` exposes a native pending-open and staged-document admission API (reserving a fresh `ProjectNamespace`, staging a validated `LoadedProject` + `ApplicationService`, committing or cancelling the reservation) and drops `ProjectFileRoot::import_inspection` / `AdmittedNamespace.inspection`. `synth_v1_import` owns `ImportOpenJob`, `ConvertedImportOpen`, `StagedImportApplication`, and session-keyed `ImportInspection` keyed by `SaveSessionId` on top of that native API.
- **Stay in `synth_project_v2` and migrate off `synth_core` (25 authoring code files + 1 string-literal file + relocated `fresh.rs`):**
  - Production native authoring (14 files): `operations.rs`, `operations/audio_import/material.rs`, `operations/edits.rs`, `operations/factories.rs`, `operations/note_commit.rs`, `parameter_domains/choices.rs`, `parameter_fields.rs` (also calls `synth_script::compile` at line 150 and reads `ParameterUnit` at line 284 — migrates to `synth_script_v2` in slice 4), `presentation.rs`, `presentation/filter.rs`, `presentation/lfo.rs`, `presentation/ports.rs`, `recording/backend.rs`, `revision.rs`, `symbolic.rs`.
  - Inline unit tests (11 files): `application_tests.rs`, `operations/asset_collection/tests.rs`, `operations/capture/tests.rs`, `operations/gesture/tests.rs`, `operations/history/tests.rs`, `operations/origin_tests.rs`, `recording/audio_tests.rs`, `recording/mixed_tests.rs`, `recording/retention_tests.rs`, `recording/test_support.rs`, `save/tests.rs`.
  - String literal (1 file): `parameter_domains/register.rs:454` (and `parameter_domains/v2-parameter-domains.csv:453`) contains `"u32 (1..=synth_core::SidNoiseSeed::MAX)"` as an executable string literal, not a comment; slice 3 updates it alongside `SidSeed` so literal `synth_core` scans in `crate_boundary` do not trip.

### 4B. Standalone Probes and Studio

- **`project_serialization_probe`:** `src/legacy_parameters.rs` and the legacy note-config rounding test in `src/strict_json.rs` (`legacy_note_scalar_rounding_matches_plain_serde_without_changing_native_decimal_rules`) move with `synth_v1_import`. `src/lib.rs`, `src/asset_boundaries.rs`, `src/parameter_reference_audit.rs`, `src/tagged_tuning.rs`, and the two `#[path]` fixtures (`note_rack_fixture.rs`, `native_configurations.rs`) migrate to `synth_core_v2` and `synth_project_v2` native choices, after which the probe drops `synth_core`.
- **`sample_map_editor_probe`:** Zero direct `synth_core` references in its own `src/`; depends on `synth_core` solely through `#[path]` test fixtures `note_rack_fixture.rs` and `sample_map_fixture.rs`. Once those two fixtures migrate to `synth_core_v2`, the probe drops `synth_core`.
- **`experiments/pertylizer-studio`:** Drops direct `synth_core` and `synth_script` dependencies in `Cargo.toml`. Its 15 direct `.rs` files (plus its 1 `synth_core`-naming `#[path]` fixture `native_configurations.rs` at `views/module/tests.rs:26`) migrate units (`Gain`, `Seconds`) to `synth_core_v2`, port presentation types (`PortDirection`, `PortType`, `PortValueDomain`) and catalogue choices (`LfoWaveform`, `MacroSource`, `ModMatrixGridSize`) plus the native-variant-to-YAMS-prefix lookup (`src/script.rs:195`) to `synth_project_v2`, scripts to `synth_script_v2`, and V1 song import (`src/song.rs`, `src/main.rs` `--conversion-report`, plus its 2nd `#[path]` include `project_runtime_conversion_limits.rs` -> `project_note_limits.rs`) to `synth_v1_import`. `prepare_fresh_project_root` (used by `src/script_tests.rs:10`) relocates with `conversion/project/fresh.rs` into native `synth_project_v2::authoring::save` and migrates its five Group A units to `synth_core_v2`.

## 5. Stage 0 Slice 3a Migration Record (2026-12-07)

Scope: engine-wide quantities, tempo, controller, MIDI channel/note/CC/velocity, `SampleCount`, `DeviceSampleRate`, and `SessionInstrumentId` in `synth_engine_v2` (plus its consumers in `synth_project_v2` tests and `pertylizer` lowering/examples).

- **Retired duplicate engine types (10 replaced by `synth_core_v2` re-exports):** `quantities::{SampleRate, Frequency -> Hertz, Seconds, GainFactor -> Gain, NormalizedLevel -> NormalizedValue, KeyIdentity -> MidiNote, NoteVelocity -> Velocity}`, `tempo::Bpm`, and `controller::{BipolarLevel -> BipolarValue, MidiController -> MidiCcNumber}`.
- **Retired transitional bridge:** removed `From<V2::SampleRate> for synth_core::SampleRate` from `crates/synth_engine_v2/src/quantities.rs` and updated [spec-host-profile-and-render-limits.md](../specs/spec-host-profile-and-render-limits.md).
- **Zero remaining `synth_core` code references in covered areas:** `quantities.rs`, `tempo` (`tempo.rs`, `tempo/*`), `controller.rs`, `profile.rs`, `diagnostics.rs`, `plan.rs`, `producer_programs` (`producer_programs.rs`, `producer_programs/*`), `host/*`, `recording/*`, `stream/mixed*`, `examples/evd_0016_host_time.rs`, `tests/mixed_source_bridge.rs`, and `tests/mixed_transfer_rehearsal.rs`.
- **Changed clamp / validation / rounding dispositions (every site listed per Stage 0 slice 3):**
  - `crates/synth_engine_v2/src/recording/notes/types.rs` (`Midi1Input::from_bytes`): `synth_core::MidiChannel::new((status & 0x0f) + 1)` (V1 clamping) -> checked `MidiChannel::from_zero_based(status & 0x0f)?` (refuses out-of-range; status nibble is `0..=15`); `midi_velocity` uses checked `Velocity::from_midi_u7(value)`.
  - `crates/pertylizer/src/lowering/midi_cc.rs` (`MidiCcSelector::from_saved`, `MidiCcInput::from_bytes`): V1 clamping `synth_core::MidiChannel::new(...)` -> checked `MidiChannel::from_zero_based(...)` (refusing `> 15` via `None` / `MidiCcError::Unit`).
  - `crates/synth_engine_v2/examples/evd_0016_host_time.rs`: `DeviceSampleRate::new(rate_hz)` now returns `Result` and refuses `0` (`DeviceSampleRate::new(rate_hz)?`); all simulator matrix rates (`8_000..=192_000`) are nonzero and produce bit-identical output verified by `check_v2_docs.py --evidence`.
  - `crates/synth_engine_v2/src/tempo.rs` (`TempoMap::tempo_at`): clamps the reciprocal `60.0 / weighted.clamp(low, high)` into `[min_bpm, max_bpm]` before `Bpm::try_from(resolved).unwrap_or(segment.bpm)` so 1-ULP reciprocal overshoot near `f64::MAX` snaps cleanly to the declared ramp endpoints (report/display query only; no render or digest consumer).
- **Diagnostic text updates:** unit refusals now name `Hertz`, `MidiNote`, `Velocity`, `NormalizedValue`, `BipolarValue`, and `MidiCcNumber`; `MidiNote::Display` prints `note N` (previously `KeyIdentity` printed `key N`); `SessionInstrumentId::Display` prints `SessionInstrument(n)` (previously `Instrument(n)`). No audio output or pinned digest changed.

## 6. Stage 0 Slice 3b Migration Record (2026-12-07)

Scope: remaining Group A unit types (`Cents` re-exported as `PitchCents`, `Decibels`, `Milliseconds`, `Ratio`, `Semitones`, plus `Hertz`, `Seconds`, `Gain`, `NormalizedValue`, `BipolarValue`, `Bpm`, `MidiNote`, `Velocity`, `SampleRate`) across all `synth_engine_v2` node settings, preparation, DSP kernels, tests, and cross-crate callers (`synth_project_v2/tests/support/owned_patch*.rs` and `pertylizer/src/lowering/`).

- **Re-exports completed:** `synth_engine_v2::quantities` now re-exports all remaining Group A types (`Decibels`, `Milliseconds`, `PitchCents`, `Ratio`, `Semitones`, alongside `DeviceSampleRate`, `Gain`, `Hertz`, `MidiChannel`, `MidiNote`, `NormalizedValue`, `SampleCount`, `SampleRate`, `Seconds`, `UnitError`, `Velocity`). Engine's `quantities::Cents` remains the `±12,000` pitch-bend domain; `PitchCents` is `synth_core_v2::Cents`.
- **Scalar DSP helpers moved to scanned `synth_engine_v2::dsp_math` (§3C):** `apply_fm`, `apply_cv`, `to_tan_coeff`, `to_exp_coeff`, `phase_increment`, `ms_to_exp_coeff`, `ms_to_samples`, `db_to_linear`, `db_to_linear_f32`, `semitones_to_ratio`, `midi_note_to_frequency_12tet` live in a dedicated `REGION`/`REGION_MODULES` module (`src/dsp_math.rs`) so they are scanned under the full render-loop purity audit while `node/kernels.rs` stays free of `.exp2(` / `.powf(` under `SOUND-INV-023`. `convolution.rs` inlines linear mix interpolation (`frame * (1.0 - mix) + wet * mix`) in place of `synth_core::NormalizedValue::blend`.
- **Render-loop purity audit tightened:** added `src/dsp_math.rs` (`dsp_math`) to `REGION` / `REGION_MODULES`, removed all 10 retired `synth_core::{Hertz, Seconds, Milliseconds, MidiNote, Semitones}::*` qualified-call entries from `crates/synth_engine_v2/tests/render_loop_purity.rs`, and temporarily allowlisted `"synth_core::SampleRate::new"` for the single transitional `OnePoleSmooth` bridge in `voice/spatial.rs` (retires in Slice 0.3c).
- **Changed clamp / validation / saturation dispositions (§3A & §3B):**
  - **Unit-boundary refusal (§3B):** invalid `NaN`, infinite, negative-time, out-of-range `NormalizedValue`/`BipolarValue`, `Ratio < 1.0`, or `MidiNote > 127` values are now refused at `synth_core_v2` construction before entering `IrNodeKind` / `prepare`. `node.rs::voice_modules_and_inserts_refuse_out_of_range_settings_before_rendering` asserts unit-level refusal for the 9 cases that previously constructed invalid `synth_core` wrappers (`SpatialPanner`, `VectorMixer`, `PadSynth`, `SpectralBlur`, `PhaseVocoder`, `MechanicalNoise` duration/level, `LadderFilter` drive, `Vocoder` NaN window) while retaining all remaining `prepare`-level range refusals (70 total checks).
  - **Live DSP saturation sites (§3A):** real-time CV/modulation/panning/damping accumulations in `node/kernels.rs` (8 `NormalizedValue`/`BipolarValue`/`Velocity` sites) and `voice/spatial.rs` (4 damping/pan sites) use explicit `NormalizedValue::saturating`, `BipolarValue::saturating`, and `Velocity::saturating` with explicit finite bounds preserved.
  - **Lowerer boundary validation (`pertylizer/src/lowering/graph.rs` & `synth_project_v2/tests/support/owned_patch*.rs`):** every authored Group A parameter now constructs checked `synth_engine_v2::quantities::*` / `BipolarValue` / `Bpm` values via `quantity(...)` / `checked(...)`, surfacing a refusal diagnostic instead of silent V1 clamping if a value falls outside the unit's domain.
- **Zero remaining Group A `synth_core` imports in `synth_engine_v2`:** only `voice/spatial.rs`'s transitional `OnePoleSmooth` bridge (Slice 0.3c) and `tuning.rs` / `tests/tuning.rs` / `tests/sampler.rs` / `ir/*_tests.rs` `PreparedTuning::from_frequencies` (Slice 0.3d) remain.

## 7. Stage 0 Slice 3c Migration Record (2026-12-07)

Scope: all 23 Group B engine-internal DSP primitives/tables and all Group D executable catalogue choice enums and SID register types inside `synth_engine_v2`, plus cross-crate mappings in `synth_project_v2/tests/support/owned_patch_{effects,native_kinds}.rs` and `pertylizer/src/lowering/graph.rs`.

- **Engine-internal DSP primitives & hashing moved into scanned `REGION` modules:**
  - `crates/synth_engine_v2/src/dsp.rs` (`AllpassState`, `BufferIndex`, `FilterState`, `NoiseState`, `OnePoleSmooth` on V2 `Seconds`/`SampleRate`, `Phase` with `advance`/`advance_fract` and no `new_unchecked`, `StereoBalance` with `saturating`, `StereoSample`, `easing_position`).
  - `crates/synth_engine_v2/src/hash.rs` (`splitmix64`, `splitmix64_unit`, `RtRng`).
  - `crates/synth_engine_v2/src/voice/spatial.rs`: local `Meters`, `MetersPerSecond`, `SampleOffset`, `Position3`, retiring the last transitional `synth_core::SampleRate` bridge.
  - `crates/synth_engine_v2/src/voice/math_oscillator.rs`: local `OscFrameCounter` replacing `synth_core::FrameCount`.
- **Engine-owned executable catalogue choices & bounded counts:**
  - `crates/synth_engine_v2/src/inserts.rs`: `WaveshaperCurve`, `ReverseGateMode`, `ReverseGateTrigger`, `FftSizeOption`, `ImpulseResponse`, `NodeVoiceCount`, and validated `ConvolverDecay` (`0.1..=1.0`, refusing non-finite or out-of-range values).
  - `crates/synth_engine_v2/src/voice/types.rs` (re-exported from `voice.rs`) + `SidRegisterRange` in `diagnostics.rs`: `formant::{FORMANT_FREQ, FORMANT_BW, FORMANT_GAIN}`, `StepCount`, `SubOscWaveform`, `SubOscOctave`, `Waveform`, `MechanicalNoiseType`, `EasingCurve`, `KineticLoopMode`, `ChaoticSystem`, `MathAlgo`, `Polarity`, `TuringScale`, `GrainWindow`, `GrainSource`, `SID_SEQ_STEPS`, `SID_FREQ_REG_MAX`, `SID_PW_REG_MAX`, `SidFrequencyRegister`, `SidPulseWidthRegister`, `SidSequenceLength`, `SidSequenceRate`, `SidWaveformMask`, `SidFrequencyMask`, validated `SidNoiseSeed` (`1..=0x7F_FFFF`), `SidModel`, `SidClock`, `SidQuality`.
- **Render-loop purity audit updated:** added `src/dsp.rs`, `src/hash.rs`, and `src/voice/types.rs` to `REGION` (`"dsp"` added to `REGION_MODULES`, with an explicit `REGION.contains(&"src/hash.rs")` assertion so the `"hash"` check cannot go hollow while `../synth_core/src/hash.rs` remains for the VM), removed all 20 `synth_core::*` entries from `qualified_calls` (their implementations are now directly scanned inside `REGION`), and removed stale `"to_linear"`, `"multiplier"`, `"from_mono"`, and `"apply_pan"` allowlist entries.
- **Changed clamp / validation dispositions:**
  - `ConvolverDecay::new` and `SidNoiseSeed::new` now return `Result` and refuse invalid/out-of-range inputs instead of silently clamping (`pertylizer/src/lowering/graph.rs` surfaces `LoweringReason::UnsupportedParameterValue` via `quantity(...)`).
  - `NodeVoiceCount::new(u8)` drops V1 `VoiceCount`'s silent `[1, 128]` clamp and stores the raw `u8`; `prepare_ensemblechorus` (`2..=3`) and `prepare_modalresonator` (`4..=16`) continue to refuse every out-of-range value at admission.
  - `Phase::advance_fract` replaces `synth_core::Phase::new_unchecked` at `voice/tract.rs:371` (where both `phase` and `increment` are non-negative), dropping `new_unchecked` and its `debug_assert!`.
  - `StereoBalance::saturating` replaces V1 clamping `synth_core::StereoBalance::new` at the live keyboard-panner accumulation site in `node/kernels.rs`.
- **Zero remaining Group B or Group D `synth_core` code references in `synth_engine_v2`:** only the tuning/12-TET/`DenormalGuard` test and tuning files listed in §6 (`tuning.rs`, `tests/tuning.rs`, `tests/sampler.rs`, `ir/{resource,storage}_tests.rs`, `tempo_projection.rs`, Slice 0.3d) and `script` (Slice 0.4) remain.

## 8. Stage 0 Slice 3d Migration Record (2026-12-07)

Scope: Group E tuning ownership (`TuningTable` in `synth_engine_v2::tuning` and `TuningPreset` in `synth_project_v2::tuning`) and Group H test-only FTZ/DAZ `DenormalGuard` helpers under ADR-0104 clause 8.

- **`synth_engine_v2::tuning`:** owns V2 `TuningTable` (`equal_temperament`, `just_intonation`, `pythagorean`, `equal_temperament_19`, `equal_temperament_31`) on `synth_core_v2::{Hertz, MidiNote}` with bit-identical frequency formulas and `PreparedTuning::from_frequencies([Hertz; 128])`. Retired V1 clamping assertions in `src/tests/tuning.rs` (lines 37, 130) and replaced `synth_core::Hertz::from_midi` in `src/tests/{sampler,tuning}.rs` with test-local 12-TET reference helpers.
- **`synth_project_v2::tuning`:** owns `TuningPreset` (`EqualTemperament`, `JustIntonation`, `Pythagorean`, `ET19`, `ET31`, re-exported from `synth_project_v2::tuning`) with identical `serde` spellings, `ALL`, `name`, `id`, `from_id`, `from_index`, and `index`.
- **Test-only `DenormalGuard` (ADR-0104 clause 8, zero `unsafe` in production):** added narrowly scoped test-only FTZ/DAZ `DenormalGuard` helpers in `crates/synth_engine_v2/tests/tempo_projection.rs` and `crates/synth_project_v2/tests/support/denormal.rs` (used by `tests/document.rs` and `tests/support/owned_patch_cases.rs`).
- **Zero non-script `synth_core` code references left in `synth_engine_v2`:** the only remaining `synth_core` code in `crates/synth_engine_v2/` is `synth_core::script::*` (retired in Slice 0.4) and manifest/purity assertions (retired in Slice 0.4/0.5).

## 9. Stage 0 Slice 3e Migration Record (2026-12-07)

Scope: native `synth_project_v2` data model, format/serde wrappers, authoring presentation, standalone probes (`serialization_probe`, `sample_map_editor_probe`), workspace test consumers, and `experiments/pertylizer-studio`.

- **Shared unit vocabulary & serde boundary:** added `synth_core_v2` to `crates/synth_project_v2/Cargo.toml` under accepted ADR-0104 (reaching `pertylizer`'s delivered dependency graph transitively through `synth_project_v2`), plus to both probes and Studio, and to `crates/pertylizer/Cargo.toml` `[dev-dependencies]` for test fixtures. Added `crates/synth_project_v2/src/units_serde.rs` for field-level `MidiNote` / `Option<MidiNote>` / `MidiChannel` / `MidiCcNumber` serialization and manual `Serialize` on float-unit wrappers (`values.rs`, `native/values.rs`, `sampling.rs`, `tuning.rs`, `tuning/interval_json.rs`) preserving byte-for-byte JSON output including `-0.0` bits and `float_roundtrip`/`arbitrary_precision` semantics.
- **Format-owned persisted catalogue choices & native value types:**
  - `crates/synth_project_v2/src/choices.rs`: all 33 format-owned Group D persisted choice enums with exact serde spellings, `ALL`, `name()`, `description()`, `id()`, `from_id()`, `from_index()`, `index()`, and domain helpers.
  - `crates/synth_project_v2/src/native/values.rs`: format-owned `ConvolverDecay` (`0.1..=1.0`), `AuthoredBeatDivision` (`> 0.0`, bit-exact `PartialEq`/`Eq`), `Octaves(i32)`, `SID_NOISE_SEED_MAX`, `SidRegisterRange`, and the 6 SID register types (`SidFrequencyRegister`, `SidPulseWidthRegister`, `SidSequenceLength`, `SidSequenceRate`, `SidWaveformMask`, `SidFrequencyMask`). Updated `SidSeed`'s domain description in `authoring/parameter_domains/{register.rs,v2-parameter-domains.csv}` to `"u32 (1..=0x7F_FFFF)"`.
  - `crates/synth_project_v2/src/assets/preparation/geometry.rs`: format-owned `PreparedFrameCount(usize)` (re-exported from `assets` and `assets::preparation`) replacing `synth_core::FrameCount`.
  - `crates/synth_project_v2/src/authoring/presentation.rs`: format-owned `PortDirection`, `PortType`, `PortValueDomain`, and `script_module_prefix(variant: &str)`.
  - `crates/synth_project_v2/src/authoring/save/fresh.rs`: relocated native `prepare_fresh_project_root` / `PreparedProjectRoot` / `FreshProjectRootError` out of `conversion/project/fresh.rs` (keeping a temporary re-export in `conversion/project/fresh.rs` until Slice 0.3f).
- **V1 boundary adapters kept explicit for Slice 0.3f:** V1 conversion and legacy authoring modules (`conversion/` and `authoring/{copy,legacy_sample_assets,native_parameters,saved_*}`) explicitly convert `synth_core` -> `synth_core_v2` / `choices::*` at the boundary while preserving V1 clamping semantics for V1 imports.
- **Zero non-script `synth_core::` code references left in native `synth_project_v2/src/` and `experiments/pertylizer-studio/src/`:** the only remaining `synth_core::` references in native `synth_project_v2/src/` are the 3 Slice 0.4 script sites (`note_script.rs`, `occurrence.rs`, `authoring/parameter_fields.rs`), and Studio has zero `synth_core::` references anywhere in `src/`.

## 10. Stage 0 Slice 3f Migration Record (2026-12-08)

Scope: Group G V1 import/conversion extraction into workspace crate `crates/synth_v1_import` and `ProjectFileRoot` decoupling under `ADR-0104` clause 5.

- **New workspace member `crates/synth_v1_import`:** added to root `Cargo.toml` `[workspace] members` with opt-in `mixed-source-rehearsal` conformance feature forwarding `synth_project_v2/mixed-source-rehearsal` and `synth_engine_v2/mixed-transfer-rehearsal`. Owns all 131 V1 `conversion/` modules, all 12 legacy authoring modules (`copy/legacy_modules*`, `copy/legacy_sampler.rs`, `legacy_sample_assets*`, `native_parameters.rs`, `saved_*`), `legacy_json.rs`, and `import_root.rs` + `import_root/runtime.rs`. Inherent legacy methods on `DocumentRevisionOwner` and `OpenInstanceRegistry` are exposed as extension traits re-exported via `synth_v1_import::prelude`.
- **`ProjectFileRoot` decoupled (`ADR-0104` clause 5):**
  - Replaced `crates/synth_project_v2/src/authoring/save/root/import*` with native pending-open APIs in `crates/synth_project_v2/src/authoring/save/root/pending.rs` and `pending/runtime.rs` (`PendingOpenReservation`, `StagedPendingApplication`, `PreparedPendingRecording`, `PreparedPendingReplacement`, `ReadyPendingReplacement`, `CommittedPendingReplacement`, plus `reserve_pending_open*`, `check_pending_open`, `cancel_pending_open*`, `stage_pending_open`, `prepare_pending_recording`, `prepare_pending_replacement`, `FileOpenError::NamespaceMismatch`, and `ProjectFileRoot::check_session`).
  - Removed `AdmittedNamespace.inspection` and `ProjectFileRoot::import_inspection` from `synth_project_v2`, and removed the temporary `conversion/project/fresh.rs` re-export.
  - `synth_v1_import::import_root` builds `ImportOpenJob`, `ConvertedImportOpen`, `StagedImportApplication`, `PreparedImportRecording`, `PreparedImportReplacement`, `ReadyImportReplacement`, `ImportInspection`, `ImportRootExt`, `ImportRuntimeRootExt`, and pre-allocated zero-allocation `ImportInspectionRegistry` (`with_capacity(SaveSessionCount)`, `get(&root, session)`, `remove(session)`, `prune(&root)`, with pre-retirement bound slot reservation inside `prepare_import_replacement`) on top of `ProjectFileRoot`'s public pending-open primitives.
- **V1 import tests, fixtures, and consumers relocated:**
  - Moved 55 V1 conversion integration test suites, 39 V1 support modules (36 renamed + 3 bridge/split files), 5 golden JSON fixtures, `serialization_probe`'s `legacy_parameters` and legacy note-scalar tests, and the V1-import-driven owned-patch bridge (`v1_owned_patch_bridge.rs`) into `crates/synth_v1_import/tests/`.
  - Split mixed native+V1 tests (`project_fresh_root`, `module_port_presentation`, `module_parameter_fields`, `delay_semantic_audit`) so native tests remain in `synth_project_v2/tests/` while V1 catalogue/source tests live in `synth_v1_import/tests/`.
  - Dropped V1 `synth_engine` from `crates/synth_project_v2/Cargo.toml` `[dev-dependencies]` (zero files in `synth_project_v2` name `synth_engine::`); shrank `synth_sequencer` dev-oracle references in `synth_project_v2` from 20 files to 2 and `synth_modules` references from 8 files to 3.
  - Wired `crates/pertylizer` (`[dev-dependencies]`) and `experiments/pertylizer-studio` to `synth_v1_import`.
  - Updated `crates/synth_engine_v2/tests/crate_boundary.rs` to pin `synth_v1_import` as a workspace member, verify no V2 crate (`synth_core_v2`, `synth_engine_v2`, `synth_project_v2`) depends on `synth_v1_import`, verify `synth_project_v2` has no `synth_engine` edge, and point `run_legacy_conversion_feature_controls` at `synth_v1_import` (plus native `project_fresh_root` in `synth_project_v2`).
- **Remaining `synth_core` references in `crates/synth_project_v2/src/`:** only the 3 Slice 0.4 script sites (`note_script.rs`, `occurrence.rs`, `authoring/parameter_fields.rs`). Zero non-script `synth_core` code remains anywhere in `synth_project_v2/src/` or `serialization_probe/src/`.

## 11. Stage 0 Slice 4 Migration Record (2026-12-08)

Scope: Group F YAMS compiler and real-time bytecode VM extraction into workspace crate `crates/synth_script_v2` under `ADR-0104`, retiring direct `synth_script` and `synth_core::script` dependencies from `synth_engine_v2`, `synth_project_v2`, and `experiments/pertylizer-studio`.

- **New workspace member `crates/synth_script_v2`:** added to root `Cargo.toml` `[workspace] members` with `#![forbid(unsafe_code)]`, zero `[dev-dependencies]` and zero `[build-dependencies]`, and normal dependencies limited strictly to `synth_core_v2`, `thiserror`, and `libm` (zero V1 crates, zero `serde`, system-library-free EVD-0016 closure).
  - Owns both the off-thread YAMS front-end (`ast`, `compile`, `diag`, `fmt`, `lexer`, `parser`, `parser_storage`, `portable_storage`, `span`, `symbols`, embedded `assets/yams.md`), cold backing inspection (`storage`), off-thread parameter/input metadata (`unit`), and the allocation-free real-time bytecode VM (`bytecode`, `eval`, `hash`), preserving YAMS source syntax and runtime semantics.
  - Replaces V1 `PortName` global interning and leaked `&'static str` on `ScriptParamDecl` and `SourceInput::LocalParam` with owned `String` (and `ScriptParamDecl::name(&self) -> &str`), checking both `SourceInput::Module` and `SourceInput::LocalParam` in `PortableNoteProgram::retained_backing_bytes`.
  - Ports all 199 unit tests and all 6 `portable_note` integration tests (using a test-only `DenormalGuard` helper in `tests/support/denormal.rs` per `ADR-0104` clause 8).
- **V2 and Studio consumer migration:**
  - `crates/synth_engine_v2`: replaced `synth_script` with `synth_script_v2`, dropped `synth_core` from `Cargo.toml` (zero V1 dependencies in `synth_engine_v2`), parameterized `ControlSpec<'a>`, `ParameterDescription<'a>`, and `InstalledParameterDescription<'a>` with covariant `DescriptorValues<'a, T>` so script parameter names borrow `&'a str` from `&'a ScriptProgram` with zero allocations and zero global locks, and retargeted `tests/render_loop_purity.rs` (`REGION`, `SCANNED_VM_IMPORTS`, and tests, also dropping the retired `"lerp"` waiver) from `../synth_core/src/{script/eval,script/bytecode,hash}.rs` onto `../synth_script_v2/src/{eval,bytecode,hash}.rs`.
  - `crates/synth_project_v2`: replaced `synth_script` with `synth_script_v2`, retired the last 3 `synth_core` script references in `src/` (`note_script.rs`, `occurrence.rs`, `authoring/parameter_fields.rs`), and refreshed both standalone probe lockfiles (`serialization_probe`, `sample_map_editor_probe`).
  - `crates/synth_v1_import`: added `synth_script_v2` to `[dev-dependencies]` for `tests/v1_owned_patch_bridge.rs`.
  - `experiments/pertylizer-studio`: replaced `synth_script` with `synth_script_v2` in `Cargo.toml`, `Cargo.lock`, `src/script.rs`, and `src/script_tests.rs`.
  - `crates/synth_engine_v2/tests/crate_boundary.rs`: added `the_workspace_lists_synth_script_v2_as_a_member` and `synth_script_v2_reaches_only_v2_core_thiserror_and_libm`, removed `"synth_core"` and `"synth_script"` from `synth_engine_v2`'s allowlist (moving both to `forbidden`), forbade V1 `"synth_script"` in `synth_project_v2` and `serialization_probe`, and updated `synth_project_v2` / `serialization_probe` checks to require `synth_script_v2`.
- **Zero `synth_core` or `synth_script` code references remain in `crates/synth_engine_v2/` or `crates/synth_project_v2/src/`** (only comments and boundary assertions remain). Only the final Slice 0.5 manifest/oracle boundary closure remains.

## 12. Stage 0 Slice 5 Boundary Closure Record (2026-12-08)

Scope: final V1 dependency removal from `synth_project_v2`, both standalone probes, and `experiments/pertylizer-studio`, `crate_boundary` enforcement of Stage 0 falsifier 1 (V1 crate/manifest/oracle-file boundaries) under `ADR-0104`, Slice 0.2 `synth_core_v2` polish, and retiring transitional Stage 0 prose in V2 specs.

- **Retired remaining non-oracle V1 references in `synth_project_v2/tests/support/`:**
  - Replaced `synth_core::{DelayMode, FilterMode, FilterModel, DistortionMode, LfoWaveform}` in `standalone_runtime_probe.rs`, `owned_patch_effect_storage_tests.rs`, and `native_template_runtime_controls.rs` with `synth_project_v2::choices::*`.
  - Replaced `synth_core::PortDirection` in `standalone_template_runtime_probe.rs` with `synth_project_v2::authoring::presentation::PortDirection`.
  - Replaced `synth_modules` modulation-depth constants (`CUTOFF_MOD_SEMITONES`, `PITCH_MOD_SEMITONES`, `DETUNE_MOD_SEMITONES`, `FREQUENCY_MOD_SEMITONES`) in `owned_patch_modulation.rs`, `owned_patch_modulation_original.rs`, and `standalone_template_runtime_probe.rs` with V2-owned constants in `owned_patch_modulation.rs`.
- **Manifest & lockfile closure:**
  - `crates/synth_project_v2/Cargo.toml`: dropped `synth_core` from `[dependencies]` (retained only in `[dev-dependencies]` for the named V1 comparison-oracle test `tests/delay_semantic_audit.rs`), moved now-unused `hound` from `[dependencies]` to `[dev-dependencies]` (its `src/` consumers moved into `synth_v1_import` in Slice 0.3f under `ADR-0104` clause 5, leaving `hound` used only by owned-patch WAV test helpers and emitting an unused-dependency warning from Cargo under the current toolchain; `pertylizer` declares `hound` directly, so the shipping dependency closure is unchanged; explicitly approved by the maintainer on 2026-12-08 prior to squash-merge to `main`), and dropped `synth_modules` completely from `[dev-dependencies]`. Only two test files in `synth_project_v2` name any V1 crate: `tests/delay_semantic_audit.rs` (`synth_core`, `synth_sequencer`) and `tests/mod_midi_request.rs` (`synth_sequencer`).
  - `crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml` and `sample_map_editor_probe/Cargo.toml`: dropped `synth_core` and refreshed their `Cargo.lock` files.
  - `experiments/pertylizer-studio/Cargo.toml`: dropped `synth_core` and refreshed `Cargo.lock`; Studio reaches V1 solely through `synth_v1_import`.
- **`crates/synth_core_v2` Slice 0.2 polish folded in:** added `#[must_use]` on `SampleCount::checked_add` and `SampleCount::checked_sub`, removed the redundant `#[allow(clippy::cast_possible_truncation)]` attribute on `Velocity::to_midi_u7`, and added `MidiNote::A0` and `MidiNote::C8` unit-test assertions.
- **`crates/synth_engine_v2/tests/crate_boundary.rs` Stage 0 falsifier 1 enforcement:**
  - Added `all_four_v2_crates_exclude_v1_workspace_crates_under_adr_0104`: checks `cargo tree --locked --package <pkg> --all-features --target all` against all twelve V1 workspace crates plus `synth_v1_import` for `synth_core_v2`, `synth_script_v2`, and `synth_engine_v2` (`normal,build,dev`), for `synth_project_v2` (`normal,build`), and for `synth_project_v2` (`normal,build,dev`, permitting only the two pinned dev-oracles `synth_core` and `synth_sequencer`), plus a fail-closed full-manifest and lockfile direct-dependency scan of `experiments/pertylizer-studio` forbidding all twelve V1 workspace crates.
  - Updated `project_legacy_oracle_is_dev_only_and_named_by_conformance_tests` (identifier-boundary source scan so `use synth_core as ...` cannot bypass the check), `project_native_value_oracle_is_test_only_and_named_by_conformance_consumers` (forbidding `synth_modules` on every edge with positive root control), `assert_headless_serialization_graph`, and `native_sample_map_widget_uses_normal_project_data_without_an_engine` to forbid all twelve V1 workspace crates plus `synth_v1_import`.
- **Stage 0 falsifier status (`native-catalogue-completion.md#stage-0-is-wrong-if`):**
  1. **V1 crate/manifest/oracle-file boundary:** satisfied and enforced by `crate_boundary` (`all_four_v2_crates_exclude_v1_workspace_crates_under_adr_0104`, `project_legacy_oracle_is_dev_only_and_named_by_conformance_tests`, `project_native_value_oracle_is_test_only_and_named_by_conformance_consumers`, and both standalone probe witnesses).
  2. **`synth_core_v2` unit invariants:** satisfied (`#![forbid(unsafe_code)]`, sole normal dependency `thiserror`, zero `serde`/DSP/V1 deps, every unit constructor refuses non-finite and out-of-domain values, verified by `synth_core_v2` unit tests and `crate_boundary`).
  3. **Native JSON domain and byte-for-byte round-trip (including signed zeros):** satisfied by `synth_project_v2` lib/integration suites and `serialization_probe` / `sample_map_editor_probe` independent normal-dependency witnesses; the full 8-`serde_json`-feature-union matrix (`project_tagged_tuning_reader_survives_json_feature_unions`) follows the [JSON matrix gate](../../../docs/workflow/gates.md#json-feature-union-matrix-gate).
  4. **Accepted fixture render equivalence:** satisfied — every changed clamp/validation/diagnostic disposition across Slices 0.3a–0.4 is recorded in §§5–11, `check_v2_docs.py --evidence` (EVD-0016 simulator) passes bit-identically, and all V2 engine, lowering, and owned-patch render tests pass.
