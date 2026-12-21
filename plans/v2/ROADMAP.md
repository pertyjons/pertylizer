# Core V2 Roadmap

This file sets the Studio workflow order and the Core V2 phase outcomes, dependencies, and
gate summaries. Active task state belongs only in [`NOW.md`](NOW.md). The phase
links in the table below lead to the complete exit criteria retained in Part I
of [`master-plan.md`](master-plan.md); those criteria remain authoritative and
the summaries here do not replace or weaken them. The rest of the master plan
is historical design material rather than an operational authority.

## Studio workflow order

Develop V2 through musical workflows in [Studio](../../crates/pertylizer-studio/README.md),
the permanent V2 development application in the Cargo workspace. Each step
reuses the canonical project model, Application operations and Sound Core wherever
they already support the workflow.

### View priorities

Give each missing or illustrative view a working first version before polishing
individual editors. Follow this order across Studio, including views embedded
in existing editors.

| Priority | View | First working interaction |
|---|---|---|
| 1 | [Tracker](../../crates/pertylizer-studio/tracker-plan.md) | Enter and edit notes, then switch to Piano Roll and see the same pattern changes. |
| 2 | Note Grid | Open a pattern's Note FX graph, connect nodes, edit a processor parameter and return to the pattern. |
| 3 | Mod Grid | Connect a modulation source to a target and inspect the assignment in its project or track scope. |
| 4 | Samples | Browse project samples, view the waveform, audition a sample and edit its loop. |
| 5 | Sample Map Editor | Assign samples to key and velocity ranges and audition the mapping. |
| 6 | Analyze | Inspect a real render in an oscilloscope and spectrum view and compare A/B references. |
| 7 | Automation | Edit an automation curve in Arrangement and hear the result during playback. |
| 8 | Settings | Inspect and change audio device, MIDI and application settings. |
| 9 | Activity Log | Inspect and filter actual events, warnings and errors. |

Tracker priority includes the shared editor and step entry (T1–T3), followed
by shared loop playback and live recording (T4–T5). Resume the view order
before the later Tracker extensions (T6–T9).

For each view, exercise the interaction from its Studio entry point with real
V2 project data or live application state. Add missing Application operations
as part of each view. Verify undo, redo and save/reopen for project edits.
An example display alone leaves the view open. Defer advanced controls, individual
Mixer track meters and the Arrangement Mini Mixer until the views are usable.

### Musical demonstrations

Keep the five demonstrations as end-to-end checks. Outstanding listening
checks remain open while work on the views proceeds.

1. **Play a patch.** First build an on-screen keyboard for the selected instrument.
   Then connect note press and release to V2 audio. In the Patch Editor, connect
   oscillator → filter → amplifier, hold a note and change cutoff. The step passes
   when the player hears the timbre change and the note release, and Studio explains
   a patch it cannot play.
2. **Edit with confidence.** Connect undo and redo for parameter gestures and cable
   edits. Undo a whole knob drag in one action, restore a removed cable, then save,
   reopen and play the patch with the same connections and settings.
3. **Write a phrase.** In Piano Roll, place, move and resize notes for one instrument.
   Loop a bar and hear pitch and duration edits on its next pass.
4. **Arrange a song.** Place phrases for two instruments on a timeline and reuse a
   pattern. Decide how linked placements and independent copies behave. Edit the
   pattern and verify which placements change against that decision.
5. **Mix and export.** Balance the two parts in Mixer and export the song. Listen
   back to verify the arrangement and relative levels. Add effects or buses as a
   chosen mix requires them.

For each workflow, choose a musical example, preferably from a V1 project. Use
the [V1 inventories](inventories/README.md) to identify the relevant behavior.
Decide what to retain, redesign, defer or omit. Record the choice against the
owning inventory entry when it changes the migration disposition. Document the
effect on existing projects and report conversion differences and omissions.
Existing format and external-consumer contracts retain their approval requirements.

