# Phase 10B exact software PCM producer frame

Status: independently consulted boundary method, 2026-10-28. The
[engine source/capture component](reviews/phase-10b-pcm-source.md) is implemented
under its recorded gate and fresh-reader waiver. The
[retained mathematical projection](reviews/phase-10b-pcm-mapping.md) is implemented
as a separate component. The
[canonical insertion primitive](reviews/phase-10b-audio-insertion.md) is implemented
separately; mapped Application authority, shared audio recording custody and
audio replace remain outstanding. The independently read supplemental
[audio custody/construction method](phase-10b-audio-custody-frame.md) was blocked
by authority contracts M1/M2. The revised supplemental method now passes focused
construction consultation and permits dependent implementation under its added
contracts. The earlier consultation below covers this producer frame only;
neither consultation accepts an implemented mapped audio backend.

## Objective and authorities

Implement the missing engine-owned software PCM producer selected in
[the recording design](phase-10b-recording-design.md#recorded-pcm-and-a-real-software-mapping-producer).
[ADR-0103](decisions/ADR-0103-recording-commit-custody-and-retries.md), TAKE and
APP remain binding. This is the producer prerequisite for mapped
`ImportRecordedAudio`, not an alternative to that transaction or to audio
replace. Existing microphone `PcmTake` and backend timestamps gain no mapping
authority. Physical input, compensation and concurrent capture remain outside
this proposed exact software witness.

The [restored checkpoint](reviews/phase-10b-restored-review.md) supplies ordinary
candidate/source reservation and note custody. Its remaining-delivery section
retains all Phase 10B work/exits and all 10C–10E obligations.

## Proposed ownership and entry points

The experimental `simulated-ingress` boundary would contain a non-cloneable
prepared PCM capture, typed finite frame window, immutable linear tempo/anchor
capture, source layout, bounded descriptor count and preallocated PCM slab.
Use the existing recording frame/byte/projection limits; an explicit typed
descriptor-count request must also fit the aggregate byte budget. No persisted
format, shipping dependency, supported wire contract or unsafe code is needed.

Preparation runs cold through the existing owning `SessionControl`, whose
`StreamControl::plan()` exposes the actual prepared rate/layout and whose
private session origin already distinguishes generation, epoch, plan and table.
The capture binds to that actual session capability. Callers cannot authorize
capture by passing an arbitrary equal-looking public epoch or plan identifier.
Add a cold-minted private session-family seal shared by control/audio/source
owners and carried through their authorized replacement preparation. Independent
session opens receive different seals. Callback checks only compare existing
seals; they allocate, clone and destroy no seal owner.
An admitted capture is retained until explicitly resolved cold; callback paths
borrow it and cannot destroy its buffers on success or error.

The initial producer is a real engine-owned, finite software source prepared
cold from immutable original PCM. It is not an independent device-clock input
and does not accept a caller-stamped raw block on each callback. Reuse existing
`InputFrame` for source positions and `OutputFormat` for the source rate/layout.
A non-cloneable source owns its generation and advances its own source cursor;
its emitted spans have private provenance, positions and immutable samples.
Dropping a span cannot renumber the next span to conceal a lost prefix.

The source is borrowed by an owning-session render entry and emits at each
fresh engine quantum, after actual session commands have been applied and
before that window is rendered. Carry-only windows emit no second source span.
The source rate must match the actual engine rate; its explicit source layout
may differ from output layout. Original PCM is captured before any optional
monitoring, gain or resampling. Arbitrary caller block partitions remain
supported; neither capture endpoint must be a callback boundary.

Capture and render outcomes are separate fixed-size results. Capture capacity,
shape or source failure must not suppress rendering of an otherwise valid plan.
A render failure retains the existing output-silencing behavior. Capture
completion has the nominal-input meaning defined below; it makes no claim
about successful output delivery. Callback paths borrow all source/
capture buffers and cannot destroy them on success or error. No hot path
allocates, frees owned storage, locks, logs, performs I/O or waits.

The first implementation is a serial exact-software host over the real owning
renderer. It does not enable capture on a backend thread. Such an adapter must
first qualify transfer/return custody and callback-worker join, retaining every
source/capture buffer until the worker is quiescent. A borrowed parameter alone
does not supply that lifecycle proof.

## Nominal source time and the render cut

The producer uses the quantum's actual nominal input-domain engine frame after
`SessionRuntime::boundary`, not `SessionAudio::clock()` sampled at a host
callback's entry. That getter advances by rendered quanta and can remain fixed
while carry is delivered. The first delivered output frame is another timeline;
the initial Q-frame carry even precedes nominal engine frame zero. No implicit
Q subtraction or latency compensation is applied to original source frames.

The source is scheduled against one finite nominal engine interval and owns
its independent `InputFrame` cursor. At a fresh quantum it emits the exact
intersection with that interval, including sub-quantum start/end offsets. Its
first emitted frame is zero only when that is the source's admitted origin;
a selected subrange retains its actual source-frame start. A missed source
quantum or discarded source span must fail the next expected-position check.
The capture must not generate source identity or sequence from its own count.

Every emitted span and recorded descriptor names the cold-bound source
generation, original source-frame range, exact corresponding nominal engine
range, epoch, rate and layout. Validate both generation and contiguous source
ranges independently of the engine range. The cold finalizer rechecks the full
chain, selected length and exact exclusive stop fence. Zero progress cannot
consume unlimited descriptors. Missing, duplicate, overlapping, reordered or
unsupported material cannot become Complete.

At each fresh window, compare the full actual private session origin, including
PlanId as well as generation, epoch and table. Plan replacement interrupts an
in-progress capture, including continuation that preserves the epoch/anchor. It does not
block otherwise valid replacement or rendering. A different session-family
seal is foreign and refuses without mutating that owner; a matching seal with
a changed origin interrupts its retained old capture. Owning running-replacement
entries must report that change at actual adoption, rather than rely on callers
continuing to invoke the ordinary render entry during a crossfade. Each window in the
selected interval must have the exact retained structural `Playing(anchor)`
state after due commands. A Stop/Panic before the requested exclusive end
retains an incomplete prefix with its actual boundary. Play at the selected
start and Stop exactly at its exclusive end are valid; callback partitioning
must not change either result in a fault-free run. A nominal quantum fault
inside the selected interval also identifies the same qualified source
prefix under every callback partition. A monotone applied-transition witness prevents
an interior stop/restart from disappearing behind equal-looking final state.

## Completion and publication meaning

Complete certifies that every selected original source frame was generated,
retained and correctly mapped under its bound session/transport, and that each
nominal quantum intersecting the selection completed successfully. It certifies
neither delivered output nor monitoring. This matches the producer's nominal
input timeline and keeps source data distinct from audition/output diagnostics.

Source production and capture publication have separate monotone cursors. Stage
one fresh quantum's source bytes/descriptors in preallocated cells. After that
quantum's scheduler/renderer path succeeds, validate its actual advancement and
binding and publish its contiguous selected prefix by infallible fixed-size
movement. Seal Complete when the successful published prefix reaches the exact
selected end. Failed quanta publish none of their tentative source material;
an in-progress take becomes Interrupted with its earlier qualified prefix and
fixed-size fault. The tentative bytes remain retained for explicit cold
inspection/disposition and cannot be silently finalized as a complete take.

A fault in a quantum after the selection's end does not rewrite a Complete
source take, even if the outer render entry silences the entire caller output.
Likewise a later carry-delivery error does not invalidate source quanta that
already succeeded. The render result must still report that error and its
output-silencing effect independently. There is no whole-callback capture
rollback and no wait for output delivery to authorize original source data.
Thus the same selected nominal quantum successes/faults yield the same capture
result when callbacks are partitioned differently. A selected end inside a
quantum is qualified only if that entire intersecting quantum succeeded.

A callback validation failure that occurs before new source production
interrupts an in-progress take with its actual observed engine boundary; it
cannot create missing descriptors or an apparent completed suffix. After
Complete, such a failure remains a separate render/output observation. Faulty
callback geometry and fault injection ordered by callback number need not be
equivalent across different callback partitions; no such equivalence is claimed.
No second fallible acknowledgement follows source publication.

Validate all original source PCM as finite at cold source admission. A bad final
sample refuses before replacing any prior source/capture. Every source-to-slab
copy preserves finite binary32 bits, including signed zero. An injected invalid
span or geometry fault at the hot boundary also refuses clean publication;
no callback repairs or clamps the material.

## Musical-map authority

A `CompiledPlan` and an epoch do not prove a tempo map. Engine storage/projection
certifies nominal frame provenance and the mathematical finite forward-law
inverse; it cannot by itself mint a canonical mapped-take authority.

The Application host must retain the immutable snapshot, tempo capture and
actual PlanId/session binding used by its real compilation/activation path.
Arm derives its map from that retained source and verifies the actual active
binding; a caller cannot supply unrelated base/plan/map fields. If editing and
audible revisions differ, the host must prove the armed transport mapping is
the installed source's mapping or refuse arm explicitly. An already committed
failed tempo compile must not relabel the still-audible plan's capture map.

Retain that provenance through source completion and canonical preparation.
Only the Application-qualified map/target/epoch path can offer mapped audio
for `ImportRecordedAudio`. A raw complete PCM prefix, a caller-supplied map,
or a successful mathematical projection alone cannot authorize insertion.
The producer and Application witnesses must cover both halves; neither is a
substitute for the other.

Reuse one internal finite projection implementation with the note recorder.
The existing table exhaustively enumerates the actual forward law and resolves
nearest-frame ties and equal-frame plateaus to the earliest admitted tick.
Refactor its linear tempo/interval/anchor inputs without changing that law,
including the signed anchor round-trip check. Return original nominal engine
endpoint, chosen tick and signed forward-frame residual separately. The PCM
payload retains the full exact selected window. Later render preparation at
two sample rates must not change that original source identity.

## Storage and publication

Charge the original prepared source PCM separately from the capture slab.
Charge fixed capture metadata, the full raw slab reservation, every descriptor,
the retained tempo map/table and any temporary projection view before admission.
Grant/capacity checks cover actual vector capacities where vectors are used.
The canonical finalized PCM copy is a separate cold reservation; the raw and
finalized copies remain separately charged until their owners release them.
Application snapshot/history/asset charges remain additional obligations.

Completion does not release raw attribution or publish a project mutation.
The existing serial custody/retry protocol must later own the producer and
stage the ordinary sample/map/instrument/pattern/placement transaction. Source
quality reservation must still follow all fallible canonical preparation and
hold through historical result storage. This frame does not weaken that cut.

## Consultation and stopping rule

The first independent consultation found five blocking holes: a callback-head
render clock used as a source cursor, incomplete origin binding, capture-minted
source sequence, unproven tempo-map authority and sealing before the whole
callback result. This revision selects nominal quantum source production,
private source spans, complete origin/window checks, Application map provenance
and tentative/public watermarks. The focused reread accepted B1–B4 but found
that the whole-callback watermark contradicted nominal-input partition
invariance. This revision selects successful nominal-quantum publication and
separate output diagnostics instead. The final focused reread found no remaining
blockers in this method. In particular, the source timeline is nominal
engine input time; the source is not stamped from delivered output time.

The Codex/GPT author wrote this frame and its falsifiers. Fresh Claude-family
readers performed the [initial consultation](reviews/phase-10b-pcm-producer-design-review.txt),
[first focused reread](reviews/phase-10b-pcm-producer-design-rereview.txt) and
[final focused reread](reviews/phase-10b-pcm-producer-design-final-rereview.txt)
with Read/Grep/Glob only, slash commands disabled and strict empty MCP
configuration. They authored no frame, delegated no work, changed no files and
each exited zero. The optional qualified-prefix wording repair and explicit
in-progress qualifier preserve the reviewed source-completion rule.

Falsifiers are Complete after a wrong binding/map/rate or missing/duplicate
span; an unknown stop boundary; changed source sample bits/shape; a render
profile changing canonical source identity; uncharged retained storage;
partial canonical insertion or retry duplication; lost custody on close; or
callback allocation, deallocation, blocking, I/O, logging or waiting. Additional
falsifiers are Complete with a failed quantum overlapping the selection,
retracting a Complete take because a later quantum or carry delivery failed,
a carry-only call re-emitting input, and accepting a new public map against
an old installed plan. Any counterexample blocks the affected implementation. Optional detail
does not. A table/producer unit test alone does not qualify the owning callback
or an audio application transaction.

## Required witnesses and remaining scope

Drive the real owning renderer with partitioned exact software input, including
nonzero start/end projection residuals, bad final samples, exhausted descriptor/
frame/byte budgets, missed start, gaps, wrong owner/epoch/rate and due transport/
replacement boundaries. Place the first failing quantum after the selected end
both inside the same callback and in a later callback: the Complete source
result must agree while both render failures remain visible. Fail a quantum
that overlaps the selected end and verify identical qualified prefixes under
several partitions. Also fail a later carry-only delivery after Complete.
Check original samples/shape bit-for-bit, complete cold
descriptor validation and callback allocation/deallocation exclusions. Preserve
the existing note-table oracle tests and rerun the evidence/core gates required
by the changed dependency closure. Final callback code needs an independent
uncommitted review.

Mapped audio insertion, audio replace, concrete jobs, coexistence/conformance,
rendered compile/activation and every remaining 10B work/exit item are still
required. All 10C–10E work remains required. This proposed producer slice cannot
close Phase 10B or replace the outstanding audio-replace design and witnesses.
