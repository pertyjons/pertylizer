# Phase 10B recording transaction design

Status: proposed design. The [checkpoint review](reviews/phase-10b-checkpoint-review.md)
identified two recording defects, final armed-state recheck and first-attempt
mapping/tempo validation; its focused reread confirmed those repairs before
commit `1c885473`. [ADR-0103](decisions/ADR-0103-recording-commit-custody-and-retries.md) and its
current TAKE/APP amendments now select the recording consumer contract.
The [restored checkpoint](reviews/phase-10b-restored-review.md) now implements a
bounded serial note-custody/retry consumer and an exact software witness.
Full recording implementation/qualification and every Phase 10B exit remain
outstanding; this design record does not claim broader delivery.

## Scope and current evidence

[APP](specs/spec-application-operations.md),
[TAKE](specs/spec-recording-takes-and-commit.md) and
[ADR-0024](decisions/ADR-0024-recording-take-and-commit-semantics.md) require an
atomic canonical transaction for performed notes and completed audio. Capture,
projection, project commitment and audible activation are distinct outcomes.

The current `recording::notes::NoteArmInput` retains `FixtureTargetId` and
`FixtureRevision`, which explicitly claim no canonical authority.
`SimulatedNoteRecorder::project_notes` returns a `ProjectedTake` that exclusively
borrows the recorder and certifies finite note projection, including native
signed frame error. It rejects incomplete captures and unsupported sustain or
expression. It is not a project transaction.

The mixed application's `software_performance` capture has no canonical target,
revision or musical map. Its raw results cannot be relabelled as mapped takes.
The application's `PcmTake` retains original PCM shape, source-frame positions,
optional backend timestamps and gaps. These provide no engine-epoch mapping.
Timestamp age is not calibrated physical input/output compensation.

The initial implementation scope is a single serial cold owner and exact
software sources. Concurrent capture/commit ownership, physical-clock mapping,
production hardware adapters and their Phase 9 host gates remain unimplemented.
No fixture ID, source ordinal or GUI selection becomes canonical authority.

## One serialization owner and the publication cut

One application-thread owner contains `ApplicationCore`, the recorder, capture
registry, retry ledger, asset reservations and retained arm snapshots. Arm,
stop/seal, input consumption, prepare, reserve, publish, acknowledgement, retry,
disposal and project-open/close requests all enter this owner serially. There
are no separately locked core/ledger/recorder objects or inverse lock orders.
Callbacks only publish through their existing bounded input seams; they never
wait for this owner. A request received while its predecessor is running waits
in a bounded cold request queue or is refused before admission. An executing
attempt cannot be replaced or recursively entered.

Commit preparation refuses with `CaptureStillArmedOrActive` if this recorder
owns **any** armed or active capture, including one unrelated to the candidate.
It does not pause input consumption for an ongoing recording. Only sealed
retained takes can commit. This deliberate initial scope restriction protects active capture;
parallel capture while another take commits is not an accepted implementation.

Preparation can fail and can be slow: projection is converted into owned typed
candidate data, its exclusive borrow ends, and the owner stages the complete
canonical candidate, document validation/encoding, allocation floor, history,
asset changes, diagnostics and exact result storage without publishing. No
source-quality guard is held across this fallible work. This requires a real
prepare/publish split inside the Application transaction implementation; wrapping
`ApplicationCore::execute` and checking quality only before it is insufficient.

After preparation the serial owner consumes the exact-source records through
an explicit finite publication fence and applies their sticky quality updates.
It then performs one final reservation step: recheck candidate expected revision,
actual capture/session binding, the absence of **any** armed/active capture,
and current effective quality/version, and reserve publication against that exact version in the ledger. This is the recording
commit's linearization point. A known fault at this point refuses automatic
commit. Version or reservation failure publishes nothing and retains custody.
An arm admitted between preparation and reservation therefore refuses this
candidate with `CaptureStillArmedOrActive`; no prepared candidate can bypass
the exclusion by relying on its earlier check.

For the initial exact software source, source delivery and this reservation are
steps on the same serial schedule: a source step is ordered wholly before or
after the reservation. A source step after the reservation is a post-commit
quality observation even if its nominal timestamp lies in the old capture
window. It cannot be moved before the cut by inspecting its timestamp. Queued
records through the reserved fence must all be consumed; an unconsumed earlier
record falsifies this cut. No concurrent source is supported by this proof.
A later concurrent adapter must atomically coordinate its producer fence/sticky
fault publication with this reservation, or quiesce its sources first; merely
reading a version once does not qualify that adapter.