After the first exported song, use the five demonstrations to decide whether
Studio should become the V2 product frontend. The [view priorities](#view-priorities)
guide Studio development while that decision is pending. V1 remains the default shipping
application. The technical phases below govern production integration and cutover.
A Studio demonstration grants no phase exit or approval to resume native file
integration in the shipping application.

## Migration strategy

1. Keep V1 shippable until cutover.
2. Prove Sound Core offline before live integration.
3. Build vertical slices before broad catalogs or frontend migration.
4. Keep Project, Application, and Sound Core ownership separate.
5. Require executable evidence at phase exits; do not freeze cheap internal
   implementation choices merely to make a gate look settled.

## Phase order

`State` is the phase-lifecycle authority and changes only at activation or an
accepted exit review. `NOW.md` owns task activity within an active phase.

| Phase | Outcome | State | Depends on |
|---|---|---|---|
| [0A](master-plan.md#phase-0a-baseline-limits-and-render-core-contracts) | V1 baselines, resource limits, and initial render contracts | Complete | — |
| [0B](master-plan.md#phase-0b-migration-inventories-and-project-contracts) | Migration inventories and Project/Application contracts | Complete | — |
| [1](master-plan.md#phase-1-introduce-the-experimental-sound-core-v2-crate) | Deletable experimental Sound Core renderer | Complete | 0A |
| [2](master-plan.md#phase-2-minimal-compiled-voice-graph) | One complete compiled voice graph | Complete | 1 |
| [3](master-plan.md#phase-3-sample-accurate-scheduler-and-block-partition-invariance) | Sample-accurate scheduler and host-block invariance | Complete | 2 |
| [4](master-plan.md#phase-4-current-project-lowering-and-offline-ab-path) | Current-project lowering and bounded V2 render | Complete | 3 |
| [5](master-plan.md#phase-5-declarative-node-and-parameter-api) | Declarative node and parameter API | Complete | 4 |
| [6](master-plan.md#phase-6-polyphony-and-instrument-runtime) | Polyphony and instrument runtime | Complete | 5 |
| [7](master-plan.md#phase-7-yams-mod-grid-and-unified-modulation) | YAMS, Mod Grid, and unified modulation | Complete | 6 |
| [8](master-plan.md#phase-8-mixer-channels-buses-effects-and-latency) | Mixer, channels, buses, effects, and latency | Complete | 7 |
| [9](master-plan.md#phase-9-live-integration-and-immutable-plan-swapping) | Live integration and immutable plan swapping | Active | 8 |
| [9A](master-plan.md#phase-9a-engine-gate) | Simulated live-engine gate inside Phase 9; not a Phase 9 exit | Complete | 8 |
| [10A](master-plan.md#phase-10a-canonical-project-model-and-stable-identity) | Canonical project model and stable identity | Complete | 0B |
| [10B](master-plan.md#phase-10b-application-operations-and-transactions) | Application operations and transactions | Complete | 10A |
| [10C](master-plan.md#phase-10c-history-dirty-state-save-and-recovery) | History, dirty state, save, and recovery | Complete | 10B |
| [10D](master-plan.md#phase-10d-project-format-v2-assets-and-conversion) | Versioned project format, assets, and conversion | Complete for Studio on Linux x86_64 | 10A–10C |
| [10E](master-plan.md#phase-10e-v2-mcp-design-and-service-integration) | V2 MCP design, CLI, import, services and public facade | Not started | 10A–10D |
| [11](master-plan.md#phase-11-gui-and-workflow-migration) | GUI and workflow migration | Not started | 9A, 10E |
| [12](master-plan.md#phase-12-default-cutover-and-v1-retirement) | Default cutover and V1 retirement | Not started | 9, 11 |

Phase 0B may run alongside Sound Core Phases 1–4. Phase 10 does not begin until
0B passes. Detailed work is activated in `NOW.md` only when it becomes the next
bounded slice.

## Outcomes and exit boundaries

### Phase 0A — baseline and render contracts

Outcome: a headless reference corpus, comparison command, V1 cost baselines,
bounded resource inventory, and initial host/render contracts.

Exit: [`REV-P00A`](reviews/phase-00a-exit-review.md) is accepted. Later findings
reopen it only if they invalidate relied-on evidence or a Phase 1 safety or
correctness guarantee.

### Phase 0B — migration inventories and project contracts

Exit accepted in [REV-P00B](reviews/phase-00b-exit-review.md). Phase 10A may now
select its first bounded implementation slice.

Outcome: every persisted field, reachable capability, and stable identity has
one evidenced V2 disposition; omission-prone data has round-trip fixtures; the
Project/Application contracts required by this phase's exit are accepted.

Exit requires:

- complete state, capability, and identity inventories;
- mapped save, recovery, rollback, GUI, MCP, and CLI mutation paths;
- round-trip fixtures for omission-prone state;
- current stable-ID, operation-result, state-boundary, and format-envelope
  specifications;
- no durable decision required by those current specifications or inventory
  dispositions left open; every other unresolved question has a named first
  dependent phase or slice.

### Phase 1 — experimental Sound Core

Outcome: a host-driven, offline `synth_engine_v2` renderer that is deterministic,
bounded by `HostProfile`, real-time safe in its render loop, and removable
without changing V1.

Exit: [`REV-P01`](reviews/phase-01-exit-review.md) is accepted.

### Phase 2 — minimal compiled voice graph

Outcome: note events render through envelope, oscillator, filter, amplifier, and
output using validated topology, compact slots, a preallocated arena, liveness
reuse, and separated prepared/state data.

Exit required:

- no names, topology work, allocation, or resizing in the hot path;
- path-local graph diagnostics;
- a second node without renderer-control-flow changes;
- musical equivalence to V1 or an explicit intentional difference;
- CPU evidence against the equivalent V1 patch;
- the binding real-node re-measurement of `Q`, followed by confirmation of
  ADR-0037 or a superseding decision; either result requires the corresponding
  current-spec update.

Exit: [`REV-P02`](reviews/phase-02-exit-review.md) is accepted. All six bullets
close; `Q` = 64 is confirmed by [EVD-0012](evidence/phase-02/EVD-0012-render-quantum-real-path.md),
the equivalence bullet takes its documented-intentional-difference branch under
[ADR-0042](decisions/ADR-0042-envelope-segment-shape.md), and the CPU bullet
closes with no adapter margin claimed.

### Phase 3 — sample-accurate scheduling

Outcome: typed absolute and plan time, bounded event ingress and pre-render admission,
sample-accurate note/transport/automation ordering, and output invariant to host
block partitioning.

Exit requires exact within-block event placement, stable tempo mapping,
declared same-sample ordering, bounded exhaustion behavior, and identical
deterministic output across equivalent host-block partitions.

Exit: [`REV-P03`](reviews/phase-03-exit-review.md) is accepted. Unsupported
runtime loop playback fails closed, and the four residual obligations in that
review block their first real consumers rather than unrelated Phase 4 lowering.

### Phase 4 — current-project lowering and offline A/B

Outcome, as amended on 2026-09-02: current projects lower to V2 without GUI or
live-engine state and **render through V2** from their own saved bytes, at their
own pitches and velocities. Rendering them through the *same headless comparison
path as V1* is **not** delivered here and is carried rather than claimed: the
development-only offline engine selection that would join the two paths needs a
parity verdict `P04-R001` refuses and a shared render surface `P04-R004` defers.
Phase 6 and Phase 10B own the two halves of it.

Exit requires deterministic lowering diagnostics, every saved project the subset
can take lowering and rendering from its own pinned bytes at its own pitches and
velocities, and a lowering that refuses a parity comparison it cannot represent
rather than offering one.

Exit: [`REV-P04`](reviews/phase-04-exit-review.md) is accepted. Its gate and the
outcome above were amended on 2026-09-02 under `PROCESS.md`'s phase-exit rule by
[ADR-0057](decisions/ADR-0057-refuse-parity-verdict-over-a-placed-note.md), which
owns that decision; the shape of the amendment is in
[Gate amendment](master-plan.md#gate-amendment-2026-09-02). The phase exits with
two named residuals. `P04-R001` is V1's two velocity sensitivities and how
they compose, owned by Phase 6 and blocking the first parity verdict over a
placed note. `P04-R004` is the revisioned long-running job contract, owned by
Phase 10A for the revision and Phase 10B for the job service, and blocking the
first shared render surface. Both fail closed: a lowering that places a note is
marked `UnsupportedScope` so no comparison may read it, and no streaming,
progress or cancellation surface reaches V2 to mislead a caller.

### Phase 5 — declarative nodes and parameters

Outcome: one declaration supplies node ports, parameters, preparation,
diagnostics, DSP entry points, automation/modulation metadata, and discovery
surfaces.

Exit requires representative native nodes, one parameter composition law, and
generated discovery/schema agreement. Corrected on 2026-09-05 by the user under
`PROCESS.md`'s phase-exit rule: the legacy-adapted nodes and the measured adapter
costs this outcome named are withdrawn, because no adapter is built — a V1 module
the lowerer cannot map to a native kind is refused under `LOWER` rather than
adapted. The shape of the correction is in
[Gate correction](master-plan.md#gate-correction-2026-09-05).

Exit: [`REV-P05`](reviews/phase-05-exit-review.md) is accepted on `1b1252f4`. The phase
exits with two named residuals. `P05-R002` is the observation bullet's semantic-digest
clause, owned by Phase 10D, which defines that digest and must hold it independent of every
observation field before using it. The [digest guard](phase-10d-work.md#observation-independent-semantic-digest)
subsequently discharged P05-R002 on 2026-11-06, after the complete gate and independent
review. Initial digest round-trip tests missed the required ordering and are not
retroactive proof; the rule remains binding for further digest use and the explicit
10E/11 first-consumer lifecycle gates. `P05-R001`: no declared `Smoothing` policy is anything but
`None`, which is V1 parity for the one quantum-rate control V2 has, and the parameter that
first receives V1's per-block-ramped amplifier level — or the V2 amplitude's first dynamic
write — decides its policy against an A/B. Owed onward, not residuals: `HOST-INV-023`'s live
half — subscribing across a thread boundary while rendering, decimation, the facade, and the
verification under a real host, which that invariant assigns to Phase 9 — and the
declaration's latency, tail, reset and execution-scope fields, to their first reader.

### Phase 6 — polyphony and instruments

Outcome: immutable patch definitions create independent runtime instances with
bounded voice allocation, stealing, expression, sampler preparation, and stable
identity.

Exit requires deterministic voice behavior under pressure and equivalent
offline/live instance behavior.

### Phase 7 — YAMS and modulation

Outcome: YAMS, Mod Grid, automation, MIDI, and direct edits compile into one
typed parameter-composition system with bounded execution.

Exit requires deterministic dependency ordering, explicit conflict diagnostics,
and no script compilation or allocation on the audio thread.

### Phase 8 — mixer and latency graph

Outcome: tracks, channels, buses, sends, returns, inserts, master processing,
latency, and compensation are explicit graph concepts rather than frontend or
engine mirrors.

Exit requires routing/effect parity, deterministic latency compensation, and
bounded feedback/refusal behavior.

Exit: [REV-P08](reviews/phase-08-exit-review.md) is accepted for the compiled
Mono/Stereo routing and represented effect catalog. Same-input V1 DSP oracles
and deterministic V2 corpus qualification are separate; whole-project V1/V2
orchestration remains P04-R004/ADR-0028's Phase 10B obligation. Rate extensions
(P08-R001) and additional saved routes (P08-R002) block their first consumers;
neither is an implied guarantee available to Phase 9.

### Phase 9 — live integration

Outcome: off-thread compilation publishes immutable plans to live playback
without blocking audio; devices, clocks, recording, telemetry, and retirement
have explicit ownership.

Exit requires safe plan swapping, last-valid-plan behavior on compile failure,
simulated-host coverage, bounded retirement, and live/offline render agreement.

[ADR-0076](decisions/ADR-0076-phase-9a-engine-gate-and-mixed-producer-deferral.md)
adds the intermediate 9A engine gate: the simulated live engine without physical
qualification or one stream mixing compiled and live notes. Phase 11 may begin
after it. Phase 9's exit, which Phase 12 requires, still includes both.
[REV-P09A](reviews/phase-09a-exit-review.md) accepts the 9A gate.

### Phase 10A — canonical project model

Outcome: one canonical project document owns persisted musical/editor state and
stable identities, independent of engine and frontend runtime state.

Exit accepted in [REV-P10A](reviews/phase-10a-exit-review.md): complete native
ownership, deterministic snapshots and stable identity are qualified. Product
V1 conversion is a separate best-effort import in 10D under ADR-0102.

### Phase 10B — application operations

Outcome: every mutation flows through typed, revisioned transactions with one
effect/diagnostic vocabulary and optimistic-concurrency behavior.

Accepted [REV-P10B](reviews/phase-10b-exit-review.md) records all 14 work items,
eight gates and CAP-0251/CAP-0084 replacement-operation closure. The complete
repository gate and independent reviews pass. Phase 10C was subsequently
activated on 2026-11-05; 10D and 10E remain not started.

### Phase 10C — history, save, and recovery

Outcome: experimental Application/development-host undo/redo, dirty state,
ordered save, autosave and in-process recovery derive from canonical captures.
Accepted [REV-P10C](reviews/phase-10c-exit-review.md) closes the maintainer-approved
experimental scope on 2026-11-06, with the complete gate and independent review.

P10C-R001 binds 10E external/service/raw-owner migration; P10C-R002 binds Phase 11
GUI workflows and global all-mutations coverage before tracking removal;
P10C-R003 requires concrete qualified native recovery codec/order and asset
ownership before 10D may exit. Each obligation blocks its first consumer,
including an earlier 10E native recovery consumer. No product path or native
durable recovery is claimed delivered. Later phases remain unactivated.

### Phase 10D — format and assets

Outcome: a strictly versioned format and package model separates decode,
conversion, validation, opening, canonical source assets, and prepared caches.

Exit requires deterministic semantic round trips, explicit rejection of wrong
versions, asset integrity diagnostics, and a one-shot current-format converter.
Studio qualified P10C-R003 on Linux x86_64 through the native recovery store
and restart controls. The [December exit evidence](phase-10d-exit-audit.md#december-exit-evidence)
records the ten master-plan criteria and platform follow-ups.

### Phase 10E — services and external surfaces

Design [MCP for V2 workflows](../mcp/README.md) using the V1 inventory to check
retained behavior and explicit dispositions. No one-to-one tool port is required.

Outcome: MCP, CLI, importers, jobs, OSC, configuration, authorization, and the
public facade adapt the same Project/Application/telemetry contracts.

Exit requires a classified and tested disposition for every reachable external
surface and no service bypass around Application Core. P10C-R001 includes the
whole public raw-owner preparation/publication class and explicit non-undoable
product opens under APP-INV-005. Native recovery first requires completed R003.

### Phase 11 — GUI migration

Outcome: views read immutable canonical snapshots, emit typed operations, and
consume runtime telemetry separately from project state.

Exit requires all persisted GUI state to have a canonical owner, no save-time
view overlays, shared operation conformance, and actionable compile/session
status.

P10C-R002 requires common GUI history/dirty/save/export/autosave/recovery and
import/converter/copy/note-rack authority. Tracking/bypass removal requires every
persisted GUI and external mutation, including R001, to cross the boundary;
native autosave/recovery requires completed R003.

### Phase 12 — cutover and V1 retirement

Outcome: V2 is the only production architecture and migration-only engine
plumbing is removed.

Exit requires no V1 production path, complete supported-platform/feature/MSRV
coverage, converted retained content and external consumers, release history,
and documentation that describes only the final architecture.

## Definition of done

Core V2 is complete when Project Core is the sole persisted truth, Application
Core is the sole mutation/history boundary, Sound Core is the common bounded
renderer for every execution mode, all retained capabilities have a tested
disposition, and V1 can be removed without losing supported behavior.
