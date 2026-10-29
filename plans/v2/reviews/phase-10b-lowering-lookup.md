# Phase 10B primary lowerer lookup storage

Status: core/release/MSRV gates and qualifying Claude design/code reads pass.
Fresh same-family evidence read passes under the documented waiver, 2026-10-29.
No phase exit.

Primary lowering indices now use seven fixed live arrays: sorted compensation
and conversion records, incoming cable payload/groups, and three known-NodeId
optional buffer/state/prepared-slot tables. An incoming-row sort workspace is the
only additional construction backing. Reservations and insertions are checked;
no table grows or shrinks. Missing values retain their old absent meaning, and
known-key replacement keeps the previous value. An unexpected foreign insert or
invalid private incoming range is a typed LoweringLookup capacity refusal.
Internal sorted position never becomes a node identity or execution slot.

Incoming payloads retain source-NodeId/EdgeId ordering within each target port.
Repeated source cables keep their EdgeId tie. Groups reserve edge-count capacity,
so inspection and quotes charge spare capacity rather than used group length.
The output separately scans for the original first-authored cable into its first
port, matching the old or_insert rule instead of choosing a sorted arrival.
Validation admits one Output, so that one scan introduces no quadratic pass.
Copied kind/scope maps are replaced by existing immutable indexed IR queries;
there is no new node scan or mutable graph view.

LoweringLookupStorageQuote checks layout/count/sum arithmetic without allocation
or musical execution. A typed shape and an immutable graph/validation/latency
adapter price live arrays and construction overlap. Compensated edges are counted
from nonzero paths.edges entries, not compensation_records, which counts runtime
instances. Construction is a conservative bound. Actual live backing uses Vec
capacities, including spare groups. This is requested Rust backing, not allocator
overhead/RSS. These arrays live during lowering and do not become CompiledPlan
output owners. Existing IR/cache/analysis, inputs and later arrays are separate.

A separate fault stage preserves the scheduled-input owner's reservation ranks.
Every new storage/range failure propagates into the established analysed-preflight
refusal with no partial plan. Index allocations happen before the scheduling walk;
no conversion warning has been inserted at these fault ranks, so its absence is
not evidence of partial-conversion cleanup. The existing warning rebuild runs.
Voice-output/aligned nested maps, binder maps, routing-tag maps, other temporary/
retained arrays and warning storage remain open; this supplies no full compiler,
renderer or native grant.

The parent 896a10d7 oracle retains original HashMaps and complete lower, output
and note-binder algorithms. Name/test visibility and borrowed argument carriers
plus local aliases/call redirects are the only adapters. The carriers keep the
old helper bodies within the argument lint limit without adding an exception.
AST extraction and mechanical author comparison verify all three complete parent
bodies; the original never calls the new primary-index factory or node tables.
The production binder still has its old scope/slot maps; only its two input
slot-table argument types change to the new get-compatible tables.

Full ordinary lowered plans, recorded faults, inserted counts, compensation
history and warnings match the parent on Script/delay, reversed compensation
forks with repeated cable sources, feedback, three-/zero-instance channel routing
and missing-tuning cases. The missing-tuning branch is explicitly asserted.
Compensating forks assert that compensation exists. Direct query controls compare
compensation/conversion and ordered incoming values with old map construction;
slot controls check absence, replacement and ID-sorted consumption with values
that differ from key/position. Quote and query/update paths allocate nothing.
The factory counter bounds construction peak and checks exact live-capacity
attribution. Every positive named reserve is faulted in sticky and one-shot modes
through the first success, without retained partial bytes. The actual compiler
sweep returns the estimated preflight with the typed stage and frees all new
owners when the whole outcome is dropped cold. Impossible layouts, foreign
updates and invalid range handling have explicit controls.

The [design consultation](phase-10b-lowering-lookup-design-review.txt) found no
blockers; its compensated-edge/unit observation is reflected in the adapter.
The fresh restricted Claude CLI
[code read](phase-10b-lowering-lookup-code-review.txt) inspected the declared scope.
The [attempted Claude evidence read](phase-10b-lowering-lookup-claude-unavailable.txt)
returned terminal exit 1 at its weekly quota, before reviewing. The user's
session-authorized fallback requested GPT-6.1 Terra in a fresh context with no
author history. Its [initial evidence read](phase-10b-lowering-lookup-evidence-terra-initial-review.txt)
found no other concrete scope/evidence defect and required accurate review-method
wording. The [focused fallback read](phase-10b-lowering-lookup-evidence-review.txt)
checks that correction. This is the approved fresh same-family evidence-review
waiver, because no qualifying different-family reader was available; it is not
an independent-family read. No merge or release is involved. The code read found no blocking defect. Its two documentation findings
were repaired: namespace/ordering/voice comments were restored in their proper
locations, and the public shape/quote API explains its ownership, units and
conservative bounds. No runtime behavior changed in those repairs. The earlier
passed core run is retained as superseded; the complete final core gate was
rerun on the final comment/document bytes. Claude readers have Read/Grep/Glob only. Terra receives read-only filesystem
commands and performs no edits, tests, delegation, MCP or synth calls. No provider/model-version attestation is inferred. Mechanical current
source/log/review SHA recomputation is supplied by the author; readers inspect
recorded provenance. The initial Terra reply inferred that the linked placeholder
held the quota output; the author checked that it still said Pending. The actual
quota output is retained separately above; the requested method correction is
valid regardless of that location error. The first
[focused follow-up](phase-10b-lowering-lookup-evidence-terra-focused-review.txt)
found the same attribution left in the receipt's top-level method field; it now
explicitly distinguishes Claude design/code from the Terra evidence waiver.

The [quality receipt](phase-10b-lowering-lookup-quality-results.json) records
five frozen Rust sources, all 19 final core and three release/MSRV commands,
terminal results, source/log/review hashes and parent-body comparisons. Five new
controls are included in 1221 passing default library tests (one pre-existing
ignored) and 1366 passing mixed-library tests (two pre-existing ignored). The [document gate](phase-10b-lowering-lookup-document-gate.json)
binds final NOW/frame/report bytes and the 52 checker tests. Remaining maps/
arrays/warnings/renderer/shared/nested storage, caller clones, complete native
grant, actual combined-host/private PCM qualification, recording replace/recovery
and concrete jobs/adapters remain required 10B work. Complete all 10B then stop
before 10C-E. No persisted/wire meaning, shipping dependency, manifest, unsafe,
feature/build configuration, merge, release or phase-exit change.
