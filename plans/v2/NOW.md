# Core V2: Current Work

Last updated: 2026-10-30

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

## Phase 10B — active

[10B-1 transaction core](phase-10b-work.md) is complete under the
[verified receipt](reviews/phase-10b-1-quality-results.json).
Active session goal: complete Phase 10B and stop, as requested on 2026-10-29.
Do not begin 10C, 10D or 10E in this session.
The current implementation checkpoint remains 10B under its
[completion frame](phase-10b-completion-frame.md). Operations, compilation,
recording and job streams are in progress. 10C–10E remain unaccepted and have
not begun implementation. [ADR-0028](decisions/ADR-0028-long-running-job-contract.md)
is accepted under [EVD-0028](evidence/phase-10b/EVD-0028-external-mcp-client.md);
the shared job custody protocol is implemented in the restored checkpoint.
Specific approval remains required for
any new shipping dependency or wire edge.

The recovered note-custody implementation now exercises the existing exact
recorder through canonical transactions, with replay/acknowledgement and final
source-reservation tests. This is a note-only software witness. Mapped exact
PCM recording from capture through insertion, audio replace and concrete
revision-pinned job consumers remain required 10B work. The
[restored implementation checkpoint](reviews/phase-10b-restored-review.md)
records its complete gate, independent findings and bounded qualification;
its remaining-delivery section retains the full scope of 10B and every 10C–10E
obligation. No whole-phase exit is claimed.
PCM follows the [consulted boundary frame](phase-10b-pcm-producer-frame.md).
Its [engine source/capture component](reviews/phase-10b-pcm-source.md) now drives
the real owning renderer and retains original PCM across faults and replacement
collection. Its complete gate passes with the documented fresh-reader waiver.
The [retained mathematical projection](reviews/phase-10b-pcm-mapping.md) now
owns the original tempo/table before emission and reports original endpoints
with signed residuals; its complete gate passes under the fresh-reader waiver.
The [canonical audio insertion primitive](reviews/phase-10b-audio-insertion.md)
stages sample/map/sampler/trigger/placement through one ordinary transaction;
its original complete gate and independent review pass. The
[shared native material builder](reviews/phase-10b-audio-material.md), verified
under its complete gate and independent review, replaces its private expansion,
retains one immutable PCM lease and supplies bounded native-record candidate
counting. The [mapped canonical audio consumer](reviews/phase-10b-mapped-audio-context.md)
now supplies sealed intent, pre-edit projection/material admission and candidate/
receipt bounds under its complete gate and independent reads. Actual native
source/host qualification, complete shared audio custody and audio replace remain
outstanding. The
[shared custody seam](reviews/phase-10b-shared-custody.md) extracts note intent
from the common protocol; its core gate and independent code review pass.
The [audio custody method](phase-10b-audio-custody-frame.md) was independently
read with blocking authority findings M1/M2. The revised runtime-delivery and
host-evidence contracts passed focused construction consultation; dependent
implementation can proceed under that method. Its narrower findings were
repaired afterwards and received a focused read. The actual native backend,
complete compiler counting/reservation pass, native ledger integration, private
native evidence and native mixed-source qualification remain open. The
[mixed-kind canonical context](reviews/phase-10b-mixed-recording-context.md) now
uses one owner/application for both kinds, including boxed payload grants and
shared row/aggregate/history/retry rules. Its complete gate and independent code
read pass with synthetic sources; actual native combined-host qualification
remains open. The
[shared context retention](reviews/phase-10b-context-retention.md), verified
under the recorded complete and affected gates, adds mandatory metadata/pin
quotes and moves fixed drafts without cloning. Its synthetic retention witness
supplies no native source authority; the mapped audio policy now consumes these
same hooks. The
[typed runtime storage ledger](reviews/phase-10b-runtime-storage.md) passes its
complete gate under the recorded fresh-reader waiver; it does not establish
the NativeProgram compiler's heap quote. The
[compiler binding tables](reviews/phase-10b-compiler-bindings.md) now have a
verified preconstruction backing-storage quote; the full compiler
quote and native integration remain required. The
[compiler timing-site sets](reviews/phase-10b-compiler-timing-sites.md) now use
bounded global/local storage with an allocation-free backing quote, preserved
selected-stream semantics and exact cap adversaries. Their complete gate and
independent reads pass; this covers only the two scratch-set backings, not the
remaining compiler owners or the native runtime grant. The
[Note Grid topology-analysis storage](reviews/phase-10b-note-grid-storage.md)
now quotes and reserves every graph/pattern-analysis backing, with frozen-oracle
and allocation witnesses. Its complete gate and independent reads pass. Source
expansion and the complete compiler/native grant remain
required. The
[authored source-body storage](reviews/phase-10b-note-source-storage.md) now
quotes raw/selected ornament records and their nested paths, with stable tie
ordering and allocation-free prefix validation. Its complete gate passes under
the recorded fresh-reader waiver after Claude authentication failed. Its body
scope excludes caller metadata and execution. The
[note preparation metadata](reviews/phase-10b-note-preparation-storage.md) now
bounds selection, graph decisions, controls/program caches, copied controls,
program stages and raw onsets. Its complete gate passes under the fresh-reader
waiver. The [authored source partition](reviews/phase-10b-source-partition.md)
now bounds its record/path copies and host transfer; its core gate and fresh
reader waiver pass. The [transform execution storage](reviews/phase-10b-transform-material.md)
now bounds output/merge arrays, paths, rejection retention and held/tone scratch;
its core gate passes after completing the review-requested fan-out witnesses.
The [note clock storage](reviews/phase-10b-note-clock-storage.md) now bounds
prepared project/placement arrays and physical observation tables; its core gate
and fresh-reader waiver pass. The
[portable Script lexer](reviews/phase-10b-script-lexer.md) now bounds token/message
storage and propagates distinct resource errors through the native compiler and
canonical caller; its core gate and fresh-reader waiver pass. The
[portable Script parser](reviews/phase-10b-script-parser.md) now bounds AST/text/
diagnostic construction and stops on typed resource failure; its core gate and
fresh-reader waiver pass. The
[portable Script compiler](reviews/phase-10b-script-compiler.md) now bounds tables,
diagnostic formatting, bytecode and compact program retention; its final core
gate and focused repair read pass under the fresh-reader waiver. The
[Script cache](reviews/phase-10b-script-cache.md) now bounds fixed entries and
nested program/diagnostic retention and moves diagnostic output without message
copies; its core gate and fresh-reader waiver pass. The
[tempo/projection constructors](reviews/phase-10b-tempo-projection.md) now bound
their own map and sparse observation/disposition arrays with preserved timing
and first-error behavior; their core gate and fresh-reader waiver pass. Fresh
[identity-table/live-registry construction](reviews/phase-10b-identity-storage.md)
now bounds both slot/span arrays with preserved validation and ID issuance;
its core gate and fresh-reader waiver pass. The
[identity working-copy/minter split](reviews/phase-10b-identity-copy.md) now uses
fallible arrays, preserves original owners on refusal and surfaces typed errors
through schedule/activation/mixed callers; its core gate and fresh-reader waiver
pass. The [shared compiled lifecycle](reviews/phase-10b-schedule-storage.md) now
bounds both stamping passes, stable ordering, deferred releases and outstanding
identities; its core gate and fresh-reader waiver pass. The shared linear window
scan borrows positions without an intermediate frame vector. The
[exact/projected note admission](reviews/phase-10b-exact-storage.md) now bounds its
reference/borrowed-key tables and record arrays, composes identity/lifecycle
backing quotes and retains error origins without an error Box; its core gate and
fresh-reader waiver pass. The
[native source assembly](reviews/phase-10b-native-source-storage.md) now bounds
contexts, input/report arrays and tempo-adapter changes, with pre-plan composition
of the bounded tempo/timing/projection/note stages. Its core gate and focused
repair read pass under the fresh-reader waiver. The
[effect and modulation preparation](reviews/phase-10b-native-aux-storage.md) now
bounds both chains, route output/stable sort and the actual-capacity audible set
copy, with borrowed order/selector inspection and frozen full-compiler audio
comparison. Its core gate and fresh-reader waiver pass. The
[IR and native graph arrays](reviews/phase-10b-ir-storage.md) now use fixed native
IR assembly, bounded validation and retained dependency indexes, normalized work
rows and checked graph copies/reports. Its core gate and fresh-reader waiver pass.
The [sampler-bank and PCM storage](reviews/phase-10b-sampler-bank-storage.md)
now bounds cache/candidate/staging arrays and PCM conversion overlap, with atomic
refusal cleanup and unchanged payload-limit/report meanings. Its core gate and
Claude design read pass; its Terra code read uses the documented same-family
waiver after Claude reached its usage limit. The
[borrowed compiler metadata](reviews/phase-10b-descriptor-storage.md) now removes
native/Script descriptor port/control backing from internal inspection, binding
validation and logical lookup while preserving owned discovery and installed
parameter meanings. Its core gate and fresh-reader waiver pass. The
[structural validation storage](reviews/phase-10b-validation-storage.md) now bounds
its complete index, mixer, traversal and returned arrays, preserving ordered
semantics and typed report-bearing compile refusal. Its core gate and fresh-reader
waiver pass. The [latency and arena backing](reviews/phase-10b-latency-arena-storage.md)
now bounds both passes, exact plan-region handoff and matching refusal warnings,
with safe private-component byte measurements. Its core/release gates and
independent code/repair reads pass; the early design consultation used the
recorded same-family waiver before Claude's quota reset. The
[compiler report envelope](reviews/phase-10b-report-envelope.md) now keeps fixed
rows/contributors inline and copies latency arrays through checked exact grants,
with explicit initial/analysed fallback reports and semantic-fault precedence.
Its core/release gates and independent design/code/repair/evidence reads pass.
The [immutable IR resource analysis](reviews/phase-10b-ir-resource.md) now prepares
bounded topology indexes, summaries and exact report quantities once at graph
construction. Borrowed node/island/source queries and iterator accounting remove
report arithmetic scratch and repeated sampler/binding maps. Its controls and
independent design/code/repair/evidence reads and core/release gates pass.
The forbidden-FirstMatch-trigger refusal now retains its matching advisory scan.
The [post-lowering and producer storage](reviews/phase-10b-post-lowering.md)
now bounds plan metadata and Script copies, producer materialization/proof scratch
and the two producer runtime arrays. Exact reservations, conservative quotes,
capacity inspection, parent parity and typed report-bearing refusals pass the core/release gates and fresh
design/code/repair/placement/evidence reads.
The [scheduled input-binding owner](reviews/phase-10b-step-input.md) now uses one
fallible exact backing per NodeStep, preserves the old thin layout and logical
Debug, and propagates failure through every lowerer helper. One-shot/sticky
controls, parent comparisons, core/release/MSRV gates and independent
design/code/evidence reads pass.
The [primary lowerer lookup storage](reviews/phase-10b-lowering-lookup.md) now
bounds compensation/conversion, incoming payload/ranges and three typed scalar
slot tables. Borrowed kind/scope/output-source queries preserve identity and
ordering. Parent, allocation/fault and core/release/MSRV controls and qualifying
Claude design/code reads pass. Fresh Terra evidence review passes under the
documented same-family waiver after Claude's weekly quota.
The [sample-reference selection](reviews/phase-10b-sample-selection.md) now bounds
reach flags, reference slots and shared-PCM record capacity. Core/release/MSRV
gates and fresh code/evidence reads pass under the documented same-family waiver.
The [note-magnitude binder](reviews/phase-10b-note-binding.md) now bounds parameter/
island scratch and magnitude/tuning outputs while preserving ordinary partial
results and typed storage-failure precedence. Core/release/MSRV and fresh design/
code/evidence reads pass under the documented same-family waivers.
The [routing storage](reviews/phase-10b-routing-storage.md) now bounds all eight
channel/bus/send work, index and output arrays while preserving IDs, source/tap
selection and partial failures. Core/release/MSRV and fresh design/code/evidence
reads pass under the documented same-family waivers.
The [flat lowering tables](reviews/phase-10b-lowering-tables.md) now bound twelve
binding, group, traversal and state arrays, with explicit borrowed-lookup overlap.
Core/release/MSRV gates pass with explicit finite-output checks. Fresh design/
code/evidence reads pass under the documented same-family waivers.
The [lowerer schedule storage](reviews/phase-10b-lowering-schedule.md) now bounds
operations, prepared/timing rows and buffer widths, with separately charged step
inputs. Core/release/MSRV gates and fresh design/code/evidence reads pass under
the documented same-family waivers.
The [modulation work storage](reviews/phase-10b-modulation-work.md) now bounds
landing/deferred scratch and removes the own-modulations work Vec. Core/release/
MSRV gates and fresh design/code/evidence reads pass under the documented
same-family waivers.
The [flat lowerer input/output work](reviews/phase-10b-input-work.md) now bounds
all remaining voice/aligned/source/buffer/bound/summed/resolved/output work.
Core/release/MSRV gates and fresh design/code/evidence reads pass under the
documented same-family waivers.
The [compiler warning storage](reviews/phase-10b-warning-storage.md) now bounds
its outcome array and exposes sticky inline collection failure, preserving
established errors and refusing otherwise successful incomplete outcomes.
Core/release/MSRV gates and fresh initial/focused design, code and evidence reads
pass under the documented same-family waivers. Other compiler/renderer/shared/nested owners, later copies
and the complete native grant still need coverage.
The [renderer construction storage](reviews/phase-10b-renderer-storage.md) now
bounds all local arrays/history and composes registry/producer backing quotes.
Core/release/MSRV gates and fresh design/code/focused/evidence reads pass under
the documented same-family waivers. The passed plan, later bindings and copies,
and the complete native grant remain separate.
The [whole Core compilation quote](reviews/phase-10b-compiler-storage.md) now
composes all compiler-created backing before validation and separately charges
PCM leases. Core/release/MSRV gates and fresh design/focused/code/evidence reads
pass under the documented same-family waivers. Native pre-IR counting and the
managed ledger consumer remain required before a whole native grant is claimed.
The [native Core price before IR](reviews/phase-10b-native-core-storage.md) now
prices the Core portion from captured snapshot counts before native buffers,
and the actual lowerer guards its built IR before Core compilation. Core gates,
release/MSRV/native controls and fresh design/code/focused/evidence reads pass
under documented same-family waivers. Physical canonical/source/IR/program pins,
headers, later host owners and the complete managed native grant remain open.

