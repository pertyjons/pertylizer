# Pertylizer Core V2: Project, Application, and Compiled Audio Engine

> **Retained gate source and historical design.** On 2026-08-19, operational
> authority moved to [`ROADMAP.md`](ROADMAP.md) for phase outcomes/order,
> [`NOW.md`](NOW.md) for active work, and [`specs/`](specs/README.md) for current
> contracts. The complete phase exit criteria in Part I remain authoritative
> through the links in `ROADMAP.md`; all other material here is retained design
> history and is not updated as a status consumer.
> On 2026-12-13 the roadmap also became the reference for Studio workflow order.

## Status

Proposed and architecture-audited against the current codebase on 2026-08-12.
This is the consolidated architecture and migration plan for three
coupled foundations:

- **Project Core V2** — the canonical, versioned document and asset model;
- **Application Core V2** — operations, transactions, validation, history, and
  revision coordination shared by every frontend;
- **Sound Core V2** — the compiled real-time and offline audio engine.

It combines the decisions reached from reviewing the current real-time engine,
graph execution, sequencing, parameter automation, YAMS, modulation, tracks,
mixer routing, project ownership, save/load paths, undo, dirty state, GUI-owned
metadata, MCP mutations, and offline reconstruction.

This is deliberately a migration plan, not a rewrite mandate. The current
`SynthEngine` remains the production engine until V2 has passed explicit audio,
real-time, determinism, and workflow gates. V2 starts as an offline renderer and
is integrated into live playback only after it has proven the architecture.

The audio subsystem is called **Sound Core V2** in this document. The temporary
crate should be named `synth_engine_v2` while both engines coexist. **Pertylizer
Core V2** refers to the combined project, application, and sound architecture.
Do not rename the existing crates or split the new architecture into many crates
before the dependency boundaries have been demonstrated by working code.

### Authority of this document

Part I's phase exit-gate clauses remain authoritative acceptance criteria and
are indexed by `ROADMAP.md`. This file is otherwise retained for historical
rationale and stable section links; it is not authoritative for current scope,
order, status, or implementation. Use the roadmap, current specifications, and
`NOW.md` named above for those questions.

## Contents

