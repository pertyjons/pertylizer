# Native catalogue completion

Status: **complete, 2026-12-11.** Accepted 2026-12-07 under [ADR-0104](decisions/ADR-0104-v2-catalogue-and-crate-independence.md).
It changes no persisted format or host limit, and it does not lift the Phase
10D stop on native-format application integration. Its dependency changes are
governed by ADR-0104: the V2 crates lose `synth_core`, `synth_script`, and the
other V1 crates, gain `synth_core_v2` and `synth_script_v2`, and V1 import
moves to a dedicated crate (`synth_v1_import`).

Phase 10A is complete under [REV-P10A](reviews/phase-10a-exit-review.md). That
review assigns "otherwise unqualified native execution" to the first compiler or
application consumer in 10B or later, and [ADR-0040](decisions/ADR-0040-v2-owns-its-dsp.md)
leaves open "how V2 acquires the rest of the catalog: adapter, port, or
rewrite". This plan answers that open follow-up with the maintainer's decision
and orders the work. It extends the development path of the
[owned patch integration](phase-10a-owned-patch-integration.md) and
[native DSP integration](phase-10a-native-dsp-integration.md) frames; it does
not reopen Phase 10A.

## Completion record

The [closure review](reviews/native-catalogue-completion.md) records the audit, repairs and checks.
Stage 11 is the final stage. Across stages 0–11 the register accounts for
all 558 fields on 73 types: 514 played, 33 references, one presentation
field and ten observation settings. The executable register probe covers
548 fields and records no refused alternatives or remaining inert fields.
The four observer types have a separate runtime owner under ADR-0027.

The standalone host accepts 44 of 68 built-in presets and all 12 templates.
Of the 24 excluded presets, 20 first report an oscilloscope and four first
report a target port or domain. These inventory results describe the pinned
host. Native-format integration in the shipping application remains with
Phase 10D.

## Why this plan exists

Studio and the native format cover every registered type: the field register
holds 558 fields of 73 types with limits, defaults and texts, and every one of
them can be authored and saved. The V1 application plays all of them. The V2
engine does not. The only path that turns a native V2 project into audio, the
owned-patch compiler in `synth_project_v2`'s test support, executes a
deliberate subset and refuses the rest by name, so a patch that uses any other
value does not render.

Measured on 2026-12-06 from the register and the compiler:

- **13 types execute nothing**: MSEG, Wavetable oscillator, Noise, Mixer, Audio
  input, Reverb, Chorus, EQ, Limiter, and the observers Oscilloscope, Signal
  monitor, Spectrum analyzer and Level meter (108 fields).
- **14 types execute a subset**: the register's probe finds 43 fields refusing
  at least one of their limits or choices, and the compiler often refuses every
  value but one. Examples: the oscillator plays only Sine and Saw with
  frequency, detune, octave, phase, FM, cross modulation and unison at fixed
  values; the filter only the Standard lowpass; the envelope only straight
  stages at time scale one; the LFO neither tempo sync, retrigger nor its random
  waveforms; glide refuses on every oscillator kind.
- **Modulation**: the Mod Matrix plays one law, a cable-free LFO output into a
  filter's cutoff or an oscillator's pitch, detune or frequency; its other
  sources and targets, direct LFO cables and hosted Scripts refuse. Besides the
  matrix, direct control cables from ten control sources (Envelope, Envelope
  follower, Euclidean, Random gates, Turing machine, Beat detector, Pitch
  tracker, Chaotic oscillator, Kinetic modulator, Drift generator) execute, and
  a static Mod Grid law (a global macro onto the master volume) executes.