The [canonical snapshot retained backing](reviews/phase-10b-snapshot-storage.md)
now traverses actual document, selected asset, encoded and shared-header owners
with checked retained capacities and isolated supported-build Arc witnesses.
Core/release/MSRV controls and fresh design/focused/code/evidence reads pass
under documented same-family waivers. This quote does not yet
supply the whole native construction/host grant or its sealed ledger consumer.

The [complete placement source backing](reviews/phase-10b-placement-storage.md)
now composes the captured source pipeline before native graph construction,
including checked shaping/interval/duplicate/error owners and per-request pins.
Capacity-only pricing preserves ordinary validation order. Core/release/MSRV
controls and fresh design/focused/code/evidence reads pass under documented
same-family waivers. Its remaining whole-program and host work is tracked below.

The [managed native compiler product](reviews/phase-10b-native-program-storage.md)
now composes sources, graph/IR, Core, sampler work, PCM views and complete capture
pins before construction, and retains the actual compiler result under one cold
RuntimeStorage reservation. Native preparation still needs an additional grant
from the same ledger. Coordinator/backend integration, actual native PCM/adoption,
production consumers and the remaining 10B streams stay open.

The
[managed runtime seam](reviews/phase-10b-managed-runtime.md) adds generic owner
compile/prepare/render/collect and lifecycle paths with checked confirmation.
Its synthetic control tests do not qualify a native backend or runtime ledger.
The [readonly runtime identity component](reviews/phase-10b-runtime-identity.md)
adds actual project-lifetime comparison and owner/confirmed-compilation identity;
it supplies no native-source authority.
The PCM mapping's prerequisite [shared finite projection](reviews/phase-10b-shared-projection.md)
now uses one table for linear and loop note consumers, with the core Rust gate
and independent repair review complete. This supplies no PCM source provenance.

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
| P04-R004 | [ADR-0028](decisions/ADR-0028-long-running-job-contract.md) is Accepted with retained EVD-0028 and independent review | The contract prerequisite is discharged; Phase 10B still must implement and qualify the shared service before any job outcome or phase exit is claimed |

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
10B. P05-R001 still blocks nonunity amplifier-level lowering. The first consumer
of an uncarried saved effect, port, script, note-lifetime rule or modulation law
must establish its fidelity disposition before lifting its diagnostic.