- [Part I: Migration Plan](#part-i-migration-plan)
  - [Migration principles](#migration-principles)
  - [Coexistence architecture](#coexistence-architecture)
  - [Phase 0A: Baseline, limits, and render-core contracts](#phase-0a-baseline-limits-and-render-core-contracts)
  - [Phase 0B: Migration inventories and project contracts](#phase-0b-migration-inventories-and-project-contracts)
  - [Phase 1: Introduce the experimental Sound Core V2 crate](#phase-1-introduce-the-experimental-sound-core-v2-crate)
  - [Phase 2: Minimal compiled voice graph](#phase-2-minimal-compiled-voice-graph)
  - [Phase 3: Sample-accurate scheduler and block-partition invariance](#phase-3-sample-accurate-scheduler-and-block-partition-invariance)
  - [Phase 4: Current-project lowering and offline A/B path](#phase-4-current-project-lowering-and-offline-ab-path)
  - [Phase 5: Declarative node and parameter API](#phase-5-declarative-node-and-parameter-api)
  - [Phase 6: Polyphony and instrument runtime](#phase-6-polyphony-and-instrument-runtime)
  - [Phase 7: YAMS, Mod Grid, and unified modulation](#phase-7-yams-mod-grid-and-unified-modulation)
  - [Phase 8: Mixer, channels, buses, effects, and latency](#phase-8-mixer-channels-buses-effects-and-latency)
  - [Phase 9: Live integration and immutable plan swapping](#phase-9-live-integration-and-immutable-plan-swapping)
  - [Phase 10: Project Core V2 and Application Core V2 migration](#phase-10-project-core-v2-and-application-core-v2-migration)
    - [Phase 10A: Canonical project model and stable identity](#phase-10a-canonical-project-model-and-stable-identity)
    - [Phase 10B: Application operations and transactions](#phase-10b-application-operations-and-transactions)
    - [Phase 10C: History, dirty state, save, and recovery](#phase-10c-history-dirty-state-save-and-recovery)
    - [Phase 10D: Project Format V2, assets, and conversion](#phase-10d-project-format-v2-assets-and-conversion)
    - [Phase 10E: V2 MCP design and service integration](#phase-10e-v2-mcp-design-and-service-integration)
  - [Phase 11: GUI and workflow migration](#phase-11-gui-and-workflow-migration)
  - [Phase 12: Default cutover and V1 retirement](#phase-12-default-cutover-and-v1-retirement)
- [Part II: Target Architecture](#part-ii-target-architecture)
- [Part III: Verification and Quality Gates](#part-iii-verification-and-quality-gates)
- [Part IV: Risks and Controls](#part-iv-risks-and-controls)
- [Part V: Scope and Non-goals](#part-v-scope-and-non-goals)
- [Part VI: Coordination With Existing Plans](#part-vi-coordination-with-existing-plans)
- [Part VII: Open Decisions](#part-vii-open-decisions)
- [Definition of Done](#definition-of-done)

## Objective

Replace the current collection of project, GUI, session, engine-mirror, and
save-time reconstruction paths with one coherent flow:

```text
Project Core V2 document
        |
        v
Application Core V2 operations and revisions
        |
        v
Sound Core V2 compiler and immutable render plan
```

Project Core V2 must be the sole authority for persisted musical and editor
state. Application Core V2 must be the sole mutation boundary used by GUI, MCP,
CLI, undo, save, recovery, and future hosts. Sound Core V2 must execute a
complete immutable render plan prepared off-thread. Together they must provide:

- sample-accurate event and automation timing;
- behavior independent of host callback partitioning;
- structural real-time safety by construction;
- a compact, index-based hot path without names or hash maps;
- one parameter composition system for UI edits, automation, modulation, MIDI,
  Mod Grid, and YAMS;
- instance-owned patch definitions, independently duplicated graphs/channels,
  and explicit shared-instance event-track bindings under STATE-INV-004;
- explicit track, channel, bus, scope, rate, latency, and signal semantics;
- an explicit host-I/O and clock-domain contract for audio devices, audio
  input, MIDI, monitoring, latency, drift, reconnect, and timestamp mapping;
- separate project-operation, runtime-session, live-performance, and recording
  result paths so transport state never masquerades as a persisted edit;
- declared resource profiles and compile-time admission instead of scattered
  runtime caps or silent truncation;
- the same render core for live playback, offline rendering, analysis, CLI use,
  and future runtime-library use;
- a cleaner module-authoring contract where a module supplies DSP and a single
  declarative interface rather than duplicating engine plumbing;
- a versioned project and asset format with explicit conversion and validation;
- one transaction and revision stream for mutations, history, dirty state,
  compilation, save, autosave, and optimistic concurrency;
- stable domain identities that do not encode type, order, or presentation;
- strict separation of project state, runtime session state, user settings,
  editor presentation state, host/service configuration, and lossy runtime
  telemetry;
- one revisioned, cancellable job contract for offline render, analysis,
  export, and other long-running work;
- one observation/telemetry facade for GUI meters, passive signal taps, OSC,
  and external visualizers without making their buffers project state.

The central architectural rule is:

> The project document is authoritative. Frontends request application
> operations. The audio thread executes a prepared plan. No layer reconstructs
> persisted truth from the audio engine.

The audio thread does not own or edit the project model, validate graphs,
resolve names, construct modules, clone voice graphs, allocate buffers, compile
scripts, or destroy retired plans.

---

# Part I: Migration Plan

## Migration principles

1. **V1 remains shippable.** Current development and releases continue while V2
   is experimental. No user project is opened with V2 by default until the
   cutover gate is met.
2. **Start offline.** V2 first renders into caller-owned buffers with no audio
   device, GUI, command ring, or live graph swapping.
3. **Migrate vertical slices.** Complete one audible path end to end before
   expanding horizontally across the module catalog.
4. **Adapt the current project model first.** A `LegacyProjectLowerer` converts
   today's `ProjectFile`, `Song`, instruments, and graphs into the V2 compiler
   IR. The project and GUI models are redesigned only after the render core is
   proven.
5. **Do not duplicate DSP algorithms without need.** Extract or adapt existing
   oscillators, filters, envelopes, effects, samplers, and script programs.
   Replace engine-facing plumbing, not validated DSP merely for uniformity.
6. **Make parity measurable.** V1 and V2 offline renders are produced from the
   same input project and analyzed by deterministic comparison tools.
7. **Permit intentional differences.** V2 is expected to correct block timing,
   control-rate dependence, gain staging, and other V1 semantics. Differences
   must be classified and documented rather than hidden behind loose tolerances.
8. **No big-bang GUI migration.** The existing GUI continues editing the current
   model until application operations and the new canonical project model are
   ready.
9. **Every phase has a stop gate.** A phase that cannot demonstrate its stated
   simplification or invariant is reviewed before more code is ported.
10. **No premature compatibility layer.** Active development permits project
    and API breaks. During migration, preserve examples and test fixtures with a
    one-shot converter or resave path, not permanent dual semantics.
11. **One persisted authority.** A value that changes the saved project must
    have one owner in Project Core V2. Engine snapshots, GUI overlays, command
    mirrors, and fingerprints may be temporary migration inputs, never final
    ownership.
12. **Separate kinds of state.** Project document state, runtime session state,
    user settings, editor-only presentation state, and telemetry must be
    classified explicitly. Convenience is not sufficient reason to persist one
    inside another.
13. **Frontends are adapters.** GUI, MCP, CLI, importers, and future runtime
    hosts use the same application operations and validation. None defines its
    own mutation semantics.
14. **Preserve safety mechanisms, replace their observation source.** Atomic
    save, recovery, undo coalescing, and dirty-state correctness remain active
    during coexistence. They move to the canonical revision stream only after
    equivalent behavior is proven.
15. **Inventory capabilities, not only persisted fields.** Every shipped or
    externally consumed capability receives an explicit migrate, replace,
    remove, defer, or compatibility-adapter decision. Exported but unreachable
    experimental code is not a V2 requirement merely because it exists.
16. **Reject at preparation boundaries.** Capacity, unsupported host features,
    missing assets, invalid mappings, and incompatible protocols fail with
    structured diagnostics before audio execution. Runtime truncation is never
    a substitute for admission control.

## Coexistence architecture

During migration the two engines coexist behind an explicit development-only
selection:

```text
Current ProjectFile / Song
             |
             +--> current apply/load path --> SynthEngine V1
             |
             +--> LegacyProjectLowerer
                        |
                        v
                 ProjectGraphIr
                        |
                        v
                 GraphCompiler V2
                        |
                        v
                  RenderPlan V2
```

The engines should not both drive the audio device. A/B comparison is primarily
offline:

```text
same project + same render request
            |                 |
            v                 v
       V1 audio buffer    V2 audio buffer
            \                 /
             +--> comparison + analysis report
```

Once live integration begins, a development setting selects one renderer at
stream construction. There is one active engine per output stream.

## Phase 0A: Baseline, limits, and render-core contracts

Phase 0A is the entry condition for Phase 1. It establishes what V2 will be
measured against and the few contracts the render core needs before it can
compile or execute anything.

### Work

- Define a closed comparison-category vocabulary and capture representative V1
  renders where the behaviour is reproducible at the Phase 0A source revision.
  Every category is represented by either an executable fixture or an explicit
  gap naming the reproducibility problem and its owner:
  - basic subtractive voice;
  - stereo oscillator or spatial voice;
  - sampler patch;
  - Mod Matrix patch;
  - YAMS control patch;
  - YAMS AudioScript patch;
  - polyphonic pad with voice stealing;
  - instrument inserts;
  - sends, returns, and master effects;
  - tempo-map arrangement;
  - shared-patch or shared-instrument edge cases.
- Record V1 behavior that V2 is intended to preserve and behavior it is intended
  to change.
- Add a comparison result model that reports at least:
  - peak and RMS error;
  - onset offset;
  - fundamental frequency and pitch drift;
  - envelope landmarks;
  - stereo correlation and channel energy;
  - spectrum-band differences;
  - integrated loudness where relevant;
  - render determinism digest.
- Measure V1 CPU and memory for the reference corpus at common polyphony and
  sample rates.
- Complete a bounded fixed-limit and overflow audit of V1 at revision
  `29c22ef4`: every cap found by the declared constant/limit search,
  truncation/comment search, and use-site read appears once, with its
  enforcement site, overflow behavior, and whether V2 preserves, raises,
  removes, or exposes it as configurable. Run the executable resource probe
  over oversized callbacks, meter slots beyond 128, and rack migration beyond
  32 stages. Findings after the revision follow the later-finding policy in the
  [working agreement](WORKING-AGREEMENT.md#phase-gates).
- Define an initial `HostProfile`/`RenderLimits` contract covering maximum host
  block, layouts, voices, nodes, event fan-out, channels, buses, sends,
  telemetry taps, recording buffers, prepared memory, script work, and the
  forward event-timestamp horizon of ADR-0032 clause 21. There is no backward
  horizon budget: an event earlier than the current quantum is ADR-0001 clause
  16's, and clamping it forward is not a configurable behavior.
  **The word "initial" is load-bearing, and Phase 0A closes this item on the
  field list above rather than on a complete runtime contract.** Renderer-ingress
  capacities, producer-share values and release holds are not in that list and
  have moved to [Phase 3](#phase-3-sample-accurate-scheduler-and-block-partition-invariance).
  ADR-0046 now fixes their checked relations and overload behaviour.
  `max_events_per_quantum` stays here as the successor to V1's unbounded
  per-block event `Vec`; ADR-0054 now stages its numeric calibration at the
  first real producers and before Phase 9 enables a production live adapter.
  The Phase 0A reasoning remains in
  [REV-P00A](reviews/phase-00a-exit-review.md).
- Open an architecture decision record under [decisions/](decisions/README.md)
  for every entry in the [decision register](ADR.md) whose target phase begins
  with `0A`. Accept the render-quantum semantics, the quantum frame count, the
  sample-time/event-timestamp, and the host-profile/admission decisions before
  Phase 0A closes because Phase 1 implements those contracts. At Phase 0A close, hardware time mapping could remain
  `Deferred` only to the explicit Phase 3 entry gate; its 2026-08-25 boundary correction now permits deferral only to
  the explicit Phase 9 exit gate. The long-running job contract's 2026-09-01 boundary correction permits only pure
  lowering and one bounded in-process smoke render before acceptance; shared render orchestration remains blocked. A
  deferred ADR names that target gate, its
  owner, and the evidence still required. The register — not this plan — is
  authoritative for the topic list, identifiers, status, and target phase;
  [Part VII](#part-vii-open-decisions) explains why each decision is open.

The Phase 0A criteria below retain the boundary that REV-P00A actually evaluated. ADR-0022's 2026-08-25 and ADR-0028's
2026-09-01 boundary corrections change future enforcement; they do not retroactively rewrite this completed gate.

### Exit gate

- [ ] The reference corpus and comparison command run without a GUI or physical
      audio device. At revision `54cd6d3f`, every category in the closed
      vocabulary is exactly one of: covered by an executable fixture, or an
      explicit gap with a reproducibility problem and owner. The manifest test
      enforces that partition.
- [ ] Every intentional V1-to-V2 semantic change named by an ADR accepted at
      revision `54cd6d3f` maps to a comparison category rather than being
      treated as generic error. A category may remain an explicit gap; the gate
      requires a named comparison disposition, not a later-phase mechanism.
- [ ] CPU, memory, timing, and determinism baselines are saved in a reviewable
      format.
- [ ] ADR-0001 (render quantum semantics and splitting), ADR-0037 (render
      quantum frame count), ADR-0021 (host profile/admission), and ADR-0032
      (`SampleTime` and event timestamps) are `Accepted`. ADR-0001 and ADR-0037
      together carry what [Part VII](#part-vii-open-decisions) topic 1 states as
      one decision; both are required here, so the split does not weaken this
      gate.
- [ ] ADR-0022 (hardware time mapping) and ADR-0028 (long-running jobs) are
      either `Accepted` or `Deferred` to their named Phase 3 and Phase 4 entry
      gates with an owner and outstanding evidence recorded.
- [ ] For V1 revision `29c22ef4`, every cap found by the three declared audit
      methods appears once in the resource inventory with a proposed V2 rule
      and diagnostic, and the executable resource probe passes over its three
      named axes. A probe observation missing from the inventory triggers
      ADR-0021's revisit condition. Later findings become inventory entries and
      tracked defects; they reopen this gate only when they invalidate its
      evidence or a Phase 1 safety/correctness guarantee.

## Phase 0B: Migration inventories and project contracts

Phase 0B is the entry condition for Phase 10 and runs in parallel with Phases
1-4. It establishes what must not be lost in the migration, and the contracts
the project and application layers need. It is separated from Phase 0A so that
an exhaustive V1 audit cannot block the render-core evidence the rest of the
plan depends on.

Some 0B decisions gate an earlier phase, as recorded in the register's target
phase: ADR-0027 before Phase 5, ADR-0025 before **Phase 4**, and ADR-0024 and
ADR-0036 before Phase 9. Accept each by its earlier entry gate even if the
remaining Phase 0B work continues in parallel.

ADR-0025's deadline moved forward from Phase 6 to Phase 4 when `P04-R001` found
that ADR-0047's coupled-decision clause blocks Phase 4's note payload on it. The
frozen Phase 0B decomposition and ADR-0047's own body still read "before
Phase 6"; both predate the finding and are left as the historical records they
are. `NOW.md` is the authority on what is blocked.

### Work

- Produce a persisted-state ownership ledger. For every field currently written
  by project, patch, bundle, or recovery save, record:
  - its domain meaning and type;
  - its current owner and every mirror;
  - which path supplies it during GUI, MCP, CLI, and recovery save;
  - how dirty state observes it;
  - how undo restores it;
  - its intended Project Core V2 owner;
  - whether it is actually project-authored state (including persisted
    `EditorMetadata`), runtime session, user settings, frontend-local transient
    state, host/service configuration, runtime job state, runtime telemetry, or
    intentionally removed.
- Produce an exhaustive capability and reachability ledger, including:
  - every current `EngineCommand` and `EngineEvent` variant;
  - all MCP tools and their read/mutate/render/service behavior;
  - every GUI action, menu/shortcut workflow, dialog-mediated operation, and
    background job;
  - every public Rust re-export and planned runtime-library entry point;
  - all module types, built-in patches, group templates, schemas, file types,
    import/export paths, and bundled examples;
  - OSC, the standalone visualizer, headless tools, configuration files, and
    other external consumers;
  - exported or tested-only subsystems such as multi-client hubs, engine command
    batches, and input multiplexers.
- Seed the generated inventory from the current known baseline: 219 MCP tools,
  75 module types, 68 programmatic built-in patches, and 12 group templates,
  plus discovered GUI/CLI/public/protocol surfaces. These counts are audit
  snapshots, not frozen product limits; newly discovered/added entries must be
  classified automatically rather than hidden by an expected-count assertion.
- Classify every capability as `migrate`, `replace`, `remove`, `defer`, or
  `compatibility adapter`, and record whether it is actually reachable in a
  shipped product path. The ledger must prevent both accidental omission and
  accidental migration of dead/aspirational architecture.
- Inventory all identities and references crossing project, GUI, MCP, undo, and
  engine boundaries. Mark raw primitives, type/order-encoded strings,
  positional references, reused IDs, and references requiring load-time repair.
- Trace the complete current mutation and reconstruction paths for at least:
  - module add/remove/connect and parameter change;
  - instrument and track creation;
  - automation edit;
  - mixer/return/master edit;
  - sample import and destructive sample edit;
  - GUI layout edit;
  - project save through GUI and MCP;
  - project load, recovery, rollback, and offline render.
- Add round-trip fixtures for data previously prone to omission: module layout,
  groups, canvas metadata, visualizers, effect order, master/return effects,
  samples, transport loop, automation, and active selection where it is
  intentionally persisted.
- Define the initial application-operation result contract: project revision,
  effect (`complete`, `partial`, or `none`), diagnostics, compile impact, and
  optional created/affected domain IDs. Effect and error severity are
  orthogonal.
- Define the Project Format V2 envelope and conversion policy at the contract
  level. Implementation waits until Phase 10D.
- Apply the decision-timing test in [`PROCESS.md`](PROCESS.md#decision-timing-and-readiness)
  to every register entry whose phase includes `0B`. Accept the decisions needed
  by Phase 0B's current specifications and inventory dispositions. Leave any
  other unresolved question `Proposed` or `Deferred` with its first dependent
  phase or slice named; Phase 0B does not close by exhausting the register.

### Exit gate

- [ ] Every currently persisted field appears exactly once in the ownership
      ledger and has a proposed V2 owner or an explicit removal decision.
- [ ] Every capability in the GUI, MCP, CLI, public Rust API, module/preset
      catalog, file/import/export surface, and external protocol appears once in
      the capability ledger with reachability and a migration decision.
- [ ] Every identity and cross-boundary reference appears once in the identity
      ledger with a proposed V2 rule.
- [ ] The current GUI, MCP, CLI, recovery, and rollback save sources are mapped;
      no project field remains supplied by an undocumented overlay or mirror.
- [ ] Round-trip fixtures cover the omission-prone data above and fail when a
      field is dropped.
- [ ] The stable-ID, operation-result, state-classification, and format-envelope
      contracts are recorded before their implementation begins.
- [ ] Recording/session lanes, tuning, observability, external protocol
      ownership, host/service configuration, and the supported build matrix are
      recorded before dependent work begins.
- [ ] Every durable decision required by Phase 0B's current specifications or
      inventory dispositions is `Accepted`; every other unresolved question
      names its first dependent phase or slice and does not block Phase 0B
      merely because its register phase includes `0B`.

## Phase 1: Introduce the experimental Sound Core V2 crate

### Work

- Add one experimental workspace crate, initially `synth_engine_v2`.
- Keep its dependency surface small:
  - `synth_core` for existing domain newtypes;
  - selected DSP kernels from `synth_dsp`;
  - selected module implementations or extracted kernels from `synth_modules`;
  - no GUI, MCP, CPAL, filesystem, or project-loading dependency.
- Define the host-driven renderer boundary:

```rust,ignore
/// The preparation input. It carries the profile and nothing the profile
/// already owns: the sample rate is a `HostCapabilities` field under the
/// `Current` host-profile specification, and a second copy here would give one
/// stream two rates. This edit lands with Phase 1, on the same footing as
/// ADR-0001's removal of `quantum` from this struct.
pub struct RenderConfig {
    pub host_profile: HostProfile,
}

pub trait Renderer {
    fn render(
        &mut self,
        output: AudioBlockMut<'_>,
        events: TimedEvents<'_>,
    ) -> Result<(), RenderError>;
}
```

- Define a minimal compiler IR with stable typed IDs for nodes, ports, buffers,
  parameters, scopes, and signal domains.
- Define `HostProfile` as an immutable preparation input, not global constants
  read by the renderer. Compilation returns a resource report containing
  prepared bytes, scratch bytes, voices, nodes, event capacity, channel/bus
  capacity, observation taps, and the limiting profile field.
- Define `CompileError`, `CompileWarning`, `RenderError`, and a structured
  diagnostics report. A caller span that violates a render-time precondition
  returns `RenderError`; a debug-only assertion is not release behaviour.
- Add an offline harness that constructs IR directly in tests and renders a
  caller-selected number of frames.
- Do not connect V2 to existing projects yet.

### Exit gate

- [ ] An empty plan and a constant/sine source render deterministically.
- [ ] Rendering accepts varying caller block sizes up to the configured maximum
      and splits every such block into the chosen fixed internal quantum.
- [ ] A plan exceeding its host profile is rejected before rendering with an
      attributable resource diagnostic; the renderer never silently clips the
      graph, event fan-out, voices, sends, or observation set to fit.
- [ ] The render loop takes no locks, performs no heap allocation, performs no
      I/O, and emits no logging.
- [ ] The crate can be deleted without affecting V1 behavior or public APIs.

## Phase 2: Minimal compiled voice graph

### Scope

Implement exactly one useful vertical sound path:

```text
note events
    -> envelope
    -> oscillator
    -> filter
    -> amplifier
    -> output
```

### Work

- Implement graph validation:
  - node and port existence;
  - direction and signal-domain compatibility;
  - channel-layout compatibility;
  - one-source or fan-in policy per input;
  - cycle detection;
  - required output validation.
- Compile stable names and IDs to compact numeric slots.
- Topologically schedule nodes.
- Insert implicit operations for fan-in, mono/stereo conversion, and output
  copies where required.
- Implement a preallocated buffer arena.
- Perform initial liveness analysis so non-overlapping signal lifetimes reuse
  buffer storage.
- Support in-place processing only when declared safe by the node.
- Implement minimal prepared-node and mutable-state separation:

```text
PreparedNode: immutable coefficients/assets/interface
NodeState:    oscillator phase/filter history/envelope stage
```

- Use existing DSP kernels where their state and configuration can be separated
  cleanly. Use a narrow temporary adapter where that is cheaper than extraction.
- Render a monophonic note through the complete path.

### Exit gate

- [ ] The hot path contains no port strings, `HashMap` lookups, graph traversal,
      topology decisions, or buffer resizing.
- [ ] The graph compiler reports a useful path-local diagnostic for an invalid
      cable and for a missing output path.
- [ ] The basic voice render is musically equivalent to V1 or has a documented
      intentional difference.
- [ ] Adding a second simple DSP node does not require changing renderer control
      flow.
- [ ] CPU use is no worse than V1 for the equivalent minimal patch, allowing a
      temporary documented margin for adapters.
- [x] The render quantum's frame count is re-measured against real V2 nodes, and
      ADR-0037 is either confirmed or superseded. Its `Q` = 64 was accepted in
      Phase 0A on a V1 proxy that came back inconclusive (rule 1, EVD-0002), and
      the record makes this re-measurement binding rather than advisory: Phase 2
      is the last point at which changing the constant is still cheap.
      **Done — EVD-0012 (P02-T010).** The rule table selects rule 5 on the voice
      path the phase renders; a dispatch-heavy shape selected rule 2, so the
      record escalated the disagreement rather than choosing a shape, and the
      user confirmed 64. The restriction on hand-unrolled kernels, `Q`-specific
      buffer layouts and tests asserting a control rate in Hz is discharged.

## Phase 3: Sample-accurate scheduler and block-partition invariance

Phase 3 consumes engine-epoch `SampleTime`; it does not map a hardware clock.
ADR-0032 fixes that typed boundary, and simulated ingress exercises it without
claiming that a CPAL or MIDI timestamp has been qualified. ADR-0022's physical
platform mapping, per-adapter uncertainty and latency ownership are deferred to
Phase 9's exit, where the host adapter that owns those quantities exists.

**[ADR-0046](decisions/ADR-0046-destination-quantum-admission.md) is
`Accepted`.** It supersedes ADR-0043's capacity-deferral half and leaves the
preserving late clamp in force. A single publication arbiter constructs sealed
renderer input from disjoint checked producer shares; compiled and authored
runtime work is admitted before playback, and future releases use end-to-end
holds. The renderer never moves an event for capacity.

The two deferral-induced causal-order prerequisites are therefore dissolved
rather than answered: both inversions required selective `+Q` movement, which
no longer exists. Phase 2 is the only phase dependency; `NOW.md` carries the
active bounded slice.

### Work

- Introduce the time types fixed by ADR-0032: absolute `SampleTime`,
  `FrameCount`, `FrameDelta`, `PlanPosition`, quantum-local `QuantumOffset`, and
  `StreamEpoch`. The offset type is named `QuantumOffset` because
  `synth_core::SampleOffset` is an unrelated `f32` in V1.
- Anchor `PlanPosition` to `SampleTime` in the session scheduler at play, seek,
  loop wrap, and offline range start. The tempo map produces plan positions; it
  never produces engine times.
- Define distinct fixed-size event families:
  - `PerformanceEvent` for note/controller/expression/panic input;
  - `SessionEvent` for play, stop, seek, loop transition, count-in, metronome,
    preview, and recording state;
  - compiled timeline/automation events generated from the document.
- Keep ADR-0046's Phase 3 session/transport source storage non-dropping and
  distinct from legacy `command_queue_capacity`. Reusing that physical queue
  requires an accepted change that removes its *Live bounded queue*
  classification and preserves refusal before timestamped acceptance.
- Give performance events an engine-epoch timestamp contract at renderer
  ingress. Phase 3 producers supply pre-mapped `SampleTime`; deterministic
  simulated ingress must exercise the same boundary without acquiring hardware
  timestamp semantics. Phase 9 owns the hardware MIDI/audio mapper and the
  measured arrival fallback of untimestamped adapters.
- **Define every V2 renderer-ingress source store and capacity.** V1 has no
  timestamped renderer-ingress design to carry over: `LIMIT-0013` is engine
  egress and `LIMIT-0012` carries commands. Record every live store exactly once
  as *Live bounded queue* in the host-profile specification's
  [closed renderer-ingress source-store registry](specs/spec-host-profile-and-render-limits.md#renderer-ingress-source-store-registry)
  so HOST-INV-009 licenses its boundary drop and attributable counter.
- Build ADR-0046's single preallocated publication arbiter. It snapshots eligible
  queue entries, fills and seals only the imminent render call's quantum batches,
  and charges every event exactly once to compiled, authored-runtime, live,
  session, internal or guaranteed-release capacity.
- Validate the producer-share sum and every lower bound in `HostProfile`:
  construction checks the fixed share sum, live snapshots, the compiled callback
  floor, `release_event_share >= release_hold_capacity`, and the call-local
  external-batch store; plan admission
  checks session snapshots and locate catch-up, internal declarations, and the
  plan-wide aggregate of runtime destination/future/hold declarations. Aggregate
  authored sources by summation unless the compiler proves them mutually
  exclusive. Follow ADR-0054's staged calibration: measure each first real
  authored/internal producer before downstream use and reselect the complete
  partition before Phase 9 enables a production live adapter. The current
  unevidenced 256 is not retained merely because the partition fits.
- Admit compiled events against every half-open `Q`-frame window over all anchor
  phases. Validate a loop's periodic extension before changing transport state,
  including multiple wraps when the loop is shorter than `Q`.
- Admit authored runtime sources against finite conservative per-source
  destination-occupancy, retained-future and simultaneous-hold declarations and
  a checked plan-wide aggregate of every simultaneously legal source, then
  materialize each actual batch once into preallocated scratch. Overflow refuses
  the plan or faults a broken producer declaration; it never trims playback.
- Recompile and re-admit event entitlements before activating a tempo-map
  replacement; failure leaves the old map and plan active.
- Acquire a release hold atomically with every non-compiled note-on that needs
  one. Guarantee its source storage and renderer share. Encode panic, stop and
  sustain lift as bounded events charged to their live, session or authored
  source share; applying one redeems affected holds without producing a second
  release-share event or per-voice renderer events.
- Reserve sufficient note/voice identity for polyphonic pressure, per-note bend,
  release velocity, and future MPE/MIDI 2.0 mapping without requiring those
  protocols in the first implementation.
- Compile or schedule note, gate, transport, and parameter events with offsets
  inside the render quantum.
- Close ADR-0043's surviving offline late-clamp obligation with a named test:
  either prove that the offline stamp-window selector cannot present a late
  event, or window by clamped render position before the offline Phase 3 path
  relies on that selector. This is implementation work, not an entry
  prerequisite.
- Split processing at event boundaries or pass bounded event spans to nodes.
- Convert musical time through the tempo map into sample time without losing
  ramp semantics.
- Ensure note-on, note-off, retrigger, legato, and parameter discontinuities
  occur at the sample their **render position** names, which is their declared
  sample unless ADR-0043's preserving late clamp moved them. ADR-0046 removes
  capacity as a second reason for movement; the declared sample survives in the
  envelope, so lateness remains reportable.
- Decide and implement interpolation for control-rate values between evaluation
  points.
- Make internal control rate a function of the fixed quantum, never the host
  callback size.
- Add partition-invariance tests:

```text
1 x 4096 frames
16 x 256 frames
64 x 64 frames
irregular host blocks with the same total frames
```

- Require identical output for deterministic nodes where floating-point
  operation order is unchanged. Use a narrowly justified tolerance only where
  a node algorithm makes bit identity impossible.

### Exit gate

- [x] A note starting inside a host block begins at the exact requested sample
      for every admitted on-time event. A genuinely late event begins at
      ADR-0043's first not-yet-rendered boundary, with the immutable stamp and
      late counter exposing that displacement. Capacity never changes the render
      position.
      *Evidence:* `compiled_schedule`'s exact-and-bit-identical note across four
      actual host partitions; `render_contract`'s clamped-and-counted late event
      and its clamped-render-position note edge, whose warm-up block is
      deliberately not a multiple of `Q` so the clamp cannot be mistaken for
      "applied at the callback head". The stamp's immutability is structural —
      `EventEnvelope` exposes no setter and the renderer derives the render
      position separately — rather than a separate assertion. Capacity moves
      nothing because ADR-0046 removed that mechanism: an over-share is
      `compiled_schedule`'s terminal fault on its own branch, not a displacement.
- [x] A note ending inside the same host block produces the expected non-empty
      duration rather than being released before the block renders.
      *Evidence:* the same `compiled_schedule` fixture asserts the sounding span
      per frame, both edges off a quantum boundary, across all four partitions.
- [x] A named offline late-clamp test proves that the stamp-window selector
      cannot present a late event, or the selector windows by clamped render
      position. This closes ADR-0043's surviving offline obligation without
      adding an entry prerequisite.
      *Evidence:* `note_events`' every-event-across-an-uneven-partition test
      takes the first branch, proving the selector's premise as a **tiling**
      property under a block size that is not a multiple of `Q`. Tiling has two
      failure directions and they need different instruments, which an
      independent review found the fixture missing half of: a **gap** shows in
      the rendered samples, while an **overlap** does not — a re-presented gate
      edge is idempotent, so the audio can be identical — and shows instead in
      the renderer's late counter, because a re-presented event is behind the
      clock and takes ADR-0043's preserving clamp. The test now asserts both,
      reading the counter through `render_offline_reporting`, which exists
      because an offline render's diagnostics were otherwise unobservable. Both
      directions are mutation-verified: a `start` predicate that skips the
      boundary quantum, and a window that re-presents the previous one.
- [x] Tempo steps and ramps map to stable sample positions.
      *Evidence:* `session`'s step-and-ramp-through-the-anchor test, which is
      where the gate's two halves finally meet — `tempo`'s twenty-odd checks
      prove the conversion law and stop at `PlanPosition` by design, so until
      that test nothing carried a step or a ramp across an anchor to a frame.
      Mutation-verified against a ramp degraded to a step and against an ignored
      anchor.
- [x] Equivalent simulated-ingress and precompiled events carrying the same
      engine-epoch `SampleTime` reach the same sample offsets. This proves the
      scheduler boundary, not a physical adapter's hardware-clock mapping;
      ADR-0022 and Phase 9 own that later claim.
      *Evidence:* `simulated_ingress`' equivalence render, bit-identical across
      the four partitions with both edges off a quantum boundary, and
      mutation-verified against a one-frame displacement of every ingress stamp.
      The fixture uses note edges deliberately: a control-rate payload takes
      effect at the next quantum boundary either way and would measure nothing.
- [x] Play/stop/seek, count-in, metronome, preview, loop transition, and panic
      have declared ordering against note/controller/automation events at the
      same sample.
      *Evidence:* ADR-0023 and `SOUND-INV-020` give
      each kind a drain position, assigned by the producer that can emit it:
      stop, count-in, metronome, preview and recording state take the session
      block; panic and sustain lift take the live block under ADR-0046 clause 6;
      play, seek and the loop wrap are activations, adopted between two renderer
      sub-calls, contributing the boundary release and the locate catch-up.
      This gate proves the declared order, not runtime loop playback. A loop
      activation is refused at offer with `LoopPlaybackUnsupported`, so an
      unimplemented wrap cannot be accepted and silently ignored. ADR-0052's
      sample-exact wrap is residual P03-R001; ADR-0055 supplies the fail-closed
      guard until any V2 consumer pulls that obligation forward.

- [x] The reference V2 renders are invariant to host block partitioning.
      *Evidence:* `reference_render` drives the phase's own deliverable voice —
      a sine through a **filter**, an envelope and an amplifier — through the
      live scheduler across `1 x 4096`, `16 x 256`, `64 x 64` and a predeclared
      irregular partition, and the four renders are bit-identical.
      The stateful nodes are what make it a claim: a biquad carries history and
      an envelope carries its phase, so a boundary falling mid-ring or
      mid-attack is where a renderer that reset or double-advanced anything
      diverges. Mutation-verified by clearing the filter's history at every
      call, which the fixture catches at frame 256 — the first block boundary of
      the second partition. The earlier partition test in `note_events` cannot
      carry this: it renders a **constant** through a gate, which has no state
      for a partition to disturb, and it renders offline rather than through the
      caller's actual blocks. The reference render is also checked for shape
      before it is compared, so two silences cannot pass as agreement.
- [x] Every renderer-ingress stream has a declared capacity, all six producer
      shares and `release_hold_capacity` satisfy ADR-0046's checked sum and lower
      bounds, every share is a positive `EventCount`, authored declarations are
      composed across every simultaneously legal source, hold entitlements are
      disjoint across admitted non-compiled producers, and publishing a
      synthetically full provisional partition fits the callback budget. The
      producer values remain provisional under ADR-0054. A deliberately forged over-full sealed batch
      takes the terminal fault; no correct producer can reach it. Every live
      renderer-ingress store has exactly one *Live bounded queue* row in the
      host-profile specification's closed renderer-ingress source-store registry.
      *Status:* the capacity, registry, checked-relation, positive-share,
      hold-disjointness and terminal-fault clauses are met and evidenced, and so
      is *session snapshot admission*: the share left `is_admission_checked`'s
      exclusion list, so a plan whose locate catch-up exceeds it is refused at
      admission instead of compiling and faulting at its first locate. That
      number needed no searching — a locate restores every prepared target at
      once, so the largest batch over every legal position *is* the
      prepared-target count, plus one for ADR-0050 clause 5's boundary mass
      release — and it was already being reported; only the refusal was missing.
      Mutation-verified by re-excluding the field and by dropping each term of
      the count.
      *Authored composition* and *internal declarations* are **also met now**,
      and both became possible the same way: `PlanDeclarations` gained
      `AuthoredSourceDeclaration` and `InternalProducerDeclaration`, so a plan can
      state what those two shares bound. Until it could, each share was reported
      against itself and no plan could exceed it — which is why `HOST-INV-007`'s
      conformance row had no refusal case to ask for and both fields sat in
      `is_admission_checked`'s exclusion list. Clause 5's aggregate is **summed**
      across every declared source, with no mutual-exclusion proof built and none
      claimed; clause 1's internal relation is the sum of admitted per-quantum
      maxima, complete only because clause 2 confines an internal emission to the
      quantum that generates it. An authored source also names the
      `note_producers` entry carrying its `ProducerId` and hold entitlement, and
      may not exceed that entitlement or route through a compiled producer —
      which closes the contract hole an independent review found in the first
      attempt at this work, the reason that attempt was backed out.
      [EVD-0019](evidence/phase-03/EVD-0019-partition-publication-cost.md)
      measures what a synthetically full partition costs to publish — 0.034% to
      0.052% of the callback budget. ADR-0054 explicitly supersedes ADR-0046's
      Phase 3 numeric-selection deadline: each first real authored/internal
      producer measures before downstream use, and Phase 9 reselects the
      complete partition, cap, holds and live ingress depth before a production
      live adapter can be enabled. The current values remain provisional and
      carry no live-product qualification.

### Residual obligations after Phase 3

- **P03-R001 — sample-exact runtime loop wrap.** At Phase 3 exit, ADR-0052
  remained `Proposed` and ADR-0055 refused ordinary loop activation. ADR-0065
  subsequently superseded ADR-0052 for the exclusive sample-exact loop owner;
  ADR-0081 adds the disjoint compiled/live consumer. The loop-capable
  `v2-mixed-app` application uses that law. Ordinary activation and isolated
  `v2-lowering` still refuse unsupported loop/seek; the residual is closed for
  the implemented loop consumers, not a promise to every scheduler or profile.
- **P03-R002 — producer-capacity calibration.** ADR-0054 owns the staged rule.
  Each first real authored/internal producer measures before use, and Phase 9
  reselects the complete partition before enabling a production live adapter.
- **P03-R003 — pitch and velocity on note events.** Minimum typed payload
  semantics are the first Phase 4 lowering slice's prerequisite before it may
  render a saved pitched note. Phase 6 still owns tuning, polyphonic expression
  and their full composition law.
- **P03-R004 — identity-width endurance.** The checked index relation and
  never-reuse/fail-closed generation exhaustion preserve correctness. Phase 9
  validates the selected numeric widths against the first representative
  long-lived live workload before enabling a production live adapter.

[Phase 7](#phase-7-yams-mod-grid-and-unified-modulation) may not begin before
this gate passes. Modulation and script timing are meaningless until the event
timing contract is stable.

## Phase 4: Current-project lowering and offline A/B path

ADR-0028 may remain `Deferred` for the closed initial scope: the pure
`LegacyProjectLowerer` plus one bounded in-process smoke render. It must be
`Accepted` before shared `RenderRequest`/`RenderResult`, multi-project A/B,
streaming, progress, cancellation or any GUI, CLI or MCP render surface. The
initial accepted contract may deliberately leave frontend adapters to Phase
10B, but streaming, progress, cancellation, revision pinning and result
ownership then have one authoritative meaning.

### Work

- Add `LegacyProjectLowerer` outside the V2 core crate. It may depend on current
  project, sequencer, module, and session types.
- Lower a bounded subset of the current model into `ProjectGraphIr`:
  - one instrument;
  - its voice patch;
  - basic parameter values;
  - a note or a simple arrangement;
  - no mixer or live commands yet.
- Before rendering the first saved pitched note, close P03-R003 with minimum
  typed pitch and velocity payload semantics. This does not decide Phase 6's
  tuning or expression-composition model.
- Resolve current string and positional identities during lowering. V2 IR must
  only contain stable typed identities after lowering.
- Feed samples and other assets as already prepared immutable data; no file
  loading reaches V2.
- Add a development-only offline engine selection to the existing render and
  analysis harnesses.
- Introduce the shared immutable `RenderRequest`/`RenderResult` contract used by
  A/B, export, analysis, CLI, and later background jobs. The request names the
  project/render revision, sample rate, range, tail/output policy, channel/stem
  selection, and resource profile. ADR-0028 must be `Accepted` before this item
  begins.
- Make the V2 path render incrementally into a caller-owned sink/callback. A
  full in-memory audio buffer is an optional caller policy, not a renderer
  requirement.
- Define cooperative cancellation and monotonic progress at render-quantum
  boundaries so later GUI and MCP job wrappers do not need a second render
  orchestration model.
- Produce a structured A/B report for current example projects whose modules are
  in the supported subset.
- Keep project save and load unchanged. V2 is a consumer only.

### Exit gate

Amended on 2026-09-02 under `PROCESS.md`'s phase-exit rule; the amendment, its
authority and its cost are recorded in [Gate amendment](#gate-amendment-2026-09-02)
below. Three bullets changed: one count is corrected to what the repository
holds, and two are rewritten not to claim behaviour this phase defers. The
deferred behaviour is carried by `P04-R001` and `P04-R004` rather than dropped.

- [x] Every saved project in the repository that the Phase 4 subset can take —
      the set `P04-R002` measures, rather than a hand-picked count — lowers and
      renders through V2 without hand-rebuilding its patch in tests.
- [x] Their note pitch and velocity reach the V2 note payload through typed
      values; an unpitched or fixed-velocity render cannot satisfy the first
      bullet.
- [x] A lowering carries a fidelity verdict derived from its own diagnostics,
      and one that cannot represent what a project asked for refuses a parity
      comparison rather than offering one. A parity **verdict** over a placed
      note additionally needs V1's velocity composition, which is Phase 6's and
      is carried as `P04-R001`.
- [x] Unsupported modules and targets produce structured diagnostics naming the
      project object and reason.
- [x] V1 remains the default for GUI, MCP, CLI, and release rendering.
- [x] The lowerer contains compatibility knowledge; the V2 render plan does not.
- [x] The bounded in-process smoke render is the only **V2** render surface this
      phase builds: no streaming sink, progress channel, cancellation, shared
      `RenderRequest`/`RenderResult` or multi-project A/B reaches V2, which is
      ADR-0028's third standing constraint honoured rather than approximated.
      V1's own `ExportProgress` and `RenderReceipt` are the known cost that
      record already names; nothing is added beside them. The contract itself is
      carried as `P04-R004`.

### Gate amendment, 2026-09-02

Recorded here rather than applied silently. `PROCESS.md` permits a phase to exit
with residual obligations only when "the current gate is rewritten not to claim
the deferred behavior", and a rewrite nobody can see is indistinguishable from a
gate that never asked.

**The durable record is [ADR-0057](decisions/ADR-0057-refuse-parity-verdict-over-a-placed-note.md),
which owns this amendment's rationale.** It is required rather than optional: the
choice below was an explicit product choice by the user, which is `PROCESS.md`'s
fifth durable-decision trigger, and it binds obligations to Phase 6, 10A and 10B.
An independent review caught this record missing while the rationale lived only in
this section, which the roadmap classifies as historical design material. What
follows is the amendment's shape; the decision, its options and its falsifier are
ADR-0057's.

**Authority.** The user, on 2026-09-02, with the alternatives and their costs put
side by side first. Two of the three are product choices rather than engineering
ones: what a lowered payload means, and how many saved projects the repository is
expected to hold.

| Bullet | Before | After | Why |
|---|---|---|---|
| 1 | At least three existing saved projects lower and render through V2 | Every saved project the Phase 4 subset can take does | `P04-R002` measured two, and no third exists to add |
| 3 | Corpus A/B evidence exists for those projects | The lowering carries a fidelity verdict and refuses a comparison it cannot represent | `P04-R001`: the velocity composition parity needs is Phase 6's |
| 7 | Offline V2 rendering can stream, report progress, and cancel | This phase builds no streaming, progress, cancellation or shared render surface | `P04-R004`: a *revisioned* contract needs Phase 10A and Phase 10B |
| Outcome (`ROADMAP.md`) | Projects can be rendered through the same headless comparison path as V1 | Projects lower and render through V2 from their own saved bytes; joining the two paths is carried | Both `P04-R001` and `P04-R004`: the join needs a parity verdict and a shared render surface, and neither may exist here |

**What was declined for the parity bullet, and what it would have cost.** Three
routes existed; the first two were not taken.

1. *A bounded composition in the lowerer.* Send the product of V1's two response
   factors — not of the two sensitivity settings, which are `1 × 1` at the
   defaults — as the one magnitude the payload carries, which would make parity
   claimable in this phase. Declined: the payload would then carry an amplitude
   scale rather than how hard the note was struck, which ADR-0025 declined on its
   own merits, so that record would need amending rather than working around; and
   it would move the `0.5` peak ratio
   `a_saved_notes_own_velocity_reaches_the_render` pins.
2. *Make Phase 6 a prerequisite of this exit.* Declined because the amendment
   alone does not remove the cycle — Phase 6 depends on Phase 5, which depends on
   this phase — so the phase order or the law's ownership would have to move with
   it.
3. *Carry it as a named residual.* **Chosen.** `PROCESS.md`'s four conditions are
   checked under `P04-R001` below, and the same four under `P04-R004`.

**What the amendment does, stated plainly: it narrows the phase's outcome.** An
independent review put this exactly right — the roadmap's outcome sentence named
rendering "through the same headless comparison path as V1", the exit review
records the offline engine selection joining those paths as *not done*, and an
amendment that rewrote the bullets while leaving that sentence standing would
have claimed the deferred behaviour in the one place `PROCESS.md` cares about.
The sentence is therefore amended too, and the phase exits with a smaller outcome
than it was given.

**What survives the narrowing, and why it is bounding rather than deletion.** The
first pass refused this route on the ground that the rewrite "would delete the
phase's own outcome rather than bound it — a lowering that renders nothing
faithfully is not 'current projects rendered through the same headless comparison
path as V1'". What has changed is the first half of that sentence. Saved projects
now lower **and render** through V2 at their own pitches and velocities, from
their own pinned bytes, without their patches being rebuilt in a test; the first
two bullets are unchanged in substance and both pass. What leaves the outcome is
the **join** between the two render paths — a parity verdict this phase may not
issue and a shared render surface it may not build — and each half is carried by
a named obligation with an owner rather than dropped. A reader who wants the
comparison path itself should read this exit as delivering its V2 side only.

### P04-R001: V1 composes two velocity sensitivities and V2 applies one

**Accepted as a named residual on 2026-09-02.** This record was a blocking obligation while the
note payload carried neither pitch nor velocity, and the gate was left unchanged for exactly
that reason: rewriting it then would have deleted the phase's own outcome. The payload half is
now discharged, what remains is smaller than what this record was created for, and the third
gate bullet is rewritten around it.

**What is discharged.**
[ADR-0025](decisions/ADR-0025-tuning-representation-and-ownership.md) was accepted with option
B on 2026-09-02 and `SOUND-INV-021` was written with the acceptance. A note-on carries a
validated key identity and a velocity; the plan holds one `PreparedTuning` that every
pitch-producing node references; admission charges the expansion a note-on becomes; and a saved
note's own magnitudes, with its placement's transpose applied, reach the payload and render.
Both eligible corpus cases render from their own pinned bytes. The work list's precondition —
"before rendering the first saved pitched note, close P03-R003 with minimum typed pitch and
velocity payload semantics" — is met and `P03-R003` is closed. The second gate bullet passes.

**What remains, as the number it is.** V1 consumes one saved velocity **twice**, under two
independent sensitivities: the envelope multiplies its emitted level by `1 − sens × (1 − v)`,
and voice output then applies `(1 − amp_sens) + amp_sens × v`. At V1's own defaults both
sensitivities are `1`, so both factors reduce to `v` and V1's product carries the velocity
squared where V2 carries it once. For the corpus's saved velocity of `0.756` that is `0.572`
against `0.756` — audible, not a rounding difference.

**Owner: Phase 6 — and as a residual that closes no cycle.** `SOUND-INV-021` and ADR-0025 both
put the composition on Phase 6, which is where the *full* law already sits. What this plan
forbids is naming Phase 6 a **prerequisite** of this phase's exit: Phase 6 depends on Phase 5,
which depends on this phase, so a prerequisite would close a cycle. A residual is the opposite
relation. Phase 4 exits without it and `PROCESS.md` binds the obligation forward — "a later
phase that expands into one of them inherits the obligation before that expansion, even if the
roadmap named a later deadline" — so Phase 6 inherits it before it builds the law it owns. The
dependency still runs 4 → 5 → 6 and nothing points back.

**Its first real consumer** is the first parity verdict over a **lowered** outcome that places a
note: a corpus A/B comparison, or the development-only offline engine selection in the render and
analysis harnesses. None exists, and none may be built while the refusal stands. The scope is the
lowered outcome rather than every controlled V1/V2 comparison — EVD-0013's harness builds its own
fixture patches and compiles a V2 graph directly, never producing a lowered outcome, and is
untouched by this.

**The corpus's own claims are unjudged rather than met, and that is what the refusal protects.**
Both eligible cases declare claims a parity run would judge: `CORPUS-0001-P1` and
`CORPUS-0009-P2` are `exact-parity` pitch and onset claims, which the payload now represents,
and `CORPUS-0001-P2` is a `feature-parity` claim that the envelope's attack, decay, sustain and
release landmarks stay within measurement tolerance of V1's. That last one is the claim this
residual actually holds: at the corpus's saved velocity the sustain level differs by the factor
above, which is 2.4 dB and far outside the tolerance EVD-0013 measured the accepted envelope
difference at. No verdict has been issued against any of them, and the `UnsupportedScope` marker
is what keeps an unjudged claim from being read as a satisfied one. Phase 6's first parity run
judges them.

**Fails closed, and the closure is executable rather than recorded.** *(As accepted at Phase
4's exit; `P06-S004` discharged the marker under ADR-0059, and `LOWER-INV-003` now states the
general rule alone.)* A lowering that places
any note raises one `OwnedByLaterPhase` diagnostic naming the capability — "V1's two velocity
sensitivities and how they compose, which V2 applies as one scale on the envelope" — and its
owner, "Phase 6, with the composition law". `Fidelity` is **derived** from the diagnostics
rather than set, so an outcome carrying that diagnostic and claiming `Faithful` is not
constructible, and `admits_parity_comparison` is false for it. That derivation is the control,
and it is not an encapsulation: a lowered outcome's samples and diagnostics are public, so what
keeps a caller from comparing them unasked is that no comparator exists and ADR-0057 clause 5
refuses building one. `LOWER-INV-003` is where that rule now lives. It is raised once per lowering
that produces a performance, rather than once per note, because it is a property of how this
lowerer composes velocity and not of any note the project holds. A lowering refused earlier
never reaches the marker and does not need to: its own refusal already makes the outcome
`UnsupportedScope`, which is the condition a comparison caller obeys.
`a_render_that_places_a_note_still_refuses_a_parity_comparison` asserts the marker, the named
owner, and the count of one over a four-note song. (Since `P06-S004` the test is
`a_placed_note_names_no_velocity_gap_and_still_refuses_a_parity_verdict`: the velocity marker is gone and the
verdict is still refused, through Phase 8's marks.)

**Why the render is nevertheless admissible.** The precondition the work list wrote, and
`SOUND-INV-017` restates, is on rendering a saved **pitched** note without typed pitch and
velocity payload semantics. Those semantics now exist, so the precondition is met and the
render proceeds. The fidelity marker governs **reporting**, which is where the remaining gap
is. That division is the correction the first implementation of this obligation needed in the
other direction — it treated the marker as sufficient while the precondition was on the render
— and it is stated here so it is not re-derived.

**No dependent phase's guarantee is weakened.** Phase 5 depends on this phase's lowerer, its
typed boundary and its diagnostics, none of which the composition law touches; and nothing
persisted, real-time or protocol-bearing is involved, because the deferred item is an
amplitude law inside an offline render whose comparison is refused.

### P04-R002: the repository supplies two eligible saved projects, not three

The first gate bullet asks for three saved projects, and the repository contains two the Phase
4 subset can take. That is **measured rather than counted by hand**:
`exactly_two_saved_projects_in_the_repository_lower_to_a_plan` lowers every `.ptz` the
repository holds — the ten pinned corpus cases and the eighteen shipped examples, both the
plain `.ptz` form and the sample-embedding `.ptz.zip` bundle, every instrument of each rather
than the first — and asserts the eligible set exactly, so a project
that becomes eligible is as much a change to this obligation as one that stops being.

The eligible pair is `CORPUS-0001` and `CORPUS-0009`. Why each of the others is not:

- `CORPUS-0002` requires voice allocation and stealing, which Phase 6 owns.
- `CORPUS-0010` requires two simultaneous note streams through one shared instrument at
  independent track gains, which needs Phase 6 and Phase 8 together.
- `CORPUS-0004` authors a `reverb` on a return bus and a `compressor` on the master chain,
  neither of which the node registry has.
- Six pinned cases and every shipped example author a module type with no V2 counterpart. The
  closest miss is `Chrome & Graph Teaching Demo`, whose voice patch maps entirely but whose
  song carries three note graphs — a transform on the notes a pattern plays, which the lowerer
  refuses because rendering the authored notes instead would sound a stream V1 never plays.

**The measurement found a defect while establishing the count.** `CORPUS-0004` first counted as
*eligible*, because the lowerer read only the instrument's voice patch and never the project's
global state — so a reverb send and a master compressor were silently absent rather than
refused. The lowerer now reads the master chain, the return-bus chains, each track's **enabled**
sends, the project master volume and the global glide, and the count is two.

The obligation therefore resolves one way rather than two: no third saved project exists to
add, so meeting the bullet needs either a new project authored for it — which would be
satisfying a count rather than demonstrating a capability — or an amendment recording that the
repository holds two. **The choice is the user's**, and Phase 4 owns nothing further here; the
scope is every saved project the repository holds rather than the pinned corpus alone.

**Discharged by amendment on 2026-09-02.** The user chose the amendment rather than a project
authored to satisfy a count. The first gate bullet now asks for every saved project the Phase 4
subset can take, which is what
`exactly_two_saved_projects_in_the_repository_lower_to_a_plan` measures, instead of a fixed
three. The count is therefore evidence rather than a target: that test asserts the eligible set
**exactly**, so a change in either direction fails it and is seen rather than silently
satisfying or silently missing a number. This obligation is closed rather than carried, and
nothing about it waits for a later phase.

### P04-R004: the job contract cannot be accepted in this phase

The gate's last bullet asks offline V2 rendering to stream, report progress and cancel, and
`ROADMAP.md` states the phase's exit as needing "a revisioned cancellable long-running job
contract". [ADR-0028](decisions/ADR-0028-long-running-job-contract.md) is that contract, and it
is `Deferred` "no later than Phase 4 exit". It cannot meet that deadline.

**Why.** ADR-0028's declared scope includes retention and stale-result labelling as well as the
streaming sink, and the word that blocks it is *revisioned*. A **project revision** is, in the
glossary's own words, "a stable version of the canonical document used by history, save,
compilation, optimistic concurrency, and revision-pinned jobs" — an identity **Phase 10A**
creates when it gives the document one content revision. Capturing a job's immutable
project/asset snapshot from that revision is **Phase 10B**'s, which is where the work list puts
the revision-pinned job service. Phase 4 has neither, so a contract it accepted would name a
revision that does not exist.

An ADR has no partially-accepted status, so accepting ADR-0028 for the render core alone and
leaving retention, stale-result labelling and the revision identity open is not an acceptance.

**Owner.** Phase 10A for the canonical revision; Phase 10B for the job service that captures a
snapshot from one, and for the frontend surfaces this record already leaves there.

**Nothing proceeds meanwhile, and that is the point.** ADR-0028's third standing constraint
refuses streaming, progress, cancellation, multi-project A/B, a shared render request/result
and frontend integration *as task selections* until it is accepted. Building them and calling
the result provisional would not honour that constraint; it would work around it. So the gate's
last bullet is blocked rather than approximated, and `PROCESS.md`'s rule applies — the work
that depends on the conflict stops.

What this phase contributes instead is the evidence the record was waiting for: the workflow
analysis of every render and analysis caller, done here and recorded in ADR-0028.

**Accepted as a named residual on 2026-09-02, and the gate is rewritten with it.** The
obligation itself does not move: acceptance is still Phase 10B's, and all three standing
constraints hold until then. What changed is that Phase 4 no longer waits for it. The gate's
last bullet asked offline V2 rendering to stream, report progress and cancel; it now asks the
opposite — that this phase build none of them — which turns the constraint already governing
the work into something checkable.

`PROCESS.md`'s four conditions hold. The gate is rewritten not to claim the deferred behaviour.
The behaviour fails closed rather than accepting and silently ignoring the unsupported case: no
partial streaming, progress or cancellation surface reaches V2, because constraint 3 refuses
them as task selections, and the bounded in-process smoke render is V2's only render path. V1's
existing blocking renders and its `ExportProgress` are untouched, which is the cost this record
accepted rather than a second mechanism built beside it. The owner is named — Phase 10A for the canonical revision, Phase
10B for the job service that captures a snapshot from one — and the obligation blocks its first
real consumer, which is the first shared render request, multi-project A/B batch, or GUI, CLI
or MCP render surface. And no guarantee a dependent phase needs is weakened: Phase 5 depends on
this phase's lowerer and typed boundary, not on its render orchestration.

The risk this record listed as "the deferral is extended through Phase 4", whose stated control
was that "Phase 4 cannot exit while this record remains deferred", is therefore realised under
a different control. The exit happens; what holds the line is constraint 3 together with the
rewritten bullet, rather than a blocked phase.

**Revisit condition.** ADR-0028 is accepted in Phase 10B, against that analysis, once Phase
10A's canonical revision exists for it to name.

### P04-R003: no V2 node rendered a sawtooth — **discharged**

Nine of the ten pinned corpus projects author a `sawtooth` oscillator; the tenth
authors a `sine` and is out of scope for other reasons. V2's node registry had a
sine and no other oscillator, and no work-list item covered the gap.

**Closed.** V2 has a band-limited sawtooth node kind, and `CORPUS-0001` now lowers from its
own pinned bytes, compiles, schedules its own notes and sounds. The waveform is a **node
kind** rather than a field on the sine, because `SOUND-INV-013` forbids a kernel taking a
parameter that selects between laws and a shape selector is exactly that; and the kernel
justifies itself by its own checks rather than by likeness to V1, as that invariant also
requires — a rising ramp between wraps, no DC over whole periods, amplitude scaling, a
guarded divisor at zero frequency, bounded phase at a negative one, silence at and past
Nyquist, and band-limiting measured **at the bins the aliases actually fold into**.

Silence past Nyquist is a derivation rather than a fallback: a sawtooth's partials are its
fundamental and every multiple of it, so once the fundamental reaches Nyquist no partial is
below it and the band-limited signal is exactly zero. Two earlier revisions got that wrong in
different ways — one let the correction run outside its domain and produced `1.127` at unity
amplitude, the other emitted the naive ramp, which at a 48 kHz frequency never advances the
phase and is therefore constant `-1`, DC from a node whose contract says DC-free. Both are now
tests.

That last check is the load-bearing one and its first form was too weak: a sum of squared
first differences is a high-pass over the whole spectrum and cannot tell a folded partial from
a legitimate harmonic. It now measures named bins. A 5 kHz sawtooth at 48 kHz puts legitimate
harmonics at 5, 10, 15 and 20 kHz and folds its fifth through ninth to 23, 18, 13, 8 and
3 kHz, where nothing legitimate lives. Measured, the correction leaves those aliases at 0.372,
0.221, 0.108, 0.036 and 0.004 of the naive ramp's, while the fundamental keeps 0.965 of its
level. The discriminator is the pair at comparable frequencies: the 8 kHz alias keeps 0.036
where the 10 kHz harmonic keeps 0.865, which no uniform attenuator can do — and a mutation
substituting one fails the check.

A waveform V2 still has no node for is refused by name and by project object.

## Phase 5: Declarative node and parameter API

ADR-0027 (observation and analyzer ownership) must be `Accepted` before Phase 5
implementation begins, so the declarative node API does not accidentally make
GUI buffers or protocol subscriptions part of authored DSP state.

### Work

- Define the long-term node interface around four concepts:
  - static/declarative interface specification;
  - off-thread preparation;
  - bounded mutable runtime state;
  - domain-specific processing.
- A module declaration must be the single source for:
  - stable module type ID;
  - ports, domains, layouts, and labels;
  - parameters, units, ranges, response curves, and defaults;
  - modulation law and smoothing policy;
  - execution scope support;
  - latency and tail reporting;
  - reset and state-layout requirements;
  - resource/cost contribution and observation/tap capability;
  - UI and discovery metadata.
- Generate or derive repetitive catalog, descriptor, schema, serialization, and
  registry surfaces where practical.
- Replace module-owned parameter composition with central parameter slots.
- Define the parameter layers explicitly:

```text
stored base
    -> absolute automation override
    -> controller layer where applicable
    -> additive/multiplicative modulation layers
    -> parameter-specific mapping and clamp
    -> smoothing or de-zipper ramp
    -> resolved DSP value/ramp
```

- `ParamSpec` must declare a modulation law. Do not pretend every parameter is a
  linear normalized value. Initial laws should cover at least:
  - normalized additive;
  - bipolar additive;
  - semitone additive;
  - decibel additive;
  - physical linear additive;
  - multiplicative gain;
  - thresholded boolean where explicitly supported;
  - non-modulatable choice values.
- Keep domain newtypes at project, API, and module boundaries. Raw numeric slots
  are permitted only in the compiled DSP representation and intermediate
  arithmetic.
- Introduce stable `NodeId` and `ParamKey`; never encode a runtime target as
  `module_type + instance index`.
- Add a temporary `LegacyPolyModuleAdapter` for modules not yet migrated. The
  adapter must be clearly marked as transitional and measured separately.
  **Corrected 2026-09-05 by the user: no adapter is built.** Phase 4's `LOWER`
  contract refuses a V1 module the lowerer cannot map to a native kind rather
  than adapting it, so an adapter would be code with no consumer; the separate
  cost measurement is withdrawn with it. The shape of the correction is in
  [Gate correction](#gate-correction-2026-09-05) below.
- Migrate the minimal Phase 2 modules to the native API.
- Define passive observation independently of GUI ownership:
  - a persisted analyzer/monitor node may own authored settings;
  - a compiler-inserted tap names a stable signal point and declared rate/data
    budget;
  - a runtime subscription owns buffers, generations, and consumer lifetime;
  - an unsubscribed tap is absent or reduced according to declared cost policy.
- Keep expensive spectrum/feature analysis off the audio thread unless a native
  node explicitly declares and passes its bounded RT cost. Passive observation
  must not alter the audio signal or require a GUI object during compilation.
- If this phase introduces the first renderer-internal event producer, satisfy
  ADR-0054's per-class occupancy measurement before enabling it downstream.

### Exit gate

Corrected on 2026-09-05 under `PROCESS.md`'s phase-exit rule; the correction, its
authority and its cost are recorded in [Gate correction](#gate-correction-2026-09-05)
below. Two bullets changed: the legacy adapter is withdrawn rather than measured, so
its bullet is rewritten not to presuppose a thing that does not exist; and the
observation bullet's semantic-digest clause is carried as `P05-R002`, because the
digest it names is defined in Phase 10D and cannot be tested before it.

- [x] A native simple module implements DSP without `set_param`, `get_param`,
      `get_params`, output hash maps, manual generic modulation storage, or
      engine-specific YAMS hooks.
- [x] The same declaration drives compiler validation and user-facing discovery.
- [x] Automation and modulation combine identically for every native module.
- [x] Stable targets survive node reorder and insertion.
- [x] The same project compiles headless and with GUI/OSC observation enabled;
      observation changes no audible sample. That it changes no semantic project
      digest is Phase 10D's to hold when it defines that digest, carried as
      `P05-R002`.
- [x] No legacy adapter exists and the renderer needs none: a V1 module the
      lowerer cannot map to a native kind is refused under `LOWER` rather than
      adapted.

### Gate correction, 2026-09-05

Recorded here rather than applied silently, for the reason the Phase 4 amendment
gives: a rewrite nobody can see is indistinguishable from a gate that never asked.
This is a **correction of the plan**, not a residual: nothing is deferred to a later
owner, because the thing withdrawn has no consumer in any phase.

**Authority.** The user, on 2026-09-05, with the recommendation and its reasoning
put first: the adapter would be code with no consumer, since `LOWER` refuses
rather than adapts; building it to measure it would measure nothing a phase
reads; and the exit bullet it served holds on the strongest possible ground when
no adapter exists at all. The user chose a correction in the phase plan over a
decision record, which is within the durable-decision test — no persisted,
protocol or product boundary changes, and the affected surface is this plan.

| Item | Before | After | Why |
|---|---|---|---|
| Work list, adapter bullet | Add a temporary `LegacyPolyModuleAdapter`, transitional and measured separately | No adapter is built; the measurement is withdrawn | A V1 module the lowerer cannot map is refused under `LOWER`, so an adapter has no consumer |
| Exit gate, bullet 5 | Observation changes no audible samples or semantic project digest | Observation changes no audible sample; the digest clause is carried as `P05-R002` | The semantic project digest is added in Phase 10D and has no falsifier before it; an independent read of the exit review found the clause unevidenced, and the user chose the residual over holding the phase open (2026-09-05) |
| Exit gate, bullet 6 | The legacy adapter is not required by the renderer itself | No legacy adapter exists and the renderer needs none | The old wording presupposed an adapter to be dispensable with |
| Outcome (`ROADMAP.md`) | Exit requires representative native **and legacy-adapted** nodes ... and measured adapter costs inside the phase budget | Exit requires representative native nodes, one parameter composition law, and generated discovery/schema agreement | The adapted-node and adapter-cost clauses named the withdrawn thing |

**`P05-R002`, the digest clause — discharged on 2026-11-06.** ADR-0027 clause 2
already forbids a persisted analyzer node from carrying any buffer, subscriber or
connection state, so the project's serialized form has no observation field for
a digest to see; what remains is to hold the digest to
that once it exists. Phase 10D owns it: its digest test asserts that opening, closing or
saturating an observation changes no semantic project digest, before that digest is used
for anything. At Phase 5 acceptance it failed closed because no digest existed, meeting
`PROCESS.md`'s residual conditions. The digest now exists in 10D; its
[structural and lifecycle guard](phase-10d-work.md#observation-independent-semantic-digest)
is now qualified by its schema/lifecycle tests, complete gate and independent read.
The initial 10D round-trip tests preceded this guard and
missed the required ordering; their receipts do not discharge P05-R002. The guard
must qualify before any further round-trip, migration/conversion or production
use of the digest. The full GUI/OSC criterion remains bound to the explicit
first-consumer gates in 10E and Phase 11 below; no lifecycle case is withdrawn.

**A third decision taken the same day, recorded beside this because it is the same
review's input and is *not* a gate change.** Every declared `Smoothing`
policy stays `None`. For the one quantum-rate control V2 has, the oscillator
amplitude, that is V1 parity rather than a deferral: the lowerer maps V1's
oscillator level onto it as a static base, and V1's oscillator applies that level
unsmoothed. The control V1 does de-zipper per block is its *amplifier* level,
which the lowerer refuses unless unity because V2's amplifier has no level of its
own. The open question is therefore what smoothing the parameter that first
receives V1's amplifier level declares — or the V2 amplitude, the first time a
lowering writes it dynamically — against V1's per-block ramp and with an A/B to
measure. That is carried as `P05-R001` in `NOW.md`, owned by that lowering; until
then a write is a step, nothing is misinterpreted and nothing is silently ramped.
An independent read corrected the first form of this paragraph, which had named
the oscillator's own lowering as the trigger, a point already passed.

## Phase 6: Polyphony and instrument runtime

ADR-0025 (tuning representation and ownership) must be `Accepted` before Phase
6 implementation begins. Voice pitch and per-note expression must not establish
a second tuning model while the project representation remains undecided.

### Work

- Compile one immutable `VoicePlan` per patch topology.
- Separate shared prepared data from per-voice mutable state:

```text
shared across voices:
  operation schedule
  buffer layout
  prepared wavetables, samples, coefficient tables, bytecode

per voice:
  oscillator phase
  envelope/filter/script state
  note/expression/glide state
  voice-local parameter state
```

- Implement voice allocation, note ownership, release, stealing, and retrigger
  with sample-accurate events.
- Port per-note velocity, pressure, glide, legato, vibrato, expression, track
  pitch, and tuning semantics.
- Define a prepared tuning contract consumed by every pitch-producing node.
  It includes the resolved note/frequency mapping, reference pitch, keyboard
  mapping, stable tuning identity, and deterministic digest; nodes must not
  independently hardcode MIDI-to-12-TET conversion.
- Test channel-wide expression separately from note-identity expression. Voice
  allocation, stealing, sustain, retrigger, and release must preserve or clear
  expression according to one documented rule.
- Define the prepared sample-voice boundary around immutable sample maps/zones.
  The initial native sampler may select from exactly one zone, but key/velocity
  selection, root/tuning, playback region, and prepared sample reference use the
  same bounded contract that a later multi-zone implementation extends.
- Ensure voice state identity does not depend on vector order after a plan
  rebuild.
- Define oversampling first as a compiled voice-plan property, then evolve to
  rate islands after the base contract is stable.
- Preallocate the maximum configured voice state and scratch needed by a plan.
- Do not resize a live voice pool on the audio thread.

### Exit gate

Corrected on 2026-09-06 under `PROCESS.md`'s phase-exit rule; the correction, its
authority and its cost are recorded in [Gate correction](#gate-correction-2026-09-06)
below. Two bullets changed: the project-seed clause of the first is carried as
`P06-R001`, because no seed exists in V2 and what one is belongs to Phase 7's
ADR-0008; and the recompilation clause of the seventh is rewritten to what the
runtime holds — a stale identity is refused by its table — with a live note carried
across a recompilation carried as `P06-R002`, because ADR-0050 clause 8 keeps live
ingress out of an activation's scope until Phase 9.

- [x] Polyphonic output is deterministic for a fixed event stream under stealing
      pressure, run to run, under every host partition, offline and live. That it
      is deterministic for a fixed project seed is Phase 7's to hold when ADR-0008
      defines the seed, carried as `P06-R001`.
- [x] Voice stealing begins and completes at precise sample offsets.
- [x] Increasing configured polyphony changes prepared memory, not audio-thread
      allocation behavior.
- [x] Shared immutable plan data is not cloned once per voice.
- [x] A native per-voice module has no knowledge of the voice allocator.
- [x] Built-in 12-TET and at least one non-12-TET/Scala mapping produce the same
      pitches through live, sequenced, offline, and analysis-facing paths.
- [x] Note identity remains sufficient to route per-note expression after voice
      stealing — built as the bend, the first payload of ADR-0047 clause 9's
      reserved event; polyphonic pressure is a later payload of the same event,
      owed to its first producer; across a plan recompilation a stale identity is
      refused by its table rather than routed. Routing a live note across a
      recompilation is Phase 9's, carried as `P06-R002`.
- [x] A native one-zone sampler uses the prepared map/zone contract without
      per-note allocation or a special single-sample voice API.

### Gate correction, 2026-09-06

Recorded here rather than applied silently, for the reason the Phase 4 and Phase 5
corrections give: a rewrite nobody can see is indistinguishable from a gate that never
asked. Both changes carry a clause to a named owner; neither withdraws a thing.

**Authority.** The user, on 2026-09-06, with the recommendation and its reasoning put
first for the seed clause: nothing in V2 consumes randomness, no node kind carries a
seed, and ADR-0008 — which owns what a seed is — is Phase 7's and `Proposed`, so a
render can be shown deterministic for its event stream and for nothing else; the
event-stream half is held by bits on every path, and the seed half is carried in the
same shape Phase 5 carried its digest clause as `P05-R002`. The recompilation clause the user
decided the same day, put with the exit review's draft and with the same reasoning: the runtime refuses a
stale identity by its table and never routes it, and the case the old wording implied —
a live note surviving a recompilation — has no consumer before Phase 9's live host,
which ADR-0050 clause 8 already names.

| Item | Before | After | Why |
|---|---|---|---|
| Exit gate, bullet 1 | Polyphonic output is deterministic for a fixed project seed and event stream | Deterministic for a fixed event stream under stealing pressure, on every path; the seed clause is carried as `P06-R001` | No seed exists to vary; ADR-0008 defines one in Phase 7 |
| Exit gate, bullet 7 | Note identity remains sufficient to route polyphonic pressure/per-note expression after voice stealing and plan recompilation | After voice stealing, for the bend — the one payload built — with polyphonic pressure named as a later payload of the same event; across a recompilation a stale identity is refused by its table rather than routed; the live-note case is carried as `P06-R002` | ADR-0047 clause 8 builds a new table at a recompilation and refuses a stale identity; a live note crossing one has no consumer before Phase 9; no producer emits pressure, and the routing does not read the payload |

**`P06-R001`, the seed clause.** Fails closed: no node kind accepts or consumes a seed, so
a render is a function of its event stream alone. Binds the first slice that gives a node a
seed — Phase 7's, under ADR-0008 — to hold a render deterministic for a fixed seed as
`tests/determinism.rs` holds it for a fixed stream, and to state where the seed enters.

**`P06-R002`, a live note across a recompilation.** At Phase 6 exit this bound
Phase 9's live host to route or refuse the note by a stated rule. It is now closed
by [ADR-0048](decisions/ADR-0048-note-obligations-across-plan-replacement.md):
continuation retains actual table authority; live/mixed reset explicitly ends
notes and tombstones key-ups; isolated stopped/running owners have their scoped
joint-retirement laws. An unsupported state inheritance refuses. Rebuilding a
table with outstanding obligations remains refused; no stale identity is routed
into the successor merely because its plan changed.

## Phase 7: YAMS, Mod Grid, and unified modulation

### Domain split

Treat YAMS as three execution domains sharing a language/compiler, not one
universal runtime node:

```text
YAMS Note:    timed event transformation
YAMS Control: one bounded evaluation per control segment/quantum
YAMS Audio:   per-sample audio processing
```

### Work

- Compile YAMS source off-thread into immutable program data plus:
  - interface schema;
  - stable local parameter keys;
  - source and destination declarations;
  - state-layout signature;
  - stack and scratch requirements;
  - instruction and cost estimate;
  - structured diagnostics.
- Bind textual YAMS sources to compiler slots. Runtime YAMS code must not resolve
  names or module addresses.
- Make source semantics explicit:
  - stored/base parameter value;
  - automated value;
  - previous resolved/effective value;
  - module signal output;
  - transport/context input;
  - voice/track/instrument/global macro.
- Reject an algebraic self-dependency. Feedback is allowed only through an
  explicit delay or a documented previous-quantum source.
- Integrate script dependencies into the graph schedule rather than evaluating
  them as engine-side special passes.
- Apply the scope rules defined in Part II. A voice script may not write a
  shared instrument, track, bus, or global target without an explicit reduction
  operation.
- Make script output a typed control/audio/event signal. A script never mutates
  a stored module parameter directly.
- Route all script modulation through the central parameter pipeline.
- Make YAMS local parameters ordinary stable parameter slots so they can be
  automated and externally modulated.
- Define hot-edit behavior:
  - same interface and compatible state layout: program-only swap;
  - changed interface: compile a new render plan;
  - compile failure: keep the last valid program active;
  - incompatible state: reset or crossfade according to policy.
- Seed stateful/random operations from stable project seed, node ID, voice ID,
  and stable script-state identity, never from plan order or plan revision.
- Enforce bounded execution and publish cost warnings for expensive audio-rate
  scripts multiplied by maximum polyphony.
- Measure the first real authored-runtime event producer under ADR-0054 and
  reselect its provisional share before a downstream plan can enable it.
- Lower current Mod Matrix and Mod Grid routes into the same modulation target
  representation. Preserve their product-level authoring differences without
  retaining separate target semantics in the renderer.

### Exit gate

- [x] A time-varying Control YAMS program produces sample-identical output under multiple host-callback partitions;
      a constant-output fixture alone is not cadence evidence — held by
      `tests/scripts.rs` on a stateful quantum counter under one-frame and
      irregular partitions, and under a project seed by `tests/determinism.rs`.
- [x] Audio YAMS remains bounded and allocation-free at maximum configured block
      size and voice count — the counting allocator armed before the first
      render at both maxima, the work counted independently, the VM in the
      purity scan.
- [x] A missing, cyclic, or scope-invalid binding is rejected by the compiler
      with a source-level diagnostic — each refusal carries the authored span,
      in the Control, Audio and Note domains.
- [x] Automation of a YAMS local parameter uses the same parameter pipeline as a
      native module — a local knob is a declared control in the one slot type.
- [x] Removing or renaming a script parameter cannot silently retarget an
      automation lane — a lane targets the stable local key and is orphaned
      with a diagnostic otherwise.
- [x] Mod Matrix, Mod Grid, and YAMS contributions have one documented combine
      order — a saved Mod Matrix slot, a saved Mod Grid target and a Control
      script into one cutoff render as the plain graph driven by the sum in
      the law's units, then the law, an override replacing only the base
      (`lowering::tests::phase7`).

The gate is reviewed in [REV-P07](reviews/phase-07-exit-review.md). The seed clause
Phase 6 carried as `P06-R001` closes here.

## Phase 8: Mixer, channels, buses, effects, and latency

### Work

- Introduce the compiled audio hierarchy:

```text
instrument voice sum
    -> patch-level shared processing/output trim
    -> track channel inserts
    -> channel fader/pan
    -> sends
    -> group/return bus graph
    -> master graph
    -> output policy
```

- Use `ChannelId` and `BusId` for audio routing. Sends, meters, sidechains, and
  mixer automation must not be keyed by `InstrumentId`.
- Unify voice modules and effects at the native runtime processing boundary.
  Scope and placement determine lifetime; effects do not require a separate
  engine execution mechanism.
- Support explicit channel layouts and conversions:
  - mono;
  - stereo;
  - extensible multichannel metadata even if initial output remains stereo.
- Use the internal channel layout selected in Phase 2, converting only at host
  or format boundaries. Planar was the expected outcome and is not what was
  chosen: ADR-0002 selected it against its own measurement, on a shared-kernel
  premise ADR-0040 then withdrew. **On ADR-0041's acceptance** the layout
  becomes **interleaved** — one signal is one buffer of `Q` frames of `c`
  channels, with a mono signal unchanged. Until that record is accepted ADR-0002
  is still the standing authority, and this bullet says so rather than running
  ahead of it.
- Keep internal floating-point summation linear with headroom. Saturation,
  soft clipping, and limiting are explicit nodes or explicit sink policies, not
  hidden per-channel mixing behavior.
- Preserve values above full scale in float offline output unless the selected
  render/output policy requests limiting or clipping.
- Let nodes declare latency and tail. Compile path latency and insert
  compensation where required.
- Let nodes declare supported rates. Compile oversampling islands and explicit
  up/downsampling operations after the initial whole-plan oversampling path is
  stable. **Carried as P08-R001:** rate declarations and execution remain unbuilt;
  saved nonunity oversampling is diagnosed. The first rate-extension consumer
  owns conversion, history and latency qualification before enabling it.
- Compile acyclic sidechains in current-quantum dependency order. Require an
  explicit delay for cyclic feedback rather than applying a hidden callback
  delay to every sidechain.
- Compile return-to-return routing as the same bus graph used for tracks and
  groups.

### Exit gate

- [x] Two independent channels using the same patch definition retain
      independent faders, inserts, sends, meters, voices, and tails.
- [x] Sidechain latency is reported and independent of host callback size.
- [x] Float offline output preserves documented internal headroom.
- [x] Node and route latency is visible in diagnostics and compensated according
      to the declared policy.
- [x] Return and group routing require no renderer-specific topological sort per
      block.
- [x] Common channel and bus processing remains allocation-free under the RT
      guard.

The gate is accepted in [REV-P08](reviews/phase-08-exit-review.md), with the
bounded native/lowering catalog and named residuals P08-R001 and P08-R002.
[EVD-0022](evidence/phase-08/EVD-0022-routing-qualification.md) qualifies V2
corpus rendering/refusal; actual V1 DSP modules are compared on identical
inputs separately. This is not whole-project V1/V2 orchestration, which remains
P04-R004/ADR-0028's Phase 10B obligation. Phase 9 inherits no unbuilt rate,
saved-route, hardware or persisted-ownership guarantee.

## Phase 9: Live integration and immutable plan swapping

ADR-0024 (recording take and commit semantics) and ADR-0036 (audio-device and
input lifecycle) must be `Accepted` before Phase 9 implementation begins. Live
integration may not define either policy implicitly through host-adapter or
recording code.

ADR-0022 may remain `Deferred` only until the Phase 9 exit gate while Phase 9 builds and measures candidate
host-clock mappings in isolated evidence paths, but a production path may not consume them until the record is
`Accepted`. It must be `Accepted` before Phase 9 exits or live hardware timing is claimed as qualified. Physical
release-platform artifacts, per-connection clock bridges and per-adapter arrival uncertainty belong to that exit
evidence rather than to Phase 3's scheduler implementation.

### Work

- Implement `AudioProcessor` for the V2 renderer or add a thin adapter over its
  host-driven buffer API.
- Implement a host-I/O adapter outside Sound Core that owns audio/MIDI device
  enumeration, requested versus negotiated configuration, stream creation,
  start/stop, disconnect detection, hotplug/reconnect, and error recovery.
  Device handles and platform callbacks never enter the render plan.
- Map hardware MIDI/audio timestamps into the current engine epoch at this host
  boundary. Every untimestamped adapter declares and measures its arrival-time
  fallback rather than pretending arrival is exact.
- Treat input and output as independent clock domains. The adapter owns bounded
  input buffering, resampling/drift correction, backlog policy, input-drop
  counters, and conversion of capture timestamps into the engine sample epoch.
- Publish measured/estimated input, output, and round-trip latency separately.
  Monitoring and recording choose an explicit compensation policy; neither
  relies on an undocumented callback-size approximation.
- Handle negotiated sample-rate/layout changes as an explicit stop, prepare or
  recompile, activate, and resume lifecycle. A live plan is never silently run
  with coefficients or sample assets prepared for another rate.
- Introduce separate communication lanes:
  - immutable full-plan mailbox for structural revisions;
  - timestamped live performance-event queue;
  - ordered runtime-session command queue for transport, preview, count-in,
    metronome, record arm/disarm, loop state, and panic;
  - versioned/coalescable parameter-control updates;
  - lossy telemetry/meter channel;
  - bounded recording-result channel.
- Define overflow priorities per lane. Note-off, panic, transport stop, and
  recording finalization cannot be silently displaced by lower-value continuous
  controller or telemetry updates.
- Implement note-recording state against the engine sample epoch, including
  count-in, loop boundaries, replace/overdub, held/sustained notes, quantization
  policy, and bounded partial-take diagnostics. The audio thread emits a result;
  it never mutates a pattern or project document.
- Implement audio-input monitoring as an explicit graph/host source and audio
  capture as immutable asset data plus timing/provenance metadata handed off
  off-thread. Committing either a MIDI take or recorded sample is a later
  Application Core transaction.
- Implement observation subscriptions over compiler-declared taps and general
  telemetry. Subscription buffer allocation, FFT/feature work, protocol
  encoding, and subscriber cleanup occur off the audio thread.
- Do not reproduce the monolithic V1 `EngineCommand` enum.
- Full-plan publication uses latest-wins semantics because every plan is a
  complete projection of a project revision. No structural edit is represented
  only by an increment that can be dropped.
- Publish `ProjectRevision`/`PlanRevision` and an atomic active-plan
  acknowledgement.
- Swap plans only at an internal quantum boundary.
- Return retired plans through a bounded off-thread reclamation channel. The
  audio thread never performs the final drop of a plan, program, sample asset,
  descriptor, or other potentially allocating object.
- Stage live editing in three steps:
  1. plan swap allowed only while stopped;
  2. swap with reset and short output crossfade;
  3. compatible state migration for unchanged stable nodes and voices.
- State migration matches stable IDs and compatible state-layout signatures.
  It must never infer identity from graph position.
- Add underrun, overflow, rejected-plan, and retired-plan diagnostics without
  logging from the audio callback.
- Before enabling the first production live adapter, measure the complete
  simultaneously legal producer partition and reselect all shares,
  `release_hold_capacity`, `max_events_per_quantum` and live ingress depths as
  ADR-0054 requires.
- Before enabling a production live adapter, validate P03-R004's note-index and
  generation widths against a representative long-lived live workload. The
  existing retirement/refusal behavior remains mandatory if the finite space is
  exhausted.
- Resolve P03-R001 before enabling V2 loop playback; Phase 9 cannot exit while
  ADR-0055's unsupported-loop refusal stands in for product loop behavior.
- Resolve ADR-0050 clause 8's non-compiled release-hold redemption and
  activation-time minter ownership before a stream can combine live ingress
  with transport activation.

### Exit gate

- [ ] V2 can be selected for live playback without changing project-save
      semantics.
- [ ] A structural project edit is either absent or present as one active plan;
      the audio thread cannot observe a partially edited topology.
- [ ] A failed compile keeps the previous active plan sounding.
- [ ] Plan swap, event delivery, and parameter updates allocate nothing and take
      no locks on the audio thread.
- [ ] Device disconnect/reconnect, negotiated buffer-size changes, and sample-
      rate changes either recover through the declared lifecycle or fail with a
      visible host diagnostic while preserving the project and last valid plan.
- [ ] Independent input/output clocks remain latency-bounded during a sustained
      monitoring test, with drift/drop counters visible and no hidden backlog
      growth.
- [ ] Timestamped MIDI/live events, monitoring, note recording, and audio
      recording have measured latency/error bounds and deterministic simulated-
      host tests requiring no physical device.
- [ ] ADR-0022 is `Accepted` against retained evidence for every release
      platform and initial live adapter claimed as supported.
- [ ] Retained physical platform and adapter evidence shows that hardware-mapped
      ingress, or a measured arrival fallback, reaches the engine `SampleTime`
      predicted by its paired reference within the published uncertainty. When
      that mapped event and a precompiled event carry the same engine-epoch
      `SampleTime`, they reach the same sample offset.
- [ ] Count-in, metronome, loop recording, replace/overdub, sustain, stop, and
      panic order correctly at quantum and loop boundaries.
- [ ] Enabling meters, scopes, or OSC/visualizer subscribers cannot alter audio,
      block the renderer, or make a headless plan require GUI-owned state.
- [ ] Retired resources are reclaimed off-thread under saturation tests.
- [ ] The active revision exposed to GUI/MCP matches the audible plan revision.
- [ ] One admitted stream can carry compiled note playback, activation and live
      note ingress together, with ADR-0075, ADR-0048, ADR-0050 clause 8 and
      ADR-0051's shared-gate ownership accepted or explicitly superseded
      ([ADR-0076](decisions/ADR-0076-phase-9a-engine-gate-and-mixed-producer-deferral.md)).

### Phase 9A engine gate

[ADR-0076](decisions/ADR-0076-phase-9a-engine-gate-and-mixed-producer-deferral.md)
adds this intermediate gate. It is not a Phase 9 exit. It lets Phase 11 begin on
the simulated live engine while physical qualification and mixed producers wait
for the exit gate above. Each item is proven by deterministic simulated-host
tests or the non-shipping Linux harnesses, without a physical-device claim.
Where an outcome ends in a project transaction, 9A proves only the V2 side:
canonical revisions, persistent assets and replace/overdub application remain
Phase 10A, 10B and 10D work under the
[recording specification](specs/spec-recording-takes-and-commit.md#take-inv-005--overdub-replace-and-concurrent-project-edits).

- [ ] V2 can be selected for live playback without changing project-save
      semantics. A stream that would carry both compiled note playback or
      activation and live note ingress is refused with a named diagnostic.
- [ ] A structural project edit is either absent or present as one active plan;
      the audio thread cannot observe a partially edited topology.
- [ ] A failed compile keeps the previous active plan sounding.
- [ ] Plan swap, event delivery, and parameter updates allocate nothing and take
      no locks on the audio thread.
- [ ] Simulated disconnect/reconnect, negotiated buffer-size changes, and sample-
      rate changes either recover through the declared lifecycle or fail with a
      visible host diagnostic while preserving the project and last valid plan.
- [ ] Simulated independent input/output clocks remain latency-bounded during a
      sustained monitoring test, with drift/drop counters visible and no hidden
      backlog growth.
- [ ] Timestamped MIDI/live events, monitoring, note recording, and audio
      recording have deterministic simulated-host tests requiring no physical
      device. Audio recording is proven as the immutable in-memory take with its
      original PCM, stamps and valid prefix. No timestamp-capable live input adapter enters a production path
      while ADR-0022 is not `Accepted`; a source with genuinely no timestamp
      declares `Arrival` as `unmeasured` under ADR-0032 clause 19.
- [ ] Count-in, metronome, loop recording, sustain, stop, and panic order
      correctly at quantum and loop boundaries. Every take and loop pass retains
      its arm-time replace/overdub intent across those boundaries.
- [ ] Enabling meters, scopes, or OSC/visualizer subscribers cannot alter audio,
      block the renderer, or make a headless plan require GUI-owned state.
- [ ] Retired resources are reclaimed off-thread under saturation tests.
- [ ] A control-thread reader's active-plan acknowledgement names the plan
      that became active at its reported quantum boundary and renders from
      that boundary on, across swaps, refused candidates and failed compiles.
      Only the retiring plan's ADR-0009 fade tail may also sound after that
      boundary, and only until its fade ends. A failed callback delivers no
      audio from either plan under ADR-0009; the reader sees that failure with
      the acknowledgement, which then claims no rendered output for that
      callback. Mapping the acknowledgement to a project revision shown in
      GUI/MCP stays in the exit gate above.
- [ ] Before a production live adapter is enabled, ADR-0054 reselection and
      P03-R004's width validation cover the producer partition this gate admits.

The exit gate above additionally requires physical-device recovery, sustained
physical monitoring, measured latency and error bounds, ADR-0022 acceptance,
retained platform and adapter evidence, production timestamped live input, the
GUI/MCP project revision, and the mixed-producer item.

## Phase 10: Project Core V2 and Application Core V2 migration

Do not begin the broad GUI migration in
[Phase 11](#phase-11-gui-and-workflow-migration) before Sound Core V2 has passed
the offline render gates above and the [Phase 9A engine gate](#phase-9a-engine-gate).
Phase 12 still requires Phase 9's complete exit gate. Until then, `LegacyProjectLowerer`
remains the boundary and the current project format remains the production
format.

Phase 10 is deliberately split into five gated migrations. It is not one large
model replacement hidden behind a single exit gate. The application must be
able to run a mixed state during this phase: a canonical V2 document and
application operation may still drive V1 through a temporary runtime adapter,
while the same revision compiles to Sound Core V2 for comparison.

### Target state partitions

```text
ProjectDocument                         persisted, canonical
|-- Metadata
|-- Assets
|   |-- Pattern
|   |-- AutomationClip / ControlClip
|   |-- NoteGraph
|   |-- ModGraph
|   |-- SampleAsset
|   |-- SampleMap / SampleZone definitions
|   |-- TuningDefinition
|   `-- future Wavetable / Impulse / AudioClip assets
|-- InstrumentInstances
|   `-- InstrumentInstance
|       |-- owned PatchDefinition / sound-design graph
|       `-- owned ChannelStrip / ordered inserts
|-- Timeline
|   |-- Tracks
|   |   |-- InstrumentTrack
|   |   |-- AutomationTrack
|   |   |-- AudioTrack (later implementation)
|   |   `-- GroupTrack (later implementation)
|   |-- Placements
|   |-- TempoMap
|   |-- TimeSignatures
|   `-- Sections / markers
|-- MixerGraph
|   |-- references to instance-owned ChannelStrip entities
|   |-- GroupBus
|   |-- ReturnBus
|   `-- MasterBus
|-- ControllerMappings
`-- EditorMetadata                       persisted presentation intent only

RuntimeSession                           never reconstructed into the document
|-- transport/playhead and preview state
|-- transient selected/armed objects (persisted focus is EditorMetadata)
|-- live input, monitoring, recording, and device connection state
`-- compile and active-plan coordination

UserSettings                             persisted outside the project
|-- audio/MIDI device preferences
|-- default author/directories
`-- global UI preferences

HostConfig                               deployment/service-owned
|-- MCP/OSC endpoints and protocol policy
|-- enabled platform/features and authorization policy
`-- default HostProfile / render resource budgets

RuntimeJobs                              revision-pinned, cancellable
|-- render/export/analysis/conversion jobs
|-- progress, cancellation, diagnostics, and receipts
`-- retained project/asset snapshot for job lifetime

RuntimeTelemetry                         lossy observation only
|-- meters/scopes/CPU/voice state
|-- underrun/drop counters
|-- active render revision
`-- observation/OSC subscriber state
```

The accepted Phase 0B STATE contract and ownership ledger decide borderline
cases. Focused instrument, authored transport loop and sequenced glide are
project content; solo, active transport, recording state and keyboard octave
are not. Preserve authored editor layout but omit the approved derived canvas
size. No field stays in a project merely because a save path can reach it.

### Phase 10A: Canonical project model and stable identity

#### Work

- Introduce `ProjectDocument` as the sole persisted authority. It is plain
  authoring data: no audio-thread objects, command senders, GUI widget state,
  locks, atomics, compiled programs, device handles, or runtime telemetry.
- Resolve P07-R001: define canonical note-processor racks and Note Grid graphs,
  including native processor order, event timing, stable occurrence identity and
  bounded runtime source admission. Qualify saved-input lowering before enabling
  each execution consumer; unsupported execution remains explicit. V1 import
  differences and losses follow ADR-0102's best-effort policy, not an obligation
  to emulate V1 sound/timing/seed behavior. Product conversion is Phase 10D.
  This is distinct from Phase 7's finite standalone Note YAMS source (ADR-0060).
- Give every persistent domain concept an opaque newtype identity. At minimum:
  project asset, patch definition, instrument instance, node, parameter, track,
  placement, clip, automation lane, channel, bus, sample, graph, mapping, and
  editor-layout identities.
- Identity must not encode module type, display order, vector position, scope,
  or user-visible name. A node called `flt-1` may be displayed that way, but its
  correctness must not depend on the prefix.
- Define one central duplication/remapping service for copy, duplicate, import,
  template instantiate, patch fork, and project conversion. References are
  deliberately remapped or explicitly bound under PID-INV-003. Missing required
  bindings produce diagnostics and refuse the entire candidate before publication;
  permitted absence is explicit. No reference silently points at the object that
  later occupies a reused slot.
- Introduce `PatchDefinition` as the sound-design content owned by one
  `InstrumentInstance` under STATE-INV-004. It owns the authoring node graph,
  defaults, descriptions, interface, canonical asset references/preparation
  intent, and patch-level processing. Templates and independent duplication use
  the same graph schema with fresh owned identities. Shared editable definitions
  require a future decision; they are not introduced by this migration.
- Introduce `InstrumentInstance` with its owned patch and one owned channel. It
  owns performance configuration such as polyphony, allocation mode, tuning,
  glide, MIDI/controller mapping, and instance parameter overrides.
- Introduce `TuningDefinition` as authored project data with stable identity,
  reference pitch, scale/mapping semantics, and optional Scala/KBM source or
  asset references. An `InstrumentInstance` references it or the declared
  project default; the prepared frequency table is compiled data, not the only
  persisted representation.
- Separate sample audio identity from sampler mapping. `SampleAsset` owns source
  audio/provenance; `SampleZone` owns key/velocity ranges, root/tuning, playback
  region, loop, gain, and selection policy; a reusable `SampleMap` groups zones.
  The initial one-sample sampler is represented as one zone rather than a
  special incompatible model.
- Use the accepted product ownership and binding law:

```text
InstrumentTrack -- optional typed binding --> InstrumentInstance
                                              |-- owns PatchDefinition
                                              `-- owns ChannelStrip
```

- Several event tracks may explicitly bind the same instance. TrackPerformanceMix
  retains each track's volume/pan/mute before the instance channel stage, and
  TrackSendBinding retains every track send with a typed bus target. Do not move
  these values onto the common channel or merge the two gain stages.
- Native documents may retain differing shared-instance track controls/sends
  for editing. Rendering initially requires the existing LOWER equal-control/
  equal-send subset; differing values produce explicit diagnostics until a
  native execution law is qualified. Best-effort V1 project conversion retains
  supported authored data with explicit execution diagnostics and may open
  editing-only under FORMAT-INV-006. This storage law does not qualify rendering.
- Split patch-level sound processing from channel inserts. Give patch output
  trim, instance trim, and channel fader distinct identities and target paths.
- Keep patterns instrument-neutral. Placement and track binding supply source,
  channel, and scope context during event compilation.
- Remove persisted per-note track ownership where it is vestigial. Keep editor
  voice lane and event-source identity as distinct concepts.
- Split automation by owner:
  - clip automation: relative and follows a placement;
  - track automation: absolute song timeline owned by a track;
  - project automation: buses, master, and project-scoped targets;
  - tempo map: separate time-domain authority.
- Use stable relative target references in reusable clips:

```text
ThisTrack.PerformanceMix.Volume
ThisTrack.Source.Channel.Volume
ThisTrack.Source.OutputTrim
ThisTrack.Source.Node(NodeBindingSlotId).Param(ParamKey)
```

- A reusable clip owns each `NodeBindingSlotId`; its relative node targets
  reference those slots rather than concrete `NodeId` values. Each placement
  supplies explicit slot-to-node bindings or permitted explicit absence. Slot
  IDs participate in the owned copy closure, and destination nodes never bind by
  equal name, local ordinal or graph position. 10A must implement/validate this
  schema before admitting a relative-node consumer.
- Use explicit stable targets for cross-track and project automation.
- Make `AutomationTrack` a first-class track kind with no instrument instance or
  audio channel. It produces parameter/control events only.
- Support an optional target binding for an automation track so lanes can use
  `ThisTarget` relative addressing.
- Reserve `AudioTrack` and `GroupTrack` variants only when their semantics are
  ready; do not persist empty placeholders solely for future compatibility.
- Move persistent presentation intent into typed `EditorMetadata` keyed by
  stable project identities: node positions, groups, canvas layout, colors, and
  other information intentionally saved with the document.
- Keep transient selection, hover, open popups, drag state, scroll caches, live
  meters, and compile progress out of `EditorMetadata`.
- Persist analyzer/monitor nodes and their authored display/DSP settings only
  when they are intentional project content. Runtime sample buffers, FFT frames,
  subscriber lists, freeze snapshots, meter peaks, and OSC connection state are
  never `EditorMetadata` or graph serialization fields.
- Give each immutable document snapshot one Application revision and the
  document an optional stable project seed. APP-INV-001's instance-qualified
  revision identifies a runtime snapshot; never persist/reuse it as the next
  open's precondition. Subsystem generation counters may remain caches but are
  not competing notions of document truth.

#### Exit gate

- [x] The ownership ledger maps every persisted V1 value to exactly one V2
      document field or an explicit removal decision. See accepted
      [REV-P10A](reviews/phase-10a-exit-review.md) for the complete native
      ownership/Work audit, explicit constant/dormant-field dispositions and
      the separate best-effort product-import boundary under ADR-0102.
- [x] No V2 domain reference relies on a raw primitive, type prefix, display
      name, vector position, or current engine slot. See the
      [current-source reference audit](phase-10a-stable-reference-audit.md) and
      [verification record](reviews/phase-10a-stable-reference-quality-results.json).
      This does not qualify remaining V1 value conversion or saved-source lifecycle.
- [x] An automation-only track requires no dummy instrument, channel strip, or
      meter. See the [boundary audit](inventories/automation-only-track-boundary.md)
      and [verification record](reviews/phase-10a-automation-only-track-quality-results.json).
- [x] Independent instrument duplicates own remapped patches/channels; multiple
      tracks may explicitly bind one instance while retaining both gain stages,
      every send and distinct track/instance automation. Differing shared-track
      controls remain valid editing-only native data until execution is qualified.
      See the [authoring boundary audit](inventories/instrument-copy-boundary.md)
      and [verification record](reviews/phase-10a-instrument-copy-quality-results.json).
- [x] A one-sample sampler and a multisample-ready map use the same zone/mapping
      model; adding a second key/velocity zone does not require a voice, project,
      or GUI data-model replacement. See the
      [joined growth evidence](phase-10a-exit-evidence-trace.md#sampler-growth-proof)
      and [verification record](reviews/phase-10a-sampler-growth-quality-results.json).
      This structural result does not qualify the separately assigned saved-source
      publication, seek, coexistence or whole-performance fidelity obligations.
- [x] Project/default and per-instance tuning references round-trip without
      persisting prepared runtime tables as canonical truth. See the
      [boundary audit](inventories/sample-tuning-boundaries.md) and
      [verification record](reviews/phase-10a-sample-tuning-quality-results.json).
- [x] A reusable pattern or automation clip contains no accidental concrete
      track or instrument dependency.
      See the [reusable-source boundary audit](inventories/reusable-source-boundary.md)
      and [verification record](reviews/phase-10a-reusable-source-quality-results.json).
- [x] Serializing `ProjectDocument` requires no GUI or engine snapshot.
      See the [boundary audit](inventories/project-serialization-boundary.md) and
      [verification record](reviews/phase-10a-project-serialization-quality-results.json).

The native model and its retained field ownership remain complete obligations.
ADR-0102 separates best-effort V1 product conversion (10D) from native 10A
qualification; conversion losses cannot stand in for missing retained V2 fields.
Whole-project V1 sound/timing/seed parity is not a 10A acceptance criterion.

### Phase 10B: Application operations and transactions

#### Work

- Introduce Application Core V2 as the only mutation boundary for persisted
  project state. GUI, MCP, CLI, importers, tests, and future hosts submit the
  same typed operations.
- Define an operation vocabulary around domain intent rather than engine
  commands: create track, connect nodes, set parameter base value, place clip,
  edit automation, import asset, change routing, fork patch, and similar
  operations.
- Define a common operation result containing:
  - input and resulting project revision;
  - effect: `complete`, `partial`, or `none`;
  - diagnostics with stable codes, severity, and object paths;
  - created and affected domain IDs where applicable;
  - compile impact: `None`, `Controls`, or `Plan`, following
    [APP-INV-003](specs/spec-application-operations.md#invariants). The compile
    coordinator selects detailed timeline, graph, asset or full-plan preparation
    within `Plan`.
- Keep committed effect and compilation outcome independent. An atomic Script
  source edit that stores the text has complete effect even if later compilation
  fails; report that failure as a separate revision-bound runtime observation.
  Reserve partial effect for explicitly non-atomic bulk work, following
  [APP-INV-003/005/007](specs/spec-application-operations.md#invariants).
- Make multi-object edits atomic by default. An operation validates against one
  input revision, constructs a candidate document, checks invariants, and then
  publishes one resulting revision.
- Permit explicitly partial import/conversion operations only when every skipped
  object is represented in the result and the caller opted into partial
  behavior.
- Support optimistic concurrency with an expected base revision. A stale
  frontend receives a conflict result; it does not overwrite a newer project or
  infer success from queued engine commands.
- Separate operation validation from Sound Core compilation. A structurally
  valid authoring edit may still fail to compile; the edited document remains
  visible while the previous valid render plan continues sounding.
- Add a compile coordinator that coalesces superseded project revisions without
  hiding which revision is editing, compiling, rejected, or audible.
- During coexistence, provide a narrow V1 runtime adapter that applies a
  committed project operation or full document projection to V1. V1 commands
  are an implementation detail, not the public application API.
- Make read APIs consume immutable project snapshots plus separately identified
  runtime telemetry. A read must say which project and active render revisions
  its result describes where that distinction matters.
- Define `CommitRecordedTake` and `ImportRecordedAudio` as ordinary atomic
  application transactions. They validate the target still exists, map the
  engine-epoch result into musical/project time, retain overflow/latency
  diagnostics, create stable note/asset/placement IDs, and obey replace/overdub
  semantics without letting the audio thread edit canonical state.
- Add a revision-pinned job service for render, export, audio analysis, symbolic
  analysis where asynchronous, and conversion. Starting a job captures one
  immutable project/asset snapshot; progress/cancellation/result state is
  runtime data and job completion does not silently mutate the document.
- Keep pure symbolic analysis and composition transforms below frontend wire
  types. They consume canonical domain snapshots and return domain results or
  proposed application operations; they do not depend on `EngineState`, MCP
  DTOs, or GUI state.

#### Exit gate

- [x] GUI-independent tests can perform representative edits using only
      application operations and inspect the resulting document revision.
- [x] The same operation produces the same document and diagnostics through
      direct, MCP, CLI/import, and test adapters.
- [x] A failed compile leaves the committed authoring revision inspectable and
      the previous valid render revision audible.
- [x] No operation reports complete effect when a requested object, field, or
      asset was dropped.
- [x] No public application operation exposes V1 or V2 engine command types.
- [x] Note/audio recording results commit through the same transaction,
      history, diagnostics, and optimistic-concurrency rules as hand edits.
- [x] A long-running job remains pinned to its named revision while later edits
      continue, can be cancelled, and never reports output as belonging to a
      newer project revision.
- [x] Symbolic analysis/composition domain code imports no MCP, GUI, or audio-
      engine state types.

The eight gate witnesses are verified in [REV-P10B](reviews/phase-10b-exit-review.md)
and the [complete quality receipt](reviews/phase-10b-exit-quality-results.json).
Accepted phase review also closes the existing CAP-0251/CAP-0084 replacement
inventory with atomic domain operations and actual runtime/PCM witnesses.
Phase 10B is complete. The maintainer activated 10C on 2026-11-05; 10D and
10E remain not started.

### Phase 10C: History, dirty state, save, and recovery

Scope: experimental Project/Application Core and concrete development consumers.
Product migration and native durable recovery remain the named first-consumer
obligations P10C-R001 through P10C-R003 below. This phase does not claim those
paths migrated or weaken their existing safety/data/protocol guarantees.

#### Work

- Use ADR-0015's accepted measured hybrid: bounded whole-document history
  snapshots with shared immutable asset blobs, conservative retained backing
  admission and explicit trim. No automatic eviction or product history depth
  is promised.
- Preserve gesture coalescing at Application transaction boundaries, including
  immutable local/external origin and one history entry per completed gesture.
- Restore compound edits as one whole transaction: create/place, reference
  cleanup/deletion, fork/rebind and song reset/factories must never restore a
  partial document. Product converter/import/copy paths retain P10C-R001/R002;
  current privileged raw-owner preparations are not Application history edits.
- Derive saved/dirty state from stable history identity relative to successful
  manual publication, independent of revision ordinal or subsystem fingerprints.
  Product fingerprint/untracked-mutation removal is P10C-R001/R002 and remains
  conditional on every persisted mutation entering the operation boundary.
- Save immutable canonical captures at named revisions, never engine mirrors,
  GUI overlays or asynchronously reconstructed state. Preserve ordered atomic
  publication, path ownership, permission behavior and failure semantics.
- Feed manual save, Save As, Export Copy, autosave, recovery and same-lifetime
  rollback the common canonical capture. Qualify in-process recovery ownership
  and ordering; native crash/reopen supersession requires P10C-R003.
- Keep large immutable assets memory-bounded through shared blobs, measured
  history backing and explicit retention grants. Trim must not invalidate the
  current document or its references.
- Keep current/history/capture/save/recovery/compile/runtime/job owners alive.
  Orphan collection is an explicit off-thread operation with a dry-run/reference
  report and credits only actual release. Deleting a project reference cannot
  race an active plan or make undo unrecoverable. Exercise actual native runtime
  and job consumers, not generic pins substituted for those owners.
- Use ADR-0019's coherent local/external history with immutable attribution.
  Origin is not authorization; external adapter/auth migration remains 10E.
- Preserve existing atomic replacement, destination permissions and recovery
  lifecycle guarantees in the qualified hosts. Product consumers remain
  P10C-R001/R002, and native durable recovery metadata remains P10C-R003.

#### Exit gate

Accepted in [REV-P10C](reviews/phase-10c-exit-review.md) on 2026-11-06 under
the maintainer-approved scope and residuals below. No later phase is activated.

- [x] Every persisted operation within the qualified Application-owned lifetime
      is undoable, or its non-undoable lifecycle/reclamation intent is explicit
      before execution. Frontend/raw-owner bypass removal remains P10C-R001/R002.
- [x] Undo to the saved history identity reports clean without engine, GUI,
      sample-library or mixer fingerprints, including raised allocation floors,
      branch replacement, redo and trimmed markers.
- [x] The actual development-host save/export/autosave/recovery consumers use
      semantically equivalent canonical document/assets for the same named
      revision. Same-lifetime rollback uses that capture and restores content
      at a fresh revision. GUI/MCP equivalence remains P10C-R001/R002; native
      recovery encoding/order remains P10C-R003.
- [x] Save proceeds while real audio renders because its immutable source is
      canonical data, not synchronized runtime reconstruction. The actual V1
      development-projection witness establishes this owner independence;
      it does not certify native V2 DSP, rename-instruction overlap or deadlines.
- [x] Undo/redo, dirty state and in-process recovery remain correct under failed
      compilation, stale expected revisions and large immutable assets. Actual
      native runtime/job pins survive reference removal, history trim and
      collection until cold retirement or exact terminal release.

#### Named first-consumer obligations

| ID | Owner | Required before use |
|---|---|---|
| P10C-R001 | 10E external/service/facade migration | MCP/CLI/importer saves and rollback use common captures/markers and coherent history; no supported external persisted mutation may use raw-owner or engine/session/SharedSong bypasses. This covers the whole public raw-owner preparation/publication class, including every plan_legacy_* path, prepare/commit, prepare_copy and prepare_pattern_note_rack. Wrap eligible in-document transformations in Application transactions, use an explicitly non-undoable fresh-lifetime open where policy requires it, or remove the unsupported surface before exposure. Bare new-lifetime constructors, including OpenInstanceRegistry::open/open_with, open_legacy_project* and copy_independent*, are not product open handlers: their adapters must declare non-undoable open intent and obey APP-INV-005/protected lifetime replacement before publication. |
| P10C-R002 | Phase 11 GUI/workflow migration | GUI undo/gestures, saved/dirty state, save/export/autosave/recovery and import/converter/copy/note-rack workflows use the same Application authority. Remove view-owned persistence, fingerprints and untracked mutation escape hatches only after every persisted mutation across GUI and external frontends, including P10C-R001, passes that boundary. No view is queried to complete a capture. |
| P10C-R003 | Mandatory 10D delivery before its exit | Implement and qualify a concrete versioned native recovery codec with durable capture/head/order metadata and asset ownership; 10D cannot exit with this obligation merely named or still open. No native recovery consumer, including an earlier 10E consumer, may claim or activate support before that qualification. Crash/reopen, failed cleanup and repeated semantic states cannot make stale cleanup delete or an old head supersede a newer eligible capture. Do not infer order from timestamps or serialize ephemeral in-memory capabilities as durable authority. Preserve existing atomic/permission/recovery policy and PID-INV-002's persisted-file scope; no extra ID log or hidden close/discard checkpoint is introduced. |

The class-wide bypass obligation does not authorize an in-document V1 project
merge. ADR-0102 still requires a fresh untitled, unsaved document for every
supported V1 project import. Strict standalone patch/group-template policy stays
unchanged until separately approved. Native-format and supported protocol breaks
retain their separate approval/versioning requirements. Every later expansion
inherits these obligations before its first consumer, even if a phase label
would otherwise put the work later. APP-INV-005 still governs product open and
runtime retirement. A bare owner constructor is not a substitute for an explicit
non-undoable lifecycle intent and protected Application replacement.

### Phase 10D: Project Format V2, assets, and conversion

#### Work

- Discharge P10C-R003 before Phase 10D may exit: implement and qualify a concrete
  versioned native recovery codec with durable capture/head/order metadata and
  asset ownership. Exercise crash/reopen, failed cleanup and repeated semantic
  states; stale cleanup cannot delete a newer eligible head. No timestamp or
  ephemeral in-memory capability is durable ordering authority. Preserve atomic
  replacement, permission/recovery policy and PID-INV-002's persisted-file scope;
  do not add an ID log or hidden close/discard checkpoint. This obligation may
  not exit 10D still open or merely reassigned to consumers.
- Native load/import handlers declare non-undoable open intent and satisfy
  APP-INV-005/protected lifetime replacement before publication. Bare
  OpenInstanceRegistry::open/open_with, open_legacy_project* and copy_independent*
  constructors are not product handlers. ADR-0102 still requires a new untitled,
  unsaved document for every supported V1 project import; strict standalone
  patch/group-template policy remains unchanged until separately approved.

- Define a typed format envelope with an exact discriminator and format version.
  Parsing must reject unsupported versions before deserializing them as the
  current model.
- Separate four steps with distinct result types:
  1. decode the container/envelope;
  2. migrate or convert its version;
  3. validate references and domain invariants;
  4. open the resulting `ProjectDocument` and compile it.
- Unknown or removed fields must never disappear silently. Either reject them or
  retain/report them under an explicit compatibility policy chosen for that
  format version.
- Keep JSON as the initial inspectable document encoding unless measurement or a
  concrete feature requires another encoding. Format V2 is about ownership,
  validation, and versioning, not gratuitous binary serialization.
- Define a project package manifest for embedded assets. It records document
  entry, asset entries, content type, size, content digest, and stable asset ID.
- Give samples, wavetables, impulse responses, scripts/bytecode sources where
  appropriate, and future audio clips one asset-reference model.
- Distinguish source representation from prepared runtime representation:
  - preserve declared/native sample rate, channel layout, encoding metadata,
    source digest, and authored crop/loop/zone information;
  - derive renderer-rate PCM, mipmaps, resampling kernels, decoded impulse
    responses, and similar caches from source plus preparation settings;
  - key prepared caches by source digest and preparation profile rather than
    treating an eager 48 kHz conversion as canonical project data.
- Define source provenance and privacy. Imported local paths, recording device
  names, timestamps, and external URIs have explicit persist/package/redact
  policy and are not leaked in portable projects by accident.
- Define asset lifecycle and garbage collection across document snapshots,
  history, autosave/recovery, active plans, and jobs. Removing the last visible
  project reference does not destroy a blob still required for undo or render.
- Decide embedded versus external assets explicitly:
  - embedded assets produce a portable package;
  - external assets retain a declared URI/path plus expected digest;
  - missing or digest-mismatched assets produce structured diagnostics;
  - silent replacement by a same-named file is forbidden.
- Use immutable or copy-on-write asset blobs so project snapshots, undo, offline
  render, and compilation can share canonical source data safely. Separately
  keyed prepared caches may be shared where their preparation profile matches.
- Align standalone patch/preset and template formats with the same canonical
  node, parameter, identity, and asset types. A preset may be a smaller envelope,
  but it must not maintain a second incompatible graph schema.
- Make sample maps/zones and tuning definitions use the same asset/reference
  and conversion machinery. Full disk streaming, slicing, and AudioTrack remain
  deferred features, but their source identity and prepared-data boundary must
  not require a new project asset taxonomy.
- Build the standalone best-effort V1 project converter under ADR-0102 and
  FORMAT-INV-006. Recognize source 1.0/1.1 through a frozen catalogue checked
  against the pinned current V1 loader, without a shipping V1 engine/module
  dependency. Report every omitted/replaced value and unqualified execution
  behavior, then validate/publish one new unsaved native document. It must:
  - convert every current instrument into one `InstrumentInstance` with one
    owned `PatchDefinition` and one owned `ChannelStrip`;
  - convert each current sequencer track into an `InstrumentTrack` with its
    optional typed instance binding, separate TrackPerformanceMix and all sends;
  - preserve explicit shared-instance track bindings under STATE-INV-004,
    including differing controls/sends as valid editing-only native data with
    execution diagnostics; never invent instances or silently collapse controls;
  - convert current pattern host-track automation into relative clip
    automation;
  - convert pinned automation into track/project automation as appropriate;
  - convert module, effect, send, bus, sample, graph, and GUI-layout references
    to stable V2 identities;
  - report every default, repair, ambiguity, omission, and unsupported object.
- Resave bundled examples and regenerate schema fixtures after the format is
  selected. Permanent backward-compatible deserialization is not required.
- Compile and round-trip every programmatic built-in patch and group template,
  not only files under the bundled examples directory.
- Add a semantic project digest independent of JSON field ordering and pretty
  formatting. Use it for round-trip and migration tests, not as an audio digest.

#### Exit gate

Accepted for Pertylizer Studio on Linux x86_64 on 2026-12-12. The
[exit evidence](phase-10d-exit-audit.md#december-exit-evidence) maps the ten
criteria to their executable controls. Per Jonsson, the repository maintainer,
owns the deferred Windows and macOS tests before the first
supported Studio file workflow on each platform.

- [x] P10C-R003 is delivered and qualified by actual native recovery codec tests:
      version/discriminator and asset validation, crash/reopen, failed cleanup,
      repeated semantic states and stale-head/deletion refusal. No native recovery
      consumer, including an earlier 10E consumer, claims or activates support
      before this qualification. The in-memory coordinator/test archive is not
      evidence of native durable ordering. Explicit non-undoable opens obey
      APP-INV-005 and ADR-0102's fresh-document policy.

- [x] Every bundled example converts to a valid native document with an empty
      unexplained-loss set; explicit reported loss is permitted under ADR-0102.
      The source-field/capability corpus exercises every prescribed report/refusal
      and confirms that native round trips need no V1 runtime or parity claim.
- [x] Load-save-load preserves the semantic project digest, asset digests,
      stable identities, editor metadata and permitted explicit absences. Invalid
      typed references refuse before open; valid editing-only content retains
      authored intent and reproduces actionable compile diagnostics.
- [x] A newer, older, malformed, or wrongly discriminated file cannot be
      mistaken for the current format.
- [x] Missing, corrupt, or mismatched embedded/external assets are named before
      playback or render and cannot produce an apparently clean load.
- [x] Standalone patches/templates and full projects share one graph and
      parameter serialization model.
- [x] All built-in patches, group templates, sample maps/zones, and tuning
      definitions validate, round-trip, and compile or produce an intentional
      named exclusion.
- [x] Source/native asset identity survives preparation at two render sample
      rates; cache differences do not alter the semantic project digest.
- [x] Asset orphan collection preserves blobs retained by undo, recovery,
      active plans, and jobs, and provenance redaction follows package policy.
- [x] `LegacyProjectLowerer` is no longer needed for newly saved projects.

### Phase 10E: V2 MCP design and service integration

Design MCP around [V2 workflows](../mcp/README.md). Use V1 as a reference
for useful behavior, algorithms and tests. The ledger accounts for prior
capabilities without requiring tool parity, code migration or protocol reuse.
Keep approved retention and external contracts in force until explicitly revised.
CLI, import, OSC, jobs and public facade work remain in this phase.

[ADR-0109](decisions/ADR-0109-local-mcp-delivery.md) satisfies the
ADR-0039 successor condition for the local-only path. Follow the
[delivery specification](specs/spec-mcp-delivery.md). The host must pass
the transport and authorization checks before exposing new operations.

#### Work

- Discharge P10C-R001 before exposing supported external mutations: MCP/CLI/
  importer saves and rollback use common canonical captures, saved markers and
  coherent history with immutable external attribution. Cover all public
  raw-owner preparation/publication paths, including every plan_legacy_* path,
  prepare/commit, prepare_copy and prepare_pattern_note_rack. Eligible in-document
  transformations enter Application transactions; policy-required fresh-lifetime
  opens declare non-undoability and satisfy APP-INV-005 before publication;
  unsupported surfaces are removed before exposure. Bare owner constructors do
  not satisfy that host contract. No project-merge feature is authorized by this
  handoff; ADR-0102 and strict patch/template policy remain binding.
- Inherit P10C-R003 before enabling any native recovery consumer. Its concrete
  codec/order/asset qualification is a mandatory 10D delivery, not a later GUI
  implementation detail. No recovery support is inferred from test fixtures.

- Design V2 MCP edits as adapters to Application Core operations. MCP input/output
  schemas adapt the domain API but do not duplicate its validation or mutation
  rules.
- Move project reads, discovery, lint, analysis setup, and save onto immutable
  canonical snapshots plus explicitly revisioned runtime telemetry.
- Map every MCP tool from the Phase 0B capability ledger to a domain read,
  application operation, runtime-session command, telemetry subscription,
  revision-pinned job, compatibility adapter, or explicit removal. Tool count
  parity alone is insufficient; effect/revision semantics must be classified.
- Move CLI rendering, project conversion, exporters, importers, and future
  runtime-library setup onto the same Project Core and Application Core entry
  points.
- Generate or derive wire schemas, project schemas, and discovery metadata from
  the same domain and operation declarations where practical. Do not expose a
  universal untyped operation just to avoid writing adapters.
- Make batch operations application transactions or ordered transaction groups
  with explicit effect and rollback semantics. Rollback restores a canonical
  revision, never an engine-reconstructed approximation.
- Give each frontend a conformance suite over a shared operation corpus. The
  corpus asserts resulting semantic project digest, diagnostics, affected IDs,
  and compile impact rather than frontend-specific prose.
- Remove non-GUI save requests for GUI-built projects once editor metadata is in
  the canonical document; every frontend already sees the same revision.
- Keep V1 runtime adaptation behind Application Core until default cutover. MCP
  and CLI must not select correctness rules based on which engine is active.
- Put long-running render/analysis/export calls behind the common job service.
  GUI, CLI, and MCP task/progress/cancellation adapters observe the same job and
  receipt contract instead of each owning a render loop.
- Migrate OSC to the runtime telemetry/observation facade. Version the protocol,
  preserve or explicitly break each address/payload contract, and test the
  standalone visualizer as an external consumer without giving it access to
  `EngineState`.
- Separate `UserSettings` from deployment-owned `HostConfig`. Audio/MIDI user
  preferences, MCP/OSC network configuration, feature/platform capability, and
  resource budgets must each have one owner and an explicit load/default/error
  policy.
- Decide remote authorization at the service boundary. If remote mutation or
  multiple clients remain in scope, authenticate/authorize before Application
  Core operations and session commands; do not port engine-level permission or
  priority code as the domain model. If not supported, declare local-only as a
  tested host policy.
- Define a narrow public runtime/application facade and dependency-direction
  rules. Do not continue re-exporting internal engine/session implementation
  types as the accidental long-term API.

#### Exit gate

- [ ] P10C-R001's shared corpus proves canonical save/rollback equivalence,
      coherent immutable-origin history and no supported external raw-owner,
      engine/session or SharedSong mutation bypass. New-lifetime handlers satisfy
      explicit non-undoable intent and APP-INV-005, not merely owner construction.
      Any native recovery consumer first verifies completed P10C-R003.

- [ ] GUI-independent MCP, CLI, importer, and direct-operation tests produce the
      same canonical document for the shared conformance corpus.
- [ ] MCP save and rollback cannot flatten or omit editor metadata because they
      never reconstruct it from the engine.
- [ ] Batch rollback, stale-revision conflict, partial import, and failed compile
      have one effect/diagnostic vocabulary across frontends.
- [ ] No non-GUI service mutates persisted project state through `SynthSession`,
      `EngineCommand`, `SharedSong::write`, or an equivalent bypass.
- [ ] The GUI is the only remaining frontend awaiting view-by-view migration in
      Phase 11.
- [ ] Every current MCP tool, CLI command, OSC message, public facade entry, and
      external consumer has a tested adapter or an explicit removal/break
      decision recorded in the capability ledger.
- [ ] Render/analysis progress and cancellation are consistent across GUI, CLI,
      and MCP; no frontend blocks a service executor for the duration of DSP.
- [ ] OSC/visualizer consumes revisioned telemetry without importing engine
      state, and protocol-version mismatch is visible rather than silent.
      Before enabling any facade/OSC/visualizer subscription, qualify opening,
      consuming, saturating and closing it against unchanged canonical project
      bytes, semantic digest, revision, active plan and audio, absent an explicit
      authored edit. Buffers, FFT frames, peaks, freeze snapshots, subscribers and connections
      never enter the project or editor metadata (ADR-0027/P05-R002).
- [ ] Host/service configuration and authorization cannot mutate project truth
      or leak onto the audio thread.

## Phase 11: GUI and workflow migration

### Work

- Discharge P10C-R002 across GUI undo/gestures, saved/dirty state, save/export/
  autosave/recovery and import/converter/copy/note-rack workflows using common
  Application authority. No GUI frame supplies or overlays canonical save data.
  Remove fingerprints, view-owned persistence and untracked mutation escape
  hatches only after every persisted mutation across GUI and external frontends,
  including P10C-R001, passes the operation boundary. The whole raw-owner class
  remains covered; product opens declare non-undoability and satisfy APP-INV-005.
- Require completed P10C-R003 before native autosave/recovery activation. Native
  recovery codec/order and durable asset ownership must already be qualified
  in 10D; a private test archive or in-memory lease is insufficient.

- Migrate one view at a time behind an application-facing presenter/controller
  boundary. Each migrated view reads an immutable project snapshot and emits
  typed intents/operations; it does not hold a writable domain model.
- Keep the existing high-level views where they remain useful: Rack, Note Grid,
  Mod Grid, Pattern, Arrangement, Mixer, Sample, and analysis surfaces.
- Change their data source from engine snapshots and view-owned persistence to
  the canonical application model.
- Split GUI state into:
  - persisted `EditorMetadata` edited through application operations;
  - transient per-view interaction state such as selection, scroll, drag,
    popup, and cached geometry;
  - revisioned runtime telemetry read through a separate facade.
- Remove save-time GUI overlays as soon as each corresponding editor-metadata
  field has a canonical owner. A view must never be queried to complete a save.
- Move domain validation, ID creation/remapping, reference cleanup, and compound
  mutation semantics out of view code. GUI code chooses user intent and
  presentation, not project invariants.
- Introduce a compiler-status surface:
  - editing revision;
  - compiling revision;
  - active/audible revision;
  - compile warnings/errors;
  - plan CPU/memory/latency estimate.
- Add host/session status surfaces without treating them as project edits:
  negotiated audio/MIDI devices, sample rate/buffer/layout, input/output/round-
  trip latency, reconnect state, input drops/drift, event overflows, record arm,
  count-in, metronome, active take, and take-commit diagnostics.
- Drive meters, scopes, analyzers, and OSC/visualizer status through the
  observation/telemetry facade. Views subscribe/unsubscribe; they never inject a
  GUI-owned buffer into a project graph or audio module.
- Present render/export/analysis through the shared job model with revision,
  progress, cancellation, warnings, output/receipt, and stale-result labeling.
- Rack edits mutate the instance-owned `PatchDefinition` or its instance
  override through transactions. Independent duplication remaps the complete
  owned graph/channel closure. Shared editable patches are a future extension
  requiring a separate decision.
- Mixer strips represent `ChannelStrip`/`BusId`, not instruments.
- Track headers render controls appropriate to the track kind:
  - instrument track: source binding, note controls, its TrackPerformanceMix
    and sends, with the bound instance channel shown as a distinct stage;
  - automation track: target binding, enable/bypass, lane controls;
  - group track: bus controls;
  - audio track later: clip and input controls.
- Add automation-track creation and editing without showing a dummy instrument,
  VU meter, or audio solo semantics.
- Distinguish automation-track enable/bypass from audio mute/solo. Disabling an
  automation layer must reveal the underlying base/other layers; it must not
  latch the last emitted value.
- Surface conflicting absolute automation writers and scope-invalid modulation
  as compiler diagnostics at the relevant lane/node.
- Preserve text-edit input gating, undo coalescing, atomic save, recovery, and
  other existing project-safety behavior through the application operation
  layer.
- Decompose the current application backend by responsibility only as views
  migrate. Do not perform a separate cosmetic rewrite or one-shot file split;
  remove obsolete coordination fields when their last direct-mutation caller is
  gone.

### Exit gate

- [ ] P10C-R002 is discharged: GUI history/dirty/save/export/autosave/recovery
      and import/converter/copy/note-rack workflows use the common Application
      authority and canonical captures. Fingerprint/bypass removal follows
      coverage of every persisted mutation across GUI and external frontends,
      including P10C-R001. Native autosave/recovery requires completed P10C-R003;
      product opens obey explicit non-undoable intent and APP-INV-005.

- [ ] All structural audio edits compile off-thread and publish a complete plan.
- [ ] No view writes persisted state that the canonical project snapshot cannot
      see.
- [ ] Saving never waits for, requests, or overlays state from a GUI frame.
- [ ] The mixer, arrangement, Rack, automation, YAMS, Note Grid, and Mod Grid
      workflows operate against V2 concepts without V1 engine mirrors.
- [ ] GUI operations pass the same application conformance corpus as MCP, CLI,
      and direct-operation adapters.
- [ ] Compile failures are actionable and do not stop the last valid sound.
- [ ] Recording a note take or audio sample, then committing/undoing it, follows
      the same Application Core history path as an equivalent manual edit.
- [ ] Before enabling each migrated scope/analyzer/observer view, qualify opening,
      consuming, saturating and closing its subscription against unchanged project
      bytes, semantic digest, revision, audio and active plan except where an
      explicitly persisted analyzer node itself was edited. Closing releases the
      subscription; buffers, FFT frames, peaks, freeze snapshots, subscribers and connections
      remain runtime state under ADR-0027/P05-R002.

## Phase 12: Default cutover and V1 retirement

### Preconditions

- Every supported module either has a native V2 node or a reviewed intentional
  exclusion.
- The reference project corpus renders successfully through V2.
- Live, offline, analysis, CLI, and future runtime-library paths use the same
  render core.
- Project load/save no longer reconstructs canonical state from V1 engine
  snapshots.
- V2 passes all quality, real-time, determinism, and workflow gates below.
- The capability ledger has no unclassified reachable entry and no migrated
  tested-only subsystem mistaken for a product requirement.
- Host-I/O simulation, recording, job cancellation, OSC/visualizer protocol,
  public facade, feature matrix, MSRV, and supported-platform gates pass.

### Work

- Make V2 the default engine for development builds, then release builds.
- Keep one temporary opt-in V1 fallback for a bounded release window only if it
  materially helps diagnose regressions.
- Stop adding engine-level features to V1 after V2 becomes the development
  default.
- Remove V1-specific command rings, control snapshot mirrors, deferred-drop
  protocols, graph rebuild paths, and duplicated offline orchestration once no
  caller remains.
- Rename `synth_engine_v2` to the final engine crate name only after V1 removal.
- Reassess `synth_core`: move module-catalog-specific parameter types outward so
  the core contains genuinely shared domain and runtime contracts.
- Update architecture documentation, screenshots where UI changed, examples,
  schemas, packaging, MCP documentation, and the game-runtime plan.
- Remove dead exported V1 architecture and narrow public re-exports to the
  reviewed Project/Application/Sound/host facades.

### Exit gate

- [ ] No production path instantiates V1.
- [ ] No feature flag or hidden setting can select a stale engine accidentally.
- [ ] The V2 crate no longer carries migration-only adapters that are not needed
      for project conversion.
- [ ] The full workspace quality gate passes.
- [ ] Supported no-default/default/all-feature combinations, MSRV, Linux,
      macOS, Windows, release packaging, and the separately built visualizer
      consumer pass the declared matrix.
- [ ] All built-in patches/templates and every retained external protocol/public
      facade consumer pass conversion/compile/conformance checks.
- [ ] V1 removal is covered in release history and the new architecture is the
      only documented architecture.

---

# Part II: Target Architecture

## Layer boundaries

```text
GUI / MCP / CLI / importers / tests / runtime facade
                         |
                         v
                  Application Core V2
          operations / transactions / history
             /             |              \
            v              v               v
       diagnostics   canonical revision   compile coordinator
                           |                       |
             +-------------+-------------+         |
             |                           |         |
             v                           v         v
       Project I/O V2              ProjectGraphIr builder
    encode/decode/assets                   |
                                           v
                                    GraphCompiler V2
                                / diagnostics   \ prepared plan
                               v                 v
                         frontend feedback   RenderPlan + RuntimeState
                                                   |
                                                   v
                                          Sound Core renderer
                                                   |
                                                   v
                                  host audio/MIDI I/O + service adapters

RuntimeSession, RuntimeJobs, RuntimeTelemetry, and HostConfig are adjacent to,
not children of, the ProjectDocument. UserSettings and HostConfig are owned by
the host application/deployment outside the project package.
```

Rules:

- Application Core owns validation, transactions, history semantics, and
  project revisions.
- Project Core is optimized for authoring, persistence, and deterministic
  frontend-independent mutation.
- Project I/O owns format envelopes, version conversion, package manifests, and
  asset resolution. It does not compile or apply engine commands.
- The compiler IR contains semantic graph identities but no GUI objects or
  protocol types.
- The prepared render plan contains compact runtime identities and no user-facing
  names in the hot path.
- The renderer cannot query or mutate the project model.
- The audio thread publishes status and telemetry, never canonical project
  state.
- Runtime telemetry cannot become persisted truth merely because a frontend can
  read it.
- Host adapters own devices, external clocks, protocols, files, worker
  scheduling, and authorization. Sound Core owns none of those facilities.
- Dependencies point inward: frontend/protocol/host crates may adapt domain and
  renderer facades; Project/Application/Sound cores never import GUI, MCP, OSC,
  CPAL, standalone-visualizer, or wire-schema types.

## Authoring graph, compiler IR, and render plan

### Authoring graph

Optimized for editing, persistence, diagnostics, and user intent. It contains:

- stable IDs;
- names and descriptions;
- module and parameter declarations;
- cables;
- groups and layout;
- reusable asset references;
- automation and modulation intent;
- temporarily incomplete edits if the transaction model permits them.

### Compiler IR

Optimized for validation and transformation. It contains:

- resolved stable node and parameter IDs;
- explicit signal domain, rate, channel layout, and scope;
- explicit source and destination bindings;
- prepared asset references;
- implicit-conversion requirements;
- event and automation timelines;
- no GUI layout or transport protocol objects.

### Render plan

Optimized for execution. It contains:

- ordered operations;
- numeric input/output/parameter/state slots;
- precomputed fan-in and conversion operations;
- buffer arena layout and lifetimes;
- immutable prepared node data;
- fixed-size mutable state layout;
- event-routing tables;
- latency and tail metadata;
- stable-plan identity and project revision;
- no validation branches, strings, hash maps, filesystem paths, or construction
  logic in the render loop.

## Signal domains

Initial domains:

```text
Audio    sample streams with declared channel layout and rate
Control  constant, ramp, or bounded control-rate stream
Gate     sample-timed transitions with conventional low/high semantics
Event    timed note/controller/transport events
```

Potential future domains such as spectral frames must be added explicitly, not
encoded as arbitrary audio buffers without timing and layout metadata.

Conversions are compiler operations with documented latency and cost:

```text
Control -> Audio: interpolation/expansion
Gate -> Control: low/high value stream
Event -> Gate: event-to-gate generator
Mono -> Stereo: duplication or declared pan law
Stereo -> Mono: declared downmix
Rate N -> Rate M: explicit resampling
```

Invalid implicit conversions are compile errors. Audio-to-control conversion
requires an explicit follower/analyzer node because it is a signal-processing
choice, not a representation cast.

## Execution scopes

Initial scope hierarchy:

```text
Global
  -> Bus
      -> Channel/Track
          -> InstrumentInstance
              -> Voice
```

Outer-to-inner values may broadcast when declared compatible. Inner-to-outer
values require an explicit reduction:

```text
Global -> Voice: allowed broadcast
Track -> its InstrumentInstance/Voice: allowed broadcast
Voice -> Track/Bus/Global: rejected without ReduceSum/Mean/Max/etc.
```

The compiler must reject ambiguous scope crossings. Runtime operation order may
not decide which voice wins.

## Graph scheduling and feedback

- Acyclic dependencies are topologically scheduled once during compilation.
- Multiple sources to an input produce an explicit fan-in operation or are
  rejected according to the port policy.
- An instantaneous dependency cycle is a compile error.
- Feedback is legal only through a node/operation declaring positive latency.
- Strongly connected components may be scheduled when every cycle includes a
  delay boundary.
- Previous-quantum semantics are explicit in source or delay metadata, never an
  accidental result of reading an old buffer.
- The compiler emits the effective feedback latency in diagnostics.

## Buffer arena and operation plan

- Buffers are allocated off-thread for the compile-time quantum and admitted
  channel layout.
- Port names compile to `BufferSlot` or event/control slot IDs.
- Liveness analysis reuses storage after the last consumer.
- In-place processing is used only when the node declares safe aliasing.
- Fan-out uses shared read views unless a consumer requires mutable ownership.
- The compiler accounts for oversampling, latency compensation, and crossfade
  scratch in the plan size.
- Bounds are validated at compile time. Runtime slices are constructed from
  validated ranges without unsafe code unless a separate reviewed decision
  changes the project-wide unsafe policy.

Illustrative operation plan:

```text
Process envelope: event slot 0 -> control buffer 0
Process LFO:                     -> control buffer 1
Resolve cutoff ParamSlot 7 from base/automation/mod buffer 1
Process oscillator:             -> audio buffer 2
Process filter: audio buffer 2  -> audio buffer 3
Resolve gain ParamSlot 12 from envelope buffer 0
Process amplifier in place on audio buffer 3
Route audio buffer 3 to instrument output
```

## Resource profiles and admission

`HostProfile` is an explicit preparation input describing available/reviewed
capacity, not a bag of renderer globals. It covers at least:

- maximum host block;
- channel layouts and sample-rate/rate-factor range;
- nodes, voices, channels, buses, sends, event fan-out, and delayed events;
- parameter/control/event slots and observation taps;
- prepared immutable bytes, mutable state bytes, buffer/scratch bytes, and
  crossfade/retirement budget;
- YAMS instructions/state/emits multiplied by scope and polyphony;
- recording-result and realtime communication capacities.

Compilation produces a `ResourceReport` with requested, available, and dominant
contributors. Exceeding a hard capability is a compile/preparation error;
approaching a configurable performance budget may be a warning or configured
refusal. Runtime overflow is reserved for genuinely live bounded queues and is
counted/reported. It never silently changes authored topology, automation,
sample mapping, note expansion, routing, or polyphony.

## Node contract

A native node should provide:

```text
NodeSpec      declarative, immutable interface and metadata
prepare       off-thread construction of immutable prepared data
StateLayout   bounded mutable-state description
reset         real-time-safe state reset
process       domain-specific bounded processing
```

The generic renderer should not contain language-specific or module-specific
methods. YAMS, sampler hydration, modulation matrices, pitch-aware sources, and
visualizers are represented by node kinds, prepared assets, events, parameter
slots, or taps rather than optional methods on every module trait.

## Parameter and target model

Every runtime parameter has:

- stable owner identity;
- stable `ParamKey`;
- typed/default authoring value;
- accepted unit/range;
- response/mapping curve;
- automation support;
- modulation support and law;
- smoothing policy;
- resolved runtime slot;
- explicit scope.

Target references are stable and semantic:

```text
GlobalTarget
BusTarget(BusId, ParamKey)
ChannelTarget(ChannelId, ParamKey)
TrackTarget(TrackId, ParamKey)
InstanceTarget(InstrumentInstanceId, ParamKey)
NodeTarget(InstrumentInstanceId, NodeId, ParamKey)
RelativeTarget(ThisTrack/ThisTarget/ThisInstance, ...)
```

Typed entity IDs in a target or placement binding must resolve to declared
entities of the expected kind and declared owner before publication. A missing
node, instance, clip-owned binding slot or contradictory explicit owner is an
invalid authored reference and refuses the candidate. Parameter/port keys are
semantic keys, not entity IDs: closed schema, key encoding and value-domain
validation still apply, but a validated key unavailable in an owner's current
compiled interface is a compile/binding diagnostic. Native authored intent can
remain editing-only; it never falls through to another slot.

In particular, ADR-0008's retained script identity reserves removed local
parameter names/IDs. A reserved key with no active interface slot is diagnosed
at compilation without silently retargeting its lane. Canonical reservation
allocation belongs to an explicit Application source commit with ordered typed
name intent, before runtime compilation; its history/cursor never decreases under
undo/redo. Canonical compilation refuses unreserved names and changes no
reservations on success or failure. The experimental Phase 7 compiler retains
ADR-0008's staged source-edit allocation. Root persistence must retain the
reservation history
before a canonical script consumer is admitted; rebuilding it from current
source order is forbidden. Unknown serialized fields are still refused.

### Multiple writers

- At most one active absolute automation writer may control a target at a sample
  unless an explicit priority/blend policy is declared.
- Multiple additive or multiplicative modulators may compose according to the
  target's modulation law.
- Conflicting absolute writers are compile errors or explicit warnings selected
  by product policy; they are never resolved by iteration order.
- Disabling an automation or modulation layer recomputes the target from the
  remaining layers. The last emitted value does not latch.

## Timing model

- Musical authoring time remains tick/beat based.
- Compiler/scheduler conversion produces absolute sample time for a concrete
  tempo map and sample rate.
- Live events carry an absolute or engine-epoch sample time and are converted to
  quantum-local offsets.
- Nodes receive exact event spans for their processing segment.
- A fixed internal quantum defines control-rate evaluation and plan-swap
  boundaries.
- Host callback size is an adapter concern and does not alter synthesis,
  modulation, scripts, or automation timing.
- Offline and live rendering use the same segmenter and render operations.

## Host I/O and clock domains

- Sound Core exposes a host-driven buffer/event API and has no CPAL, MIDI,
  filesystem, network, device, or system-clock dependency.
- The host adapter owns requested and negotiated device configuration, callback
  partitioning, channel conversion at the boundary, start/stop, disconnect,
  hotplug/reconnect, and platform errors.
- Output sample time is the renderer epoch. Hardware MIDI/input timestamps are
  mapped into that epoch with a declared calibration/fallback and error bound.
- Audio input and output may use independent hardware clocks. Bounded buffering,
  asynchronous resampling/drift correction, and backlog/drop policy live in the
  host adapter and publish telemetry.
- Input, output, and round-trip latency are distinct values. Monitoring,
  preview, note recording, audio capture, and offline rendering each declare
  whether and how they compensate latency.
- A negotiated sample-rate/layout change invalidates prepared data according to
  its declared dependencies and follows an explicit stop/prepare/activate/resume
  lifecycle.
- Simulated hosts with controllable timestamps, drift, block sizes, disconnects,
  and negotiation results are the primary correctness harness; physical-device
  tests are supplementary.

## Performance, session, and recording model

Four concepts remain separate:

```text
ProjectOperation   persisted domain mutation through Application Core
SessionCommand     transport/preview/record-arm/metronome/device intent
PerformanceEvent   timestamped note/controller/expression/panic input
RecordingResult    bounded engine output awaiting an application transaction
```

- Project operations never enter the audio callback as incremental structural
  commands; they compile into plans/control timelines.
- Session commands have explicit ordering at equal sample time and do not enter
  project history unless a later application transaction commits authored data.
- Performance events carry channel/source and sufficient note identity for
  polyphonic expression. MPE/MIDI 2.0 adapters may be deferred, but the event
  identity must not preclude them.
- Note recording is based on renderer sample time, then mapped to musical time
  using the captured tempo/loop context. Count-in, metronome, replace/overdub,
  sustain/held notes, quantization, and overflow are explicit take metadata.
- Audio capture produces immutable source audio plus sample rate, layout,
  timestamp/latency, drop, and provenance metadata. Monitoring is not itself a
  persisted recording.
- `CommitRecordedTake`/`ImportRecordedAudio` validates the target revision and
  creates canonical notes/assets/placements atomically; stale targets produce a
  conflict or explicit retarget flow rather than a silent partial commit.

## Track, source, and channel model

### Product-level ownership and bindings

The accepted STATE-INV-004/ADR-0034 law governs this migration:

```text
InstrumentTrack A -- optional binding --+    InstrumentInstance
                                       +--> |-- owned PatchDefinition
InstrumentTrack B -- optional binding --+    `-- owned ChannelStrip
```

An unassigned event track and an automation-only track need no dummy source.
Independent instrument duplication produces separate owned patches and channels;
several event tracks may explicitly bind the same instance.

```text
PatchDefinition:
  owned sound-design graph, defaults, descriptions, interface,
  canonical asset references and preparation intent

InstrumentInstance:
  owned patch/channel, performance config, tuning and instance overrides
  (voice/runtime state is separate session state)

TrackPerformanceMix / TrackSendBinding:
  track volume, pan, mute and ordered sends with typed bus targets

ChannelStrip:
  instance volume, pan, mute and ordered inserts
  (solo and meter observations are separate runtime state)
```

Track controls apply to their voices before the instance channel stage. Both
stages and every authored send survive serialization and conversion. The initial
renderable shared-instance subset requires equal track controls/send lists under
LOWER. Native differing values remain valid editing-only content with explicit
render diagnostics until their execution law is qualified. Ordinary V1 conversion
refuses unqualified musical behavior before publication. Retained data is not
rendering qualification. No shared editable patch feature is introduced here.

### Automation tracks

`AutomationTrack` is a timeline/control owner with no instrument and no audio
channel. It may contain:

- absolute authored automation lanes;
- reusable automation/control clips;
- YAMS control programs;
- Mod Graph assignments;
- MIDI/controller mappings;
- explicit or target-relative parameter routes.

It exposes enable/bypass, not ordinary audio mute/solo. It has no VU meter and
does not appear as an audio channel unless the UI deliberately provides a
control-track section.

### Layering and groups

Prefer explicit child tracks or a layer source over changing an ordinary track
to hold a vector of instruments. Fan-out and fan-in remain visible, separately
mixable, and compiler-validatable.

## Tuning and sample mapping

- `TuningDefinition` is canonical authored data. It records scale, keyboard
  mapping, reference note/frequency, stable identity, and optional Scala/KBM
  source/asset provenance. `PreparedTuning` is the immutable renderer-rate
  lookup representation derived from it.
- Every pitch-producing node, sequencer expansion, preview path, analysis
  expectation, and offline/live renderer uses the same resolved tuning context.
  Direct MIDI-to-12-TET conversion is permitted only when the selected tuning
  explicitly is 12-TET.
- `SampleAsset` identifies source audio; `SampleZone` maps key/velocity ranges,
  root/tuning, playback/crop/loop region, gain, and selection policy;
  `SampleMap` groups zones for a sampler source.
- The first V2 sampler may support exactly one zone, but it must consume the
  zone/map model. Multisampling, round-robin, slicing, streaming, and AudioTrack
  remain optional capabilities rather than reasons to replace asset identity or
  voice plumbing later.
- Prepared sample data is keyed by source digest plus preparation profile. It is
  disposable cache/state, not canonical project audio.

## Mixer and bus graph

- The initial instance owns one ChannelStrip; tracks bind explicitly and keep
  their separate TrackPerformanceMix/TrackSendBinding under STATE-INV-004.
- Instrument sound-design effects may live in the patch/instance shared stage.
- Mixing effects live in the channel, group, return, or master graph.
- Retain authored track sends and bus-to-bus sends with typed `BusId` targets.
  The initial shared-instance rendering subset and future expanded tap law are
  bounded by STATE-INV-004; storage does not qualify unsupported execution.
- Sidechains reference an explicit channel/bus tap with pre/post position.
- Meters are keyed by channel/bus/output identity.
- Group, return, and master routing are compiled graph operations.
- Track/instance-channel/bus mute is authored; solo is runtime session state
  under STATE-INV-003. Instrument enable and automation-track bypass remain
  distinct controls with their own target kinds.

## YAMS architecture

### Shared language, distinct runtimes

- Parser, diagnostics, functions, constants, bytecode utilities, and program
  metadata may be shared.
- Note, control, and audio programs expose distinct typed interfaces.
- Runtime state is allocated per declared scope.
- Immutable bytecode is shared across voices/instances where compatible.

### Bindings

- Textual names exist only in source and diagnostics.
- Successful compilation/binding produces typed slots.
- Parameter reads state whether they observe base, automated, or delayed
  effective values.
- Signal reads add dependency edges.
- Scope-invalid reads/writes fail compilation.
- Interface-changing edits recompile the containing plan.

### State and hot reload

- Stateful operations have stable state identities where preservation matters.
- Compatible edits may migrate state by stable identity and layout signature.
- Incompatible edits reset and optionally crossfade.
- Randomness derives from stable IDs and project seed.
- Compile failure keeps the last valid program active.

### Cost and safety

- Programs have bounded stack, state, sources, outputs, generated events, and
  instruction work.
- The compiler estimates worst-case cost multiplied by scope and polyphony.
- Audio-rate scripts may be warned or rejected above a configured safety budget.
- NaN/Inf sanitation occurs at declared boundaries.

## Canonical state partitions

### Project document

- The project document is the only authority for persisted musical, routing,
  asset-reference, and intentionally persisted editor state.
- It contains authoring intent and stable identities, not compiled slots,
  prepared DSP state, engine command payloads, UI widgets, locks, or telemetry.
- A save snapshots one immutable document revision. It does not reconstruct the
  project from an asynchronously mirrored audio engine or query views for
  missing fields.
- Engine state is a compiled, disposable projection of a project revision.

### Runtime session

- Transport position, live preview, current focus, record arm, open device
  connections, pending compile, and active-plan coordination are runtime
  session state unless a specific product rule says otherwise.
- Session state may reference stable project identities but is not folded into
  document equality, undo, dirty state, or semantic project digests.
- Persisted playback constructs such as loop regions or markers must be modeled
  as explicit document objects, not inferred from the current transport.
- Count-in/metronome state, pending note/audio take, monitoring, input routing,
  device negotiation/reconnect, and timestamp calibration are session/host state
  until an explicit application operation commits authored results.

### User settings and editor metadata

- Audio/MIDI device preferences, default directories, author defaults, and
  global appearance preferences live outside the project.
- `EditorMetadata` contains only presentation intent worth sharing with the
  document: graph layout, groups, colors, and comparable authored organization.
- Selection, hover, scroll caches, popup state, temporary text buffers, and
  animation state remain frontend-local and transient.

### Host and service configuration

- Deployment-owned MCP/OSC endpoints, enabled services/features, authorization,
  protocol compatibility policy, and default resource budgets live in
  `HostConfig`, not the project or renderer.
- Per-user audio/MIDI device preference may select a desired host configuration,
  but the negotiated active device/stream remains runtime session state.
- Configuration formats have an explicit owner, validation/default policy, and
  diagnostics. A malformed service config may fall back only when that policy is
  visible; it cannot silently mutate project or sound semantics.

### Runtime jobs

- Render, export, analysis, and conversion jobs capture one immutable project
  and asset snapshot plus its semantic/revision identity.
- Progress, cancellation, worker ownership, temporary files/buffers, result
  receipts, and stale-result labels are runtime state.
- Jobs share the same streaming render/analysis core across GUI, CLI, and MCP.
  Frontend task handles adapt the job; they do not own a second implementation.
- Cancelling or failing a job leaves canonical state and the last good output
  intact. Any result intended to modify the project is applied later through a
  separate optimistic Application Core transaction.

### Runtime telemetry

- Meters, scopes, CPU, active voices, queue saturation, and current render
  revision are lossy observations.
- Telemetry is read separately and never merged back as canonical project
  state.
- Compile acknowledgements state which project revision is currently audible.

## Observation and external telemetry

- A persisted analyzer/monitor node contains authored intent and parameters,
  never a GUI buffer, FFT frame cache, subscriber, socket, or connection status.
- Compiler-declared taps identify stable signal points, data type/rate, and
  resource cost. The host activates only subscriptions admitted by its profile.
- Runtime subscriptions own bounded rings/atomics, generation/revision tags,
  decimation, and consumer lifetime. Slow consumers lose observations and
  receive drop/staleness metadata; they never block rendering.
- Expensive FFT, feature extraction, history accumulation, protocol encoding,
  and visualization occur on non-RT workers unless an explicit bounded node is
  part of the authored DSP graph.
- GUI meters/scopes, OSC, and the standalone visualizer consume one telemetry
  facade. External messages carry protocol and active-plan/project revision as
  appropriate; a version mismatch is diagnosed rather than decoded as a nearby
  shape.
- Adding/removing a passive subscriber cannot change audio samples, canonical
  document digest, or headless compilability.

## Stable identity and references

- Every persistent identity is a domain newtype. Runtime loop indices and
  compiler slots are distinct non-persistent types.
- Identity never derives from module type, display label, list position, graph
  schedule, or current runtime address.
- Names inside authored script text are syntax, not persistent entity identity.
  Unresolved script names are compile diagnostics; valid native authored text can
  remain editing-only. Persisted typed entity references must resolve to declared
  entities of the expected kind/owner before publication. Binding resolves valid
  semantic targets to runtime slots without falling through to another object.
- Duplication and import use one remapping mechanism that covers nested graphs,
  automation targets, sends, sidechains, mappings, editor metadata, and assets.
- Deletion has a declared reference policy per relationship: reject, explicit
  typed cascade, or clear to a permitted explicit absence. Ordinary deletion
  refuses referenced targets under APP-INV-004; a typed operation must declare
  and validate any reference updates in the same final candidate. A diagnostic
  cannot legalize a dangling typed entity reference. Container behavior is never
  an accidental consequence of vector removal.
- Relative clip stage paths such as `ThisTrack.Source.Channel.Volume` contain
  no concrete source ID. A relative node path instead names a clip-owned binding
  slot; each placement supplies its own explicit node binding. The slot must
  exist and belong to that clip, and any supplied concrete node ID must resolve
  document-wide by kind and its actual declared graph/entity owner. That entity
  validation does not guess an owner from the track's current source binding.
- Explicit source absence, explicit permitted slot-binding absence, or a bound
  node whose valid declared owner does not match the placement's current source
  context produces a compile/binding diagnostic and native editing-only intent.
  It never excuses a missing typed entity or contradictory explicit owner.
  Clearing/rebinding a track does not silently clear or retarget lanes or node
  bindings. 10A must implement and test these cases in its final target schema;
  ordinary V1 conversion still refuses unqualified musical behavior.

## Application operations, revisions, and history

- GUI, MCP, CLI, importers, tests, and future hosts call the same application
  operations and validation.
- A transaction reads one document revision, validates and applies domain
  intent, and publishes at most one successor revision.
- Operation effect (`complete`, `partial`, `none`) is independent of diagnostic
  severity and transport-level error. Partial work must identify exactly what
  landed and what did not.
- Compound operations are atomic unless the operation explicitly offers a
  diagnosed partial-import mode.
- Optimistic concurrency compares an expected base revision before mutation.
- History records committed application changes, not GUI gestures or engine
  commands. Gesture coalescing determines transaction boundaries but not domain
  semantics.
- Undo, dirty state, save, autosave, recovery, rollback, and compile scheduling
  consume the same revision stream.
- A compile coordinator tracks editing, queued, compiling, rejected, prepared,
  and active/audible revisions. A failed compile never rewrites the document or
  stops the last valid plan.
- During coexistence, V1 and V2 are runtime adapters downstream of the same
  committed operation; their command models do not leak upward.

## Project format and assets

- The format envelope has a typed discriminator and exact version checked
  before model decoding.
- Decode, version conversion, validation, asset resolution, and compilation are
  separate stages with structured diagnostics.
- Unknown, removed, invalid, or unsupported content is rejected or explicitly
  reported; it is never silently ignored by permissive deserialization.
- The initial document encoding remains inspectable JSON unless a concrete need
  justifies another encoding.
- Packages use a manifest and content digests for embedded assets. External
  references carry expected identity/digest and a missing/mismatch policy.
- Samples, wavetables, impulse responses, and future audio clips share the asset
  reference and package mechanism.
- Source/native assets remain distinct from prepared runtime caches. Preparation
  is keyed by source digest and `HostProfile`/render settings and may produce
  rate/layout-specific PCM, mipmaps, decoded tables, or other disposable data.
- Samples use canonical `SampleMap`/`SampleZone` authoring. Tunings use canonical
  `TuningDefinition`; Scala/KBM source or resolved authoring data follows the
  same package/reference policy.
- Provenance and privacy policy covers external paths/URIs, recording device
  metadata, and portable-package redaction.
- Asset collection accounts for document, history, recovery, active-plan,
  compile, and runtime-job references. Collection is explicit and off-thread.
- Standalone patches, presets, and templates reuse canonical graph, parameter,
  identity, and asset types rather than defining parallel schemas.
- A semantic document digest supports round-trip and migration verification
  independent of JSON formatting and field order.

## Real-time communication

### Structural plans

- Full immutable plan publication.
- Latest complete revision wins.
- Block/quantum-boundary activation.
- Explicit active-revision acknowledgement.
- Off-thread retirement and destruction.

### Live events

- Timestamped and bounded.
- Priority policy distinguishes note-off/panic from lower-value controller data.
- Overflow is counted and surfaced; it is never silently treated as success.
- Event payloads are fixed-size or draw from preallocated storage.

### Runtime session control

- Transport, seek, preview, loop, count-in, metronome, record arm/disarm, and
  panic use a distinct bounded ordered lane.
- Same-sample ordering against performance/timeline events is specified and
  tested. Stop/panic/finalization have protected priority.
- Session commands do not dirty the project. Committing resulting authored
  notes/audio uses Application Core.

### Parameter control

- Versioned target slots.
- Coalescing is permitted for untimed UI knob updates.
- Scheduled automation and performance events are not coalesced across their
  required time points.
- Updates targeting a stale plan revision are remapped by stable identity on the
  control side or rejected; the audio thread does not search.

### Telemetry

- Meters/scopes/CPU/voice status are lossy observations.
- Atomics or dedicated bounded rings are appropriate.
- Telemetry saturation cannot block rendering or structural control.

### Recording results

- Note/audio result channels are bounded and revision/timestamp tagged.
- Overflow/drop/latency/quantization/loop/overdub facts accompany a partial take
  and cannot be erased when it is committed or rejected.
- Heap-owning take/audio data is finalized, transferred, and destroyed off the
  audio thread through preallocated or bounded handoff structures.

## Output and numeric policy

- Internal sample format remains `f32` unless measured evidence supports a
  targeted higher-precision stage.
- Internal buses permit headroom above full scale.
- Nonlinear mixing is explicit DSP, not hidden engine protection.
- Hardware output and integer file formats define their clip/limit/dither policy.
- Float files may preserve over-full-scale values.
- Denormal handling remains explicit for every live and offline render entry.
- NaN/Inf handling is defined at module and routing boundaries so one invalid
  source cannot poison persistent downstream state.

## Latency, tails, and rates

Every node/operation declares where applicable:

- processing latency;
- lookahead;
- tail length or unbounded-tail classification;
- supported channel layouts;
- supported rate factors;
- in-place capability;
- reset cost and semantics.

The compiler:

- sums path latency;
- inserts compensation delays according to policy;
- reports total live/output latency;
- derives offline tail requirements or warns when a user cap truncates them;
- groups compatible oversampled operations into rate islands;
- accounts for conversion latency in sidechain and parallel paths.

---

# Part III: Verification and Quality Gates

## Correctness tests

- Graph validation for missing nodes/ports, incompatible domains/layouts,
  duplicate inputs, fan-in, cycles, delayed feedback, and missing output paths.
- Stable target identity across reorder, insertion, deletion, duplication, and
  patch sharing.
- Sample-exact note, gate, automation, tempo, loop, seek, and retrigger events.
- Same-sample ordering for performance events, session commands, compiled
  timeline events, count-in/metronome, loop transition, recording, stop, and
  panic.
- Parameter composition across base, automation, MIDI/controller, Mod Grid,
  Mod Matrix, and YAMS.
- Scope validation and explicit reductions.
- Channel, sidechain, send, return, group, and master routing.
- Latency compensation and tail calculation.
- State reset, plan swap, compatible migration, incompatible reset, and
  crossfade.
- Host negotiation, disconnect/reconnect, sample-rate/layout reprepare, MIDI/
  input timestamp mapping, clock drift, latency compensation, monitoring, and
  bounded input backlog using simulated hosts.
- Note and audio recording for count-in, loop boundary, replace/overdub,
  sustain/held notes, quantization, overflow, stale target, commit, undo, and
  redo.
- Tuning agreement across preview, live, sequenced, offline, and analysis paths
  for 12-TET, a built-in alternate tuning, and Scala/KBM mapping.
- Sample-zone key/velocity/root/loop selection using the same one-zone and
  multi-zone-ready model.
- Passive observation equivalence: enabling/disabling GUI, analyzer, OSC, and
  visualizer subscriptions changes no rendered samples.
- Project conversion for every bundled example.
- Stable domain identity across project round-trip, duplication, import,
  conversion, list reorder, and unrelated object deletion.
- Reference policy for deletion: ordinary rejection, explicit typed cascade or
  clear to permitted absence, with complete candidate validation. Missing typed
  entities refuse publication; relative targets without an optional context
  produce explicit compile diagnostics without retargeting authored intent.
- State classification tests proving session, settings, transient GUI state,
  and telemetry do not change the semantic project digest, including opening,
  consuming, saturating and closing GUI/OSC/facade subscriptions. Each consumer's
  gate proves this before activation; only an explicit authored edit changes
  project truth (ADR-0027/P05-R002).
- Save equivalence across GUI, MCP, CLI, autosave, recovery, and rollback for
  the same project revision.
- Revision-pinned render/analysis jobs remain on their captured document while
  editing continues and label results with the correct project/render revision.

## Project format and asset tests

- Envelope discrimination and exact format-version acceptance/rejection.
- Decode, conversion, validation, asset resolution, and compile diagnostics
  remain attributable to their own stage.
- Unknown/removed-field detection; no schema-valid input content disappears
  without a diagnostic or explicit conversion rule.
- Load-save-load semantic digest equality independent of JSON formatting.
- Standalone patch/preset/template and full-project graph equivalence.
- Embedded asset manifest, size, digest, and stable-ID verification.
- External asset missing, relocated, changed-content, and digest-mismatch paths.
- Immutable asset sharing across document snapshots, undo, offline rendering,
  and live compilation.
- Source/native asset identity and semantic digest stability across preparation
  at multiple sample rates/layouts.
- `SampleMap`/`SampleZone` and `TuningDefinition` package, external-reference,
  conversion, and round-trip behavior.
- Provenance/path redaction for portable packages.
- Orphan collection with references retained by undo/redo, recovery, active
  plan, pending compile, and runtime jobs.
- Corrupt/truncated package and atomic-save failure paths retain the last good
  document and assets.

## Application operation conformance tests

Maintain one shared corpus of representative operations and expected results.
Run it through direct Application Core calls and every migrated frontend.

The corpus covers:

- create, update, reorder, duplicate, import, delete, and compound operations;
- complete, partial, and no-effect results independently combined with warning
  and error diagnostics;
- created/affected IDs and stable remapping;
- expected-base revision success and stale-revision conflict;
- history entry, undo, redo, coalesced gesture, and saved-position dirty state;
- compile-impact classification and failed-compile behavior;
- atomic batch success, rejected batch, explicit partial import, and rollback;
- equivalent semantic project digest across GUI, MCP, CLI/importer, and direct
  adapters.
- note/audio take commit including latency/overflow diagnostics, stale target,
  replace/overdub, undo, and redo;
- asynchronous job start/cancel/result handling without implicit project
  mutation.

## Determinism tests

- Repeated offline render digest equality.
- Live/offline render equality for identical event streams and configuration.
- Host block-partition invariance.
- Stable event placement under equivalent simulated MIDI/audio callback
  partitions, timestamp epochs, and bounded clock drift.
- Stable random behavior across plan recompilation caused by unrelated edits.
- Stable behavior across graph serialization order.
- Stable topo scheduling when independent nodes can be ordered several ways.

## Real-time tests

The allocation guard must cover more than steady-state DSP:

- common note and controller events;
- automation events;
- plan polling with no pending plan;
- plan activation;
- program-only YAMS swap;
- panic/all-notes-off;
- sample and asset reference changes where supported;
- session transport/preview/count-in/metronome/record commands;
- timestamped live note/controller/per-note expression and sustain paths;
- audio-input underflow/backlog/drop/drift-correction paths;
- recording-result success, partial/overflow, finalization, and cancellation;
- retired-plan return;
- observation subscribe/poll/unsubscribe and slow-consumer saturation;
- telemetry saturation;
- queue overflow paths.

Also verify:

- no locks;
- no filesystem or system-clock access;
- no logging;
- no unbounded iteration;
- no final drop of heap-owning control objects;
- no buffer growth at maximum declared configuration;
- bounded failure behavior when return/telemetry/event channels are full.
- no project mutation, asset destruction, device/protocol work, or job cleanup
  on the audio thread.

## Performance tests

- Basic native-node graph versus V1 equivalent.
- Representative voice counts and stealing pressure.
- Native versus legacy-adapter module cost.
- Modulation-heavy patch.
- Control and audio YAMS at maximum supported scopes.
- Mixer with many channels, sends, and returns.
- Oversampling islands.
- Plan compile time and prepared memory size.
- Plan swap/crossfade peak CPU.
- Audio-input resampling/drift correction and monitoring at supported device
  rate combinations.
- Observation disabled, meters only, scopes, FFT/features, and OSC subscriber
  loads measured separately.
- Streaming render/stems versus optional in-memory collection, including cancel
  latency and peak memory.
- Resource admission/report generation at near-limit and rejected profiles.

Before default cutover:

- common native V2 graphs should be no slower than V1 under equivalent
  semantics;
- any remaining regression above an agreed small margin must be explained by a
  deliberate semantic improvement or fixed;
- peak callback cost, not only average CPU, must fit the real-time budget;
- plan memory must scale predictably with node count, channel count, and maximum
  voices.

## Audio comparison policy

Classify comparisons:

1. **Exact parity expected** — extracted DSP with the same timing and inputs.
2. **Feature parity, numerical drift permitted** — changed operation order or
   explicit interpolation with equivalent audible behavior.
3. **Intentional semantic correction** — sample timing, fixed control rate,
   linear headroom, explicit sidechain latency, parameter composition.
4. **Known unsupported migration scope** — reported as such, never rendered
   silently with missing behavior.

Each intentional correction requires a focused test that asserts the new rule.

## Compiler diagnostics quality

Every diagnostic should carry as available:

- project revision;
- graph/track/patch identity;
- node and port/parameter identity;
- source location for YAMS;
- error code and concise explanation;
- relevant scope/rate/layout/latency facts;
- actionable suggestion;
- whether the previous active plan remains in use.

Diagnostics are application data. MCP and GUI format the same structured
problem; neither re-derives compiler rules.

## Capability and migration coverage

The Phase 0B ledger is a maintained executable/checkable artifact, not a one-time
document. Before cutover it must show:

- every current MCP tool, CLI command, GUI workflow, `EngineCommand`/
  `EngineEvent`, public Rust facade, file/schema/import/export path, OSC message,
  and external consumer mapped to its V2 owner or explicit removal;
- every module type, programmatic built-in patch, group template, and bundled
  example converted and compiled, or intentionally excluded with a reason;
- every exported but unreachable/test-only subsystem explicitly removed,
  retained as internal test support, or promoted by a product decision;
- no frontend capability marked migrated while it still bypasses Application
  Core, uses engine snapshots as canonical data, or owns a separate render loop.

The check fails on a newly added unclassified capability so the ledger cannot
silently become stale during the multi-phase migration.

## Build, feature, platform, and external-consumer matrix

Before each live/default cutover milestone, run the repository quality gates and
the declared compatibility matrix:

- workspace format, build, clippy, tests, and rustdoc;
- no-default, default, all-feature, and every separately supported feature
  combination rather than assuming those three cover conditional dead code;
- MSRV and current stable Rust;
- Linux, macOS, and Windows release builds and package assembly;
- standalone visualizer build plus OSC protocol/telemetry conformance;
- headless CLI, MCP service, and public runtime facade smoke/conformance tests;
- generated schemas, bundled examples, programmatic presets/templates, package
  manifests, and release assets.

The final V2 crate dependency graph is checked for forbidden upward dependencies
on GUI, MCP, OSC, CPAL, visualizer, or frontend wire DTOs.

---

# Part IV: Risks and Controls

## Risk: two engines diverge for too long

Controls:

- offline-first bounded phases;
- vertical slices;
- one comparison corpus;
- explicit default-engine milestone;
- stop adding equivalent engine plumbing to both after V2 becomes development
  default;
- remove V1 promptly after the cutover gates pass.

## Risk: the legacy adapter becomes permanent

Controls:

- measure adapter cost separately;
- forbid new engine-specific behavior in the adapter;
- require native nodes for the minimal path, YAMS, core modulation, and critical
  effects before cutover;
- track every adapted module in a migration table.

## Risk: over-generalized node abstraction

Controls:

- keep Note, Control, and Audio execution domains distinct;
- generalize IDs, specs, compilation, diagnostics, and state preparation, not
  every processing loop;
- prove each abstraction with at least two materially different consumers;
- prefer explicit conversion/reduction nodes over hidden universal coercion.

## Risk: compiler complexity merely moves bugs

Controls:

- pure compiler inputs and outputs;
- deterministic IR snapshots;
- property tests for arbitrary DAGs and buffer liveness;
- compiler diagnostics tests;
- no runtime fallback that reinterprets an invalid plan;
- debug plan dumps that map operations back to authoring IDs.

## Risk: live plan state migration dominates the project

Controls:

- stopped-only activation first;
- reset plus short crossfade second;
- migrate only unchanged nodes with matching stable identity and layout;
- allow some module state to declare non-migratable;
- do not make perfect tail/voice preservation a prerequisite for proving the
  compiler and renderer.

## Risk: the combined migration expands without a stable boundary

Project Core, Application Core, and Sound Core must align, but that does not
authorize redesigning every Pertylizer feature at once.

Controls:

- use the Phase 0B ownership ledger to define the boundary;
- implement Project/Application Core only after the offline and live Sound Core
  gates prove the downstream contract;
- migrate one operation family and one frontend/view at a time;
- reuse working DSP, atomic I/O, recovery lifecycle, and UI workflows behind the
  new boundaries;
- require a named invariant or removal of duplicated ownership for every broad
  refactor.

## Risk: the canonical document becomes another runtime mirror

Controls:

- forbid runtime-only types, locks, atomics, command senders, and compiled slots
  in `ProjectDocument`;
- save only the document revision, never a merge with runtime snapshots;
- maintain explicit `RuntimeSession`, `UserSettings`, `EditorMetadata`,
  `HostConfig`, `RuntimeJobs`, and `RuntimeTelemetry` classifications;
- test that telemetry and transient session changes leave the semantic project
  digest unchanged.

## Risk: a permissive new format silently loses content

Controls:

- check discriminator/version before typed decoding;
- detect unknown or removed fields according to the selected version policy;
- separate decode, conversion, validation, asset resolution, and compile
  diagnostics;
- gate conversion on an empty unexplained-loss set;
- compare semantic document and asset digests after round-trip.

## Risk: operation abstraction becomes an untyped universal command

Controls:

- operations express domain intent with domain newtypes;
- frontend wire DTOs adapt typed operations rather than replacing them with
  stringly typed paths and generic JSON values;
- compile impact is metadata on a committed domain change, not the operation's
  semantic identity;
- prove shared semantics through conformance tests, not by exposing one unsafe
  catch-all mutation endpoint.

## Risk: project-model and GUI rewrite begins too early

Controls:

- keep `LegacyProjectLowerer` until V2 live playback is proven;
- defer broad authoring changes to Phase 10;
- build canonical application operations in vertical workflow slices;
- do not keep two writable canonical models.

## Risk: shared-patch semantics surprise users

Controls:

- distinguish patch definition, instrument instance, and channel in naming and
  UI;
- make normal tracks use independent instances;
- independently duplicate/remap owned patches and channels; shared editable
  patches need a future decision;
- preserve explicit multi-track instance bindings and refuse unqualified V1
  shared-track behavior before conversion publication under STATE-INV-004.

## Risk: automation conflicts become more visible

This is desirable but may reject projects that previously depended on iteration
order or last-writer behavior.

Controls:

- diagnose every conflicting target and source lane;
- offer explicit priority/combine modes only after a concrete use case;
- provide a project conversion report;
- never silently choose a winner.

## Risk: YAMS audio-rate cost explodes with polyphony

Controls:

- static instruction and state bounds;
- plan cost estimation;
- warnings or configured refusal above budget;
- shared immutable bytecode;
- native vector/block operations where the language semantics allow them;
- representative worst-case benchmarks.

## Risk: host I/O and recording are treated as a final adapter detail

The renderer can be correct offline yet fail live through timestamp loss,
independent input/output clocks, device renegotiation, monitoring latency, or a
recording path that edits project state from the wrong thread.

Controls:

- decide host clocks and latency in Phase 0A, and session lanes and take
  semantics in Phase 0B;
- simulate negotiation, drift, hotplug, disconnect, overflow, and timestamp
  mapping before relying on physical-device testing;
- keep device/protocol code outside Sound Core;
- commit note/audio takes through ordinary Application Core transactions;
- require measured latency/drop diagnostics rather than hidden compensation.

## Risk: bounded execution becomes scattered silent caps

Controls:

- one explicit `HostProfile` and compile-time `ResourceReport`;
- inventory every V1 cap and truncation in Phase 0A;
- reject authored topology/routing/event expansion before activation when it
  cannot fit;
- reserve lossy behavior for declared telemetry/live queue classes and always
  publish counters;
- test near-limit and over-limit projects as first-class compiler cases.

## Risk: observation and external protocols contaminate the engine

Controls:

- persist analyzer intent, never runtime buffers or subscribers;
- compiler-declared taps plus host-owned bounded subscriptions;
- non-RT FFT/protocol workers by default;
- audio-equivalence tests with observation disabled/enabled/saturated;
- versioned OSC/visualizer conformance through the telemetry facade, not
  `EngineState` access.

## Risk: offline work fragments into frontend-specific render loops

Controls:

- one streaming renderer and revision-pinned job contract;
- GUI, CLI, MCP, analysis, and export adapt progress/cancellation/receipts;
- peak-memory and cancellation-latency tests;
- no job result mutates the project without a separate optimistic transaction;
- remove duplicate V1 offline orchestration only after result parity.

## Risk: future sampling/tuning forces another voice and format rewrite

Controls:

- canonical source asset versus disposable prepared data;
- one-zone-first `SampleMap`/`SampleZone` model;
- canonical `TuningDefinition` versus `PreparedTuning`;
- shared pitch/tuning context for preview, sequence, live, render, and analysis;
- explicit asset provenance, retention, and garbage-collection policy.

## Risk: the capability ledger becomes stale or migrates dead architecture

Controls:

- generate/check inventories where practical and fail on unclassified additions;
- record reachability separately from public/exported/tested existence;
- require a product decision before promoting engine hubs, transactions, input
  multiplexers, or similar unused abstractions;
- include external protocols, public facades, built-ins, and feature/platform
  combinations in the cutover gate.

---

# Part V: Scope and Non-goals

## In scope

- compiled audio/control/event plans;
- sample-accurate scheduler;
- fixed internal quantum;
- native module and parameter API;
- polyphony;
- YAMS domains;
- Mod Matrix and Mod Grid lowering;
- track/source/channel separation;
- automation tracks;
- mixer/bus graph;
- live immutable plan swapping;
- host audio/MIDI adapter contract, independent clock domains, latency,
  monitoring, reconnect, and simulated-host verification;
- runtime-session commands, timestamped performance events, note/audio
  recording results, and transactional take commit;
- declared host/resource profiles and compile-time admission reports;
- prepared tuning and canonical tuning ownership;
- sample asset/map/zone boundary sufficient for one-zone playback and future
  multisampling without a model replacement;
- passive observation taps, telemetry subscriptions, OSC/visualizer migration,
  and protocol versioning;
- revision-pinned streaming render/analysis/export jobs with progress,
  cancellation, receipts, and stem/channel selection;
- Project Core V2 canonical document and stable identity model;
- Application Core V2 operations, transactions, revisions, history, and
  optimistic concurrency;
- Project Format V2 envelopes, validation, packages, asset references, and
  one-shot conversion;
- separation of project, runtime session, user settings, editor metadata, and
  host/service configuration, runtime jobs, and telemetry;
- shared frontend operation conformance across GUI, MCP, CLI, and importers;
- GUI migration required by those concepts;
- V1 retirement.

## Not initial scope

- third-party binary plugin ABI;
- network-distributed DSP;
- GPU audio processing;
- arbitrary dynamic allocation from scripts;
- unbounded feedback graphs without explicit delay;
- automatic preservation of every DSP tail across every structural edit;
- bit-identical output to V1 where V2 deliberately fixes timing or gain
  semantics;
- backward-compatible persistence of every historical project version;
- simultaneous V1 and V2 live output as a user feature;
- replacing inspectable JSON with a binary document format without a measured
  requirement;
- persisting every transient session or GUI interaction detail merely because
  Project Core can represent metadata;
- rewriting validated DSP, atomic save, recovery, or existing workflows unless
  integration evidence requires a semantic change;
- a third writable project representation maintained for a frontend;
- immediate implementation of AudioTrack, GroupTrack, multichannel hardware
  output, or every future signal domain merely because the model can represent
  them;
- full multisample-zone playback features, round-robin, slicing, timestretch,
  disk streaming, or granular sample sources beyond the canonical boundary
  needed to avoid a later data-model rewrite;
- an MPE/MIDI 2.0 hardware adapter, external MIDI clock/transport sync, or full
  DAW/plugin-host synchronization in the first cut, although event identity and
  timestamping must leave room for them;
- generalized remote multi-user collaboration, priority arbitration, or an
  engine-level permission model; a local-only service policy is acceptable
  unless Phase 0B explicitly promotes remote control to a product requirement.

---

# Part VI: Coordination With Existing Plans

## MCP agent API redesign

The [V2 MCP plan](../mcp/README.md) coordinates Studio and headless workflows.
The earlier application-operation and canonical-project proposal in
[`plans/mcp-agent-api-redesign.md`](../mcp-agent-api-redesign.md) aligns with
Sound Core V2. It should not recreate V1 engine commands as the new application
abstraction. Operations
should mutate canonical project state, produce a revision, and let the compiler
publish the corresponding plan.

During coexistence, the application layer may use separate V1 and V2 runtime
adapters behind the same prepared project mutation. V2 must not depend on MCP
types or wire schemas.

## Game runtime library

[`plans/game-runtime-library.md`](../game-runtime-library.md) currently assumes
`SynthEngine` is the sole engine implementation. Preserve its stronger
principle rather than its current
type name: Studio, games, CLI, and offline tools must use the same selected
render core. Do not publish a V1-specific facade contract that makes V2 cutover
needlessly breaking while this work is active.

V2's host-driven renderer, immutable prepared plan, and control/event separation
are intended to simplify that runtime substantially.

## Headless render and analysis

The existing headless renderer and analyzers, planned in
[`plans/headless-render-cli.md`](../headless-render-cli.md), are the first
integration and A/B harness. They should select an engine internally during
development while keeping one user-facing render contract. Their deterministic
receipts and digests are useful V2 evidence.

Replace their differing orchestration with the common revision-pinned streaming
job contract as V2 becomes usable. Pure symbolic analyzers consume canonical
domain snapshots and return domain results; audio analyzers consume the shared
renderer output. Neither analysis core may depend on MCP DTOs or `EngineState`.

## Sampling, tuning, and recording backlog

The open sampling work in [`plans/TODO.md`](../TODO.md) correctly warns that
multi-sample zones should be modeled before voice and GUI assumptions harden.
This plan owns
the architectural prerequisite: `SampleAsset`/`SampleMap`/`SampleZone`, source
versus prepared data, provenance, retention, and transactional recording import.
It does not pull full streaming, slicing, timestretch, granular sample sourcing,
or AudioTrack implementation into the initial cutover.

Alternative tuning follows the same rule: V2 must establish canonical
`TuningDefinition` and one shared prepared pitch path; richer tuning UI and every
possible import/export workflow may land later.

## OSC and standalone visualizer

The standalone visualizer is a shipped external consumer even though it is not
a normal workspace member. V2 replaces its direct dependency on engine-shaped
telemetry with the observation facade and a versioned protocol contract. Build,
package, protocol mismatch, drop/staleness, and audio-noninterference tests are
part of the cutover matrix.

## Project safety

Atomic save, recovery, undo, dirty-state correctness, and input routing remain
non-negotiable. Project Core V2 changes their observation source, not their
guarantees. Keep current counters/fingerprints and GUI undo paths active until
the corresponding operation family is proven to use canonical revisions and
history exclusively; remove each legacy observer only with a conformance and
recovery test demonstrating its replacement. V2 work must not regress current
safeguards while both architectures coexist.

---

# Part VII: Open Decisions

Resolve these at the named phase, using measurements rather than preference.
Every topic has a permanent identifier in the [decision register](ADR.md), which
is authoritative for its status, class, and target phase; the text below states
what is open and why. A topic is settled only when it is accepted in that
register — for most topics that means an accepted record under
[decisions/](decisions/README.md), and for a topic classed `Reversible` it means
an accepted register row with a value and a named revisit point. Neither class
is settled by a preference stated here.

1. **Internal quantum (ADR-0001, ADR-0037)** — likely 32 or 64 frames; decide in
   Phase 0A before Phase 1, then verify the accepted choice while implementing
   Phase 1. This topic is carried by **two** records: ADR-0001 fixes the
   splitting semantics — one compile-time value everywhere, whole quanta only,
   input and output carries, control evaluated once per quantum, and the
   end-of-stream drain — while ADR-0037 fixes the frame count, which is the only
   part that waits on a measurement. Both must be `Accepted` before Phase 1, and
   both now are: `Q` = 64, provisionally, because the V1 proxy measurement
   (EVD-0002) came back inconclusive at the resolution ADR-0037's own rule table
   demands. Confirming or superseding that value against real V2 nodes is a
   [Phase 2 exit-gate item](#phase-2-minimal-compiled-voice-graph).
2. **Internal channel layout (ADR-0002; ADR-0041 on its acceptance)** — planar
   was preferred and was verified against module and conversion cost in Phase 2,
   by EVD-0008 and then by EVD-0010 against the real voice path. Both
   measurements selected interleaved, and once the shared-kernel premise was
   withdrawn ADR-0041 took it — `Proposed` at the time of writing, with ADR-0002
   standing until it is accepted.
3. **Event segmentation API (ADR-0003)** — renderer-level segment split versus
   event spans consumed by selected nodes; decide in Phase 3.
4. **Native node representation (ADR-0004)** — trait objects, enum dispatch,
   or a hybrid; measure compile time, runtime cost, and module ergonomics in
   Phase 2/5.
5. **Buffer liveness sophistication (ADR-0005)** — begin with correct
   conservative reuse; optimize only after profiling.
6. **Parameter ramp representation (ADR-0006)** — scalar/start-end/piecewise
   segment; decide with sample-accurate automation in Phase 3/5.
7. **Modulation laws (ADR-0007)** — ratify the initial set from real existing
   parameters in Phase 5.
8. **YAMS state identity (ADR-0008)** — named state, semantic compiler
   identity, or reset policy; decide in Phase 7.
9. **Plan swap crossfade length and latency (ADR-0009)** — decide from audible
   tests in Phase 9.
10. **Compatible state migration surface (ADR-0010)** — private engine
    mechanism versus a node-declared migration hook; decide in Phase 9.
11. **Shared current instrument conversion (ADR-0011 question superseded by
    accepted ADR-0034/STATE-INV-004)** — one owned patch/instance/channel per V1
    instrument, explicit track bindings and both gain stages/sends retained.
    Conversion fidelity remains a 10D qualification; unqualified shared-track
    behavior refuses before publication, not an open choice to clone instances.
12. **Automation conflict policy (ADR-0012)** — error versus explicit
    priorities; start strict in Phase 10.
13. **Project/session boundary cases (ADR-0013)** — keyboard octave, preview
    glide, transport loop, active selection, render settings, and record-arm
    state; classify from product semantics in Phase 0B/10A rather than current
    location.
14. **Persistent ID generation and encoding (ADR-0014)** — random, monotonic,
    namespaced, or hybrid; decide in Phase 0B/10A from duplication,
    deterministic fixtures, merge/import, and wire-format needs.
15. **History representation (ADR-0015)** — invertible operations, domain
    `ChangeSet`, structurally shared document snapshots, or a measured hybrid;
    decide in Phase 10C before migrating views.
16. **Unknown-field policy (ADR-0016)** — strict rejection versus retained
    diagnosed extensions for a known format version; decide in Phase 0B/10D.
    Silent ignore is not an option.
17. **Asset identity and external reference policy (ADR-0017)** — content
    digest, stable asset ID, source versus prepared representation,
    provenance/privacy, retention/garbage collection, relocation search, and
    explicit relink behavior; decide in Phase 0B/10D before AudioTrack or
    expanded sampling work.
18. **Editor metadata scope (ADR-0018)** — which layout/organization fields
    are intentional shared project content versus user-local presentation;
    establish the persistence boundary from the ownership ledger in Phase
    0B, then enforce and refine it with the canonical model in Phase 10A.
19. **Remote history semantics (ADR-0019)** — whether MCP/import transactions
    enter the ordinary undo stack, a labeled shared history, or an explicit
    non-undoable path requiring caller consent; decide in Phase 10B/10C.
20. **Final crate boundaries and names (ADR-0020)** — begin with dependency
    rules; decide physical crate splits only after working
    Project/Application/Sound vertical slices demonstrate them and V1
    retirement is within reach.
21. **Host profile and admission policy (ADR-0021)** — which limits are hard
    platform capabilities, configurable safety budgets, or warnings; decide in
    Phase 0A before Phase 1 from the V1 cap inventory and measured resource
    reports.
22. **Hardware time mapping (ADR-0022)** — timestamp epoch, calibration,
    late-event policy, independent audio clock correction, and
    latency-compensation ownership; investigate from Phase 0A onward and accept
    before Phase 9 exits, against the live adapter and retained platform evidence.
23. **Session event ordering (ADR-0023)** — ordering/priority for play, stop,
    seek, loop, count-in, metronome, record, note/controller, automation, and
    panic at the same sample; decide in Phase 3 before recording/live
    integration.
24. **Recording take semantics (ADR-0024)** — replace/overdub, quantization,
    loop flushing, sustain/held-note finalization, partial overflow, stale
    target, and audio capture commit; decide in Phase 0B before Phase 9 and
    enforce the commit side in Phase 10B.
25. **Tuning representation (ADR-0025)** — resolved authored data versus
    retained Scala/KBM source/assets, project default versus instance
    override, reference pitch, and per-note bend composition; decide in Phase
    0B before Phase 6 and enforce the project representation in Phase 10A.
26. **Sample map minimum (ADR-0026)** — exact `SampleZone` fields and one-zone
    playback subset needed at V2 cutover without committing to full
    multisampling; decide in Phase 6/10A/10D.
27. **Observation ownership (ADR-0027)** — which analyzers are persisted graph
    nodes versus passive compiler taps, subscription cost/admission,
    worker-side FFT/features, and OSC payload/version policy; decide in Phase
    0B before Phase 5 and verify the live subscription contract in Phase 9.
28. **Long-running job contract (ADR-0028)** — streaming sink, progress unit,
    cancellation granularity, stem/channel selection, temporary output
    atomicity, retention, and stale-result labeling; investigate in Phase 0A,
    accept before Phase 4 introduces shared render orchestration,
    multi-project A/B, streaming, progress, cancellation or a frontend surface,
    and implement the shared service in Phase 10B.
29. **Host/service configuration and authorization (ADR-0029)** — boundary
    between user preference, deployment config, active runtime state,
    local-only policy, and any promoted remote authorization requirement;
    decide in Phase 0B/10E.
30. **Public facade and compatibility surface (ADR-0030)** — retained
    Project/Application/Sound/host entry points, external consumers, and
    intentionally broken V1 re-exports; decide before Phase 10E and enforce at
    Phase 12.
31. **Supported build matrix (ADR-0031)** — exact feature combinations,
    platforms, MSRV, visualizer/protocol consumer, and packaging gates
    required at each cutover milestone; record in Phase 0B and ratify before
    Phase 12.
32. **Sample-time and event-timestamp representation (ADR-0032)** — width,
    origin, and overflow behavior of absolute `SampleTime`, quantum-local
    offsets, and the timestamp carried by live events; decide in Phase 0A
    together with the quantum and verify its event use in Phase 3.
33. **Graph feedback rule (ADR-0033)** — required delay boundary, whether
    strongly connected components may be scheduled, and how effective feedback
    latency is reported; decide in Phase 2/3.
34. **Track, source, and channel ownership (ADR-0034)** — the enforced
    relationship between `InstrumentTrack`, `InstrumentInstance`,
    `PatchDefinition`, and `ChannelStrip` is Accepted under STATE-INV-004:
    each instance owns its patch/channel, and multiple tracks may explicitly bind
    it with separate controls/sends. Shared editable patches and expanded routing
    require future decisions; implementation/fidelity remain 10A/10D obligations.
35. **Transaction and concurrency semantics (ADR-0035)** — atomicity of
    compound operations, permitted partial effects, expected-base-revision
    conflict handling, and gesture coalescing boundaries; decide in Phase
    0B/10B.
36. **Audio device and input lifecycle (ADR-0036)** — requested versus
    negotiated stream configuration, hotplug/reconnect, sample-rate and layout
    changes, and the prepare/activate/resume sequence that owns them; decide in
    Phase 0B before Phase 9.

---

# Definition of Done

This list restates the phase exit gates in Part I and the gates in Part III; it
is a final checklist, not a source of new requirements. An item here without a
corresponding phase gate is a defect in one of the two.

Pertylizer Core V2 is complete when all of the following are true:

- the audio thread only executes prepared bounded operations and consumes
  timestamped events/control updates;
- structural edits compile off-thread into complete immutable revisions;
- the active audible project revision is observable and acknowledged;
- rendering is independent of host callback partitioning;
- live and offline paths use the same renderer and timing semantics;
- host audio/MIDI adapters own device lifecycle and external clocks; negotiated
  rate/layout changes, hotplug/reconnect, timestamp mapping, monitoring, drift,
  and input/output/round-trip latency have simulated-host coverage;
- project operations, session commands, performance events, and recording
  results are distinct typed paths with documented same-sample ordering;
- note/audio recording, count-in, metronome, loop, replace/overdub, sustain,
  overflow, latency compensation, commit, undo, and stale-target behavior are
  explicit and tested;
- every active plan is admitted against an explicit `HostProfile`, exposes a
  `ResourceReport`, and never silently truncates authored topology, routing,
  event expansion, sample mapping, or polyphony to fit runtime constants;
- native modules do not duplicate generic routing, automation, modulation,
  smoothing, descriptor, and registry plumbing;
- YAMS Note, Control, and Audio programs are bound, scoped, bounded, and
  scheduled through the compiler;
- canonical tuning definitions and prepared tuning data are distinct, and all
  pitch-producing/live/offline/analysis paths agree on the selected tuning;
- sampler authoring separates source assets from sample maps/zones and prepared
  runtime data, with a one-zone implementation that does not block future
  multisampling;
- PatchDefinition, InstrumentInstance, InstrumentTrack, ChannelStrip, and Bus
  have distinct ownership and identities;
- automation-only tracks exist without dummy instruments or audio channels;
- patterns and reusable control clips use stable relative targets;
- mixer sends, meters, and sidechains address channels/buses rather than
  instruments;
- internal mixing has explicit headroom and output policy;
- latency, feedback delay, oversampling conversion, and tails are explicit;
- one `ProjectDocument` is the sole persisted authority and can be serialized
  without consulting GUI or engine state;
- project, runtime session, user settings, editor metadata, and telemetry have
  explicit non-overlapping ownership, alongside separate host/service config and
  revision-pinned runtime jobs;
- all persistent identities are domain newtypes independent of type prefix,
  display order, name, and runtime slot;
- GUI, MCP, CLI, importers, save, undo, dirty state, recovery, and rollback use
  the same Application Core operations, validation, and revision stream;
- frontend operation conformance tests produce equivalent semantic project
  digests, diagnostics, affected IDs, and compile impacts;
- undo/redo and dirty state derive from canonical history/revisions without
  subsystem fingerprints or untracked-mutation escape hatches;
- Project Format V2 checks its version before decoding, reports unsupported or
  removed content, and never silently ignores requested project data;
- project packages verify embedded assets and diagnose missing or changed
  external assets before rendering;
- source asset identity, provenance/privacy, rate/layout-specific preparation,
  retention, and off-thread orphan collection are explicit and tested across
  history, recovery, active plans, and jobs;
- standalone patch/preset/template formats reuse the canonical graph,
  parameter, identity, and asset models;
- manual save, MCP save, autosave, recovery, and rollback snapshot the same
  canonical revision and preserve editor metadata;
- render, export, and analysis use one streaming job contract with project/
  render revision, progress, cancellation, bounded memory, optional stems,
  diagnostics, and receipts across GUI, CLI, and MCP;
- persisted analyzers, passive taps, runtime subscriptions, GUI meters/scopes,
  OSC, and the standalone visualizer have explicit separate ownership;
  observation saturation or subscription changes cannot alter audio or project
  digests;
- analysis/composition domain code consumes canonical snapshots and has no
  dependency on engine state, GUI state, or MCP wire DTOs;
- all bundled examples have been converted and verified;
- every module type, built-in patch, group template, MCP tool, GUI/CLI workflow,
  public facade entry, file/import/export surface, OSC message, and external
  consumer is classified and migrated, deliberately removed, or explicitly
  deferred; unreachable experimental architecture is not carried forward by
  accident;
- the full real-time, determinism, audio comparison, performance, and workspace
  quality gates pass;
- the declared feature/MSRV/platform/package/visualizer matrix passes and the
  core dependency graph contains no forbidden upward frontend/protocol/device
  dependencies;
- no production code path depends on the V1 engine.