- **Instrument settings** refuse mono and legato allocation, every stealing
  strategy except Oldest in a single-instrument plan with exclusive voice
  ownership (grouped multi-instrument plans refuse Oldest too), oversampling,
  unison,
  velocity-to-filter, glide, sidechain and transposition beyond ±24 semitones.
  Project returns, sends and automation also refuse; they are not part of this
  plan (see [out of scope](#out-of-scope)).
- **Fields that do nothing**: see [register check](#register-check).

## Decision this plan executes (ADR-0104)

On 2026-12-06 and 2026-12-07 the maintainer decided that **every module is
written in V2 and nothing is reused from V1**, and accepted
**[ADR-0104](decisions/ADR-0104-v2-catalogue-and-crate-independence.md)** to
bind this plan across phases. This answers ADR-0040's open follow-up with
"rewrite" for the whole catalogue.

What ADR-0104 binds, superseding ADR-0040 clause 1's earlier allowance:

- **Decided 2026-12-07: `synth_core` and `synth_script` are V1.** Once Stage 0
  completes, no V2 library crate (`synth_core_v2`, `synth_script_v2`,
  `synth_engine_v2`, `synth_project_v2`) or native-only standalone probe may
  depend on any of the twelve V1/non-V2 workspace crates (`synth_core`,
  `synth_config`, `synth_dsp`, `synth_sequencer`, `synth_modules`,
  `synth_script`, `synth_sampler`, `synth_engine`, `synth_mcp`, `synth_osc`,
  `synth_osc_protocol`, `pertylizer`) in normal or build dependencies, and V2
  does not extract V1 code into a shared crate. V1's code may be read as a
  description, never linked or copied. The only exceptions are the two ADR-0104
  names below: isolated V1 import (`synth_v1_import`), which reads V1 data by
  nature (and which application frontends such as `experiments/pertylizer-studio`
  use for V1 import after dropping direct `synth_core`/`synth_script` edges),
  and gated dev-only V1 comparison oracles in `synth_project_v2`. ADR-0104 makes
  these consequences binding:
  - it withdraws ADR-0040 clause 1's allowance to use `synth_dsp` for a value,
    a table or a non-kernel mathematical primitive immediately, and amends
    `SOUND-INV-013` in the
    [render contract](specs/spec-sound-core-render-contract.md);
  - it supersedes the Phase 1 work list's dependency surface in the
    [master plan](master-plan.md), which fixed `synth_core` "for existing
    domain newtypes", and the V1 entries in `synth_engine_v2`'s
    `tests/crate_boundary.rs` allowlist;
  - V2 builds its own vocabulary crate, `synth_core_v2`, to V2's standards
    rather than V1's. Stage 0 below says what it holds and how V2 moves to it.
    The owned-patch compiler's use of `synth_modules` modulation-depth
    constants goes too.
- **Measured scope, 2026-12-07:** `synth_engine_v2` and `synth_project_v2` both
  depend on `synth_core` directly, and on `synth_script`, which depends on it
  too; `experiments/pertylizer-studio` also depends on both directly and uses
  `synth_project_v2`'s V1 conversion APIs. Counting Rust files, `synth_core` is
  named in 207 files under the two V2 crates' `src` (64 in `synth_engine_v2`,
  143 in `synth_project_v2`), 142 under `tests` (17 in `synth_engine_v2`, 125 in
  `synth_project_v2`) and one example.
- **Settled in ADR-0104 (2026-12-07):**
  - **V1 import.** [ADR-0102](decisions/ADR-0102-best-effort-v1-project-import.md)'s
    import reads V1 projects in `synth_core`'s vocabulary (`ModuleType`,
    `ModuleParam`, the `params` enums, `InstrumentId`, `SampleId`). It spans
    131 of the 132 Rust files of `src/conversion` (59 of which name
    `synth_core`; `conversion/project/fresh.rs` has no V1 import vocabulary,
    uses only five Group A units, relocates into native
    `synth_project_v2::authoring::save` for `ProjectFileRoot::create_initial`,
    and migrates to `synth_core_v2` in slice 3) and 48 legacy files under
    `src/authoring` (25 of the 51 `synth_core`-naming files — mostly
    `saved_legacy_project`, `saved_mod_*`, `saved_parameters`,
    `legacy_sample_assets`, `copy/legacy_*`, and `native_parameters` — plus 23
    companion non-`synth_core` legacy modules including
    `authoring/save/root/import.rs` and `import/runtime.rs`, which split into
    a native pending-open/staged-admission API on `ProjectFileRoot` plus the
    V1 import coordinator in `synth_v1_import`, alongside native authoring
    files such as `presentation` and `operations/factories` that stay in
    `synth_project_v2`). Of the two standalone consumer fixtures,
    `serialization_probe` depends on `synth_core` both for V1 decoding checks
    (`legacy_parameters`, plus one legacy note-config test in `strict_json`)
    and for units and choices in native checks; `sample_map_editor_probe`
    depends on it only through `#[path]` test fixtures. Under ADR-0104 clause
    5, V1 import moves into a separate bridge crate (`synth_v1_import`) that
    depends on both V1 and V2 (with `ProjectFileRoot` dropping
    `ImportInspection` and `synth_v1_import` retaining session-keyed
    `ImportInspection` on top of the native admission API), taking
    `serialization_probe`'s V1 checks with it; neither V2 crate depends on it,
    and Studio reaches V1 solely through `synth_v1_import` for V1 import.
  - **Scripts.** `synth_script`, the script compiler that P07-S005 added,
    depends on `synth_core`, whose `script` module (`CompiledScript`, `Op`,
    `RegisterFile`, `EvalContext`) is the runtime V2's Script nodes execute.
    Under ADR-0104, YAMS source text stays unchanged and a clean V2 crate
    (`synth_script_v2`) replaces both `synth_script` and `synth_core::script`,
    built on `synth_core_v2` with zero V1 dependencies.
  - **Test oracles.** `synth_engine_v2` drops all V1 dependencies (normal,
    build, and dev). `synth_project_v2`'s dev-dependencies on `synth_engine`,
    `synth_modules`, `synth_sequencer`, and `synth_core` (the last solely to
    drive those V1 oracle traits and descriptors) remain explicitly permitted
    by ADR-0104 only in named V1 comparison-oracle test modules (never normal
    or build dependencies, never `src/`, never native tests, never owned-patch
    execution arithmetic, and under falsifier 4 never a kernel's sole
    acceptance criterion). V1-import-specific test oracles move with
    `synth_v1_import`.
- **Serialized meaning is not open.** Moving to `synth_core_v2` changes no
  byte of the native format. A value V2 has persisted reads back with the same
  meaning, or the native format changes version; a stored value never changes
  meaning silently. Stage 0 carries the check.

Each kind justifies itself by its own executable criteria rather than by
likeness to V1, and a deliberate difference from V1 is recorded, as
[ADR-0042](decisions/ADR-0042-envelope-segment-shape.md) recorded the
envelope's segment shape. [ADR-0102](decisions/ADR-0102-best-effort-v1-project-import.md)
keeps V1 import best effort.

## Falsifier and stopping rule

A slice is wrong if, after it, any of these holds for the kinds it covers:

1. a registered value of an **audio-affecting** field is accepted by the
   owned-patch compiler but changes the rendered output of **no** accepted
   patch (a silent drop), unless the register **declares the field inert**
   and names the stage that makes it play. A field that matters only in a
   mode, such as bit depth outside the Bitcrush mode or pulse width outside
   Pulse, is judged in the mode that uses it;
2. a registered value refuses without a named field refusal;
3. the register's playback column, or Studio, describes a value as played when
   the compiler refuses it, or as refused when it plays;
4. a kernel's own criteria are asserted only as likeness to V1 output;
5. V2 code reaches code the accepted ADR-0104 excludes. This covers every V2
   library crate's normal and build dependencies, `synth_engine_v2`'s dev
   dependencies, and the owned-patch compiler's execution logic; it exempts
   only `synth_v1_import` (and application V1 import through it) and the named
   dev-only V1 comparison-oracle modules ADR-0104 clause 7 admits in
   `synth_project_v2`.

Three classes are handled in the register rather than by the default-value
counterfactual:

- **Not audio-affecting by contract**: presentation fields such as the Mod
  Matrix's `grid_size`; observation settings, which must change no audio sample
  under [ADR-0027](decisions/ADR-0027-observation-and-analyzer-ownership.md)
  clause 3 and `SOUND-INV-022`; and a field an accepted record decides to keep
  in the format without effect. The probe asserts that an executable field of
  this class changes nothing. Observation settings belong to types the compiler
  refuses, so the probe cannot render them; they are classified, not probed,
  until their observation path exists.
- **References**, such as the sampler's `map` and a Mod Matrix slot's source
  and destination, are audio-affecting but have no enumerated range or choice
  list in the register (the sampler's `map` alone also has no register default;
  a slot's default is `null`). Their counterfactual changes the reference
  between two valid referents, such as two sample maps or two route targets.
- **Declared inert**: an audio-affecting field the compiler accepts at the
  values it accepts but that reaches no arithmetic yet. The register says so,
  with the stage that makes it play; the probe asserts that it is still inert,
  so the declaration cannot outlive the stage. The stage removes the
  declaration.

A misclassified field blocks acceptance of the slice. Optional implementation
detail does not.

## Definition of done for every slice

- For an audio-affecting kind: the kernel in `synth_engine_v2`, with real-time
  rules kept (no allocation, lock or panic in `process`), its own criteria as
  tests, and its preparation refusals named.
- The owned-patch compiler lowers every registered value of the slice's fields,
  or keeps a named refusal that the slice states as deliberate.
- An **audio counterfactual** per audio-affecting field that is not declared
  inert: changing the field from its register default, in the mode that uses
  it, to another registered value changes the render of a fixture that can show
  it; a reference changes between two valid referents. A field the fixture
  cannot show gets a fixture that can.
- The register's playback columns regenerated from the probe, and Studio's
  presentation unchanged or updated to match.
- Any residual obligation in [NOW.md](NOW.md) that the slice reaches is
  discharged first (see [order](#order)).
- An ADR where the slice changes an accepted decision, before the code.
- The core Rust gate and one independent review, as `CLAUDE.md` requires for
  real-time and production-facing engine code.

## Register check

Audit of 2026-12-06. In the owned-patch probe's own fixtures each executable
field was set to its register minimum, maximum and every choice; the program
was compiled, 24 000 frames were rendered and compared bit for bit with the
unchanged render. Of 450 fields of the 60 executable types, 252 changed the
render, 24 refused every alternative, 33 had no alternative value in the
fixture (the Mod Matrix's slot sources and destinations, and the sampler map),
and 141 left the render unchanged. Each of the 141 was traced from the native
definition through the compiler into the kernel's arithmetic: 13 accept only
their neutral value, 10 are listed below, and 118 work but the fixture cannot
show them. The rows below were confirmed by reading the code and by an
independent review.

**The existing probe overstates.**
`registered_fields_reach_the_owned_patch_renderer_or_have_an_explicit_refusal`
checks that a value compiles and renders finite samples, not that it changes
anything, so the register's playback route reads as "played" for fields that
reach no arithmetic.

**Fields accepted but without effect on any accepted patch:**

| Field | Where it stops | Disposition to decide in stage 1 |
|---|---|---|
| Filter `envelope_amount` | Not lowered: it scales a direct cutoff CV cable, and the compiler refuses every filter control cable. The [native DSP frame](phase-10a-native-dsp-integration.md) accepts it as inert | Declared inert until stage 3 |
| Filter `cutoff_mod` | Accepted only at 0 (the register default) and 1 (the V1 import default), then not lowered, for the same reason | Declared inert until stage 3; both accepted values stay accepted |
| Shimmer reverb `decay`, `damping` | The delay network's internal feedback passes a high-pass with coefficient zero, whose output is exactly zero, so the network's own recirculation is absent and these two fields reach nothing. The outer shimmer feedback loop does recirculate, so the reverb has a tail. V1 has the same arithmetic | Declared inert until stage 10 builds the internal feedback network |
| Granular oscillator `freeze` | Carried into the settings and never read by the kernel; V1 also only stores it | Declared inert until stage 9 implements it |
| Granular oscillator `pan_spread` | Range-checked, then the drawn pan is discarded: the declared output is mono | Declared inert until stage 9 adds constant-power stereo `out_l`/`out_r` outputs and sets mono `out = (out_l + out_r) * 0.5` (-3.01 dB at center vs pre-stage-9 pan-discarding mono; maintainer decision 2026-12-08; extends `presentation/ports.rs` port contract) |
| Compressor `sidechain_enabled`, `sidechain_filter` | Lowered, but an insert chain wires only the main input, so the external detector never runs | Declared inert until stage 11 builds a sidechain route |
| Delay `sync_division` | Kept dormant because tempo sync refuses | Declared inert until stage 10 builds tempo sync |
| Mod Matrix `grid_size` | Presentation only, by the format's contract | Register classifies it as presentation, not a playback route |

**Fields that work but that the fixtures cannot show** (118): for example the
envelope's decay under a sustain of one, the delay's feedback and the BBD
delay's tone whose second echo falls after the render, the SID oscillator's
sequencer with a sequence length of zero, effects whose input ends before their
first grain or trigger, and fifteen unused Mod Matrix slots. Each needs a
fixture that can show it before stage 1 can close.

**Reported while tracing, to be confirmed by a test:** the pitch tracker's
confidence appears bounded near 0.15 by its normalization, so a sensitivity
above about 15 % would keep its gate closed for any input. V1 has the same
arithmetic.

## Order

Each stage is one or more slices on its own branch, accepted on its own. The
order follows what a patch meets first, after one stage that clears the
ground.

0. **`synth_core_v2`.** V2's own vocabulary crate, then the move of both V2
   crates onto it until neither reaches `synth_core`. Specified in the
   section "Stage 0: `synth_core_v2`" below. Its first two slices, the
   inventory and the crate, precede stage 2, so every kernel this plan writes
   uses `synth_core_v2` from the start; stage 1 does not wait for them.
1. **Register honesty.** Add the audio counterfactual to the probe with
   fixtures that can show every audio-affecting field, classify presentation,
   observation, reference and declared-inert fields, and declare every row of
   the table above inert with its stage, or classify it as presentation. Nothing else starts on a register that overstates.
2. **Oscillator.** Triangle, Square, Pulse with pulse width, DsfSaw; frequency,
   detune, octave and phase; FM amount and linear FM; cross modulation;
   anti-aliasing modes; unison with detune, spread and random phase.
3. **Filter.** Highpass, Bandpass, Notch, Peak and both shelves; the Fluid,
   Screamer, Acid and Karlsen models; key tracking, drive and morph; resonance
   above 0.99; the cutoff CV input with `envelope_amount` and `cutoff_mod`.
4. **Envelope.** Curves for attack, decay and release, and time scale. Needs an
   ADR that amends ADR-0042: its clause 1 makes straight segments the intended
   behaviour, and its revisit condition names a curve control. Exact segment
   frame counts stay; the maintainer's 2026-12-08 decision selects normalized
   power-curve progress shaping (`t^(1 + 4c)` for `c > 0`,
   `1 - (1 - t)^(1 + 4|c|)` for `c < 0`) and `time_scale` scaling the slot's
   resolved segment time (see [decisions](#decisions-this-plan-needs)).
5. **Amplifier and output.** Level other than one, which first discharges
   `P05-R001`: the maintainer's 2026-12-08 target policy is
   `Smoothing::Quantum`, subject to the Stage 5 A/B measurement and
   discontinuity falsifier (see [decisions](#decisions-this-plan-needs)). Then
   bipolar CV and output dither.
6. **LFO.** Tempo sync and sync division, retrigger, Sample and Hold, Smooth
   Random, rate zero.
7. **Glide** on every oscillator kind, then instrument glide.
8. **Modulation.** Every registered source and destination of the Mod Matrix,
   direct LFO cables, and hosted Scripts.
9. **Missing modules and unfinished module features.** Noise, MSEG, Wavetable
   oscillator, Mixer, Audio input; the granular oscillator's freeze, and
   constant-power stereo `out_l`/`out_r` outputs with mono
   `out = (out_l + out_r) * 0.5` for `pan_spread` (maintainer decision
   2026-12-08; deliberate -3.01 dB center shift on `out` vs pre-stage-9
   pan-discarding mono).
10. **Missing effects and modes.** Reverb, Chorus, EQ, Limiter and the shimmer
    reverb's internal feedback. Delay's Stereo and PingPong modes and tempo
    sync first discharge `P08-R002`: a law, an explicit graph representation
    and a same-input V1 oracle. Under ADR-0102 and falsifier 4 that oracle
    measures and records a difference; it is not the kernel's acceptance
    criterion. The sampler's PingPong direction (Loop mode already renders when
    the selected zone defines a loop region).
11. **Instrument settings.** Mono and legato allocation, every stealing strategy
    in every plan shape (including Oldest in grouped multi-instrument plans and
    under mixed voice ownership), unison, velocity-to-filter, sidechain, wider transposition.
    Oversampling first discharges `P08-R001`: a Sound Core rate-extension slice
    that implements and qualifies rate conversion, history and composed latency under
    [ADR-0106](decisions/ADR-0106-instrument-oversampling.md).

Observer modules (Oscilloscope, Signal monitor, Spectrum analyzer, Level meter)
are not in this plan: REV-P10A assigns observation runtime, subscriptions and
their consumers to 10E and Phase 11 under ADR-0027, and their settings are
classified in stage 1 as observation fields.

## Stage 11 execution laws

Mono and legato select the latest physically held key in each producer's own
voice grant. Unison plays the grant as a stack. Sustain, channel bend,
repeated keys and transport cuts follow the
[instrument allocation contract](specs/spec-sound-core-render-contract.md#instrument-note-allocation).
Oldest, Quietest and LowestPriority select the oldest eligible voice. SameNote
prefers the latest held occurrence of that key on the same target. A grouped
instrument can take only its own producer's lanes.

Transposition admits the resulting MIDI key across the full playable range.
Velocity sensitivity applies the approved four-octave cutoff curve described in
[ADR-0107](decisions/ADR-0107-instrument-velocity-filter.md).
A native channel sidechain reads the selected channel at its saved tap position
and feeds enabled insert-compressor detectors; an instantaneous feedback cycle
is refused. Instrument oversampling converts the sum before those taps and
inserts, as specified by [ADR-0106](decisions/ADR-0106-instrument-oversampling.md).

## Stage 10 execution laws

The native delay represents its routing mode in the stereo insert itself. Mono
feeds both lines the arithmetic mean of the inputs and the filtered returns.
Stereo feeds each line from its own input and return. PingPong swaps only the
two returns. A left-only impulse must stay left in Stereo and alternate sides
on successive echoes in PingPong. Free-running taps use their own times.
Synchronized taps use the same quarter-note duration times the authored beat
division, bounded to the delay line’s 1 ms to 2 s time range. Steps and
linear-period ramps use the plan position of each frame. An unanchored
frame uses the free-running times. A replacement tempo map must agree with the
replacement render plan, and projected note admission checks the same map.
A changed delay clock requires a fresh render plan and a cold replacement. The owned-patch oracle sends the same signal through the native and
V1 inserts and reports their difference. An impulse independently checks the
echo side and frame. At 44,100 Hz the left-panned 8,192-frame comparison
measured zero peak absolute difference for both synchronized modes at 120 BPM.
Regression coverage compares both input sides and unequal free-running taps
with a maximum absolute error of 0.00001.
These criteria discharge the delay portion of P08-R002.

The shimmer feedback network removes DC with a 20 Hz high-pass. A tail must
respond to both decay and damping after the first network traversal. The
pitch-shift return takes half the gain left over from internal diffusion.
At maximum decay, the energy in the eighth second after an impulse must be
below one ten-thousandth of the energy in the first second. Chorus
uses independently phased modulated delay taps. Reverb uses a damped feedback
network following its pre-delay. EQ uses two shelves and a peaking mid band.
Limiter uses linked stereo gain and aligns both branches to its declared
look-ahead latency. No effect allocates in the audio callback.

## Stage 0: `synth_core_v2`

### Why a new crate rather than a cleaned `synth_core`

`synth_core` has about 27,000 lines, and much of it is V1's: the module
parameter catalogue (`params/`, of which `kind_impls.rs` alone is 3,647 lines),
V1's module traits (`ModuleParam`, `PolyModule`, `AudioEffect` and others, in
the 2,626 lines of `module_traits.rs`) and V1's script runtime. The master plan
already meant to move the catalogue out of it after V1's removal. While V2
depends on it, V1 cannot change it freely and V2 inherits its habits, several
of which break this repository's own newtype rules. Measured on 2026-12-07:

- `NormalizedValue::new` and `BipolarValue::new` clamp silently, and both
  deserialize through the same clamp (`serde(from = "f32")`), so a stored
  `5.0` reads as `1.0`. `NormalizedValue::new` appears on 162 lines of V2's
  source.
- `Hertz::new` accepts any `f32`, NaN and both infinities included, and its
  `serde(transparent)` deserialization does too.
- `SampleRate::new` replaces any value that is not above zero, NaN included,
  with `1.0`, and accepts infinity. Its deserialization goes through an
  unchecked `From<f32>` and accepts every value.
- Pitch helpers convert a MIDI note to hertz in twelve-tone equal temperament
  directly (`MidiNote::to_frequency`, `Hertz::from_midi`), which ADR-0025
  permits only when the selected tuning is twelve-tone equal temperament.
- Units carry DSP: `Hertz::apply_cv`, `apply_fm`, `to_tan_coeff`,
  `to_exp_coeff` and `Milliseconds::to_exp_coeff` are kernel arithmetic that
  ADR-0040 places in V2's kernels.
- The crate depends on `serde`, `schemars`, `strum`, `ringbuf` and `libm`,
  where `synth_engine_v2`'s own allowlist admits only `thiserror` beside the
  V1 and script crates.

V2 already has a better shape in its own code, and `synth_core_v2` generalizes
it. `synth_engine_v2`'s `quantities.rs` follows `HOST-INV-018`: private fields,
fallible constructors, a `thiserror` error naming the type and value, separate
constructors for capacity and measured amounts. `synth_project_v2`'s format
types in `values.rs`, `sampling.rs`, `transport.rs` and `native/values.rs`
refuse non-finite and out-of-range input and deserialize through the same
check. Most read the JSON number's text before narrowing it (the `values.rs`
scalars, `UnitValue`, `SampleVelocity`, `TempoBpm` and the `native/values.rs`
effect values); `ZoneGain` and `ZoneFineTune` decode through `synth_core`'s
plain `f32` deserialization and check afterwards. A move keeps the JSON each
type accepts exactly as it is: making `ZoneGain` or `ZoneFineTune` strict is
a format change of its own, not part of stage 0. Each type states its zero
law: `UnitValue` and `LinearGain` store `-0.0` as `0.0`, while
`ZoneGain`, `AuthoredCents` and `ScaleCents` keep the sign as part of the
native contract.

What V2 lacks is one place for the units underneath. `synth_engine_v2` has its
own `SampleRate`, `Seconds` and `Cents` beside `synth_core`'s and converts
between them, and the format types wrap `synth_core` units
(`UnitValue(NormalizedValue)`, `ZoneGain(Gain)`, `ZoneFineTune(Cents)`).

### Two layers

`synth_core_v2` is the **unit layer**: what a value is and what keeps it
valid as that unit. Domains that belong to one contract stay with that
contract's owner, one layer up:

- the engine's quantities and settings, such as `CutoffFrequency` (above zero)
  or `Cents` bounded to ±12,000 for rendering, stay in `synth_engine_v2`;
- the native format's types, such as `ShiftFrequency` (−1,000 to 1,000 Hz,
  because a frequency shift is signed), `LinearGain` and the signed
  `ZoneGain`, stay in `synth_project_v2`, together with everything about how a
  value is written: the strict JSON decimal law, the zero law and the
  persisted spelling.

So `synth_core_v2` has **no serialization**. The format types already own it,
and they wrap `synth_core_v2` units instead of `synth_core`'s. Where a
persisted struct holds a `synth_core` unit directly today, the move slice
gives that field the format's law, through a format type or field-level
functions, and the round-trip check proves the bytes unchanged. The engine,
which serializes nothing, gains no `serde`.

"One type per concept" means one type per unit, domain and owning contract.
Two engine types for one rendering domain are a duplicate. A unit type in
`synth_core_v2` and a format type that bounds and spells it are not.

### What `synth_core_v2` holds, and what it does not

It holds the units and identities both V2 crates need, because
`synth_project_v2` has no normal dependency on `synth_engine_v2`: frequency,
time, gain, decibels, cents, semitones, ratio, unit and bipolar values, sample
rate, tempo, MIDI note, channel, velocity and controller number, and the shared
sample count. A type only one crate uses stays in that crate (`Phase`, used
only by `synth_engine_v2`, stays in `synth_engine_v2`'s scanned DSP modules).

It does not hold:

- **DSP.** One-pole smoothing, filter and allpass state, noise and random
  generators, buffer indexing, phase advance and waveform shapes, easing, and
  the unit methods listed above are engine-internal DSP kernels and helpers.
  Under ADR-0040 they live in `synth_engine_v2`'s scanned `REGION` modules
  (`dsp`, `dsp_math`, `hash`, `voice`, and `node::kernels` — keeping
  exponential math outside `node::kernels` so `SOUND-INV-023`'s scan stays
  intact), each written from its own contract with its own tests.
- **Catalogue choices.** Waveforms, filter modes, grain windows, SID settings
  and the other per-module choices belong to the catalogue. Under ADR-0104:
  the native format owns each choice's persisted spelling in
  `synth_project_v2`, the engine owns the variants a kernel executes in
  `synth_engine_v2`, and the owned-patch compiler maps one to the other, so a
  format version and an engine plan change under their own contracts.
- **Tuning.** ADR-0025 gives tuning its owners. `synth_project_v2`'s `tuning`
  module owns tuning definitions and built-in presets, in place of
  `synth_core::tuning::TuningPreset`. `synth_engine_v2`'s `tuning` module owns
  the prepared 128-note table, written for V2 in place of
  `synth_core::tuning::TuningTable`. No unit converts a note to a frequency
  without a tuning.
- **V1 vocabulary.** `ModuleType`, `ModuleParam`, the `params` enums, V1's
  `InstrumentId` and `SampleId` exist for V1 import and move with it into
  `synth_v1_import`.
- **Scripts.** Under ADR-0104, `synth_script_v2` replaces `synth_script` and
  `synth_core::script` while keeping YAMS source text unchanged; the stage's
  scripts slice carries it out.

### Standards every type meets

1. **Checked construction.** Construction from a raw value is `TryFrom` or a
   `Result`-returning constructor. Non-finite values and values outside the
   unit's domain are refused with a `thiserror` error that names the type and
   the value. Saturation exists only where it is the documented domain
   behaviour, under a constructor whose name says so, never as `new`.
2. **No unchecked constructor outside the crate.** No public `new_unchecked`
   and no invariant held only by `debug_assert!`. A constructor that skips the
   check is private, or `pub(crate)` where the value comes from already
   checked values.
3. **The value given is the value kept.** A `synth_core_v2` type stores
   exactly the value it was built from, the sign of zero included. The zero
   law is the format's: a format type canonicalizes or keeps the sign as it
   does today, and a move never changes one. Each type documents its equality;
   where it needs ordering it uses `total_cmp`, and no float is an identity or
   a map key.
4. **Width and precision from the contract.** Each type's representation
   follows the V2 contract that uses it, such as ADR-0032's sample time, not
   V1's habit of `f32` everywhere. A persisted value keeps its stored width.
5. **Only meaningful arithmetic.** A type implements the operations its unit
   has. Unit conversions are named functions with their law in the
   documentation, such as milliseconds to seconds. Conversions that need
   context, such as a note to a frequency, take that context.
6. **The repository's rules.** Private fields, `#[must_use]`, `Self` in impls,
   no `unwrap`, `expect` or `unsafe`, documentation stating each type's unit
   and domain.
7. **A small closure.** The only normal dependency is `thiserror`; any other
   needs a recorded reason. The crate stays inside the EVD-0016 simulator's
   system-library-free closure.

### Slices

1. **Inventory.** Recorded in
   [inventories/synth-core-v2-migration.md](inventories/synth-core-v2-migration.md):
   a table of every `synth_core` item the two V2 crates, their
   two standalone consumer fixtures, and `experiments/pertylizer-studio` name,
   each with its destination:
   `synth_core_v2`, an engine or format type, a kernel, the catalogue, tuning,
   `synth_v1_import`, or `synth_script_v2`. It names the V2 type each
   `synth_core_v2` type replaces, every persisted field that holds a
   `synth_core` unit directly, and every place where a V2 call depends on a
   silent clamp or replacement. It is accepted before the crate is written.
2. **The crate.** `synth_core_v2` with the inventory's types and the tests the
   standards require. `crate_boundary`'s allowlist admits it, with its
   comment citing ADR-0104 instead of the Phase 1 work list (removing the
   already-unused `synth_dsp` and `synth_modules` allowlist entries at the same
   time), and crate documentation records `synth_core_v2`'s unit domain rules.
3. **Moves.** One slice per area: engine quantities and node settings,
   kernels' helpers, tuning, project and format types, `experiments/pertylizer-studio`'s
   direct `synth_core` usage, then V1 import's move into `synth_v1_import`.
   Each slice compiles, passes the gates and leaves no `synth_core` use in the
   area it covers (except `synth_v1_import` and `synth_project_v2`'s named
   dev-only V1 comparison-oracle modules). Each in-memory call that relied on a
   silent clamp now either refuses or saturates by a documented choice, and the
   slice lists which; any persisted native field that previously deserialized
   directly through `synth_core` keeps its exact accepted and rejected JSON
   domain (verified with boundary and out-of-range deserialization tests) unless
   a separate approved format change says otherwise.
4. **Scripts.** `synth_script_v2` (unchanged YAMS source text, compiler plus
   runtime on `synth_core_v2`), after which neither V2 crate nor Studio depends
   directly on `synth_script` or `synth_core::script`.
5. **The boundary.** `synth_engine_v2` drops `synth_core` and `synth_script`
   completely (zero normal, build, or dev V1 dependencies); `synth_project_v2`
   drops `synth_core` and `synth_script` from `[dependencies]` and pins its
   dev-only V1 comparison oracles (`synth_engine`, `synth_modules`,
   `synth_sequencer`, and oracle-driving `synth_core`) to their named test
   modules. `crate_boundary` refuses all twelve V1/non-V2 workspace crates
   (`synth_core`, `synth_config`, `synth_dsp`, `synth_sequencer`,
   `synth_modules`, `synth_script`, `synth_sampler`, `synth_engine`,
   `synth_mcp`, `synth_osc`, `synth_osc_protocol`, `pertylizer`) in the normal
   and build dependency closure of `synth_core_v2`, `synth_script_v2`,
   `synth_engine_v2`, and `synth_project_v2`. `sample_map_editor_probe` and
   `serialization_probe` both drop `synth_core` (with `serialization_probe`'s
   V1 checks moved to `synth_v1_import`), Studio's manifest drops direct
   `synth_core` and `synth_script` entries (reaching V1 only through
   `synth_v1_import`), and `crate_boundary`'s checks of both fixtures'
   manifests change to match.

### Stage 0 is wrong if

- after the boundary slice, `cargo tree -e normal,build` for `synth_core_v2`,
  `synth_script_v2`, `synth_engine_v2`, or `synth_project_v2` shows any of the
  twelve V1/non-V2 workspace crates (`synth_core`, `synth_config`, `synth_dsp`,
  `synth_sequencer`, `synth_modules`, `synth_script`, `synth_sampler`,
  `synth_engine`, `synth_mcp`, `synth_osc`, `synth_osc_protocol`, `pertylizer`),
  or `synth_engine_v2` retains any V1 dev-dependency, or a non-oracle file in
  `synth_project_v2` names a V1 crate;
- a `synth_core_v2` type accepts a non-finite value or a value outside its
  unit's domain through any constructor, or two V2 types share a unit, a
  domain and an owning contract;
- a native file that the current tests save, signed zeros included, does not
  read back to the same values and re-save byte for byte, or a persisted native
  field that previously deserialized through `synth_core` silently changes
  which JSON inputs (including boundary and out-of-range values) it accepts or
  rejects;
- an accepted fixture renders differently after a move slice and the
  difference is not listed in that slice as a changed clamp or a corrected
  defect.

## Decisions this plan needs

- **Decided 2026-12-07:** plan acceptance and
  [ADR-0104](decisions/ADR-0104-v2-catalogue-and-crate-independence.md)
  (full V2 rewrite, V1 crate independence, `SOUND-INV-013` amendment,
  serialization-free `synth_core_v2`, per-contract catalogue choices, isolated
  `synth_v1_import`, `synth_script_v2` keeping YAMS source text, and test-only
  V1 comparison oracles).
- **Decided by the maintainer 2026-12-08 (Stage 4 — Envelope curves and
  `time_scale`):** keep exact frame-counted segment lengths and shape
  normalized segment progress `t in [0, 1]` by `t^(1 + 4c)` for `c > 0` (convex
  progress: slow start, fast finish on both rising and falling segments —
  convex rise on attack, concave fall on decay/release),
  `1 - (1 - t)^(1 + 4|c|)` for `c < 0` (concave progress: fast start, slow
  finish — concave rise on attack, convex exponential-like fall on
  decay/release), and linear at `c = 0.0`. This power law (factor 4 on
  normalized progress `t`) is a deliberate difference from V1's envelope curve
  helper `apply_curve_shaping` (`synth_modules/src/math.rs`, factor 3 on a
  one-pole coefficient, opposite sign-comment convention), and matches V1's
  MSEG helper `interpolate_with_curve` in the same file. `time_scale` scales
  the slot's resolved segment time (after base, controller, override,
  expression, and modulation layers). Codified in
  [ADR-0105](decisions/ADR-0105-envelope-curves-and-time-scale.md), amending
  [ADR-0042](decisions/ADR-0042-envelope-segment-shape.md) (`time_scale` is
  authored on the node, `frames_in_scaled` refuses preparation overflow,
  `frames_of_scaled` saturates runtime overflow, in-flight segments latch their
  curve across live migration, and `synth_v1_import` reports non-zero V1 curves
  via `EnvelopePlaybackDifference::CurveShaping` / `v1_envelope_curve_shaping`).
- **Target policy chosen by the maintainer 2026-12-08 and verified in Stage 5
  (Amplifier `level` smoothing / `P05-R001` — closed):** target
  `Smoothing::Quantum` (`64` frames), subject to the Stage 5 A/B measurement
  required by `P05-R001`. Under falsifier 4, V1's block-size-dependent
  per-block ramp is an informative oracle that records the difference rather
  than an acceptance criterion.
  **Pre-declared falsifier (fixed ahead of Stage 5 measurement):** render
  `1024` samples at 44.1 kHz of carrier `sin(2 * pi * 1000 * n / 44100)`
  (phase 0 at `n = 0`) with an amplifier `level` step from `0.0` to `1.0`
  issued at sample `n = 256` (a quantum boundary, `4 * 64`), repeated across
  host block sizes `37` (quantum-misaligned, matching `SOUND-INV-018`), `64`,
  `256`, and `512` frames. `Smoothing::Quantum` is rejected (and Stage 5 must
  revise the policy before closing `P05-R001`) if any of these holds: (a) in a
  1024-sample Hann-windowed DFT over `n = 0..1024`, the summed squared-magnitude
  energy of all bins with frequency `> 4000 Hz` divided by the summed
  squared-magnitude energy of bins in `1000 ± 300 Hz` exceeds `-50 dB` (the
  same formula yields `-31.4 dB` for an unsmoothed step and `-60.6 dB` for a
  64-frame linear ramp), (b) maximum sample-to-sample delta across
  `n = 255..325` exceeds `1.5x` the steady-state carrier peak delta
  `2 * pi * 1000 / 44100`, or (c) the rendered samples differ across host
  block sizes `37`, `64`, `256`, and `512`.
  **Stage 5 measured A/B result (closing `P05-R001`):**
  `tests/output_stages.rs::p05_r001_voice_amplifier_level_quantum_smoothing_passes_predeclared_falsifier`
  and the same-node in-crate A/B control
  `parameter_slot::p05_r001_same_voice_amplifier_node_ab_measurement`
  (`smooth_over(slot, 0)` vs declared `Smoothing::Quantum` on identical
  `VoiceAmplifier`) measure `Smoothing::None` failing at `-31.43 dB` and
  `6.604x`, and `Smoothing::Quantum` passing at `-60.59 dB`, `0.866x`, and
  bit-for-bit equality across `37`, `64`, `256`, and `512`-frame host blocks.
- **Stage 5 `stereo_output.dither` contract (verified in Stage 5):**
  `VoiceOutput.dither` applies per-voice deterministic 24-bit first-order
  error-feedback noise-shaped quantization (`H(z) = 1 - z^-1`, computed in
  `f64`, without additive RNG noise), matching V1 `StereoOutput`'s algorithm
  and per-voice topology; downstream velocity scaling, balance, voice sum, and
  inserts remain float32. Per-channel error state (`VoiceOutputState`) resets on
  mute, non-finite input, or `ControlIndex::RESET`. **Falsifier
  (`tests/output_stages.rs::voice_output_24bit_noise_shaped_dither_quantizes_shapes_noise_and_resets`):**
  on a `1e-4` 997 Hz sine at 44.1 kHz, every output sample must land on the
  `2^-23` grid, high-frequency error energy (`12–20 kHz`) must exceed
  low-frequency error energy (`0.2–2 kHz`) by `> 12 dB`, samples must be
  bit-identical across `37`, `64`, `256`, and `512`-frame host blocks, and
  mute/non-finite/`ControlIndex::RESET` must clear error state without latching.
- **Decided by the maintainer 2026-12-09 and verified in Stage 6 (LFO):**
  `IrNodeKind::Lfo` adds typed `tempo_sync: Option<LfoTempoSync>` (`Bpm` +
  `BeatDivision`, private fields) and `seed: Option<LfoSeed>`. `SampleAndHold`
  and `SmoothRandom` compile when `seed` is `Some(...)` (derived from stable
  node identity in native V2 via `LfoSeed::from_identity` and decorrelated per
  voice instance; `seed: None` still fails closed at validation with
  `SeedlessRandomWaveform` per `P06-R001`). **Maintainer-approved native V2
  semantic differences from V1:** (1) `lfo.retrigger` governs voice assignment
  restart (`false` = free-running, `true` = restart on each voice note
  assignment, plus external gate port once Stage 8 adds direct LFO cables) —
  an explicit unversioned semantic break for native V2 relative to V1's
  gate-port-only switch and legacy V1 lowering in `pertylizer` (which retains
  `restart_on_assignment = scope.is_voice()`), (2) `SmoothRandom` uses
  C1-continuous sample-rate-invariant cosine interpolation in both forward and
  reverse phase motion rather than V1's sample-rate-dependent iterative blend,
  and (3) `rate = 0` holds stationary at `phase_offset` rather than V1's
  `0.01 Hz` floor clamp. Under `tempo_sync` (constant transport tempo;
  tempo-changing transport refused), deterministic shapes lock phase strictly
  to the active transport `QuantumTimeline` at `(tempo / 60) / division` Hz
  when `retrigger` is off (advancing smoothly when transitioning to held),
  while random shapes stay history-based per ADR-0008 clause 4 (seeks/loops
  draw fresh values on cycle-floor change and held-to-playing resume re-anchors
  `last_sync_cycle`). When `retrigger` is on, voice assignment restarts at
  `phase = 0` and advances at the synced rate. Direct LFO cables remain
  Stage 8.
- **Stage 7 pitch glide contract (verified in Stage 7):**
  `voice/glide.rs` provides a per-sample log2-frequency one-pole portamento
  primitive (`PreparedPitchGlide` with `decay = exp(-1 / (tau * fs))` prepared
  off-thread in `node.rs`, and `PitchGlideState` per voice instance storing
  `remaining_log2` decaying toward `0.0` so long glides up to and beyond 2 s
  never stall on `f64` ULP rounding). **Precedence:** on all 7 then-executable
  oscillator kinds (`Oscillator`, `SubOscillator`, `AdditiveOsc`, `FractalOsc`,
  `GranularOsc`, `MathOscillator`, `SidOscillator`), a positive per-oscillator
  `glide_time > 0.0` overrides the scope's instrument glide; `glide_time == 0.0`
  inherits `ScopeTuning::glide` (lowered from
  `perf.glide_override.unwrap_or(data.default_glide)` via
  `GraphIrBuilder::tuning_with_glide`). All 8 other pitched voice generators
  (`PadSynth`, `AmFormant`, `VocalTract`, `Fof`, `VoiceSynth`, `RingMod`,
  `Sampler`, `NoteSampler`) inherit `ScopeTuning::glide`. **Lifecycle & fast
  path:** the first positive pitched note after construction or
  `ControlIndex::RESET` snaps immediately to target pitch; subsequent positive
  pitch updates on the same voice glide smoothly on every sample (including
  while idle) and settle cleanly to exact target pitch (`|remaining_log2| <
  1e-11`); a non-positive pitch (`<= 0 Hz`) lies outside the log-frequency
  domain, clears `initialized`, and passes through unchanged. When effective
  glide is `0.0` (`PreparedPitchGlide::SNAP`), kernels take a
  zero-transcendental bit-identical fast path. **Deliberate improvement over
  V1:** V1 updates glide once per host callback block (block-size-dependent);
  V2 advances per sample inside the 64-frame quantum for exact bit-for-bit
  partition invariance (`SOUND-INV-001`) across `37`, `64`, `256`, and
  `512`-frame host blocks on all 15 Stage 7 pitched generators. Legacy V1-parity
  lowering (`pertylizer/src/lowering/`) therefore continues to refuse non-zero
  `glide_time` on all oscillator kinds and `global.glide_time`.
  `wavetable_oscillator /glide_time` unlocks with the node kind in Stage 9.
- **Decided by the maintainer 2026-12-09 and verified in Stage 8 (Modulation,
  direct LFO cables, and hosted + standalone Scripts):**
  1. **1Q delayed modulation (`ModulationTiming::PreviousQuantum`):** main-walk
     and cyclic Mod Matrix signal sources (`Envelope`, `AuxEnvelope`,
     `KineticModulator`, `EnvelopeFollower`, `BeatDetector`, `PitchTracker`,
     `Euclidean`, `RandomGates`, `TuringMachine`, cabled LFOs, and main-walk
     Scripts) capture frame 63 via `PlanOp::CaptureModulation` at the end of
     quantum `q - 1` and compose in quantum `q`'s pre-pass (zeroed per voice on
     steal `EventPayload::Reset`), while cable-free `Lfo`, `Controller`,
     `NoteSource`, `DriftGenerator`, pre-pass `Script`, and `Parameter` layer
     sources keep `0Q` `ModulationTiming::CurrentQuantum`.
  2. **Destination laws and depth scales (at `amount = +/-1.0`):**
     `VoiceAmplifier.level` keeps `DecibelAdditive` (`+/-24 dB`) and `Lfo.rate`
     keeps `SemitoneAdditive` (`+/-48 st`, preserving ADR-0007 / SOUND-INV-023);
     `Oscillator.level` adds `ParameterUnit::LinearGain` under
     `PhysicalLinearAdditive` (`+/-1.0` linear gain, signed, modulating cleanly
     from `0.0` and into phase inversion); `VoiceAmplifier.pan` adds
     `VOICE_AMPLIFIER_PAN` under `BipolarAdditive` (`+/-1.0`); `Filter.cutoff`
     (`+/-48 st`), `Filter.resonance` (`+/-1.0`), `Oscillator.{pitch,detune,
     frequency}` (`+/-1, +/-1, +/-12 st`), `Lfo.depth` (`+/-1.0`), `Envelope.*`,
     `Sampler.*`, and `Script` knobs (`ParameterSelector::Script`) all modulate
     via the Mod Matrix.
  3. **Hosted and standalone Scripts, multi-envelope voices, and fan-in:**
     hosted `ModMatrixSlot::script` (`ControlScriptNode`) replaces
     `source * amount` at unity scale (`1.0`, ignoring `slot.amount`), and
     standalone `NodeDefinition::Script` (`Control`, `AudioMono`, `AudioStereo`)
     lowers via canonical `ScriptIdentity` + `ScriptBinding` (refusing missing
     `seed` and `NormalizedDescriptor` parameter reads). For multi-envelope
     voices, the lowest-`NodeId` active `Envelope` wired to an active
     `Amplifier.cv` (or lowest-`NodeId` fallback) owns voice lifetime while
     secondary envelopes lower to `IrNodeKind::AuxEnvelope` (driven by
     `NoteMagnitude::Trigger` and `Velocity` without registering a second
     `NoteTarget`), and multi-cable patch inputs (including Script inputs) lower
     through stateless `IrNodeKind::MonoSum` and `IrNodeKind::ControlSum`. `Lfo` adds `retrigger` (`PortId(0)`) and
     `rate_cv` (`PortId(1)`) inputs, and `KineticModulator` exposes `vel`
     (`PortId(1)`) and `acc` (`PortId(2)`). Built-in preset coverage rose from
     1 to 11/68 (`Spacey Bass`, `Acid Bass`, `Auto-Wah Bass`, `Waveshaper Lead`,
     `Screamer Lead`, `Unison Sync Lead`, `Velocity Pad`, `Kinetic Pluck`,
     `Euclidean Texture`, `Granular Storm` unlocked; `Kinetic Pad` moved to
     `mixer`) and built-in template coverage rose from 5 to 8/12 (`Basic Synth
     Voice`, `Dual Envelope`, `Subtractive 101` unlocked).
- **Decided by the maintainer 2026-12-08 (Stage 9 — Granular oscillator
  `pan_spread`):** add constant-power stereo `out_l` and `out_r` outputs and
  set mono `out = (out_l + out_r) * 0.5` (matching `SOUND-INV-037`'s stereo
  and arithmetic-mean mono law). **Deliberate difference from pre-Stage-9 V2
  and V1:** because constant-power pan has gain `sqrt(0.5)` (`-3.01 dB`) per
  channel at center (`pan_spread = 0.0`) and `0.5` at hard pan, existing
  patches wired to `out` drop `3.01 dB` at center relative to the prior
  pan-discarding mono output, and `pan_spread` also introduces up to `3.01 dB`
  of per-grain gain variation on `out` (not pan-invariant). This is documented
  as an explicit unversioned change to rendered mono output level for saved
  `granular_osc` patches while keeping all document schema fields unchanged
  as specified by the 2026-12-08 decision above. The implementation uses
  the specified arithmetic mean, including its center attenuation. The `pan_spread` audio counterfactual exercises a stereo fixture wired
  to `out_l` and `out_r` to verify genuine stereo separation (`out_l != out_r`)
  rather than only mono-sum gain droop. `PortKey` validates port names
  syntactically on load, while adding `out_l`/`out_r` extends `granular_osc`'s
  declared port contract in `presentation/ports.rs` and the engine node
  (pre-Stage-9 builds refuse cables naming `out_l`/`out_r` at compilation);
  Stage 9 adds output ports 1 and 2 as mono audio channels named
  `out_l` and `out_r`. Port 0 remains `out` and uses the arithmetic
  mean without compensation, retaining the approved center shift. Freeze
  holds the launch playhead while active grains continue reading their source.
  Stage 9 also adds seven deterministic noise colours, six native interpolated
  wavetable banks with pitch glide, eight signed mixer channels, and a
  sixteen-slot MSEG with gate, trigger, sustain, loop and release. Audio input
  consumes the host block at the renderer's quantum alignment, folds stereo to
  its arithmetic mean and supplies silence when the host omits input. The
  owned-patch probe covers 524 fields on 65 executable types. Five more
  presets and the Dual Oscillator Voice template compile on the standalone host.
  The wavetable adds an eighth oscillator to the glide and partition checks.
  The audio `Mixer` sums up to eight audio ports and optionally soft-limits the
  sum with `tanh`; when every active incoming cable to a `Mixer` comes from
  control-domain sources (including upstream control mixers, promoted by a
  monotone fixed-point pass that never promotes cycles), lowering selects
  `ControlMixer` (eight control inputs, one control output, sharing the mixer
  kernel and optional `tanh` limiter), unlocking Hybrid Resonator while still
  refusing mixed audio+control inputs and control-mixer graph outputs. Stereo
  `in_l`/`in_r` inputs on `VoiceAmplifier` unlock Stereo Unison Pad, Choir, and
  FOF Choir (bringing built-in preset compilation to 68/68).
- For each kind whose V1 behaviour is not a sound design target, whether V2
  follows V1's audible result or records a difference, as ADR-0042 did.

## Out of scope

Native-format application integration (stopped by the maintainer under Phase
10D), shipping playback of V2 projects, observation runtime (10E and Phase 11),
project returns, sends and automation (owned with the first compiler or
application consumer under REV-P10A), and any change to the persisted format. A
slice that finds it needs a format change stops and asks.
