# Phase 10B audio custody and preparation frame

Status: consulted construction method, 2026-10-28. The original independent
consultation blocked M1/M2. The final focused reread resolves those blockers
and permits dependent implementation under the concrete contracts below.
Its four narrower findings are incorporated here. Remaining native construction
contracts are required new work; the generic readonly and managed-runtime
components are implemented below without accepting a native backend. The mapped canonical consumer and its preparation bounds now exist; no native
audio backend, complete recording transaction, audio replace or phase exit is accepted. ADR-0103, APP, TAKE and the
[producer frame](phase-10b-pcm-producer-frame.md) remain binding.

## Shared protocol and actual authority

Audio must use the existing bounded `RecordingOwner` registry and its one
prepare/reserve/publish path. The context seam is sealed inside the domain
crate: a backend may choose a supported context, but cannot implement an
alternate canonical intent policy. Context callbacks finish before final source
reservation. Open-lifetime identity, original-tempo acknowledgement, quality
versions, result storage, successor admission and disposal remain common laws.
The sealed note and generic AudioArmContext<E> policies now exist. The audio
policy consumes fixed host evidence without qualifying its native producer.
The eventual combined backend must use one closed note/audio context and
projection enum per row in this same registry. Separate owners or switching
Application services while notes remain retained are not substitutes. Row kind
is immutable across retries, and mismatched draft/projection kinds refuse.

`CaptureBackend::prepare_arm` receives the serial owner's actual immutable
`ApplicationRead`, in addition to its context. A future PCM backend must retain
the real compiler's immutable program and its original canonical snapshot,
actual owning `SessionControl`/`SessionAudio`, and the Application runtime
session in which actual rendering acknowledged that program. Its construction
must be private to that real compiler/activation host; a constructor accepting
unqualified public plan/revision/session labels supplies no authority.

At arm compare the actual read's project lifetime, opaque runtime-owner
identity, runtime session, confirmed compilation sequence and audible revision
to the retained installed program. Refuse ended/unacknowledged or
foreign sessions and unfinished replacements. Derive the retained tempo from
that exact program's already-owned projection, not a caller map or the newest
editing document. If editing has advanced, its complete transport content must
still equal the installed source snapshot's transport before arm is allowed.
The actual native plan/rate/epoch must agree between both owning session halves
and that program. The engine's private capture binding remains an independent
check. Later transport/replacement adoption is detected by the existing native
capture witness; a completed nominal take retains its original authority.

The first consumer remains the existing serial software renderer, not a backend
worker or physical device. Public complete PCM, matching labels and mathematical
projection alone do not satisfy this host boundary.

## Immutable material and explicit attempts

The sealed audio context retains one actual arm base, finite song selection,
explicit destination origin and existing unbound instrument track, sampler/map/
metadata settings, mode and quantization choice. Its first attempt exactly
matches that context. An acknowledged known-no-effect result permits a successor
with a new same-instance base, track and explicit destination origin; source
selection, mode, quantization and source settings stay fixed. Transport changes
require acknowledgement of the original retained map, as for notes.

The backend retains the sole raw native take and an immutable finalized
canonical PCM lease. Frame endpoints, unsnapped ticks and signed residuals remain
independent diagnostics. Quantize a selected onset once, then apply the explicit
song-to-destination offset; do not infer cursor/placement offsets. End mapping
has its own residual. Explicit positive trigger duration is independent of PCM
length and collapsed musical endpoints. No crop or resampling changes the full
canonical source bytes. Fractional/unrepresentable native source rates refuse
before the exact integer canonical-rate bridge; truncating casts are forbidden.

`ImportRecordedAudio` is the authorized recording transaction over the existing
`InsertRecordedSampler` primitive. The ordinary primitive now owns one verified canonical PCM lease without
copying its bytes on retry; its owned-asset constructor transfers verified bytes
into that same lease representation. The shared material component is verified in the [material report](reviews/phase-10b-audio-material.md).
It retains no second input asset store. This ownership API does not establish
mapped source authority, and no immutable lease is a resource-accounting credit.
Preparation/failure/result replay cannot discard original material or finalize
it repeatedly. Incomplete recovery and audio replace still need their required
implementation and qualification; an explicit initial refusal does not close
those requirements.

## Required storage and preparation method

The shared context/draft retention hooks are implemented under the
[context retention component](reviews/phase-10b-context-retention.md). Its
original witness was note-only. The generic audio context now uses those hooks
to charge retained metadata capacities and independently pinned snapshots. Include
String capacities, tag-vector capacity/strings and nested patch-author fields.
Check arm plus first draft, and arm plus old/new successor drafts during
replacement. Independently charge the captured installed-program source snapshot
and its assets as well: editing may have advanced to a different arm base even
when transport is equal. Retain that original source snapshot through program
replacement and capture disposal; equal/shared leases give no accounting credit. No new context may silently inherit the note context's zero
additional-metadata assumption.

Reserve raw source, capture slab/descriptors, finalized canonical header/payload,
projection/temporary material, receipt, arm/attempt pins and candidate storage
before their respective construction. Raw and finalized owners are two charges;
backend, projection and canonical Application ownership are charged separately
even when immutable leases share allocations. Release only after actual cold
payload destruction, preserving the existing final source cut.

Before `prepare_edit` constructs an edit or clones any metadata, check a
separate projection reservation for its retained PCM lease (full header/payload
charge), the input operation's fixed headers and metadata, and the temporary
new-record material. Use the actual retained String/vector capacities. Checked
fallible reservation must inspect granted capacities before filling buffers.
Do not retain a second input asset store: stage the one lease into the canonical
candidate's asset bank only during candidate preparation. The candidate quote
below is not permission to allocate the earlier operation/projection copies.

For the audio candidate bound, use the shared native material builder for
both counting and ordinary insertion. Its ordinary component is verified in the
[material report](reviews/phase-10b-audio-material.md). It builds only the bounded new records,
not a clone of the full base document. Its temporary strings/collections must
fit a checked projection reservation before copying them. Use the actual native
record types and serializers, with twelve distinct maximum-width u64 ordinals
for the counting pass; those temporary identities never enter the live allocator
or a published document. This follows the existing note bound's use of maximal
serialized IDs, rather than inventing a second persisted shape or guessing a
per-node byte constant. `InsertRecordedSampler` now has a dedicated executor using that one builder for
both counting and actual native material, replacing its private five-operation
expansion. Leave the general-purpose individual executors available for their
other callers. Actual insertion receives its identities from the ordinary
allocation batch, stages the same built records/lease into the normal candidate,
records all created/affected identities and uses the ordinary final validator.

A streaming counting writer sums the actual encoded new sample, map/zone,
instrument closure, neutral pattern/note and placement. Add at most one comma
for each of the five growing root collections, 22 bytes for replacing the
track's null instrument reference with a maximum-width quoted ID, and 20 bytes
for allocation high-water growth. The candidate growth is bounded by that sum;
canonical PCM bytes are separate from JSON growth. All names, optional metadata,
tags and scalar fields are counted by their actual native serializers.

Extend the note law conservatively to four candidate-base snapshot pins, twice this
encoded growth, four full finalized PCM payload/header charges and three receipt
reservations. Prove the coefficients against actual prepared-operation retention;
do not assume shared allocation credits. Bound twelve created identities and
thirteen affected entities, and check actual granted result capacities and
retained bytes after preparation as well. Any missing term, unbounded temporary
or inability to establish the bound blocks this method's implementation.

## Revised M1: serial runtime delivery and confirmed work

The generic serial entry points, confirmation notice and backend lifecycle
hooks below are implemented by the
[managed runtime seam](reviews/phase-10b-managed-runtime.md). Their concrete
native backend, byte quotes/ledger and renderer qualification remain required;
generic signatures and synthetic control tests do not qualify those parts. The readonly owner identity,
confirmed sequence and project-lifetime predicate are implemented as a
[separate readonly component](reviews/phase-10b-runtime-identity.md); they alone
authorize no source. The `CaptureRuntimeBackend<P>` extension implements the
trusted managed backend contract. Owner entry points now cover cold preparation, hot
rendering and cold collection; none requires a recording row and none exposes a
mutable backend or Application service.

1. Cold `RecordingOwner::prepare_runtime_activation` takes the coordinator's
   `ActivationRequest<P>` internally and hands that same owned program/token to
   the backend with the owner's actual `ApplicationRead`. The reference backend
   checks the program's private compiler seal against the actual owner/session/
   sequence/revision and retained canonical lifetime, including same-revision
   recompilations. Managed hosts reject the manual begin/finish-compilation
   forwarders; a previously managed P cannot be relabeled as new Work. Use the implemented readonly
   `ApplicationRead::same_project_lifetime(&ProjectSnapshot)` predicate; public
   revision equality alone is insufficient. A failed preparation returns
   the entire request plus diagnostics: the owner refuses its original token,
   and the backend cancels its native prepared credits cold without replacing
   the previous live program or losing capture custody. At most one activation
   remains in flight, matching the coordinator's existing installation slot.
2. `RecordingOwner::render_runtime` delegates only a borrowed host render block
   through a GAT input type. It neither reads/clones canonical snapshots nor
   collects programs, finalizes PCM, confirms the coordinator or drops retained
   owners. The existing native session code performs actual boundary adoption
   and fixed-size source observations. Allocation/free guards cover this hot
   path. Program/token/source-context ownership stays in preallocated backend
   slots through rendering and native retirement.
3. Cold `RecordingOwner::collect_runtime` asks the backend to collect the real
   native adoption/fade/retirement receipt. Only then may the backend return its
   original activation token as Applied, or return it with explicit refusal
   diagnostics. Pending is explicit and leaves that token/program in its current
   slot; it is neither an acknowledgement nor a new admission. The public
   collection reply separates activation outcome from end progress: a later end
   observation failure cannot erase an already Applied/Refused outcome. A manual
   pending token yields Pending end progress, not a failed activation poll. It must match its privately retained native publication and
   program before reporting Applied. Enqueue and compilation are not Applied.
4. Under the same exclusive owner borrow, Applied enters the coordinator's
   checked confirmation. The internal bound confirmation path returns
   a private-field `ConfirmedActivation` notice after validating that original
   token. The existing manual confirmation API remains available for generic
   hosts, but does not bind a backend source. The notice is delivered directly
   to the backend, never to an ArmInput or frontend-controlled runtime input.
5. The notice exposes readonly owner/session/sequence/revision getters.
   The backend binds that notice only to its already-rendered pending program
   and privately matched native receipt. This is a total fixed-state transition:
   expected owner/session/sequence/revision gives Qualified; mismatch records a
   retained diagnostic and leaves the actual installation Unqualified. It does
   not panic, discard the program or clear raw takes. The owner surfaces that
   qualification outcome separately from the coordinator's true audible state.
   A failed coordinator confirmation likewise leaves the physical installation
   retained and Unqualified. Subsequent mapped arms refuse while unqualified.
   A dropped return value from collection can be recovered through a named
   readonly `RecordingOwner::runtime_backend_status` call, which borrows the
   retained actual installation/qualification/diagnostic state. No second
   activation or source qualification is inferred from a dropped return value.
   A refusal after physical adoption must mark the backend Unqualified and
   clear the coordinator's old audible claim through an explicit diagnostic
   path: it must not pretend that a retired previous program still sounds.

Use the distinct checked `reject_adopted_activation(token, diagnostics)` path for
refusal after physical adoption: clear installing and audible Work, record the
failure, and require Plan impact. Clear wanted only when it is that failed Work;
preserve a newer full-Plan wanted/queued request. Supersede newer Controls-only
work so it cannot later clear the full-Plan requirement; a subsequent scheduling
resume requests a Plan. Every managed P in this reference host remains a full
Plan compilation, including Controls impact requests. A pre-adoption refusal continues to use
the existing refusal path and preserves the prior actual audible Work. Neither
path qualifies a backend source. Do not silently use the pre-adoption path when
old sound is no longer known to be live.

The implemented coordinator retains actual confirmed `Work` rather than revision
alone and derives audible revision and `audible_sequence()` from that value.
Its `RuntimeObservation` already carries an opaque runtime-owner identity with
a private constructor, derived from the coordinator's private strong owner
`Arc`. Extend that identity to the new `ConfirmedActivation` and retain it
through every source seal. Compare with `Arc::ptr_eq`; raw addresses and `Weak` identities are forbidden because they
permit ABA reuse. The notice's implemented public readonly matching predicate
compares that identity plus session/sequence/revision; it cannot mint a notice from labels. The backend
retains the identity from its actual preparation read and the notice from the
same owner's successful confirmation. It can reject a moved backend from a
foreign coordinator even when public instance/session/revision labels collide.
It never assumes (session, revision) uniquely names a compilation.

A manual caller can still consume `take_activation` and call the old
`confirm_activation`. It cannot update the owner-held backend or inject a notice
through its public input types. The resulting coordinator/backend sequence
mismatch refuses new mapped arms rather than relabeling old sound. Because a
manual confirmation may clear required compile impact, resume-scheduling need
not repair it. The manual `reject_adopted_activation` forwarder likewise clears
coordinator audible truth without rebinding the backend; the old notice no longer
matches and new arms refuse. Intended recovery for either bypass is an explicit
`request_runtime_plan` over the actual current canonical snapshot, followed by
managed compilation/adoption/collection, or complete native retirement and a
new runtime session. Plan requests change neither authoring nor project history;
no automatic reconfirmation is inferred. Old captures
retain their original source evidence across replacement. Runtime servicing
may interrupt takes only through the existing actual native transitions and
must retain every raw/context owner until explicit recording disposal.

## M1 lifecycle completion: one coordinator session per native family

Route the existing owner lifecycle methods through explicit backend readiness
and binding hooks on `CaptureBackend`, including calls made without a capture
row. Default hooks retain legacy external-host behavior; the mapped concrete
backend overrides them. Do not try to overload the existing inherent methods
with an overlapping `CaptureRuntimeBackend<P>` impl. Legacy external
note hosts retain their trusted-observer behavior; the selected mapped backend
must implement these checks. `CaptureBackend::managed_runtime` is immutable:
selected managed hosts return true, which closes manual compilation and enables
token-retention gates. Managed cold entry points refuse a backend that leaves
this role disabled. Legacy external note hosts keep false and can still observe
completed retirement after losing a manual token. A naked coordinator-only lifecycle call is not an
allowed mapped-host path.

- Add cold `request_runtime_end`, which requests actual native stop/retirement
  without yet clearing coordinator audible/installing state. An already-ended
  coordinator refuses this request before changing backend state. It enters Ending and refuses further
  managed compilation/activation admission until that session ends. After the
  backend accepts the end request, cold coordinator cancellation drops queued
  snapshots and untransferred prepared P, clears wanted and requires Plan. It
  preserves audible Work, installing tokens and any outstanding compiler claim.
  This releases coordinator-held program reservations before end readiness;
  otherwise that readiness would wait on memory that only end observation could
  release. Outstanding actual worker/program owners must still return cold.
  `collect_runtime` services native
  completion cold. Pending activation tokens must be returned through the
  ordinary Applied/refusal path before session end is observed; tokens or
  prepared-native credits may not be dropped by clearing `installing`.
- `observe_session_ended` first checks the backend's actual end readiness. Until
  its native family is quiescent, all native credits/program retirement are
  collected and no activation token is pending, it refuses without changing the
  coordinator. Once Ending completes, cold collection must invoke this checked
  observation under the same owner borrow after processing activation outcomes,
  before close readiness can pass. Any late bound
  confirmation that is rejected retains the actual program/state Unqualified,
  stores its diagnostic and releases/cancels only through native cold collection.
- `begin_session` keeps the existing `can_close` requirement: no unresolved
  recording row or source/result custody may remain. It also checks backend
  readiness: the old native family and live/pending/retiring runtime owners must
  be fully retired. Backend preflight is read-only. If coordinator counter/session
  admission fails, backend binding remains unchanged. After successful begin,
  bind the new actual owner/session observation by a total fixed-state hook.
  The backend starts BoundWithoutNativeFamily, with no mapped-arm authority.
- The first activation in that new coordinator session opens a fresh native
  session family, rather than reusing the previous family. That family is bound
  to exactly one owner identity and RuntimeSessionId. Running replacements may
  inherit it only within that same tuple. No native family spans coordinator
  session ordinals. A failed first compile/open leaves the new session without
  a qualified source, preserving its explicitly inspectable refusal.
- Supported `can_close` and `close` also require the backend's runtime release
  readiness: no activation token, live/pending/retiring program/native owner,
  program-storage reservation or unretired native family may remain, in addition
  to existing recording custody checks. After a native family was opened, the
  coordinator must also have observed its end; physical retirement alone does
  not permit close or rebinding a second family in the same session. Otherwise close returns Retained with
  both owners intact. Managed close uses the same compiler/prepared/installing/
  audible-claims predicate as managed construction, including a manual audible
  claim before any native family opened. It never hands out the bare service
  while such runtime claims remain. A legitimate close therefore returns an empty/fully retired backend,
  which may bind to a later service only without carrying an old native family.
  Reconstructing a closed pair preserves the coordinator's ended state; binding
  alone cannot start a new session or open a family.
- Managed owner construction rejects pre-existing compiler claims, prepared
  programs, installing tokens or audible claims on the supplied coordinator:
  those do not belong to this new host binding. It returns both owners unchanged;
  an existing external host must observe its actual completed retirement first.
  Construction otherwise binds an unbound or fully retired backend to its actual read,
  or reject and return both owners if the backend still carries an incompatible
  live binding supplied from outside the managed close path. This is a defensive
  constructor check, not permission for close to return such a backend. Moving
  a backend into another service cannot relabel its native family. Ended-session source rows may retain their original evidence for
  inspection/commit/disposal, but cannot be carried into a new runtime session.

This is serial entry-point ordering on one thread under exclusive owner borrows.
Production thread separation and actual worker transfer/return/join qualification
remain required separately; hot rendering performs no lifecycle collection.

## M1 runtime storage: an independent bounded ledger

Runtime programs/session memory live under a separate immutable runtime-storage
limit supplied explicitly by the concrete host's constructor: typed
`RuntimeStorageLimits`, runtime bytes and program-slot count, with at most three
slots. The [typed ledger component](reviews/phase-10b-runtime-storage.md) is
implemented under its complete gate and recorded fresh-reader waiver; native
compiler quotes and host integration remain required new implementation. The recording rows' once-read `base_bytes` includes the fixed
runtime ledger/slot headers only. Logical slots are one live, one pending and
one retiring. Pending includes compilation grants and compiled programs still
outside the backend in the coordinator. New compilation/preparation refuses
while the necessary slot or bytes are unavailable. Preflight the retiring slot
and required bytes before `take_activation`; temporary slot pressure must leave
the prepared request available rather than consuming its token as a permanent
activation refusal.

The selected host's program type is a private-field managed wrapper around the
real `NativeProgram` plus a non-cloneable `ProgramStorageReservation` from this
same runtime ledger. The serial owner's `compile_runtime` inspects the actual
queued snapshot/work without copying it, obtains the pending-slot/byte grant
before consuming the compiler ticket and before constructing program buffers,
then calls the backend's private compiler and finishes that same ticket within
one exclusive cold owner call. No compilation grant/ticket escapes this managed
path. The compiler transfers the grant into the successful managed program. A failed grant
must leave queued work untouched or finish that exact ticket with an explicit
ResourceLimit refusal, without any P construction. Choose the former: grant
preflight precedes `begin_compilation`; no queued work is consumed on refusal.
The actual compiler is invoked only through the managed wrapper's private
constructor with that reservation. Count native compiler limits alone are not a
retained-byte entitlement. Required new work includes a counting pass or
fallible bounded-reservation path that computes the grant from the queued
snapshot before constructing compiler buffers, including contexts, inputs,
dispositions, timing-site sets, placement-source preparation, plan lowering and
projected-note admission. These builders currently do not provide that complete
quote; a host that refuses all compilation is not a functional implementation.
Changes reaching canonical or engine builders use at least the core Rust gate
and the stronger feature gate when applicable.

The implemented crate-internal borrowed coordinator paths `queued_runtime_input`
and `prepared_runtime_input` have corresponding internal Application forwarding.
The first borrows the actual queued snapshot and work metadata before
`begin_compilation`; the current editing snapshot is not a substitute, because
editor-only edits can advance it without replacing queued work. The second
borrows the actual prepared managed P and its work metadata before
`take_activation`, so native preparation bytes can be quoted and reserved before
consuming its token. These reads neither clone owners nor mint tickets. A
separate cold cleanup discards stale prepared candidates before the owner obtains
its fresh preflight read and borrows a valid program. Preparation receives a
second fresh observation after taking the token.
Preflight, ledger reservation and consumption stay in one exclusive serial owner
call; end the readonly borrow before mutation and consume exactly the item that
was quoted. Failed reservation leaves it untouched. These coordinator scheduling APIs are subject to at least the core Rust gate;
the native byte-quote consumer remains required new implementation.

The reservation follows its program through compiler output, `finish_compilation`,
coordinator prepared storage, activation request, backend pending/live/retiring
slots and cold destruction. It is not released when ownership moves. That names
the entitlement for the whole compile-to-admission stretch; there is no assumed
previous compilation-stage byte ledger. The reference host's P cannot be
constructed as an unmanaged raw `NativeProgram` through the old generic compiler
API. A program held through a Superseded result or manually taken activation
request retains its slot/bytes until consumed or destroyed cold; lifecycle
release readiness sees those reservations too. The serial managed path does not
expose compiler tickets/results. Any later actual worker handoff must retain its
own grants and qualify return/join before release.

Count the program's actual retained canonical snapshot/assets, compiled/projected
notes and other owned program buffers. Check its requested and granted storage
before filling. Before native preparation, reserve additional bytes for native
plan/control/audio owners, replacement/fade/retirement buffers and temporary
preparation storage. These grants share the same total runtime byte limit.
Conservatively count each owned view; do not assume shared-allocation credits.
The native preparation quote must be checked before constructing those buffers.
The wrapper/reservations must cover actual capacities and source pins; a source
buffer/layout that cannot be bounded refuses rather than using a guessed
per-program constant. Release credit only after the corresponding actual cold
payload/header destruction. Refusal returns the original managed request and
leaves old sound and capture custody intact.

This ledger never absorbs the recording source allocation implicitly. A take's
raw source/slab/descriptors/map and separately pinned original program snapshot
remain under their recording entitlements even when attached to a native audio
owner. The runtime shell/container has its own charge. Cold retirement must move
out or otherwise preserve every retained take before a runtime owner can die.
Do not free a capture to satisfy a program limit. Tests must exercise slot and
byte exhaustion while both active and completed captures remain retained, as
well as growth of later programs after recording rows were admitted.

## Revised M2: concrete host evidence and the trusted adapter boundary

