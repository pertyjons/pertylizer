# Phase 10D runtime reservation refusal outcomes

Status: Implemented and independently reviewed within the scope below.
Full core/repository delivery verification and Phase 10D exit remain open.

## Finding and falsifier

The [current-source protected-open read](reviews/phase-10d-protected-open-backend-readiness-review.txt)
found that a runtime quote refusal before obtaining a compilation ticket or
activation token escaped as an ordinary error. APP-INV-005 requires an explicit
editing-only outcome for valid content whose runtime compilation/admission
fails. Mandatory owner/content/diagnostic storage failures still refuse opening.

The falsifier is a valid native project refused solely because its runtime
compiler or activation backing exceeds its admitted runtime budget despite
having mandatory diagnostic backing. Such a project must stage a failure bound
to the new revision/session, retire the old owner through its actual lifecycle
and commit a clean editable successor with no active plan. A mandatory diagnostic
allocation/ledger failure must instead retain queued/prepared work for retry and
must not fabricate a runtime failure or interrupt old audio.

## Implementation boundary

`CaptureRuntimeBackend` now returns `RuntimeReservation<Grant>` within its existing
fallible reservation result: Reserved holds an actual grant, Refused holds owned
diagnostics, and Err remains a backend/mandatory storage failure. This changes a
trusted repository-local Rust API, without changing serialized data or a shipping
dependency. Both repository implementations are updated.

`RecordingOwner` consumes a refusal through the actual current coordinator ticket
or activation token. Existing finish/refuse paths bind its diagnostics to that
work's revision and session. It does not create an alternate failure setter,
compiler result or physical activation. Refusal drops uninstalled prepared
programs cold and preserves a within-instance previous audible plan. An ordinary
reservation error leaves queued/prepared work available for retry.

The native conformance backend reserves diagnostic backing before quoting the
runtime compiler or session. Only typed runtime byte/program/slot budget
refusals produce the explicit outcome; other quote errors, broken owner/seal checks, unhealthy
ledgers, arithmetic failures and mandatory diagnostic allocation failures remain
errors. Refusal diagnostics retain the actual runtime-ledger loan after temporary
program/native reservations release. This is a development backend, not a newly
qualified shipping adapter.

## Controls and current evidence

The native replacement control uses two actual configured refusals: exactly
enough runtime bytes for the diagnostic loan but insufficient compiler backing,
and an activation-only command queue ceiling whose native session quote exceeds
the ledger. It checks current failure revision/session, admission diagnostics,
absence of compiling/prepared/installing/audible successor claims, actual old
retirement, clean binding, silence, a real authored repair edit and eventual
ledger release. Existing controls distinguish mandatory diagnostic denial,
explicit retry after a busy program role and running activation storage denial.

The full `sampler_runtime_bridge` target passes 253 controls with two ignored;
the broad model regression passes 1,945 controls across 106 suites (four ignored),
including all 24 generic `recording_runtime` controls. Mixed-source all-target
model Clippy, evidence, fast documentation checks and all 52 checker units pass.
These are scoped results; the required core/repository delivery gates remain due
before commit or phase exit.

The read's other clarifications are recorded in the protected-open frame:
preparation and receipt checks can refuse after mint but before retirement;
cold import preparation is rechecked under whole-owner custody; pre-existing
incumbent ending is not undone; successor callback fencing persists until
committed handoff; aborted cleanup output is discarded; and trusted hosts must
retain, commit or explicitly abort physical custody rather than dropping guards.
No production callback gate or durable recovery support is claimed.

## Independent findings and repairs

The [uncommitted read](reviews/phase-10d-runtime-reservation-review.txt) accepts
the coordinator path and original native-open budget falsifiers, but reports
two blockers. They were read and reported before the subsequent repairs.
R1 observes a broad State-error classification in the source snapshot it read;
author self-audit had already removed that arm during the read. Only typed
runtime byte/program/role denials now produce Refused. A classification control
checks other infrastructure variants remain errors, and the native bound-refusal
control now misconfigures the actual compiler PCM profile and checks that the
old clean session, destination and nonzero audible PCM survive with the staged
owner retained and no fabricated runtime failure.

R2 identifies missing within-instance old-audio evidence. A new actual running
control admits exactly the diagnostic/confirmation backing under ledger pressure,
then refuses the real native running replacement quote. It checks a failure for
the edited revision/session, unchanged old audible revision and qualified nonzero
PCM, no prepared/installing claim, and a successful explicit recompile/activation
retry after pressure releases. This pressure loan is only denial evidence, not
a price or witness for actual native backing. Mandatory diagnostic denial keeps
its separate zero-allocation/retry-preservation control.

The first added misconfiguration control used the wrong Rust module for
DeviceSampleRate; it was corrected before execution. All 253 native controls now
pass (two ignored). The refreshed full model run passes 1,945 controls across
106 suites (four ignored), including both new controls. Mixed-source all-target
Clippy, fast documentation checks and all 52 checker units pass. The
[focused independent reread](reviews/phase-10d-runtime-reservation-focused-review.txt)
closes R1 and R2 without remaining defects and confirms both original native-open
budget falsifiers. Its nonblocking stale-count observation sampled the earlier
251-control paragraph; that paragraph is now updated to the actual 253 controls.
This accepts the declared reservation/outcome repair, without qualifying product
archive/platform/GUI integration or the remaining original Phase 10D scope.
