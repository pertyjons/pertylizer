# Phase 10B managed runtime owner seam

Status: verified generic control component, 2026-10-28. No native runtime,
PCM authority, runtime-byte ledger, mapped audio transaction or phase exit is
accepted by this generic control component.

The serial RecordingOwner now routes managed compilation, activation preparation,
rendering and cold collection through its privately retained backend. Compilation
preflight borrows the actual queued snapshot; editor-only revisions do not replace
it. Activation preflight borrows the actual prepared P before taking its token.
Failure before either grant leaves work available. The compiler and grant remain
inside one cold owner call. Selected concrete hosts must still implement actual
byte quotes, a shared bounded program ledger and a private managed P.

Only successful checked coordinator confirmation creates ConfirmedActivation.
The owner delivers it directly to the backend, which reports Qualified or
Unqualified separately from coordinator confirmation. No public constructor,
frontend input or manual-confirmation forwarder creates this notice. Its readonly
matching predicate checks owner, session, sequence, revision and non-ended state.
Hot rendering only delegates the host's borrowed render input; qualification,
canonical reads, collection and lifecycle work stay cold. The notice exposes readonly identity fields for the backend's own pending
program/receipt comparison; a preparation-time audible observation is not used
in place of those fields. The trait is a trusted
adapter contract and is not proof that an arbitrary implementation obeys it.

Backend lifecycle hooks gate construction, session end/begin and close even
without recording rows. Ending blocks compilation/activation consumption. After
the backend accepts end, cold coordinator cancellation drops only queued and
untransferred prepared work, preserving audible/installing truth and compiler
claims. This avoids a circular wait on coordinator-held program reservations.
Pending native outcomes must still be collected before end readiness succeeds.
Actual retirement followed by checked end observation is required before close
when a native family was opened. Existing external note hosts retain their
trusted-observer defaults, including explicit retirement observation after a
lost manual token. The immutable managed-runtime role closes manual compilation
for selected managed hosts; their private program seals must match Work even
when revisions coincide. Binding a closed pair preserves its ended state.

Post-adoption refusal clears the previous audible claim and requires Plan.
A newer Plan request survives; newer Controls-only work is superseded so it
cannot erase that requirement when confirmed. Pre-adoption refusal preserves
old audible truth. Confirmation errors call the backend's retained-diagnostic
hook, while successful binding may still report Unqualified without dropping
physical programs or recordings.

Twenty-four synthetic managed-owner adversaries cover grant and slot refusal before
consumption, queued versus newer editor-only snapshots, preparation refusal,
collection-only confirmation, foreign-owner notice predicate mismatch, prepared-program
release on end, pending-token retention on close even after an externally held
program is dropped, explicit end/restart, adopted
refusal with program retention and recording-row custody through end/disposal.
They use a simulated backend and count grant ownership, not bytes. The
legacy note-host suite additionally covers lost-token retirement recovery. One additional
coordinator test covers adopted refusal with newer Controls and Plan work. These
are control-protocol tests, not actual rendering, source provenance, allocation
guards or a runtime storage measurement. The native reference host remains
required under the [audio custody method](../phase-10b-audio-custody-frame.md).

The [independent read](phase-10b-managed-runtime-review.txt) found blocking
notice-access, reconstruction, legacy-token recovery and post-outcome error
defects, plus manual-compile and stale-read gaps. Author repairs provide notice
getters and actual backend seal comparison, preserve ended binding, distinguish
the immutable managed role, close its manual compilation and refresh the
post-take read. Collection replies retain activation outcome separately from
Pending/Ended/refused end progress, and already-ended requests refuse before
backend mutation. Added tests cover collected pre-adoption refusal with old
sound, explicit Unqualified and confirmation-error retention, reconstruction,
newer prepared Plan, edits during Ending, refused preflight/coordinator begin,
manual compilation refusal and legacy lost-token recovery. The independent
reader authored no code and delegated nothing. The
[focused reread](phase-10b-managed-runtime-rereview.txt) resolves those blockers.
Its remaining gaps prompted managed-construction refusal of pre-existing runtime
claims, separate stale-program cleanup before the preflight read, and explicit
manual take/reject recovery through `request_runtime_plan`. Added falsifiers
retain an old private sequence while recompiling the same revision and replace
only an installed owner's identity; they exercise actual comparisons, separately
from the injected qualification flag. The private synthetic program is checked
again at preparation and remains a control witness, not native-source authority.
The [final focused reread](phase-10b-managed-runtime-final-rereview.txt)
resolves those remaining gaps. Its minor close/rebuild inconsistency is repaired
with one shared runtime-claims predicate for managed construction and close,
plus a close/retire/rebuild test. The manual-bypass recovery test covers both
confirmation and adopted rejection. The [close-repair reread](phase-10b-managed-runtime-close-rereview.txt) finds no
defect or regression in those boundaries. All reads use fresh Claude Code
contexts with only Read/Grep/Glob, no MCP, shell or subagent tools. The readers
author no repair and delegate nothing. All 32 final r4 gate commands pass without warnings/errors on the frozen
runtime implementation. The
[author-annotated receipt](phase-10b-managed-runtime-quality-results.json)
records exact commands, outcomes, log hashes and ten changed Rust path hashes.
One subsequent Rustdoc-only repair clarifies source mutation through exclusive
managed render/collect/end paths; it changes no implementation line. Its exact
before/after hashes and patch, affected formatting/Clippy/Rustdoc checks and the
final fast documentation gate are recorded separately in that receipt. The
source-mutation law still forbids mutation behind readonly/frontend handles and
requires retained raw custody until explicit disposal. The
[final artifact read](phase-10b-managed-runtime-artifact-review.txt) confirms the
coverage and supports that clarification. Its two minor wording findings
received author self-audit: only reserve consumes the final finite source fence,
and interruptions use existing native transitions with their witnesses. The
affected documentation checks were repeated. The superseded runs do
not qualify final implementation. The existing recording fixture
service constructor is generic so note and managed-program tests share the same
canonical fixture; all affected repository-local callers are updated explicitly.
No manifest, dependency, persisted meaning, wire contract or unsafe code changes.
Every remaining 10B stream and 10C–10E obligation remains open under the
[completion frame](../phase-10b-completion-frame.md).
