# V2 module readiness and comparison project selection

Status: Source audit reviewed on 2026-11-12; targeted verification passed.
No product playback or GUI qualification is implied.

## Scope and acceptance

This is step 1 of the maintainer's old/new application comparison preparation.
It does not activate Phase 11, add a pert-ui dependency, change migration policy,
or qualify production playback. The old and new applications will use separate
project copies; no live bidirectional model synchronization is proposed.

The falsifier is a missing current ModuleType, a catalogue/model entry described
as audible support without an actual route, or a selected project's omission
being described as faithful conversion. A project name alone is not evidence.
Blocking review findings are false support claims, missing module coverage or
unsupported comparison expectations. Optional UI detail does not block this audit.

The [source snapshot and project census](module-readiness-snapshot.json) records
hashes of inspected files and all 28 corpus inputs. HEAD alone cannot identify
this dirty worktree. This is a dated inventory; regenerate/review affected rows
when module, catalogue, compiler-host or corpus inputs change.

## What the counts mean

The current V1 ModuleType enum and parameter inventory both contain 75 types.
The converter catalogue contains all 75 source types, including four
observation types. The native NodeDefinition has 74 variants because Script and AudioScript use one
Script definition with distinct domains. These numbers describe coverage, not
completion percentages. Effects are included as modules; instrument inserts,
master and return chains additionally need their own route qualification.

Best-effort whole-project conversion can succeed with reported omissions. A
valid converted document is not proof that all source modules survived. The
current graph/effect converter explicitly records UnsupportedKind for missing
catalogue entries. This current behavior must not be confused with historical
strict-conversion wording in the parameter-field inventory. No policy changes
are made here; strict standalone import remains a separate contract.

## Status vocabulary

- **Model/save: yes** means a validated native representation exists. It does
  not assert every source value is losslessly representable or every field has
  a finished editor. Native factories/operations and specialized Script,
  Sampler and Matrix operations supply application-side authoring mechanisms.
- **B**: bounded canonical-to-Core execution mapping exists in the inspected
  development host under tests/support, with field/topology refusals.
- **K**: a Core kernel of the same module family exists, but no mapping in that canonical host. Generic utility primitives alone do not earn K.
- **H**: host input infrastructure exists; authored-node and physical input
  qualification must not be inferred from it.
- **O**: observation model and generic Core infrastructure exist; actual
  subscription/presentation integration is a separate obligation.
- **M**: model/conversion support, without a mapping in the inspected host.
- **D**: outside the current native module catalogue/model vocabulary.

No row is a completed pert-ui editor or a qualified native product playback
path. The cold NativeProjectFiles service does not schedule a renderer.
The compilation coordinator owns bookkeeping, not a universal compiler.
Core primitives, the V1 ProjectFile lowerer and the canonical development host
are distinct paths: evidence from one must not silently qualify another.

## Retained and observation module matrix

For every row below, import is **catalogued, conditional** and model/save is
**yes**. Conversion diagnostics and domain/reference validation still apply.
Editing means application/model capability only; pert-ui controls remain to be
integrated and tested against those operations.