## Phase 8 residual obligations

| ID | Residual | Pull-forward rule |
|---|---|---|
| P08-R001 | Oversampling and rate islands remain unbuilt; saved nonunity oversampling is diagnosed and excludes a parity verdict. | The first Sound Core rate-extension slice, before any nonunity-rate node or saved oversampling consumer, must define rate conversion, history and composed latency and qualify them. Phase 9 inherits this before such an expansion. |
| P08-R002 | Saved multiple terminals, module-input fan-in, implicit cyclic feedback, additional distortion/delay modes and tempo-following delay time remain refused by name. | The first lowering slice for each named route must define its law, explicit graph representation and a same-input V1 oracle before lifting that refusal. Native fan-in and explicit shared feedback already exist; no saved feedback boundary is inferred. |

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
- Project dependencies: canonical ProjectRevision is accepted in 10A; durable
  take assets and atomic insertion remain Phase 10B/10D implementation work. GUI/MCP expose the same
  callback-confirmed session token and lowering-input digest; neither is a
  canonical project revision. The Application service remains 10B work.

### Other known defects and owners

The V1 Song return-bus allocator can reissue its saturated `u16` maximum ID; V2 refuses bus IDs at
or above 256 before migration. The native 10A allocator refuses exhaustion and remaps scoped source
IDs. The remaining V1 allocator repair belongs to its next consumer; the 10D product importer must
reject ambiguous source identities before mapping them. MCP `set_song` retains old engine-side
return-effect chains, which a reused bus ID can expose. Atomic Song/engine replacement and stale-
chain removal remain Phase 10B's transaction work before claiming atomic mutation fidelity. V2's
lineage fence prevents DSP state inheritance; it does not repair either V1 stored-state defect.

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
  Phase 10B still owns its revision-pinned service implementation/qualification. Product conversion is 10D work.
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
