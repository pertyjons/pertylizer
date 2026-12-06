# Native catalogue completion — draft

Status: **draft for the maintainer's review, 2026-12-06.** Nothing here binds
until it is accepted, and its first deliverable is an ADR (below). It changes no
shipping dependency, persisted format or host limit, and it does not lift the
Phase 10D stop on native-format application integration.

Phase 10A is complete under [REV-P10A](reviews/phase-10a-exit-review.md). That
review assigns "otherwise unqualified native execution" to the first compiler or
application consumer in 10B or later, and [ADR-0040](decisions/ADR-0040-v2-owns-its-dsp.md)
leaves open "how V2 acquires the rest of the catalog: adapter, port, or
rewrite". This plan answers that open follow-up with the maintainer's decision
and orders the work. It extends the development path of the
[owned patch integration](phase-10a-owned-patch-integration.md) and
[native DSP integration](phase-10a-native-dsp-integration.md) frames; it does
not reopen Phase 10A.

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
- **14 types execute a subset**: the register's probe finds 44 fields refusing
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

## Decision this plan records, to be made an ADR

On 2026-12-06 the maintainer decided that **every module is written in V2 and
nothing is reused from V1.** This answers ADR-0040's open follow-up with
"rewrite" for the whole catalogue. It is a durable decision binding several
phases, so `PROCESS.md` requires an ADR: the first deliverable of this plan is
**ADR-0104**, which records it. Until that ADR is accepted, this plan's stages
do not start.

What the ADR must settle, because ADR-0040 clause 1 already permits more than
"nothing from V1":

- **Proposed reading:** no V1 kernel, from `synth_modules` or `synth_dsp`, is
  reachable from V2's render loop, and V2 does not extract one into a shared
  crate. V1's code may be read as a description of a module, never linked.
- **To decide:** whether V2 keeps ADR-0040 clause 1's allowance to use
  `synth_dsp` for a value, a table or a non-kernel mathematical primitive, and
  whether the shared `synth_core` types and helpers V2 already uses (for example
  its one-pole filter state and easing functions) count as V1. The draft's
  proposal is that `synth_core` is shared domain vocabulary, not V1, and stays
  usable; `synth_dsp` and `synth_modules` become unreachable from V2's render
  loop. The compiler's use of `synth_modules` modulation-depth constants is a
  lowering input, not a kernel, and the ADR says whether it may stay.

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
5. a V2 kernel reaches code the accepted ADR-0104 excludes.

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
| Granular oscillator `pan_spread` | Range-checked, then the drawn pan is discarded: the declared output is mono | Declared inert until stage 9 gives the module a stereo output, which changes its port contract and needs the maintainer's decision. If the maintainer decides instead that the module stays mono, that decision is recorded and the field moves to the not-audio-affecting class; it stays in the format either way |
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
order follows what a patch meets first.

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
   behaviour, and its revisit condition names a curve control. The curve law is
   the maintainer's choice; exact segment frame counts stay.
5. **Amplifier and output.** Level other than one, which first discharges
   `P05-R001`: its smoothing policy is decided against V1's per-block ramp with
   an A/B measurement. Then bipolar CV and output dither.
6. **LFO.** Tempo sync and sync division, retrigger, Sample and Hold, Smooth
   Random, rate zero.
7. **Glide** on every oscillator kind, then instrument glide.
8. **Modulation.** Every registered source and destination of the Mod Matrix,
   direct LFO cables, and hosted Scripts.
9. **Missing modules and unfinished module features.** Noise, MSEG, Wavetable
   oscillator, Mixer, Audio input; the granular oscillator's freeze, and its
   pan spread as decided.
10. **Missing effects and modes.** Reverb, Chorus, EQ, Limiter and the shimmer
    reverb's internal feedback. Delay's Stereo and PingPong modes and tempo
    sync first discharge `P08-R002`: a law, an explicit graph representation
    and a same-input V1 oracle. Under ADR-0102 and falsifier 4 that oracle
    measures and records a difference; it is not the kernel's acceptance
    criterion. The sampler's PingPong direction and Loop mode.
11. **Instrument settings.** Mono and legato allocation, every stealing strategy
    in every plan shape (including Oldest in grouped multi-instrument plans and
    under mixed voice ownership), unison, velocity-to-filter, sidechain, wider transposition.
    Oversampling first discharges `P08-R001`: a Sound Core rate-extension slice
    that defines and qualifies rate conversion, history and composed latency.

Observer modules (Oscilloscope, Signal monitor, Spectrum analyzer, Level meter)
are not in this plan: REV-P10A assigns observation runtime, subscriptions and
their consumers to 10E and Phase 11 under ADR-0027, and their settings are
classified in stage 1 as observation fields.

## Decisions this plan needs

- Acceptance of this plan, and **ADR-0104** with the reading of "nothing from
  V1" above.
- Stage 4: the envelope curve law, and whether time scale also scales modulated
  times.
- Stage 5: the amplifier level's smoothing, under `P05-R001`.
- Granular oscillator `pan_spread`: a stereo output, or a recorded decision
  that the module stays mono and the field has no effect.
- For each kind whose V1 behaviour is not a sound design target, whether V2
  follows V1's audible result or records a difference, as ADR-0042 did.

## Out of scope

Native-format application integration (stopped by the maintainer under Phase
10D), shipping playback of V2 projects, observation runtime (10E and Phase 11),
project returns, sends and automation (owned with the first compiler or
application consumer under REV-P10A), and any change to the persisted format. A
slice that finds it needs a format change stops and asks.