| Source type | Canonical execution status | Actual boundary / next gap |
|---|---|---|
| `additive_osc` | B | 32 partials, note-reset phase randomization and frequency CV. Per-oscillator glide must be zero. |
| `am_formant` | B | Three vowel carriers, sample-rate pitch CV and quantum-rate vowel CV. |
| `amplifier` | B | Unity level and unipolar CV in the bridge; nonunity level smoothing is a named refusal. |
| `audio_input` | H | Host/native-input software exists, but this is not a mapped AudioInput node in the inspected canonical bridge; hardware qualification remains open. |
| `audio_script` | K | AudioScript kernel exists; uses the native Script definition with audio domain. Canonical owned-patch bridge integration is not established. |
| `bbd_delay` | B | Native channel/master insert. Band-limited bucket-brigade feedback delay with wow and clock noise. |
| `body_resonance` | B | Three parallel resonators and wet/dry control. |
| `chorus` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. |
| `compressor` | B | Native effect mapping includes internal/external detector settings; topology and admitted numeric limits still apply. |
| `crossover_splitter` | B | Native channel/master insert. Fourth-order stereo Linkwitz–Riley crossover. |
| `delay` | B | Mono, non-tempo-synced delay in the native effect bridge; other modes are refused. |
| `distortion` | B | Six modes mapped in the native channel/master effect bridge. Do not inherit older lowerer limitations as the current native-bridge limit. |
| `drift_generator` | B | Bipolar random walk with rate CV and a native per-voice seed. |
| `ensemble_chorus` | B | Native channel/master insert. Two or three modulated chorus voices with tone, seeded noise and width. |
| `envelope_follower` | B | Attack/release follower with a unipolar output and note reset. |
| `envelope` | B | ADSR with unit time scale and zero curve controls in the bridge. |
| `eq` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. |
| `filter` | B | Standard low-pass only, with restricted drive/tracking/morph/modulation fields and resonance range. |
| `flanger` | B | Native channel/master insert. Triangle-modulated stereo delay with feedback and fractional reads. |
| `formant_filter` | B | Three vowel bands. Vowel CV accumulates within each block and restarts from the authored vowel at the next block. |
| `frequency_shifter` | B | Native channel/master insert. Hilbert all-pass branches and single-sideband modulation. |
| `granular_fx` | B | Native channel/master insert. Stereo capture and a bounded grain pool. |
| `ladder_filter` | B | Four saturating stages and cutoff CV. |
| `level_meter` | O | Persisted observation intent exists; Core taps/monitoring do not prove a product view subscription. |
| `lfo` | B | Sine/triangle/saw/square subset; no tempo sync or retrigger in the bridge; modulation route restrictions also apply. |
| `limiter` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. Generic Core mix/limiting infrastructure is not equivalent module support. |
| `mechanical_noise` | B | Key-down, key-up and cable-triggered bursts; native per-voice noise seed. |
| `mid_side` | B | Stateless stereo insert in the native channel/master bridge. Width, mid and side gain, rotation and mix take effect when a new plan is compiled. |
| `mixer` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. Generic Core mix/limiting infrastructure is not equivalent module support. |
| `mod_matrix` | B | Typed model and conversion exist; inspected bridge admits selected LFO-to-filter/oscillator parameter laws, not every hosted source or cable. |
| `modal_resonator` | B | Native channel/master insert. Seeded detuning of a bank of bandpass resonators. |
| `mseg` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. |
| `noise` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. |
| `oscillator` | B | Sine/saw only in the inspected native bridge; one unison voice and fixed/default controls are required. Full V1 oscillator behavior is not covered. |
| `oscilloscope` | O | Persisted observation intent exists; scope buffers and subscribers remain runtime state. |
| `phaser` | B | Native channel/master insert. Six fixed all-pass stages with stereo modulation and feedback. |
| `reverb` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. |
| `reverse_gate_reverb` | B | Native channel/master insert. Window capture with periodic or threshold-triggered replay. |
| `ring_mod` | B | Six carrier waveforms, key tracking and frequency CV. |
| `sampler` | B | Prepared map/zone and PCM tests exist, including corpus maps at two rates; this is not proof of full-song playback. |
| `script` | K | Control Script kernel exists; no Script arm in the inspected canonical owned-patch bridge. Legacy lowerer evidence is a separate route. |
| `shimmer_reverb` | B | Native channel/master insert. Eight-line feedback network with pitch-shifted feedback. |
| `signal_monitor` | O | Persisted observation intent exists; generic Core Monitor is not proof of this authored node mapping. |
| `spectrum_analyzer` | O | Persisted observation intent exists; FFT/presentation and production subscription remain separate. |
| `stereo_output` | B | Level/pan/mute/limiting mapped; dither refused. Graph termination and port restrictions still apply. |
| `sub_oscillator` | B | Pitch and level CV, octave selection and six waveforms. Per-oscillator glide must be zero. |
| `tilt_eq` | B | Added in the 2026-11-20 pilot. The native channel/master bridge renders authored tilt, pivot frequency and mix. Parameter edits require a new plan. V1 reports zero tail frames. Core declares the one-pole decay to −60 dB. |
| `transient_shaper` | B | Native channel/master insert. Fast and slow envelope followers control attack and sustain. |
| `univibe` | B | Native channel/master insert. Four modulated all-pass stages with optical sweep and feedback. |
| `vocoder` | B | Native channel/master insert. Windowed LPC analysis and all-pole synthesis. |
| `waveshaper` | B | Native channel/master insert. All six shaping curves, bias, symmetry, drive and mix. |
| `wavetable_osc` | M | Native definition and conversion exist; no corresponding mapping in the inspected canonical owned-patch/effect bridge. |

