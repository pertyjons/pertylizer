# Phase 10B: Application operations and transactions

Status: 10B-1 complete and verified under the
[quality receipt](reviews/phase-10b-1-quality-results.json), 2026-10-27.
Full Phase 10B is complete under accepted
[REV-P10B](reviews/phase-10b-exit-review.md), including the replacement inventory.
The frame below retains the historical 10B-1 scope.

## 10B-1 frame and stopping rule

Build a GUI-independent Application Core facade on the accepted 10A revision
owner. It exclusively owns its mutable document capability and accepts typed
atomic edits: create track, set parameter base value and place clip. Compound
edits validate the complete final candidate and publish exactly one revision
and one in-memory history unit, or publish nothing. Existing snapshots stay
immutable. No frontend wire schema, persisted shape, dependency, manifest,
shipping edge or unsafe code change is required.

The initial concrete vocabulary supports instrument and automation tracks,
pattern and automation placements, and amplifier level/pan plus oscillator
frequency base values. Typed graph/node ownership must match. Track creation
accepts complete metadata, role settings, optional existing instrument/target
and sends, with an empty owned automation list. It appends to authored order.
Creation and placement mint fresh IDs from the captured allocation floor;
callers cannot supply created IDs. A placement may name an existing track or
an earlier CreateTrack's typed operation position in the same atomic edit.
Existing targets must occur in the base snapshot; a guessed newly allocated ID
cannot substitute for CreatedBy.
All source slots require explicit bindings, including explicit unbound slots.
Full document validation checks source, role, ownership and referenced assets.

Every admitted call receives a facade-minted operation identity, actual base
and result revisions, effect, ordered stable-code diagnostics and explicit
created/affected lists. Affected means directly changed track, placement or
node records, sorted uniquely by entity identity. Creation order determines the
created list. References merely read by an operation are not reported as
changed. Atomic results never use Partial. Plan impact dominates Controls;
track/placement changes require Plan and these continuous parameters require
Controls. This follows APP-INV-003 in the current
[operations specification](specs/spec-application-operations.md), which defines
None/Controls/Plan. The master plan now follows that same vocabulary.
The later compile coordinator decides its internal preparation steps; this
slice changes neither the current result contract nor audible activation.

Stale/foreign revisions, invalid targets or final candidates, exhausted domain
or revision counters and logical budget failures must preserve document,
allocation, assets and history. Admitted refusals consume only their operation
ordinal. Operation-counter exhaustion rejects before admission. Equal-value,
empty and net-zero compound edits publish no revision, history or domain IDs,
report empty lists and require no compilation. The typed record diff and
prepared encoded effect must agree before publication. Missing entities use
ReferenceMissing with the same typed Entity path whether caught during an edit
or by final-candidate validation, including ordinals declared under another kind
and unavailable required roles or owners. Internal preparation/encoding/capability or
declaration-census failures use InternalFailure under the operations specification.
Full history must still permit
no-ops and must refuse actual changes without eviction or implicit non-undoable
publication.

The provisional history handoff retains operation ID, before/after immutable
captures (including assets), affected IDs and compile impact. History storage
is bounded by a trusted unit count; documents by encoded canonical byte count;
edits by operation count. These are logical limits, not allocator/RSS or OS-OOM
qualification. History storage is reserved before content publication. This
experimental in-memory choice does not decide 10C's durable or undo/redo design.

Falsifiers: a successful malformed/foreign edit, partial compound publication,
consumed domain ID after refusal/no-op, altered captured snapshot, false effect
or revision/diagnostic/ID list, history disagreement, or compile need for a
net-zero edit. Any false claim, contradiction or contract hole blocks this
slice. Optional detail does not. Final code and this frame require the complete
repository gate and an independent Claude uncommitted read; repairs to admission or
identity require a focused reread. Keep exact command outcomes in a review
receipt. No phase exit, commit, merge or push is claimed by this frame.

## Subsequent 10B work

Extend the operation vocabulary and adapter conformance, separate edited and
audible revisions through compilation coordination, add the coexistence
adapter and recording transactions, and qualify revision-pinned jobs under
ADR-0028. These subsequent obligations are now verified by accepted REV-P10B.

## 10B-1 verification

The [quality receipt](reviews/phase-10b-1-quality-results.json) retains the exact
complete repository gate commands, source hashes and independent findings with
repair dispositions. All 31 commands passed without warnings; 18 public API
and six private failure-control tests passed. Independent Claude code and
focused boundary reads accepted the implementation. The independent receipt
read accepted these bounded conclusions. This paragraph records the 10B-1
verification; the full phase subsequently closed under REV-P10B.