Define a trusted `RecordedPcmEvidence` trait in the canonical crate whose methods
borrow its original source snapshot, confirmed program identity, canonical PCM
lease and original nominal-frame/tick/residual mapping. It exposes no setters.
The sealed audio context and its owned projection are generic over E, the
selected backend's fixed concrete evidence type. `OwnedAudioProjection<E>` owns
E alone; its getters delegate to E. It has no constructor combining free PCM or
mapping values with a reusable evidence tag, no mutable evidence access and no
`into_evidence` escape. A combined sealed note/audio context and projection enum
uses the same E and one existing registry; row kind is immutable across retries.

The first reference creator is a new actual compiler/activation conformance
host module, planned at `synth_project_v2/tests/support/owned_patch_pcm.rs` next
to the existing `owned_patch.rs`, using the existing real
`NativeProgram` compiler and owning session. Its concrete `VerifiedPcmEvidence`
type has private fields, a private constructor, and no Default, Deserialize,
Clone or mutator. The reference backend fixes E to exactly that type. It mints E
only after native Complete-chain/projection validation, exact canonical PCM
finalization, and the private original program/session/source seal checks. E
retains that immutable canonical lease, original source snapshot, confirmation
identity and mapping; it does not accept a caller's replacement PCM or map.
Backend `project` selects the registered take and creates its evidence privately.
`ArmInput` owns original software-source content and authored capture/destination
intent. Cold preparation creates the engine-owned finite source specified by the
producer frame; no input accepts caller-stamped spans, descriptors, finalized
takes, evidence, projected results, program/session labels or tempo maps. The
render GAT input only borrows an output block and emits that already-owned
source through actual fresh native quanta. The caller chooses source content;
its provenance and musical mapping cannot be forged through this surface.
Replies only borrow projections. The final source reservation still independently
checks that actual native take, quality and publication fence before commit.

The unforgeability claim is for the selected real host's safe Rust input surface,
not arbitrary replacement backend implementations. `CaptureBackend` is already
an explicitly trusted in-process contract, not a supported plugin protocol.
Another host can implement the evidence trait for its own type, but cannot
implement it differently for the reference host's foreign concrete type,
construct its private fields or inject that other type into the owner-held
reference backend. Moving an existing genuine evidence object cannot replace
its stored PCM/mapping, and no frontend obtains an owned evidence object from
the reference backend. Deliberately dishonest backend implementations do not
become qualified by satisfying generic Rust signatures; each concrete source
adapter needs its own actual renderer/custody qualification. The independent
reread must judge whether this stated boundary satisfies the original caller
PCM/map/label falsifier without weakening it.

This development host uses existing dev dependencies; no normal Sound Core edge
is added to the canonical crate. The full production service integration remains
required, using a concrete reviewed host placement/dependency proposal and any
specifically required shipping-edge approval. Test-host qualification alone is
not completion of 10B or 10E, and no test-only substitute for that integration
is accepted by this method.

## Other implementation prerequisites and qualification witnesses

M3's ordinary lease-backed primitive and the generic audio context's pre-edit
projection/material reservation now exist. M4's dedicated executor/shared native
material builder, native record counting and the four-base-pin/twice-growth/
four-PCM/three-receipt preparation law are implemented, including exact metadata
capacity checks. Their consumer witnesses are synthetic and do not qualify a
native source. The sealed mixed-kind context now uses one owner and is exercised
with a synthetic backend. M5's actual fixed native combined backend and source
qualification remain required. The readonly identity,
generic managed-runtime delivery and canonical cold storage ledger components
exist; the concrete native runtime, its ledger integration and M2 evidence do not.

Add falsifiers for two confirmed compiles of the same revision with different
sequences; a manual confirmation bypass; foreign coordinators with matching
public labels; failed preparation/confirmation and lost collection replies;
first activation without a capture row; actual running replacement with retained
old source snapshots; and attempts to feed caller PCM/map or another evidence
implementation into the fixed reference host. Hot rendering must stay separate
from all cold proof minting, collection and snapshot destruction. These join,
rather than replace, the storage, retry and source-fence witnesses below.

## Falsifiers and stopping rule

The method fails if an implementer can exhibit any of these through the selected
qualified host's safe Rust input/read surface. Arbitrarily dishonest replacement
backend implementations are outside the existing trusted-adapter contract and
are not certified by generic signatures. This is the same reference-host
boundary as the original proposal, not a universal claim about all implementations:

- A foreign/unacknowledged runtime or edited tempo relabels the original source,
  or a mixed note/audio row changes kind or accepts the other kind's projection.
- Long escaped final metadata, spare capacities, scalar/ID width or repeated
  finalized leases exceed a charged reservation or the counted candidate bound.
- A grant one byte below its calculated pre-admission requirement enters
  ordinary candidate construction, evicts retained
  data, consumes project IDs or loses a completed canonical copy on refusal.
- A late source fault changes quality after preparation yet publishes assets/IDs.
- Lost commit/successor acknowledgement repeats an effect, or current observation
  failure hides the immutable historical result or prevents its acknowledgement.
- Retry changes original timing/settings or infers a new destination without its
  explicit draft. Two later render rates change the canonical source identity.
- A coordinator-only session end/begin relabels a still-live native family,
  strands an activation token, or admits a new family before the old one retires.
- Runtime program growth escapes its independent three-slot/byte limit, returns
  credit before destruction, or evicts recording custody to meet that limit.
- Allocation, fallible work or notification occurs between successful source
  reservation and storage of the historical operation result.

Independent consultation must inspect the construction/measurement asymmetry
and the actual authority cut before audio implementation relies on this method.
A false claim or missing resource/authority contract blocks acceptance; optional
implementation detail does not. The final code still needs its risk-selected
gate and independent uncommitted review. The
[10B completion frame](phase-10b-completion-frame.md) and every 10C–10E obligation
remain required.

## Independent construction consultation

The [initial read](reviews/phase-10b-audio-authority-design-review.txt) found
lifecycle bypasses, omitted program storage and an overbroad evidence claim.
The [first focused read](reviews/phase-10b-audio-authority-design-rereview.txt)
left close/rebinding and pre-compilation entitlement unresolved. The
[final focused read](reviews/phase-10b-audio-authority-design-final-rereview.txt)
found no remaining hole that blocks dependent implementation. Its narrower
end-observation, compiler-quote, full-Plan and slot-preflight findings are now
explicit requirements above. These were author repairs after reading and
reporting the findings. The reviewer authored no implementation and delegated
nothing. A further
[focused repair read](reviews/phase-10b-audio-authority-repairs-review.txt)
identified the missing preflight borrow paths and stale status wording. The
paths and corrected component/remaining-work status are now explicit. M3–M5
and every implementation falsifier remain mandatory; consultation
does not qualify the future reference backend or production integration.

## Runtime ledger construction and falsifiers

Implement the shared cold ledger in the canonical recording module without an
engine dependency. The limits are immutable typed bytes and a one-to-three
program bound. There is at most one Pending, Live and Retiring role. Private
slot generations identify reservation lifetimes; roles and array positions are
not source or project identities. Reserving a program requires Pending to be
free. Promotion atomically moves Pending to Live and the previous Live to
Retiring; an occupied Retiring role refuses before any transition.

A non-cloneable typed program reservation includes the actual inline retained
wrapper header and a caller's independently established heap quote. Its retained
wrapper declares the payload before the reservation, exposes no owned-payload
extraction or mutable payload access, and returns credit after payload
destruction. The qualified private host keeps that wrapper inline: wrapping it
in a separate allocation requires charging and retaining that allocation too.
This ledger counts owned Rust headers and payload/capacity, not allocator
bookkeeping or physical process residency.

Supplementary native-memory reservations use the same slot generation and total
byte limit, and include their own reservation header. A slot stays occupied
until its program and every supplementary owner have been destroyed cold.
Dropping only the program cannot free a role still held by native memory.
These cold reservations may cross worker ownership boundaries but may not lock,
mutate or be destroyed on the real-time path. A poisoned or inconsistent ledger
refuses new admission and reports its health; it must not reset to empty.

Falsifiers are: admitting a second Pending owner; retaining two Live or Retiring
roles; partial promotion on refusal; returning bytes before payload destruction;
freeing a slot while supplementary native ownership remains; accepting a quote
one byte above the aggregate limit; losing existing credit on failed growth;
reusing a live generation; or allowing poisoned-state admission. The constructor
and inline-wrapper header arithmetic must be checked, including overflow.

A ledger passing these witnesses does not qualify a NativeProgram heap quote,
compiler allocation, native preparation, rendering or source evidence. The
actual compiler/counting path, native host and all existing M1–M5 obligations
remain required. A false claim or unfillable custody/resource contract blocks
acceptance; optional implementation detail does not.

## Compiler binding-table construction and falsifiers

The next bounded compiler component replaces retained authored/derived identity
maps and the simple-kind, active-node and modulation-matrix scratch trees with
sorted fixed-capacity tables of Copy entries. It changes no canonical persisted
collection. Compute the retained binding-table backing layout from the actual
selected instrument and master graph before allocation; include inactive
selected nodes in its authored upper bound. Use the same static performance-stage
sequence for the derived count and actual emission under both output policies.
Binding validation must allocate nothing; do not retain a temporary placement
vector just to repeat immutable lookups later.

Use checked Layout::array arithmetic and fallible exact reservation. Refuse an
unexpected granted capacity before filling, rather than retaining unquoted
storage. Insertion/replacement after preparation must allocate nothing and must
refuse a new key beyond the fixed entry limit. Sorted storage preserves stable
key lookup and iteration independently of source order. Inline table headers
belong in the eventual containing-program header quote, separately from this
backing-storage quote.

Falsifiers are: any allocation during successful binding quotation; a retained
backing capacity larger than the quote; growth during insertion or replacement;
accepting a new key beyond capacity; losing key order or changing key identity;
a different derived count from actual emission; or changing the rendered graph,
effects, modulation or source binding under either output policy. Actual compiler
and renderer conformance tests must still pass. An invalid binding or source
capacity must refuse without allocating a temporary binding collection.

This component cannot establish the full NativeProgram quote. Its simple-kind,
active/audible-node and modulation-matrix scratch tables are bounded but excluded
from the retained binding quote. Those tables, sorted node/route vectors, retained
dispositions and dormant-effect vectors, source timing-site and effect-order
scratch trees, IR construction, scripts/assets, source contexts, projection/exact-note
storage, native plans and preparation owners still require counting and capacity
coverage. This list is not exhaustive. It supplies neither a runtime storage
grant nor PCM provenance. All M1–M5 and phase completion requirements remain open.
A false accounting or behavioral claim blocks acceptance; optional detail does not.

## Shared context retention construction and falsifiers

The sealed RecordingContext supplies explicit arm, prospective first-draft and
actual draft retention quotes. Each includes independent canonical snapshot pins
and all owned metadata backing capacities; inline context/draft headers already
belong to the fixed registry row. There is no default zero-metadata method for a
new context to accidentally inherit. Quotes and intent validation must not
allocate metadata. Existing note contexts explicitly quote
their snapshots and have no additional metadata. The audio context must
use its actual native metadata capacities and separately account for the actual
installed-program source snapshot held by its trusted backend.

Before backend arm preparation, check arm plus prospective first-draft retention.
Before retaining the first supplied draft, check arm plus that actual draft.
Before replacing an acknowledged None attempt, check arm plus old and new drafts,
including transient overlap. Checked arithmetic must refuse overflow. Failure
must preserve the existing capture, attempt, acknowledgement and fixed input.
Admitted first drafts move into custody; the owner does not clone them. Context
Draft therefore needs equality, not Clone. Equal replays keep the original
fixed owner rather than replacing it with the supplied replay value.

Registry construction charges the private owner Arc header, checks the actual
granted fixed-slot capacity before filling, and preserves both supplied owners
on failure. Falsifiers are an admitted unquoted metadata capacity; backend arm
preparation before arm-cost refusal; cloning an admitted draft; installing a
successor above arm/old/new retention; losing the original result or metadata on
refusal; wrapping a checked retention sum; or a successful registry whose measured
allocation payload exceeds its fixed allocation charge. A synthetic non-Clone
metadata context may witness these shared laws but grants no native source or
audio projection authority.

The audio context, pre-edit projection/material reservation and four-pin
candidate/receipt law are now implemented as generic canonical consumers.
Native compiler/runtime quotas, the private native source and native mixed-
source registry qualification remain required. The shared retention component and generic consumers do not
accept M1–M5 or a phase exit.
A false accounting/custody claim blocks acceptance; optional detail does not.

## Audio material construction falsifiers

The ordinary insertion and counting pass must build the same actual native
sample, one-zone map, instrument closure, neutral pattern/note and placement.
Counting uses twelve distinct maximum-width IDs without touching a live
allocator or cloning a base document. Before temporary metadata copying, quote
retained input String/tag-vector capacities and the counting copy's exact string
lengths/tag count, including all optional patch metadata and all four Author fields. Include one full immutable PCM header/payload
charge and native one-element vectors plus their headers and output-port string.
A budget one byte short must refuse before any temporary material allocation.
Check granted vector/string capacities before filling. Semantic-key serialization
must borrow the same text without hidden string cloning. Ordinary insertion
moves input metadata, does not charge a counting copy, and charges PCM once.
The counting-only heap quote excludes retained inputs and stack headers; compare
actual counted allocations against that separate quote. Zero/one-zone map
validation must avoid a hidden scratch tree without weakening duplicate-ID checks.

Falsifiers are a real encoded candidate growth above its bound; changing any
explicit native setting; counting that consumes committed IDs; a quoted temporary
copy allocating beyond its admitted payload/header bound; an uncharged metadata
capacity; copying PCM on lease retry/staging; changing retained bank bytes on an
asset collision; or dropping the sole-operation/ordinary final-validator rule.
Tests must cover escaped/non-ASCII nested metadata, decimal-ID growth and the
last twelve available ordinals, one-byte-short refusal, lease lifetime through
publication, all twelve created and thirteen affected entities, and failure
without canonical publication. A lease is no source or accounting capability.

The generic audio context now composes this builder with row/result admission
and the four-pin/twice-growth candidate law. The private recorded-source seal,
native compiler/runtime quotas, actual mixed-source host qualification and audio
replace remain required. A false accounting
claim or unfillable contract blocks acceptance; optional detail does not.

## Mapped audio context construction and falsifiers

Implement AudioArmContext<E> and its ImportRecordedAudio attempt as the sealed
canonical intent policy. The latter is the recording transaction draft consumed
by RecordingOwner; it is not a second ordinary ProjectOperation variant. Its
prepared edit uses the existing sole InsertRecordedSampler primitive. Both
context and projection fix the same trusted RecordedPcmEvidence type E. The
owned projection contains only E, exposes borrowed delegated getters and cannot
extract or mutate E or combine replacement PCM/mapping with a reusable tag.
The actual private native creator and backend qualification remain M1/M2 work.

Evidence borrows the original canonical source snapshot, actual checked
ConfirmedActivation, verified PCM lease, source selection and original mapping.
Mapping contains typed original nominal start/end frames, unsnapped onset/end
song ticks and independent signed native residuals. A positive nominal window
must match the full canonical PCM frame count. Projected ticks may collapse,
including at the closed selection endpoint; positive trigger duration stays an
explicit authored value. This closed endpoint check is for the whole PCM window,
not the half-open note-onset selection. Quantize the chosen onset once with the
same nearest-grid/ties-down rule as notes. Refuse a snapped audio onset outside
that closed selection. Then apply destination_origin + snapped_onset -
source_selection_start with checked arithmetic, preserving explicit destination
and trigger duration. Never snap the end, crop/resample PCM or hide residuals.

The first attempt must match actual arm base, selection, quantization, complete
material, unbound track and explicit origin. An acknowledged None successor may
change base, track and origin; all source/material settings remain fixed. The
original source snapshot must share the actual open lifetime and transport of
the arm base, and its revision must equal the evidence's confirmation revision.
A newer attempt transport needs the existing original-tempo acknowledgement.
Native owner/session/sequence adoption checks remain the actual host's duty;
matching public values or this generic trait never independently qualifies it.

Before building a replacement projection for a same-payload retry, drop any
previous projection left by failed ordinary admission. There is no prepared
result or historical result on this path. Retain the fixed draft and source
take, rebuild from the current source observation, and never overlap two
projection owners under the single projection reservation. Refusing the new
projection leaves no old projection to report. Falsify this rule by measuring
live evidence owners across repeated admission failures and a successful retry.

Before copying edit metadata, reserve the projection's full declared evidence
charge plus input operation/material peak. Require its evidence charge to cover
at least its inline header, an independently pinned source snapshot and full PCM
lease header/payload. The private E must additionally quote every other owned
field/capacity, including retained confirmation/mapping storage. Its backend must
reserve that before building E; the generic check is a minimum, not heap
inspection. Use fallible exact metadata copies and the shared native builder's
counting pass. Pass the retained projection to the context's preparation check,
so counting cannot forget the evidence still live alongside its edit/temporary.

Before ordinary preparation, check four candidate-base pins, twice native
encoded growth, four full finalized PCM header/payload charges and three receipt
bounds. Bound twelve created IDs and thirteen affected entities conservatively
by twice their retained vector capacity plus fixed result/diagnostic headers.
The existing post-build retained_bytes/receipt_bytes checks remain mandatory.
These logical candidate bounds do not certify arbitrary allocator overhead/RSS.

Falsifiers are a foreign/relabelled source accepted by the context; a missing
original-tempo acknowledgement; metadata copying before its projection budget;
counting above projection capacity while E is retained; positive PCM lost because
its musical endpoints collapse; a negative/overflowing destination; a source or
material setting changed by a successor; repeated PCM finalization/copying; an
actual prepared candidate/receipt above its preconstruction bound; or bypassing
the shared final source loan and exactly-once result protocol. Replace and
incomplete recovery still require implementation; explicit initial refusal is
not their acceptance. A false authority/accounting claim blocks acceptance;
optional implementation detail does not.

## Mixed-kind canonical registry construction and falsifiers

Use one sealed RecordingIntent<E> with closed note/audio variants, one matching
RecordingDraft and one RecordingProjection<E>. Each backend fixes that E and
uses the existing RecordingOwner, ApplicationService, slot pool, aggregate byte
account, attempt/result identities, history and final source loan. Row kind is
fixed by its arm intent. Reject mismatched draft or projection kinds before
material conversion; do not retarget a row or switch application owners.

Keep the existing note context/draft/projection headers inline. Box the larger
audio context/draft and the audio projection. The fixed slot quote already owns
the enum and Box pointer headers. Add the actual boxed AudioArmContext payload
header to arm retention and the boxed ImportRecordedAudio payload header to
prospective/actual draft retention. Existing exhaustive metadata/snapshot quotes
still apply, including arm/old/new successor overlap. The caller owns already
constructed inputs; first-draft construction must check its complete prospective
quote before copying metadata or boxing that draft.

Audio evidence already declares E's inline header plus its complete retained
source material. Before boxing, include any positive difference between the
actual OwnedAudioProjection<E> payload header and E's header. Deduct that same
checked overhead from the audio projection grant before evidence construction
and delegate preparation/counting with that adjusted grant. No pointer header
or equal/shared source lease supplies a credit. The note path keeps its existing
inline projection budget. These calculations use actual type layouts, not
platform byte constants. Helpers and generic Rust conformance do not qualify an
arbitrary source backend's allocation or provenance.

Falsifiers are separate owner/application/history state per kind; an admitted
third capture above the shared row limit; a second kind above aggregate bytes;
mutation/eviction of an existing row on refusal; an audio Box payload omitted
from arm/first/old/new retention; copying metadata before the complete first-
draft quote; mismatched kinds reaching material conversion; successful replay
creating another canonical revision; or a stale audio attempt overwriting an
intervening note edit. A synthetic backend must retain both kinds at once,
exercise a note publication followed by stale audio refusal and an explicitly
acknowledged fresh-base audio successor, and preserve one common history and
all original source owners. Actual mixed native sources, private E creation,
compiler/runtime grants, replace/recovery and the complete phase exits remain
required separately. A false custody/accounting claim blocks acceptance;
optional implementation detail does not.

## Compiler timing-site storage construction and falsifiers

Replace only the development compiler's global and per-placement native timing-
site scratch sets with the existing bounded sorted identity storage. Preserve
the original tuple identity (note, note graph, native timing node), deduplication
and sorted disposition order. This is compiler metadata, not persistent identity
or evidence that a node emitted an event.

Before allocating either set, quote an upper entry count from the actual queued
snapshot, requests and existing NativeLimits without preparing source bodies
or running graph analysis, scripts, generators or random draws. For each
requested pattern, visit authored notes up to NativeLimits.source.sources and
each referenced graph's nodes up to NativeLimits.source.graph.nodes, rather
than the unrelated DSP NativeLimits.graph_nodes capacity. Count
Delay/Ratchet nodes in that bounded walk, including inactive nodes and notes
whose seeded input may be unused. This limits the quote even for oversized
unused metadata. A successful source preparation retains every authored raw
note and checks its complete raw/expanded count against the source capacity
before allocating source buffers. Every graph analysis checks the complete node
count against the graph capacity before yielding its stream spine. Oversized
active input therefore retains its existing refusal; the quote never truncates
source preparation or emission. A seeded-input-free pattern emits no timing
sites even if unused note graphs exceed the graph cap. The actual seeded-source
list is a subset of authored notes, and the actual spine is a subset of that
graph's nodes. Share the same timing-node predicate between counting and
emission. Sum per-request counts for the global set and take the maximum for
one local set; repeated placements may conservatively count the same tuple more than once. One global and one local
backing coexist. Use checked type Layout arithmetic for their combined backing
quote; headers and every other compiler owner/temporary need separate coverage.

Prepare each fixed set to its quoted entry bound, check granted capacity before
filling and refuse a new key beyond that bound without growth. Duplicate sites
remain idempotent. Actual analyses and emission retain the existing selected
stream-spine semantics; the upper-bound walk must not publish inactive timing
sites or remove source context. Both output policies and existing real compiler/
renderer conformance must remain valid.

Falsifiers are any allocation during successful timing-set quotation; an actual
set backing exceeding its quoted capacity; insertion/replacement growth; a
changed tuple, ordering or duplicate disposition; missing active timing sites;
new inactive-site output; a seeded-input-free pattern gaining site output; or
an arithmetic/layout overflow accepted. Test repeated requests/shared graphs,
inactive nodes, unused seeds, oversized active/unused metadata, exact source/
graph caps, reordered source declarations and real compiler output.

This component quotes only the two set backings. Source/graph analysis,
contexts, input bodies, dispositions, IR/plan/script/asset and projected-note
storage plus the complete compiler/native preparation peaks remain required.
No runtime credit, private source authority or phase exit follows from this
quote. A false storage/behavior claim blocks acceptance; optional detail does not.

## Note Grid topology-analysis storage construction and falsifiers

The full native compiler grant still lacks source/analysis coverage. Replace the
canonical topology analyzer's growing trees, nested adjacency vectors and tiny
per-node read vectors with bounded storage for the whole graph analysis. This
component must cover all heap backings created by analyze_note_graph and the
pattern analysis wrapper; it does not yet cover source expansion, VM preparation,
canonical snapshot/assets, lowering, projected notes or native preparation.

