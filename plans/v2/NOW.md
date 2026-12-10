# Core V2: Current Work

Last updated: 2026-12-10

This file contains only active Core V2 state, blockers and next actions. Durable
contracts live in ADRs and specifications; completed Phase 3 coordination
history is indexed in
[`archive/phase-03/process-history.md`](archive/phase-03/process-history.md),
and Phase 4's durable record is [REV-P04](reviews/phase-04-exit-review.md)
together with its section in the [master plan](master-plan.md#phase-4-current-project-lowering-and-offline-ab-path).
Phase 5's durable record is [REV-P05](reviews/phase-05-exit-review.md) with its section in the
[master plan](master-plan.md#phase-5-declarative-node-and-parameter-api); its slice table is
archived in [`archive/phase-05/`](archive/phase-05/INDEX.md). Phase 6's durable record is
[REV-P06](reviews/phase-06-exit-review.md) with its section in the
[master plan](master-plan.md#phase-6-polyphony-and-instrument-runtime); its slice table is archived
in [`archive/phase-06/`](archive/phase-06/INDEX.md). Phase 7's durable record is
[REV-P07](reviews/phase-07-exit-review.md) with its section in the
[master plan](master-plan.md#phase-7-yams-mod-grid-and-unified-modulation); its slice table is
archived in [`archive/phase-07/`](archive/phase-07/INDEX.md).

## Native catalogue completion (ADR-0104) — active

On 2026-12-07 the maintainer accepted
[ADR-0104](decisions/ADR-0104-v2-catalogue-and-crate-independence.md) and
[native-catalogue-completion.md](native-catalogue-completion.md). Every native
V2 module is written in V2, ADR-0040 clause 1's `synth_dsp` dependency
allowance is withdrawn immediately, and Stage 0 isolates V2 crates onto
`synth_core_v2` and `synth_script_v2` while moving V1 import into
`synth_v1_import`. This does not lift the Phase 10D stop below on native-format
application integration. Completed and merged to `main`: all of Stage 0
(Slice 0.1 `synth_core` inventory, Slice 0.2 `synth_core_v2`, Slices 0.3a–0.3e
V2/probe/Studio migration off `synth_core`, Slice 0.3f `synth_v1_import`
extraction and `ProjectFileRoot` decoupling, Slice 0.4 `synth_script_v2`
extraction and `synth_engine_v2` V1 removal, and Slice 0.5 final normal/build
V1 dependency removal and `crate_boundary` closure across all four V2 crates,
both standalone probes, and Studio; `synth_project_v2` retains only its two
pinned dev-only comparison oracles `synth_core` and `synth_sequencer`),
Stage 1 (register honesty: typed `PlaybackClass` and `CatalogueStage` across all
558 fields / 73 node variants, bit-for-bit audio counterfactual probes, and
confirmed `PitchTracker` confidence normalization), and Stage 2 (native V2
`Oscillator`: all 6 waveforms, frequency/detune/octave/phase, exponential and
linear FM, cross-modulation, PolyBLEP/MinBLEP/Raw anti-aliasing, stereo unison
1–7 with detune/spread/seeded random phase, and `out`/`out_l`/`out_r`/`phase`
outputs; `glide_time` stays refused until Stage 7), and Stage 3 (native V2
`MultimodeFilter`: all 7 modes Lowpass/Highpass/Bandpass/Notch/Peak/LowShelf/
HighShelf, all 5 models Standard/Fluid/Screamer/Acid/Karlsen, key tracking,
drive, morph, resonance up to `1.0`, quantum-rate Mod Matrix cutoff/resonance,
and direct `cutoff_cv`/`res_cv` with `envelope_amount` and `cutoff_mod`), and
Stage 4 (native V2 `Envelope` shaping under
[ADR-0105](decisions/ADR-0105-envelope-curves-and-time-scale.md), amending
ADR-0042: power-curve progress shaping on `attack_curve`, `decay_curve`, and
`release_curve` with bit-for-bit linear fast path at `0.0`, plus `time_scale`
on resolved attack/decay/release durations), and Stage 5 (`VoiceAmplifier`
`level` with `Smoothing::Quantum` closing `P05-R001` via the pre-declared A/B
measurement — `-60.59 dB` HF energy and `0.866x` peak delta vs `-31.43 dB` /
`6.604x` unsmoothed, bit-identical across `37/64/256/512`-frame host blocks —
plus `cv_bipolar`, stereo `out_l`/`out_r` outputs, and per-voice deterministic
24-bit first-order error-feedback noise-shaped quantization (`H(z) = 1 - z^-1`,
without additive RNG noise; downstream mix/insert stages remain float32) on
`VoiceOutput`; `Glitch Pad` built-in preset unlocked; adding
`VOICE_AMPLIFIER_LEVEL` raises the post-Stage-5 session-event share by `+1` per
instrument with a `VoiceAmplifier` relative to `EVD-0021`'s baseline (`29->30`,
`33->34`, `64->66`, still well under the `128`-event share limit)), and Stage 6
(native V2 `Lfo`: `tempo_sync` + `sync_division` via typed `BeatDivision` and
`LfoTempoSync` — beat-locked to active transport when free-running, accumulating
at synced rate when held or retriggered, refusing tempo-changing transport —
`retrigger` wired to voice `restart_on_assignment` (explicit unversioned native
V2 semantic decision approved by the maintainer 2026-12-09), seeded
`SampleAndHold` and bidirectional C1 cosine `SmoothRandom` (`LfoSeed`, with
per-voice instance decorrelation and fail-closed `SeedlessRandomWaveform` when
`seed` is `None`), and stationary `rate = 0`), and Stage 7 (per-sample
log2-frequency pitch glide across all 7 executable oscillator kinds plus
instrument/scope glide inheritance on all 15 pitched voice generators:
`PreparedPitchGlide` + `PitchGlideState` in `voice/glide.rs`, `ScopeTuning`
glide on `GraphIrBuilder::tuning_with_glide`, per-oscillator `glide_time > 0`
overriding instrument glide `glide_override.unwrap_or(default_glide)`, first
note after construction or `ControlIndex::RESET` snapping cleanly, zero-glide
bit-identical fast path, and bit-for-bit partition invariance across
`37/64/256/512`-frame host blocks), and Stage 8 (Modulation, direct LFO
cables, and hosted + standalone Scripts: `ModulationTiming::PreviousQuantum`
1Q capture + `IrModulationSource::Parameter` layers + `IrNodeKind::AuxEnvelope`
+ `IrNodeKind::MonoSum`/`ControlSum` fan-in + `Lfo` `retrigger`/`rate_cv`
inputs + `KineticModulator` `vel`/`acc` outputs + `VoiceAmplifier.pan`
(`BipolarAdditive`) + `Oscillator.level` (`LinearGain` /
`PhysicalLinearAdditive`); all 6 `MacroSource`s via derived `NoteSource` /
`Controller` nodes, all executable control signal sources, physical parameter
layer sources, all registered Mod Matrix destinations including `Script` knobs,
hosted `ModMatrixSlot::script` at unity scale, and standalone
`NodeDefinition::Script` (`Control`, `AudioMono`, `AudioStereo`) with
multi-instrument `ScriptProgram::remap_nodes`; built-in preset coverage rose
from 1 to 11/68 including `Spacey Bass`, `Acid Bass`, `Auto-Wah Bass`,
`Waveshaper Lead`, `Screamer Lead`, `Unison Sync Lead`, `Velocity Pad`,
`Kinetic Pluck`, `Euclidean Texture`, and `Granular Storm`, and built-in
template coverage rose from 5 to 8/12 including `Basic Synth Voice`, `Dual
Envelope`, and `Subtractive 101`; register totals remain 407 Played, 33
Reference, 100 Refused, 7 DeclaredInert, 1 Presentation, 10 Observation, with 3
executable fields retaining `probe_refusals`). On 2026-12-08 and 2026-12-09 the
maintainer also recorded direction decisions in
[native-catalogue-completion.md](native-catalogue-completion.md#decisions-this-plan-needs)
for Stage 4 (codified in ADR-0105), Stage 5 (now closed with `P05-R001`),
Stage 6 (native V2 `lfo.retrigger` = voice assignment retrigger, now closed),
Stage 8 (1Q delayed modulation, destination laws, hosted + standalone Scripts,
now closed), and Stage 9 (constant-power stereo `out_l`/`out_r` plus
arithmetic-mean `out` on `granular_osc`, noting the deliberate `-3.01 dB`
center shift on `out`). Stage 9 adds native Noise, MSEG, Wavetable,
Mixer and Audio input, and completes granular freeze and stereo spread.
Stage 10 adds Reverb, Chorus, EQ and Limiter, restores shimmer feedback,
and executes stereo, ping-pong and transport-synchronized delay. Sampler
loops can reflect at both endpoints. The register now has 512 Played, 33
Reference, 2 DeclaredInert, 1 Presentation and 10 Observation fields. The
standalone host compiles 44/68 presets and 12/12 templates. Next is Stage 11,
instrument settings. [ADR-0106](decisions/ADR-0106-instrument-oversampling.md) fixes the oversampling contract.
Implementation and qualification remain open under `P08-R001`.
See [native catalogue completion](native-catalogue-completion.md).


## Phase 10D — paused before native-format app integration

On 2026-11-13 the maintainer explicitly required a stop before integrating the
native format into the application, and has not decided whether to proceed with
that integration. Do not wire native open/save into the GUI, enable shipping
recovery, or treat an ordinary continuation as that separate integration decision.
The ordinary GUI remains V1 and the native file backend remains recovery-disabled.
Earlier format and dependency approvals do not override this stop boundary.

On 2026-11-16 the maintainer requested committing the complete existing
checkpoint and squash-merging the branch to `main`. This delivery instruction
does not resume native-format app integration or accept the Phase 10D exit.
The [checkpoint review dispositions](reviews/phase-10d-checkpoint-merge-dispositions.txt)
record the admission repair, focused independent rereads and separately approved
headless dependency correction.

The [stop checkpoint](phase-10d-recovery-work.md#stop-before-native-format-app-integration--2026-11-13)
records the main-tree continuation and twelve unpromoted isolated paths. Their
[patch](reviews/phase-10d-pre-app-integration-checkpoint.patch) passes applicability
checking against the preserved main worktree. Its
[receipt](reviews/phase-10d-pre-app-integration-checkpoint.json) records source hashes,
scoped verification and explicit review waivers. The repaired complete gate was
intentionally interrupted during workspace tests; its first six commands passed.
That interrupted run is not a complete gate pass. No staging, commit, merge or
push occurred at the 2026-11-13 stop checkpoint.

The [continuation](phase-10d-recovery-work.md#continuation-after-the-2026-11-13-pause)
and [provenance refresh](phase-10d-work.md#recovery-continuation-provenance-refresh--2026-11-13)
remain component records. All earlier milestone receipts apply to their recorded
snapshots, not the whole current worktree. Phase 10D remains incomplete.

On 2026-11-11 the maintainer explicitly approved all three requests:
[application-to-model dependency](phase-10d-application-model-dependency-proposal.md),
[archive dependencies](phase-10d-archive-dependency-proposal.md), and
[native version 3 recovery publication](phase-10d-recovery-publication-proposal.md).
This includes explicit native version 2 rejection without conversion. Earlier
pending-approval entries are historical; implementation, qualification and phase
exit remain due.

The maintainer activated full 10D implementation on 2026-11-06. The
[work sequence and falsifiers](phase-10d-work.md) retain the entire master gate.
The initial envelope/digest and manual-write outcome slice is qualified in the
[work record](phase-10d-work.md#initial-slice-review-record).
[Bounded decoded-member admission](phase-10d-work.md#bounded-member-admission) is
also qualified. The
[native archive development host](phase-10d-work.md#native-archive-development-host)
passed its development slice gate and independent reviews. Its codec and 25
current controls are now promoted to `synth_project_v2::archive` in the worktree;
the [promotion receipt](reviews/phase-10d-production-archive-quality-result.txt)
records independent review repairs and all 32 complete-gate commands passing.
The [tagged tuning reader](phase-10d-work.md#tagged-tuning-numeric-reader) also
round-trips native documents under all eight JSON feature unions, preserving the
previous accepted numeric meanings and emitted shape.

The [frozen V1 constructor and descriptor catalogue](phase-10d-work.md#frozen-v1-constructor-and-descriptor-catalogue)
now covers all 26 source kinds represented by native nodes, checked against
actual V1 development controls. The original eighteen reference-free kinds and
the later Script/Matrix/observation component below have separate qualification
evidence.
The explicit-value and effective-state
[component](phase-10d-work.md#v1-explicit-parameter-interpretation-and-effective-setter-state)
is also qualified against actual V1 controls and all eight JSON feature unions.
The bounded source and immutable
[report framework](phase-10d-work.md#bounded-source-locations-and-immutable-conversion-diagnostics)
is qualified with explicit versioned export, candidate binding and all eight JSON
feature unions. The
[typed native selector](phase-10d-work.md#reference-free-native-value-selection)
is also qualified for eighteen kinds. The
[source-scalar bridge](phase-10d-work.md#source-scalar-before-v1-type-construction)
now preserves native-representable values before V1 type clamping/wrapping and
qualifies request/selection capture, provenance and source-law fallback. The
[complete parameter-object producer](phase-10d-work.md#complete-reference-free-parameter-objects-and-report-production)
now handles malformed leaves, defaults and ordered alias writes for the eighteen
reference-free kinds. Its independent semantic reviews, complete gate and final
coverage reruns pass. The additional report version 2 preserves intermediate
replacements while version 1 remains unchanged. The
[scoped module and connection pools](phase-10d-work.md#reference-free-module-and-connection-pools)
now qualify headers, canonical-address ambiguity, voice/effect ownership,
stale-prefix identities, typed reference dispositions and complete pool reports
for the eighteen reference-free kinds. The repaired independent read and fresh
complete gate pass. Later scalar/resource components below extend this initial
eighteen-kind pool. Owner metadata/groups, graph outputs, effect order and the
complete project converter/report remain due.

The [multi-member source/report component](phase-10d-work.md#supporting-source-capture-and-report-version-3--active)
now qualifies exact bounded source capture, V3 inventory/source coordinates,
logical Script parameter values and the decoded-WAV/Sample/PCM witness, including
metadata-free unreferenced assets. Scoped independent reads find no blocking
defect; the fresh complete gate and affected test-only feature rechecks pass in
the [quality receipt](reviews/phase-10d-report-v3-quality-results.json).
Report V1/V2 and native format 2 retain their meanings. This framework checkpoint
does not itself qualify sample/Script conversion; the components below add their
qualified consumers. Full project conversion and the original phase exit remain
due, and no component activates native recovery.

The [sample-library converter](phase-10d-sample-library-work.md) now qualifies
complete WAV census, physical admission/work limits, per-leaf metadata repair
including source struct sequences, and immutable final-candidate report traces.
Thirteen library and four V4 controls pass under all eight JSON feature unions;
seven actual V1/application controls cover both source versions and all nine
Echoing WAVs. The repaired independent read and all 33 repository/consumer checks
pass in the [quality receipt](reviews/phase-10d-sample-library-quality-results.json),
with final affected checks after test-only source-sequence hardening. Whole-project
conversion/publication and the original phase exit remain due.

The [root Sampler converter](phase-10d-sampler-work.md) now qualifies derived
resource maps, scalar/reference histories, per-node hydration/root differences and
report V5. Fifteen model controls pass under all eight JSON feature unions;
six actual V1/application controls retain all nine Echoing root Samplers and their
exact sample bindings. The repaired [focused independent read](reviews/phase-10d-sampler-focused-review.txt)
and all 33 repository/consumer checks pass in the
[quality receipt](reviews/phase-10d-sampler-quality-results.json). The
[scope read](reviews/phase-10d-sampler-scope-review.txt) confirms the remaining real
Mod Grid Sampler profile; Matrix children are Control Scripts. Whole-project
conversion/publication and the original phase exit remain due.

The [Script, Matrix and observation component](phase-10d-work.md#qualified-script-matrix-and-observation-component)
now qualifies root Script/AudioScript aliases and values, native Matrix slots and
owned Control Script identities, complete graph binding and candidate-bound
reports. All 33 repository/consumer checks pass in the
[quality receipt](reviews/phase-10d-matrix-quality-results.json), including all
eight JSON feature combinations and 29 actual V1/application source controls.
The independent reads are repaired; the final historical status repair uses
PROCESS author audit. Parameter references retain an explicit descriptor-
normalization limitation; native range/curve equivalence and production lowering
are not qualified. The whole-project converter and protected Application handoff
remain due.

The [native V3 publication slice](phase-10d-v3-publication-work.md) now
implements required file publication identities, explicit native V2 refusal and
manual saved-witness custody. Targeted checks, independent Claude
review and the [complete V3 gate](reviews/phase-10d-v3-publication-quality-result.txt)
pass. Recovery
storage, Windows durable writes and GUI ownership integration remain unqualified.

The maintainer-requested [module readiness and comparison selection](inventories/module-readiness.md)
now separates all 75 current V1 module types into conversion/model and scoped
execution readiness. It selects initial visual/synthesis/sampler inputs and
names parameter, return-routing and effect gaps before audible comparison.
Independent review and targeted checks pass. This preparation does not activate
Phase 11 or qualify a pert-ui/native product handler.

The earlier work sequence called for whole-project owner census, instrument/
track/song/graph/automation transfer, protected fresh-document opening,
application file authority, V3 recovery publication, standalone conversion and
the complete format corpus. These are historical planning items, not permission
to resume integration. The 2026-11-13 stop at the top of this file governs the
current checkpoint; remaining integration requires a separate maintainer decision.
10E and Phase 11 remain unactivated. No native recovery support is qualified yet.

## Phase 10C — complete

Accepted [REV-P10C](reviews/phase-10c-exit-review.md) closes the maintainer-approved
experimental Application/development-host scope on 2026-11-06. History/gestures,
stable saved-state markers, canonical ordered save/recovery, whole-transaction
restoration and actual native runtime/job asset owners are qualified. The
[complete gate receipt](reviews/phase-10c-exit-quality-results.json) records all
32 checks passing; independent proposal/adoption reviews and final documentation
checks pass. No product GUI/MCP or native durable recovery delivery is claimed.

### Phase 10C residual obligations

| ID | Owner and pull-forward rule |
|---|---|
| P10C-R001 | 10E external/service/facade migration before supported use: common canonical captures/history and the entire raw-owner mutation class, including explicit APP-INV-005 new-lifetime handlers. |
| P10C-R002 | Phase 11 GUI workflows before migration. Fingerprint/tracking/bypass removal requires every persisted GUI and external mutation, including R001, to cross Application authority. |
| P10C-R003 | Mandatory concrete native recovery codec/order/asset delivery and qualification before 10D may exit. No native recovery consumer, including an earlier 10E one, claims or activates support first. |

Every later expansion inherits its obligation before the first consumer, even if
the phase label puts it later. The actual master/downstream work and exit gates
carry these obligations. [PID-INV-002](specs/spec-project-stable-identity.md#phase-10c-scope-clarification)
retains persisted-file scope with no ID log or hidden checkpoint. Later phase
activation is recorded above, independently of this accepted exit.

## Phase 10B — complete

Accepted [REV-P10B](reviews/phase-10b-exit-review.md) closes all 14 master-plan
work items, eight gates and the CAP-0251/CAP-0084 replacement inventory.
The [complete gate receipt](reviews/phase-10b-exit-quality-results.json) records
all 33 checks passing. Independent exit and replacement reviews are retained
with the exit record. Atomic replacement tests cover rollback, fresh identity,
reference refusal, actual runtime retirement and successor PCM.

The Native runtime and concrete render/export/analysis/conversion workers remain
development hosts under `tests/support`; no product runtime/job API is claimed.
The exit record preserves existing first-consumer gates for legacy capture,
CLI companions, frontend job migration and optional abandonment. Prior component
coordination is [archived](archive/phase-10b/coordination-history.md).

All 10B work is complete. Its former stop before 10C is superseded by the
maintainer's activation above; later phase activity is recorded above.

## Phase 10A — complete

Accepted [REV-P10A](reviews/phase-10a-exit-review.md) closes the canonical native
model and stable-identity phase. Separate best-effort V1 project conversion
belongs to 10D under ADR-0102. The completed operational narrative is frozen in
[the 10A archive](archive/phase-10a/now-history.md).

## Phase 4 — closed and merged

[REV-P04](reviews/phase-04-exit-review.md) is **Accepted**: saved projects lower and render
through V2 from their own pinned bytes, at their own pitches and velocities. Its gate and the
roadmap outcome were amended on 2026-09-02 under `PROCESS.md`'s phase-exit rule, so the phase
delivers the V2 side of the headless comparison path rather than the join between the two
paths.
[ADR-0057](decisions/ADR-0057-refuse-parity-verdict-over-a-placed-note.md) owns that decision;
the two obligations it carries are active state and stay below. The branch was squash-merged
to `main` on 2026-09-04 after thirteen independent reads, the last two over the whole squash.

## Phase 4 residual obligations

Phase 4 is complete. Its exit review accepted these two residuals; `P04-R002` and `P04-R003` are
discharged rather than carried.

| ID | Residual | Pull-forward rule |
|---|---|---|
| P04-R001 | V1 applies one saved velocity twice, under two independent sensitivities; V2 applied it once as one scale on the envelope | **Closed** by `P06-S004` under [ADR-0059](decisions/ADR-0059-velocity-composition.md): a voice has two velocity destinations, each with its own sensitivity and V1's formula, the lowerer carries `vel_sens` and `velocity_amp_sensitivity` to them, and a placed note no longer names velocity as unrepresented. `LOWER-INV-003`'s general rule stands: nothing may issue a parity verdict over a **lowered** outcome that is not `Faithful`, and any remaining timing or lifetime marker still yields `UnsupportedScope`; S007's fully represented single-note control admits comparison |
| P04-R004 | [ADR-0028](decisions/ADR-0028-long-running-job-contract.md) is Accepted with retained EVD-0028 and independent review | [REV-P10B](reviews/phase-10b-exit-review.md) qualifies the shared service and concrete development-host workers; legacy closure capture and product callers retain the named first-consumer gates |

## Phase 5 — closed

[REV-P05](reviews/phase-05-exit-review.md) is **Accepted** on `1b1252f4`: ten node kinds are
declared once, discovery and validation derive from the same declaration, every parameter
composes in one slot under a declared law and ramps as a declared segment, a declared tap is
the plan's only observation point, and the host's bounded lossy subscription over it changes
no sample. Its gate was corrected on 2026-09-05 — the legacy adapter withdrawn, not deferred —
and the phase exits with two residuals, below. Nine slices, each merged on one independent read
at the user's standing decision; the exit review's first draft was rejected by an independent
read for an unevidenced observation bullet, and the ninth slice is what evidenced it.

## Phase 5 residual obligations

| ID | Residual | Pull-forward rule |
|---|---|---|
| P05-R002 | **Closed:** the [structural/schema and real subscription lifecycle digest guard](phase-10d-work.md#observation-independent-semantic-digest) passes the complete gate and independent review. Initial round-trip tests preceded this guard and missed the required ordering; their receipts are not retroactive proof. | The guard is required before further round-trip, migration/conversion or production digest use. Before enabling consumers, 10E facade/OSC and Phase 11 GUI gates hold opening, consumption, saturation and closure to unchanged project bytes/digest/revision, plan and audio absent an explicit authored edit; runtime fields stay outside authoring. |
| P05-R001 | **Closed** by `P08-S001` (mix channel fader `Smoothing::None`, matching V1's per-block fader) and ADR-0104 Stage 5 (`VoiceAmplifier` `VOICE_AMPLIFIER_LEVEL` declaring `Smoothing::Quantum`). Pre-declared A/B measurement in `tests/output_stages.rs` (`p05_r001_voice_amplifier_level_quantum_smoothing_passes_predeclared_falsifier`) and the same-node in-crate A/B control in `parameter_slot::p05_r001_same_voice_amplifier_node_ab_measurement` (1024-sample 1 kHz carrier at 44.1 kHz, 0->1 step at n=256): `Smoothing::None` fails with HF energy `-31.43 dB` (> -50 dB) and peak delta `6.604x` (> 1.5x), while `Smoothing::Quantum` passes with HF energy `-60.59 dB`, peak delta `0.866x`, and bit-for-bit partition invariance across host block sizes `37`, `64`, `256`, and `512` frames (contrasting with V1's host-block-size-dependent per-block ramp). | Legacy V1 lowering in `pertylizer/src/lowering/graph.rs` retains its neutral-level guard until an explicit V1-lowering slice opts in; native V2 `VoiceAmplifier` smooths level updates under `Smoothing::Quantum` (`SOUND-INV-024`, `SOUND-INV-037`). |

## Phase 6 — closed

[REV-P06](reviews/phase-06-exit-review.md) is **Accepted** on `e7e2d0a9`: a voice scope is one
prepared shape and `N` instances of state, stealing under three decided policies ends the taken
voice and starts the new note at a precise displaced sample on the compiled path and at the
live boundary, a bend follows its occurrence through a steal, velocity composes as V1 composes
it, one zone of a prepared sample map plays through a declared trigger, one prepared tuning is
held to every path, and a polyphonic render under pressure is the same bits run to run, under
every host partition, offline and live. Its gate was corrected on 2026-09-06 — the seed clause
and the live-note-across-recompilation clause carried, not claimed — and the phase exits with
two residuals, below. Eight slices, each merged on one independent read at the user's standing
decision. The slice table is archived at `archive/phase-06/`.

## Phase 6 residual obligations

| ID | Residual | Pull-forward rule |
|---|---|---|
| P06-R001 | The exit gate's first bullet claimed determinism for a fixed **project seed**, and no seed existed in V2 at Phase 6's exit; the event-stream half was held by bits on every path and the seed half carried, not claimed | **Closed** by `P07-S005` and `P07-S008` under [ADR-0008](decisions/ADR-0008-yams-state-identity-and-seeds.md): the seed enters as the project seed, the node, the instance and the stable script-state identity, never plan order or revision, and `tests/determinism.rs` holds Phase 6's pressure fixture — seeded per voice in the Control and Audio domains — to the same bits for one seed under fresh compilation, every partition, offline and simulated live, with a changed seed changing the samples (`fixed_project_seed_survives_stealing_recompile_partitions_offline_and_live`) |
| P06-R002 | **Closed** by [ADR-0048](decisions/ADR-0048-note-obligations-across-plan-replacement.md) and the implemented native continuation/reset consumers | Compatible continuation preserves the actual table, minters and original handles. Live/mixed reset explicitly releases and tombstones old key-ups; stopped isolated readmission returns the complete old owner, while running isolated reset terminally fences it before joint cold retirement. Unsupported inheritance refuses; no table with outstanding obligations is rebuilt |

## Phase 7 — closed

[REV-P07](reviews/phase-07-exit-review.md) is **Accepted** on the squash that adds it: a
modulation edge feeds any declared parameter's modulation layer from a control-domain output
and the LFO is its first source, the filter's and the envelope's fields are addressable
controls, a placed pattern's instrument automation lowers onto the override layer as V1 emits
it with simultaneous absolute writers refused by name, V1's Mod Matrix and Mod Grid lower onto
that edge at V1's scale and its macros onto declared controllers, three YAMS domains run on one
off-thread compiler — Control as a scheduled node with stable local keys and identity-seeded
state, Audio per sample and allocation-free at the profile's maxima, Note as one finite
exclusively owned source measured (EVD-0020) before it was enabled — and the exit's evidence
holds every contributor to one slot under one law and a render to its event stream and project
seed alone, which closes `P06-R001`. Nine slices, each merged on one independent read; the
squashes of the last four were read whole. The slice table is archived at `archive/phase-07/`.
ADR-0060 owns the bounded Note source and its exclusive stream ownership.

## Phase 7 residual obligations

| ID | Residual | Pull-forward rule |
|---|---|---|
| P07-R001 | Saved Note Grid graphs and note-processor racks remain refused. The finite standalone authored stream's previous-quantum inputs and explicit cuts are not a saved-rack fidelity claim. | Phase 10A's canonical note-processing work item owns the model and lowering. Before any saved Note Grid/rack consumer, define its ordering, timing, identity, source bounds and fidelity dispositions, then test its saved inputs through the lowerer. Phase 10A cannot exit with this refusal unassigned. |

Owed onward, not residuals: ADR-0008's hot-edit clauses to Phase 9's plan-swap decisions
(ADR-0009, ADR-0010); ADR-0054 clause 3's simultaneous six-share reselection to Phase 9; the
saved sources, targets and lane classes `P07-S002b` and `P07-S003` refuse by name, and a saved
YAMS script, to the slice that first lowers each; and ADR-0012's product conflict policy to
Phase 10. `P05-R001` was not triggered: the phase's combined target is the filter's cutoff, its
seeded modulation targets the pitch, and an Audio program multiplying a signal is not a write to
an amplitude parameter.

## Phase 8 — closed and merged

[REV-P08](reviews/phase-08-exit-review.md) is **Accepted**: compiled channels,
returns, sends, inserts, master processing, declared latency/compensation and
explicit shared feedback are built for the Mono/Stereo subset. Channel, return
and master meters use declared bounded taps. [EVD-0022](evidence/phase-08/EVD-0022-routing-qualification.md)
qualifies every pinned corpus input for deterministic V2 rendering or named
refusal. Complete repository checks and independent reviews passed.

S006–S008 and the exit records are squash-merged to `main` on 2026-09-11;
S001–S005 were already on `main`. The phase's coordination is archived in
[phase-08](archive/phase-08/INDEX.md). Phase 9 entry readiness and its next implementation slice are stated below.
Existing ADR-0028/P04-R004 still owns whole-project V1/V2 orchestration in Phase
10B. `P05-R001` is now closed by Stage 5 (`VoiceAmplifier` declares
`Smoothing::Quantum`; legacy V1 `pertylizer` lowering keeps its neutral-level
guard). The first consumer
of an uncarried saved effect, port, script, note-lifetime rule or modulation law
must establish its fidelity disposition before lifting its diagnostic.

## Phase 8 residual obligations

| ID | Residual | Pull-forward rule |
|---|---|---|
| P08-R001 | Oversampling and rate islands remain unbuilt; saved nonunity oversampling is diagnosed and excludes a parity verdict. | The first Sound Core rate-extension slice, before any nonunity-rate node or saved oversampling consumer, must implement and qualify ADR-0106 for instrument voice islands; other rate boundaries still require their own conversion, history and latency contract and qualification. Phase 9 inherits this before such an expansion. |
| P08-R002 | Saved multiple terminals, module-input fan-in, implicit cyclic feedback, additional distortion modes remain refused by name. | The first lowering slice for each named route must define its law, explicit graph representation and a same-input V1 oracle before lifting that refusal. Stage 10 qualifies stereo, ping-pong and tempo-following delay. Native fan-in and explicit shared feedback already exist; no saved feedback boundary is inferred. |

## Phase 9 — active

The selected autonomous software deliveries are implemented: native input GUI,
lineage-authorized structural mixed continuation, combined resource admission
and reproducible software qualification collection. The
[completion register](reviews/phase-9-autonomous-completion.md) and
[requirement audit](reviews/phase-9-autonomous-exit-audit.md) identify their
bounded evidence. Independent review rejected the first final audit; the
subsequent deliveries are recorded below.
[Arrangement lowering](reviews/phase-9-arrangement-lowering.md) is verified
against V1's pitch-wide release/tie law and placement windows.
[Mixed software MIDI CC](reviews/phase-9-mod-grid-midi-cc.md) is integrated and
passes the complete repository gate plus feature-specific checks and final
independent delivery confirmation. The
[isolated MIDI evidence preparation](reviews/phase-9-midi-evidence-preparation.md)
now supplies the bounded Linux probe, strict analyzer and three cross-language
fixtures. Independent source/focused reviews and all 28 integrated checks pass;
physical collection remains refused. The
[full autonomous software audit](reviews/phase-9-autonomous-exit-audit.md) is
accepted against committed source `cf196faf` after independent semantic review.
Phase 9 remains active; full exit acceptance and production enablement are open.

### Remaining autonomous work

The full committed-source audit accepts completion of the autonomous software
work at its stated boundaries. No remaining autonomous software item is recorded.
The external and later-phase gates below retain their existing owners. Physical
capture needs a separate independently reviewed collection method.

### Remaining gates and next actions

- Physical timing: ADR-0022 remains Deferred. The next backend step is the
  maintainer's decision on the exact
  [instrumentation proposal](reviews/phase-9-backend-instrumentation-proposal.md)
  before new unsafe getters. Paired references, connection-clock bridges,
  untimestamped arrival uncertainty and loopback still need actual hardware.
- Native input: ADC continuity, recovery and native-device quiescence remain
  unqualified. Delivered PCM and processor-return custody cannot supply those
  observations. The [signed-24 implementation](reviews/phase-9-native-signed24-input.md)
  closes the observed default-format software refusal; it supplies no physical
  input qualification.
- Platform scope: the maintainer deferred macOS/Windows physical V2
  qualification on 2026-10-12. The initial qualification target is Linux;
  ADR-0022 and EVD-0016 still require all three release platforms for final
  acceptance. The scheduling deferral supplies no Linux-only exit approval;
  any later exit-scope amendment must reconcile the method, analyzer and named
  residual owner explicitly. Linux has no accepted physical timing result.
- Production admission: the maintainer deferred representative capacity,
  endurance and final partition selection on 2026-10-17 until production
  enablement. ADR-0054 and P03-R004 remain mandatory, with the
  [readiness method](specs/spec-host-profile-and-render-limits.md#production-calibration-readiness).
  Software fixture timings and provisional allowances do not qualify them.
  The actual Q-frame fade also has a known rate-dependent duration; production
  enablement or an earlier ADR-0009 successor must settle its product duration
  policy before changing or qualifying that behavior.
- Project dependencies: canonical ProjectRevision is accepted in 10A; software
  take assets, atomic insertion and the experimental Application service are
  qualified by [REV-P10B](reviews/phase-10b-exit-review.md). Hardware-input and
  product integration retain their own host/10D/10E gates. Existing GUI/MCP
  callback-confirmed session tokens and lowering-input digests do not become
  canonical project revisions through that qualification.

### Other known defects and owners

The V1 Song return-bus allocator can reissue its saturated `u16` maximum ID; V2 refuses bus IDs at
or above 256 before migration. The native 10A allocator refuses exhaustion and remaps scoped source
IDs. The remaining V1 allocator repair belongs to its next consumer; the 10D product importer must
reject ambiguous source identities before mapping them. MCP `set_song` retains old engine-side
return-effect chains, which a reused bus ID can expose. These legacy route defects remain
unfixed. REV-P10B qualifies canonical transactions and a narrow V1 projection, not atomicity
of the existing V1 `set_song` handler. Expanding that projection to full Song replacement or
migrating that route must establish atomic Song/engine replacement and stale-chain removal
before claiming mutation fidelity. V2's lineage fence prevents DSP state inheritance; it does
not repair either V1 stored-state defect.

The [historical working checkpoint](reviews/phase-9-working-checkpoint-2026-10-20.md)
preserves old slice narratives and transfer drafts. Its completed or superseded
next actions are no longer active instructions. REV-P09A remains accepted;
Phase 12 still requires the full Phase 9 exit.

## Phase 3 residual obligations

Phase 3 is complete. Its exit review accepted these bounded residuals:

| ID | Residual | Pull-forward rule |
|---|---|---|
| P03-R001 | **Closed for the implemented loop-capable consumers.** [ADR-0065](decisions/ADR-0065-exclusive-sample-exact-loop-owner.md) supersedes ADR-0052; ADR-0081 supplies bound compiled/live loop ownership | ADR-0067/0068 add ordered controls and transfer; the `v2-mixed-app` route exposes whole-song loops. Isolated `v2-lowering` still refuses loop/seek; no broader production or unsupported-consumer loop claim is made |
| P03-R002 | Current producer shares, event cap, release holds and live-ingress depth remain provisional | [ADR-0054](decisions/ADR-0054-staged-producer-capacity-calibration.md) measures each first real authored/internal producer and requires complete reselection before production live ingress |
| P03-R003 | Note events carry identity but not typed pitch and velocity | **Closed.** A note-on carries a validated key and velocity, resolves the key through the plan's prepared tuning, expands to the control writes its scope declares, and a saved note's own magnitudes reach it. Phase 6 still owns the full composition law, which the work list is explicit this does not decide |
| P03-R004 | Numeric note-index and generation widths are safe by checked bounds and fail-closed exhaustion, but not endurance-qualified against a real live workload | Validate the widths before a production live adapter; generation exhaustion retires and reports instead of aliasing |

The live stealing path now refuses a replacement before releasing its victim
when that release would retire the victim's index. A reduced generation-ceiling
test checks that the victim's own release still discharges its hold. P03-R004's
representative production-live endurance and width selection remain open.

## Later-owned work

- Phase 6 owned `P04-R001`'s composition law and `SOUND-INV-021`'s **bend** clause; both are
  built (`P06-S003`, `P06-S004`).
- Phase 9's exit retains ADR-0075's complete production qualification under
  ADR-0076; ADR-0081 accepts the bounded software owner. Its missing production
  evidence remains with the maintainer's deferred ADR-0054 selection.
- Phase 9 owns ADR-0022 acceptance against retained platform/adapter evidence,
  P03-R004 before production live ingress. ADR-0048 now settles the implemented
  active-table/old-owner endings. ADR-0081 resolves ADR-0050 clause 8 and ADR-0051 for its disjoint
  compiled/live ranges; shared playable targets remain refused. Any consumer
  expanding beyond that partition must resolve its hold/minter and shared-gate
  law before accepting the expansion.
- Accepted 10A supplies the canonical revision and qualified native note model
  for `P04-R004`/`P07-R001`; accepted ADR-0028 supplies the job contract, and
  [REV-P10B](reviews/phase-10b-exit-review.md) qualifies the experimental
  revision-pinned service and concrete development-host workers. Legacy host
  capture and product adapters still block their first real consumer under
  P04-R004/JOB. Product project conversion is 10D work.
- Phase 10E owns any successor client-delivery policy; accepted ADR-0039 omits
  the V1 hub and classifies LIMIT-0017 as removed under the approved API scope.
- Accepted REV-P10A satisfies the canonical-model prerequisite; later phases
  retain their own work and selection gates.

## Current blockers

Phase 9's remaining physical, approval, production and canonical-project gates
are listed [above](#remaining-gates-and-next-actions). The bounded software
mixed-producer ownership is accepted under ADR-0081 and extended by ADR-0099
and ADR-0100. Isolated MIDI evidence preparation and the repeated full autonomous
software audit are complete at their stated boundaries. The full production
partition remains unselected under ADR-0054.
Phase 10A is closed under REV-P10A; later services and migration remain separate.

Protected-release admission checks cover the complete live queue plus deferred
release debt. Any additional Release-class producer must rederive that bound
before sharing publication. Current shares, total cap, release holds and ingress
depths remain provisional. Accepted residuals above still block their named
first consumers.