The exact admission rules live in the source, not this abbreviated table:
[voice mapping](../../../crates/synth_project_v2/tests/support/owned_patch_native_kinds.rs),
[envelope/amplifier/sampler composition](../../../crates/synth_project_v2/tests/support/owned_patch.rs),
[effect mapping](../../../crates/synth_project_v2/tests/support/owned_patch_effects.rs),
[actual native field-refusal controls](../../../crates/synth_project_v2/tests/support/owned_patch_native_dsp.rs),
[Matrix mapping](../../../crates/synth_project_v2/tests/support/owned_patch_modulation.rs),
[Core kinds](../../../crates/synth_engine_v2/src/node.rs),
[native model](../../../crates/synth_project_v2/src/graph.rs) and
[authoring factories](../../../crates/synth_project_v2/src/authoring/operations/factories.rs).

## Final module conversion batch

The final 23 source types have native V3 definitions and V1 parameter mappings.
Playback qualification is recorded separately for each entry.

| Source type | Import | Model/edit/save | Canonical playback |
|---|---|---|---|
| `beat_detector` | Typed parameters | Native V3 | Transient magnitude and gate, V1 sample comparison |
| `chaotic_osc` | Typed parameters | Native V3 | Independent attractor axes, V1 sample comparison |
| `convolver` | Typed parameters | Native V3 | Channel and master inserts, direct stereo impulse comparison |
| `euclidean` | Typed parameters | Native V3 | Clocked gate and accent, V1 sample comparison |
| `fof` | Typed parameters | Native V3 | Formant grain synthesis with unison, V1 sample comparison |
| `fooglers` | Typed parameters | Native V3 | Voice kernel, V1 sample comparison |
| `fractal_osc` | Typed parameters | Native V3 | Independent left and right partial sums, V1 sample comparison |
| `granular_osc` | Typed parameters | Native V3 | Mono grains, pitch and density CV. Freeze and pan spread retain the V1 mono rendering behavior |
| `keyboard_panner` | Typed parameters | Native V3 | Key-dependent stereo panning, V1 sample comparison |
| `kinetic_modulator` | Typed parameters | Native V3 | Voice kernel, V1 sample comparison |
| `la_synth` | Typed parameters | Native V3 | Voice kernel, V1 sample comparison |
| `math_oscillator` | Typed parameters | Native V3 | All 19 algorithms, V1 sample comparison |
| `pad_synth` | Typed parameters | Native V3 | Prepared wavetable, V1 sample comparison |
| `phase_vocoder` | Typed parameters | Native V3 | Channel and master inserts, freeze comparison and pitch-bin test |
| `pitch_tracker` | Typed parameters | Native V3 | Pitch CV and gate, V1 sample comparison |
| `random_gates` | Typed parameters | Native V3 | Clocked gate and CV, V1 sample comparison |
| `sid_oscillator` | Typed parameters | Native V3 | SID audio and accumulator MSB, V1 sample comparison |
| `spatial_panner` | Typed parameters | Native V3 | Direct binaural path and six early reflections, V1 sample comparison |
| `spectral_blur` | Typed parameters | Native V3 | Channel and master inserts, corrected window reconstruction |
| `turing_machine` | Typed parameters | Native V3 | Register pitch and gate, V1 sample comparison |
| `vector_mixer` | Typed parameters | Native V3 | Six-input voice kernel, V1 sample comparison |
| `vocal_tract` | Typed parameters | Native V3 | Oral and nasal waveguides, V1 sample comparison |
| `voice_synth` | Typed parameters | Native V3 | Glottal source and formant bank with unison, V1 sample comparison |

