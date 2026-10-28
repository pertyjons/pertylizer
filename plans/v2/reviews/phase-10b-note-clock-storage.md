# Phase 10B note clock storage

Status: checked clock-storage component under fresh-reader waiver, 2026-10-28.
No phase exit.

Prepared project clocks reserve exact fallible tempo-point and segment arrays.
The readonly quote counts every tempo change and a baseline iff no first change
exists at zero. It checks the existing segment cap before coordinate validation
or allocation. Construction quotes the actual TempoPoint plus Segment Layouts;
retention quotes segments alone. Grant and insertion checks prevent growth.
Placement quotation first runs the unchanged binding and exact-origin guards.
Prepared clock queries and all timing arithmetic remain unchanged. A quote is a
storage bound, not successful coordinate/time validation or runtime admission.

Physical Arpeggiator observations use one sorted fixed fallible array of typed
clock point/seconds pairs. Duplicate equality and both immediate-neighbor strict
order checks retain the former BTree behavior, including nonadjacent lookahead.
Precision refusal remains a boolean relation failure. Layout, allocation and
capacity failures are distinct clock errors and propagate through the existing
placement/Arpeggiator wrappers; observations are not evicted or dropped.

For work cap W, one charged outer iteration precedes each physical step's at
most four clock calls (origin and three brackets). Each additional lookahead
bracket follows another charge and has three calls; pulse binary search has
none. Thus 4*W bounds calls and distinct entries for one render. Multiplication
and Layout are checked before exactly that many entries are reserved. Integer
rate uses zero observation entries and no observation-table allocation; its
other output/held buffers remain separately owned. Each table dies with its
Arpeggiator render, so this quote does not cover concurrent external callers.
Prepared clocks have their own exact quotes. Source/material/control/program
owners, Script compilation/VM, diagnostics, other compiler owners and the full
native ledger grant remain separate. No phase exit, performance qualification,
persisted change, shipping dependency edge or unsafe code is supplied.

Eight clock-storage tests extend/replace the former single ordering test,
raising the project library from 135 to 142 tests. They compare whole frozen
segments and seconds/tempo/interval bits across empty, zero/nonzero-first,
step and period-ramp maps with exact/short caps. Coordinate/time failures preserve precedence and release temporary
arrays. Other witnesses cover 120 shuffled observation orders, duplicates,
both-neighbor refusal and nonmutation, exact/empty/full capacities, allocation-
free quotation and insertion, placement guards and snapshot isolation. The
formerly single ordering scenario is retained within the broader comparison.
Actual physical-query traces stay within 4*W, and successful runs also stay
within four times consumed work. Integer traces have zero lookups/capacity.
Overflow reaches the existing Arpeggiator clock wrapper. Real shared helpers
exercise layout, reservation failure, over-grant and full-buffer refusal.

The original construction and BTree table are frozen from 3a311dea. Their audit
matches executable bodies after whitespace, the caller adaptation and rustfmt's
optional trailing call comma. Parent segment/query math is unchanged. The
previously frozen material Arpeggiator changes only its import to this independent
old table, so it cannot inherit the new observation implementation. Existing
material/physical/integer/compiler/render/recording conformance still runs.

The [quality receipt](phase-10b-note-clock-storage-quality-results.json) retains
all 19 successful final core Rust gate commands, hashes for eight Rust paths,
log hashes, test summaries, oracle audit and reader provenance. No source repair
followed code review. There are no final warnings or errors. No feature,
dependency, build configuration or phase-exit change calls for the additional
complete-gate matrix. The
[document gate](phase-10b-note-clock-storage-document-gate.json) covers the three
final Markdown documents separately. Command times are not performance evidence.

The [design read](phase-10b-note-clock-storage-design-review.txt) found no
blocking defect or unresolved asymmetry; the
[code read](phase-10b-note-clock-storage-code-review.txt) found no defect.
Readers performed their reads themselves without edits, tests, delegation or
synth MCP. Their configured model was gpt-6.1-terra with fresh context; no
independently attested provider metadata is claimed. Completed tool FINAL_ANSWER
statuses have no numeric CLI exit code. These are fresh same-family reviews
under AGENTS.md's approved waiver, not different-family independent reviews.
The [restricted Claude attempt](phase-10b-note-clock-storage-claude-unavailable.txt)
terminated with exit 1 because its OAuth session expired and could not be
refreshed. The user selected Terra fallback and prohibited Gemini/agy. No merge
or release is performed. Full compiler/native admission, actual combined-host
and private PCM evidence, recording replace/recovery, job consumers, adapters
and all 10C–10E work remain required under the full Phase 10 objective.
