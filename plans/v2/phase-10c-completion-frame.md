# Phase 10C remaining delivery frame

Status: Working index; no phase acceptance. The original master-plan work and
exit clauses remain in force. This index supersedes the rejected checkpoint and
floor-authority proposals formerly drafted here; those are not implementation
requirements. Current save-method detail belongs to the separately reviewed
[save coordinator work](phase-10c-save-coordinator-work.md).

## Existing deliveries and selected work

[ADR-0015](decisions/ADR-0015-history-representation.md) accepts bounded snapshot
history storage with its committed-source evidence. Gesture grouping, stable
state IDs, explicit history trim, orphan collection and immutable operation
origin have their linked deliveries in [the active work plan](phase-10c-work.md).
[Canonical capture and rollback](phase-10c-canonical-capture-work.md#delivery-record) is qualified; it does not qualify the later save/recovery consumers.

[The save coordinator delivery](phase-10c-save-coordinator-work.md#delivery-record)
now qualifies shared capture, saved markers, ordered atomic file publication,
recovery ownership and lifecycle preflight at the experimental development-host
boundary. The remaining work is the original full-exit audit and any missing
actual owner/compound controls, plus the pending product-owner decision below.
Native codec/packaging stays 10D; current product migration gates remain unchanged.
No shipping dependency, native/wire change or phase exit is claimed.

## Identity scope and rejected alternatives

The maintainer approved persisted-file scope for PID-INV-002 on 2026-11-05. The
[stable identity specification](specs/spec-project-stable-identity.md) owns the
exact rule. Within an open lifetime committed floors never decrease. Reload uses
the file's recorded mark; unpersisted allocation metadata can disappear at lifetime
end, including clean close after undo to saved semantic content. No extra ID log,
close checkpoint or saved-baseline payload pin is introduced. The clarification
and dependent summaries pass independent semantic review.

The [durability consultation](reviews/phase-10c-save-durability-consultation.txt)
records why the broader proposed authority was rejected. Earlier
[initial](reviews/phase-10c-completion-design-initial-review.txt),
[focused](reviews/phase-10c-completion-design-focused-review.txt) and
[final](reviews/phase-10c-completion-design-final-review.txt) design reads are
historical feedback on the replaced draft, not acceptance of its method.

## Original exit and pending product-owner decision

The maintainer has been asked whether to carry named product path/no-bypass
clauses to their migration gates. That decision remains pending and is not
inferred from the separate approval of PID-INV-002's scope. No original exit is
checked off from Application conformance alone.

The proposed exact owners are MCP save/rollback and external bypass removal in
10E; GUI save/autosave/recovery, GUI bypass and V1 fingerprint/untracked-mutation
removal in Phase 11 (and 10E for external surfaces). Durable recovery capture/order
metadata needs an explicitly owned versioned codec prerequisite before the Phase
11 consumer; the proposed 10D handoff is not adopted. Until approval, these remain
10C obligations under the existing master-plan exit. Every other 10C requirement
remains due regardless of that decision.

Stopping rule: a false clean state, reordered file publication, failed write
changing file/path/marker, lost required owner, partial compound restoration or
unfillable contract hole blocks acceptance. The final audit must prove every
original or explicitly amended work/exit bullet; optional detail does not block it.