Random Gates seeds each stream from its native voice ordinal. V1 also folds its module identity into the stream, so conversion reports that the sequences can differ. The rhythm kernels use the project tempo. The development host refuses a saved tempo map when the patch uses an internal rhythm clock. Phase Vocoder and Spectral Blur retain the whole overlap window across a buffer wrap. V1 drops the wrapped tail, so import reports the audible change. The three spectral effects run on the native Core FFT.

## Selected comparison projects

These are selected inputs, not certified playable projects. The source census
checks type presence only; parameters, routes, scripts, note processing and
whole-song semantics can still prevent faithful execution. Use the immutable
source hashes from the existing corpus inventory. Import into a new unsaved
native owner, retain its conversion report, then save only to a separate V3
output. Keep source files unchanged.

| Priority | Existing input | Comparison purpose | Readiness / prerequisite |
|---|---|---|---|
| First | `corpus/v2-reference/projects/subtractive-voice.ptz` | Basic oscillator/filter/envelope/amplifier/output, editing and save/reopen | The seeded native copy renders and reopens with identical audio. Pitch, musical envelope landmarks and scheduled onsets meet their criteria. The 40–80 Hz band remains outside tolerance. |
| First | `assets/examples/projects/Chrome & Graph Teaching Demo.ptz` | Graph positions, descriptions and visual organization | Same five source types; useful visual/metadata baseline, not a demand for identical UI pixels or a certified audio match. |
| First | `assets/examples/projects/echoing.ptz.zip` | Embedded samples, sampler controls and asset identity | Only sampler/output source types. Actual sample-map compilation/PCM controls exist; whole-song/native product playback is separate. |
| Next | `corpus/v2-reference/projects/mod-matrix.ptz` | LFO routing and modulation editor | The native offline host executes slot 1 from triangle LFO to filter cutoff. A zero-depth control removes the sweep, and the saved copy reopens with identical audio. |
| Next | `corpus/v2-reference/projects/instrument-inserts.ptz` | Ordered channel effects and audible parameter edits | The converted channel owns both effects. Reversing their order changes RMS, and separate dyad controls establish shared processing for each effect. |
| Gap control | `corpus/v2-reference/projects/sends-returns-master.ptz` | Mixer, sends/returns and master processing | The inspected host refuses nonempty return buses before effect mapping (owned_patch.rs, whole-project admission). Reverb is on a return chain and also lacks a mapping. Return routing/admission and the effect are separate gaps. These are identified blockers, not an exhaustive readiness proof. |
| Gap control | `corpus/v2-reference/projects/yams-control.ptz` and `yams-audio-script.ptz` in the same directory | Script editing, diagnostics, compilation and audible state | Core script kernels exist; canonical owned-patch integration is not established by that fact. |
| Stereo routing | `corpus/v2-reference/projects/keyboard-panner-stereo.ptz` | Pitch-dependent left/right balance | The native offline host renders the converted project through both authored stereo output inputs. The low, center and high notes match the reference channel balances. |
| Census control | `assets/examples/projects/all-modules-reference.ptz` | Broad module-browser/import diagnostic coverage | A catalogue fixture, not a playable acceptance target; contains 71 of 75 current types. SidOscillator, SignalMonitor, SpatialPanner and TransientShaper are absent. |