A readonly quote first applies the existing whole-graph node/edge limits. It
borrows the actual graph and counts legacy/native external-read inventories and
virtual FinalStream dependency edges from the legacy inventory without graph
execution, source expansion,
VM compilation or allocation. Counting and inserting virtual edges must use
the same legacy-read/output predicate. Read inventories become static slices preserving
their existing order and contents. Introduce a dedicated computed byte newtype
for this domain rather than importing a recording-runtime entitlement. Layout
arithmetic must fail on overflow. Public quotation is not a runtime grant.

Use twelve separately reserved backings: borrowed nodes sorted by stable ID;
one per-node state array; input-writer keys ordered by target/input/original
edge ordinal; outgoing dependency links including virtual FinalStream edges;
drawn predecessor links excluding those virtual edges; a minimum-ready heap;
a pending active-node stack; and the five retained result vectors (processing
order, stream spine, active nodes, legacy reads and native reads). Each of the
first, second, sixth, seventh and first three result buffers needs at most the
actual node count; writer keys and drawn predecessors need the actual edge
count. Outgoing links need drawn edges plus the counted virtual edges. Legacy
and native read buffers need their respective whole-graph inventory counts plus
at most one seeded-head read. Empty buffers require no allocation. Quote the
sum of all twelve backings as a conservative simultaneous construction peak,
and the five output backings separately as retained storage. Inline headers,
allocator internals/RSS and caller-created clones need separate accounting.
The pattern wrapper adds its actual authored-note count times SeededNoteSource
layout to both bounds, conservatively even when its seeds will be unused.

Reserve fallibly, check requested/granted capacities before filling and check
capacity before each insertion. Add explicit StorageLayout, StorageAllocation
and StorageCapacity analysis errors without changing existing structural errors.
Resource refusal may precede structural diagnostics when reservation fails;
old structural diagnostic precedence is required when reservations succeed.
Exercise wrong-grant rejection with a deliberately over-reserved empty backing,
since ordinary global allocations report the requested capacity. Inject a
reservation error through the actual reservation helper and map it to the
explicit allocation diagnostic without filling. Every vector reservation and
the heap reservation must use the same real grant-capacity check; an injected
oversized vector goes through its production reservation path.
Refuse allocation/layout/grant failure explicitly;
never truncate or grow a filled backing. No new persisted meaning, dependency
edge or unsafe code is needed. The graph comes from a validated ProjectDocument,
which already enforces unique node/edge identities and graph-owned references
for every endpoint/output; temporary analysis indices
must stay distinct from those IDs. No node/config/port/script payload is cloned.
Static read slices and unstable in-place sorting must allocate nothing.

Preserve the old deterministic Kahn order by selecting the smallest stable node
ID among currently ready nodes. Count every drawn edge in indegrees, including
parallel edges to different legal inputs; decrement once per link. Include
legacy FinalStream terminal-to-reader links in cycle detection even when their
reader is inactive. Preserve original edge traversal and diagnostic precedence:
source/target interface checks, stream fan-out, then duplicate target/input.
Public document canonicalization sorts edges by EdgeId, so original edge
ordinal means that canonical ID order. Diagnostic adversaries must vary the
edge IDs; merely reversing declarations tests canonicalization invariance.
Pre-sort writer keys without validating edges early, and use the first original
ordinal for each key to detect a second writer at its original validation point.
Only drawn predecessors define the active closure. Mark a node when queued so
its pending stack never needs more than one entry per node. Emit active nodes
in processing order and native reads in that order; legacy reads stay in stable
node-ID order. Stream spine and seeded-input behavior remain unchanged. Flat
adjacency ranges and a ready heap avoid replacing the existing graph algorithm
with repeated full-graph scans. No timing/performance result is claimed.

Falsifiers are an allocation during quotation; an unlisted construction backing
or payload copy; a capacity/grant above its layout quote accepted for filling;
insertion growth; an active stack larger than the node bound; loss of parallel
edge multiplicity; a changed diagnostic, processing/spine/read order or active
closure; a missing inactive-reader FinalStream cycle; or a pattern wrapper whose
peak/retention exceeds its graph-plus-authored-seeds quote. Test exact measured
construction totals/retention with source and node outputs, unused seeds,
parallel inputs/shared ancestors, disconnected nodes, both FinalStream-cycle
and ordinary cycle refusals, successful inactive FinalStream readers with a
node output, Source output with those readers but no virtual edge, edge-ID-order
diagnostic adversaries, declaration
reordering, cap refusal before allocation and checked layout overflow. Compare
complete results and selected errors with a test-only copy of the original
analyzer over deterministic graph families. Freeze that oracle's original read
inventory implementations too, so static-slice conversion cannot alter both
subject and oracle unnoticed. Exact graph allocation totals/retention must
match their quote; pattern measurements may be below their conservative
unused-seed quote. Existing real compiler/source/audio
conformance remains required. A false bound, behavior change or contract hole
blocks acceptance; optional implementation detail does not.

## Authored source-body storage construction and falsifiers

The full compiler grant still lacks source-body and execution coverage. Cover
all heap backings created by prepare_note_sources/prepare_selected_sources:
raw records, selected ornament expansion, stable tie ordering and the original
logical occurrence paths retained in those records. This does not cover the
caller's selection set, graph/control caches, generators/VM execution, later
transforms, snapshot/assets, lowering, projected notes or native preparation.

Count from the actual placed pattern and selected seed set without allocation,
occurrence construction or ornament execution. Keep the existing check order:
selected notes' effective hit counts (zero/one mean one), the 64-hit preparation
ceiling, checked expanded sum, then raw-plus-expanded source capacity. Unselected
notes still retain raw records, and their unused ornament metadata is not
validated or expanded. Count one path step for each selected non-main ornament
hit; raw notes, plain expansion and the main ornament hit have empty paths.
Validate all Layout products/sums only after those existing source checks.
Expose computed source-body peak/retained bytes and actual retained capacities;
these are heap-payload bounds, not a runtime grant or RSS certificate.

A validated ProjectDocument already sorts pattern.notes by stable ID and checks
note_order as a full permutation. Borrow that pool with binary search rather
than building a tree lookup. Preserve raw authored note_order. Reserve raw and
final expanded record arrays exactly before filling. Build selected expansion
in a third bounded array of (insertion ordinal, NoteSourceRecord), sort it
unstably by (signed onset, insertion ordinal), then drain/move records into the
already reserved final array. This preserves the old stable onset order,
including ties across notes and ornament hits, without a hidden stable-sort
allocation. The ordinal is temporary ordering data, never logical identity.
Use one stack-resident onset array bounded by the existing 64-hit policy;
retain the exact rational rounding, monotonic endpoints and all source timing,
velocity, grace, pending-intent and overflow/refusal behavior.

The source records' glide/expression payloads are finite inline authored values.
Their only nested heap owner here is LogicalNoteOccurrence.path. Make emission
append fallibly reserve exactly its resulting path length before copying fields
or steps, checking granted capacity and every insertion. Preserve main-ornament
normalization and every namespace/owner/node/kind/ordinal/stage/path check.
Revalidate an existing occurrence against borrowed prefix slices rather than
cloning/rebuilding a prefix path: the emission validator must use that explicit
prefix for every path-dependent decision, while all other source coordinates
remain unchanged. Validation then allocates nothing for arbitrary incoming
paths. General successful append owns one exact output path; other callers'
Clone allocations remain separate. Add explicit occurrence/source storage
layout, allocation and grant/capacity errors. Resource refusal may precede
arithmetic during source construction; structural/source-capacity checks keep
their old precedence when reservation succeeds. No persisted occurrence meaning,
shipping edge or unsafe code changes are needed.

The complete source-body peak is raw array plus final expanded array plus the
ranked builder array plus one EmissionStep allocation per selected non-main hit.
All three arrays coexist before the builder is dropped; moving paths during
drain creates no second path allocation. Retained storage excludes the builder
and includes both output arrays and all actual nested path capacities. Inline
headers, the fixed stack array and caller-created clones are separately owned.
Count/check every allocation before filling, never truncate or grow a backing,
and release failed construction completely without mutating the input.

Falsifiers are quotation/occurrence-validation allocation; an unlisted nested
owner; a requested/granted capacity above the quoted count accepted for filling;
insertion growth; a changed raw/expanded record, stable tie order or occurrence;
new validation of unused ornament metadata; a grace path with more than one
allocated step or a main hit with a new step; or construction/retention above
its quote. Freeze the original source preparation, onset arithmetic and
occurrence validation/append as test-only oracles. Compare full records and
errors across all spacing/dynamics/placement modes, hit counts 0/1/2/64/65,
zero spacing, MIDI edges, missing/pending duration and nonempty glide/expression,
hidden notes, selected/unused seeds, source passes and tied onsets. Verify
borrowed-prefix equivalence for valid, stale and noncanonical occurrence paths,
including main ornaments, note-before-pattern staging and removed/changed nodes.
Measure exact successful source totals/peak/retention, complete error cleanup,
cap/ceiling refusal before allocation, overflow and injected reserve/grant
failures through the real helpers. Existing real compiler/render conformance
remains required. A false bound, behavior change or contract hole blocks
acceptance; optional implementation detail does not.

## Note preparation cache/program metadata construction and falsifiers

Replace all seed-selection, graph-seed-decision, control-graph/cache and transform-
program/cache heap backings with fixed fallible arrays. Include copied program
controls, program stage arrays and the raw-onset control view. This component
does not cover source bodies or graph-analysis scratch (separately quoted),
Script/VM caches, source partitioning, transformed material, diagnostics, clocks,
assets, lowering, projected notes or native preparation. It grants no runtime
credit or phase exit.

Before constructing these backings, compute a readonly allocation-free upper
quote from the actual placement, raw-note count and existing source/graph limits.
Keep the existing raw-host guard. Let N be the actual raw-note count and H=N+1.
A selection set needs N NoteId entries; graph seed decisions need N (GraphId,
bool) entries; outer control and program caches each need H entries of their
actual key/value types, including their nested Vec headers; and the raw-onset
view needs N LocalNoteTick entries. For each pattern/note graph reference,
count min(actual graph nodes, the source graph node cap), including unused or
repeated references. Each such count bounds one control-table backing, one
copied program-control backing and one program-stage backing. Use actual type
Layouts and checked sums. No topology analysis, source body, VM or random work
may run during this quote. Missing graph references cannot enter a validated
root. Clipping this walk must not clip actual analysis/preparation: needed
over-cap graphs retain their old refusal, while unused over-cap graphs remain
unused. Repeated references may conservatively overcount deduplicated caches.

Use sorted fixed maps with private capacities and checked insertion/replacement.
Keys remain typed IDs. Preserve idempotent selection, sorted GraphId key
iteration, first-encounter preparation order (pattern graph then canonical note
pool order), error precedence when reservations succeed and all original control
qualification. New resource refusals are explicit. The selected-note set owns a
fixed sorted NoteId vector; source preparation borrows it through one closed
crate-internal type, replacing the BTreeSet seam without a compatibility shim.
It must preserve the existing empty-selection and unused-ornament behavior.
Caller-owned selection bytes remain outside the source-body quote and inside
this metadata quote. ControlSource borrows root configs and owns no nested
allocation. Canonical graph nodes are already sorted by ID, so control/program
preparation uses direct lookup instead of another node-map allocation.

Preserve the actual analyzed stream spine, supported/unsupported stage rules,
fan-out checks, tempo-required inventory and scalar evaluator diagnostics.
Prepare each program's stage vector to its whole-graph node bound before filling.
Copy its controls fallibly with the original granted capacity, or use an empty
zero-capacity map when there is no control view. There is one program per unique
graph in the current program cache, even when pattern/note roles share a graph;
its two role executions reuse that program. Thus two control backings per
reference conservatively cover the original cache plus its program copy. Keep
raw-onset sorting and duplicate onsets unchanged. No config, Script source,
port string or control payload is cloned into new heap owners.

Falsifiers are quotation allocation or graph execution; an unlisted cache,
control-copy, stage or raw-onset backing; accepted over-grant or insertion growth;
a changed graph/selection key, preparation/key-iteration order, seeded decision,
control/stage output, tempo flag or diagnostic; duplicate cached programs for
shared roles; a now-rejected unused oversized graph; or actual listed backings
above the quote. Freeze original seed/control preparation, program-cache traversal and stage qualification
as test-only oracles. Test shared/distinct graphs, pattern/note shared roles,
unused seeds, inactive controls/unsupported stages, over-cap active/unused graphs,
empty patterns, exact/short source caps, declaration and authored order edits,
parallel controls, metadata copy overlap and actual scalar samples. Measure
bounded table construction/copy, complete cleanup and quote upper bounds for
the listed backings; source/analysis/VM/material allocations must remain separate.
Inject layout/reservation/grant failures through the real helpers and rerun
existing source/renderer conformance. A false bound, behavior change or contract
hole blocks acceptance; optional implementation detail does not.

## Authored source partition construction and falsifiers

The transform caller currently partitions every ornamented source into a
BTreeMap of growing per-origin vectors, cloning occurrence paths, before
processing raw hosts. Replace this ownership with one fixed fallible array of
entries (NoteId, insertion ordinal, optional owned record), sorted in place by
ID then ordinal. The ordinal preserves each origin's source order without a
stable-sort allocation. Preserve the existing charge-before-origin-check/copy
loop and complete construction before host execution. Each consumed host gets
one exact fallible vector; move records and their paths into it without copying
again. Mark consumed entries empty so repeat consumption returns absence as the
old map remove did. Empty generated hosts retain their existing fallback.

Quote the actual prepared ornamented sources without allocation: E entries of
the actual partition-entry type, E NoteSourceRecord slots conservatively summed
over all sequential host vectors, and the sum of actual occurrence path lengths
in EmissionStep slots. The host-vector sum is a peak upper bound, not a claim
that all host vectors coexist. Layouts and sums are checked before construction;
actual grants must equal requested capacities and insertions cannot grow.
Apply the existing material guard before partition reservation. This quote
covers partition ownership and its transfer only. It excludes the separately
retained input sources, later transform/merge output arrays and branches,
stable-sort scratch elsewhere, Script/VM state, diagnostics, clocks and the
full compiler/native runtime grant. No phase exit or runtime credit is supplied.

Add a fallible occurrence copy that preserves the complete value and reserves
exactly the existing path length through the existing checked occurrence helper;
it does not validate or reinterpret an already owned occurrence. Copy source
inline payloads explicitly so no hidden path clone remains. Resource refusal
may occur earlier; with successful reservations keep source work charges,
partition absence, complete records, per-origin order and cleanup unchanged.
No persisted meaning, shipping edge or unsafe code changes are required.

Falsifiers are an allocating quote; unlisted backing or path owner; accepted
capacity over-grant or insertion growth; old/new differences in records, order,
absence, material/work errors or charging; a second path allocation at transfer;
output mutation on a failed copy; or measured construction/host transfer above
the quote. Freeze the old partition loop as a test-only oracle from 71504df5.
Exercise interleaved/tied sources, multiple origins and ornament counts,
empty/selected inputs, missing/repeated host takes, nonempty expression/glide,
exact/short material and work caps, and nonempty paths. Measure actual allocations
and cleanup, including the simultaneous partition/host-vector lifetime. Existing
checked allocator/layout/grant helper tests and compiler/render conformance
remain required. A false bound, behavior change or contract hole blocks
acceptance; optional implementation detail does not.

## Transform material construction and falsifiers

Bound the complete transform/merge output arrays, nested occurrence copies and
stream-rejection retention. Replace each output builder with a fixed fallible
array of (insertion ordinal, record); sort in place by (onset, ordinal), then
move records into one exact final array. This preserves stable onset ties without
stable-sort heap scratch. Keep the original per-stage/filter/merge work charges,
probability decisions, source partition, fan-out and arithmetic diagnostics when
reservations succeed. New resource refusals are explicit. Builders and final
arrays use the existing material cap M; stream rejections reserve M slots when
a stream window exists and otherwise zero. Checked emissions never grow a
backing, and filtering moves original occurrence paths into rejection records.

Quote this execution storage from existing limits without allocating or running
a graph. A record can traverse at most one note graph and one pattern graph,
each with at most G nodes; an ornament contributes at most one initial path
step. Thus P=2*G+1 bounds each path. At the largest overlap there are a retained
seeded builder, a stage input, a stage builder and its final array (the Arpeggiator
borrows its input during finalization). Count two M-sized ranked arrays, two
M-sized record arrays, M rejection records, and (5*M+2)*P EmissionStep slots.
The two extra paths conservatively cover current source/output temporaries.
Each ordinary branch appends directly into one exact path and copies only inline
payloads; Delay's unchanged first emission uses the fallible exact source copy.
No intermediate full-path clone may survive. Input source/partition backings
are separately quoted; counting their host array again is conservative.

Chord fan-out is already capped at eight, so use an eight-entry stack tone array,
with ordinal tie-breaking when sorting pitches. Arpeggiator held input is already
capped at sixteen: reserve exactly sixteen borrowed references fallibly, retain
its existing full scan/overflow diagnosis, and sort this tiny view stably without
heap scratch. Include that sixteen-reference backing in the quote. Preserve all
Arpeggiator modes, physical/integer timing, latch, custom selection and velocity
laws. Its ClockSamples map, prepared clocks, Script compilation/VM caches and
compiler diagnostics remain explicitly separate owners. The quote supplies no
full native admission or phase exit.

Falsifiers are quotation allocation, a path exceeding P, a growing or over-granted
array, a second path copy during branching/finalization/rejection transfer, any
changed complete record/tie order/work/error/rejection, or listed live storage
above the quote. Freeze original execution, Euclidean generation, branch and
Arpeggiator code from 986c83a8, adapting only the test harness and original ledger
seam. Compare complete results and errors for deterministic, seeded, generated,
Script and Arpeggiator paths, shared note/pattern graphs, tied onsets, all bounded
fan-outs and exact/short work/material caps. Measure real builder/final overlap,
path allocation and cleanup, empty and rejected streams, and real execution
peaks after separating retained input/source/control/analysis/clock/VM owners.
Exercise layout, allocator, grant and insertion failures through real helpers.
Existing compiler/render/recording conformance remains required. A false bound,
behavior change or contract hole blocks acceptance; optional detail does not.

## Note clock storage construction and falsifiers

Bound both prepared project/placement clocks and the physical Arpeggiator's
observed-point table. Retain the original tempo-point and segment arrays,
arithmetic expression order and complete tempo snapshot. Compute an allocation-
free quote from the actual transport: one baseline segment iff the first change
is absent or not at zero, plus every authored change. Check the existing segment
cap before allocating or validating distant coordinates, as before. Count exact
TempoPoint and Segment Layouts for construction overlap and only segments for
retention. Reserve both arrays fallibly and check every grant and insertion.
The placement quote must perform its original binding and exact-origin guards
first; invalid/unoccupied passes must allocate nothing. Preserve all original
segment payloads, half-tick conversion, negative-time baseline, ramp interpolation,
point/time/collapse diagnostics and caller-owned snapshot isolation.

The observed table becomes one sorted fixed fallible array of (ProjectClockPoint,
ProjectClockSeconds). Preserve duplicate equality and both immediate-neighbor
strict-order checks, including nonadjacent lookahead queries and failed-insert
nonmutation. A rejected precision relation remains the original boolean refusal;
storage layout/allocation/capacity failures become distinct clock errors and
propagate through the existing placement/Arpeggiator error wrappers.

Let W be the existing transform work cap. Each physical_step invocation follows
one charged outer tick and requests at most one origin and three bracket points;
each additional gate-lookahead bracket follows another charge and requests three
points. Binary search itself queries only pulse arithmetic, not the clock.
Thus at most 4*W calls, and no more distinct retained points, can occur during
one render. Quote and reserve exactly 4*W entries for physical rate only, using
checked multiplication/Layout; integer-rate renders use an empty zero-capacity
table. No new work charge, missed observation, eviction or approximation may be
introduced. Each table dies at its own Arpeggiator render boundary; the quote is
for one table, not all concurrent external callers. Prepared clocks have their
own exact quotes; source/material/VM/compiler owners remain separately counted.
No full native grant or phase exit is supplied.

Falsifiers are an allocating quote; accepted over-grant, array growth or an
unlisted heap owner; changed complete segments, samples, tempo/interval bits,
ordering/duplicate/refusal behavior or error precedence with successful
reservations; more distinct queries than the bound; a hidden observation drop;
or measured listed construction/retention above the quote. Freeze original clock
construction and BTree observation behavior from 3a311dea. Adapt the previously
frozen material Arpeggiator's import to that independent original table so its
oracle does not inherit this change. Compare tempo-change positions/shapes,
empty/zero/nonzero-first maps, exact/short caps, coordinate extremes, occupied/
unoccupied placement passes, shuffled observation orders and neighboring
precision failures. Measure exact array construction and retained capacity,
zero-allocation caps/bindings/quotes, lookup/duplicate/insertion without growth,
cleanup and real physical-query counts vs W. Inject layout/allocator/grant/capacity
failures through real helpers. Existing physical/integer Arpeggiator, compiler,
render and recording conformance remains required. A false bound, behavior change
or contract hole blocks acceptance; optional implementation detail does not.

## Portable Script lexer storage and resource-error conduit

Begin bounding the real portable compiler at its first heap owner, the lexer.
This does not qualify the remaining parser AST, compiler tables/diagnostics,
compiled-program retention or the full native runtime grant. RegisterFile already
owns fixed inline state; no replacement VM or changed Script math is needed.

Use the same lexical state machine with two explicit storage policies. The Host
policy preserves its existing growing allocations and infallible public lex/parse/
compile APIs; the native portable policy reserves fixed fallible token/diagnostic
arrays and creates each owned token/message string fallibly with exact capacity.
An infallible policy error type keeps the Host path honest without ignored Results
or a panic/fallback shim. Native allocation refusal propagates as a distinct typed
Script storage error, through parse_bounded_note, compile_note_portable and the
canonical NoteScriptError. Change the portable Rust return type cleanly and
update all repository consumers; do not convert resource errors into syntax
messages or partial accepted programs. Existing FP and oversize-source diagnostic
precedence stays unchanged. No persisted grammar, diagnostic meaning, shipping
manifest edge or unsafe code changes are authorized or needed.

Quote from source byte length N (bounded by the existing MAX_SOURCE_LEN): at most
N+1 Token slots including EOF, N Diagnostic slots, N total owned token-text bytes,
and N times the longest existing lexical message in message bytes. Each token
consumes at least one byte except EOF; errors consume at least one byte; token
identifier/string slices are disjoint source ranges. String literals have no
escape decoding in the existing grammar. All message spellings are fixed; guard
the declared message maximum instead of silently clipping. Count the actual
Token/Diagnostic Layouts and checked sums. Preserve token kinds, values, spans,
EOF/separator behavior, UTF-8 advancement, all collected diagnostics and order.
Check actual grants, every insertion and text copy; no listed backing may grow.
The quote covers lexer construction/output, including headers and string backing,
not subsequent parser mutations of the returned diagnostic vector.