After reservation, document/history/result publication is infallible ownership
movement into previously reserved storage. No validation, encoding, allocation,
I/O or user callback remains. If a future implementation cannot make this true,
it must refuse before reservation. Owner destruction/process failure recovery
is outside this in-memory service and remains Phase 10D; no durable exactly-once
claim is made. Subsequent source steps update retained quality and never silently
undo the original committed project effect.

## Canonical arm context and explicit attempt mapping

Application owns an immutable, nonserializable arm context containing:

- the captured `ProjectSnapshot` and its actual instance-qualified revision;
- a `PatternId` note destination or explicit `TrackId` recorded-sampler target;
- finite song selection, pattern-local origin and mapping evidence using typed
  `SongTick`, `ClipTick` and `TickSpan`, never a GUI cursor or raw frame offset;
- overdub/replace intent, event class, explicit quantization intent and retained
  tempo/transport mapping;
- private actual recorder session, source generations, stream epoch, sample rate
  and original mapping/compensation provenance;
- pre-reserved capture, quality, receipt and asset/snapshot-budget entitlements.

Arm validates the target and all capacities before capture starts. Its context
binds to the actual engine arm result privately. Fixture tokens remain opaque
adapter tokens. Editing a reusable pattern intentionally affects all placements;
creating an independent pattern/placement requires a distinct explicit intent.
Loop/pass input needs its retained certified loop mapping, not linear inference.

Every attempt supplies a complete draft: target, expected base, selection,
mode, quantization and explicit song-to-destination musical mapping. The first
attempt must exactly retain the armed target, expected base, selected source
interval, destination mapping, mode and quantization. A different initial base is refused; even an
unrelated canonical edit may conservatively conflict. Only an acknowledged
known-no-effect result permits an explicit successor with a new same-instance
base, target and destination mapping. The selected source interval, mode and
quantization still equal the armed intent; an interrupted replace arm therefore
requires explicit selection/preview of the full armed interval, including any
unrecorded remainder, or refusal/disposal. No shorter replacement interval is
inferred from its recorded prefix; changing those requires a separately
explicit transformation/copy workflow, not an implicit retry. In particular an
overdub arm cannot silently become replace.

No attempt inherits a placement-derived mapping silently. Validate all mapping
references/intervals against its supplied base. A moved/deleted placement that
invalidates the supplied map refuses. Replacement mapping must itself validate;
never infer a moved offset. Complete/incomplete recovery selection names the
exact quality version observed by the caller; a newer fault before reservation
refuses that selection and requires fresh inspection.

For both first and later attempts, the original capture context, raw timestamps,
certified tempo table and original projection errors remain immutable. No
attempt projects through the current tempo map. Compare every attempt base's tempo/transport content to the arm snapshot;
if it differs, return an explicit `CaptureTempoDiffersFromBase` diagnostic and
require the draft to acknowledge use of the original mapping. Without that
explicit choice refuse. Report both source and destination mapping identities
and any destination offset, keeping native timing error distinct from snapping
or declared correction. No physical compensation is inferred.

## Capture custody and note commitment

The registry owns the sole raw payload until explicit disposal/reclamation.
Notifications and previews are replaceable references. Failed projection,
preparation, revision conflict or publication reservation preserves custody and
any already finalized immutable asset. Complete sealed outcome plus any sticky
fault is incomplete; partial recovery requires an explicit recovery selection
and never silently becomes replace. Reject unsupported expression/sustain,
nonpositive projected lifetime, wrong binding, mapping escape or unrepresentable
musical values as a whole.

A note commit mints fresh `NoteId`s and updates `Pattern.note_order` in one
candidate. Overdub retains existing notes. Replace removes only notes whose
local starts lie in the explicit half-open selection; earlier onsets keep their
tails. It does not erase controller lanes or editor references implicitly.
Referenced deleted notes require the ordinary declared typed cascade policy or
refusal. A last invalid note, conflict or capacity failure publishes no partial
notes, allocation movement, assets or history. Projection retains native signed
frame errors separately from quantization/correction diagnostics.

The ordinary Application result names base/result revision, created/affected
identities, deterministic diagnostics and `Plan` impact. One history unit retains
before/after document and referenced assets. Commit does not release raw custody
or late-fault attribution. Durable undo/recovery remains Phase 10C/10D.

## Recorded PCM and a real software mapping producer

