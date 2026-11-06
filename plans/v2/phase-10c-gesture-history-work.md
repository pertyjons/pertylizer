# Phase 10C gesture and history reclamation work

## Bounded scope

Implement the independently confirmed gesture and preparation-fencing clauses
from the remaining delivery design: the [focused design read](reviews/phase-10c-completion-design-focused-review.txt)
confirms G1–G3 and repair 1. This component record does not itself accept save/lifecycle or product migration.
The later maintainer-approved exit scope and final adoption are recorded in
[REV-P10C](reviews/phase-10c-exit-review.md). No persisted, protocol, shipping-dependency or unsafe-code change.

## Gesture boundary

One opaque Application-owned gesture retains its original expected revision,
opaque owner token and preparation epoch. The token pins only open-owner
provenance, never an additional document or PCM snapshot. Each update replaces
its previous prepared atomic edit using ordinary operation/document/preparation/asset/history budgets.
Pointer-event count never accumulates draft operations. One prepared update is
retained between calls; old and replacement preparations may coexist transiently
under the same trusted host ownership rules as ordinary preparations. Hosts must
bound simultaneously retained gestures/preparations; this is not an RSS grant.

Finishing yields the last opaque PreparedOperation for ordinary reservation and
publication, with one whole history entry and runtime scheduling only after
publication. A rejected latest edit replaces the earlier valid draft with a
refusal; an admission failure invalidates the earlier draft. Drop publishes
nothing. Empty gestures are truthful no-ops, still with revision checks. Other
edits/undo can stale a draft; no implicit refresh, merge or rebase occurs.
A foreign owner cannot update the draft or consume its own operation counter.
No audible preview is introduced; frontend preview/revert remains a migration
consumer obligation rather than canonical mutation.

## Stable state and explicit reclamation

History-state identity is a typed open-instance/committed-operation pair; ordinal
zero identifies that open's initial root, not a request. Undo/redo derives it from
the retained applied prefix; fresh restoration revision labels do not change it.
A retained base identity survives explicit trimming of the applied prefix.
This is internal history identity, not persisted identity or a saved marker API.
Opaque owner provenance remains required for any future capture operation.

Explicit cold trim removes exactly the requested number of applied entries,
rejecting a request beyond the cursor. It preserves current canonical data,
revision, allocation/Script floors, current state identity, redo targets and the
fixed reserved array. It makes lost undo reachability explicit in its result;
there is no automatic eviction. Zero trim changes nothing.

Every actual trim advances a checked preparation epoch before changing storage.
All outstanding edits, undo/redo preparations and gesture drafts from the old
epoch are refused even when their canonical revision is unchanged. Reservation
checks private ownership first and preserves a foreign capability. An exhausted
epoch refuses reclamation without changing any state. A future asset-registry
collection must use this same fence; no asset collection is introduced here.

## Falsifiers and required verification

- Thousands of draft updates append history or accumulate retained drafts.
- A failed/latest no-op update commits an earlier valid value.
- Abandonment, stale work or a foreign owner truncates redo or moves canonical state.
- Trim changes canonical data/floors, current history identity, redo target or capacity.
- Equal cursor indices on replacement branches reuse a state identity.
- A pre-trim capability or gesture publishes against a renumbered history index.
- Epoch overflow partially trims, or zero trim needlessly invalidates work.
- Gesture update/finish bypasses Application runtime scheduling or ordinary budgets.

Use focused operation and service tests, the complete repository gate for this
feature and an independent uncommitted code/contract read before committing.
No full-phase acceptance follows from this slice.

## Delivery record

ApplicationCore and ApplicationService now provide opaque replaceable gesture
drafts. Final publication uses ordinary reservation and separately schedules
runtime work. The owner token is SnapshotLifetime, which retains only Arc<()>
provenance rather than a second complete capture. A Weak-content lifetime test
proves the original trimmed content dies after replacing a stale preparation.

HistoryStateId is independent of cursor positions and fresh undo/redo revisions.
Explicit trim preserves its current value and the retained base while removing
only the requested applied prefix. Canonical content/floors, revision, redo and
array capacity survive. Epoch fencing refuses all old preparations; no-op trim
and failed/exhausted trim preserve outstanding work.

The independent Claude Code [initial read](reviews/phase-10c-gesture-initial-review.txt)
found no blocking publication defect, but found a missing diagnostic-catalogue
entry, an extra captured snapshot, diagnostic wording and qualification gaps.
The repair adds the catalogue entry, replaces the extra capture with opaque
lifetime provenance and corrects the message. Tests additionally cover foreign
capabilities with a different receiving epoch, stale gestures with redo, fresh
entity IDs after undo/trim, and hidden Script floors while the node is absent
at trim and its original alpha-only creation is redone. The [focused reread](reviews/phase-10c-gesture-focused-review.txt)
found no defects. Both readers were read-only, with MCP and slash commands
disabled and no delegation. The earlier bounded design consultation cited above
is retained for G1–G3/repair 1 only; its separate save/lifecycle findings stay open.

All 32 commands in the complete repository gate pass on the repaired code,
including workspace/MSRV and explicit feature/release/consumer coverage. All
132 focused authoring tests pass, including the added lifetime witness. The
[quality receipt](reviews/phase-10c-gesture-quality-results.json) retains command
statuses/output digests and source hashes. Final status/navigation updates use
the fast documentation gate and author self-audit. No full 10C exit is claimed.