Falsifiers are allocating quotation, an unlisted lexical owner, accepted over-
grant or insertion growth, text/message bytes above the quote, any old/new token,
number bit, span or diagnostic difference, hidden failure or changed Host/native
acceptance with successful allocations. Freeze the original lexer from d1b47aeb
and compare complete results across all token/operator classes, comments and
separators, numeric suffix/exponent edges, strings/unterminated strings, invalid
characters/UTF-8 and maximum-sized valid/malformed sources. Measure real output
backings and cleanup separately from the original oracle. Inject allocator,
layout, grant and insertion failures through the real storage helpers; verify
resource errors reach the portable compiler and canonical caller without becoming
syntax failures. Existing Host/formatter and portable bytecode/evaluation tests,
plus the core Rust gate, remain required. A false bound, behavior change or
contract hole blocks acceptance; optional implementation detail does not.

## Portable parser AST construction and resource stopping

Replace the AST's Box<Expr> children with a private-field ExprChild containing
one Expr in a vector. Host construction still uses its growing/infallible
allocation policy; portable construction reserves one slot fallibly and checks
its grant before moving the child. Deref exposes only the expression, preserving
the visitor and formatter semantics; the Rust field type changes cleanly under
the standing API approval. No persisted grammar or serialized meaning changes.
Compiler tables/program/cache/native ownership remain separate later work.

The parser uses one grammar with Host and portable storage policies. The portable
policy latches the first typed resource failure, exposes virtual EOF immediately,
performs no further allocations and returns that exact failure at its outer
Result boundary. Empty vectors/strings and an internal failed-child sentinel
allow stack unwinding/recovery only. On resource failure, no failed sentinel or
partial Program may escape in Ok. Host errors are Infallible, discharged
exhaustively. All allocation Results are propagated or explicitly retained, never
ignored. Syntax/depth errors
still collect the original diagnostics when allocations succeed; do not add work
charges or silently treat a resource failure as syntax.

Compute a readonly allocation-free parser quote before lexing from source byte
length N within MAX_SOURCE_LEN, including the existing lexer quote separately.
Root vector capacities conservatively count source substrings src/arr/state/param,
'=' bytes for body statements and out substrings for outputs. Successful roots
consume those exact spellings, so comments/strings may overcount without losing
a real root. Include the actual Binding/ArrayDecl/StateDecl/ParamDecl/BodyStmt/
Output Layouts. Copied AST name/label/member text has N aggregate bytes because
consumed token slices are disjoint (keyword member spellings are source slices).

Each child allocation belongs to a consumed unary/binary/ternary/index operator,
with at most three children; reserve an aggregate upper bound of 3*(N+1) Expr
slots. List pushes belong to a consumed comma or a newly opened argument/array
list: at most 2*(N+1) total pushes. Lists grow fallibly by exact doubled grants,
starting at one slot; capacity is at most twice accepted pushes. Charge
8*(N+1) Expr slots to cover all list capacities and a reallocating old/new overlap.
Check the aggregate child/list counters before allocation and every requested/
granted capacity and insertion. Root arrays remain fixed. Count all capacities,
including discarded recovery material, conservatively rather than recycling
unproven credits. This bounded growth is explicit, not an uncounted Vec::push.

Use a conservative diagnostic cap D=16*(N+1)+128: lexer errors consume bytes;
parser errors are tied to consumed statements/operators/delimiters or the bounded
64-frame recovery/unwind. This covers multiple messages at one token and EOF.
Guard message length at the longest existing static parser message. Move lexer
diagnostics into the D-slot parser array and compact the final diagnostics into
one exact vector without cloning messages. Count two D-slot Diagnostic arrays
for compaction overlap plus D maximum message strings. Resource failure during
migration/compaction must also return Err and release the entire partial owner.
AST text uses exact fallible copies and an aggregate N-byte guard. The former
heap-backed depth traversal becomes a nonallocating walk stopping at depth 33;
retain the same depth-32 and parser-descent-64 diagnostics and abort cursor.
The existing portable two-megabyte stack tests remain required.

Falsifiers are an allocating quote; any unlisted parser heap owner; a capacity,
text, child, list or diagnostic count above its quote; continued allocation after
latched failure; returned partial AST/sentinel after resource failure; changed
complete AST/diagnostic, formatter/bytecode/evaluation result, precedence or
depth/cursor behavior with
successful grants; or unreleased failed construction. Freeze the old parser from
d6495f71, adapting only its lexer import/child constructor to the original growing
storage and current shared AST shape. Compare valid, malformed, deep, empty and
maximum-sized inputs across declarations, all expression/list forms, source-text
copies, diagnostics and boundary refusal. Measure real construction/retention,
list reallocations and output compaction independently of the original. Inject
allocator/layout/grant/aggregate and mid-parse resource faults through actual
helpers and verify canonical propagation. Existing Host, formatter, portable
math/FP/stack, compiler/render/recording and core gates remain required. A false
bound, semantic difference or contract hole blocks acceptance; optional detail
does not. No full native grant or phase exit is supplied.

## Portable Script compiler construction and retained program storage

Use the existing Note grammar/resolution/emission with explicit Host and bounded
compiler storage policies. Host keeps growing allocations. The bounded policy
latches its first typed resource failure, stops allocation/emission and rejects
all partial output at the existing Result boundary. Successful allocations must
preserve every instruction, constant bit, input, diagnostic/span/order and
acceptance decision. Language limits are unchanged; exceeding a storage guard
is a resource error, never an invented syntax diagnostic. No unsafe code,
shipping dependency, persisted meaning or interning contract changes.

Quote before parsing, without allocation, from source length N. Include the
existing lexer/parser construction bound separately. Count compiler table root
capacities from source keyword/equals substrings. Native Note rejects bindings
and params before copying/interning, so their table capacities are zero and
neither module input text nor process-global interned names may be constructed.
Host retains those paths. Copied array/state/local names are disjoint authored
tokens and have at most N aggregate bytes. The quote uses their actual Layouts.

The parser's conservative construction bounds give at most 6*(N+1) expression
nodes reachable from compiled body/output roots: root expressions plus child
slots and list items. Compiler emission visits each reachable node once;
constant-folding traversals do not emit. Every node emits at most 16 local ops
or scalar constants, including lag/pulse expansion and call-error fallback.
Reserve 128*(N+1) slots each for Op, f32 constants and SourceInput; this also
covers the non-deduplicated array constant prefix. Use fixed fallible arrays
and checked inserts; no hidden Vec growth. Existing source/semantic limits
remain independent. A guard violation is a falsifier of the bound as well as a
safe resource refusal. Metadata vectors are fixed at their quoted capacities.

Move parser diagnostics into one bounded compiler vector. In addition to the
parser cap, allow 32*(N+1)+128 compiler diagnostics: at most four per reachable
expression/declaration/output plus final cap checks. This must include warning,
error and continued compilation after syntax errors. Quotation counts old/new
diagnostic arrays for final compaction. Formatted diagnostics use two readonly
fmt passes: count bytes without allocation, reserve the exact checked grant,
then write without growth. Each compiler message has at most 256 bytes excluding
authored text; decimal numeric renderings, static function/output names and
punctuation are included. Authored names occur at most four times in aggregate
across these messages, hence add 4*N text bytes. Guard individual formatted
messages at 2*N+256 bytes and the aggregate message budget before allocation.
Parser diagnostic strings are moved, not cloned, and charged separately.

On success compact code/constants/inputs to exact fallible arrays before
publishing the private PortableNoteProgram. Charge compaction overlap. Native
params remain empty and inputs contain no owned strings. Retained successful
program storage is bounded separately by the existing instruction/source/array
limits; expose actual retained bytes without cloning. Failed compilation keeps
only its compact diagnostic owner; failed resource construction publishes none.
The compiler's own arrays and temporary AST are destroyed before return.

FP refusal still precedes oversize diagnostics. Both preflight diagnostics use
fallible exact storage, bounded by one Diagnostic and 128 message bytes. For
oversized source the public quote covers only this preflight, without scanning,
lexing or parsing it. For valid source include that small bound conservatively
in the construction quote. The same actual allocator/layout/grant/insertion
checks apply to preflight, migration, emission, formatting and compaction.

Falsifiers are allocating quotation, an unlisted owner, an over-bound actual
peak or retained backing, a hidden allocation after latched failure, a wrong
format count/grant, interning/module text in native Note, leaked partial output,
or changed full compile/evaluation/diagnostic behavior with successful grants.
Freeze the old compiler from 0049027c, adapting only its module imports and test
entry visibility. Compare Host dialects and native Note across all expression,
stateful/array, name-resolution, channel, cap, malformed and maximum/depth
families, including constant bits and warning order. The frozen compiler must
not call the new storage/formatting/quote logic. Independently measure the real
public compiler's construction and retained owners with allocation-counter;
inject allocator/layout/grant/insertion/format/aggregate and mid-compile faults
through actual helpers. Preserve existing portable FP/math/stack tests and run
the core gate. A false bound, changed behavior or contract hole blocks acceptance;
optional implementation detail does not. Caller cache retention and the full
NativeProgram compiler/grant remain separate required integration; no phase exit.

## Script cache ownership and diagnostic transfer

Replace ScriptCache's growing BTreeMap with the existing fallible fixed sorted
map. Preserve graph encounter order, every repeated compilation and source-work
charge, last replacement of a repeated node, sorted NodeId lookup and final
diagnostic order/provenance. Do not deduplicate work or change which inactive
Script is compiled. Cache and import failures still discard the complete partial
owner and retain the original first semantic error when allocations succeed.

Compute a readonly allocation-free cache quote over requested graph IDs before
constructing cache buffers or compiling a Script. Private repeated iterator factories
return borrowed slice/map keys only; producing a replay must not allocate. No
owned iterator is cloned. The public quote
accepts a borrowed graph-ID slice. Remove the imported graph-ID collection by
replaying its borrowed iterator factory; preserve its original inventory-before-compile
order. Do not add a generic owned-iterator cloning path.

For each requested graph occurrence within topology count limits, conservatively
count all authored Script nodes, including inactive ones, without analyzing the
spine. Count the actual fixed-map entry Layout at that total. Add each Script's
existing portable compiler construction, retained program and diagnostic bounds.
Expose the compiler's typed diagnostic-slot count from its existing quote rather
than duplicate its formula; oversized preflight has one diagnostic slot and no
program. Add NoteScriptDiagnostic output slots at the sum of those counts, and
InactiveNoteScript slots at the authored Script count. All counts, Layouts and
byte sums are checked before reservation; inspect exact grants before insertion.
Quoted inactive text never enters the compiler or consumes source work.

Add topology-analysis construction bounds for each requested graph occurrence,
including both import-inventory and cache-analysis passes. Missing graphs and
graphs already exceeding topology count caps contribute no cache/program slots
or analysis allocation: the actual analyzer refuses those before allocation.
Quotation skips those cases without returning their semantic error, so a later
bad graph cannot preempt an earlier compilation/control/work error. For valid
counts use the existing readonly topology quote, not a new graph traversal or
selection algorithm. Semantic topology validation stays in its original loop.
Quote overflow/layout refusal remains a distinct storage failure.

Conservatively sum construction bounds across occurrences. This includes old
cached programs, recompilation/replacement overlap, retained diagnostic strings
and temporary compiler/analysis storage. Add output/inactive arrays separately.
Retained cache bytes include the fixed entry array and nested program/diagnostic
backings. Import/result retention also includes its output and inactive arrays.
These are backing-layout bounds; inline headers, material processing and the
full NativeProgram/runtime grant remain separate required owners.

After material execution or import checking, consume the cache in sorted node
order. Reserve an exact fallible result vector at the actual summed diagnostic
count, and move each Diagnostic and its message into NoteScriptDiagnostic with
the original graph/node. Never clone strings during this transfer. A failed
reservation or insertion publishes no partial result. The cache's programs and
entry array are released as ownership transfers. Import's inactive inventory
uses a fixed fallible array at the quoted count and checked insertion.

Falsifiers are allocating quotation/replayed iterator construction; an unlisted heap
owner or actual peak/retained backing above its quote; hidden string cloning or
map/vector growth; invalid grant/insertion accepted; changed work, replacement,
selected/inactive behavior, diagnostic order/provenance, first error or material
output with successful allocations; or a leaked partial result after failure.
Freeze cache construction and diagnostic copying from 3cc00592 with only caller,
module/type and visibility adapters. Compare full cached programs, diagnostics,
work, duplicate/reordered graph behavior, active/inactive scripts, controls,
malformed source, work boundaries, bad topology and complete material outputs.
Independently measure actual cache construction/retention, failed owners and
consuming diagnostic transfer; quotation and successful transfer must allocate
zero hidden message copies. Exercise real map/vector allocator/layout/grant/fill
refusal and verify errors reach canonical callers without partial success.
Run the core gate and one bounded independent code/evidence read. A false bound,
behavioral change or contract hole blocks acceptance; optional detail does not.
No full native grant or whole-phase exit is supplied.

## Tempo-map construction and interval-projection storage

The actual native compiler retains one TempoMap and a PreparedIntervalProjection
before exact note admission. Bound their constructor-owned heap backings before
construction; this is necessary input to the full NativeProgram grant, not that
grant itself. No persisted/wire meaning, timing law, work charge, dependency or
unsafe code changes. Exact admission, caller input buffers/payload heaps and
native lowering/preparation remain separate required owners.

TempoMap keeps its original full input-validation pass before allocating. Quote
its actual TempoChange scratch and Segment layouts from the borrowed change
slice, including the initial tick-zero point only when no supplied change starts
there. Reserve exact arrays fallibly, check requested/granted capacities before
filling and forbid insertion growth. Preserve the original point order, ramp
selection, prefix operations, every f64 bit and all boundary/query errors. The
quote is readonly and allocation-free; it does not validate or preempt the
constructor's first semantic error. A new typed storage error distinguishes
layout, allocation and capacity refusal from invalid tempo/order/range.

Interval projection preserves its FP/input/work checks in that order, before
constructor allocations. A readonly quote from input/positive counts charges
one fixed disposition array and at most two observed endpoints per positive
input. Also expose a conservative capacity-only quote for callers that must
reserve before constructing inputs. Keep supplied TempoMap, input-vector
capacity, opaque payload backing and payload destructor behavior explicitly
outside this additional-allocation quote; callers must charge them separately.
The returned projection moves the exact supplied map and payloads without clones.

Replace OrderedPoints' BTreeMap with a fixed sorted vector of typed musical tick
and plan-position pairs. Query reuses a memoized tick. New observations compute
the unchanged forward law once, check lower then upper neighbors in the original
order, and insert only after those checks. Duplicate direct-record replacement
must also preserve the old lower/upper behavior and failed insertion contents.
No tick is used as persistent identity. Every array uses checked actual Layouts,
fallible exact reservation and a checked insertion. No hidden growth, stable-sort
scratch or generalized per-program constant is permitted.

Expose construction/retained backing bounds in PreparedBytes and actual retained
backing accessors. Tempo-map bounds cover their own new scratch/segment arrays;
projection bounds cover only its new observation/disposition arrays. Its retained
map and nested payload heaps are inherited caller ownership, not silently free
or credited as shared allocations. Quote overflow is a storage refusal. Partial
construction failure returns its typed error and releases every new owner;
opaque caller payloads retain their existing whole-batch failure/drop semantics.

Falsifiers are allocating quotation; an unlisted constructor allocation, growth,
accepted over-grant/full insertion, peak or retained backing above its quote;
changed map/prefix/query bits, error precedence, projection/disposition/work,
neighbor inversion or duplicate behavior with successful allocations; cloned map
or payload; or leaked failed construction. Freeze TempoMap construction and
interval projection from def62953 with only caller/type/import/visibility adapters.
Compare exact segment bits and queries across empty/zero-point, step/ramp,
invalid-order/range, extremes and deterministic generated maps. Compare full
projection records and work over shuffled/repeated endpoints, omitted/collapsed
inputs, both-neighbor inversions and FP/input/work refusals. Independently measure
the real constructors and retained arrays with the existing integration allocator
counter; do not add a dependency. Inject real allocator/layout/grant/fill faults
through the actual helpers and exercise failed payload cleanup. Run the evidence
and core Rust gates with one bounded independent code/evidence review. A false
bound, changed behavior or contract hole blocks acceptance; optional detail does
not. No full compiler/native grant or phase exit is supplied.

## Identity-table and live-registry construction storage

Exact admission constructs a fresh identity partition before the shared lifecycle
walk; native preparation also constructs its matching live registry. Replace
these constructors' growing producer-span and infallible slot allocations with
exact fallible arrays. This covers fresh IdentityTable/LiveNotes construction,
not working copies, minter splits, lifecycle books or exact-event admission's
other owners. Those remain required parts of the full native grant.

Preserve both constructors' original validation, including their different
producer-count checks, error order, saturating extent calculation and initial
state. IdentityTable still issues its process-unique table ID after the original
semantic checks and before converting/reserving storage; resource failure never
rolls that ID counter back. LiveNotes borrows the supplied table ID and issues
none. No identity width, generation, range meaning, mint/release/resolve rule,
serialized contract, dependency or unsafe code changes.

An allocation-free readonly IdentityConstructionStorageQuote counts actual Slot,
Option<LiveNote> and Range Layouts from the borrowed producer ranges. Slot and
producer counts use private-field domain counts. Quotation does not validate
constructor semantics or mint an ID; checked count/layout/byte overflow is a
storage refusal. Publish distinct table and registry backing bounds in
PreparedBytes. The old semantic checks stay in the constructors before the new
reservation path, so invalid count/index/range input retains its first error.

Use the same fallible producer-span helper for both fresh constructors. Preserve
its exact declaration order and start/len arithmetic. Reserve exact requested
arrays, inspect granted capacity before filling and use checked insertions. A
failed slot reservation releases the earlier range allocation; a failed live
range reservation releases its earlier slot allocation. No partial table or
registry, zero substitution or vector growth may escape a successful Result.
New typed storage errors remain distinct from semantic identity exhaustion.
Actual retained backing accessors reconcile both allocations without cloning.

Falsifiers are allocating quotation, any unlisted fresh-construction heap owner,
accepted over-grant/full insertion, actual peak/retained bytes above its quote,
changed initial slots/ranges/counters or semantic error order, reused issued ID,
or a leaked failed constructor. Freeze both constructors and producer-span
construction from 9280d809 with only caller/type/import/visibility adapters.
Compare zero/empty, multiple/zero-width/reordered producers, extent/capacity
boundaries and generated range families, including the original live/table
validation asymmetry. Existing mint/release/resolve/retirement tests remain
required; no constructor storage rewrite may change the hot algorithms.
Independently measure public construction/retention with the existing integration
allocation counter. Private real allocator/layout/grant/fill faults and constructor
reservation budgets use the existing safe library allocation-event guard; prove
both allocations are destroyed on refusal without adding unsafe code. Run the
core/evidence gates and one bounded independent code/evidence read. A false bound,
changed behavior or contract hole blocks acceptance; optional detail does not.
No full exact-admission/native grant or phase exit is supplied.

## Identity working-copy and minter-split storage

Continue the identity inventory through commit-or-discard working copies and
fresh two-producer minter splitting. A working copy keeps the same table ID,
complete slot/range contents, generation ceiling and retired/live/minted
counters. It is never a general public Clone. Replace its two infallible clones
with exact fallible arrays; preflight the sum of their actual backing Layouts.
Count source lengths for the new arrays and charge the source's inherited
capacities separately. Both arrays are cold preparation, not audio-thread work.
A failed second reservation releases the first and leaves the source untouched.

Propagate working-copy storage refusal as a separate typed preparation error
through schedule stamping and activation construction. Preserve every existing
candidate/plan/epoch/time/sequence check before the copy, and every later
commit-or-discard boundary. Failure must publish no minter, outstanding-list,
anchor, candidate or schedule change. Existing semantic errors are unchanged;
new resource failure does not invent an event index or advance any generation.

For split_fresh_two, keep the complete original freshness and geometry checks
before allocation. Reserve the second slot array exactly and fill from the old
suffix with checked insertions while the original table remains intact. Only
then truncate/move the original slot owner into the first minter and move the
new owner into the second. The first minter retains the original slot capacity,
as split_off did; the old producer-span allocation is destroyed on success.
The additional backing bound is the second suffix's Slot Layout. The peak adds
that to both inherited table allocations; retained minter backing adds it only
to inherited slot capacity. Do not silently count the first minter's length as
its capacity. ID, absolute producer spans, generation and mint/release/resolve
semantics remain unchanged, and neither operation issues a new table ID.

Return a typed split refusal together with the intact original table. Distinguish
invalid freshness/geometry from storage failure; the mixed owner surfaces storage
failure through ordinary compilation diagnostics and retains its target binding.
No persisted/wire meaning, shipping dependency or unsafe code changes.

Falsifiers are a changed successful copy/minter state, changed original split
acceptance, incorrect source-capacity accounting, new ID, source mutation or
lost obligation on refusal, partial publication by either copy caller, unchecked
growth or unreported resource failure. Freeze the parent 07124ec6 copy/split
bodies with only import/caller/type/visibility adapters. Compare full state,
capacities and mint/release/retirement behavior over generated range families and
live, retired, minted and malformed partition cases. Inject every reservation
failure through the actual shared helper; the existing safe library allocation-
event guard checks allocation and deallocation without modifying its allocator.
Private capacity/Layout reconciliation supplies the backing witness; do not claim
an independent byte-counter measurement for these private operations. Existing
public fresh-construction byte tests remain separate. Verify caller failure
atomicity and run the core/evidence gate with a bounded code/evidence review.
A false bound, changed behavior or contract hole blocks acceptance; optional
detail does not. Lifecycle books, exact admission's remaining owners and the
full native grant remain required; no phase exit is supplied.

## Shared compiled lifecycle storage

The exact admission chain invokes the same commit walk as keyed stamping. Bound
that common cold authority before composing the remaining exact-source owners;
do not introduce a second lifecycle or substitute a keyed stream for exact input.
Replace both stamping passes' growing books, deferred releases, stamped output,
steal-sort scratch, share-check positions and outstanding identities with exact
fallible arrays. Existing non-stamping OpenNotes callers retain their behavior.
Use one generic insertion policy inside the existing open/record bodies: ordinary
callers grow as before, stamping uses checked fixed insertion. The policy must
not change pairing, victim selection, purge, tail commitment or address matching.

For N input events, the validation book needs at most N entries and N stolen
records; a refused first-pass onset is still recorded as before. The commit book
needs min(N, admitted producer capacity) entries and at most N stolen records.
Deferred releases need at most N records, output at most 3N events (one onset
can expand to fade/reset/start), and outstanding identities at most the commit
book's entry bound. With no stealing policy the stolen/sort/share arrays are
empty. With stealing, reserve 3N events of stable-sort scratch and 3N positions.
Preflight checked counts, actual Layouts and byte sums and reserve all commit
arrays before its first mint. Reject granted-capacity mismatches before filling;
checked insertion must never grow. Allocation, layout and capacity errors remain
typed and separate from semantic scheduling refusals, with no invented event index.

