# Phase 10C initial transaction-history slice

Date: 2026-11-05
Scope: Phase activation, bounded work plan and the first in-process transaction
history implementation. This is not a Phase 10C exit or product GUI delivery.

## Delivered behavior

Application Core retains the original whole-transaction snapshots plus an
applied-prefix history position. Undo/redo uses the existing opaque prepared,
reserved and published operation path, publishes a fresh revision and schedules
runtime work separately. Allocation and Script-name floors remain monotonic;
restoration returns existing identities without minting them again.

Only a successful new forward commit replaces the redo suffix. Failed, stale,
foreign, no-op and dropped preparations preserve it. Undo/redo remains available
at the history-unit cap. Actual restored records determine the sorted affected
references and compile impact. A nonempty cursor-only transition is Complete at
a fresh revision with empty affected/created lists and None compile impact.
Editor-only restoration also retains None impact.

Assets are shared across captures. The tests undo the sample import itself and
redo it from history with the same blob address. Publication allocates nothing;
all restoration preparation respects the logical document, preparation and
owner-lifetime admitted-asset limits.

## Review and verification

The declared review scope is relative to the worktree at turn entry, which
already contained 246 status entries (untracked directories collapsed). Those pre-existing changes were
preserved. Baseline source commit: `6eabd5a8d584474d879c2b48e35f1e1358f2b261`.
No staged changes or commit are part of this delivery.

Independent reader: Claude Code, restricted to Read/Grep/Glob, slash commands
and MCP disabled, no delegation. Both reader processes exited successfully.
The [initial read](phase-10c-history-initial-review.txt) found a receipt-contract
contradiction, two stale authority statements and missing asset/budget tests.
The repair derives actual restoration effects, specifies the cursor-only case,
updates the statements and adds those tests.

The [focused reread](phase-10c-history-focused-review.txt) found no blocking
defects and confirmed all four original findings repaired. Its remaining test
gap is repaired without changing production code: the runtime test activates
and drains initial work before undo, then asserts the actual Plan ticket;
editor restoration checks that no ticket is queued; restored IDs must appear
in affected and not created. These test-only repairs receive author self-audit
and affected gates under the repository review protocol, not another broad read.

All 32 commands in the complete repository gate passed. Following the final
test-only repairs, formatter, workspace Clippy/tests, mixed-project Clippy and
headless all-target checks passed again. All 11 focused history tests and all
52 documentation-checker tests pass. The [quality receipt](phase-10c-history-quality-results.json)
retains commands, exit statuses, output digests and scope hashes. The final
navigation/status consequences receive the fast documentation gate and author
diff review. The first slice is qualified; Phase 10C remains active.

## Remaining boundaries

Snapshot storage is provisional; ADR-0015's final representation awaits retained
memory measurement. Gesture grouping, saved-history identity, dirty state,
manual save/autosave/recovery, reclamation and remote-author policy remain in
[the 10C work plan](../phase-10c-work.md). Owner-lifetime asset retention is not
orphan collection. No persisted format, frontend protocol, shipping dependency
or unsafe-code change is introduced.
