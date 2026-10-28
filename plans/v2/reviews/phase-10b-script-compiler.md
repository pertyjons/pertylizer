# Phase 10B portable Script compiler storage

Status: checked compiler component under fresh-reader waiver, 2026-10-28.
No phase exit.

The native Note compiler now bounds its own tables, code/constants/input arrays,
copied names, diagnostic migration/formatting and compact outputs. One compiler
runs with Host and bounded storage policies. Host retains growing allocation and
its infallible entry points; native construction returns its first typed storage
error through the existing Result and canonical NoteScriptError::Storage conduit.
Emission stops allocating after failure. The outer Result discards partial output.
Language errors still retain their original complete diagnostics and no program.
No grammar, bytecode meaning, persisted contract, dependency or unsafe code changes.

PortableCompileStorageQuote runs before parsing without allocating. It includes
the already-qualified lexer/parser bounds and fixed compiler arrays with checked
actual Layouts and exact fallible grants. Body/output roots, child slots and list
items bound reachable expression nodes; each visits emission once, with at most
16 local operations/constants. Code/constants/inputs each reserve 128*(N+1)
slots, including array-prefix storage. Metadata counts source keyword/equals
substrings. Native bindings and params are rejected before copying/interning;
their tables remain empty. Copied array/state/local names have at most N bytes.
The quote conservatively covers intermediate and compact arrays together.

Compiler diagnostics add 32*(N+1)+128 slots to the parser bound. Two readonly
formatting passes count then write exactly into fallible storage without growth.
Individual messages are limited to 2*N+256 bytes. Aggregate compiler messages
allow 256 bytes per compiler diagnostic plus 4*N authored text bytes; moved parser
message capacity is charged separately. Allocation, layout, count, grant, write,
insert and aggregate refusal all retain the first resource error. Resource errors
are never reported as syntax errors. The FP-environment refusal still precedes
oversize diagnosis. Oversized input quotes only one preflight Diagnostic plus
128 message bytes, with no source scan or parser construction.

Successful native code/constants/inputs compact into exact fallible arrays.
The program bound uses the existing instruction, array-storage and source limits.
retained_backing_bytes reports the compact program's backings without cloning;
its private compiler controls the exact code/constant grants. Params are empty
and native inputs own no text. The inline header and caller cache are separate.
The real public allocation witness independently reconciles all retained bytes,
including diagnostics, against actual allocator results and checks peak overlap.
The reported byte bounds are backing-layout bounds, not allocator overhead or
performance measurements.

Seven new language tests compare native Note and all Host dialects with the
frozen 0049027c compiler, including the note-param option. They compare full code,
constant bits, inputs, state/source counts, param declarations and diagnostic
spans/order. Expression/stateful/array/name/channel families, 400 malformed
streams, maximum/deep input and explicit instruction/array/source cap failures
are covered. Formatter tests inject actual allocator, layout, over-grant,
write/count and aggregate faults. Mid-compile fault budgets verify stopping and
the real Result boundary. One new project allocation-counter test measures
allocation-free quotation, real construction/formatting/compaction, exact retained
program/diagnostic bytes, rejected native bindings/params and oversized preflight.
No new dependency is introduced. Existing portable FP/math/two-megabyte stack,
formatter, canonical compilation, rendering and recording tests remain covered.

The frozen compiler body matches its parent after canonical rustfmt and two
entry visibility adaptations, preserving literal string content. It shares unchanged original public types and the
unchanged parser, but retains its own original preflight, compiler, formatting,
constant-folding, name-resolution and emission implementations. It does not call
the new storage policy or quote. Source comparison and actual allocation counting
are separate witnesses.

The [initial code read](phase-10b-script-compiler-code-review.txt) found a real
failure-path defect: constant interning subtracted from an empty vector when an
earlier diagnostic allocation had already failed. A 30-budget injected regression
reproduced the debug panic before repair. Capturing the pre-insert index removes
the subtraction; failed insertion remains internal and the outer Result refuses.
The [focused reread](phase-10b-script-compiler-repair-review.txt) found no remaining
defect in that repair or analogous post-insert assumptions. Initial workspace
Clippy also caught three manual slice-size calculations in the project witness;
size_of_val preserves their totals without an allowance. The entire core gate
was rerun for the final frozen source. The
[design consultation](phase-10b-script-compiler-design-review.txt) found no blocking
defect and authored no constraints.

The [quality receipt](phase-10b-script-compiler-quality-results.json) retains all
19 successful final core commands, six Rust source hashes, log hashes, qualified
library summaries, oracle audit, the reproduced pre-repair panic and review
provenance/dispositions. synth_script has 171 passing library tests and
synth_project_v2 has 146; all six portable integration tests pass. The final core
gate has no warnings or errors. The
[document gate](phase-10b-script-compiler-document-gate.json) checks the final
three Markdown documents. No feature, dependency, build configuration or phase
exit calls for the additional complete-gate matrix.

Readers used configured gpt-6.1-terra with fresh initial context; no independently
attested provider metadata is claimed. They read without edits, tests, delegation
or synth MCP. Tool-delivered FINAL_ANSWERs have no numeric CLI status. These are
fresh same-family reads under AGENTS.md's waiver, not different-family independent
reviews. The [restricted Claude attempt](phase-10b-script-compiler-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The user
selected Terra fallback and prohibited Gemini/agy. No merge or release.

Caller cache/diagnostic retention and the full NativeProgram compiler/native
grant remain required integration. Actual native combined-host/private PCM
qualification, recording replace/recovery, job consumers, adapters and all 10C–10E
obligations remain open under the full Phase 10 objective.
