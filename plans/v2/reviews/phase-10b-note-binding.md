# Phase 10B note-magnitude binding storage

Status: core/release/MSRV gates and fresh design/code/evidence reads pass under
the documented same-family waivers, 2026-10-29. No phase exit.

The note binder now uses four bounded arrays: a parameter index, played-island
scratch, magnitude records and inline prepared-tuning records. The copied scopes
HashMap is replaced by borrowed immutable IR scope queries. The parameter index
stores original node/control keys and plan-local ParameterSlot values, sorts by
key then original slot index, and selects the last matching row. This preserves
the old HashMap collect's last-duplicate rule without inventing identity from
sorted position. Build is O(P log P), lookup O(log P), with no allocating sort or
linear parameter-table search per destination. The played-island scan retains
its old note-address order and ambiguity refusal.

Magnitude capacity is the checked sum M of declared magnitude controls over all
authored IR nodes. Outputs are reserved after the ambiguity pass has refused any
second played address in the same island: each node/control can then contribute
at most once, regardless of runtime voice instances. The bound does not multiply
M by note count. Tuning capacity is the IR scope-tuning count; full-content-equal
tables share their first slot. PreparedTuning holds an inline 128-frequency table
and digest, so cloning it creates no nested heap owner. Spare M/T capacity remains
charged, including when no address is played. No shrink or boxed conversion runs.

NoteBindingShape and NoteBindingStorageQuote use typed entry counts and checked
layout/sum arithmetic without allocation or musical execution. The graph adapter
counts borrowed control declarations and scope tunings. Construction includes all
four capacities; retained output includes magnitude/tuning capacities alone.
These are requested Rust array backings, excluding allocator overhead/RSS, IR or
other compiler/renderer/shared/native custody. Existing report and persisted
meanings are unchanged; this supplies no complete compiler/native memory grant.

The private Inputs carrier groups borrowed binder inputs. Its entry creates
fresh empty outputs and retains ordinary semantic faults alongside their partial
magnitude/tuning arrays and already-written note ranges. Lowering folds that
fault behind any earlier ordinary node fault, as before. Storage errors instead
propagate immediately out of lowering, including when a node already failed;
there is no completed arena to report. All reservations/pushes use NoteBinding,
preserving the existing Lowering/LoweringLookup fault-stage controls. The old
binder argument-count allowance is removed; no new Clippy exception is added.

A complete 338a9f9c parent binder is frozen separately, with only a borrowed-input
carrier and local aliases replacing its argument list. AST extraction plus a
whitespace-normalized mechanical comparison checks its entire body from scopes
construction through final Ok. It retains the old HashMaps, Vec growth, ordering
and error paths, calling no new binder factory or quote. The existing 896a10d7
whole-lowerer oracle independently retains that old binder and other algorithms
for complete cold plan/fault/warning comparison. These cold comparisons are not
native rendering qualification.

Five controls cover:

- complete binder output/range/first-fault parity for separate islands, equal and
  distinct tunings, ambiguity, missing tuning, missing parameter/prepared record,
  no velocity, skipped unknown addresses and duplicate parameter keys;
- last-duplicate index parity and allocation-free queries/quotes, actual peak/net
  backing and output capacities, including duplicate tuning spare capacity;
- every positive binder and real-compiler refusal rank in sticky/one-shot modes
  through first success, report-bearing typed errors and zero retained partial
  bytes after cold destruction;
- complete lowered plan/first-fault/warning parity, including a too-long envelope
  preparation error and missing tuning; forced storage errors preserve their
  typed cause despite the earlier envelope error;
- zero/overflow and unplayed/empty arrays, charging spare output capacity and
  skipping zero-sized reservations.

Baseline compiler cases positively contain conversion warnings. Injected binder
failures occur after the scheduling walk that inserts them, and the returned
estimated preflight has none. This is a post-conversion cleanup witness, unlike
pre-walk factory refusal. Reserving outputs still precedes their appends, so no
allocation refusal is claimed after a magnitude/tuning record has been appended.
The missing-velocity fixture initially changed the first note address, which
could belong to the other scope and cause ambiguity instead. It now selects the
intended Envelope by stable NodeId; parent parity never differed. This was test
setup, not a production repair.

All 19 core commands and the three release/MSRV controls pass on the same five
frozen Rust source hashes. The default engine library has 1229 passed/1 ignored;
the mixed library has 1374 passed/2 ignored. Ignored names/reasons match the
preceding committed component. The release and MSRV filters each run all five
new controls.

Artifacts: [quality results](phase-10b-note-binding-quality-results.json),
[design read](phase-10b-note-binding-design-review.txt),
[code read](phase-10b-note-binding-code-review.txt),
[final evidence read](phase-10b-note-binding-evidence-review.txt) and
[document gate](phase-10b-note-binding-document-gate.json).

The author framed bounds, falsifiers and error precedence before implementation.
Fresh design and code reads report no concrete blockers/defects. Claude's recorded
weekly quota failure from the preceding components remains current; the user
authorized fresh GPT-6.1 Terra fallback and prohibited Gemini/agy. These are the
AGENTS.md same-family waivers, not qualifying different-family independence.
The final semantic/evidence read is complete and reports no concrete defects.
These waivers cannot qualify a merge or release.

Whole compiler/native grants, remaining lowerer arrays and voice/aligned/routing
maps, warnings, renderer/shared/nested custody and every other 10B obligation
remain open. Finish all 10B, then stop before 10C-E.