The [consulted PCM producer frame](phase-10b-pcm-producer-frame.md) refines this
software method: nominal quantum source emission, private source/session
provenance, Application tempo-map authority and per-quantum input publication.
Its reports resolve the callback/output-domain asymmetry before implementation;
they do not implement or qualify the producer or mapped audio transactions.

Existing hardware `PcmTake` alone is insufficient for musical placement. The
proposed initial producer is an **engine-owned software PCM source**, not that
hardware path. At an ordered render boundary it receives the actual epoch-scoped
engine `SampleTime`, device-independent render sample rate and the same retained
finite tempo table used for capture. A preallocated source emits original PCM
frames in that engine frame domain, before monitoring gain/resampling, and emits
bounded block descriptors naming source generation, contiguous source-frame
range and exact corresponding engine-frame range. The first source frame and
engine frame share that boundary; every subsequent descriptor proves equal
sample-rate one-to-one advancement. No wall clock/backend timestamp is used.

The cold worker verifies every descriptor, generation, epoch, rate, frame count
and continuity before finalization. Epoch change, missing/duplicate block,
resampling, counter overflow or unknown stop boundary interrupts/refuses the
complete mapped take. This is a new producer/qualification task; it does not
retroactively certify existing microphone captures. Exact injected PCM can drive
the producer in executable tests using the real engine epoch, boundary order
and certified finite tempo mapping. Hardware compensation remains ADR-0022.

For each selected capture start/end the mapper chooses a representable musical
tick by minimizing absolute forward-frame distance in the retained finite
projection table; ties and equal-frame plateaus choose the earliest admitted
tick, as the existing note projection does. It reports
`signed residual = forward-mapped chosen tick frame - original engine frame`
as typed signed `FrameDelta`. Return the original frame, chosen tick and residual;
never discard a sub-tick error or call it latency correction. The sample payload
keeps its full exact selected PCM window. The neutral trigger placement uses
the chosen start tick and reports its residual rather than pretending alignment
is exact. Gated end mapping reports its own residual. OneShot/gated behavior and
finite trigger duration are explicit authored choices.

No new AudioTrack field, persisted node kind or project envelope is needed:

1. Finalize finite original interleaved samples into `CanonicalAsset::from_pcm`
   with exact source `PcmShape`, rate/channels/frame count. No monitoring output,
   gap filling or implicit resampling is imported.
2. Create `SampleAsset` with
   `SampleSource::new(SampleOrigin::Recorded {}, None)`. Raw capture has no
   separate encoded original file; the canonical header owns its exact shape.
3. Create ordinary `SampleMap`/`SampleZone` with explicitly chosen crop region,
   root/key/velocity range, tuning, gain and sampler settings.
4. Create an owned sampler patch/channel/instrument and bind the explicitly
   named existing unbound instrument track. A bound/deleted track refuses
   unless an explicit separate rebind draft is supplied.
5. Create a neutral pattern, root-matching trigger note and ordinary placement
   at the explicitly mapped interval. Runtime epochs/timestamps are diagnostic
   metadata outside native persisted content.

All entity IDs, asset-bank changes and authored insertion stage atomically.
The digest remains content identity. Metadata/settings are preserved or refused,
never omitted. Asset-only import is a separate explicit intent with no invented
placement. Native validity does not imply renderer/map-bank support.

### Audio replace remains a required open implementation

The initial sampler-insertion operation is **overdub only** and rejects audio
replace explicitly before preparation. This is an implementation limit, not
completion of TAKE's required replace mode or full Phase 10B recording work.
Canonical arbitrary audio replace cannot be inferred from deleting overlapping
sampler placements: cropping/tails, shared instruments/maps, region ownership
and external references need explicit semantics. A later design must define
selection membership, left/right surviving material, exact crop offsets and
residuals, identity/reference handling and one atomic undo unit. It requires its
own falsifiers and independent boundary review before implementation. No phase
exit may count this refusal as successful audio-replace support.

### Storage charges

Admission uses separate explicit byte/count budgets, all checked before arm or
preparation. Charge original retained PCM capacity (including unused reserved
capture pages), finalized canonical PCM bytes/header even while the raw copy
still exists, projection/draft/receipt storage, and arm-snapshot asset pins.
Raw and finalized copies are two charges until one owner releases its copy;
deduplication does not excuse an unaccounted retained owner. Pinned old assets
are conservatively charged per retained snapshot reservation, including assets
also reachable elsewhere, with no optimistic sharing credit. Implementation
may improve accounting only with proven shared-allocation ownership tracking.