The single-instrument offline host maps polyphonic Oldest to Core's oldest
eligible held voice and its 128-frame fade. Pending steals and releasing voices
follow Core's lifecycle. This comparison establishes no V1 victim equivalence
for those states. The test varies overlapping releases to identify the victim.
Instrument detune has no effect during polyphonic allocation. Instrument pan
spread retains its existing zero-only admission in this subset.

The November 12 snapshot records the per-project counts and catalogue gaps as of that date. Do not replace the full 28-project conversion corpus with this
smaller interactive selection. The [four-project offline comparison](../../../corpus/v2-reference/native-comparison.md)
identifies lane reuse and verifies the ceiling and repeatable victim order on the held-note overlap control;
the transition envelope exceeds the follow-up's proposed 1 dB screen.
The [native follow-up](../../../corpus/v2-reference/native-follow-up.md)
also tests the shared-instrument and tempo-map projects. The shared-instrument
host refuses unequal track gains, while equal-gain tracks contend for a common
voice pool. The tempo project renders with native linear period; exact V1 ramp timing
is unsupported and the elapsed offset persists after the ramp. The long
held notes meet the depth and period screen. The shifted second attack restarts the assigned voice’s LFO at its authored phase.

## Comparison criteria and order

1. Before the first real GUI workflow: expose one qualified canonical application
   owner and renderer adapter for the chosen subset. Keep pert-ui's transient
   selection/layout state separate from persisted editor metadata and history.
2. For edits: same typed operation, expected revision, affected identities and
   undo result. Save/reopen must preserve the converted native semantic digest,
   assets and editor metadata; fresh publication identities are deliberately
   excluded from semantic equality.
3. For visuals: compare visible entities, labels, connections, selection and
   workflow outcomes. A redesigned toolkit need not reproduce old screenshots
   pixel for pixel. Test large graphs separately; small examples prove no scale.
4. For audio: first establish a supported route and exact inputs. Classify exact
   parity, allowed numerical drift, deliberate semantic change or unsupported
   scope before comparing samples. A native round trip supplies no V1 parity.
5. Prioritize first-project blockers before broad module expansion. Then close
   modulation/effect/Script routes and workflow-specific gaps. Return-bus admission/routing and Reverb are separate
   early mixer gaps; the inspected host refuses nonempty returns or automation
   before executing the project. The remaining 23 types require individual product
   priority or exclusion decisions, not an automatic rewrite before any GUI work.

This selection changes no phase exit or approval boundary. Concrete recovery
remains a 10D requirement before activation; broader GUI migration and production
readiness retain the master plan's first-consumer and platform gates.

## Evidence and verification

The existing [V3 full-gate receipt](../reviews/phase-10d-v3-publication-quality-result.txt)
covers the preceding source snapshot. This audit additionally reruns the actual
`best_effort_corpus::` tests in `native_project_parameters`. Those tests cover
inventory fidelity, 28-project conversion/native round trips and sample-map
compilation; they are not full-song playback tests. The six corpus tests pass. The targeted native field-refusal test also passes;
at the November 12 snapshot it exercised the filter envelope-amount refusal among other field controls.
Documentation/evidence validation and all 52 documentation checker tests pass.
The [check receipt](../reviews/module-readiness-checks.json) records commands
and log hashes.

The [independent read](../reviews/module-readiness-review.txt) and
[focused reread](../reviews/module-readiness-focused-review.txt) found no
remaining blocking defects after the return-bus and parameter prerequisites
were made explicit. Final low-severity wording/citation corrections received
author self-audit; they preserve the reviewed unsupported-playback conclusion.
At the November 12 audit all 75 Markdown rows matched the source snapshot, and inspected source and
project-file hashes were checked directly. The November 20 stereo insert and voice module conversions update the live matrix above. The linked November 12 snapshot preserves the earlier census.
