# Phase 10B portable Script parser storage

Status: checked parser component under fresh-reader waiver, 2026-10-28.
No phase exit.

The portable Note parser now quotes AST construction before lexing and uses
fallible storage for root arrays, child expressions, list growth, copied text
and diagnostic messages/compaction. One grammar runs with explicit Host and
portable storage policies. Host parse retains growing allocation and its
infallible return type. Native resource refusal returns the first typed error
through parse_note_portable, the existing portable compiler Result and the
canonical NoteScriptError::Storage conduit. A latched failure exposes virtual
EOF, stops further allocation and prevents publishing the whole partial owner.
Ordinary syntax errors retain their previous partial AST and diagnostics inside
Ok. No grammar, persisted meaning, dependency or unsafe code changes.

PortableParserStorageQuote is readonly and allocation-free. For source length N
within the existing cap, root capacities count the relevant keyword substrings
or equals bytes. AST copies consume disjoint token text, bounded by N bytes.
Child allocations are limited to 3*(N+1) Expr slots. Argument/array list pushes
are limited to 2*(N+1); checked doubled grants charge 8*(N+1) Expr slots including
old/new reallocation overlap. D=16*(N+1)+128 Diagnostic slots cover malformed
recovery, with two arrays for compaction and D maximum-sized static messages.
The existing lexer quote is added separately. Every layout, counter, requested
and granted capacity and insert is checked. The construction bound deliberately
overcounts allocations that can occur at different times; no timing result is
used as a performance claim.

ExprChild replaces Box<Expr> with a private one-element Vec. Portable construction
reserves exactly one slot fallibly; Host uses its ordinary growing constructor.
Immutable Deref and delegated Debug preserve expression visitor/format behavior.
This is a clean Rust API change under standing approval, with all repository
consumers covered. A zero-slot sentinel exists only during failed recovery and
cannot escape the resource-error boundary. The old heap-backed depth traversal
is now a bounded nonallocating walk; the existing depth-32/descent-64 diagnostic
and cursor behavior remain unchanged.

Seven new language tests compare full Host/native ASTs and diagnostics with the
frozen d6495f71 parser. They cover declaration/expression/list families,
output spellings, malformed recovery, 1200 deterministic malformed streams,
maximum-sized inputs and depth boundaries. Actual storage helpers receive
allocator/grant/aggregate faults; mid-parse injected faults check first-error
retention, no further allocation attempts and refusal at the real Result
boundary. One new project test independently measures actual public-parser
construction/reallocation/compaction with the existing allocation-counter
dependency, reconciles retained bytes with every AST/diagnostic backing and
checks allocation-free quotation and oversized-source refusal. No dependency
was added. Existing portable FP/math/two-megabyte stack, formatter, compiler,
rendering and recording tests remain covered.

The frozen parser body matches its parent exactly after whitespace, two
visibility changes and the growing ExprChild constructor adapter. Its preamble
imports the frozen original Host lexer. The native lexer was already bounded
in the parent and is unchanged here. The original heap-backed depth traversal
remains in the oracle; it does not call the new traversal or storage policy.
A stale assertion in the list fault test was corrected before code review:
failed growth preserves the existing list item. No post-review source repair.

The [quality receipt](phase-10b-script-parser-quality-results.json) retains all
19 successful core gate commands, eleven source hashes, log hashes, qualified
library summaries, oracle audit and reader provenance. synth_script has 164
passing library tests; synth_project_v2 has 145. The six portable integration
tests also pass. The core gate has no warnings or errors. The
[document gate](phase-10b-script-parser-document-gate.json) covers the final
three Markdown documents. No feature, dependency, build configuration or
phase-exit change calls for the additional complete-gate matrix.

The [design read](phase-10b-script-parser-design-review.txt) found no concrete
defect or unresolved asymmetry. The
[code read](phase-10b-script-parser-code-review.txt) found no defect. These were
fresh gpt-6.1-terra readers configured with fork_turns=none; no independently
attested provider metadata is claimed. Readers performed their own read without
edits, tests, delegation or synth MCP. Tool-delivered terminal FINAL_ANSWERs have
no numeric CLI exit code. These are fresh same-family reviews under the approved
AGENTS.md waiver, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-script-parser-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed; the
user selected Terra fallback and prohibited Gemini/agy. No merge or release.

This component does not bound compiler tables/diagnostics, program/cache
retention or the full compiler/native grant. Actual native combined-host/private
PCM qualification, recording replace/recovery, job consumers, adapters and all
10C–10E obligations remain required under the full Phase 10 objective.
