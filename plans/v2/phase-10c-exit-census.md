# Phase 10C original-exit census

Status: Owner/compound controls qualified; original product exit and proposed handoff remain open. No phase acceptance. The original ten work bullets and
five exit bullets at [the master plan](master-plan.md#phase-10c-history-dirty-state-save-and-recovery) remain unchanged. The separate
product-owner proposal in phase-10c-completion-frame.md is unanswered; PID scope
approval does not authorize it. SaveHost is qualified at 350217bb with its complete gate receipt and four
retained independent review reads; it makes no product/phase-exit claim.

## Work coverage

| Work bullet | Current evidence and boundary |
|---|---|
| 1. History representation | Accepted ADR-0015, EVD-0029 committed-source measurement, retained-admission and history delivery records. Immutable asset sharing, bounded retained snapshots and explicit refusal/trim are qualified; no automatic eviction promise. |
| 2. Gestures | phase-10c-gesture-history-work.md delivery: one Application transaction, stable state identity and epoch fencing, independent of frontend origin. |
| 3. Compound atomic restoration | The operation-generic before/after mechanism is qualified, but the initial census overstated executed complex-compound undo/redo. New controls extend the actual create-and-place, delete with graph-reference cleanup, delete with editor membership/exposed-port cleanup, instrument fork/rebind and song reset/factories tests through full undo/redo, comparing the complete typed document with only allocation metadata reconciled. Targeted, complete and affected repair gates pass; independent reads confirm these controls. V1 product converters are not migrated; their persisted edits are included in the proposed GUI (Phase 11) and external (10E) operation-boundary obligations; the standalone best-effort V1-to-V2 converter already belongs to 10D under ADR-0102 and must publish a new unsaved lifetime with explicit non-undoable open intent. All public raw-owner preparation/publication paths remain unqualified as Application history edits: every DocumentRevisionOwner::plan_legacy_* path (including the existing in-document plan_legacy_project_import), generic prepare/commit, prepare_copy and prepare_pattern_note_rack. The frame's pending class-wide proposal assigns their external/public mutation surface to 10E before supported use and GUI import/converter/copy/note-rack calls to Phase 11 before migration. In-document changes must enter common Application history; deliberately fresh-lifetime opens instead declare non-undoability before execution. No wrapped ApplicationCore exposes its owner for mutation. ADR-0102's separate 10D fresh-project policy does not qualify existing in-document imports and does not change strict patch/template policy. |
| 4. Dirty state and escape-hatch removal | SaveHost compares actual stable history identity and tests undo, redo, branch, trim and floor-only differences. V1 fingerprints and untracked mutation hooks demonstrably remain in production GUI; their removal cannot be claimed. |
| 5. Named canonical save source | Sealed CanonicalCapture, expected revision, bounded FIFO, later-edit dirty state; real writer traces compare actual source revision/state/document/assets. No engine/GUI reconstruction. Native codec is not delivered. |
| 6. Autosave/recovery same source | Actual queued consumers use CanonicalCapture and compare exact PCM. Protected recovery loads reconstruct validated assets and original path. In-memory incarnation/FIFO fences are delivered; durable crash ordering requires a versioned codec and is not inferred from timestamps. |
| 7. Large assets and history bounds | EVD-0029, conservative history admission, explicit trim; canonical PCM sharing and capture pin controls. No RSS/allocator or useful product-depth promise. |
| 8. All active owners and explicit GC | Actual history, compile ticket, generic snapshot/lease, rollback, save queue, recovery and failed cleanup controls exist. Initial runtime/job tests only removed notes/tracks while samples stayed current, so they did not execute orphan collection. New native runtime and paused real native-job controls remove every sample/map/instrument reference, trim all history and collect while the actual owner remains; only cold runtime retirement or exact terminal job forget may allow actual payload reclamation. Targeted, complete and affected repair gates pass; independent reads confirm these controls. |
| 9. External history policy | Accepted ADR-0019 and origin delivery bind Local/External at admission through atomic, gesture, recording and proposal/replay paths. No authorization or principal identity claim. External adapter migration is still absent. |
| 10. Atomic/permission/recovery lifecycle | SaveHost calls the existing real atomic writer; tested failure preserves file/path/marker and Unix mode, aliases refuse and symlink replacement retains V1 semantics. Offers, supersession, old slots, failed cleanup custody and preflighted runtime retirement have concrete controls. Native recovery codec and product integration are not delivered. |

## Exit coverage

| Original exit | Current result |
|---|---|
| Every persisted application operation undoable/declared, no frontend bypass | Application AtomicEdit uses common history; explicit lifecycle disposition, trim and GC are separately non-undoable. Production GUI/MCP bypass removal remains unfulfilled. |
| Undo to saved reports clean without subsystem fingerprints | SaveHost semantic-history control passes; V1 product dirty authority remains. |
| GUI/MCP/autosave/recovery/rollback equivalent for same named revision | Development consumers compare actual canonical sources including PCM, with rollback restoring semantic content at a fresh revision. GUI/MCP product clauses remain unfulfilled. |
| Save proceeds while audio renders from canonical data | Real V1 development-projection engine loop remains live through complete atomic writer return; edit and failed compilation occur while writer is parked. This proves independent owners and real writer usage, not native V2 DSP, instruction-level rename overlap or deadlines. |
| Undo/redo, dirty/recovery correct with failed compile/stale revisions/large assets | history/tests.rs runtime_compile_failure_does_not_block_undo_or_rewrite_canonical_history and abandoned_stale_and_foreign_preparations_cannot_move_history; canonical_save failed-compile/dirty/manual/autosave sequence; save/tests.rs stale_capture_request_preserves_the_accepted_queue_marker_and_sequence and recovery_queue_and_closed_failed_cleanup_keep_large_pcm_pinned_until_actual_retirement; actual protected corrupt-asset refusal. The added owner and complex-restoration controls are qualified by actual execution and independent review, rather than inferred from generic tests. |

## Proposed residual owners, not adopted

The pending choice proposes product GUI obligations (including converter edits)
in Phase 11 and product MCP/external obligations (including converter edits) in
10E. The separate durable recovery-order codec prerequisite is proposed for 10D,
before any native/product recovery consumer and at latest before Phase 11. This
10D proposal is explicitly not adopted; the current 10D text has no such
recovery-metadata obligation yet. No native recovery consumer is qualified by
this census. The gate would
claim Application/development-host qualification only. Production V1 remains on
its existing contract, and must not be presented as migrated. Each first real
consumer is blocked on its named obligation. Until maintainer approval and an
explicit reviewed gate rewrite, no residual is adopted and the original exit
cannot close.

Falsifiers: a current Application mutation bypasses common history; a restored
compound loses references/identity; any actually held owner loses its PCM during
collection; a false clean or ambiguous recovery head; a claimed product migration
that is still V1; or a dependent phase can consume recovery before codec/order
qualification. Accepted decisions and measurements are reused, not reopened.

The [initial census audit](reviews/phase-10c-exit-census-initial-review.txt)
identified missing actual owner/compound witnesses and converter ownership.
The [owner/compound read](reviews/phase-10c-exit-owner-compound-initial-review.txt)
confirmed those witnesses, then required clearer converter classification and
stronger observation/registry checks. The
[focused reread](reviews/phase-10c-exit-owner-compound-focused-review.txt) confirms
the repaired runtime timing, independent registry checks, asset-set comparison
and editor-deletion restoration. Its remaining converter inventory gap is repaired
by the explicit whole-class proposal above and in the completion frame. The [bounded documentation reread](reviews/phase-10c-exit-census-final-review.txt)
finds no defects after the class-wide repair. Its non-blocking reading risk is
clarified using ADR-0102's existing rule: every supported V1 project import opens
a fresh untitled, unsaved document; no merge feature is authorized. No original
phase gate or proposed residual is accepted.

## Owner and compound qualification

The five actual compound controls exercise create/place, graph-reference cleanup,
editor membership/exposed-port cleanup, instrument fork/rebind and song reset with
factories. Undo/redo compares the complete typed document with only allocation
metadata reconciled, checks fresh revisions and stable identities, retains the
original transaction/cursor semantics and compares source asset IDs/pointers in
both directions. All 60 operation tests pass.

The runtime witness compiles the actual native sampler from a 131,072-frame mono
source (524,312 canonical payload bytes), activates/renders it, removes all sample
references and retained history, and performs collection. The old runtime still
renders its PCM. Only cold host destruction allows reclamation, before the
session-end observation changes. Both default exact and mixed owning-session
hosts execute this control. The real native-job witness pauses after a rendered
block, removes references/history and collects while Running, then checks the
joined retained record and exact forget. Separate follow-up registry plans prove
pinned survival and actual removal; released-byte/count credit is checked against
that independent state. The test-specific decode grant is 1,000,000 bytes.

All 32 complete repository gate commands pass. After test-only strengthening,
every affected gate command passes again, including workspace tests/Clippy, the
whole mixed sampler bridge suite, both headless all-target configurations and
mixed-project MSRV. No production Rust, feature, dependency or build contract
changes. The [quality receipt](reviews/phase-10c-owner-compound-quality-results.json)
retains base/final source hashes, output digests and commands. Final status prose
receives the fast documentation gate and all 52 checker tests. Independent readers
were fresh Claude Code sessions with Read/Grep/Glob only, slash commands and MCP
disabled and no delegation. This qualifies the added controls; it is not an exit
acceptance or adoption of the still-pending product handoff.
