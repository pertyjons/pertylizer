# Core V2: Current Work

Last updated: 2026-10-19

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
| P04-R004 | [ADR-0028](decisions/ADR-0028-long-running-job-contract.md) is `Deferred`: a *revisioned* job contract needs Phase 10A's canonical revision and Phase 10B's job capture | All three standing constraints hold until acceptance in Phase 10B. Constraint 3 refuses streaming, progress, cancellation, multi-project A/B and a shared render request/result as **task selections**, so that work does not proceed under another name |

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
| P05-R002 | The exit gate's observation bullet claimed that observation changes no semantic project digest, and that digest is defined only in Phase 10D; the clause is carried, not claimed. ADR-0027 clause 2 already keeps every observation field out of the serialized project. | Phase 10D, when it defines the semantic project digest: its digest test holds that opening, closing or saturating an observation changes no digest, before the digest is used for round-trip or migration checks. Fails closed: no digest exists to misreport |
| P05-R001 | The smoothing policy of a lowered level, owned by the first lowering that maps V1's *amplifier* level onto a V2 parameter, or first writes a V2 amplitude dynamically. **Half decided by `P08-S001`**: the mix channel's fader is the first dynamic write to a V2 amplitude and declares `Smoothing::None`, because V1 applies the instrument fader as one gain per block in `mix_channel_busses` and never ramps it (`SOUND-INV-031`). The amplifier-level half still binds the first slice that maps V1's amplifier level. | Every declared `Smoothing` is `None`, so a write is a step. That is V1 parity for the one quantum-rate control V2 has: the lowerer maps V1's *oscillator* level onto the V2 amplitude as a static base (`lowering/graph.rs`), and V1's oscillator applies that level unsmoothed (`synth_modules/src/oscillator.rs`, `effective_level`). The control V1 does de-zipper — a linear ramp per block landing exactly on the target — is its *amplifier* level (`synth_modules/src/amplifier.rs`), which the lowerer refuses unless unity because V2's amplifier has no level of its own. The decision the user took on 2026-09-05 is therefore: no declared policy changes now; the parameter that first receives V1's amplifier level, or the first dynamic write to a V2 amplitude, decides its `Smoothing` against V1's per-block ramp with an A/B to measure. Fails closed: nothing is silently ramped. The mechanism is built and mutation-verified (`P05-S007b`), so the decision is a one-line declaration change. An independent read corrected this row's first form, which named the oscillator's own lowering as the trigger — a point already passed |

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
| P06-R002 | The exit gate's seventh bullet claimed that note identity routes expression across a **plan recompilation**; the runtime resolves a stale identity as foreign to its new table (ADR-0047 clause 8, `an_identity_from_another_table_is_not_an_orphan`) and routes nothing, and a live note surviving a recompilation has no consumer before Phase 9's live host | Binds Phase 9, with ADR-0050 clause 8's redemption of a live note across an activation, to route or refuse such a note by a stated rule rather than by the table's refusal alone |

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
10B. P05-R001 still blocks nonunity amplifier-level lowering. The first consumer
of an uncarried saved effect, port, script, note-lifetime rule or modulation law
must establish its fidelity disposition before lifting its diagnostic.

## Phase 8 residual obligations

| ID | Residual | Pull-forward rule |
|---|---|---|
| P08-R001 | Oversampling and rate islands remain unbuilt; saved nonunity oversampling is diagnosed and excludes a parity verdict. | The first Sound Core rate-extension slice, before any nonunity-rate node or saved oversampling consumer, must define rate conversion, history and composed latency and qualify them. Phase 9 inherits this before such an expansion. |
| P08-R002 | Saved multiple terminals, module-input fan-in, implicit cyclic feedback, additional distortion/delay modes and tempo-following delay time remain refused by name. | The first lowering slice for each named route must define its law, explicit graph representation and a same-input V1 oracle before lifting that refusal. Native fan-in and explicit shared feedback already exist; no saved feedback boundary is inferred. |

## Phase 9 — active

### Selected software completion — 2026-10-18

The maintainer subsequently requested completion of the six remaining software
outcomes in the [completion register](reviews/phase-9-six-point-software-completion.md).
The [approved mixed application boundary](decisions/ADR-0088-experimental-mixed-application-boundary.md)
records explicit maintainer approval of the exact default-off feature on 2026-10-18.
The [backend instrumentation proposal](reviews/phase-9-backend-instrumentation-proposal.md)
adds no unsafe code and keeps the existing physical-qualification gate.

The [observer delivery](reviews/phase-9-observer-delivery-review.md) completes
the selected compiled-application observer lifecycle and the concrete backend
instrumentation proposal. The [mixed continuation delivery](reviews/phase-9-mixed-continuation-delivery-review.md)
adds fixed-native plan changes retaining the actual live authorities and source
frontiers through transport, loops and failure custody. Authored note mapping
under ADR-0091 adds isolated logical reindexing, actual authority preservation and
explicit changed-program reset. The separately selected software mixed application
under ADR-0092 adds saved-project playback, two Arrival software sources, owning
transport and replacements, observed GUI/MCP plan publication and cold retirement
accounting. The [real producer load delivery](reviews/phase-9-producer-load-review.md)
under ADR-0093 adds actual parameter-only authored programs and internal Delay
clear records, concurrent six-class occupancy/refusal controls and an opt-in
calibration runner. All six selected software outcomes are complete within their
recorded boundaries; production selection and physical qualification remain open.
No physical/native teardown qualification or unsafe backend implementation is claimed.