Release the validation book before constructing commit storage; no payload has
Drop behavior beyond its backing arrays. A readonly ScheduleStorageQuote counts
validation and commit peaks separately and their maximum for stamp_all. It also
publishes commit-only and retained output/outstanding backing bounds, using a
dedicated finite ScheduleEventCount and PreparedBytes. Borrowed input, plan and
minter owners, identity copies, caller placement vectors and other exact-source
owners are separate charges. This is not the full native grant or a CPU bound.

Replace the allocating stable sort only when a steal occurred, using preallocated
bottom-up stable merge scratch. Equal-time stamped order, including reset before
its onset, must match the old stable sort exactly. Keep the same share check,
release/drop counters, complete TimedEvent payloads, first semantic error and
resulting minter state with successful storage. Continue releasing deferred
identities at the same points. The public in-place stamp_into retains its existing
semantic-error mutation contract; control/activation callers still use their
commit-or-discard copy. New allocation/layout/grant refusal occurs before minting.

Falsifiers are an allocating quote, an unlisted common-walk heap owner, accepted
over-grant or growing fill, actual peak/retention above its bound, changed event
or equal-time order, changed semantic error/counter/minter state, changed legacy
book behavior, or leaked failed reservation. Freeze parent f91982b5's commit,
validation pass and used book methods with only import/caller/type/visibility
adapters and explicit unused-method selection. Compare keyed and exact cases,
steal/retrigger/fade/tail/drop/error cases and generated families against it;
exercise actual stable sorting on repeated equal keys and adversarial lengths.
Fault every reservation and inspect cleanup/minter preservation with the existing
safe library allocation-event guard. Independently measure public stamp_into
peak and retained bytes with the existing integration counter, charging inherited
owners separately. No allocator implementation, unsafe code, dependency, persisted
or wire contract changes. Run the core/evidence gate and a bounded final code/
evidence review. A false bound, behavioral difference or contract hole blocks;
optional detail does not. Remaining exact-admission/source owners, the full
native grant and every other Phase 10 obligation remain required; no phase exit.

The public byte witness exposed admit_linear's hidden frame-vector copy on the
steal path. Remove that owner by parameterizing the existing window scan over a
borrowed Copy slice and a pure value-to-frame accessor. Linear admission reads
PlanPosition directly; looping keeps its existing u64 extension and uses the
identity accessor. There is still one window scan and one error constructor.
Preserve the exact arithmetic, decisive-event/window-start selection, saturation,
share comparison and error fields. Freeze the parent linear wrapper, check and
window scan independently alongside the lifecycle oracle, and route the frozen
commit to that original authority. Compare allocation-free direct admission with
all original verdict/error fields over empty/equal/dense/quantum-boundary/extreme
and generated sorted positions. Loop extension/sorting/storage are unchanged and
remain outside this component. This repairs the measured missing-owner falsifier
without adding an unbounded owner or silently weakening the quote.

## Exact reference and projected-note admission storage

Complete the remaining note-admission chain above the bounded shared lifecycle.
Exact compiled admission replaces its reference-lifetime HashMap with an exact
fallible sorted reference/lifetime array of at most E input events. Lookup order
is private: issuer/reference values remain labels and never affect event order
or seeds. Preserve incremental order/plan/note-context/reference/address/release
validation and first semantic error before the same density and commit walks.
Positions, relative-time walk records and retained event copies also use exact
fallible arrays. Keep fresh table-ID issuance before walk allocation, as before;
a later refusal never rolls back an issued ID. No input is replayed for semantic
validation, and no second lifecycle is introduced.

Projected note construction replaces its borrowed-key BTreeMap with a fixed
sorted borrowed-key/input array. It calls logical_key once, then target once,
per accepted input in original input order, stopping at the same first error.
Never clone a key or payload. Equal-key lookup retains the original first input
in the duplicate diagnostic. Key-comparison count/traversal is an implementation
detail, not an identity or callback-order contract. Keys must retain lawful
stable ordering; targets must not derive identity from comparison traversal.
Use exact fallible targets/references arrays for D dispositions and edges/events/
origin arrays for E=2P emitting endpoints. Keep rate/event/work checks, edge sort
(position, release-first kind, musical tick, input tie order), work totals,
reference ordinals and source-origin associations unchanged. Preserve the issuer
creation point after edge/reference reservation; later failure consumes its ID.

The ordinary admission failure now carries its existing cause and event-origin
vector inline, removing the infallible error Box. Native Rust APIs are unstable;
no persisted/wire or separately supported external contract is changed. The
cause and original origins remain available on failure without another heap
owner. Resource failure stays distinct and typed through the existing shared
ScheduleStorageError and the exact stream/build errors.

Readonly quotes use actual Layouts, checked counts/bytes and PreparedBytes.
ExactAdmissionStorageQuote counts positions/lifetimes/walk/retained events plus
the existing identity-table and shared commit bounds. ProjectedNoteStorageQuote
counts targets, borrowed keys (including unsized-key fat references), edges,
references, temporary events, origins and that complete exact-admission bound.
Publish construction and retained additional-backing bounds; failed admission
retains only its existing origin backing. Conservative sums may include arrays
from different phases and must be described as bounds, not measured maxima.
Capacity-only quotation assumes every disposition emits. Quotation reads only
shape and plan metadata and invokes no intent callback, comparator, mint or
issuer. Actual retained accessors reconcile vector capacities without cloning.

Reserve through the existing checked fallible schedule helper and add a checked
fixed insertion for sorted tables. Refuse layout/over-grant/full/index faults;
no successful fill can grow. Borrowed plan/input, inherited projection/map/payload
backings, opaque callback/comparator/destructor behavior, caller placement,
subsequent stream clones and native graph/preparation owners remain separate
charges. The normal native callbacks must be audited when composing its full
grant. No CPU/latency or complete NativeProgram entitlement is claimed here.

Falsifiers are an allocating/side-effectful quote, an unlisted admission heap
owner, accepted over-grant/full insertion, actual new peak/retention above its
quote, changed semantic first error/work/target-call/reference/edge/origin law,
cloned input or leaked failed constructor. Freeze parent 932c049e's exact and
projected admission bodies with declared import/type/caller/visibility adapters;
retain original maps and the old error Box in the oracle. Compare complete
records with only freshly issued global labels normalized, boundary/refusal and
generated families, sized/unsized keys, callback counts/order and non-Clone moves.
Inject every reservation through the actual shared helper; verify cleanup with
the safe library event guard. Independently measure public constructors with the
existing integration byte counter and separately account inherited owners and
failure deallocation. Run core/evidence gates and a bounded code/evidence review.
A false bound, behavioral difference or contract hole blocks; optional detail
does not. Native inventory/grant, PCM qualification and all remaining Phase 10
obligations remain required; no phase exit is supplied.

## Native source assembly storage and pre-plan composition

The remaining compiler inventory has two boundaries: native source assembly and
the deeper graph/plan/sampler and shared placement-source owners. Bound the
assembly's own contexts, projected-input, tempo-change and final disposition
arrays and compose the already checked tempo/projection/exact-note and timing-set
backings. This removes the source compiler's growing outer buffers; it does not
claim the deeper builders, retained snapshots/assets or full NativeProgram grant.
Those remain mandatory before managed native host integration or phase exit.

Reserve exact fallible context slots for the selected request count and input
slots for the existing combined material limit. Do not substitute the smaller
projection-input limit: the original compiler validates all earlier source
requests/material before projection refuses its own count. Each request's complete
material accounting still precedes input emission and bounds all retained input
records. Source context/payload owners move as before without a clone. Their
nested paths/diagnostics/capture pins and temporary source-body owners are
separate charges, not hidden inside an outer-vector byte claim.

Count final disposition slots from one unqualified marker, at most one static
master-grid marker, at most one dormant field per channel/master effect node,
voice-node count for the disjoint modulation-container/inert-node reports,
request count, one configured-resource marker and quoted global timing-site
entries. Allocate the replacement disposition owner before moving the inherited
graph reports into it. Preserve their existing order, then append placement,
configured-resource and timing-site reports through checked fixed insertion.
The inherited lower_graph disposition allocation remains a graph charge while
it coexists with the new assembly owner. Its construction is not retrospectively
covered by this assembly quote.

The tempo adapter replaces its growing collected TempoChange vector with exact
fallible storage after the original environment/segment checks. Add a readonly
tick-iterator shape quote to the existing TempoMapStorageQuote: borrowed slice
quotation delegates to the same count/baseline/layout law, and the native adapter
uses its borrowed transport ticks without materializing Core changes just to
count them. Actual tempo conversion and all semantic validation retain their
original place. Diagnostics that format existing failure strings remain separate
compiler owners; new storage failures carry typed causes without formatting.

The source quote must precede program-buffer construction, so it cannot require
an already compiled Core plan. Factor existing schedule, exact-admission and
projected-note quotation into shared metadata-based constructors taking typed
producer ranges, compiled held-note capacity and stealing policy. Existing
for_plan entry points delegate to those same constructors. The private native
voice-ownership shape supplies exactly the ranges its declarations will emit,
without issuing IDs, building a plan or changing the declarations' existing
validation point. After lower_graph succeeds, compare its producer metadata
against that same shape before source-array construction. A mismatch refuses;
it never silently prices a different plan.

SourceAssemblyStorageQuote publishes its own array bound and a conservative
composed construction bound including tempo-map construction, timing-set
backings, interval projection and exact-note admission. Downstream input capacity
is min(combined material capacity, projection input capacity); an over-capacity
projection refuses before its own new arrays. Capacity-only note quotation may
assume every such input emits. Retained bounds include outer contexts/reports,
tempo-map/projection backings and note-admission arrays. Actual retained accessors
check capacities. All quotes use actual Layouts and checked typed byte/count
arithmetic, allocate nothing and perform no source execution or ID issuance.
They exclude allocator overhead and inline headers, graph/plan/sampler storage,
shared source preparation and nested retained source/snapshot/asset owners,
external formatting/destructor behavior and later caller-created copies.

Falsifiers are a quote that allocates/executes sources, mismatched producer
metadata, changed successful tempo/source/context/note/disposition ordering or
first semantic error, unlisted assembly allocation, accepted over-grant/full
insertion, actual assembly arrays or composed bounded-stage backing above its
quote, or leaked failed reservation. Freeze parent a8349f31's source assembly
and tempo adapter with declared import/caller/type/visibility adapters; compare
program records, contexts, work, dispositions, source-origin/reference laws and
actual rendered audio with fresh global labels normalized only where necessary.
Exercise exclusive/mixed ownership and both output policies, repeated/empty
placements, timing sites, inert/effect metadata and boundary refusals. Independently
measure the actual array/tempo/bounded-stage operations with the existing byte
counter; do not claim a whole-compiler measurement against this partial quote.
Fault the actual reservation paths and verify cleanup without adding unsafe code
or dependencies. Run core/evidence gates and a bounded final code/evidence review.
A false bound, behavioral difference or contract hole blocks; optional detail
does not. The complete compiler inventory/grant and all Phase 10 obligations
remain required; no phase exit or managed native entitlement is supplied.

## Native effect and modulation preparation storage

The next compiler inventory step bounds effect-chain preparation and modulation
route preparation, not GraphIrBuilder, Core compilation, sampler preparation or
the full NativeProgram grant. Price both concurrently prepared effect chains,
route output/sort scratch and the separately owned audible-component set copy.
Use actual Layouts and checked byte arithmetic before constructing these owners;
quotation reads selected instance/master graph metadata without executing sources,
serializing selectors, issuing identities or moving semantic validation earlier.
The resulting prepared auxiliary owners are temporary graph inputs, not a claim
about the final NativeProgram's retained storage.

Effect preparation preserves topology refusal before order refusal before each
ordered effect's fields/identity. Validate the exact order set with borrowed scans:
order IDs must be unique, every order ID must occur in graph nodes and every node
ID must occur in the order. Lookup uses the last matching graph node, preserving
the original BTreeMap collection's replacement behavior even in direct malformed
helper probes. The cold validation may scan pairs of bounded graph nodes; no
CPU/latency improvement is claimed. Replace the mapper's zero/one dormant-field
Vec with Option. Reserve exact ReadyEffect and Disposition arrays for order.len,
then fill without growth in the original order. Neither a semantic refusal nor
a resource refusal may publish a partially prepared chain.

Modulation output capacity is the checked sum of all matrix slot counts, including
inactive slots. Preserve slot traversal, first semantic error, active-set insertion
and the late combined-edge refusal. Match the current typed ParameterSelector
by borrowing Native keys and rejecting Script selectors with the same diagnostic;
do not materialize serde_json::Value or String to inspect native identity. Preserve
stable total output order by route identity, including equal-key direct probes,
with fixed exact Route scratch and a stable merge that chooses the left record
on equality. Sort/copy/fill may not grow either backing. Keep the existing audible
NativeSet copy's actual granted capacity as its charge, not merely its current
length; the pre-plan caller derives that capacity from active_nodes' graph-node
grant, and actual route quotation uses the copied set's same capacity metadata.

A composed GraphAuxiliaryStorageQuote sums both effect output/report pairs,
route output/sort backing and the audible set copy. Its prepared-owner bound
excludes dropped sort/set scratch. Existing inherited graph/snapshot/selector
text, nested sampler/plan/source owners, formatted error strings, builder output,
later caller copies and allocator overhead remain separate. Existing binding
helpers retain their typed failures; independently fault their actual reservation
path as well as the new fixed-array helper without adding unsafe code or changing
normal behavior. All partial owners must be destroyed on failure.

Falsifiers are allocating quotation or selector inspection, an omitted owner,
actual new construction/retention above the stated component bound, changed
order/duplicate-replacement/first-error/active-set behavior, accepted growth or
excess grant, unstable equal-key sorting, or leaked failed construction. Freeze
3ece7c2d's effect mapper/preparer and modulation selector/routes with declared
import/caller/type/visibility adapters. Also freeze graph construction and source
assembly, calling the frozen auxiliary constructors, for actual audio comparison. Compare complete prepared effects,
reports, routes and active sets; exercise both scopes, all accepted effect laws,
refusals, enabled/disabled and absent selectors, multiple matrices, reordered and
equal keys, exact/one-short edge limits and actual rendered graphs. Independently
measure the actual auxiliary constructors against their own quotes, with inherited
owners accounted separately. Run the core/evidence gate and a bounded code/evidence
review; boundary repairs receive focused rereads. A false bound, changed behavior
or contract hole blocks acceptance; optional detail does not. Full compiler
inventory/grant, native combined-host/PCM qualification, recording replace/recovery,
concrete jobs/adapters and all 10C–10E requirements remain open.

## IR assembly, validation and native graph-array storage

Bound the native compiler's IR assembly path and its own graph record arrays.
This component must include IR validation and the retained modulation dependency
index, not merely reserve the builder's outer Vecs while leaving its build()
HashMaps, BTreeMaps, nested incoming lists or pending walk unpriced. Core plan
compilation, sampler-bank construction and nested payload/source/snapshot owners
remain separate mandatory work before the full native runtime grant.

Add an explicit fixed-storage GraphIr builder constructor with typed entry caps
for nodes, edges, tunings, samples, maps, modulations, scripts and incoming declared
program rows. Quote actual outer Layouts plus all build-workspace backing before
allocating. Existing unbounded convenience assembly remains available for its
other cold callers; every builder's validation uses the bounded build workspace.
The native compiler must select the fixed constructor. Fixed fluent mutators
never grow backing and keep the first resource failure sticky; subsequent input
owners are dropped cold, and build() returns that typed failure before producing
an IR. There is no success-returning recovery or silent partial graph. Preserve
all successful edge/modulation counters, input order and declaration replacement.
Inspect actual grants before fill, including empty arrays.

The build workspace has fixed kind/identity indexes, incoming cable records,
pending records, visited markers, retained prepass records and normalized Script
work rows. Count Layouts from typed shape metadata with checked sums. Sort copied
kind/identity records by key and original input position without allocating;
select the duplicate with the earliest second input position so first-error and
first/second identity diagnostics match original insertion traversal. Borrowed
kind lookup remains indexed. Native/logical/derived keys are integer identities;
input positions are private tie metadata, never persistent identity.

Preserve Script work normalization before the existing semantic checks: original
voice/source occupancy arithmetic, matching-ID retain, replacement order and
Script domain checks stay unchanged. If Scripts exist, normalize into an exact
P+S row array rather than growing inherited declaration storage. Otherwise leave
the incoming program Vec unchanged. Incoming declaration and nested Script/map/
sample owners remain separately charged; the new normalized row backing is part
of the component when it is actually constructed. Fixed declaration counts must
fit the quoted shape. Default convenience builders derive the workspace shape
from their actual input lengths, without claiming their already grown outer
capacities fit a fixed-constructor quote.

Sort incoming cable records by target and original edge position. Seed the LIFO
pending walk from modulations in reverse order and append a first-visited node's
incoming sources in original cable order. Each target expands at most once, so
M+E pending slots cover every seed and expansion, including duplicates/cycles.
Visited markers use the sorted kind index; build the final sorted NodeId-to-first-
ModulationId records from those markers, preserving the original first traversal
winner. Incoming/pending/visited/prepass backing is needed only when modulation
capacity is nonzero. The retained private prepass Vec replaces the BTreeMap with
unchanged lookup meaning. No allocation or identity issuance occurs in quotation.

Native metadata counts all authored voice nodes plus channel/master effect nodes
and derived performance stages for node capacity; original cables plus effect
inputs and stages for edge capacity; all matrix slots for modulation capacity;
all authored sampler nodes for map capacity and their referenced map zone totals
for an upper sample-entry capacity. Missing maps do not gain an earlier semantic
validation point; an active unresolved binding still refuses before emitting a
sample entry. One tuning and no Core Script/work rows match the current native
kind mapper, which refuses active unsupported Script kinds. Count the original
one/two producer declarations from the shared ownership shape, preserving its
mixed-total validation point. No source execution or PCM preparation is needed
to count these shapes.

Reserve the native active-node reference list, lowered node/edge/modulation copies,
initial graph dispositions and producer declaration array through checked helpers.
Canonical snapshot identity uniqueness justifies allocation-free unstable sorting
of node references by ID; equality never resolves an accepted tie. The graph
report bound includes initial/static-master markers, dormant effect-node counts
and the disjoint voice matrix/inert reports. Its allocation remains separate from
the source assembly's later replacement report while both coexist. Compose the
fixed IR and native-owned graph array bounds without claiming Core compile or
sampler-bank internals. Preserve actual semantic checks and typed resource causes
through the native caller; do not format a new storage refusal into an opaque
String. Retained accessors price actual grants and exclude later clones, input
payloads/declarations not constructed here, allocator overhead and inline headers.

Falsifiers are allocating quotation, an unlisted assembly/build owner, over-grant
or accepted growth, sticky error escape, changed duplicate/Script-work/semantic
first error, changed modulation walk winner/order, actual newly constructed peak
or retention above its quote, or leaked failed construction. Freeze 3d56e121's
builder/build body and native graph/source construction with declared import,
caller, private representation and visibility adapters; retain original maps,
program growth and walk order in the oracle. Compare complete IR records and
prepass answers, generated duplicate/error/cycle/tie families, Script work and
native full-program records/audio under both policies and ownership modes.
Fault every actual reservation, check cold cleanup and inherited deallocation
separately, and independently measure the real public fixed constructor/build
and native graph arrays against their declared component scope. Run core/evidence
gates and bounded design/code/evidence reads; boundary repairs receive focused
rereads. False bounds, behavior changes and contract holes block acceptance;
optional detail does not. The full compiler/native grant, actual native combined
host/PCM qualification, recording replace/recovery, jobs/adapters and all 10C–10E
obligations remain required, with no phase exit supplied here.

## Sampler-bank arrays, PCM conversion and atomic cache storage

Bound the native conformance bank's own cache/staging arrays and decoded PCM,
including Vec-to-Arc conversion overlap. Keep the existing PCM limit's payload-only
meaning, source-rate/channel checks, selector preflight, tuning and late direction/
node-field validation order. This is not Core plan compilation or the full native
runtime grant. The captured snapshot/assets and later IR/plan/voice pins remain
independent retained owners with no sharing credit when the full grant is composed.

The Core PreparedSample storage quote counts actual scalar-buffer capacity and
retained Arc slice storage separately. Extend the existing repository's two-atomic
Arc control-header layout with the actual f32 slice Layout and padding; verify
against the installed standard-library source and independent public-constructor
allocation measurements. This is the supported toolchain's layout accounting,
not a new stable standard-library ABI claim. The ordinary Arc conversion remains
its existing infallible standard-library allocation; do not claim fallible OOM
recovery or add unsafe allocation code. Validate the layout before conversion,
price staging and shared PCM while both coexist, and preserve the original empty,
ragged, length, finite-value and digest laws. Keep existing prepared_bytes report
semantics; the new storage quote/accessor is separate. PreparedSample's stored
representation and size stay unchanged; input capacity is quoted during construction
and is not retained as a new field. Constructor input buffering
and allocator metadata are not silently folded into that old report field.

SamplerResourceBank keeps its allocation-free capture constructor. Replace its
BTreeMap cache with an exact sorted AssetId/SampleRef array and reserve sample/cache
candidate arrays at the full captured sampling-definition count, not old length
plus an incremental batch. Distinct reachable
PCM identities cannot exceed that count. Per-map staged asset references, source
leases, zones and decoded headers use exact fallible arrays bounded by zone count.
Assign new SampleRefs in original first-appearance order and keep sorted cache
lookup/replacement meaning. Decode one exact f32 buffer at a time, validate its
granted capacity before fill and convert with the ordinary PreparedSample path.
No retained buffer may grow implicitly.

All new cache state is prepared in a separate candidate. After the original map,
zone, selector, tuning, PCM and node checks, clone existing immutable sample handles
into fixed candidate headers, move decoded samples, and merge staged AssetIds
through bounded insertion. Check every capacity before mutating an accepted bank.
Only a complete candidate replaces samples/cache/used together; no fallible work
follows the first replacement, and old headers are destroyed cold. A failed first
or later preparation preserves entries, SampleRefs, payload total and existing
bank capacities. Reused PCM is not decoded or copied into a second payload.
Candidate/old header overlap and independently retained PCM handles are separate
logical charges even where the allocator physically shares the PCM.

SamplerBankStorageQuote reads borrowed captured map/sample/asset metadata without
leasing, decoding, executing a source or issuing identities. Count all bank and
per-map array Layouts, retained decoded PCM, source-lease header/payload charges,
new Arc PCM and the largest simultaneously staged scalar buffer. It may count
all zone references conservatively rather than deduplicating in the quote. Missing
or incompatible references acquire no earlier semantic validation point; actual
preparation still refuses them before any unpriced successful decode. Add complete
old-PCM handle charges for candidate overlap; source snapshot ownership stays a
separate required charge. Publish current bank/returned map backing accessors and
make the component's new-allocation versus inherited/logical-retention scope clear.
No whole native compiler peak is compared with this partial quote.

