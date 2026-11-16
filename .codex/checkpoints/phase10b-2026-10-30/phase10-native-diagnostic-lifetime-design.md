# Native failure storage across the coordinator handoff

This is an author design frame before implementation. It extends the accepted
native backend ownership frame; no host/phase exit is claimed. No unsafe,
persisted/wire, feature or shipping dependency change is proposed.

Problem/falsifiers: the native compiler must return Failed with a readable error,
keep old sound, and free its Pending program role for retry. Retaining its program
slot in coordinator.last_failure would block the next reserve-before-ticket call.
Dropping that slot before an owned formatted diagnostic's destruction would return
its credit early. Native error text/Vec/Arc headers must not be built without a
byte grant. These failures, a missing owner, hidden allocation, silent truncation,
role confusion or health/overflow repair by dropping data block acceptance.

Proposed concrete ownership:
- Add a distinct non-cloneable diagnostic byte reservation to RuntimeStorage.
  It shares the SAME immutable total byte limit and cold mutex, but has no
  program-slot token, stage, promotion, native supplement or generic P retain API.
  State separately tracks diagnostic bytes/member count with checked arithmetic;
  aggregate charged bytes include both categories. Program/native leases retain
  their current slot membership and Drop law unchanged.
- The diagnostic reservation owns only bytes. A bounded diagnostic buffer and
  then RuntimeDiagnostics declare every String/Vec owner before that reservation.
  When the coordinator moves diagnostics into Arc<RuntimeFailure>, that same
  reservation follows the actual payload through its last shared-reader Drop.
  A shared failure owns one retained loan; telemetry readers borrow that object.
  Deep RuntimeDiagnostics Clone is removed from internal handoff paths rather
  than cloning owned data without new credit. The accounting boundary is HOST/
  COORDINATOR-OWNED allocations and the original shared failure's retained loan.
  RuntimeObservation cloning retains that same failure object/loan. Explicit
  caller-created copies, including RuntimeDiagnostic::Clone and String::to_owned,
  are caller-owned allocations outside this runtime-native budget, just as output
  buffers and independently copied read DTOs are. They carry no source authority
  and cannot be injected into the selected private native backend. The selected
  host/coordinator must not deep-copy delivered diagnostics without another grant;
  inspect every internal clone site. No global process/read-consumer RAM cap is
  claimed. Public readable diagnostic rows remain legitimate data views. Existing non-managed/ordinary constructors remain explicitly
  unbooked and do not qualify a native host. No new wire semantics are implied.
- A new explicit positive RuntimeDiagnosticTextLimit controls the selected host's
  message capacity. Construction checks a minimum derived from the largest of
  the actual truncation marker, the nonempty native-compilation-failure fallback
  and an explicit diagnostic-formatting-failure fallback. Too-small/unindexable
  limits refuse before ticket consumption, without clamping. A marker-only result
  is deliberate if no whole UTF-8 prefix fits; it still names the loss and stays
  nonempty. Before begin_compilation, reserve its actual String capacity,
  one actual diagnostic-array row, the actual bounded-buffer/diagnostics and
  supported-build Arc<RuntimeFailure> headers, then allocate/check empty capacity.
  The native compiler grant and this buffer must both succeed before consuming
  the queued ticket; on either failure all partial owners drop before their loans
  and the queued item remains intact. No per-program guessed byte constant.
- On actual compiler failure, while its original Fault remains under the compiler
  grant, format into that already-owned buffer with a writer that refuses growth.
  Format is cold. Verify Native Fault's formatting closure allocates nothing.
  The writer reserves explicit suffix room, preserves UTF-8, and appends a visible
  truncation marker if the configured diagnostic limit is exceeded. No silent
  loss and no default/misinterpreted input: only diagnostic text has this declared
  bounded policy. After formatting, empty/whitespace-only text is replaced by the
  declared nonempty native-compilation-failure fallback, which fits the validated
  minimum. A formatter failure unrelated to capacity emits the distinct declared
  formatting-failure fallback. Both are explicit diagnostic policies; they do not
  reinterpret source input. CompilationFailed remains the actual outcome. All formatting
  storage remains under the diagnostic loan. Then destroy Fault/compiler-input
  owners before returning their program entitlement; coordinator retains the
  diagnostic byte loan with the result. Success drops unused diagnostic storage
  before its loan and retains the real managed P normally.
- The private compiler grant needs a runtime result path so a failure can be
  formatted before retaining an error-P. Existing direct combined controls may
  retain Result<NativeProgram,Fault> as before. Never report an error-P as Prepared.
- Add explicit snapshot diagnostics bytes and a programs_released readiness check:
  no program/native roles, healthy state and only separately named diagnostic
  bytes remaining. is_empty keeps its literal all-bytes-empty meaning. Native
  family teardown may leave coordinator/read-only diagnostics retained and still
  charged. Reusing the same backend/storage for another session retains that
  charge; queued work can proceed if remaining bytes fit. Diagnostics confer no
  native-family/source authority and cannot reopen an ended family.
- Pre-ticket resource errors should use typed allocation-free BackendError
  variants for RuntimeStorageError/static state. Existing Message(String) stays
  for legitimate trusted ordinary backends; update local tuple constructors.
  Do not allocate a diagnostic String merely to report failed byte reservation.

This bounds the SELECTED HOST's delivered errors. Existing canonical coordinator
internal control failures and non-managed backends have their own constructors;
this design does not claim those already have native runtime-ledger admission.
Their correct scope/limits remain part of the final complete 10B audit. A generic
trait/constructor alone does not certify another backend.

Required controls: failure->retry with last diagnostic retained; current/audible
identity unchanged on denial; queued-vs-editing input; Pending/Live/Retiring roles
unaffected by diagnostic loans; total-byte exhaustion and poison/overflow; failed
buffer capacity/allocation cleanup; UTF-8 truncation explicitly marked; pre-ticket
refusal with no compiler call; no allocation while finalizing reserved diagnostic
text; held RuntimeObservation extends actual charged diagnostic lifetime; native
teardown distinguishes program release from charged diagnostic ownership. Check
actual layouts/allocator requests on current and MSRV builds. Full feature gate
and fresh uncommitted/evidence reads remain required for final integration.

Related new preparation method for review context: SessionPreparationStorageQuote
prices actual private session headers, typed renderer/identity/scheduler/publication
arrays, one exact-stream copy and command wrappers. TransportActivationStorageQuote
prices bounded history/suffix/optional-loop books, checked gate/history/placement,
commit, exact crossing expansion and returned activation headers. Crossing bound
is stamped event count * maximum (1 + note magnitudes) * maximum parameter target
instance count; a restore has at most one nonempty unprotected span per instance.
A session includes one ACTIVE activation-array population plus ALL command-credit
populations, because collection can free every command credit while active arrays
remain in its scheduler. Program/control/renderer and temporary stamping plan
views are separately fully charged by the private NativeActivationGrant. No
sharing credit or all-remaining-budget grant. Three actual native-session controls
exercise that consumer; canonical owner/session/sequence qualification, replacement
scratch/retirement and recording PCM integration still remain required.


First design findings were reported before repair: readable public rows permit
caller-created deep copies; positivity alone does not ensure marker/fallback
space or validate nonempty output. The revised frame defines the caller/system
accounting boundary and derives the checked minimum/fallback policy explicitly.
These are changes to the reviewed ownership/text conclusion and need a focused
reread before implementation. No claim is made that removing a Clone trait can
prevent an external caller from allocating its own copy of readable text.
