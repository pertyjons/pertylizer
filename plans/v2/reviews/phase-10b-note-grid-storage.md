# Phase 10B Note Grid topology-analysis storage

Status: verified topology-analysis storage component, 2026-10-28. No phase exit.

The canonical Note Grid topology analyzer now quotes and fallibly reserves its
entire construction backing storage before filling. Twelve fixed backings
replace growing trees, nested adjacency vectors and per-node read vectors:
borrowed sorted nodes, node state, writer keys, outgoing links, drawn
predecessors, ready heap, active stack and five retained output vectors. Static
read inventories preserve the original lists without per-node allocations.
Checked Layout sums give a construction peak and retained backing bound through
computed NoteGridStorageBytes and NoteGridStorageQuote. The pattern wrapper
adds an authored-seed backing, conservatively even when a generator may leave
that seed unused. Actual retained capacities have their own byte query.

The same legacy-read/output predicate counts and inserts virtual FinalStream
links. Those links participate in Kahn cycle detection, including inactive
readers, but only drawn predecessors enter the active closure. A minimum-ready
heap over temporary indices of stable-ID-sorted nodes preserves the old Kahn
order. Pre-sorted writer keys retain each first original edge ordinal, so
validation still reports source/target port failure, fan-out and duplicate
input writers at their original validation points. Public document edge order
is canonical EdgeId order. Allocation/layout/grant failure now has explicit
resource diagnostics and can precede structural validation. Ordinary structural
errors retain their previous precedence when reservation succeeds.

The [construction frame](../phase-10b-audio-custody-frame.md#note-grid-topology-analysis-storage-construction-and-falsifiers)
remains binding. Reservations check actual granted capacity through one shared
check, and every insertion checks capacity before filling. Tests inject both an
allocation error and an oversized backing through the real vector reservation
path; the heap uses the same grant check. Empty buffers allocate nothing.
No configuration, port string or Script source payload is copied. Node indices
are temporary analysis locations; stable authored IDs remain unchanged.

The old analyzer is retained only as a test oracle from commit 5fc51141. Its
legacy/native read inventories are independently frozen too. The original
function's SHA-256 is recorded in the copy. Author comparison confirms unchanged
algorithm text after removing whitespace, module visibility and the two calls
to frozen inventory functions. Differential tests compare complete result/error
values over 43,904 deterministic three-node graphs. The nine new tests together cover
exact graph construction total/peak/retention, conservative pattern seed bounds,
cap refusal before allocation, overflow/grant/allocation failures, parallel
inputs/shared ancestors, declaration reordering, successful inactive FinalStream
readers, Source output without virtual edges and EdgeId diagnostic precedence.
The six unit and three public wrapper tests pass. All 32 complete repository
gate commands now pass on the final seven Rust source hashes.

The [design consultation](phase-10b-note-grid-storage-design-review.txt) found
the twelve-backing method sound but identified
five falsifier/asymmetry gaps. The frame and frozen oracle were repaired before
the dependent implementation. A [focused design read](phase-10b-note-grid-storage-design-focused-review.txt)
confirms all five resolved.
Its non-blocking requests for a real reservation failure path and shared grant
checks are implemented and tested. Its formatting/module observations were
resolved by wiring the test-only oracle as a direct child of analysis and running
rustfmt; its original-function hash is not represented as covering the inventories.

This covers only topology-analysis heap backings, including the pattern wrapper.
Inline headers, allocator internals/RSS, caller-created clones, source expansion,
VM preparation, snapshot/assets, lowering, projected notes and native preparation
need separate accounting. Public quotation grants no runtime credit. The full
compiler quote, concrete native host/source authority, remaining recording work
and every whole-phase obligation remain open under the
[completion frame](../phase-10b-completion-frame.md). No persisted/wire meaning,
shipping dependency edge or unsafe code changes.


The [independent uncommitted reader](phase-10b-note-grid-storage-code-review.txt)
found no blocking code, accounting or
integration defect. Its low-severity findings are addressed by linking this
report from NOW, testing the pattern quote's overflow constructor and measuring
both cycle refusals against their quote with no surviving allocation. The
report's nine-test wording now distinguishes collective coverage from tests
that perform allocation measurements. These are test/status/wording repairs;
the reviewed production algorithm and storage formulas are unchanged.


The [author-collected receipt](phase-10b-note-grid-storage-quality-results.json)
retains exact commands, terminal outcomes, source/log hashes, named test-target
headers and summaries, oracle audit and review dispositions. The final gate has
no warnings or errors. It includes 104 canonical library tests, 334 document
tests, 102 default native-source tests and 106 mixed-source native tests.
The seven listed Rust paths match at every final command boundary and receipt
construction; this is not a whole-tree source-state claim. Normal Cargo cache
reuse is expected, and durations are not performance evidence.

One preliminary gate was interrupted during workspace-test compilation for the
minor test repairs. A later workspace-test link failed in ten targets with
undefined hidden LLVM symbols. Cargo then removed only synth_project_v2 package
build artifacts. The final complete gate passed after rebuilding on the exact
same seven source hashes. The receipt retains the failed-run diagnostic, log
hash, affected targets and the observed recovery; it does not claim a proven
root cause or treat either preliminary run as successful acceptance evidence.

All three readers ran directly through Claude Code with Read/Grep/Glob only,
disabled slash commands and strict empty MCP configuration; they made no edits,
ran no shell/tests and delegated nothing. Local per-message metadata identifies
claude-opus-5-5, a different family from the OpenAI Codex GPT-6 author. No review
waiver is used. Exit statuses are explicitly author-transcribed from terminal
tool results, separately from model metadata. Retained reader text strips
trailing whitespace and adds a final newline, which may leave bytes unchanged.

The final [documentation gate](phase-10b-note-grid-storage-document-gate.json)
binds exactly the current NOW, construction-frame and review Markdown hashes
before/after both successful fast documentation commands. These hashes must
match the committed files. No whole-phase exit follows from this component.