Falsifiers are allocating quotation or source leasing while counting, an unlisted
bank/staging/Arc owner, changed first error or PCM/digest/zone/SampleRef law, implicit
growth or excess grant, successful payload-limit reinterpretation, new copies of
cached PCM, partial cache mutation on refusal, actual construction/retention above
its stated component quote, or leaked failed arrays. Freeze ea7c476a's sample
constructor and bank preparation with declared import/caller/type/visibility
adapters. Compare cold and warm/shared/aliased maps, successive new PCM, semantic
and allocation failures, both channel layouts and actual native rendered graphs.
Measure public PCM construction separately from bank/array construction with
inherited deallocation and logical shared-owner charges identified. Semantic parity is
checked with adequate allocation; new typed reservation failures may precede the
old semantic diagnostic and receive separate fault/cleanup witnesses. Fault every
fallible array path; preserve the existing Arc OOM limitation explicitly. Run the
core/evidence gate and bounded design/code/evidence reads; boundary repairs receive
focused rereads. False bounds, behavior changes and contract holes block acceptance;
optional detail does not. Core compiler and remaining preparation owners, complete
native grant, actual combined-host/private PCM qualification, recording replace/
recovery, jobs/adapters and all 10C–10E obligations remain required; no phase exit.

## Borrowed compiler port and control metadata

Remove transient descriptor-owned port/control Vecs from native and Script
metadata inspection before composing the full compiler storage grant. A descriptor
is a borrowed immutable view, not a new retained plan owner. Native declarations
borrow their static tables. Script descriptors generate identical value records
from their existing immutable program: output first, signal inputs in the same
filtered input order with the same port numbering, and controls in parameter
order with installed initial values and the existing fallback index laws. Keep
kernel, in-place and note-control meanings unchanged. Preserve the public owned
port-discovery convenience APIs by collecting only when explicitly requested;
compiler validation, binding checks, logical lookup and other metadata consumers
use the borrowed view directly.

Use one small value iterator over borrowed tables or a Script generator. Iteration
must scan each Script input once, skip non-signal inputs and retain the filtered
signal index independently of raw input position. Do not replace the old linear
scan with repeated nth lookups. Creating, copying, iterating and dropping a view
must allocate nothing, issue no identity, execute no program and lease no asset.
The view borrows its program for its whole lifetime; it cannot outlive or mutate
that owner. Count no new heap backing for the view itself. Its inline iterator
state and already retained program/declaration storage remain separate owners.
Existing compiler/index/plan arrays, producer programs, diagnostics, latency,
arena and preparation buffers still require complete counting and reservation.
This change supplies no whole-compiler bound or phase exit.

Falsifiers are any metadata allocation, changed descriptor/kernel/control/port
value or order, changed public discovery result, repeated input scanning within
one traversal, changed Script default/initial separation, binding error/order,
compiled plan records or rendered audio. Freeze the parent descriptor producers
and Script descriptor body with declared import/caller/representation adapters;
compare values across every native kind and Script domain, mixed signal and
non-signal inputs and authored parameters. Independently measure actual metadata
reads with the existing safe allocation guards, including public logical lookup
and Script binding paths. Existing owned discovery may allocate and makes no new
zero-allocation promise. Run the core/evidence gate and bounded code/evidence
reviews. A false claim, contradiction or contract hole blocks acceptance;
optional detail does not. Complete the remaining Phase 10B work and stop before
10C–10E under the user's 2026-10-29 session stopping instruction.

## Structural validation index and traversal storage

Bound the complete standalone structural-validation pass, including its returned
Validated arrays. It remains a component of Core compilation: preflight/resource
reports, latency, lowering, arena, prepared kernels and producer programs remain
independent required owners. Expose the existing cold structural validate operation
for public independent component allocation witnesses; it does not admit a plan
or replace compile's report-bearing outcome. Compile preserves the new Copy typed
layout/allocation/capacity cause through its existing validation refusal path and
still returns its preflight report. No profile/payload limit changes meaning.

Quote checked Layouts without allocation from node, edge, modulation, producer
and Script counts. Reserve exact fallible buffers, reject nonempty or excess
grants before filling, and check every insertion. Metadata views borrow their
original graph/program owners and carry no nested heap backing. All outgoing,
incoming and modulation records use flat arrays; identity lookup uses sorted
NodeId/original-position records. Preserve successor order by source, target
node/port and original cable position; modulation ties preserve original input
position and remain after cables in the traversal. Use unstable allocation-free
sort with explicit tie keys rather than hidden stable-sort workspace.

Aggregate authored holds in a zero-filled array indexed only after the original
producer-reference/compiled checks. Keep the original producer-rule pass before
that allocation. Cable checks, node/scope rules, mixer, modulation, fan-in,
feedback, traversal and required-output checks retain their ordered passes.
Resource refusals are distinct and may precede later semantic errors; semantic
parity comparisons use adequate allocation. Invalid input is never rewritten.

Mixer strip and bus-entry arrays sort by scope and original node position;
sends retain node-input order. Check duplicate strips in scope order, then each
entry scope's duplicate/missing strip, then missing bus entries, then sends.
First source behind a port comes from the first original cable. Reuse incoming
and outgoing indexes for source selection, fan-in and send cable counts; do not
introduce scans proportional to nodes times edges. Fan-in reports the first
original edge's conflicting destination and that destination's first two edges,
with the original saturating count and summed-port exemption.

Depth-first roots use the sorted identity index. Preallocate node-count marks,
order and explicit stack, plus node-count temporary cycle records only where
Scripts exist. At most one active stack frame per node is retained. Preserve
cable-before-modulation visitation, original successor ties, delayed-feedback
write exemption, first closing edge and exact Script cycle segment/diagnostic.
Required-output selection counts borrowed nodes and allocates at most one
warning only at its original warning point. Returned conversion/order/warning
capacities are priced separately from temporary workspace. The construction
bound may sum nonoverlapping phases conservatively; it is not a whole compiler
peak. Graph/snapshot/assets and inline headers remain separate owners.

Falsifiers are an allocating quote, unlisted successful backing, implicit growth,
accepted excess capacity, changed first semantic error, scope/tap/fan-in choice,
cycle segment, identity schedule, conversion/warning order, actual component peak
or retention above its quote, leaked failed buffers, or a lost typed cause/report.
Freeze 2459ac82's complete validation production body with declared import,
caller and result-record adapters; retain original maps, nested adjacency, stable
sorts and walks. Compare complete results/errors over generated graphs, shuffled
node/cable identities, competing cycles, mixer and producer conflicts and Script
bindings. Fault every actual reservation and reconcile failure deallocation.
Independently measure the actual public validator and retained accessors with
existing safe allocation counters. Run core/evidence gates and bounded design,
code and evidence reads; boundary-sensitive repairs receive focused rereads.
A false claim, contradiction or contract hole blocks; optional detail does not.
Complete remaining Phase 10B work and then stop; do not begin 10C–10E.

## Latency and arena backing, with safe private-component measurements

Bound latency analysis and arena assignment together before composing remaining
Core report/lowering/preparation/producer storage into the native grant. Keep
latency arithmetic, compensation policy, report length-based prepared_bytes and
compiled audio unchanged. Arena reuse, first-fit/coalescing, inclusive lifetimes,
in-place width/tap rules, physical-slot identity and the private NoReuse control
remain unchanged. No whole compiler/native grant or phase exit is supplied.

Measure private production operations without publishing the arena's unsupported
NoReuse mode or adding test-only production entry points. Export the arithmetic
ArenaStorageQuote through common preparation storage; assignment and NoReuse
remain private. Remove the library test
binary's custom unsafe global allocator and use the already declared development
allocation-counter dependency through a safe harness wrapper. Preserve counting
before the first render call and detection of both allocations and inherited
frees. Its zero-event law is unchanged; fixed allocation/free pairs still count
twice. The dependency's default reallocation counts an allocation plus a free,
so positive event counts across reallocation change. No
shipping allocator or dependency edge changes. Catch a closure panic inside the
measurement and resume it only after the library's measurement stack unwinds;
retain the existing prohibition on nesting. Check empty reads, alloc/free,
inherited free, resize overlap/net bytes and panic-followed-by-clean measurement.
This is Rust requested backing, not allocator overhead, RSS or CPU timing.

Latency uses a sorted identity/original-position index, flat incoming records
ordered by target and original cable position, and node-position path slots.
Exclude Event cables and cables entering FeedbackDelay at the original point.
Preserve processing order, skipped unknown order entries, source path lookup,
earliest/latest and skew arithmetic, compensation instance/history accounting,
modulation latency refusal and output plus quantum overflow. The supplied order
is structural validation's unique topological order. Repeated private order
entries cannot cause unbounded growth: capacity refusal is explicit. Keep the
history range check and its saturation meaning. Reserve bounded feedback, path
and edge outputs; sort identities without allocation. Remove shrinking copies,
price actual capacities separately, and leave prepared_bytes report meaning as
its existing length-based attribution. Graph/program owners and later report/
plan copies remain separate charges.

Arena reads use inline MAX_INPUTS access records rather than a Vec per operation,
with original flattened first-input meaning. Reserve virtual-buffer-count ranges,
parent links, chain indexes/counts, chain headers, ordering, free holes, in-flight
heap, regions and mapping. First form the same chains in original virtual-buffer
order and count each chain's members; reserve each member Vec exactly before a
second fill pass. Total member entries equal the virtual count, including the
NoReuse path. Header Layouts include their inline Vec fields. Sort chains by
first/last and original chain index so the old stable tie rule is explicit.
Heap entries retain their original end/offset/length ordering and never exceed
chain count. Reserve/check the heap's actual Vec capacity before conversion and
before every push. Free holes and distinct regions cannot exceed chain count;
check insertion before filling, including the transient pre-coalescing hole.
Preserve zero/missing-width and out-of-range-operation behavior where the old
private operation handled it without growth. No new silent input coercion.

The debug overlap sweep also uses bounded ordering/live arrays and returns chain
indices/references instead of allocating to clone chain members. Its structural
assertion remains active in debug assignment. Keep the check testable in release
tests without leaking debug-only symbols into production release. Arena failure
propagates through fallible lowering to CompileError and the existing estimated
preflight report; no incomplete assignment is rewritten or installed. Rebuild
warnings from the immutable Script/validation findings and the returned preflight
scan; do not retain conversion findings from incomplete lowering or lose matching
advisory overruns. Copy used regions into exact retained storage fallibly before
handoff where the scratch grant is larger than its used length. Price that copy
while the original grant coexists. Do not retain the maximum region scratch grant
inside the plan. Other
preparation failures retain their ordinary semantic priority with adequate
allocation. Returned assignments expose actual backing internally; the plan's
retained regions remain distinct from temporary mapping/chains/members.

Quotes use checked Layout/count/byte arithmetic before allocation, inspect actual
exact grants and reject insertion growth. Include all phase overlap conservatively,
including debug workspace where assignment executes it. Count node/edge/feedback
metadata for latency and virtual buffers for arena; immutable ops, widths, taps,
graph/programs, inline headers, future clones and surrounding compiler storage
stay separate. Falsifiers are an unlisted backing, allocating quotation, accepted
excess capacity, changed latency/refusal/assignment/member/slot/region meaning,
aliasing or audio difference, peak/retention above quote, leaked failed backing,
unsafe code introduced, lost panic cleanup or a measurement that misses frees.
Freeze ee5eab7a latency and arena production algorithms with declared import,
caller/visibility/result adapters, retaining their original maps, heaps, nested
members and walk order. Compare full records under both policies, mixed widths,
taps, disconnected inputs, feedback, compensation, competing ties and actual
compiled schedules. Fault every reservation; independently measure real private
operations via the safe byte counter and separately reconcile inherited owners.
Run core/evidence gates and explicit Core release arena tests, with design/code/
evidence reads and focused boundary repair rereads. A false claim, contradiction
or contract hole blocks; optional detail does not. Finish remaining 10B then stop;
10C–10E remain outside the session.

## Compiler report envelope and latency-copy storage

Compiler-created resource reports have exactly ResourceField::COUNT rows in the
existing order and at most two named latency contributors. Store those fixed
parts inline. The general public ResourceReport constructor still accepts any
caller-owned row sequence, and LatencyAccounting's public builder still records
arbitrary contributor sequences in order; that separate custom-report storage
is not a compiler reservation. Use private inline/dynamic representations with
slice access so existing custom reports, partial-row controls and duplicate
contributor behavior retain their meaning. Derived equality must compare the
observable slices and paths, not representation or unused inline slots. No
persisted meaning or shipping edge changes.

Compiler report construction uses an inline row array with exhaustive field
mapping, and an inline carry/path contributor pair. Do not allocate a temporary
row Vec or contributor Vec. Replace the compiler's infallible PathLatencies
clone with three checked exact reserves/copies of feedback/path/edge lengths,
preserving all scalar metadata. Quote those backing Layouts without allocation;
compare actual capacities separately from the historical prepared_bytes field.
The copy quote prices one report copy. During the final copy, the original
analyzed paths, the analyzed preflight copy and the new exact copy coexist: a
composed compiler peak must sum all three grants, plus their owning inline
headers. The original and each copy retain separate ownership.

The first estimated preflight, without path analysis or its compensation charges,
exists before any copy. If the analyzed-preflight copy fails, return this initial
report with the typed Report-stage storage error. Rescan its advisory rows after
retaining AudioScriptWork only; do not add validation warnings at this site,
matching the adjacent analysis-failure/preflight-refusal branches. The returned
initial estimate is explicitly less informed; latency.paths None means analysis
is unavailable to that report, including report storage refusal, not necessarily
that analysis never succeeded. Update that accessor documentation. This new
resource refusal is distinct from adequately reserved analyzed-preflight refusals,
which still return paths and full compensation charges.

After lowering, a failed exact-report copy returns the retained analyzed preflight
with its paths and compensation charges. Keep AudioScriptWork, validation warnings
and the advisory scan of that preflight, dropping incomplete conversion warnings.
An existing lowered.fault wins over the copy storage error, preserving the ordinary
semantic-fault authority. Otherwise return the typed Report-stage storage error.
Never publish a partial exact report. Do not silently drop latency paths from an
adequately reserved report. Ordinary adequately reserved reports,
first semantic errors, quantities, contributions, estimation and warning ordering
remain identical to the parent.

This component covers fixed compiler report storage and its direct latency copy.
The existing topology/resource arithmetic helpers, their transitive scratch,
compiler warning arrays, lowerer/prepared kernels/producer programs, caller report
clones and complete native grant remain separately required. Inline headers are
charged by their actual owning type sizes when composing that grant; this does
not reclassify inline bytes as a heap allocation. No whole report-construction
allocation-free claim or phase exit follows.

Falsifiers are an extra fixed-envelope allocation, different complete rows or
contributors/paths/errors/warnings under adequate allocation, representation-
dependent equality, an unquoted latency-copy backing, accepted excess grants,
leaked failed copies, loss of the estimated report, a storage refusal hiding
lowered.fault, or mismatching warnings on copy refusal. Freeze the parent row/script
formulas and compare full outputs;
measure production envelope/copy operations with the safe counter, fault each
positive copy reservation through first success, test custom arbitrary rows and
duplicate contributors, and exercise both preflight and post-lowering failures.
Run core/evidence gates plus fresh bounded design, code and semantic evidence
reads; focused rereads cover boundary repairs. Finish all 10B then stop, without
starting 10C-E.

## Immutable IR resource analysis and report arithmetic

Remove the remaining report arithmetic's transient maps/vectors together by
constructing one bounded resource analysis at the end of GraphIrBuilder::build.
GraphIr is immutable after construction. Existing structural/resource checks,
Script normalization, sample/zone validation and modulation prepass finish first,
in their parent order. Then fallible analysis completes before returning the
GraphIr. Failure returns IrError::Storage through the existing native IrStorage
fault; no partial graph or successful compile is published. Compile still accepts
a complete GraphIr and returns its report-bearing outcome. Default/empty graphs
have the equivalent empty analysis without allocation. No new persisted meaning,
shipping dependency, feature/configuration or unsafe edge.

Retain fixed node-identity/original-position entries, original-position island
labels, first-encounter island summaries and ascending unique voice-sum sources.
Use binary identity lookup and the original union-find law: only equal-scope edge
and modulation endpoints join; the smaller original node position is the root.
A dedicated NoteIsland type keeps these ephemeral labels distinct from node IDs;
retain the parent's documented u32 saturation, including summary merging at that
sentinel, rather than silently widening its meaning. These labels are not
persistent authored identities. The borrowed island view must preserve get's
missing-node behavior and values. Use it in magnitude binding and sampler
preparation without a fresh map. Borrow the voice-sum slice in lowering and
steal expansion. Resource queries and default graph behavior allocate nothing.

One cold analysis computes exact tuning/sample byte attribution by content,
playable-island magnitudes, sample-positioned modulation rows, peak fan-out and
its original sorted-port tie, maximum sends per scope, reached mono output and
input expansion records. Preserve references even for missing scope tunings,
first-node summary order, note/playability and FirstMatch source magnitudes,
rate-independent voice multiplicities, source-port Mono fallback, exact per-port
widening/fan-in counts, stealing's one-voice sum, and every saturation law. The
report's existing length/payload quantities and first-error priority with adequate
allocation remain unchanged. Rate-dependent node history/tail and simple node/
program scans may stay borrowed and allocation-free. Do not introduce per-node
edge scans or quadratic graph walks. Existing content-equality deduplication
semantics remain; do not replace them with digest-only identity.

Reserve all retained arrays against node count and each scratch array against
its metadata bound before filling: node parents and island-to-summary positions,
distinct tuning/sample indices, sorted edge/modulation fan-out ports, modulation
targets, send scopes, per-input cable records and boundary voice-source candidates.
Include every Layout and checked sum without allocation. Reject excessive exact
grants and insertion growth. Extend IrBuildStorageQuote/IrStorageQuote construction
and retained bounds and actual backing accessors, so the existing native graph
quote automatically composes the new storage. Old build workspace, incoming IR
and new analysis scratch/retention coexist and must all be priced. Growing caller
input assembly and nested leases remain separate; this is not a whole compiler or
native grant. Analysis failure drops partial new buffers without losing caller
resources. No global mutable cache or shared mutable ownership.

GraphIr equality and Debug describe its authored/normalized contents, not the
private derived cache. Preserve the general API's observable graph semantics.
Adapt the old IR builder oracle only to initialize the new derived field after
its unchanged original checks; the analysis itself must have independent parent
oracles. Freeze parent 97448fd7 resource/topology algorithms and compiler expansion/
send/source counters with name/import adapters only. Compare every scalar, full
island labels/summaries and ordered sources against those algorithms, and verify
binary lookup against the original node scan. Keep existing whole-report and
render/control fixtures. Measure quote/query nonallocation, complete actual peak/
retention and every positive analysis reservation through first success, including
nested sample/tuning inputs. Preserve default, fixed/growing, reordered, cyclic,
modulated, disconnected and multi-island graphs and native construction bounds.

Eliminate the report's temporary producer-range array with typed borrowed iterator
consumption through scratch/identity accounting; preserve separate u32 control
and u64 identity saturation and per-producer span charges. Update all local
consumers cleanly. The existing forbidden FirstMatch trigger refusal is a separate
explicit behavior repair in this scope: scan the initial report's advisory rows
before returning the same sampler semantic error, matching structural/latency
refusals. Do not change the error priority or add validation warnings at that site.
Add an actual forbidden-trigger plus exceeded-advisory witness.

Falsifiers are a changed ordinary graph/refusal/quantity/contributor/ordering or
audio result, stale/incorrect cached metadata, resource errors escaping as success,
allocating queries/quotes, unlisted backing or retained bytes above its quote,
accepted excess capacity, leaked failed buffers, or sampler refusal missing the
matching advisory. Independent design consultation must resolve the cache's
failure boundary and ownership composition before implementation. Run core and
evidence gates, actual native graph-bound controls and independent code/evidence
reads, with focused rereads for boundary repairs. Complete all 10B then stop;
10C-E remain outside this session.

## Post-lowering plan, Script and producer preparation

Bound the non-warning allocation tail after successful lowering, plus the producer
runtime's own two arrays. Lowerer/warning and other renderer storage remain open;
this component supplies no whole compiler/native/renderer grant or phase exit.
PreparedNode records are inline Copy values; PreparedTuning's table is inline.
Their outer lowerer arrays remain separate. Sampler-bank preparation retains its
existing separate bounds. No persisted/wire meaning, manifest/shipping edge,
feature/build configuration or unsafe change.

Lowered.into_plan copies producer note/hold ranges and authored-source declarations
through exact checked reservations before assembling the plan. Preserve declaration
order, producer identity, compiled-producer selection and all moved existing plan
fields. On resource refusal return the existing exact report and typed preparation
error, dropping the uninstalled candidate cold; do not reconstruct a default plan.
Ordinary lowerer faults/profile refusals still win before this tail is attempted.

Reserve the prepared Script outer array exactly. For each Script, reserve its input
array and copy code/constants through exact fallible buffers using the existing
CompiledScript::new plus its original source/state counts. Preserve every input,
span-bearing binding error, signal numbering, initial sources, identity, domain,
seed and output meaning. Keep first binding-error order and stop at the first
failed Script. Install the complete array directly without shrinking copies.
Add a read-only CompiledScript layout accessor in synth_core for actual code/
constant capacities, using typed std::alloc::Layout values rather than an upstream
engine dependency. The compiled bytecode representation and execution do not change.
Price one Script header plus its three backings; original input programs remain
separately owned throughout. Cloned caller plans/programs stay outside this proof.

ProducerPrograms preparation borrows and sorts declaration references instead of
cloning every declaration upfront. Keep the original program-ID/node ordering,
duplicate refusal, per-entry slot resolution/validation, target claiming, first
semantic reason, internal-bound/clear-work arithmetic and downstream influence law.
Use unstable sorting only where keys are unique or duplicate keys are refused
before processing. Copy only accepted RuntimeParameterProgram entries fallibly,
without rerunning or changing their validated period/ID/bound/order. Preserve the
prepared slots and the first entry for each distinct target, with target indexes
sorted by stable target identity. Keep content/identity meanings unchanged.

Reserve fixed outer authored/internal records and borrowed reference indexes,
claimed targets, per-program slots/target scratch and retained declaration entries.
Downstream proof reuses two preallocated node-step-count arrays for affected nodes
and preceding (buffer,node) writers, clearing them between calls. Keep its original
last-preceding-writer and affected-membership algorithm; do not change it into a
buffer-range alias proof. Always reserve an exact retained target-index copy,
pricing both scratch and retained arrays during handoff, including when every
entry is a distinct target. Every Box
conversion must already have length equal to capacity; no hidden shrink/realloc.
Empty producer sets retain their original allocation-free fast path and semantic
influence restrictions are checked before materializing producer records.

