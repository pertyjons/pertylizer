# Phase 10C work and delivery record

Activated: 2026-11-05, by maintainer instruction following accepted REV-P10B.

Status: Complete under the maintainer-approved scope on 2026-11-06; accepted
exit and final verification are recorded in [REV-P10C](reviews/phase-10c-exit-review.md).
The historical slice text below records its original delivery scope. The
amended master gate and named downstream obligations govern current acceptance.

## Scope and stopping rule

Implement the [master-plan 10C work and exit gate](master-plan.md#phase-10c-history-dirty-state-save-and-recovery).
10D format/conversion, 10E service migration, GUI migration and physical Phase 9
qualification are separate. Do not claim phase acceptance from the first slice.
An incorrect restoration, invisible mutation, false clean state or lost asset
blocks the relevant slice; optional implementation detail does not.

## First slice: transaction history

Use the complete before/after captures already produced by 10B and an applied
prefix cursor. The initial internal snapshot implementation has subsequently
received [ADR-0015 storage acceptance](decisions/ADR-0015-history-representation.md).
It defines no persisted history format. It avoids writing
and maintaining an inverse for each operation while the canonical vocabulary is
still developing. Immutable asset blobs are shared. Full document serialization
is retained per distinct snapshot. The later admission/retention qualification
below selects storage, without choosing product budgets or useful history depth.

Undo and redo use Application's existing opaque preparation/reservation path,
so canonical publication and runtime scheduling retain their existing ordering.
Every restoration creates a fresh revision, preserves allocation and Script-name
floors, and derives affected references and compile impact from the actual
restored records. A nonempty position change is Complete even if reconciled
content is identical, with empty affected/created lists and None impact. An empty request is a no-op
but still checks the expected revision. A new successful edit replaces the redo
suffix; failed, stale, dropped and no-op work cannot do so. A full history refuses
new forward edits until undo makes room for branch replacement; eviction is not
introduced here. Transactions from any current in-process caller use this same
history. The later accepted ADR-0019 and origin delivery settle explicit attribution
within that shared history.

Falsifiers, written before acceptance:

- A compound transaction exposes an intermediate undo state.
- Undo/redo resurrects a revision, decreases allocation floors, reuses a created
  ID or rewrites the original transaction records.
- Failed or abandoned publication moves the cursor or destroys redo.
- Full history blocks undo/redo or prevents a valid replacement branch.
- Canonical restoration depends on compile success or bypasses runtime scheduling.
- Asset capture copies blob bytes, or canonical publication allocates.
- Restored content bypasses the ordinary document/preparation/asset budgets.

Verify with focused history tests, the complete repository gate and one
independent review of the declared 10C diff. Existing uncommitted 10B work is a
baseline, not authored by this slice. No commit may absorb that work implicitly.

## Subsequent slices

1. Qualify [retained backing admission](phase-10c-retained-admission.md).
   Extend restoration qualification to deletion/recreation and retained asset
   pressure. The [retention experiment](evidence/phase-10c/EVD-0029-history-retention.md)
   supplies committed-source allocation controls. Retained-byte accounting,
   admission and [ADR-0015](decisions/ADR-0015-history-representation.md) storage
   acceptance are complete at the qualified committed candidate and its exact
   measured revision.
   [Explicit applied-prefix trim](phase-10c-gesture-history-work.md#delivery-record)
   is now qualified. [Orphan asset collection](phase-10c-asset-reclamation-work.md)
   is qualified at the Application registry boundary. Save/recovery and delayed-job
   consumer controls remain required when implemented; it must account for all owners;
   ordinary admitted-registry retention alone is not GC.
2. [Gesture grouping](phase-10c-gesture-history-work.md#delivery-record) is qualified
   at the Application transaction boundary. [ADR-0019](decisions/ADR-0019-coherent-authored-history.md)
   now accepts coherent local/external history with immutable admission origin.
   [Origin metadata](phase-10c-operation-origin-work.md#delivery-record) is now qualified
   through the common runtime and recording paths. Remote adapters retain their own migration gate. Compound operations
   remain one history unit. Every persisted mutation must declare undoability.
3. Stable in-memory history-state IDs now exist; add the saved marker and dirty
   state independent of monotonic revision labels. Test undo to saved, redo away, branch replacement and evicted markers.
   Allocation floors must not prevent semantic clean-state recognition.
4. Add revision-pinned manual save, Save As and Export Copy with ordered atomic
   publication and permission preservation. Failed saves preserve file/path/
   marker; edits after capture remain dirty. Respect existing format contracts;
   10D owns the native V2 package and any separately approved format change.
5. Feed autosave, recovery and rollback the same canonical capture. Exercise
   compile failure, stale requests, concurrent rendering and large assets;
   qualify snapshot equivalence across all save paths without claiming 10E
   adapter migration before those adapters exist.
6. Audit every 10C work item and exit bullet, run the required gates, obtain an
   independent exit review and reconcile current authorities before acceptance.

## Delivery state

The first transaction-history slice is complete at the boundary recorded in
[the delivery record](reviews/phase-10c-history-delivery.md). The complete
repository gate, affected test-repair rechecks and independent reviews are
retained there. [Retained backing admission](phase-10c-retained-admission.md)
is also qualified and committed at `9dc5cb01bfa0a8c0c25d22ad08522b245b2205a7`.
Its exact committed-source retention rerun passes all controls and independent
semantic review. ADR-0015 is accepted for bounded snapshot storage with explicit
conservative overcharge/refusal consequences. No phase exit is claimed.
[Gesture drafts, stable state IDs and explicit history trim](phase-10c-gesture-history-work.md#delivery-record)
are also qualified, including checked epoch fencing of outstanding preparations.
[Orphan asset collection](phase-10c-asset-reclamation-work.md#delivery-record)
is qualified, and ADR-0019 accepts coherent local/external history policy.
[Immutable origin metadata](phase-10c-operation-origin-work.md#delivery-record)
is qualified, including compound/gesture attribution and delayed recording attempts.
[Canonical capture/rollback](phase-10c-canonical-capture-work.md#delivery-record)
is qualified. The maintainer-approved PID scope and [save coordinator design](phase-10c-save-coordinator-work.md)
pass independent consultation. [The save coordinator delivery](phase-10c-save-coordinator-work.md#delivery-record)
now qualifies saved markers/dirty state and ordered save/recovery at the
experimental development-host boundary. The original full-exit audit and missing owner/compound controls are qualified
in [the census](phase-10c-exit-census.md). The maintainer approved the reviewed
handoff on 2026-11-06. [REV-P10C](reviews/phase-10c-exit-review.md) owns final
acceptance and P10C-R001/R002/R003; no product migration is claimed by these
component deliveries.
