# Native backend integration: cold compiler grant and immutable plan handoff

Scope is the real managed native reference host required by the accepted
phase-10b-audio-custody-frame M1/M2/M5, not a new phase exit or production-edge
approval. Existing whole compiler price6eabd5a8 provides the compiler product;
accepted frame explicitly permits a second same-ledger native preparation grant
from the actual compiled plan BEFORE take_activation. No static guessed renderer
shape or all-remaining-budget grant is needed. Implementation stays local and
is not delegated. No unsafe, persisted/wire, manifest or shipping-edge change.

Falsifiers: compiler-owned buffer/pin before a grant; grant for other input;
copying queued requests before reservation; ticket consumed on budget/slot refusal;
ordinary errors reordered; a failed compile reported Prepared/audible; a raw or
foreign program accepted; temporary/header/diagnostic/shared view unpriced;
credit released before actual cold owner Drop; callback allocating or reclaiming
owners; stale native receipt or same-revision sequence forging source authority.
Such a hole blocks; optional tighter bounds do not.

First implementation step splits ManagedNativeProgram's constructor into a
private NativeCompilerGrant and consume method. reserve computes the same pure
prefix/whole price from actual borrowed queued snapshot and already-bounded host
request configuration, reserves the real payload header/heap, then clones capture
and copies requests under that entitlement. Typed copy/prefix failure remains in
the grant as a compiler failure to be retained when the exact ticket is finished.
The immutable host profile, limits, mix policy and voice ownership are copied into
the grant; compile takes no replacement input. Extra grant header is conservatively
priced from size_of actual grant type; full construction credit stays retained.

Grant fields declare all snapshots, requests and diagnostic owners BEFORE the
ProgramStorageReservation, so unused/cancelled grant Drop destroys them before
credit. No Clone/Default/Deserialize/owned extraction/public mutable access. Its
consume keeps self owning the reservation while invoking the actual compiler,
constructs the actual Result/capture/request payload, and retains it with that
same reservation. Existing combined constructor delegates reserve+consume, preserving
its ordinary result behavior and existing direct controls. This is plumbing for
the real reserve_compilation/compile_runtime calls, not a claimed integration test.

The real backend will bind to the actual owner/session observation. Its private
sealed P and grant validate owner Arc identity, session, compilation sequence and
captured revision against the actual ticket, including same-revision recompiles.
Seal/header/owner-Arc bytes must be reserved before cloning/minting that metadata;
source labels alone are not authority. A bound host request configuration is
already owned/charged in backend base bytes; no request materialization from the
queue may precede the compiler grant. Constructor/grant APIs remain trusted and
private; no frontend supplies a quote or compiler grant.

Compiler Fault retention is not a license for free RuntimeDiagnostics formatting:
translation and coordinator retained failure need a concrete bounded owner/lifetime
law in the backend. It must produce actual Failed/CompileRejected on a compiler
failure and preserve old live sound. No failure-P disguised as Prepared. This
integration is still required after the first split-constructor edit.

Native ownership handoff must avoid unbounded deep CompiledPlan::clone before a
native grant. Candidate clean approach: NativeProgram owns Arc<CompiledPlan>
created under compiler entitlement, with exact supported-build Arc body and inline
plan header added to compiler quote. Core StreamControl/session cold constructors
accept the same immutable admitted Arc under a second grant, preserving private
plan fields and existing plan/issuer identities; each independently owned plan/
PCM view is still fully charged. Existing legitimate by-value constructors may
share internal machinery while preserving their validation/minting order.
AdmittedExactCompiledStream is only plan ID, issuer ID and Vec<Copy ExactPlanEvent>;
a fallible checked exact copy can preserve those identities under the second
grant, without changing all exact-admission representation to Arc. Price its actual
array capacity and refuse before fill on a larger grant. Do not expose mutable T,
owned extraction or a generic map operation on RetainedRuntimeProgram to move
unbooked plan fields out of the retained payload.

Native preparation additionally prices actual StreamControl identity table,
renderer buffers, exact scheduler, publication arbiter, session/control command
and replacement/fade/retirement owners, native headers and all independent plan/
PCM views. It must compose actual private layouts and existing public typed quotes;
configured session byte limits are ceilings only where constructors enforce them.
Failure leaves the original prepared P/request untouched; later payloads and
native supplemental reservations drop cold in payload-before-credit order.
Existing SessionControl/SessionAudio actual transfer/adoption/collection and exact
software PCM APIs remain the execution/provenance authority, not balance/labels.

Positive/negative controls will exercise actual RecordingOwner compilation and
session PCM, byte and all three slot pressures before ticket/token consumption,
first activation without a recording row, queued vs editing capture, both mix
policies and split voices, failure preserving sound, same-revision/foreign identity
rejection, stale receipts, actual running replacement and cold retirement, capture
custody across faults/replacement, original mapping/PCM insertion and final source
reservation. Complete gate and fresh code/evidence reads required for final host.
The first split edit alone cannot accept the host or 10B. Production service
placement/dependency proposal and specifically required shipping-edge approval,
remaining operations/adapters/recording/jobs and eight-exit audit remain required.
Finish all10B, then stop before10C-E.