ProducerRuntime preparation becomes fallible for authored event tallies and the
internal event arena. Copy its existing initial flags, counters and ordering; zero
sizes allocate nothing. PreparedRenderer::prepare_mixed propagates the same typed resource
cause and drops partial preparation rather than returning a partial runtime. The
other renderer owners remain unqualified by this component. Provide layout-only
count-based runtime quotes and actual backing inspection for later complete
native composition; execution remains allocation-free and unchanged.

A public PostLoweringStorageQuote composes note/hold/source copies, prepared Script
headers/inputs/code/constants and producer preparation. Take a typed scheduled-node
step bound supplied by the caller; the actual compiler tail uses its already built
operations, while later whole-compiler/native counting must supply a valid bound
without executing musical sources. Quote producer runtime separately because it
is allocated by renderer preparation. Check all Layout/count/byte sums before
allocation, actual exact grants and insertion bounds. Include borrowed declaration
indexes, proof workspaces, claimed slots, target scratch/retained copy overlap,
outer and nested retained owners. Existing Lowered/IR/report backing and inline
headers remain distinct charges; this is Rust backing, not RSS/allocator overhead.
Old report payload/length attribution and producer declaration_bytes keep their
meaning. Actual accessors must count capacities, including CompiledScript's actual
layouts, rather than infer physical backing from a historical report amount.

Falsifiers are a changed ordinary plan/Script/program/runtime value or semantic
error, changed target/slot or last-preceding-writer selection, allocating quotes, unlisted or
excess backing, lost typed report-bearing failure, leaked partial owners, hidden
shrinking, changed rendering or real-time allocation. Freeze parent 2dbf3658 tail,
Script and producer/proof algorithms with declared name/import/caller adapters;
compare complete records, scalars and first errors. Measure actual peak/retention,
fault every positive reservation through success and exercise outer/nested/target
handoffs and renderer propagation. Run core/evidence gates, producer/Script release
controls and independent design/code/evidence reads; boundary repairs get focused
rereads. Finish all 10B then stop; do not begin 10C-E.

## Scheduled input-binding owner

Bound each NodeStep input-binding backing before covering the remaining lowerer
arrays. At parent 7bb21a56, public NodeStep::new allocates Box<StepInputs>
infallibly; only the production lowerer and one repository-local arena test call
it. Make
that constructor return the existing typed PreparationStorageError under a named
Lowering stage and update both callers cleanly. No compatibility shim, persisted/
wire meaning, dependency edge, feature/build configuration or unsafe change.
This component supplies no whole-lowerer/compiler/native grant or 10B exit.

Keep exactly one StepInputs record in a private Box<[StepInputs; 1]>. Reserve and
fill an exact one-element Vec fallibly, convert it to a boxed slice without a
shrink, then use the stable checked boxed-slice-to-boxed-array conversion. Check
the layout, actual granted capacity and conversion length. The final owner stays
a thin pointer and keeps the same requested payload size/alignment as the old
Box<StepInputs>; this is not an allocator-overhead/RSS claim. The array length
statically proves every literal zero index in the field accessors is in bounds.
No existing execution body moves outside the static real-time checks and no
allowlist/scanner exception is added. Getter calls remain allocation-free,
lock-free and nonpanicking. Preserve logical Debug if necessary to keep existing
observations; derived clone remains an explicitly separate caller-owned copy.

Preserve every kernel, prepared/state/buffer identity, layout, input, in-place
flag, initial Unclassified role and resolve(&[]) call. Keep resolve, remap,
alias classification, ascending region/slot ordering and equality meanings.
NodeStep::input_bytes and historical report attribution keep their old meaning.
Provide an allocation-free typed count-based backing quote for later lowerer/
native composition plus actual owner inspection. The caller must bound every
scheduled Node step, including inserted helpers; this quote alone grants nothing
to the native compiler. There is no temporary second input backing at handoff.

Propagate construction failure through Lowering::schedule_into, schedule, widen,
lower_output and lower into the existing analysed-preflight refusal path. Do not
panic, drop a Result, substitute a silence step or return a partial plan. Existing
ordinary scheduling, source/instance contiguity, conversion-warning order and
semantic/refusal priority remain identical when reservations succeed. A storage
refusal before arena assignment uses the established preflight report/warning
rebuild; it must not invent an exact arena report. Existing unbounded arrays and
warning owners stay explicitly open. No audio execution semantics change.

Falsifiers are changed complete step/binding/remap values, changed output or
warning/refusal order without injected resource failure, altered logical Debug,
changed step/header or input payload size/alignment, an allocating quote, hidden
handoff allocation, excess/unlisted input backing, lost typed cause, leaked
candidate owners, false exact report, or real-time allocation/lock/panic. Freeze
parent 7bb21a56 constructor/resolve/remap/equality algorithms with explicit name,
visibility, enclosing-wrapper and boxed-array representation adapters. Compare
complete fields and read order over unpatched, aliased, mirrored, disjoint and
remapped regions, including maximum-width inputs. Fault the sole direct reserve
and every real compiler input-binding rank through first success; inspect actual
backing and constructor drop accounting. A one-shot fault control must disarm
immediately after its selected positive reservation, so a swallowed accumulate
error cannot hide behind a later sticky refusal. Existing sticky controls keep
their behavior. Both unused accumulate slots must propagate their Result before
discarding only the successful NodeSlot. Run the core/evidence gate, affected
release controls, and independent code/evidence reads. Consult a fresh design
reader on the boxed-array/static-accessor and report-failure boundaries before
implementation. False claims, contradictions and contract holes block; optional
detail does not. Complete all remaining 10B and then stop before 10C-E.

## Primary lowerer lookup storage

Bound the primary cold lookup owners in lower at parent 896a10d7: compensation,
incoming cable groups, conversions and the three NodeId-to-buffer/state/prepared
slot maps. Replace copied kind/scope maps with immutable borrowed IR queries and
the source-of map with the original first-authored-cable lookup at the output.
Voice-output/aligned nested maps, binder maps, routing-tag maps, other retained/
temporary arrays, warnings and the whole compiler/native grant remain open.
No 10B exit, shipping dependency, persisted/wire, feature/build or unsafe change.

Keep each scalar slot table as a fixed sorted vector of known stable NodeIds and
optional typed slot values. Validate exact grants, fill all known keys once and
sort unique IDs without allocating. Get returns the stored value by identity;
insert updates only a known key, with a typed refusal for an unexpected foreign
identity. Internal vector position is never a NodeId or an execution slot. Keep
last-value replacement and produce the same final ID-sorted authored-state rows.
An empty/zero-instance node keeps the old absent-value meaning. Preserve buffer,
state and prepared slot namespaces, original scheduling and first-node selection.

Use fixed sorted compensation/conversion records keyed by EdgeId. Preserve the
same nonzero compensation entries and validator-owned conversion values. Incoming
cables have one flat payload plus sorted target-port ranges; a temporary fixed
edge-row array orders payloads by source NodeId then EdgeId within each target
port. Group capacity may conservatively equal edge count; price actual capacities,
not used group length, and never shrink. Missing groups return the old empty
meaning. Check range arithmetic, construction and lookup bounds and surface any
invalid range as a typed error; do not hide corrupt metadata as an empty group.
Preserve first-authored source selection separately where the old source-of map
used or_insert; do not substitute the sorted first source for that rule.

A public layout-only quote prices the seven retained lookup arrays and incoming
sort scratch from typed node/edge/conversion/compensation counts, with a graph
adapter reading already available immutable validation/latency metadata. It
allocates and executes no musical source. Include all simultaneous scratch/live
backing; conservative construction/live bounds are not exact peak or RSS claims.
Actual inspection counts capacities. The lookup lifetime is within lowering;
these retained arrays are not declared CompiledPlan output ownership. Existing
IR/cache/analysis owners, caller inputs and later output/temporary arrays remain
separate charges. Borrowing kind/scope metadata must use the existing immutable
node index rather than introduce quadratic node scans.

Use a distinct LoweringLookup stage so its reservations do not consume the
scheduled-input owner's Lowering fault counter. Propagate every new allocation,
capacity and range failure through lower's existing analysed-preflight refusal
path, dropping partial lookup/candidate owners and rebuilding matching warnings.
No Result is discarded, no default/partial plan is returned, and successful
preparation preserves ordinary first errors and warnings. Keep all cable order,
modulation prepass, source/voice sums, compensation/conversion placement and
runtime identities; node reordering must not renumber a persisted reference.
The remaining unbounded owners stay named and unqualified.

Falsifiers are a changed lookup value, input/source tie order, slot/identity,
complete ordinary lowered plan or first semantic error; an allocating quote or
query/update, hidden growth/sort allocation, underquoted backing, leaked partial
owners, lost typed cause, false exact report or changed rendering. Freeze parent
lookup creation and whole lower/output/binder algorithms with explicit name,
visibility, import and enclosing-wrapper adapters and original HashMaps. Borrowed
argument carriers may keep the original output/binder bodies within the existing
argument lint limit; declare and mechanically audit those adapters. Compare
identity/value queries, replacement and ID-sorted consumption plus complete plans,
records and warnings on empty, reordered, sparse, conversion/compensation, Script,
feedback and voice/routing cases appropriate to this scope. Price and inspect
factory construction/live backings; fault every positive reservation in one-shot
and sticky modes through first success, then exercise the real compiler refusal
path and zero retained partial bytes after cold destruction. Run core/evidence,
relevant release/MSRV and independent design/code/evidence reads. A false claim,
contradiction or contract hole blocks; optional detail does not. Complete all 10B
then stop before 10C-E.


## Sample-reference selection storage

Bound the existing lowerer sample table without changing reachability, sample
content equality or plan-local slot identity. Check the complete old node/map/
zone walk and first reached IR representative against a frozen parent block;
compare complete ordinary lowered plans, faults and warnings with the parent
lowerer. References remain positional SampleRef identities under the existing
contract, not arbitrary node IDs. Do not alter persisted or payload-report meaning.

Reserve reference-count reach flags and slot resolutions and reached-reference
record capacity through a distinct SampleSelection storage stage. All positive
reservations and pushes must be checked; no shrink or hidden growth is allowed.
The record upper bound may include equal reached references; charge spare
capacity. Count quote arithmetic without allocation or PCM reads. Construction
includes overlapping flags/resolutions/records; retained record backing is a
separate term. Arc-cloned PCM still needs its existing source/backing custody;
record-array bounds never grant PCM, allocator overhead/RSS or the entire compiler.

Falsifiers are changed reached membership, first representative, slot order or
complete lowered records/first semantic fault/warnings; deep PCM copying,
allocating quotes, underquoted actual capacity/peak, swallowed typed failures or
leaked partial arrays/owners. Cover empty/unused/equal/distinct samples, repeated
zones, map order differing from reference order and unreached equal references.
Sweep every positive reservation in sticky/one-shot modes through first success,
including real compiler report-bearing refusal and no retained partial bytes.
Do not describe pre-clone refusal as a post-clone cleanup witness. Run the core
gate and relevant release/MSRV controls and obtain fresh code/evidence reads;
identify the same-family waiver if no qualifying different-family reader is
available. A false claim, contradiction or contract hole blocks acceptance;
optional detail does not. Remaining 10B owners stay open; stop before 10C-E.


## Note-magnitude binder storage

Bound the binder's parameter index, played-island scratch and magnitude/tuning
outputs, replacing copied scopes with borrowed immutable queries. Preserve the
old last-duplicate parameter key's value with a full-key sort and logarithmic
lookup; sorted position must never supply a slot or authored identity. Preserve
note-address ambiguity order, IR-order expansion, first semantic error, partial
arrays/ranges and full-content tuning deduplication. The private carrier may
change under the approved internal API break; no compatibility shim is required.

After the ambiguity pass accepts at most one played address per island, each
authored node/control can contribute at most once. Bound magnitude output by the
checked sum of all declared magnitude controls, not notes times controls. Bound
distinct tuning records by authored scope-tuning count; their table is inline,
not a nested Arc/Box owner. Reserve outputs after ambiguity checking. Charge spare
capacity, including empty/unplayed output. All pushes/reservations must be checked
at NoteBinding without hidden growth/shrink or an allocating sort. Quote parameter
and played scratch plus output overlap; price retained output capacities separately.
No allocator overhead/RSS, other owner or complete native grant follows.

Ordinary semantic faults retain partial output and fold behind an earlier node
fault as before. A new storage failure must instead abort lowering with its typed
cause and estimated report, never disappear behind the earlier fault. Frame and
review that precedence explicitly before implementation. Freeze the entire old
binder body with only declared input-carrier aliases and compare positive faults
and partial arrays/ranges as well as success. A whole old lowerer checks complete
cold plan/fault/warning parity; do not infer native rendering fidelity from it.

Falsifiers are changed ordering, slots, duplicate resolution, first ordinary
error/partial output; a failed unique-island magnitude bound, underquoted actual
capacity/peak, nested allocation in inline tuning clone, allocating quote/index
query, swallowed storage cause, exact report after incomplete arena or leaked
partial owner. Sweep every positive storage refusal in sticky/one-shot modes
through first success, including an earlier node fault and positively witnessed
post-conversion cleanup. Cover empty/unplayed/spare capacity and zero/overflow.
Run core and relevant release/MSRV controls plus fresh design/code/evidence reads;
identify the same-family waiver when no qualifying different-family reader is
available. False claims, contradictions or contract holes block acceptance;
optional detail does not. Remaining 10B stays open; stop before 10C-E.


## Channel, bus and send routing storage

Bound eight arrays: lower-walk channel records, bus-strip scratch and send-node
scratch; finalizer bus-entry index, bus records, channel-tag index, bus-tag index
and send records. Count authored Channel nodes in Channel and Bus scopes, either
send kind and Bus-scope Mix entries. Pushes are outside the instance loops and
occur at most once per validated authored node. Use exact fallible reservations
and checked pushes at Routing, without growth/shrink or an allocating sort.
Quote conservative construction overlap and retained channel/bus/send capacities
separately, including index ordinal/padding and partial-output spare capacity.
No allocator overhead/RSS or complete compiler/renderer/native grant follows.

Sort unique authored NodeIds without allocating, retaining the existing plan-local
ChannelId/BusId minting law. Missing bus entries must preserve later ID gaps;
physical output position is not identity. Replace maps with full-key/source-order
sorted arrays and last-equal logarithmic queries, preserving collection order and
last-wins keys. Source order is a typed sort tie, never a minted value. Keep the
first authored outgoing cable before bus resolution, not the first valid target.
Preserve channel pre/post flags and the unconditional post-fader bus tap.

Fold the first finalizer semantic fault behind the lowerer's earlier fault while
retaining its partial records. Storage errors instead abort immediately with a
typed cause and estimated report, including after an earlier node error. Freeze
the entire parent finalization block with declared enclosing wrappers and exact
format-only adaptations; compare malformed direct controls, complete ordinary/
semantic lowered plans and finite valid-fixture audio separately. Do not render
faulted cold plans or infer native application fidelity from finite fixtures.

Falsifiers are changed counts, ordering, minted IDs/gaps, slots, duplicate lookup,
first cable/tap, first ordinary error/partial output or positive audio bits;
allocating quotes/queries/sorts, hidden growth, unquoted ordinal/spare backing or
peak, swallowed storage causes, false exact reports or leaked partial owners.
Sweep eight positive reservation roles in sticky/one-shot modes through first
success, including the real compiler. Distinguish three pre-walk prefix ranks
from five post-walk suffix ranks; only the latter can witness post-conversion
cleanup and precedence past an already recorded node error. Cover empty, zero/
overflow and invalid index lengths. Run core/release/MSRV and fresh design/code/
evidence reads, naming the same-family waiver when no qualifying reader is
available. False claims, contradictions or contract holes block acceptance;
optional detail does not. Finish all 10B, then stop before 10C-E.


## Flat lowering metadata and traversal tables

Bound twelve arrays: parameter targets/addresses, tap targets/addresses, note
targets/addresses, instance/sum groups, walk order, tapped-index scratch and
sorted authored/nonvoice state rows. Count writable controls and static tap
specifications with checked instance multiplication for targets and once per
specification for addresses. Count playable notes once per descriptor-bearing
node, state rows by descriptor/nonvoice subset and walk order by authored nodes.
Never use saturated report counts to price physical layout. Keep the existing
arena-internal tapped-index representation and all row/slot/phase meanings.

Bound instance groups by authored voice nodes plus nonzero compensation edge
entries plus voice-boundary sum sources; sum groups use the last count alone.
Do not substitute runtime-expanded compensation_records for the edge count.
The first nonempty per-edge compensation group and first boundary sum each
contribute once. Charge conservative spare capacity, including a one-voice
nonstealing plan that does not need the reserved sum. Quote twelve-array
construction overlap and ten-array retained capacity separately, excluding
stack/allocator overhead/RSS and every other owner.

State construction may borrow the fixed sorted scalar lookup through a
nonallocating entries iterator. Its backing then overlaps both state arrays
until lowering returns; LoweringLookup's separate live quote must retain that
owner. Do not hide it in a tables-only measurement or infer a whole native grant.
Preserve actual IDs and slot values, old source-prefix order, tap order and
ascending authored/nonvoice order. Freeze all three parent collection blocks
with declared argument/return wrappers; compare complete parent lowered outputs
as well as helper values. Render only valid finite fixtures and qualify only
their observed audio, not native application fidelity.

Reserve eight initial arrays and order before walking. Tapped scratch is before
arena assignment; the last two state arrays are after private arena assignment/
rewrite. All new storage failures must propagate through the existing estimated
lower-error fallback, including after an earlier node fault, with its existing
preflight-refusal precedence. The last two ranks do not prove the arena never
ran. Sweep all twelve positive reservations in sticky/one-shot modes through
first success, with positive compensation/sum/tap/note presence. Only suffix
ranks can witness post-conversion cleanup and cause precedence past a node fault.
Measure peak/retained capacities and zero partial ownership after cold drop.

Falsifiers are changed metadata/instance/group counts, stored IDs/slots, ordering,
first ordinary error/partial plan, warnings or positive fixture audio; missing
borrowed-owner overlap, allocating queries/quotes/sorts, hidden growth/shrink,
unquoted spare backing, unchecked count/layout arithmetic, swallowed cause,
falsely exact report or leaked partial owner. Check zero/overflow/capacity and
Script metadata. Run core/release/MSRV and fresh design/code/evidence reads with
explicit same-family waivers when no qualifying reader is available. False
claims, contradictions and contract holes block acceptance; optional detail
does not. Finish all 10B, then stop before 10C-E.

## Lowerer schedule storage

Bound operations, prepared records, authored timing rows and virtual-buffer
widths before the walk. Charge their four capacities during construction and
the three retained arrays separately. Keep the existing NodeStep input box in
its own quote/stage, with a typed step limit preventing unpriced construction.
All other owners, headers and allocator overhead/RSS remain separate.

Count authored preparation once and state steps by runtime instances. Bound
widening and compensation by matching target ports and instances, including
feedback tail widening; sum-port work conservatively includes the first cable.
Count voice-boundary sum steps per voice and the first-copy width once. Count
writable modulation destinations per instance and feedback/output tail ops.
Every physical count/layout sum or product is checked. Borrow immutable metadata
without allocation. Conversions follow the validator's IR-edge subsequence;
latency identities are strictly sorted and cover eligible edges only. Event
edges and FeedbackDelay incoming edges intentionally omit latency rows. Accept
those omissions, reject missing eligible and extra/unknown/ineligible rows.

Reserve all four arrays before walking. Capacity guards cannot grow backing;
direct Node insertion must not bypass the typed step/input bound. Preserve
normal identities, slot/phase order, prepared sharing, warnings and first faults.
Freeze complete parent helpers and make the full old lowerer explicitly use
them, rather than sharing rewritten helpers. Failed private candidate counters
need not match; no partial result may escape. Prefix failure demonstrates no
walk, not post-conversion cleanup or precedence past an already recorded fault.

Falsifiers are changed successful records, slot/order/counter values, first
faults, warnings or finite positive fixture bits; allocating quotes, missing
input/array capacity, hidden growth, unguarded insertion, unchecked arithmetic,
false exact reports or retained failed owners. Sweep all four positive prefix
roles in sticky/one-shot modes through first success, including the real compiler.
Check zero/overflow, metadata mismatch and intentional omissions, capacity/step
limits and later input-box failure. The physical record replay qualifies only
the scoped arrays and boxes, not full compiler peak or native fidelity. Run
core/release/MSRV and fresh design/code/evidence reads, naming any same-family
waiver. False claims, contradictions or contract holes block acceptance;
optional detail does not. Finish all 10B, then stop before 10C-E.

## Modulation work storage

Bound deferred PlanOps and reusable borrowed landing references before walking.
Count all IR modulations for reference capacity and every writable matching
target control occurrence times runtime instances for deferred destinations
outside the source dependency closure. Preserve duplicate declarations if any.
Check physical count/layout arithmetic; quote both overlapping full capacities
without allocating or executing nodes. Drop landing scratch after the walk,
before note binding; consume deferred storage at the original prepass splice.
Neither array is retained. Other compiler owners, borrowed IR, headers/cursors
and allocator overhead/RSS remain separate.

Remove the own-modulations Vec by direct insertion into the separately quoted
schedule array. An inline cursor starts at the exact old computed splice point
before the control loop, including its saturation policy. Preserve that point
rather than relying on an informal last-instance comment. The intervening
parameter/address/routing work must not mutate operations. Checked cursor
arithmetic and guarded insertion advance the cursor only on success. No partial
candidate may escape; private failure mutation timing need not match.

Selection preserves IR order/multiplicity with one scan per control and a fixed
reference array. Retain the complete landing length and original positions for
the composition-final flag, even when an unavailable source is skipped. Compare
the unchanged frozen complete old lowerer and a direct old late-splice control.
Render only valid finite fixtures; a unit skipped-source driver does not claim
native behavior for invalid graphs.

Falsifiers are changed positions, prepass, row order/depth/final flags, first
faults, warnings or finite positive fixture bits; allocating quotes/selection/
insertion, hidden growth, unquoted capacity/lifetime overlap, unchecked physical
arithmetic, swallowed typed cause, false exact reports or retained failed owners.
Sweep both positive prefix ranks in sticky/one-shot modes through first success,
including real compiler reports and cold drop. Prefix absence does not prove
post-conversion cleanup or precedence past an earlier recorded node fault. Check
zero/overflow, undersized arrays and index/cursor failures. Run core/release/MSRV
and fresh design/code/evidence reads with explicit same-family waivers when no
qualifying reader is available. False claims, contradictions or contract holes
block acceptance; optional detail does not. Finish all 10B, then stop before 10C-E.

## Compiler warning backing and failure visibility

Bound one warning array for compilation and the returned outcome. Count Script
programs, output nodes, advisory fields, internal-clear warning presence and
conservative conversion sites. Pay matching input declaration occurrences times
instances in both resolution passes, plus feedback tail widening; descriptorless
outputs may conservatively pay both passes. Check count/layout/byte arithmetic
without allocation or DSP. Charge the full retained capacity and spare separately
from headers, inline failure state and all other compiler/plan owners. Remove
implicit infallible outcome cloning at the unstable Rust boundary.

