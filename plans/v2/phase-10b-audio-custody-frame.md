# Phase 10B audio custody and preparation frame

Status: independently read proposal, 2026-10-28, with unresolved blocking
authority issues M1/M2 below. It is not ready for dependent implementation. This frame does not accept an audio backend, mapped transaction,
audio replace or any phase exit. ADR-0103, APP, TAKE and the
[producer frame](phase-10b-pcm-producer-frame.md) remain binding.

## Shared protocol and actual authority

Audio must use the existing bounded `RecordingOwner` registry and its one
prepare/reserve/publish path. The context seam is sealed inside the domain
crate: a backend may choose a supported context, but cannot implement an
alternate canonical intent policy. Context callbacks finish before final source
reservation. Open-lifetime identity, original-tempo acknowledgement, quality
versions, result storage, successor admission and disposal remain common laws.
The current implemented context is note-only; audio needs the additions below.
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

At arm compare the actual read's open lifetime, runtime session and audible
revision to the retained installed program. Refuse ended/unacknowledged or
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

A sealed audio context would retain one actual arm base, finite song selection,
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
`InsertRecordedSampler` primitive. The current primitive accepts an owned `CanonicalAsset`, not a lease. Before
audio uses it, extend it to own one verified canonical PCM lease without
copying its bytes on retry; the owned-asset constructor can transfer its
verified bytes into that same lease representation. This is a required future
Rust API/implementation change, not existing functionality. No immutable lease
is a resource-accounting credit.
Preparation/failure/result replay cannot discard original material or finalize
it repeatedly. Incomplete recovery and audio replace still need their required
implementation and qualification; an explicit initial refusal does not close
those requirements.

## Storage and preparation method to consult

Before admitting audio, extend common context/draft admission to charge all
retained metadata capacities as well as independently pinned snapshots. Include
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

For the audio candidate bound, propose one shared native material builder for
both counting and ordinary insertion. It builds only the bounded new records,
not a clone of the full base document. Its temporary strings/collections must
fit a checked projection reservation before copying them. Use the actual native
record types and serializers, with twelve distinct maximum-width u64 ordinals
for the counting pass; those temporary identities never enter the live allocator
or a published document. This follows the existing note bound's use of maximal
serialized IDs, rather than inventing a second persisted shape or guessing a
per-node byte constant. Give `InsertRecordedSampler` a dedicated executor using that one builder for
both counting and actual native material; replace its private five-operation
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

## Unresolved authority contracts after independent consultation

M1 remains blocking. Define the serial runtime entry points that move an
`ActivationRequest<P>` from the coordinator into the backend-owned session,
service actual rendering/retirement, return its original activation token only
after actual acknowledgement, and confirm it under the same owner borrow. The
current `input()` requires a capture row and cannot install a first program;
`confirm_activation()` currently consumes the token without updating a backend.
A naked mutable-backend escape would bypass custody and is not a solution.
The contract must distinguish confirmed compilation sequence as well as runtime
session and project revision, or prove that the latter pair names exactly one
confirmed compile. Do not infer this from the current `ApplicationRead` fields.

M2 remains blocking. Name the concrete projection-evidence type, its creating
crate/module and the constructor visibility that prevents a caller PCM/map from
being labeled qualified by the selected real host. The canonical crate currently
has only a dev dependency on Sound Core, and the backend trait is an explicitly
trusted in-process adapter, not a universally unforgeable source capability.
Sealing the canonical intent trait alone does not solve this. An integration
placement/dependency proposal must preserve that distinction and be reviewable
before any required specific shipping-edge approval. Neither a public label
constructor nor silently adding a normal Sound Core dependency is authorized.

The consulted lease/preparation gap M3 is now an explicit implementation
prerequisite above, not a claim about the present primitive. The exact shared
builder placement M4 and single-registry mixed-kind requirement M5 are also
explicit above. Their code, charges and witnesses still do not exist. This
proposal cannot authorize dependent audio code until the remaining authority
contracts are framed and independently reread; no whole-method acceptance is
claimed by preserving this reviewed proposal.

## Falsifiers and stopping rule

The method fails if an implementer can exhibit any of these:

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
- Allocation, fallible work or notification occurs between successful source
  reservation and storage of the historical operation result.

Independent consultation must inspect the construction/measurement asymmetry
and the actual authority cut before audio implementation relies on this method.
A false claim or missing resource/authority contract blocks acceptance; optional
implementation detail does not. The final code still needs its risk-selected
gate and independent uncommitted review. The
[10B completion frame](phase-10b-completion-frame.md) and every 10C–10E obligation
remain required.
