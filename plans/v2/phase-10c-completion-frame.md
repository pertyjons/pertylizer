# Phase 10C completion frame

Status: Complete under the maintainer-approved scope on 2026-11-06. Final
verification and accepted exit are recorded in [REV-P10C](reviews/phase-10c-exit-review.md).
The [reviewed proposal](reviews/phase-10c-exit-proposal.md) is adopted in the
master plan, including every required downstream work/exit edit. It does not
activate a later phase or claim the product paths delivered.

## Delivered scope and carried owners

The [work record](phase-10c-work.md), [original-exit census](phase-10c-exit-census.md)
and [save delivery](phase-10c-save-coordinator-work.md#delivery-record) retain
component evidence and independent reads. The authoritative amended gate is
[the master plan](master-plan.md#phase-10c-history-dirty-state-save-and-recovery).

- P10C-R001: 10E owns external/service/facade migration, canonical save/rollback,
  immutable external origin and the entire public raw-owner preparation/publication
  class before supported use. Bare new-lifetime constructors are not product
  open handlers; explicit non-undoable intent and APP-INV-005 remain required.
- P10C-R002: Phase 11 owns GUI history/dirty/save/export/autosave/recovery and
  import/converter/copy/note-rack workflows. Tracking/bypass removal requires
  every persisted GUI and external mutation, including R001, to pass the boundary.
- P10C-R003: 10D must deliver and qualify the concrete versioned native recovery
  codec, durable capture/head/order metadata and asset ownership before it exits.
  No native recovery consumer, including an earlier 10E consumer, activates first.

Every later expansion inherits the obligation before its first consumer. All
public raw-owner plan_legacy_* and prepare/commit/copy/note-rack paths are covered;
their model/constructor use is not qualified as Application history. ADR-0102
still requires fresh untitled, unsaved V1 project imports and does not authorize
project merge; strict patch/template policy is unchanged. No persisted/wire,
shipping dependency, supported external contract or unsafe-code break is granted.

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

## Acceptance stopping rule

A false clean state, partial compound restoration, lost required owner, unreported
failure or unowned first consumer blocks acceptance. The experimental boundary
and test-only codec are not native durable recovery qualification. The complete gate and independent adoption review pass as recorded in REV-P10C.