Record collection failure explicitly in a sticky inline typed marker, destroying
partial backing cold. Cleanup must not erase it; subsequent collection must not
allocate replacement storage or imply complete findings. The public warning
slice must show incompleteness. Every outcome passes a private constructor that
keeps an established primary refusal or destroys an otherwise successful plan
and refuses for warning storage. No incomplete collection may admit a plan.

Run necessary structural/path/preflight checks before the early failure check.
Errors already established by that executed path keep priority with the marker
visible. Warning factory failure precedes unexamined node faults and exact-only
report limits, and must not issue a plan ID or prepare DSP to discover them.
Later capacity failure may continue private cold work before the outcome veto;
do not conflate these timings. HOST-INV-006 and every advisory continuation/detail
promise must name diagnostic backing failure separately from advisory exceedance.
No advisory field becomes an admission-checked budget through this exception.

Freeze complete parent compiler/scan/post-lowering warning algorithms with
declared name/visibility/import/local-Vec-outcome adapters; retain unchanged old
lowerer/helpers. Compare reports, warning order/multiplicity, plans, primary
errors and Debug. Positively witness all ordinary warning classes and exhaustive
variant/advisory-field inventory. Render valid producer plans through their
mixed owner, rather than an offline helper that refuses them; both vectors must
be finite and bit-equal, with positive samples. No invalid fixture may be used
as a vacuous warning or fidelity witness.

Falsifiers are hidden or erased collection failure, unknown later errors claimed
preserved, admitted incomplete diagnostics, false report exactness, changed normal
results, allocating count/mutation after reservation, hidden growth, unquoted
spare or leaked partial ownership. Sweep the one positive factory rank in both
modes through success, including real compiler structural/preflight priority,
node/exact-limit precedence and zero issue counters. Check late capacity veto,
cleanup, zero/layout/count overflow and other storage refusals. Run core/release/
MSRV and fresh design/code/evidence reads with explicit same-family waivers when
no qualifying reader is available. False claims, contradictions or contract holes
block acceptance; optional detail does not. Finish all 10B, then stop before 10C-E.

## Flat lowerer input/output work

Replace the remaining voice/aligned maps and nested source/buffer/bound/summed/
resolved/output/sums work with eight fixed flat arrays. Count voice identity
rows and their instance payload, known compensated edge rows and target-instance
payload, maximum-instance source pairs, bound rows, additional buffers and
outputs. Count every matching input declaration occurrence, including One and
FeedbackDelay ports and declarations beyond MAX_INPUTS. Price all simultaneous
full capacities with checked arithmetic; borrow metadata without allocation or
DSP. Strict latency order and known nonzero compensation are checked here;
complete eligible zero-row coverage belongs to the preceding schedule pass.

Keep identities distinct from physical positions. Voice fixed segments preserve
last-value, shorter and Some(empty) behavior. Aligned rows are keyed by target
and edge, with active-target lookup and reset of only that target's group.
Different keys own distinct fixed segments. Publish compacted buffer lengths
only on writer finish; unfinished rows stay absent. Preserve the old compacted
get(instance) behavior and repeated-edge last value, rather than repairing cold
missing-source quirks while claiming parity. Placeholder cells must not escape.

Reset first/additional resolution for each port; each instance's summed span
covers all its ports. Preserve aligned-hit continue before the One-port break.
Resolve all instances before scheduling authored steps contiguously, then run
accumulates by checked bound/output pairs in old instance/cable order. Keep
outputs through later sums/modulation/taps and drop all eight owners after the
walk, before note binding. They retain no backing in the plan. Existing schedule,
input boxes and all other owners remain separate; no whole native grant follows
from a scratch-only physical measurement.

Falsifiers are changed ID/value/replacement/empty semantics, stale active reads,
leaked unpublished cells, compacted holes, group membership, port/instance/cable/
step/prepass order, contiguity, faults, warnings or finite positive fixture bits;
allocating quote/query/sort/fill after reservation, hidden growth, missing spare/
lifetime backing, unchecked range/layout/counts, swallowed typed causes, falsely
exact reports or retained failed owners. Sweep eight positive prefix ranks in
sticky/one-shot modes through first success with real compiler typed refusals
and cold drop. Prefix absence is not post-conversion cleanup or precedence past
an already recorded node fault. Check zero/overflow, known/unknown identities,
replacement/reset/uncommitted writers, ranges and undersized arrays. Preserve
the unchanged complete old lowerer and helper references. Run core/release/MSRV
and fresh design/code/evidence reads with explicit same-family waivers when no
qualifying reader is available. False claims, contradictions or contract holes
block acceptance; optional detail does not. Finish all 10B, then stop before 10C-E.

## Renderer construction storage

Cover every array allocated by PreparedRenderer::prepare_mixed, including each
scheduled history payload, plus composition of the existing live-registry and
producer-runtime backing quotes. The input Arc<CompiledPlan>, its allocation,
plan/sampler/PCM/source owners, mixed-partition ownership attached later, inline
renderer/header bytes, allocator overhead/RSS and subsequent snapshots/copies
remain separately charged. This is not the full native runtime grant.

Count using only the borrowed compiled plan, without allocation, identity
issuance, node-state initialization or DSP. Check every count, product, sum and
Layout before constructing renderer arrays. Preserve the existing successful
capacity formulas, sample-positioned expansion, per-record ramp grouping and
voice Script seeds. Reject unrepresentable counts with a typed storage error;
never turn overflow into a smaller admitted renderer. Compose actual registry
and producer bounds with the local backing bound. Retained backing includes
all capacity; construction additionally pays both per-record scratch tables.
Sum scratch conservatively instead of assuming favorable destruction timing.

Reserve each array once with exact fallible capacity and fill without growth.
Keep history's existing Box slice owners: convert only a full exact-capacity
Vec, so conversion cannot shrink or allocate. Empty owners allocate nothing.
A partial failure destroys all previously constructed owners cold; the caller's
borrowed plan remains valid, and a separate renderer over it continues sounding.
The hot path, transfer ownership and history representation stay unchanged.
Preserve existing successful reports and the earlier maximum-block validation;
new storage/layout refusal can precede later registry/producer allocation
failure, with the stage and role retained. No candidate is published on refusal.

Freeze the entire parent prepare_mixed body with only the associated function
name changed. Compare all renderer fields/initial state and finite, bit-equal,
positive rendered audio for mono/stereo, stateless/stateful history, voice ramps,
Scripts and actual producer plans. Positively exercise each nonempty role and
record the complete role/rank inventory. Measure actual constructor peak and
retained allocations against the quote with the input plan allocated outside
measurement; no Arc allocation is credited. Sweep every renderer reservation
rank in sticky and one-shot modes through first success, check typed role,
partial cleanup, unchanged caller plan, zero/extreme layouts and allocation-free
quotes. Check separate identity and producer failures too. Ordinary full-suite
mixed/continuation/partition tests remain required; no unsupported producer
render helper may supply a vacuous fidelity witness.

Falsifiers are an allocating quote, unquoted owner/capacity/overlap, changed
normal renderer/audio, infallible construction/growth, erased typed refusal,
leaked partial ownership or a failed preparation affecting old sound. Core,
release/MSRV controls and fresh design/code/evidence reads cover this scope;
use the declared same-family waiver only when no qualifying reader is available.
A false claim, contradiction or contract hole blocks acceptance, optional detail
does not. Finish all 10B, then stop before 10C-E.

## Whole Core compilation storage quote

Compose one allocation-free quote over a borrowed immutable GraphIr before
structural validation, latency analysis, identity issuance or DSP preparation.
This is the engine compiler's construction/returned-outcome backing, not the
native snapshot-to-IR construction or the native program/runtime ledger grant.
The latter still needs a pre-IR consumer derived from the actual queued snapshot,
plus graph/source/lease/program/header and later host-preparation composition.
An already constructed IR is not evidence of reservation before native buffers.

Derive conservative ceilings without running allocating analysis: every cable
may convert, and every latency-eligible cable may need compensation. Count input
and writable-control declaration occurrences, target instances, summed ports,
feedback tails, authored nodes, voice boundaries, modulation landings and all
binding multiplicities. Include both potential widening walks conservatively.
Quote the actual existing component capacities with those upper shapes rather
than guessing a per-program constant or treating profile limits as byte grants.
Unknown malformed targets need no lowered work because validation refuses them;
the validator's own complete shape still covers the whole graph. Check arithmetic
and layouts; quote failure is typed and never silently saturates a smaller grant.

Compose validation, original latency workspace/result, two possible report-path
copies, primary indexes, schedule/step inputs, lowering tables, flat input and
modulation work, routing, note binding, arena, sample selection, warnings and the
post-lowering Script/producer tail. Sum component construction bounds rather
than assuming favorable destruction. Returned backing includes warnings/report,
plan tables/regions/steps/paths/sampler/Script/producer owners; conservatively
retaining an existing component's broader bound is permitted when documented.
No compiler body or first-refusal order changes merely to produce this quote.

Cover the exact sampler-bank prefix, resolved zone boxes, selector zone/run
arrays, boundary scratch and the selector Arc
allocation with its two-atomic control header and alignment. Add physical backing
accessors to SelectionRequirements without changing logical admission/report
figures. Ordinary Arc allocation remains infallible; this is pre-reservation
accounting, not recovery from global allocator OOM. Supported std Arc layout is
the same declared model used by PreparedSampleStorageQuote and needs actual
public-constructor allocation witnesses. Shared source maps are charged
per authored sampler, so no sharing credit is assumed. Every successful authored
sampler appends its own prepared map, including when IR maps are shared. Success
fills the exact prefix capacity before Box conversion; any node fault drops the
prefix rather than shrinking it. One prefix allocation suffices. Zero owned arrays allocate
nothing; source shapes and selector layouts must reject unrepresentable extents.

Expose source-lease backing separately from newly constructed storage: count
each IR sample reference's complete shared PCM allocation conservatively, even
when references share backing or are unreached. It is not a new allocation during
compile, and its pin can outlive the borrowed IR through the prepared plan.
Borrowed IR/header/program assets not retained by output, inline outcome/plan
headers, allocator overhead/RSS, renderer and later clones remain separate.
No aggregate quote grants custody by itself or substitutes for an actual ledger.

Falsifiers are an allocating quote or hidden compilation, a missing physical
owner/control block/spare/overlap, underestimated component capacity, overflow
saturation, false whole-native coverage, changed successful compiler behavior,
or invalid/refused witnesses presented as positive fidelity. Check actual full
compiler peak and retained allocations on empty/malformed/limit/node failures
and admitted mono/stereo, voice/steal, widening/compensation/feedback, routing,
Script, ordinary/FirstMatch sampler (including shared source-map references) and
actual producer cases. Require positive cases for every claimed branch, compare
subquotes to their actual lowerer shapes, keep every existing first refusal and
finite audio, and measure allocation-free quoting even under component failure
hooks. Exercise source leases with real shared PCM pins and cold cleanup.
Use core/release/MSRV gates and fresh design/code/evidence reads, with explicit
same-family waivers only when no qualifying reader is available. False claims,
contradictions and contract holes block acceptance; optional detail does not.
Finish all 10B, then stop before 10C-E.

## Native Core quote before IR construction

The borrowed-IR aggregate is complete for the engine compiler but cannot justify
credit before the native builder's IR allocations. Add a separate native-static
count shape from the actual immutable snapshot's existing native graph-array
quote: nodes, cables, modulations, tunings, sample references, sampler instances,
maximum source-zone count, runtime voices, note-producer and authored-source
declaration counts. Derive per-node port,
writable-control, tap and magnitude ceilings by borrowing the existing closed
node registry, never from a guessed per-program byte constant or profile limits.
Conservatively price every node as voice-instanced, playable, tapped and capable
of each native routing role; every cable may widen/compensate/sum. Use checked
counts/layouts and the same component composition as the borrowed-IR quote.

This form explicitly excludes generated Scripts and runtime/internal producer
programs; the present native compiler supports none. Reject those declarations
and nonzero Script shape inputs rather than silently assigning zero cost.
Source PCM lease backing stays with the native resource/source quote; the new
static form prices compiler-created arrays and sampler payloads/selector Arc
only. Inline headers, canonical snapshot/asset physical ownership, IR/source
construction, later clones, renderer/host preparation and whole native ledger
grants remain separate obligations. Encoded snapshot length is not a physical
capacity bound and cannot be relabeled as this missing pin quote.

Expose typed count-shape construction and a native compiler quote with a
nonallocating check of a built GraphIr. Before any native IR/effect/binding/bank
construction, the native lowerer obtains its Core quote from the actual captured
snapshot and borrowed configuration. It needs no temporary/dummy IR, DSP, source
execution, identity issuance, PCM decode, owned snapshot clone or asset lease.
Use all source-map candidates even if later graph activation selects fewer;
charge one prepared sampler map/selector per possible sampler instance. Share
the existing producer-range/header quote formula for static declarations.

Immediately after the bounded native IR build and before compile_core, check
actual node/edge/modulation/tuning/sample/catalog/sampler counts, runtime voices,
producer and authored-source declaration counts,
zone extents and absence of generated programs against the quoted shape. A
mismatch returns a typed storage diagnostic; it never silently exceeds credit or
reaches Core compilation. This is an actual native compiler consumer and guard,
not proof of a whole-program ledger grant. That grant must later compose the
other physical owners and follow the real program through retirement.

Falsifiers are allocation or identity/DSP during pricing, unsupported generated
state accepted, shape-underestimate reaching compile_core, a registry change
escaping its ceiling, missed map/selector multiplicity, changed supported native
output/refusal, or claiming canonical/native ownership still unpriced. Check
zero/extreme shapes and every underestimated field, native/built-IR aggregate
component dominance, admitted positive ordinary/mixed native cases with sampler,
effects/modulation and voice variations, real pre-IR quote allocation counts,
whole native-compiler parity against complete parent bodies, and an actual
too-small guard refusal before Core identity issuance. Preserve existing raw
compilation APIs for other development tests; the future managed P remains a
separate sealed wrapper with mandatory reservation. This change adds no shipping
dependency, feature, unsafe code or persisted/wire meaning. Use core/release/MSRV
and fresh design/code/evidence reads with explicit same-family waivers if no
qualifying reader is available. False claims, contradictions and contract holes
block acceptance; optional detail does not. Finish all 10B, then stop before10C-E.


## Canonical snapshot retained backing

Implementation from c537592d passes core/release/MSRV controls and fresh
design/code/evidence waiver reads;
[the component report](reviews/phase-10b-snapshot-storage.md) retains its design,
controls, review dispositions and limitations. No whole native grant or phase
exit is claimed.

The falsifier is an owned reachable allocation absent from the quote, retained
Vec/String spare capacity omitted, sharing credit, silently omitted heap-owning
schema evolution, allocating pricing, unchecked arithmetic or a supported asset
semantic change. A direct ProjectSnapshot pin now exposes checked typed requested
backing for the complete captured ownership closure: inline handle, content and
lifetime Arc bodies/controls, canonical document descendants, exact encoded Box,
selected asset collection and complete immutable asset leases. Owner-only history
is outside the pin's reach. The counting path borrows without cloning, encoding,
executing, issuing IDs or allocating. Its value is a measurement quote, not a
resource entitlement.

Requested allocation Layout bytes exclude allocator metadata, size-class slack
and stack; the quote additionally charges one inline pin header for its eventual
owner, even when a fixture currently keeps that handle on stack. Arc layout follows the existing aligned two-counter supported-build
assumption, not a portable std promise. Isolated Arc::new controls measure each
exact reachable body (SnapshotContent, CanonicalAsset, ()) on current and MSRV
builds; a new toolchain or target must pass them before this quote can admit
storage. Native host integration must retain this qualification limitation.

Every non-Copy owned schema value is visited with exhaustive fields/variants;
scalar implementations require Copy so heap owners cannot silently enter them.
Macro-generated native/domain types acquire the same checked traversal. A new
Copy enum variant does not by itself invalidate the absence-of-ownership proof.

The private asset index is a sorted Vec with observable capacity. Cold insertion
is linear; lookup, sorted iteration, collision/encoding refusal, immutable lease
identity, reference selection and admitted-history semantics are compared with
the complete frozen parent store. No persisted/wire meaning or dependency edge
changes. Allocation-counter controls independently compare actual retained
backing for real canonical and sampler snapshots, complete asset stores, spare
capacities and nested authored definitions. Separate controls cover no-allocation
pricing, shared pins, empty storage and arithmetic/layout refusal.

Fresh Terra design review found two claims requiring repair: portable Arc layout
and exhaustive scalar-variant evolution. Explicit supported-build qualification
and the narrower heap-ownership claim resolve them; the focused repair read and
fresh code read found no further concrete blocker. They are same-family waivers
because Claude's recorded weekly quota remains unavailable before November 2;
the user approved Terra fallback and forbids Gemini/agy.

All 19 core commands and seven additional controls pass against fifty-one frozen
Rust source hashes. The four default/release/current/MSRV snapshot_ runs execute
twelve tests each. Fresh evidence review verifies the complete log/source and
parent/ignored-fixture controls and reruns the complete parent token audit; it
does not rerun the gates. The fast document gate is recorded separately.
Existing recording pin_bytes
remains logical encoded-size admission; it is not silently relabeled physical.
Whole native source/IR/program/header/renderer/host composition, sealed managed
reservations, concrete native PCM/host qualification and other unfinished 10B
operations/adapters/recording/jobs remain required. Finish all 10B, then stop
before 10C-E.


## Complete captured placement source backing

Implementation from 9344f2c0 closes the remaining placement source owners needed
by whole native program reservation. [The component report](reviews/phase-10b-placement-storage.md)
retains qualification and oracle scope. Core/release/MSRV controls and fresh design/code/evidence waiver reads pass;
no whole native program/host grant or phase exit is claimed.

Falsifiers are an absent reachable owner, guessed per-program bytes, omitted
capacity/path/header/diagnostic storage, sharing credit, allocating/source-executing
pricing, unchecked arithmetic, musical behavior changes or ordinary failure-order
changes. Optional tighter bounds do not block acceptance.

The borrowed request/snapshot quote composes authored source/partition, metadata,
Script/cache/diagnostic and overlapping analysis, material/rejection/path,
clock/observation, shaping/interval/duplicate/error owners and one complete capture
pin. Construction is a conservative sum of peaks; retained bounds may include
unused material/diagnostic carrier capacity. This is requested backing with the
existing supported-build Arc qualification, not allocator resident size. Native
source assembly actually adds every request's bound before lower_graph. Other
input/program pins, request buffers, graph/IR/Core/sampler and renderer/host
owners still require explicit whole-program composition and managed admission.

Capacity-only metadata/source/partition/clock forms defer ordinary input checks.
The validating metadata path preserves its original errors. This prevents source
or later-request errors from overtaking graph, tempo, environment, seed, binding,
stop or earlier-request failures merely because counting moved earlier.

Shaping and interval arrays use checked exact reservation and guarded pushes.
The duplicate table is a fixed sorted vector of borrowed full occurrences; first
repeated input is unchanged. Error identities use a typed one-element diagnostic
owner with fallible exact header/path construction and unchanged Debug content.
No unsafe or existing serialized meaning changes are introduced.

Four complete frozen parent methods and explicit adapters cover the library's
placement/interval/shaping chain and native source quote prefix. The validating metadata quote refactor is shared with the parent pipeline and
covered separately by its existing exact metadata controls. The new error
representation adapter shares checked capture allocation; independent value and
allocation/refusal controls bound that limitation. Native prefix controls share
the musical tail, which the library's full parent pipeline checks separately.
Positive controls compare real allocation peaks/retention and finite bit-equal
audio, and preserve competing failures, diagnostic content, empty preparation,
first duplicate, exact/error grants and cold cleanup.

Fresh design review's error-order and infallible-header findings were reported
and repaired; focused reads and fresh code review found no remaining concrete
blocker. These are user-authorized same-family Terra waivers while Claude's
recorded weekly quota is unavailable, not qualifying different-family reviews.
All 19 core commands and ten extra release/MSRV/native controls pass against
eighteen frozen Rust source hashes. Four library runs execute five controls each;
four native runs execute two each. Evidence review verifies the complete current/
per-command source and log records, distinct-parent ignored rows and unchanged
upstream files, and reruns the four-method parent token audit. It inspects actual
pre-graph aggregation and the diagnostic owner without rerunning gate commands.
The fast document gate is recorded separately. Finish all remaining 10B, then
stop before 10C-E.

## Managed native compiler product storage

The whole compiler product is priced from the same borrowed snapshot, requests,
limits, policy and voice ownership before any compiler-owned buffer exists.
The falsifier is an unpriced capacity, source pin, decoded PCM view or owned
failure; a grant issued after construction; ordinary first-error reordering;
raw native input accepted as a managed program; or credit returned before cold
payload destruction. Such a hole blocks acceptance; optional tighter bounds do
not. The fresh construction consultation used the documented
same-family waiver because the qualifying Claude reader was quota-unavailable.

The price composes complete placement sources, returned graph arrays and fixed
IR construction, Core compilation and all authored sampler candidates. Sampler
pricing borrows canonical maps and PCM shapes without creating a resource bank,
cloning a pin, acquiring a source lease or decoding PCM. Inactive and repeated
references deliberately overcharge. Per-map peaks include an inherited complete
bank ceiling and candidate/source/staging owners. Two additional decoded PCM
views pay for simultaneous IR and compiled-plan handles; retention pays for the
plan view. Three full snapshot charges cover compiler output, management capture
and temporary bank capture; retention keeps two. Source contexts already pay for
their own full snapshot pins. No shared-allocation credit is taken. Existing
supported-build Arc layout assumptions and allocator-overhead exclusions remain.

The allocation-free prefix follows the original binding, timing, source,
binding-table, graph auxiliary/array and Core order. Its original typed failure becomes
a retained compilation failure under the grant. New aggregate-layout or sampler
pricing impossibility refuses the grant. Forwarded compiler causes are typed
instead of allocated display strings; ordinary Display remains, while Rust error
variants and Debug representations change under the standing API-break approval.
The frozen tempo oracle has the same explicitly disclosed error-representation
adapter and is not an independent control for that shared representation helper.

The opaque managed owner privately retains the actual compiler Result, captured
snapshot and checked request copy in RuntimeStorage's payload-before-reservation
wrapper. RuntimeStorage additionally charges that exact generic inline header.
The constructor prices its own input and exposes no caller-supplied entitlement,
owned payload extraction or mutable payload. Both successful programs and failed
compiler diagnostics retain the grant until actual cold Drop. Supplemental
native grants remain in the same ledger and can outlive the compiler owner.
Ledger role transitions in controls are accounting witnesses, not native adoption.

The [component report](reviews/phase-10b-native-program-storage.md) records the
complete gate and direct controls. This is still a development compiler consumer.
The queued-before-ticket coordinator hook, actual native prepare/adopt/retire PCM
host, production service integration, recording replace/recovery, operations,
adapters, concrete jobs and the eight-exit audit remain required. No native
backend or whole Phase 10B exit is accepted. Finish all 10B, then stop before
10C-E.
