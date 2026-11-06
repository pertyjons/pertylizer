# REV-P10C: Phase 10C Exit Review

| Field | Value |
|---|---|
| ID | REV-P10C |
| Status | Accepted |
| Phase | 10C |
| Created | 2026-11-06 |
| Last reviewed | 2026-11-06 |
| Reviewed source revision | Rust qualified at 85cf7aad; actual gate adoption follows approved proposal 731d2a37 |
| Roadmap outcome | [History, dirty state, save, and recovery](../master-plan.md#phase-10c-history-dirty-state-save-and-recovery) |

## Scope decision and acceptance boundary

On 2026-11-06 the maintainer explicitly approved the
[reviewed exit proposal](phase-10c-exit-proposal.md), after the summary naming
10D's mandatory recovery codec, 10E's external paths and Phase 11's GUI workflows.
This is separate from the earlier PID-INV-002 persisted-file clarification.
The approved replacement is applied in the master plan and all required
10D/10E/11 work and exit clauses. The complete gate and independent uncommitted
adoption review now pass with the prose repairs below; Phase 10C is accepted within this amended boundary.

This exit qualifies experimental Application Core and concrete development hosts.
No native codec, durable crash-order guarantee, production GUI/MCP migration,
hardware qualification or default cutover is claimed. No persisted/wire meaning,
shipping dependency, supported external contract or unsafe-code break is approved.
10D/10E/11 remain unactivated.

The [ten-work/five-exit census](../phase-10c-exit-census.md) accounts for every
original clause. The amended master gate claims only executed qualification;
original product/native obligations remain named and block their first consumer.

## Executed evidence

| Outcome | Retained evidence |
|---|---|
| Bounded shared-asset snapshot history | Accepted [ADR-0015](../decisions/ADR-0015-history-representation.md), EVD-0029 and [retained admission](../phase-10c-retained-admission.md) |
| Gestures, stable state identity and trim | [Gesture/history delivery](../phase-10c-gesture-history-work.md#delivery-record), including epoch fencing and unchanged canonical state on trim |
| Explicit off-thread dry-run/collection | [Asset reclamation](../phase-10c-asset-reclamation-work.md#delivery-record), final exclusive release, delayed credit and real compilation-ticket control |
| Coherent externally attributed history | Accepted [ADR-0019](../decisions/ADR-0019-coherent-authored-history.md) and [origin delivery](../phase-10c-operation-origin-work.md#delivery-record) |
| Canonical capture and undoable rollback | [Capture delivery](../phase-10c-canonical-capture-work.md#delivery-record), same-private-lifetime provenance, no-op/floor/branch/full-history controls |
| Saved/dirty markers and ordered save/recovery | [Save delivery](../phase-10c-save-coordinator-work.md#delivery-record), 25 unit tests, six actual atomic-file/V1-engine tests, PCM equivalence and protected lifecycle preflight |
| Actual compound restoration and live owners | [Owner/compound qualification](../phase-10c-exit-census.md#owner-and-compound-qualification): five complex round trips, all 60 operation tests, real default/mixed native runtime collection and running/joined native job retention through exact forget |

The save witness renders through the actual V1 development projection while a
real atomic writer runs; an edit and failed compilation occur while its payload
closure is parked. It proves immutable owner independence, not native V2 DSP,
instruction-level rename overlap or real-time deadlines. Native default/mixed
sampler witnesses separately prove actual runtime/source retention across
reference deletion, complete history trim and collection. Cold destruction
permits reclamation before session-end telemetry changes. The job witness keeps
its source through actual rendering, joined retention and exact terminal release.
Fresh registry plans independently verify survival/removal and credited bytes.

The private file fixture is qualified for save/export and controlled single-slot
reopen. Its test-only format and sorted recovery-offer fixture are not native
encoding or recovery-offer-order qualification.

## Named residuals and mandatory owners

| ID | Owner and stopping gate |
|---|---|
| P10C-R001 | 10E must migrate external/service/facade save/rollback and every supported persisted mutation to Application authority before exposure. All public raw-owner preparation/publication paths are covered, including every plan_legacy_* path, prepare/commit, prepare_copy and prepare_pattern_note_rack. Bare open/open_with, open_legacy_project* and copy_independent* constructors require explicit non-undoable host intent and APP-INV-005 before publication. Eligible transformations become common transactions or unsupported surfaces are removed; existing V1 project-import policy still requires a fresh untitled, unsaved document. |
| P10C-R002 | Phase 11 must migrate GUI history/dirty/save/export/autosave/recovery and import/converter/copy/note-rack workflows. No GUI capture overlay. Fingerprints, view-owned persistence and untracked-mutation escape hatches are removed only after every persisted GUI and external mutation, including R001, crosses the operation boundary. |
| P10C-R003 | Mandatory concrete 10D delivery: versioned native recovery codec, durable capture/head/order metadata and asset ownership, with crash/reopen, failed-cleanup, repeated-state and stale-head/deletion controls. 10D cannot exit with R003 open or merely reassigned. No native recovery consumer, including an earlier 10E consumer, claims/activates support before qualification. No timestamp/ephemeral-capability ordering, ID log or hidden close/discard checkpoint. |

These owners are present in both work and exit clauses of the actual master plan.
Any earlier expansion inherits its obligation before use. Strict standalone
patch/template policy remains unchanged; this handoff authorizes no V1 project
merge, native format/protocol break or early tracking removal. ADR-0039's existing
successor-decision prerequisite for 10E remains intact.

## PROCESS fail-closed justification

This uses the explicit experimental-boundary argument already independently
reviewed in the proposal. SaveBackend is a trusted public extension point, not a
type-level codec certification barrier. An author can write unqualified Rust;
that does not make it a supported native recovery implementation.

No shipping dependency on synth_project_v2 or product native persistence path
exists. The executed crate_boundary test checks the exact dev-only dependency
and consumer inventory under all features/targets. ApplicationCore consumes its
owner and exposes no mutable owner. The concrete file adapter is private test
code: a strict test-only discriminator and asset validation precede protected
binding. No native recovery codec/parser or supported durable head-order backend
is registered. Existing V1 contracts remain in force without native migration
claims. Unsupported native/product behaviour is absent from the shipped boundary,
not accepted and silently ignored. A new native or shipping consumer invalidates
that premise and must first discharge its named gate.

## Independent review and final verification

The proposal's [initial read](phase-10c-exit-proposal-initial-review.txt) required
explicit fail-closed justification, mandatory 10D delivery, retention of dry-run,
the global mutation condition and clear open-constructor ownership. The
[focused read](phase-10c-exit-proposal-focused-review.txt) found no blockers after
repairs. Its two precision notes were clarified without changing the contract.
Component/census independent reviews and source-hashed complete/repair gate
receipts remain linked in the work records above and are reused for unchanged
scope. Readers were fresh Claude Code sessions, Read/Grep/Glob only, MCP and
slash commands disabled, without delegation; none authored the reviewed change.

All 32 complete repository gate commands pass without compiler warnings or
errors. The [exit quality receipt](phase-10c-exit-quality-results.json) retains
commands, exit statuses, output digests, verified unchanged Rust hashes and the
independent review digests. The actual adoption read and approved proposal cover
the final contract; prose-only repairs and final acceptance bookkeeping receive
author self-audit plus the fast documentation gate and all 52 checker tests.
Stopping rule: a false claim, partial restoration, lost required owner, false
clean state, unreported failure, unowned consumer or weakened safety/data/protocol
guarantee blocks acceptance. Optional implementation detail does not.

The [actual adoption read](phase-10c-exit-adoption-review.txt) confirms the exact
10C replacement, every mandatory downstream gate and unchanged APP/ADR policy.
It reports four status/cross-reference defects, with no changed gate, owner or
safety/data/protocol guarantee. Author corrections repair the activation link,
put pull-forward rules in NOW, use pending-verification wording until results
exist and point the census to adopted class coverage. These corrections receive
self-audit and the fast documentation gate; no broader reread is required.
