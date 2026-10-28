# Phase 10B exact reference and projected-note admission storage

Status: checked note-admission component under fresh-reader waiver, 2026-10-29.
No phase exit.

Exact compiled admission now uses an exact fallible sorted reference/lifetime
array instead of a growing HashMap. Positions, relative-time walk records and
retained event copies also use the shared checked reservation/fill helper.
Incremental order, plan, note-context, issuer, duplicate/address/release checks
keep their original semantic order before density and the shared commit walk.
Reference lookup ordering is private; labels reach no event ordering or seed.
Fresh table identity is still issued before walk allocation, and later storage
refusal never rolls it back. No new lifecycle is introduced.

Projected note construction uses a fixed sorted array of borrowed key/input
pairs, with exact targets/references arrays for D dispositions and edges/events/
origins arrays for E=2P emitting endpoints. Keys and payloads are never cloned.
logical_key then target are called once per accepted input in original order;
the same first duplicate, foreign or missing-target diagnostic stops the walk.
Comparison count/traversal remains private, and the unstable Rust trait contract
now explicitly excludes target identity derived from that traversal. The original
rate/event/work checks, work totals and total edge key (position, release-first
kind, musical tick, input tie order) are unchanged. Issuer construction remains
after edge/reference reservation; a later refusal consumes its unique identity.

ExactNoteBuildError carries the existing admission failure inline, removing its
infallible error Box. The cause and moved event-origin vector remain available;
failed admission owns no additional error allocation. Resource refusals use the
existing typed ScheduleStorageError through exact stream/build errors, distinct
from semantic failures. This changes an unstable native Rust error API and no
persisted, wire or separately supported external contract.

ExactAdmissionStorageQuote counts actual positions/lifetimes/walk/event-copy
Layouts plus the existing fresh identity-table and shared commit backing bounds.
ProjectedNoteStorageQuote adds targets, borrowed keys, edges, references,
temporary events and origins to that complete exact-admission bound. Key Layouts
include fat references for unsized LogicalKey types. Capacity-only quotation
assumes every input emits. Counts/Layouts/byte sums are checked without allocating,
calling intents/comparators, minting or issuing a reference. Retained accessors
reconcile actual vector capacities; failed admission retains only origin backing.
These conservative construction sums may include different phases and are bounds,
not measured maxima or CPU/latency claims.

Borrowed plan/input, inherited projection/map/payload backings, opaque callback/
Ord/destructor allocation and side effects, caller placement, subsequent stream
clones and native graph/preparation owners remain separate charges. Native
callbacks still require audit when composing the full native grant. Quotes
exclude allocator overhead and inline headers. No complete NativeProgram/runtime
entitlement is supplied by this component.

Six new library tests compare 1200 mixed and 1200 paired exact-stream families
and foreign issuer refusal against frozen 932c049e admission. Another 600
projected families run under full/event/work limits, alongside explicit overlap
and tie cases, against the frozen builder. Complete events normalize only fresh
global issuer labels; ordinals, origins, work, callback traces, first errors and
non-Clone payload drops remain compared. Quotes invoke no callbacks. Actual
retained capacity, overflow and checked sorted insertion/full/index guards are
verified. All exact and projected array/shared-walk reservations and the separate
identity-helper reservations are faulted, checking cleanup and consumed table/
issuer identities with the existing safe library allocation-event guard.

Three new integration tests independently measure public exact/projected
construction peak and retention using the existing allocation-counter dependency.
Sized and unsized string keys, inherited String payload heaps, empty/finite
lists and omitted inputs fit the composed quote. Retained error origins reconcile
with separately counted inherited projection/map deallocation; duplicate and
out-of-order refusals leave no new backing. The failed-origin witness retains
the cause/vector without a Box. No allocator implementation or dependency changes.
Existing projected collapse, callback, ordering and runtime-use tests also pass.

The frozen exact/projected bodies match their parent exactly after canonical
rustfmt with declared import/caller/type/visibility adapters. Their old HashMap,
BTreeMap and allocations remain. An oracle-local original builder error preserves
the old boxed variant; frozen projected admission calls frozen exact admission.
The shared bounded lifecycle is unchanged from the parent. The oracle therefore
does not substitute the new lookup implementation for its own reference.

The [quality receipt](phase-10b-exact-storage-quality-results.json) retains all
19 successful final core commands, eleven Rust hashes, log hashes, qualified
library/integration results, exact oracle audit and review provenance. The
default synth_engine_v2 library run has 1156 passing tests and one pre-existing
ignored test; all three new integration tests pass. The gate has no warnings or
errors and includes deterministic simulator evidence. The
[document gate](phase-10b-exact-storage-document-gate.json) checks the final three
Markdown documents. No feature, dependency, build configuration or phase-exit
change requires the additional complete-gate matrix.

The [design consultation](phase-10b-exact-storage-design-review.txt) found no
blocking defect and noted the separate identity fault path; both paths are
exercised. The [code review](phase-10b-exact-storage-code-review.txt) found no
concrete defects. A test Debug requirement and Clippy duplicate_mod were repaired
before code review by deriving Debug for the non-Clone test payload and loading
the existing shared fixture once at the schedule parent. Its body is unchanged;
no allowance was added. No post-code-review Rust repair was needed.

Readers used configured gpt-6.1-terra with fresh context, without edits, tests,
delegation or synth MCP; no independently attested provider metadata is claimed.
Completed tool FINAL_ANSWERs have no numeric CLI status. These are same-family
waiver reads under AGENTS.md, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-exact-storage-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The
user selected Terra fallback and prohibited Gemini/agy. No merge or release.

Caller source/placement/later-clone owners, remaining native compiler/preparation
inventory and full runtime grant, actual native combined-host/private PCM
qualification, recording replace/recovery, job consumers, adapters and all
10C–10E obligations remain required under the full Phase 10 objective.
