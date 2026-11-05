# ADR-0015: History representation

| Field | Value |
|---|---|
| ID | ADR-0015 |
| Status | Proposed |
| Phase | 10C |
| Created | 2026-11-05 |
| Last reviewed | 2026-11-05 |
| Related | EVD-0029, APP |
| Supersedes | — |
| Superseded by | — |

## Durable boundary

The history representation determines which immutable document and asset owners
must survive undo, save/recovery, compilation and runtime jobs. That ownership
boundary binds 10C and later 10D consumers. The next retained-byte admission
slice needs a concrete representation to charge. Existing count, encoded-length
and asset limits already constrain inputs, but do not directly admit the
requested typed/encoded history backing measured here. The experiment does not
derive a worst-case typed-backing bound from encoded size. A new byte policy
must preserve these existing controls and must not silently discard undo data.

This record is a proposal. Exploratory observations over an uncommitted
worktree cannot satisfy the committed-source acceptance requirement in
[the evidence rules](../evidence/README.md). No current persisted or protocol
contract is changed, and the existing internal snapshot implementation remains
provisional until acceptance. Default memory limits and eviction policy are not
selected here.

## Decision boundary

Select a representation and its required admission policy for the current
canonical transaction vocabulary. Preserve whole-transaction undo/redo, fresh
restoration revisions, non-decreasing identity floors and immutable assets.
Do not select a serialized history format, remote-author undo semantics,
product defaults, garbage collection or a new project schema.

## Evidence

[EVD-0029](../evidence/phase-10c/EVD-0029-history-retention.md) frames the
requested-allocation experiment. Its observations are explicitly exploratory,
not accepted evidence. The existing [initial history qualification](../reviews/phase-10c-history-delivery.md)
qualifies restoration behavior separately from storage selection.

The current status quo retains complete typed document backing and encoded
bytes for each distinct captured revision, while sharing immutable PCM blobs.
The allocator experiment measures current behavior, not an alternative design's
memory or execution cost. It cannot establish that snapshots are optimal.

## Options

1. **Typed inverses.** Store an inverse per operation. This could reduce scalar
   edit retention, but the full creation/deletion/reference and Script-floor
   vocabulary needs independently qualified inverse behavior. It is unbuilt and
   unmeasured here; no claimed byte saving is an observation.
2. **Before/after domain fragments.** Retain changed records and their reference
   closure. This makes touched records the intended storage unit, but requires
   restoration rules across all roots, ordering and identity floors. It is
   unbuilt and unmeasured here.
3. **Persistent document structures.** Share unchanged document substructure
   between revisions. This could preserve snapshot semantics while reducing
   duplication, but the current model does not supply general persistent sharing of its
   editable collections.
   Its retained cost and preparation cost need their own symmetric experiment.
4. **Bounded complete-document snapshots with shared immutable assets.** Keep
   the implemented representation, add a separate retained-byte admission limit,
   and keep the existing history-unit, encoded-document, preparation and asset
   limits as independent controls. This preserves the already qualified restoration path and has a
   measured current cost; it accepts duplication of unchanged authored records.

## Proposed decision

Recommend option 4 for the next implementation slice. Add direct retained-byte
admission alongside the existing count and encoded-document limits; this is a
more explicit memory policy, not a claim that current history is unbounded. Before accepting the
representation or enabling larger histories, add independently reviewed
retained-byte accounting and admission for the actual snapshot representation.

The existing `ProjectSnapshot::retained_storage_bytes` already quotes complete
reachable backing for one pin, without sharing credit. Adjacent ordinary history
entries share a captured revision between after/before pins. Summing that quote
per pin would deliberately overcharge shared captures and asset payloads; it
must not be presented as unique retained memory. Evaluate this existing quote
and its supported-build witnesses before introducing another counter.

The charge must cover retained typed backing, encoded document bytes and
history metadata/capacity. The existing owner-lifetime asset budget remains
separate: immutable PCM must not be copied for every history entry. Any sharing
credit must name and validate the shared owner; a conservative overcharge must
be explicit. Logical requested-byte accounting does not promise an RSS limit.

Admission and reservation must preserve the document, position, redo suffix and
identity floors on refusal. Undo/redo needs a separately tested allowance for
its reconciled current snapshot and preparation, including a full history and
Script-floor growth. This proposal does not promise that an arbitrarily small
new byte limit can accommodate every historical restoration.

No automatic eviction or asset collection follows from this choice. Current
owner-lifetime admitted assets remain pinned. Saved positions, external
snapshots, recovery, active compiles and jobs need explicit ownership and
retention rules before reclamation is introduced.

## Consequences and risks

- Accepted cost if selected: unchanged authored records and their encoding are
  duplicated per captured revision; small edits can consume a full document's
  backing. The first restoration can retain an additional unshared current
  snapshot even though later cycles remain steady in the tested range. Its
  allowance must cover that copy as well as preparation. A byte limit makes
  supported history depth explicit.
- Safety control: byte admission precedes publication and has refusal tests;
  asset custody and non-decreasing identity floors retain their existing rules.
- Revisit condition: representative projects require useful history depth that
  cannot fit a selected product budget, or preparation cost becomes unacceptable.
  Then measure fragments or persistent structure against the same semantics and
  asset/owner controls before replacing the implementation.

## Specification update and acceptance prerequisites

On acceptance, update APP's provisional storage section with the implemented
retention charge, limit and restoration policy. Until then APP is unchanged.
This is a new in-memory policy, not approval to reinterpret native files.

Before acceptance, in this order:

1. Implement and qualify retained-byte accounting, admission and restoration
   allowance, with required gates and independent contract/code review.
2. Commit the complete qualified candidate, preserving unrelated work. This
   includes admission and the updated measurement harness/fixture.
3. Rerun EVD-0029 against that exact committed admission revision. The earlier
   pre-admission exploratory revision cannot qualify the final implementation.
   Retain the committed-source result and obtain its independent semantic read.
4. Accept the storage decision and update APP only after those prerequisites
   pass. Documentation-only status updates do not replace the measured revision.

The active 10C stream owns these prerequisites; none is discharged by this
proposal. The current exploratory records remain Active/Pending.

## Review

The method and proposal received independent read-only review with the
exploratory record. The [final focused reread](../reviews/phase-10c-retention-final-rereview.txt)
found no blocking defect after the substantive repairs. Three remaining minor
wording corrections received author self-audit and the documentation gate.
No Accepted status or phase exit is claimed.

Stopping rule: a false conclusion-affecting premise, ownership/identity hole,
unsound accounting or evidence that cannot support the selected claim blocks
acceptance. Optional implementation detail does not.