Application asset admission separately charges canonical asset bytes retained
by current and history candidates under its declared limits. The capture and
Application budgets both charge their retained owners during handoff; neither
assumes the other will release. Finalization reserves the completed-copy charge
before allocating, and candidate preparation reserves history/asset charges
before publication. A failed insertion retains charged completed PCM for retry.
Exhaustion refuses the new work without evicting existing payloads or results.
Raw metadata/frame descriptors and pinned document overhead need explicit
bounded-count/byte accounting too. Unbounded `Arc` snapshot retention is not free.

## Bounded exactly-once recording retry protocol

Ordinary APP operations retain their no-deduplication contract. The following
recording-specific service follows the accepted ADR-0103 TAKE/APP consumer
contract. Ordinary `ApplicationCore` operations still have no deduplication;
the recording consumer must implement these acknowledgement/expiry rules
through that same atomic machinery and obtain its required boundary-code review; no persisted/wire format
or shipping dependency edge is changed by this design document.

At arm reserve one ledger row, non-reused checked capture generation and initial
attempt capability. The caller receives both before it may commit. Arm is not
implicitly retryable. The authorized owner can enumerate every retained row and
recover its immutable arm context, current status and actual attempt capability
after a lost Arm response; repeated Arm is never inferred to be the same call. A fixed row
contains custody, one live attempt input/result, an acknowledgement tombstone,
current quality/version, source-quiescence state and pre-reserved response space.
New arms refuse when full; existing rows retain their reserved attempt/result
capacity and **may prepare/commit while the ledger is full**. Checked generation
exhaustion refuses new admission and never wraps.

A commit call supplies its caller-known capture/attempt identity and complete
draft. First admission fixes the exact normalized draft and a single
Application-issued `OperationId`. The row records `Preparing`; status queries
wait for their serial turn and cannot observe a partially published result.
Duplicate concurrent requests cannot enter a second execution. A duplicate is queued/refused as busy until the serial first
call completes, then replayed. It is never interpreted as a fresh attempt.
Any changed payload under that identity refuses. Validation/refusal outcomes
also occupy the reserved exact result cell; losing their response is safe.

After publication or refusal, replay returns the **same immutable result**, its
same OperationId/revisions/entity IDs/diagnostics, plus a **separate current
quality observation/version**. Replays are resolved before current-base conflict
checks. A late fault never rewrites the historical result or disappears behind
it; replaying success can therefore show a newly faulted retained capture.
Every preview/status/result response exposes this separation.

Result acknowledgement supplies the exact attempt identity and exact retained
result identity (OperationId plus the stored outcome binding). A stale attempt's
acknowledgement cannot acknowledge another attempt. Acknowledgement is idempotent
and re-readable. Quality acknowledgement independently names the exact observed
version; older versions never acknowledge a newer fault. Saturated quality
versions are explicit; acknowledgement/reclamation at saturation requires all
sources quiescent, so another indistinguishable update cannot race it.

Only an acknowledged known-no-effect result enables retry. Before calling retry
the caller chooses a checked successor-attempt identity from the capture's
non-reused attempt sequence and supplies predecessor attempt/result binding,
plus the complete new draft. The owner validates that exact predecessor and
successor relation; an arbitrary public number grants no authority. Installation
of the successor is idempotent: replay returns the same accepted capability and
draft binding, even if its original response was lost. `current_attempt(capture)`
and `acknowledgement_status(capture, attempt, result)` are re-readable queries.
Thus the caller knows a retry identity before a lossy call, and never needs an
unrecoverable capability generated only in a lost acknowledgement response.

There is only one live attempt per row. Installing the successor can expire the
acknowledged predecessor's full result, but retains its exact transition/ack
binding until the successor changes. Older queries return explicit expired
status; they never acknowledge the current result or create an operation. An
unacknowledged/uncertain result cannot expire, retarget or be disposed. A
successful attempt is terminal for this capture: no fresh-attempt second
insertion. This deliberately restricts ADR-0024's different-target rationale to
known-no-effect retries; intentional reuse requires a separately designed copy
workflow, not retry.

Transient stale-base/target/mapping or released-capacity failures may admit a
healthy same-instance retry. Permanent ID/revision/generation exhaustion cannot
be repaired by retry; unreleasable history limits likewise promise no same-instance
recovery. Preserve custody and report the exact limit. This design has no
cross-instance transfer, so explicitly dispose after observing/acknowledging
that result if the user chooses to open another project.

