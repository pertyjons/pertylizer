# Phase 10C operation origin implementation

Status: Qualified Application implementation of accepted ADR-0019.
Product migration remains a named downstream obligation. The later approved
phase-exit scope and final adoption are recorded in
[REV-P10C](reviews/phase-10c-exit-review.md).

## Frame and falsifier

Implement the accepted coherent history policy with typed Local/External origin.
Origin is trusted host attribution, not authorization or durable principal identity.
Local convenience methods explicitly admit Local work; origin-aware entry points
bind their supplied origin once. Neither final reservation nor publication takes
an origin. Gesture updates retain begin-time attribution, including stale refusals.
Recording captures origin at accepted arm and reuses it on preparation, explicit
reattempt and historical receipt replay. The same ordinary runtime publication
path handles both origins. No native/wire format or shipping dependency changes.

Falsifiers: an external edit skips ordinary history; compound or gesture work
splits units; an admission/refusal, foreign return, reservation or runtime result
changes attribution; undo/redo rewrites original entry attribution; delayed
recording work acquires the later caller's attribution; or adding origin bypasses
any revision, storage or quality fence. Compile-time size-based charges must
continue to include the enlarged receipt/history/recording metadata.

Qualify interleaving, redo replacement, stale local gestures after external edits,
empty/refused/dropped operations, immutable external gestures, foreign submission,
runtime scheduling and recording retries/replay. Run the complete repository gate
and independent uncommitted review before committing. Saved markers, dirty state,
save/recovery and product migrations remain separate requirements.

## Candidate and review scope

OperationResult, PreparedOperation and retained CommittedChange expose readonly
OperationOrigin. Core and service origin-aware entry points bind it during
admission; local convenience methods explicitly select Local. Gestures and
recording rows retain the original attribution. TransposeProposal also offers
an origin-aware application method; delayed callers pass the attribution captured
at request acceptance. Current offline jobs never commit canonical operations.

The initial independent read found no blocking defects and requested an explicit
symbolic-proposal route, assertions after a foreign capability returns to its
owner, and late recording refusal controls. These are implemented. The late
controls cover backend reservation failure, a newly active source and changed
quality after preparation. Size-based receipt/history/recording charges include
the enlarged metadata. No result, wire field or native serialization is extended
with an unvalidated caller principal.

## Delivery record

Seven origin tests qualify mixed-author ordering, original transaction attribution
through undo/redo, external compound branch replacement, fixed gesture origin,
stale and reclaimed gestures, no-op/refused/dropped work, returned foreign
capabilities, runtime publication and symbolic-proposal application. All 54
recording tests pass, including accepted external audio, stale refusal followed
by a successful explicit successor, immutable replay, and late backend/source/
quality refusals. External operations use the same history and runtime boundary;
there is no author-specific undo stack or non-undoable external shortcut.

The [initial independent read](reviews/phase-10c-origin-initial-review.txt)
found no blocking defects and identified the three qualification gaps recorded
above. The [focused reread](reviews/phase-10c-origin-focused-review.txt) found no
defects in those repairs. Its optional diagnostic-code assertion note does not
change the exercised outcomes and needs no further repair. Both readers were
fresh Claude Code sessions restricted to Read/Grep/Glob with MCP and slash
commands disabled and no delegation. Neither reader authored the implementation
or its frame.

All 32 complete repository gate commands pass on the final unchanged Rust
candidate, without compiler warnings or errors. The
[quality receipt](reviews/phase-10c-origin-quality-results.json) retains results,
output digests, focused-test evidence and source hashes checked before and after
the complete gate. The fast documentation check and all 52 checker unit tests
also pass after status reconciliation. Saved markers, dirty state, save/recovery,
identity durability and the final original product exit audit remain required.