The maintainer selected five software outcomes: combined compiled/live transport,
loops and replacement; structural sounding-state migration and observer handoff;
overload and identity endurance controls; audible GUI/MCP revision publication
coordinated with Phase 10A; and synthetic replacement-clock investigation plus
physical-probe preparation. Work proceeds in bounded, independently reviewed
slices. Physical qualification, production capacity selection and new unsafe
backend access keep their existing gates. The first slice adds owned-fixture
clock observability controls under ADR-0022, permanent plan/store identity exhaustion refusal
and [observation handoff](decisions/ADR-0084-observation-tap-handoff.md).
Later slices add ADR-0022's synthetic affine-interval investigation and
[identity/credit churn controls](specs/spec-host-profile-and-render-limits.md#finite-identity-endurance-controls),
with a production-calibration readiness method. Final six-share selection stays
blocked on representative production workloads, cost evidence and simultaneous
partition selection; the new periodic consumers establish software mechanisms.
Normal sessions now expose passive observations, and
[global structural continuation](decisions/ADR-0085-stable-voice-global-structural-continuation.md)
retains unchanged physical voices. Running replacements now coordinate observer
handoff after sound commits, including successor taps during reset fades.
[Native voice storage relocation](decisions/ADR-0087-native-voice-storage-relocation.md)
now retains an unchanged logical voice program through physical storage changes. Stopped
reset and compatible migration
now hand observation over after sound installs. Sound refusal and cancellation
leave the store untouched; idle time creates no synthetic tap samples. The mixed
wrapper adds explicit running reset with a compiled Stop at the fade's end,
checked against ordinary-owner twins and boundary refusals under ADR-0081.
[Observed plan publication](decisions/ADR-0086-observed-v2-plan-publication.md)
connects the GUI badge and MCP through one callback-confirmed view. Canonical project revision
still requires Phase 0B/10A's single authority; a session-local publication must
not claim to discharge that dependency.

[ADR-0036](decisions/ADR-0036-audio-device-and-input-lifecycle.md) and
[ADR-0024](decisions/ADR-0024-recording-take-and-commit-semantics.md) are `Accepted`.
Their current contracts are [host I/O lifecycle](specs/spec-host-io-lifecycle.md)
and [recording takes and commit](specs/spec-recording-takes-and-commit.md), with
capture budgets in the [host profile](specs/spec-host-profile-and-render-limits.md#recording).
P09-S001 builds the stopped-only simulated output coordinator; its bounded
conformance and remaining checks are recorded in the
[host I/O specification](specs/spec-host-io-lifecycle.md#conformance-tests).

P09-S002 builds complete typed recording configuration and the serialized
reservation/retained-result fixture under TAKE-INV-001 and TAKE-INV-006. Its
checked byte layout, separate finalization reserves, retained quality and
remaining consumer gates are recorded in the
[recording specification](specs/spec-recording-takes-and-commit.md#conformance-tests).
P09-S003 adds typed exact-input note recording against synthetic ordered
boundaries: immutable arm context, checked source ordering, FIFO note/pedal
pairing, retained timing and bounded finalization under TAKE-INV-001/002. Its
serial publisher uses explicit zero lateness and S002's reservations; supplied
audition traces do not affect capture. The recording specification records the
bounded checks and the remaining consumer gates.

P09-S004 adds finite certified note projection under TAKE-INV-004: exhaustive
tick-table admission, nearest-tick selection, optional start quantization and
explicit whole-result refusals against the retained context. Its bounded
checks and remaining consumer gates are in the
[recording specification](specs/spec-recording-takes-and-commit.md#conformance-tests).
P09-S005 connects the simulated output generation to retained exact-input note
capture: loss closes admission, freezes the acknowledged capture frontier and
waits for source/backend fences without another callback. Reconnection retains
unresolved results and does not resume capture. Its bounded checks and remaining
consumer gates are in the
[host I/O specification](specs/spec-host-io-lifecycle.md#conformance-tests).
P09-S006 adds a bounded serial lane for ordered capture start/end boundaries,
with source-fence waiting and explicit cancellation after host loss. Its checks
and remaining audible-transport scope are recorded in the
[recording specification](specs/spec-recording-takes-and-commit.md#conformance-tests).
ADR-0069 adds the bounded simulated input lifecycle and independent-clock merger below.
Physical adapters, qualified concurrent worker bounds, and monitoring
retain their IO-INV-004/005 gates.
Concurrent backend fences, physical held-note swaps, production hardware timing and project
transactions retain their named first-consumer gates.

### Direction — Phase 9A engine gate

On 2026-09-29 the user chose to finish the simulated live engine before physical
verification. [ADR-0076](decisions/ADR-0076-phase-9a-engine-gate-and-mixed-producer-deferral.md)
adds the intermediate [Phase 9A engine gate](master-plan.md#phase-9a-engine-gate)
and defers mixed-producer activation to Phase 9's exit. Physical timing, loopback,
macOS and Windows evidence also remain exit work. Phase 11 may begin after 9A;
Phase 12 needs the full exit.

The 2026-09-29 audit of the [9A gate](master-plan.md#phase-9a-engine-gate) against code and
tests found no item fully met; items 7, 8 and 11 were then restated. The state is:

| # | Item | State | Gap |
|---|---|---|---|
| 1 | V2 selectable live; mixed stream refused | Met | `v2-lowering` builds a V2 toggle around the V1 processor (`lowering::app` tests); the toggle is build-verified |
| 2 | Structural edit is one whole plan | Met in harness | A structural graph edit sounds exactly as its plan prepared alone; no saved-project edit yet |
| 3 | Failed compile keeps previous plan | Met | `failed_compile_and_refused_candidate_keep_the_active_plan_sounding` compares audio |
| 4 | No allocation or lock on audio thread | Met | `live_allocation` counts live ingress, parameters, swap and prepared-plan handoff; locks by the `render_loop_purity` scan |
| 5 | Disconnect, buffer-size and rate changes | Met | `device_reconfigured` quiesces visibly and recovers through a permitted preparation (`host_lifecycle`) |
| 6 | Independent clocks, sustained monitoring | Met | Slow clock with stalled worker and beyond-bound drift in `audio_input`; threaded harness has no drift |
| 7 | Simulated live events and recording | Met as restated | Persistent asset and commit are Phase 10 work outside 9A |
| 8 | Boundary ordering | Met | `ordered::boundaries` covers panic and sustain at a wrap; segmentation holds no pedal state, sealing derives it from the initial snapshot and admitted input; harness clicks keep their beat across a wrap |
| 9 | Observers cannot alter audio | Met | `live_observation`: no store, a draining subscriber thread or a stalled one leave audio identical and never block |
| 10 | Off-thread reclamation under saturation in the bounded simulated owner | Met for that owner; native backend teardown remains separately qualified | `saturated_reclamation_across_threads_never_moves_destruction_onto_the_callback` |
| 11 | Active-plan acknowledgement matches audio | Met in harness | Harness acknowledgement follows refusals and failed compiles and flags a failed callback |
| 12 | ADR-0054 reselection and P03-R004 | Met for song playback | EVD-0025 selects the compiled and session partition; no live ingress, so P03-R004 is not reached |

Live-editing stage 1 is built. Stage 2 now also has an isolated compiled-only
application reset under [ADR-0082](decisions/ADR-0082-running-compiled-plan-reset.md)
with a fresh owner and Q-frame crossfade; its software checks
cover late refusal, retained Pause and interrupted custody. The
[running-reset specification](specs/spec-host-io-lifecycle.md#experimental-running-compiled-reset)
records the scope and provisional cold timeline bound. Stage 3 now has a bounded
[native sounding-voice consumer](decisions/ADR-0083-native-compiled-voice-continuation.md):
identical layout and complete note program, with only non-voice Trim base edits.
It retains the actual DSP, identity table and authoritative minter. General
structural/mixed/live voice migration, aggregate transition capacity and production
qualification remain open.

Next for Phase 9, in this order:

1. Done: items 7, 8 and 11 now require only the V2 side (in-memory take, intent at boundaries,
   active-plan acknowledgement); the table's gaps for them are read against that text.
2. Done: test gaps in items 3, 4, 6 and 10 are closed.
3. Done: item 8's loop-boundary panic, sustain, count-in and metronome tests.
4. Done: item 5's device-initiated buffer-size and rate changes with diagnostics and re-prepare.
5. Done: items 2 and 11 in the harness, whose mailbox stays outside V2's dependency allowlist, and item 9 through
   a live-host observation path with a cross-thread subscriber.
6. Item 12, then item 1, under [ADR-0077](decisions/ADR-0077-experimental-v2-song-playback-in-the-application.md):
   expose whole-project lowering as a plan and events, build the capacity-gated V2 song engine under
   `src/lowering/`, reselect the song-playback partition in an EVD, then wire the application.
   Done: `lower_project` and the capacity-gated `lowering::live` engine, whose playback equals the offline
   render one quantum after the play boundary; [EVD-0025](evidence/phase-09/EVD-0025-song-playback-partition.md)
   qualifies the song-playback partition, so item 12 is met for it and the gate is open; the application
   switch and its toggle are wired behind `v2-lowering`.
   The application now notices command-published instrument snapshot edits, including MCP
   volume changes that leave the graph version unchanged. Reconciliation mirrors the current
   instrument settings even while muted, so later GUI edits, undo and unmute use their current
   values. These revisions detect change; they do not bind one atomic `ProjectFile` to a plan
   or replace a canonical project revision.
   The V2 application switch now binds a SHA-256 digest of the serialized instrument, song and
   global fields passed to lowering to each successful install sequence. Its GUI badge exposes
   that digest only after the matching plan completes an unmuted callback; deferred edits and
   refused installs cannot relabel the audible plan. This is a session-local lowering-input
   identity, not a bitwise identity for non-finite raw floats, an atomic project revision or
   MCP publication, so the full exit requirement for GUI/MCP revision matching remains open.
7. Done: [REV-P09A](reviews/phase-09a-exit-review.md) accepts the 9A gate. Phase 9's exit remains open.

### Selected work — concurrent live host and duplex capture

The five selected steps extend the simulated sessions with concurrent plan publication,
note recording across resets, independent PCM owners, a Linux duplex candidate and timing/load probes.
[ADR-0074](decisions/ADR-0074-concurrent-live-host-and-duplex-capture.md) defines their ownership boundary.
Steps 1–4 are implemented in the experimental host and passed the complete repository gate and independent review.
Step 5 adds backend latency probes, software loopback and identity/concurrency endurance tests;
physical round-trip calibration and the complete production producer partition remain qualification gates.
[EVD-0024](evidence/phase-09/EVD-0024-live-capacity-qualification.md) adds a controlled
real-producer capacity matrix. Its component probes pass, but the coverage audit does not qualify
production capacity. Later experimental work adds mixed playback/live ownership and same-stream
transport, and ADR-0093 adds the two missing executable load consumers.
[ADR-0094](decisions/ADR-0094-software-mixed-recording-and-monitoring.md) adds common
software-note capture and master-tap ownership. The
[combined application load controls](reviews/phase-9-mixed-application-load-review.md)
add bounded recording/monitoring, replacement and overload replay.
[ADR-0095](decisions/ADR-0095-experimental-mono-mixed-application-output.md) adds functional Mono
output to the software mixed application; isolated compiled admission stays Stereo. Full production host admission,
native PCM endpoint wiring, representative workloads and CPU-cost qualification remain open. All six
shares, release holds and ingress depths retain their provisional status.
[ADR-0096](decisions/ADR-0096-experimental-mixed-pcm-custody.md) adds the bounded software PCM
attachment; [ADR-0097](decisions/ADR-0097-mixed-pcm-nominal-rate-pairs.md) extends
its bounded monitor to all sixteen nominal rate pairs. Native input selection and canonical assets remain separate.
The [PCM recovery controls](reviews/phase-9-mixed-pcm-recovery-review.md) exercise
fresh monitoring after bounded delivery interruptions; physical recovery latency remains unqualified.
No physical loopback is connected.
On 2026-10-12, Linux enumerated an Akai MPK mini Play mk3 as ALSA sequencer
client 24, port 0 (`09e8:0050`). Enumeration alone supplies no F10 paired
reference, F11 clock bridge, or arrival-uncertainty result. The maintainer chose
to defer macOS and Windows physical V2 qualification; the current Phase 9 exit
gate has not yet been amended to reflect that scope choice.

### Deferred design work — mixed producer activation

#### Selected work — saved-project combined host and capacity readiness

The pinned saved project now runs through the serial two-source host in Stereo
and Mono at 64-frame callbacks and 44,100/48,000/96,000/192,000 Hz. The user-selected
terminal half-sum is built under
[ADR-0080](decisions/ADR-0080-explicit-terminal-mono-fold.md): explicit fixed ports,
a pre-fold stereo master tap and a diagnostic excluding stereo V1 parity.
The complete repository gate and independent Claude implementation/method reviews passed.

[EVD-0026](evidence/phase-09/EVD-0026-combined-host-capacity-selection.md#results)
and the fresh [EVD-0027 Mono result](evidence/phase-09/EVD-0027-mono-mixed-host-capacity-selection.md#results)
complete the bounded serial experiments. Both first collections passed all
reference/selected runs with stable capacities, zero callback heap activity,
complete sound/raw custody and raw maxima within the predeclared budget. Mono's
reviewed implementation/method freeze is `836b7527`; each record retains its
exact source, limitations and external raw-trace location.

[ADR-0081](decisions/ADR-0081-combined-host-software-boundary.md) accepts the bound,
default-off combined software host; [ADR-0079](decisions/ADR-0079-mixed-host-raw-capture-interruption.md)
now owns the library raw-first and raw-only interruption rule. The common route
keeps source identity separate from raw IDs and sound occurrence handles.

The [continuous saved-project control](../../crates/synth_engine_v2/tests/support/continuous_saved_host.rs)
keeps one audio worker on an independent software callback clock while two sources
and control roll publication forward. Across four rates, Stereo/Mono and three
partitions, audio and receipts match the unguarded serial oracle, with and without
held-note reset, compiled seek and blocked retirement. Opaque sound and actually
queued raw proofs cross a bounded latest-value channel; missing strict coverage
latches silence and complete joined custody. Missed reset offers return their
owner for explicit rearming. This is a 1,024-frame maximum-block functional
profile, not EVD-0026/27 capacity or physical cadence qualification. Strict
promised-prefix mode does not replace tolerant peer fencing or raw-only late
interruption.

On 2026-10-17 the maintainer deferred complete capacity reselection until the
production-enablement qualification. Development keeps the current provisional
limits and overload/protected-release rules; capacities change during owner
preparation, never through callback buffer growth. This does not waive ADR-0054,
P03-R004 or accept production mixed ingress.

Linux preparation now supplies passive `v2_cpal_output inspect <input> <output>`
configuration reports, with no streams started. The shared duplex format checks
retain exact refusals; advertised ranges are not negotiated timing evidence.
Duplex also accepts explicit `--format i16|i32|f32` and `--repeat-default` (stop/join
and prepare again at the current device defaults). Omitted options retain the
default formats and alternate-rate attempt. Repeating defaults does not pin a
rate across a device/default change or qualify requested rate changes.
The 2026-10-17 ALSA inspection found the built-in analog input defaults to I24,
which the harness refuses, while both endpoints advertise I16 stereo at 48 kHz.
Only virtual MIDI ports were enumerated; a physical loopback/reference connection
is unconfirmed. The inspection is a readiness diagnostic, not an EVD result.

The [2026-10-17 Linux clock diagnostic](evidence/phase-03/EVD-0016-host-time-mapping.md)
now checks the physical direct ALSA endpoints at 256 frames. Over 10,000 callbacks
and 2,579 bridges per direction have no backwards callback steps, backend errors
or lost probe records. The current mapping still fails F4 at 642 combined
uncertainty frames versus `Q = 64`. This timestamp-only run stores no PCM and
does not exercise the separate engine/monitoring path or measure round-trip latency.

The maintainer selected combined-host integration and live editing on 2026-10-17.
The [migration experiment](specs/spec-host-io-lifecycle.md#experimental-compatible-global-state-readmission)
adds opt-in stopped-session DSP migration; the mixed host separately checks
fresh edited-plan reset with raw custody retained. The maintainer approved
compatible paused-position preservation on 2026-10-17. The application now waits
for acknowledged pause and uses a single owning replacement lane for eligible
authored non-voice nodes, retaining position and compatible instrument-instance,
channel, bus and global state. Exact scope/tag matching prevents cross-scope
inheritance. Per-node history owners move without copying delay payloads in the
callback. A session-local authoritative lineage fence prevents coalesced
same-ID deletion/recreation from inheriting state; it is not canonical identity.
Isolated stopped compiled notes retire explicitly with the old owner; mixed or
external ingress obligations retain refusal. Saved voice, insert and bus projects
resume later onsets audibly, with fresh voice state and crossing notes cut by
the existing activation law. Partial carry, rendered identity, repeated edits,
atomic preflight, lineage changes and retirement have executable controls.
Modulated/scripted graphs and changed native kernel configuration remain outside
the paused migration consumer. Unsupported paused edits explicitly restart.
The application now also prepares isolated compiled-only running resets with a
fresh generation, epoch and table at a future boundary. A Q-frame crossfade
retires the old owner; crossing notes are cut and later onsets use the new plan.
Compile, preparation or late refusal keeps the old sound and metadata. A newer
edit supersedes a declined older attempt, and Pause intent survives collection
unless a later Play cancels it. Explicit Stop/disable retire both fading owners
without another old callback. ADR-0082 retains these reset semantics.
[ADR-0083](decisions/ADR-0083-native-compiled-voice-continuation.md) adds the bounded
native sounding-voice consumer: master Trim edits preserve actual DSP and note
identity when the complete program/layout is unchanged; other running edits use
reset. Saved voice, insert and return projects, repeated edits and lineage
cancellation have executable controls. The complete repository gate, affected
repair checks and independent Claude reviews passed. ADR-0010 and ADR-0048 remain
Proposed for general migration/rebuild. ADR-0087 now covers native voice storage
relocation with an unchanged native voice program. ADR-0091 adds stable authored
logical note reindexing in the isolated session. Changed voice meaning selects
explicit reset; structural mixed/live migration remains outside these consumers.
No production or physical timing gate is lifted.
The legacy Song bus allocator saturates its `u16` counter and can reissue its
maximum ID. V2 refuses bus IDs at or above 256 before migration preparation;
repairing the general V1 allocator remains separate work. MCP `set_song` also
retains old engine-side return-effect chains, which a later reused bus ID can
expose. The lineage fence prevents old DSP-state transfer but does not fix that
existing stored-state defect. Atomic Song/engine mutation remains Phase 10B
work; no concurrent project-transaction fidelity is claimed here.

The [replacement clock candidate](decisions/ADR-0022-hardware-time-mapping.md#replacement-candidate-frame--2026-10-17)
now has owned-fixture observability controls in the fast documentation gate.
The next timing action is the isolated backend instrumentation decision;
no replacement timing estimator is accepted.
Physical adapter/reference and loopback controls still need their hardware.
Complete capacity reselection and representative endurance remain owed before
production enablement. Other project populations, isolated compiled
mono-device admission and unavailable authored-runtime/internal publishers retain
their separate gates. Phase 9 remains
open. The older DRAFT below remains unaccepted as a whole; ADR-0081 owns the bound
software law, and production mixed refusals remain in force.

#### Transfer checkpoint — 2026-10-16

The following files are being committed only to carry unfinished Phase 9 work to
another computer. They are not verified as Phase 9 evidence. Treat their
contents as unaccepted work in progress, as if they were still uncommitted:
they do not establish an EVD-0026 result, a mixed-host capacity selection, a
production contract, or a Phase 9 acceptance claim.

- `crates/pertylizer/src/lowering/graph.rs` and `render.rs` contain an unfinished
  private mixed lowering route.
- `crates/pertylizer/src/lowering/tests/evd_0026.rs` and
  `crates/synth_engine_v2/tests/support/instrument_inserts.rs` carried unfinished
  saved-project graph transcription and comparison checks. The selected work above
  now connects the transcription to the two-source host's functional controls.
- `plans/v2/decisions/DRAFT-mixed-producer-combined-host-law.md` remains a working
  draft, not an accepted ADR or contract amendment.

Before relying on any of this work, finish the implementation and evidence,
review the entire checkpoint diff, and run the required gates. Keep the existing
mixed-production refusals in force until their acceptance conditions are met.

ADR-0076 deferred this work to Phase 9's exit on 2026-09-29. The record below
retains that earlier rehearsal state; the selected work above owns the next actions.

[ADR-0075](decisions/ADR-0075-mixed-producer-activation-ownership.md) frames the
possible mixed-producer activation boundary. It is now `Deferred`: target ownership,
scoped catch-up, split identity custody, release-hold redemption, command
order, owner lifetime and capacity all need the ADR's acceptance evidence,
a tested combined host and explicit contract amendments before the current
refusals can be lifted. A candidate first slice is an
isolated audio-owned live ingress with source/result/held-cell credits and
protected releases.
The existing exclusive `LiveInputStream` now preflights held-cell credit against
pending key releases, sustain and Stop ordering. Source queue and result credit
still follow ADR-0073's terminal overload policy; the proposed protected-release
contract and combined host remain unbuilt.
The concrete simulated source now validates mapped time and source order before
queue custody. A terminal refusal retains its original and reason across the
producer/inbox handoff; the raw owner keeps a separate quality fault when an
earlier discontinuity already owns the primary reason. This establishes the
producer order prerequisite but grants no capacity or protected-release credit.
The concrete driver now uses producer-owned attempt IDs and non-cloneable retry
tokens. A full-ring retry cannot be exchanged for a fresh equal-valued attempt;
the producer retains the original if the token is lost, and terminal retirement
reports it while preserving any earlier source fault. The main thread services
source rings while producer workers retry to a bounded deadline. Successful
queue pushes receive distinct IDs even for equal-valued observations. This
establishes the source custody prerequisite, while the combined credit and same-key FIFO
ledger remain open.
The concrete bridge now reports whether raw admission also queued an audition
packet. A failed audition commit has no packet despite its accepted raw ID;
a later raw-trace attachment fault retains the queued packet. Source service
and the Linux driver carry this distinction beside the source queue ID. It
does not grant a protected release or a model receipt.
Audition preflight `Full` and `IdentityExhausted` after source queue custody
now retain a separate pre-raw terminal fault with the original in Core V2.
An earlier producer fault and a prior peer interruption keep their own
records, and the host reports any attribution error beside the original
preflight reason. Later queued packets after the halt return identified
`State` refusals. The ledger and combined credit remain open.
Raw input admission `Full` and `IdentityExhausted` keep their prior quality
policy; this addition covers audition preflight refusals.
Failed registration of a producer's pre-source-ring fault now reports the
producer's original reason and the Core V2 attribution error separately.
An independent design read found that merger forwarding cannot recycle ingress
hold or tracker credit: another source's earlier mapped-time onset can execute
before that release. The two-source ingress regression now runs in the workspace
gate and proves the consumer ordering and hold refusal. A combined admission
ledger, worst-case tracker-reserve bound and protected release service remain
open. Separate recorder-only fixtures prove pointwise tracker-full and
capture-reserve refusals when a second source's earlier onset precedes the
first source's later release; exact reverse publication refuses `PastBoundary`.
The combined host still needs one shared charge and a positive-receipt proof
across both consumers.
The off-thread target binding owns its validated plan, one admitted compiled
stream and one live note slot. It accepts disjoint voice-instance targets and
refuses shared nodes or compiled writers outside note targets. A constructor
now consumes that binding and prepares separate compiled and live identity
range owners with one table identity and stream epoch. Tests cover both
producer orders and cross-range release refusal. These owners expose no
production mixed ingress, rendering or activation; the existing refusals remain
in force. The private owner now has test-only mixed note offers.
The next source-bridge rehearsal must be V2-local: the concrete Linux-example
source rings cannot call those crate-private test-only offers. ADR-0075 now
requires a modeled two-source ring, one shared charge and a same-key FIFO with
separate raw-recorder and ingress dispositions before a combined receipt can
be claimed. The first V2-local test model now exercises bounded source
rings, one shared tracker/ingress/result/ledger charge, exact retry retirement,
same-key accepted/refused FIFO, release reservations through the source FIFO,
and dual-consumer settlement before credit reuse. A release behind an earlier
onset retry retains its original input in a source-local cell; while that cell
is occupied, a new onset or release offer causes a terminal `Order` result
instead of passing it. One host-wide fault cell retains the source, original
and exact first reason for terminal `Order`, uncharged `NoCredit` or release
identity exhaustion. The proposed recovery rule uses the stored copy; this
test model cannot prevent reuse of the identical original returned with the
first error. Later `Halted(original)` values remain caller-owned for joined
recovery. The model then halts onset and release offers from both sources.
A read-only onset preflight preserves the credit-settlement checks
without issuing a refused packet.
Ordinary packets have only a preflight; their refusal law remains open.
Retiring that retry retains a bounded same-key tombstone, so its later release
cannot end a newer occurrence. Its consumers are still fake. Joined teardown
after a terminal fault remains open. Raw occupancy, frontiers, capture reserve,
the real recorder and the mixed renderer remain to be connected. It does not yet
produce a combined consumer outcome or qualify protected-release service.
The actual simulated raw-input owner now preallocates a held-key ledger and
reserves raw cells for matched releases and frontiers. Its terminal refusal
still quiesces that source. The modeled source ring has no shared charge with
these real raw cells, the recorder or mixed ingress, so this is a local safety
gate rather than Phase 9 host acceptance.
The raw owner has a read-only admission preflight using the same plan as its
offer; it grants no reservation across a source-ring handoff.
A V2-local bridge probe now drains modeled onset and release packets from two
sources and offers their retained payloads to actual raw-input owners and the
note recorder. It checks source and payload custody, repeated-key recorder
pairing, and retained raw input IDs. The raw owner and recorder are parallel
test sinks. The probe has no real source-ring handoff, raw `InputReceipt`
settlement, combined result or mixed ingress. Model raw, result and ledger
credits stay held.
The actual serial `InputCaptureSession` now retains each raw release's
`matched_onset` in its `InputReceipt`. A two-source test compares that typed
raw link with the recorder occurrence carried by the same delivered receipt,
including repeated keys. Separate standalone and serial-session device-loss
tests show that cancelled raw receipts retain the admission-time link. These
tests join identities for delivered pairs in the serial fixture but do not
charge the modeled source ring or mixed ingress.
The concrete host connection remains open.
The two-source model now drains three queued onsets and their same-key
releases into an actual serial input/capture owner. The fixture invokes the
model's receipt-checked tracker settlement for each release. It binds raw
onset IDs and requires both delivered receipts to link the release to its
onset and one recorder occurrence before returning credit. Swapped or
cancelled release receipts are refused without returning tracker
credit. A fixed-generation, per-source serial watermark refuses replay of a
raw onset ID even after its model entry is reaped; reconnect is outside this
fixture. The separate fake-consumer settlement refuses entries bound to a raw
onset ID.
The model already returned ingress credit for its modeled refusal at source
service. Result and ledger credits stay charged; this serial raw/recorder
probe has no actual mixed-ingress offer or concrete source-ring handoff.
It has no concrete shared raw-capacity charge.
The modeled queue now also offers its three onsets to the private test-only
mixed owner beside the serial raw/recorder owner. It forwards each queued
key and velocity and retains the source-to-identity association in its ledger;
the private owner has no source field. Two onsets get live identities. The
third receives `Dropped(Hold)` after raw acceptance, which the model records,
and its release still reaches the recorder. A fault in the next audio quantum
classifies exact onset/release edges and redemption flags for the two accepted
identities at teardown. All three raw/recorder pairs still deliver and capture
completes. The model retains accepted ingress credits, result cells and ledger
entries because the private owner gives no per-occurrence outcome after the
fault and the fixture has no joined redemption rule. It uses direct offers
from modeled queues and has no concrete shared raw-capacity charge or production
mixed offer.
The raw owner now exposes typed read-only occupancy, matched-release
reservations and configured capacity. The two-source model charges a pending
raw onset and its future release before queue custody. Ordinary packets also
claim pending raw cells. Actual offers convert pending charges to occupied cells;
the model compares its pressure with the raw owner's snapshot after batches of
onsets, releases, frontiers and receipts. At eight cells, both preflights refuse
an onset when retained onsets or ordinary packets exhaust protected capacity;
retiring a pending ring retry returns its modeled raw charge. This is a model
of shared capacity for the tested running owners, not an atomic
charge held by the concrete source ring or raw owner. An atomic capacity
handoff and joined host result remain open.
The concrete example source inboxes now have a two-source receipt-link test.
It retains each accepted `SourceQueueId` and the raw `InputEventId` returned
when that packet leaves the ring, then matches the latter to delivered raw
receipts and recorder publications. Same-key releases on one source redeem its
onsets in FIFO order; the other source's same key stays separate. The fixture
uses serial producers and has no atomic shared capacity charge or mixed-ingress
offer, so the combined host acceptance gate remains open.
The concrete source packet now retains the producer-validated nominal engine
time through queue custody and retry. Source and managed-host service expose
the paired `SourceQueueStamp` beside each raw offer result; it contains the
`SourceQueueId` and mapped `SampleTime`. A pre-ring failure has no stamp. The
Linux driver reports the mapped time, and the two-source raw-receipt fixture
checks both source clocks. Raw capture still drains each source prefix
independently.
The service callback now returns `SourceHandoff`: the checked queue stamp and
the exact queued `InputObservation` beside its raw offer result. The two-source
fixture joins that original to the delivered raw receipt; an owned full-ring
retry and raw refusals preserve it. Pre-ring faults have no queued handoff.
This supplies source payload custody for a future mixed lane but adds no mixed
staging, shared charge or combined outcome.

The raw owner now exposes `matched_onset(id)` while an accepted raw cell is
retained. A concrete source-inbox test pairs queued originals with raw IDs and
reads repeated-key FIFO release links before any raw receipt is available.
An unmatched release returns `None`; an ID whose core raw cell is absent
returns `ReceiptOwner`, and a foreign generation returns `Stale`. The link must
be read at raw admission before that cell is reaped; a host may later retain a
receipt after reaping. The lookup grants no reservation or combined receipt.

A V2-local raw-to-stage bridge now offers each note to an actual raw owner per
source, reads `matched_onset` at raw admission and carries that link with the
source original and mapped time into the bounded stage. A release reaches its
staged occurrence only through the raw owner's same-key FIFO link, including a
repeated key on one source. Stage-selected packets feed the private mixed
command ring in both producer orders; a combined result reports acceptance only
after raw admission, stage credit and the matching audio-side result are all
positive. A raw refusal never reaches the stage. A lane refusal after raw
acceptance retains that raw handoff exactly: stage credit shortage, a release
whose raw onset the stage refused, an unmatched raw release and an ordinary
packet each have a distinct reason. When mixed ingress refuses a staged onset,
its raw-linked release is still accepted by raw and leaves the stage, but it is
not offered to mixed ingress; its combined result carries the onset refusal. A
two-hold fixture drops a repeated key's second onset, releases the first one
normally, and reuses the returned hold for a later onset. Joined teardown now
collects the stopped mixed owner and accounts for every outstanding bridge
charge exactly once: each unoffered stage packet returns its raw handoff, each
release reservation names its raw onset, and each retained onset result is
either a refusal or an identity found in exactly one of the owner's queued
edges, faulted-callback journal or sounding set. Tests cover a pending owner
and a fault after ingress in both producer orders. Teardown returns the raw
owners and a ledger of every raw ID issued to the bridge. Ending both raw
connections settles each such ID, including lane-refused packets and
frontiers, with exactly one cancelled receipt carrying its admission-time link;
each owner's tick-0 frontier from `prepare` settles separately. The same bridge
now also runs over the raw inputs of an actual serial `InputCaptureSession`.
After mixed teardown, the session publishes: every raw ID the bridge issued has
exactly one delivered receipt with its admission link, capture completes, and
each note's onset and release receipts name one recorder occurrence. The onset
that mixed ingress refused is still recorded and paired, so the two consumers'
outcomes are joined per occurrence.
On 2026-09-28 the user selected split outcomes over one atomic shared charge:
raw capture is never refused for a mixed-lane or mixed-ingress shortage, and a
combined positive outcome needs raw admission, stage credit and a positive
audio result. A falsifier fixture keeps one source silent until its lane is
full; the other source's further onset and its release are still recorded and
paired while the lane refuses them, and mixed ingress accepts the staged note
once the silent source advances. The bridge has no concrete source ring or refund authority.

A separate V2-local bounded stage model now gives each of two sources packet
cells and reserves one future release cell with each admitted onset. An empty
peer can publish a strictly later frontier even when the other source is full;
repeated frontiers behind queued packets coalesce without spending packet
cells. Tests hold a waiting onset at the peer's equal-time frontier, select an
earlier peer onset and release, then select the waiting onset after the peer
advances. The strict empty-peer rule applies even if source rank would put the
waiting packet first in an equal-time tie. A frontier between queued packets
does not close an equal-time packet. This stage-capacity and ordering model has
no concrete source-ring or raw-owner charge, ordinary-packet disposition,
refund authority, joined fault teardown or production mixed offer.

The bounded stage now also drives the private audio-owned mixed command/result
ring in a two-source test. With either compiled/live producer order, it feeds
the earlier onset and its matched release before the waiting onset, then
releases that onset; each actual audio result accepts the staged request and
echoes its occurrence origin. This joins stage ordering to mixed ingress
results, but still uses synthetic stage packets and bypasses raw input,
the concrete source rings, recorder and combined admission.

ADR-0075 records why raw service must not wait for a mixed-time peer frontier:
the recorder needs far-ahead source frontiers to release its own bounded cells.
A separate bounded mixed staging and result path remains open.
An independent design read rejected a merger-only shared counter as sufficient
mixed admission. A V2-local counterexample gives source A an onset at sample 150
and source B one at 140: both raw owners accept, and the modeled shared credits
remain available, but mixed ingress refuses B with `NonMonotoneStamp` after A's
offer. Mixed offers need mapped-time ordering and an audio-side result path before
a combined positive onset outcome can be promised. Holding a popped onset while
waiting for tracker credit can also block its own release and frontier behind
it. Source-local release reservation, audition release credit, terminal refusal
custody and consumer-specific settlement remain required parts of the design.
The private mixed owner now rehearses an audio-side result path behind
`simulated-ingress`. Arm preallocates one command ring and one result ring at
the registered ingress queue depth. Control submits an exact onset or release
request with a command ID; explicit audio service returns its actual identity
or refusal with the original request. A reserved result slot remains charged
until collection, and owner collection refuses while a command or result is
outstanding. Tests cover two onsets and releases across threads without
audio-service allocation, exhausted control-side result reservation, the
out-of-order timestamp refusal and pending teardown. The private request now
carries an opaque source-occurrence correlation ID, but has no concrete source
handoff, mapped-time merger, automatic callback service or combined
raw/recorder receipt. Its test-only ring storage is bounded by
ingress depth but has no production host-profile byte charge; production
admission still needs one.
The two-source model now builds each onset request from the retained source
input, its supplied mapped stamp and its model-issued occurrence ID. One
model operation submits that request to mixed control and stores the returned
command ID beside the occurrence; there is no separate ID claim. Result
application rejects a swapped command, changed request, wrong result kind or
replay without changing a pending entry. The counterexample binds the first
live identity and records the second source's `NonMonotoneStamp` refusal.
Equal-valued onsets on two sources keep distinct origins and results. A source
release that precedes its onset result retains the later accepted identity
long enough for the model to submit a mixed release from its retained source
input and stamp. It keeps release credit until that command's matching
success result. It reaps a late onset refusal after the source release and
other result credit are gone. The older two-source hold/fault fixture now
consumes this same command/result path for its onsets and releases; it still
retains credits after the injected fault because the joined fault-redemption
rule remains open.
A stamped onset refuses an unstamped release before source-ring custody,
including after its ring retry retires to a source tombstone. A release held
in a source-local pending cell behind that retry gets an exact `MissingStamp`
retry result; the pending cell is cleared and the primary terminal fault owns
the original. A refused mixed release records its source original and audio
reason: it becomes the primary terminal model fault if none exists, or stays
on its entry beside the earlier
primary fault. Both source offers halt. A later onset refusal keeps its
ingress credit charged. Ingress, result and ledger credit are not redeemed
after halt without stopped-owner proof; retry and joined teardown remain open.
This fixture still uses modeled source rings and has no joined receipt or
production source-to-audio command contract.
A V2-local merge selector chooses the earliest stamped onset or release at the
two modeled source heads. Only the positive ordering fixtures use its gated
service helper; other model fixtures use direct service to isolate individual
laws or consumer behavior. An empty peer needs a serviced frontier strictly
later than the candidate time. A frontier must follow that source's last
submitted onset or release stamp. A fixture submits onset stamps 150 then 140
and sends them to the private mixed command ring in 140, 150 order; both
results accept. The fixture does not repeat the earlier raw-bound
counterexample. Equal-time heads use source order. A stamped onset or release
before the last submitted source stamp faults even without a frontier. One
before a frontier also faults with its original; an equal-time message remains
legal.
Source-time validation precedes release matching, so stale unmatched and
retired releases fault without consuming a tombstone.
Another fixture queues source A's onset at 140 and release at 145 beside source
B's onset at 150. The selector services both A packets first; the fixture
submits their mixed commands in time order. B remains held at A's serviced
frontiers 149 and 150 and proceeds when A reaches 151. A's release keeps its
accepted mixed identity. A separate selector test holds a later release behind
the peer onset and uses source order for both release/onset tie directions.
Concrete source-ring frontier handoff, ordinary scheduling, bounded wait
policy, callback service and combined host outcome remain open.
The concrete source and raw owner accept a message at the previous frontier's
time. The selector waits at an equal peer frontier and orders an arriving
equal-time head by source. An independent design read also found that one
undivided shared stage credit pool can strand the peer frontier needed for
progress. Mixed staging still needs a guaranteed peer-progress path, a
protected release reservation, bounded frontier progress and explicit terminal
custody before connection.
The mixed release-refusal fixtures deliberately bypass the selector: they send
the second source's 150 before the first source later offers its release at
145. That release is valid within its source, while the merge order is invalid.
The audio-side `NonMonotoneStamp` and original-custody checks remain defense in
depth. The selector would hold the peer onset while the first source lacks a
frontier. The new model fixture schedules A's release before that frontier;
the concrete source-ring and callback path remain open.
The bound stream's off-thread check now places events and pairs compiled note
edges into bounded tokens without minting identities. The audio half owns both
range minters and mints compiled notes at publication. Tests cover producer and
capacity refusals, disjoint ranges, withdrawn candidates and callback-partition
invariance. Production mixed-stream custody remains open.
The bound halves now enter a joined off-thread owner. It can seal the one
initial schedule with private tokenized events or return the unchanged owner
on refusal. The sealed value has no public render, offer, split or
event-extraction API; the private handoff and retirement are described below.
The binding now retains lowering's step classification: local voice steps,
shared voice-sum steps and global steps, including rowless inserted work. It
derives typed parameter rows from the classified nodes, and both joined halves
share the immutable partition. Note gate and magnitude destinations must fall
inside their producer's local partition. Shared sums and global sources still
need influence and ordering laws; the partition provides no row-scoped
catch-up, reseed, activation or render path.
The partition now also enumerates one checked compiled-instance span per
addressable local parameter group and cross-checks that the spans cover exactly
the compiled rows in either producer order. Global parameter rows are excluded.
A scoped restoration event now reaches only an exact span in a renderer bound to
that partition; an ordinary renderer or a span crossing into live rows refuses
it. The mixed renderer seeds only compiled rows, and controller restoration
retargets both layers once. Renderer-level tests cover held-live audio parity,
the next smoothed live write and modulation, sample and quantum controls,
global-row preservation, invalid spans and allocation-free resolution. A
sampler test now checks that a compiled trigger falls without restarting its
playback or changing held live state, in both producer orders. The current
lowering gives shared voice-sum steps no parameter rows, as the test fixture
asserts; a future lowering with such rows still needs a preservation check.
The joined mixed owner now reconstructs a private compiled prefix at a requested
seek destination. Its non-cloneable off-thread candidate retains the pairing
book, destination-open snapshot and one scoped restoration per compiled local
parameter group. Tests cover strict prefix bounds, equal-position order,
repeated keys, last note magnitude, prepared bases, zero gate and trigger,
both producer orders and refusal without owner mutation. Binding also rejects
a synthetic sample-positioned controller target before preparation. It exposes
no event extraction, render, ingress or activation path. A suffix builder now
classifies the bound source indices and counts crossing releases and
expressions without producing the exclusive whole-group gate write. Repeated
keys pair suffix occurrences before prefix occurrences. A private first-activation
candidate now places that selection at the requested anchor and pairs its
compiled suffix by bounded token. It retains the tokenized outstanding count
and initial sequence baseline, with scoped restoration before a suffix onset
at the destination sample. It has no offer
path. A private timing check now validates one possible effective quantum
boundary and one displacement across the complete list, including refusal if
only a later suffix event overflows engine time. Placement checks the list's time
order off-thread, so effective-boundary preflight checks only its last event.
The private callback now adopts the fixed boundary, reads the shifted list, ends
old compiled occurrences and suppresses the old schedule. Other same-quantum
contributors, shared/global influence and the combined host remain open.
The boundary-release design read also found that the renderer's final timed-control
scratch reserved one write per ended identity while its pending queue reserved a
gate plus trigger writes. The scratch and its admission charge now reserve the
same full boundary queue beside a full event quantum. That queue uses the plan's
widest gate-plus-magnitudes width, avoiding event-group and parameter-fanout costs
on every held identity; storage invariants check both bounds. The mixed
activation release handoff remains unimplemented.
An internal renderer rehearsal now previews sounding compiled notes before
releasing them, checks producer and compiled-owned gate/trigger rows, and
refuses inadequate storage before changing its registry. After preflight it
seeds only compiled rows so the boundary release does not ramp. Renderer tests
use directly stamped compiled-provenance and simulated live onsets in both
producer orders, including a sampler trigger and synthetic missing rows; the
compiled occurrence ends while live output and rows match a live-only reference.
An additional renderer test sends a complete scoped restoration in the release
quantum in both producer orders; the next smoothed compiled frequency write
ramps, showing that its seed mark was consumed, while live audio remains equal
to the live-only reference.
The helper is not connected to mixed activation. That owner must publish the
complete scoped restoration in the same boundary quantum to consume all
compiled seed marks; the offer refusal remains.
The bound mixed audio half now owns an ended-note buffer sized from its compiled
span. A private boundary operation refuses a clock mismatch before changing
state, then releases the compiled partition and moves the musical anchor
together without allocation. Its result returns the old anchor for the future
schedule owner to retain with the retired compiled list. The delayed-boundary
renderer rehearsal changes the musical mapping and verifies the new anchor
and retained live audio in both producer orders. Its buffer still needs a
combined-host resource charge; the private one-shot callback now calls this
operation at its fixed boundary.
The private tokenized candidate can now shed its non-sendable source history
off-thread into a boxed, sendable audio capsule. A joined prepared owner can arm
one candidate while stopped: it checks plan, epoch, table and initial
sequence, fixes the effective boundary and displacement from the renderer clock,
then splits the retained control from the audio half and old event list. A
refusal returns both inputs unchanged. Arm checks the renderer registry's
compiled span against the bound partition and proves the actual ended-note,
release-queue and timed-control storage. Corrupted storage refuses without
consuming the attempt. Profile-matched admission follows for the closed
candidate before arm
consumes it: actual restoration spends Session, shifted suffix spends Compiled,
and a one-quantum arbiter stays with the audio half. Refusals preserve both
inputs. A private callback now opens one quantum at a time, keeps the fixed
boundary pending through carry-only calls, suppresses old boundary-time events,
and charges release, scoped restoration, shifted suffix and one test-only live
onset through the same arbiter. Partition tests include a held live note in both
producer orders; one sounding compiled note is released at the boundary and
live audio from that quantum onward equals a live-only reference. Faults silence
the complete callback and retain the capsule, with the terminal cause, boundary
release and restoration charges, cumulative suffix charges, and completed
quanta reported.
Stopped private owners now collect off-thread. Collection checks the original
control/audio pair before consuming either half. A healthy adopted pair retains
the audio-owned compiled minter and promotes the effective anchor and successor
sequence, then drops the retired event list off-thread; its audio half
can continue rendering and later tear down. Pending, faulted and defensively
refused pairs return no runnable control. Teardown separates still-sounding
compiled and live identities from compiled notes ended at the boundary and from
uncharged or charged test-live reservations that never entered the renderer
registry.
The private preflight and collection checks now distinguish the original
control/audio pair from capsule plan, epoch and table metadata. A capsule
mismatch faults the callback or refuses promotion while still allowing the
correct pair to tear down. Tests cover terminal preflight, a head fault,
already-faulted renderer state, post-adoption promotion refusal and a fault
after resumed rendering. The defensive second-arm seam remains open.
Other same-quantum Session contributors, production mixed ingress with
payloads beyond this note-only rehearsal, and host resource charges remain open.
No production mixed offer or command refusal has been lifted.
The private stamped candidate now has a checked, allocation-free effective-event
view that applies one displacement on each read without rewriting requested-time
stamps. A renderer rehearsal reads that actual candidate after a delayed boundary,
releases the old compiled occurrence, and plays the destination note after scoped
restoration. In both producer orders its audio matches the sum of separate
live and compiled references with the same voice history. A release-only
reference is silent in the boundary and following quanta while the new compiled
note is audible. That earlier live onset is directly stamped in its test; the
new ingress rehearsal below has a separate test-only offer path.
The existing plan gate already charges the full addressable catch-up batch plus
one boundary release to Session. The mixed scoped batch is a subset of those
addresses, and its compiled suffix is a shifted subset of the stream admitted
against the compiled share. A separate scan of the private event counts would
repeat those bounds. The private arm now composes the existing checked Session,
Compiled, total-event, payload, timed-control, scoped fanout and seed-storage
bounds with the plan's declared release holds, the registered queue's Live depth
and a new full-backlog Release share check. A release share below queue depth
refuses arm and returns both owners unchanged. Other same-quantum Session
contributors and host resource charges remain open for a combined host.
The `#[cfg(test)]` ingress rehearsal in ADR-0075 now offers note-on and exact
identity release through the audio-owned live range and the registered
performance-event queue. A slot, hold or identity shortage uses that queue's
counted drop; a foreign or repeated release is an orphan refusal. Tests cover
same-time release before reused-index onset, non-monotone stamps, retired
indices, a full late backlog at adoption, live-only audio and row parity, and
pending, faulted and resumed teardown. A two-quantum terminal test proves the
callback journal retains entries charged before and during the fault, including
a release whose hold was spent at offer. The stopped registry separately reports
what reached sounding state.
That direct-offer path remains an internal rehearsal with no source receipt,
source-ring, raw-input or recorder bridge. Those require a later shared charge
and explicit contract amendments. Release-at-offer timing is private to this
rehearsal; a production mixed owner needs the ADR-0046/0047/0050/0072
amendments first.
The private test-only mixed command ring now accepts merger-minted occurrence
handles. Its audio half records an accepted identity or the first onset refusal
in a fixed table, consumes a refused onset's release without reaching a newer
same-key note, and acknowledges cell retirement before the merger reuses that
cell. Each open handle reserves a release place; a one-slot ingress profile
refuses arm while retaining both inputs. Tests cover release before onset-result
collection, stale generations, same-key refusal and reuse, teardown accounting,
and allocation-free command service.
Sustain is scoped to one source's one channel. Audio owns the pedal state: a
key-up under the pedal offers nothing and keeps its hold, and the scope's lift
ends exactly that scope's sustained occurrences as one `SustainLift` release
group. Each effective pedal-down reserves a command-ring place for its lift;
redundant pedal edges are consumed and counted at the merger, and a refused
lift leaves the pedal down and every member sustained. Tests cover scope
isolation, repeated keys, tombstones under the pedal, a full command ring, a
full ingress queue with every hold outstanding, and in-interval ordering. Arm
refuses a live hold entitlement above one eight-member group, so one lift never
needs to split a cause into several charged groups. A private host Panic now owns
one command and result place beyond ordinary ring capacity, refuses a second
Panic before acceptance, and releases all sounding and sustained live notes as
one group. A sustained occurrence retires; a key-down occurrence keeps a
Panic tombstone until its later key-up, which is consumed and counted. Tests
cover a full ordinary ring and ingress queue, same-key reuse, refusal and
retirement order, allocation-free service, and live audio parity. Panic keeps
the pedal and compiled notes unchanged. The multi-group amendment to draft
rule 1.5, compiled Panic scope, source/stage protection and timestamped merge
selection remain open with the concrete two-source bridge.
A private channel bend names its scope, not a handle. Audio owns each scope's
value and writes every sounding and sustained member, never a tombstone or a
compiled note. The private owner now uses a fixed bend-entry budget `B` in its
ingress queue. For queue depth `C` and live hold entitlement `H`, arm requires
`C >= 2H + 1`; `B = max(H, C - 2H)` when `H > 0`, and zero otherwise. The queue
keeps `(len - queued_bends) + holds + B <= C` and `queued_bends <= B`.

The control half reserves `H` credits before minting a bend command identity,
covering every member audio may find at service. An onset on a scope whose
bend-table reservation may be non-zero reserves one credit before its own
identity; an unbent scope needs none. Exhausted credits refuse at the caller,
without minting a command identity or handle. Audio returns unused credits
after service through a lock-free counter, and a written entry returns its
credit only when it drains. Every accepted bend appends a distinct entry per
member at its nominal stamp. An inherited bend follows its onset at that
onset's stamp. No earlier entry is rewritten, coalesced or applied early.
Releases, sustain lifts and Panic leave undrained bend entries and their
credits in the queue until drain.

Unlike the private Panic, a bend nominally behind the ingress order fence
is refused with `NonMonotoneStamp` at its original stamp. Refusal changes
neither its scope value nor any queue entry. The combined host's rule for
source arrival after its audible deadline remains open. Panic needs no bend
credit and retains its protected command place. The control half also reserves
one bounded bend-table cell before submitting a new non-zero scope. A result
releases that cell when no later bend is pending and the last accepted scope
value is zero, including after a refused latest bend. The private bridge
settles a late bend's raw handoff and stage place on its terminal result, then
serves the next source bend. A full scope table or command ring still refuses
a bend at the caller boundary. The private bridge leaves the source head for
retry; that custody alone does not establish progress.

The private owner now prepares `max(C, 32)` bend-scope cells on both control
and audio, independent of pedal-table width. The private raw bridge's two
sources can name at most 32 `(source, channel)` scopes. At `H = 2`, `C = 5`, a
serial fixture sends six non-zero channel bends followed by zero on channel
one through source ring, raw capture, stage, command and audio; all seven
reach the recorder.
The old five-cell `ScopeCapacity` stop no longer applies to that bridge.
The [bound source set](../../crates/synth_engine_v2/src/stream/mixed/source_set.rs)
now compiles outside tests. It refuses duplicate connection generations and an
out-of-set generation, maps the two admitted raw connections to distinct
logical live sources, and supplies the 32-scope floor. The private
`RawStageBridge` and `BendBridge` fixtures derive submitted mixed scopes from
each staged handoff's raw ID and check message and frontier generations against
that binding. Direct private control still accepts arbitrary
`MixedLiveSource(u64)` values, and no production host admits or uses the bound
set yet. An out-of-set source still needs a named sound-path split and retained
raw receipt under ADR-0075 before a general production place guarantee.

At `H = 2`, `C = 5`, four collected pedal-downs reserve four lift places and
leave one ordinary command place. A private test admits a memberless bend in
that place. A second bend gets `Full` while the first command is outstanding,
both before and after audio service. Collection returns the command place;
audio's unused-credit return lets the exact retry succeed. This command-ring
result does not settle raw, stage, member-bearing credit or production admission
capacity.

That bend-cell bound alone does not make every caller `Full` retryable. At the
same `C = 5`, four serviced and collected pedal-downs can retain four reserved
lift places. An onset then needs two ordinary command places but has one; if a
lift is behind that onset in the same source FIFO, rendering and result
collection cannot clear the refusal. The combined host still needs an
admission or terminal-disposition law for this prefix, including its raw
handoff, before it can promise progress for ordered source-owned retry.

A larger queue alone also leaves an open-handle deadlock. With one source,
`H = 2` and `C = 20`, sixteen distinct pedal-downs and three key-downs can
leave sixteen lift reservations and three key-up reservations after service
and result collection. Audio refuses the third onset for hold capacity, but
its handle still needs its key-up. The next onset sees only one ordinary place
and returns `Full`; a later key-up for an earlier open handle cannot pass that
head in the same source FIFO. Even a hypothetical depth of `16 + H + 2`
cannot guarantee progress: the command ring does not partition its places by
scope or cap open-handle release reservations at `H`. Any production capacity
candidate must separately bound open key-down handles, including audio-refused
and Panic tombstones. Excess onsets and their same-key releases need a named
split outcome. No quota or new profile value is selected here. Reserving all
32 two-source channel scopes plus note handles exceeds today's 32-place
default. ADR-0054 requires full profile reselection for any production live
adapter, regardless of its selected depth.

A private actual-source fixture now reproduces this `H = 2`, `C = 20`
head-of-line stop. Five ordered note observations cross the source ring and
raw owner. The fourth onset retains its stage head and raw handoff on command
`Full`; the following same-source key-up has the first onset's raw link but
waits behind that head. Audio service and result collection alone leave the
refusal in place. Teardown accounts for both staged packets and the three
remaining stage release reservations. Subsequent raw settlement covers every
issued ID: all five message receipts are delivered, while the first source's
later frontier is cancelled.
The sixteen pedal-downs create pressure directly in the private control
fixture; this counterexample does not exercise source-ring or raw pedal
custody. It rules out unconditional onset retry but does not by itself select
a split policy.

A further private bridge prototype now distinguishes an in-flight `Full`, whose
same stage head and raw handoff retry after command collection, from a selected
head offered when no command remains outstanding and fewer than two ordinary
places are free. The latter may receive a named per-occurrence split refusal at
that service point; it does not claim the shortage is permanent. No mixed
command or handle is minted. The returned result owns the onset handoff, while
a tombstone keeps only its source, occurrence, raw ID and `Full` reason. Two
same-key onsets prove that the later raw-linked key-up selects the refused
occurrence and consumes its tombstone without a mixed command. Teardown reports
the tombstone against either an unspent stage release reservation or a staged
key-up; these are references to one existing charge, not extra credits. This
remains a test-only split policy. Production still needs all earlier capacity
changes, including pedal lifts, ordered through the combined selector and a
complete capacity/profile decision before `PerformanceIngress::prepare` can
admit mixed producers instead of returning `MixedProducerPlan`.

An actual-source private fixture now carries the split path through the same
`SourceProducer` and `SourceInbox` used by the example host. Two same-key
onsets and their two key-ups commit in source queue order. Their raw handoffs
retain each original and mapped time through the stage. Both key-ups are staged
behind the second onset before its split `Full` result; neither can be serviced
past that head. The first onset receives an audio result, while the second
receives the per-occurrence refusal without a mixed command or handle. The
first raw-linked key-up uses the first handle, and the second consumes the
refused onset's tombstone. The source ring closes, no stage charge remains at
mixed teardown, and cancellation settlement covers every issued raw ID with
its recorded link. This fixture uses standalone raw owners and cancelled raw
receipts, so it does not prove recorder delivery. In this source-ring fixture,
pedal pressure enters at private control; this fixture does not exercise
source-ring pedal edges or a production combined host.

The private raw bridge now maps each source and MIDI channel to its own live
scope when submitting an onset. A three-note fixture confirms that a
pedal-down submitted on the first source's first channel sustains only that
note, while a note on its second channel and another source's first channel
retire independently. The ordering frontier comes from the raw owner. The
pedal-down in this scope fixture still enters at private control.

The private raw bridge now accepts pedal-down and lift messages from the raw
owner. Each effective source/channel down holds one stage place for its lift.
Raw down/lift admission manages this place; mixed-result collection does not.
One fixture fills the remaining stage places with a note pair, yet its raw
lift enters and retires the sustained note in time order. Another stages the
lift before a command-ring `Full` on the down; the selected head and both raw
handoffs remain until collection frees room, then down and lift succeed in
order. A repeated down uses one ordinary stage custody cell until selection;
mixed ingress then consumes it as redundant without a command or second lift
reservation. The completed lift result names the exact sustained handle it
retires. Joined teardown names either an unredeemed lift reservation or a
staged but unoffered lift with its raw down ID. When the stage refuses a new
raw pedal-down, a bounded source/channel latch keeps that down's raw ID.
Repeated down and later lift receive linked split refusals without mixed
commands, and teardown reports a down whose lift has not arrived. A later note
can still reach mixed while that raw pedal observation is down; a private
fixture shows its key-up retiring normally because mixed never received the
pedal-down. These fixtures offer directly to standalone raw owners. The lane
refusal is still reported at offer time, so it can precede an older staged
command's result;
an ordered combined disposition that attributes each later note to this
raw/mixed pedal split, production source-ring pedal custody, a production mixed
`Full` split outcome and production recorder delivery remain open.

At `H = 2`, `C = 5`, four collected pedal-downs enter raw and stage directly.
They retain two stage lift places per source and four command-ring lift places,
leaving one free command place. A fifth down and its lift cross the actual
source ring, serial raw owner and stage. The down needs two command places and
returns `Full` with none outstanding; another audio service and collection
leave it selected ahead of its lift. The serial session delivers receipts for
all six messages and completes capture. This falsifies a capacity rule that
splits only onsets after a quiescent `Full`.
The [private bridge fixture](../../crates/synth_engine_v2/src/stream/mixed/stage_bend_tests.rs)
now gives that down a selected-head sound-path split without a mixed command.
A source/channel/raw latch consumes staged repeats and its protected lift;
another source's same-channel pedal remains independent. Teardown names the
latch against exactly one reserved or staged lift. With `S` stage cells per
source, its prepared two-source bound is `2(S - 1)`; a saturation fixture
reaches that bound. A later repeat keeps the split down's reserved stage place;
its later lift redeems it. When a separate mixed scope later releases a command
place, a new scope can enter mixed. In-flight `Full` retains the selected head
for retry, while ordered production reporting and admission remain open.

The private raw bridge also stages bends alongside pedal and note edges.
One five-cell lane holds a pedal-down, note-on, bend, key-up and pedal lift
with protected places redeemed by the last two edges. The focused services
select those five heads in order. Exhausted ordinary command room leaves
the selected bend and its raw handoff staged without minting a command ID.
After drain, the bend writes the held note, the key-up is sustained, and the
lift retires that same handle. A stage-full bend keeps its raw ID in a
separate refusal fixture. Raw IDs stay paired to their original messages.
This fixture has no source ring and still uses separate test service calls
instead of a production combined dispatcher.

A newer private source-ring policy candidate carries pedal, note, bend,
key-up and lift through exact-head commits. A stage-full bend commits its
source-ring head after raw admission. If no younger head is queued, it keeps
one source-owned pending handoff with the same raw ID. On the first refusal
and on each retry, a queued younger message or frontier causes a split only
when no stage head from either source is selected for service. A selected
older head gets to free its place first; while it remains, the bridge keeps
retrying the pending bend before taking the younger source head. A split
advances raw capture without submitting the bend to mixed audio.
The 2026-10-09 private choice gives a stage-full bend a final sound-path split
before a younger head enters mixed stage. Immediate and frontier-triggered
split fixtures record their raw observations; the audio scope keeps its last
accepted value. A split return to zero leaves that non-zero bend and its
inherited-credit cost until a later zero is accepted, which may never arrive.
The split fixtures cover a peer frontier below the older stage head. Both
sources are also checked with a frontier equal to that head: while the peer
lane is empty, the selector requires its frontier to be strictly later for
either source, so neither equal-time head can drain. Its first-source tie
rule applies only when both lanes already have staged heads. Whether a bend
splits or reaches audio depends on when the peer frontier and younger
same-source head arrive; every bend that reaches mixed audio still retains
its nominal command order.
The private source-ring-to-audio-service fixture checks a positive bend
surviving a stage-full zero split while the peer frontier blocks the older
head. The protected key-up uses its stage place, the note inherits the positive
value, and only a later submitted zero clears the scope. The split mints no
command ID; all five source messages retain one raw admission each. A second
fixture queues younger key-up and lift edges before the first bend stage
refusal or after the older pedal-down is served. Both arrival schedules retain
the bend and its single raw ID, then produce the same ordered bend entry and
accepted mixed bend result. A third fixture holds a peer bend at an earlier
stamp: serving that peer first selects this source's older note, so the pending
bend takes the freed place without a split or second raw admission.
Production acceptance must revisit this result and scope-capacity law together
with ordered result attribution, stage admission and recorder delivery.
A younger head from that source staged while the bend is still pending, or a
retry that takes a second raw ID, falsifies the private candidate.
A two-cell stage fixture extends the earlier raw-only onset capacity case
through the source ring for both sources. A first onset owns its future key-up
place; a second onset behind it cannot wait for that place because the first
key-up is behind the second onset in source order. The private bridge returns
a terminal sound split for the second onset and its raw-linked key-up without
minting a stage occurrence or reservation. The first key-up redeems its
reserved cell; both raw observations remain attributable, and mixed audio
receives only the first note pair.
This fixture does not establish a production policy for stage-full onsets or
ordered combined outcome delivery.
A private source-result journal now exercises that delivery gap with a fixed
`S + 1` places per `S`-cell source lane: at most `S` staged entries and one
source-owned pending bend. A raw-admitted note, bend or key-up takes one place
until its outcome is delivered; a pending bend reuses its place on retry.
With an older onset unresolved, a later stage-full bend's terminal sound
split waits behind that onset instead of being reported first. At a full
journal, the next message stays at its source head before raw admission and
keeps the same identity on retry. Private teardown returns unadmitted source
heads without raw IDs and separately names unoffered staged entries, a
pending bend and resolved splits. Six fixtures cover both sources for the
capacity and retry cases and check source-fault precedence before backpressure.
This bound relies on the private bridge collecting each mixed result during
service for notes. A further fixture keeps one bend's journal and raw charge
through the actual command ring and then the uncollected result ring. A full
journal makes its younger key-up wait before raw admission until control
collects that bend result; independent result collection is therefore a
liveness requirement. Terminal fixtures name the bend in either queue and
in the pending-result, invalid-command and invalid-result fault slots, and name
the younger split and staged onset separately. In the `RawStageBridge` fixture,
a physical bend-command push failure moves its raw handoff out of stage into
terminal bridge and journal custody, paired with the control owner's pending
minted packet. A production journal
must extend this shared charge across all in-flight commands, output-queue
residency and recorder delivery until collection, under the actual producer
partition.
Frontiers carry no journal entry here, and no cross-source result order is
claimed.
A stage-full pedal-down splits immediately so its protected key-up and later
raw lift advance. A private shutdown fixture reports the pending bend's
source queue identity and raw ID before closing both owners. A separate
serial-recorder fixture for the younger-edge split publishes the bend as
recorded and pairs the recorded note on/off under one recorder occurrence.
Ordered combined reporting,
production recorder delivery and shared production admission remain open.

The budget withholds `B` queue places from ordinary traffic for the whole
private run, leaving at most `C - B` for ordinary entries and release holds.
When `2H + 1 <= C <= 3H`, `B = H`: one bend with all credits outstanding can
temporarily refuse a bent-scope onset, and any undrained bend entry prevents
another full-`H` bend. The source must retain and retry those transient credit
refusals in the later concrete bridge.

A private two-source bend fixture uses `H = 2` and `B >= 6`. Its bend heads
cross a real bounded SPSC source ring before raw admission, then a bounded
packet stage, the typed command ring, audio service and ingress drain. A
stage-full bend retains its raw handoff and source head; a credit-refused staged
bend retains its selected packet and raw handoff, mints no command ID, and
prevents later same-source bends from passing it. After drain, the fixture retries the credit-refused
bend at frame 320, first submits the already staged bend at 321, and retries
the stage-refused bend at 322. Each live member gets a separate ordered entry.
Another private fixture fills ordinary command capacity with typed pedal-downs
and a typed zero bend while an onset owns its release reservation. The selected
bend keeps its raw handoff and stage head without minting an ID, then executes
when the ring drains. The later peer bend waits until the first source advances
its frontier.
A further scenario on the first fixture fills its source ring. The full ring
returns an unsent bend without minting its identity. After an exact head commit,
the retry takes that identity and keeps its nominal order through raw, stage
and command service. The exact ring peek/commit code is now shared with the
example host's `SourceInbox`. Both fixture endpoints still live in the private
test process, so it does not exercise that inbox's producer/time mapping or a
joined host command outcome.
A third private fixture uses `C = 5`, `H = B = 2`. A bent-scope onset keeps its
raw handoff and stage head when the caller has no inherited-bend credit, and
mints no handle or command ID. Audio returns the bend's unused credit. The same
handoff then reaches audio and inherits the 30-cent bend at frame 300 after the
earlier bend entry. All earlier scenarios assume prepared raw capacity. A raw
owner's full admission is a terminal discontinuity. The private bend bridge now
preflights its exclusive raw owner immediately before each new offer. With six
raw cells, four bends reach ordered command results; the fifth returns `Full`
without a new raw ID, source-head commit or raw fault, including on retry. A
raw handoff already accepted before stage refusal stays paired with that head
and is not offered twice. The check reserves no raw cell; the fixture has no
concurrent raw mutator between check and offer. In a serial capture variant, a
completed initial-frontier receipt makes the seventh bend head wait; collecting
that receipt admits the same head with the next raw serial and an ordered
command result. A current preflight `Full` can therefore become `Await` after
backend progress; the bridge distinguishes that refusal from a failed raw
offer. The example source also preflights raw admission. Reservation across a
mixed-stage handoff, terminal disposition of a permanently full raw owner and
the concrete example-host bridge remain open.
The non-shipping example's actual `SourceInbox` now offers an exact
peek/commit handoff. A wrong or stale handoff cannot pop the head; committing
the matching bend releases one source-ring place, and an owned producer retry
keeps its source attempt and next queue identity. This prepares source custody
for the concrete bridge. The private mixed fixture now imports the same
`SourceProducer` and `SourceInbox` code used by the example host. A source bend
passes through raw admission with its original tick and arrival, then a bounded
stage and the private command queue at its validated mapped time. Stage refusal
holds the exact queue head and its already issued raw ID; retry submits it once,
and later raw receipts retain the three original observations. With the
command ring already full, a second fixture stages two actual source bends.
Refusal keeps both stage places and raw handoffs without minting a command ID; draining
the ring admits both bends in source order at frames 320 and 321. Both fixtures
use a detached test halt and do not install a production mixed host or
reserve raw admission across the stage handoff.
A callback-integrated fixture keeps the first actual source bend staged while
the typed command ring is full. Rendering serves the filler commands at the
next quantum boundary; the bridge then submits both original raw handoffs in
order, and the following callback returns matching command results. Its
partitioned audio equals a pre-serviced reference at bend frames 110 and 111.
A separate private fixture sends bends from one source on MIDI channel two
and then channel one. Their distinct source/channel scopes, original raw
handoffs, selected sample times and command-result order survive the raw,
stage and command paths. Two note onsets enter audio ingress first, at frames
90 and 91. The audio ingress queue then writes the channel-two bend only to
its note at frame 100 and the channel-one bend only to its note at frame 101.
This fixture does not render audio; the callback comparison above remains the
channel-one rendered-audio coverage.
A further private fixture fills the actual 16-cell source ring. Its seventeenth
bend retains an owned retry token until an exact head commit frees one place;
retry keeps attempt 17 and receives queue identity 17. All seventeen heads then
pass raw admission, stage and ordered command results, and their raw receipt
IDs pair with the original observations. This fixture uses an empty live scope
to isolate source capacity and command ordering from sounding bend credit.
The same run now also fills the two-cell stage and exhausts ordinary command
room before service. The third source head keeps its already issued raw ID
through stage refusal, while the selected first bend keeps its stage place
and leaves its command identity unminted through command-ring `Full`.
Drain, exact retry and later service preserve all seventeen bend results and
original raw observations in order. The fixture still does not prove a
production shared charge or recorder delivery.
Two concrete `SourceInbox` instances now also hold stage-full bends at the same
time. Each keeps its own source head and raw ID while older stage heads drain;
both then reach mixed as separate ordered results, followed by their exact
key-ups. A source frontier makes the later key-up selectable. This remains a
private two-source fixture rather than a joined production dispatcher.
The concrete source service now preflights the actual raw owner before taking
that head. It waits only when completed local raw receipts can free enough
cells. The managed host reconciles callback completions before source service,
collects those raw receipts afterward, and retries the same source queue
identity on its next service pass. A full owner with no such receipts keeps
the existing terminal discontinuity. Joined shutdown repeats bounded service
passes until these retained heads have advanced; a collection fault halts and
drains them through the existing terminal path. This read-only check is not a
raw reservation. Audition capacity remains terminal, and the concrete mixed
stage and joined command outcome remain open.

Tests cover caller refusal without identity minting, full ordinary and bend
budgets with Panic still serviceable, credit return after drain without another
command, retirement with undrained entries, four host partitions and a 4,000-step
invariant storm. The drained-entry case now retains 30 cents for both notes
through frames 300–319 and places the later 50-cent writes at frame 320; its
recorded entry history reconstructs equal scope values through frame 511.
This is a private experiment, not the unapproved draft's D5 coalescing marker
and not acceptance of a production bend contract. This slice does not lift
the production mixed-plan refusal.
Private mixed release and pedal-lift submission returns typed
`ReservedPlaceUnavailable` on inconsistent room accounting before minting an
ID; the handle and lift reservation remain available for retry. If the
physical command ring instead refuses a minted packet, the private owner
retains that exact packet, its journal entry, ID and capacity charge in a
terminal pending slot. Release moves its handle to releasing, lift spends its
reserved place, and the shared halt silences the observing audio callback.
The same terminal custody rule covers onset, bend, pedal press and Panic.
Focused tests inject both physical ring failure and inconsistent room
accounting, and joined teardown names the pending packet.
The private owner now journals each submitted command before result collection.
Audio faults before applying an out-of-order command; control faults before
settling a mismatched, reordered or duplicate result. Terminal teardown retains
the invalid packet and outstanding command custody. An exhausted command ID
halts before capacity or bend-credit refusal; a no-vacancy onset halts after
those preflight checks. Terminal control custody distinguishes the two
identity causes. An audio-detected invalid command also publishes the
shared halt; later control calls that observe it refuse new submits, and audio
stops serving younger queued commands. The control ledger
records each collected typed onset's sound state separately from submit-time
release custody and follows Panic tombstones. Its pending state is bound to the
command ID that opened the ledger cell, so an earlier forged onset cannot
settle a later typed onset's claim. A `Handle` refusal for an onset
or release with an outstanding ledger claim is a protocol fault; direct forged
commands retain their separate audio-table refusal tests. Collected release
outcomes must also match the sound state. Successful bend, lift and Panic results
must list exactly the sounding members implied by earlier collected results,
in cell order; bend also checks its nominal stamp and reserved credit bound.
Forged omitted members leave the result, journal and reservations unsettled.
These test-only checks prove agreement with earlier results, not independent
truth of those results or a public mixed transfer contract. Phase 9 exit
evidence remains open.

The private mixed service now measures forward-horizon admission from the
current quantum's opening clock, including direct service calls. A boundary
test accepts a bend at the horizon and refuses the next sample exactly once.
Each private command and result also carries its prepared plan, epoch and
identity-table owner. Foreign packets with an otherwise valid first command
ID fault before audio or ledger mutation, silence the callback, and remain
named at teardown. These checks remain behind the test-only mixed path.

[ADR-0078](decisions/ADR-0078-host-owned-mixed-transfer-rehearsal.md) is
accepted for a default-off, host-owned packet transfer rehearsal. Its
one-source, initial-plan note-on, bend and exact key-up API runs through
host-owned command and result queues with joined teardown. External and
crate-internal tests cover its bounded transfer and fault behavior. The
existing production mixed-plan and application refusals remain in force;
two-source combined outcomes, transport activation and loop behavior remain
Phase 9 exit work.

### Selected work — ordered transport through live I/O

The user selected six implementation steps on 2026-09-21, in this order:
reusable simulated live hosting with commands delivered during rendering;
explicit restart with retained earlier takes; audible simulated note input;
pass-aware musical projection; integrated count-in/metronome/arm/panic; and
the complete simulated-input chain in the Linux output harness.
Each step retains its named first-consumer contracts and independent review.
All six are implemented with bounded tests, independent review and the complete
repository gate. The Linux null-backend smoke run completed both retained attempts.
Ownership decisions are
[ADR-0071](decisions/ADR-0071-reusable-simulated-live-host.md) and
[ADR-0072](decisions/ADR-0072-finite-live-audition-and-count-in.md).
Physical MIDI and hardware timing qualification remain open.

P09-S007 builds ordered compiled Play/Stop, resume and coupled exact-input note
capture. The [session contract](specs/spec-host-io-lifecycle.md#ordered-note-capture)
records its bounded serial checks. The non-shipping
[Linux output harness](specs/spec-host-io-lifecycle.md#linux-output-custody-harness)
adds actual ALSA callback custody under ADR-0063. The
[split compiled session](specs/spec-host-io-lifecycle.md#split-compiled-session)
separates control preparation/collection from audio ownership under ADR-0064, with
concrete command and completion queues in the Linux harness. Stopped plan readmission
preserves device time and refuses outstanding note obligations in the split core.
The Linux harness supplies latest-wins plan publication, off-thread collection and
joined recovery of all mailbox cells. The
[exclusive loop owner](specs/spec-sound-core-render-contract.md#exclusive-compiled-loops)
adds sample-exact compiled playback. Physical timing qualification remains open; concurrent held-note swaps
remain gated.
Its [finite journal](decisions/ADR-0065-exclusive-sample-exact-loop-owner.md#retained-finite-observations)
retains successful render boundaries through worker stalls. The
[serial loop recorder](decisions/ADR-0066-serial-loop-capture-segmentation.md) adds
raw pass segmentation and bounded key carry.
[Ordered serial loop recording](specs/spec-host-io-lifecycle.md#ordered-serial-loop-recording)
adds finite coupled Play/Stop, retained command/source outcomes and finalization after
source stalls or loss without another callback under ADR-0067.
[Finite loop recording transfer](specs/spec-host-io-lifecycle.md#finite-loop-recording-transfer)
adds bounded command/source custody across threads and joined worker finalization under ADR-0068.
[Simulated input clock and capture](specs/spec-host-io-lifecycle.md#simulated-input-clock-and-capture)
adds independently generated inputs, configured synthetic clocks, explicit source prefixes
and retained loss/reconnect outcomes under ADR-0069.
[Threaded simulated input capture](specs/spec-host-io-lifecycle.md#threaded-simulated-input-capture)
connects the merger and audio owners with bounded custody and independent halt under ADR-0070.
The [continuous delivery experiment](specs/spec-host-io-lifecycle.md#continuous-simulated-delivery-experiment)
checks recurring input against explicit logical delivery and queue budgets.
OS timing qualification remains a separate consumer.
The Linux harness also runs this owner through its `loops` output mode under
[ADR-0063](decisions/ADR-0063-linux-cpal-callback-custody.md#exclusive-loop-output-consumer).

The user selected these three work items on 2026-09-11, in this order:

1. P09-S007: connect audible transport and recording to ordered session boundaries.
   Identical input and boundaries must produce identical audio and raw takes under
   whole, 64-frame, 256-frame and irregular callbacks. Accepted commands retain
   identified outcomes through source stalls and device loss.
2. Publish prepared plans across threads, retain the last valid plan on compile
   failure and reclaim retired resources off-thread. Resolve live-note ownership
   before enabling plan changes with sounding notes.
3. Implement sample-exact loop playback and pass identity, input lifecycle, audio
   capture and monitoring with independent clocks. Qualify physical adapters only
   against retained platform timing evidence and complete producer calibration.

Each item is implemented in bounded slices with the repository's risk-selected
checks and independent reviews. ADR-0065 resolves the standalone loop boundary;
ADR-0067 integrates finite serial controls and capture within its exclusive ownership contract. The initial
physical target is Linux with CPAL and the existing V1 device-selection behavior,
as selected by the user, using a built-in audio endpoint. The retained Linux
runs used different host/device configurations; the 2026-09-26 local host has
an ALC256 endpoint. The user confirmed that no physical MIDI device was available
for local verification; MIDI checks continue with simulated sources. Physical
MIDI qualification remains open. The [Linux timing evidence](evidence/phase-03/EVD-0016-host-time-mapping.md)
rejects the 2026-09-12 direct run under F4 and the 2026-09-26 30-frame direct
run under F7; ADR-0022 qualification remains open.
Simulator and transport work proceed before physical qualification. Phase 0B and
Phase 10 work remain with their existing owners.

## Active streams

### Phase 0B — active in parallel

Phase 0B remains `Active, parallel`; Phase 10 still waits for its exit.

| Task | State | Current boundary |
|---|---|---|
| P00B-T001 | Complete | Closed 2026-08-29; 64 state entries are `Classified` and coverage-gated |
| P00B-T002 | Active | 32 rows `Classified` in the [capability inventory](inventories/capabilities.md); the 2026-10-05 slice covered six MCP instance graph reads |
| P00B-T003 | Complete | Identity/reference audit and proposed conversion dispositions closed in [EVD-0023](evidence/phase-00b/EVD-0023-identity-reference-coverage.md). Implementation and format/API approval remain with the named consumers. |
| P00B-T004–T007, P00B-T009 | Not started | Follow the frozen Phase 0B decomposition |
| P00B-T008 | Not started | Re-scope the former all-ADR task under `PROCESS.md` decision timing |

Next for Phase 0B: continue P00B-T002 with the seven unclassified `discovery.rs`
tools, then the other surfaces in the [capability inventory](inventories/capabilities.md). P00B-T006 and
P00B-T007 still own the operation-result and format contracts; the completed
identity audit supplies their conversion cases and first-consumer obligations.

## Phase 3 residual obligations

Phase 3 is complete. Its exit review accepted these bounded residuals:

| ID | Residual | Pull-forward rule |
|---|---|---|
| P03-R001 | [ADR-0065](decisions/ADR-0065-exclusive-sample-exact-loop-owner.md) supplies the standalone sample-exact loop owner | ADR-0067/0068 add finite serial controls and thread transfer; ADR-0069 adds simulated independent source merging |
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
- Phase 9's exit, not its 9A engine gate, owns ADR-0075's mixed-producer work
  under ADR-0076.
- Phase 9 owns ADR-0022 acceptance against retained platform/adapter evidence,
  P03-R001 before integrated loop capture or phase exit, P03-R004 before production live
  ingress, and ADR-0050 clause 8's release-hold redemption and activation-time
  minter ownership before activation can coexist with live ingress.
- ADR-0051's shared-gate ownership law is required before two producers can
  drive one scalar gate through activation/catch-up behavior.
- Phase 10A owns the canonical project revision `P04-R004` waits for and the note-processing
  work item `P07-R001` binds; Phase 10B owns ADR-0028's acceptance and the revision-pinned
  job service.
- Phase 10E owns ADR-0039 and `LIMIT-0017`.
- Phase 0B still gates Phase 10.

## Current blockers

Phase 8 has no remaining exit blocker. Phase 0B continues `P00B-T002`.
[REV-P09A](reviews/phase-09a-exit-review.md) accepted the 9A engine gate; Phase 9's exit
still needs ADR-0075's deferred mixed-producer work, physical qualification under ADR-0022
and the ADR-0054 reselection.
The public `PerformanceIngress::prepare` now checks that the release share covers the full
live queue, plus one deferred release per producer identity index when stealing is enabled.
A regression test covers refusal and equality at both preparation boundaries. A temporary
probe on 2026-10-05 had shown a legal profile with release share and hold capacity 8 and
depth 32 queue 20 releases for one quantum and fault terminally; that profile now refuses
preparation. The combined host must rederive the bound if another Release-class producer
shares the publication.
The accepted residuals above block their named first consumers.
Session share 128 and total cap 360 remain provisional until
Phase 9's complete reselection under ADR-0054.
