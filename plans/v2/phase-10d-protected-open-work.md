# Phase 10D protected native open and V1 import

Status: Design accepted and model-level replacement implemented with scoped
conformance controls. Production archive/platform/application handlers remain
unqualified. The design below is retained as the implementation frame.

## Implemented scope

`ProjectFileRoot` now owns the shared instance mint, namespace admission and
private import requests. Managed import and native replacement prepare separate
successor recording owners before actual incumbent retirement and expose an
infallible final registration cut. The implementation and review/repair receipts
are recorded under [managed import](phase-10d-work.md#private-v1-import-through-the-managed-replacement-cut)
and [protected native open](phase-10d-work.md#protected-native-open-and-own-path-revert).
Those receipts distinguish actual native runtime controls from virtual file
payloads and defensive paths without integration fault controls. They do not
qualify production archive I/O, durable recovery or GUI integration.
The later [runtime reservation repair](phase-10d-runtime-reservation-work.md)
addresses a current-source admission gap and remains under independent review;
the older receipts do not independently qualify that new change.

## Contract and falsifiers

The [master plan](master-plan.md#phase-10d-project-format-v2-assets-and-conversion),
[FORMAT](specs/spec-project-format-envelope.md) and
[ADR-0102](decisions/ADR-0102-best-effort-v1-project-import.md) require explicit
non-undoable opening, complete/none document publication and protected previous
runtime retirement. Native load gains saved-file authority only from a trusted
validated read; every V1 import is a new untitled unsaved document with its
immutable source/report retained outside native persistence.

Falsifiers are a stale read replacing a changed incumbent; a foreign job, session
or namespace reservation being accepted; an ordinary preparation failure after
actual audio retirement; a fresh document playing the old runtime; imported
source paths becoming active save destinations; or the new document inheriting
old history/saved authority. Pending source/report/assets must not be presented
as the successor's active project/session before complete replacement commits.

## Mechanisms and gap at design consultation

`SaveHost::prepare_replace_new` checks close intent, queue/dirty/untitled policy,
constructs a fresh application and reserves registration before retirement. Its
guard holds exclusive file-host authority, but does not hold the incumbent
ApplicationService. `PreparedSaveReplacement::commit` rechecks canonical
revision/history and runtime claims and returns a Result. It is a trusted host
primitive, not the complete product handler required by Phase 10D.

`OpenInstanceRegistry` mints non-reused instance lifetimes and constructs a fresh
revision owner. It does not reserve fresh import project namespaces, retain a
pending file-open intent or coordinate saved authority/runtime retirement.
The opaque complete converter produces validated authored document/assets/report,
not any of these opening capabilities.

## Accepted ownership and order

1. One serial cold file owner owns the SaveHost, one shared OpenInstanceRegistry,
   admitted namespace records and a bounded private pending-request registry.
   Native load and V1 import use that same instance mint; the production backend
   returns validated document/assets rather than constructing an ApplicationCore
   with a separate registry. Changing the current trusted Rust backend seam is a
   clean repository-local API change, not a change to a persisted file.
2. Starting a request records explicit native-open or V1-import intent against
   the incumbent instance, expected revision, history state and save session.
   Import reserves a fresh namespace using at most eight OS-random attempts,
   excluding all currently admitted documents (including the incumbent), captured
   source namespaces relevant to the operation, and other pending reservations.
   A private job owns the request identity, source and namespace reservation;
   accepting a result requires that job's provenance, not merely equal namespace
   bytes. Reservation promotion/admission storage is allocated before retirement.
   A native reload/file copy retains its persisted namespace and may legitimately
   share it with another admitted document; fresh-generation exclusion is not a
   blanket ban on admitting equal native namespaces.
3. Native reading occurs inside exclusive file-host authority, held from before
   the trusted read through final publication or refusal. No Save, Save As,
   Export Copy, Autosave or bind through that host can race the read. Native
   replacement checks destination ownership with the incumbent's own index, so
   reverting its own active path is permitted while another session's ownership
   remains protected. Revision/history checks alone never stand in for this file
   fence. Import conversion may run from its immutable private job outside the
   final guard because it grants no source-file saved authority.
4. After read/conversion completion, acquire exclusive custody of the entire
   incumbent RecordingOwner and its backend while already holding file authority.
   Only then recheck the recorded instance, revision, history, save session and
   pending job/reservation. Do not try to extract a mutable ApplicationService
   through its readonly accessor. This product replacement initially supports
   managed backends only; non-managed trusted-observer runtimes refuse before
   retirement. Construction/refusal returns the unchanged incumbent owner and
   backend; it does not drop their custody.
   Cold import conversion and successor preparation may borrow the incumbent
   before this acquisition. Their owner, session, revision and ledger proofs
   must be rechecked under whole-owner custody before retirement can begin.
5. Require explicit Clean or Discard intent and complete every ordinary fallible
   queue, dirty/untitled, destination, application/history storage and close/
   cleanup-receipt preflight. Capture release preflight requires no ledger slot
   rows, backend retained_count zero and no armed/active capture. Pending grants,
   compilation workers, prepared/activation tokens and backend close resources
   get their actual lifecycle fences before retirement is permitted. The guard
   exposes no edit, arm, input, undo/redo, save or runtime-restart path, so these
   preconditions cannot change through the serial owner. Incumbent compilation/
   activation claims are fenced against new starts before retirement and are
   resolved through managed retirement; they need not render to completion first.
   Do not use can_close
   at this point as if it permitted a still-running managed runtime.
6. Mint the successor instance only after provenance and the ordinary close
   checks available before construction,
   then prepare its complete application/history, file registration and admitted
   namespace bookkeeping before retirement. Its token is never released even if
   a later preparation fails: this is the existing bounded registry contract.
   Requests rejected before this mint consume no instance token. A refusal after
   mint may exhaust capacity; it must not rotate/reuse the token to hide that.
   Recorder construction, cleanup-receipt capacity and final managed registration
   remain fallible preparation after mint and before retirement. Their refusal
   retains the incumbent and the consumed-token count; the frame does not claim
   those checks run before minting.
7. Choose a separately prepared successor RecordingOwner with a fresh owner Arc
   and a separate idle managed backend. Construct it, including all registry/
   receipt storage and preflight_runtime_bind/bind_runtime, while the incumbent
   still owns the active runtime. The successor has no capture rows and its
   capability root differs from the incumbent's. Do not recycle the incumbent
   backend and call RecordingOwner::new after retirement. All old/new backing
   must fit the trusted overlapping preparation budget above two separate runtime
   storage ledgers. Successor backing cannot keep the incumbent's ledger-wide
   release witness nonzero. Allocation/capacity
   refusal leaves the old owner and audio untouched.
8. Compile and admit the successor during preparation, against that successor's
   own bound owner/session/revision and reserved resource grants. Record either
   its prepared native plan/admission outcome or explicit editing-only runtime
   diagnostics before starting old retirement, as APP-INV-005 requires. Existing
   compile_runtime needs a bound owner: use the separately constructed successor,
   never rebind the incumbent to compile another project's snapshot. Reserve the
   complete native activation/publication backing and close/abort custody during
   preparation. If an existing adapter combines allocation with physical
   publication, split its preparation from the final resource-consuming handoff
   before using it here. No preparation success grants permission to render the
   successor or route its audio before the old owner is retired and the new
   document commits. The backend must opt into a successor preflight that proves
   no render attempt since the current bind; coordinator installing/audible
   observations alone do not establish that. An already-ending backend refuses.
   That refusal concerns the successor. An incumbent that was already ending
   remains in its actual prior transition on an ordinary preparation refusal;
   preserving old audio never means reversing retirement requested beforehand.
   A backend with an independently driven callback must keep its successor
   render gate closed continuously until committed handoff. The preflight is
   its witness, not permission to render after the check.
   Runtime compilation/admission failure chooses editing-only;
   failure to construct/retain the mandatory owner or its storage is an ordinary
   preparation refusal, not a fabricated valid runtime.
   Reservation decisions distinguish an admitted grant, a runtime quote refusal
   with charged diagnostics and a mandatory storage/backend error. The refusal
   consumes the current queued/prepared work through its actual coordinator
   ticket/token into a revision/session-bound failure, without invoking native
   compilation/preparation or physically adopting a plan. Failure to reserve
   diagnostic storage remains an ordinary error and preserves that work for retry.
9. The retiring guard owns the incumbent RecordingOwner/backend and prepared
   successor, and holds file authority throughout. It exposes managed
   request_runtime_end/collect_runtime progress, the incumbent's existing callback
   render progress and readonly observations. Render forwarding cannot access
   the successor or mutate canonical content.
   It never exposes ApplicationService::observe_session_ended or accepts a
   frontend retirement boolean. Successful retirement means the actual managed
   session-ended observation followed by can_close/RecordingClose::Closed,
   including runtime_release_ready, empty capture custody and released native
   claims. A pending/refused close keeps the original owner/backend reachable;
   no forced take disposal or fake acknowledgement is allowed. This is retirement
   progress, not a new ordinary content/storage preflight after the cut. Abort or
   transition failure returns old authored/file state with its actual runtime
   interruption and retains/disposes any staged successor through its prepared
   native lifecycle; it cannot silently drop physically owned resources.
   Abort cleanup may render a staged successor only into discarded output that
   cannot reach a device. Explicit commit, abort or retained custody is a trusted
   host obligation; Rust's ability to drop a guard is not a physical-close proof.
10. Only the closed-old-owner state can produce the final commit capability.
    Split prepared file-registration state from custody of the successor
    ApplicationService, which RecordingOwner::new consumes. Replace the existing
    fallible commit/recheck path for this product guard with a separate internal
    commit that cannot fail. Publish the already prepared successor using an infallible state swap over
    prevalidated mutable session state and owned prepared values. Do not
    rediscover an optional slot, recheck provenance, allocate, mint, bind a new
    RecordingOwner or compile/admit after successful retirement. Recovery cleanup
    is recorded as Deferred without backend calls inside the publication cut.
    Explicit post-commit retry may perform I/O/allocate and report its cleanup
    result without changing the completed effect. Actual activation remains
    separately acknowledged; a post-commit notification failure reports the real
    committed effect and playback state. Editing-only has no old active plan.
11. The imported successor starts at revision zero with empty history, no active
    destination and no saved marker. Its immutable source/report inspection data
    belongs to this new lifetime, outside native persistence. Native opening binds
    only the path read under the held file authority and its prepared saved marker.
    The non-undoable result names the old/new instances, file-authority outcome,
    prepared compilation/admission diagnostics and actual runtime transition;
    opening is never a disguised song edit.

## Design consultation and implementation receipts

The [initial consultation](reviews/phase-10d-protected-open-design-review.txt)
identified five blocking holes and three ownership clarifications. They were
read and reported before revising this frame: exclusive native read authority,
whole RecordingOwner custody/managed witnesses, pre-retirement capture release,
preconstructed successor owner, pre-retirement compilation/admission, recheck
under custody, full namespace rules and one shared instance registry. These are
author-selected repairs against the existing invariants, not spec relaxations.

The [focused design reread](reviews/phase-10d-protected-open-design-focused-review.txt)
accepted the repaired ordering for implementation. Its separate-ledger,
registration/application split and activation-fence clarifications are reflected
above. The later implementation receipts linked at the start of this frame
record successor preparation, abort custody, retirement and publication controls
and their evidence limits. A production backend must independently satisfy the
same contract; a callback that allocates or rebinds an old backend after
retirement cannot satisfy it.

## Review boundary and stopping rule

The fallible primitive-to-infallible product cut crosses the lifetime/runtime
boundary. The independent consultation and implementation reads inspect the
save/revision/application and runtime APIs against the constraints above. A false factual premise,
unfillable contract hole, missing retirement custody or ordinary fallible action
after retirement blocks acceptance. Optional API-detail suggestions do not.

This frame does not authorize the pending archive dependency edges or an
application-to-model shipping edge. It does not qualify recovery ordering,
platform crash durability, archive I/O, runtime activation or the complete
Phase 10D exit. Those obligations retain their original scope.