## Close, disposal and reclamation

Project close, new/open and owner shutdown refuse while **any** capture/receipt
row remains unresolved. They do not silently drop an old instance's takes or
rebind them to the next instance. To leave it, the caller must stop/seal or
interrupt active capture, consume the exact retained result if present, explicitly
acknowledge its exact attempt/result, explicitly request disposal of an
uncommitted raw/completed take or acknowledge a terminal committed take, quiesce
all participating source generations, and acknowledge their current quality.
A disposal call itself has a caller-known identity and idempotent re-readable
status; a lost response cannot make close guess whether custody survived.

Only then reclaim the row and release raw/finalized/snapshot budgets cold. Close
succeeds only after every row reaches that state. Ordinary process crash is not
a supported close/recovery workflow. Successful commit alone never releases
attribution storage. No implicit timeout, eviction or unlimited replay cache
exists. Once explicitly reclaimed, old generation-qualified capabilities reject
as expired and can never identify a reused row.

## Focused consultation and stopping rule

This revision chooses one serial owner, no commit alongside armed/active capture,
a final quality/publication reservation after fallible preparation, exact
attempt/result acknowledgement, explicit retry mapping and refusal of close
until custody is resolved. It supplies a new exact software PCM mapping producer
and charges each retained copy/pin; it does not claim those mechanisms exist.

Consumer-contract review must address these falsifiers: can a permitted source step cross the final
cut unnoticed; can a duplicated/lost call create another effect or acknowledge
the wrong result; can close lose custody; can mapping infer a moved placement;
can capacity accounting omit a retained copy? Any such counterexample blocks
implementation of the affected seam. Optional implementation detail does not.
No TAKE/APP requirement or hardware gate is weakened to satisfy a witness.

## Required executable witnesses and remaining delivery

- Implement the real Application prepare/publish reservation and prove no
  fallible work follows the recording linearization point. Attempt commit with
  any other armed/active capture and observe refusal without interrupting it.
  Interleave an accepted arm after preparation but before reservation and verify
  the final armed/active recheck refuses without canonical publication.
- Drive actual exact-input note capture through certified projection and one
  canonical transaction; preserve original context and signed native errors.
  Put a late fault immediately before reservation (no effect) and immediately
  after it (original effect retained, current quality fault visible on replay).
- Test the last projected item failing, wrong/deleted target, stale/foreign base,
  wrong epoch, full history/asset capacity and failed PCM finalization: no partial
  canonical/ID/history publication and charged custody retained. Test healthy
  retry only for recoverable cases; permanent exhaustion remains a clear refusal.
- Test overdub/half-open note replace, pre-selection onset tails and explicit
  dependency handling. A first attempt after a moved placement or tempo edit
  refuses with a known-no-effect conflict against its armed base. Only its
  acknowledged successor may supply a fresh validated destination mapping;
  no attempt infers a moved offset. A changed successor-base tempo requires
  explicit original-map acknowledgement and diagnostics.
- Drop Arm, commit, acknowledgement and successor-install responses independently.
  Authorized enumeration must recover the admitted Arm and its exact capability
  without another capture admission.
  Re-read exact result/status; duplicate old acknowledgements must never release
  a newer result. Concurrent duplicate requests execute once or report busy.
  Successful capture cannot be inserted again by a fresh attempt identity.
- Test close/new/open with raw, failed, committed-but-unacknowledged and
  nonquiescent rows: all refuse. Explicit disposal/ack plus quiescence permits
  close; lost disposal response is safely re-readable.
- Implement exact engine-owned software PCM producer and descriptor checks, then
  original PCM -> asset -> sampler/map/instrument/pattern/placement. Compare
  samples/shape bit-for-bit and report signed nonzero sub-tick residuals. Gaps,
  absent mapping, wrong epoch, unsupported shape or silent resampling refuse.
- Fill ledger slots and stall notifications: new arms refuse while existing rows
  still commit/replay. Exhaust raw, completed-copy, pinned-asset and Application
  asset budgets separately; no uncharged secondary allocation or early release.
  Saturated quality/generation/attempt counters never wrap into reuse.
- Qualify bounded storage and callback allocation/deallocation/lock/I/O/wait
  exclusions. Land normative retry semantics and independently review final
  boundary code. Implement and qualify audio replace separately; it remains a
  blocker to any claim of complete required recording/Phase 10B delivery.
