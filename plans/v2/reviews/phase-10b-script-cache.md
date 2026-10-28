# Phase 10B Script cache ownership and diagnostic transfer

Status: checked cache component under fresh-reader waiver, 2026-10-28.
No phase exit.

ScriptCache now owns one fallible fixed sorted map instead of a growing BTreeMap.
Requested graph encounter order, repeated compilation/source-work charges,
last replacement, sorted NodeId lookup and final diagnostic provenance/order
remain unchanged. The compiler and controls consume the same source and edges.
A cache failure discards every partial owner. No grammar, persisted meaning,
shipping dependency, protocol or unsafe code changes.

NoteScriptCacheStorageQuote computes checked backing bounds without allocation
from a borrowed graph-ID slice before cache construction. Private callers replay
borrowed iterator factories over map keys, slices and immutable legacy reports;
no owned iterator is cloned. Import no longer collects a second graph-ID vector.
The quote conservatively counts all Script nodes in each requested within-cap
graph occurrence, including inactive nodes. It uses actual fixed-entry Layouts,
the existing compiler construction/program/diagnostic bounds and typed compiler
diagnostic-slot counts. Oversized preflight exposes one diagnostic slot; its
existing byte bound and compilation behavior are unchanged. Quoted inactive
source is never compiled or charged to source work.

Existing topology quotes cover both import-inventory and cache-analysis passes.
Missing and topology-count-oversized graphs contribute no slots/analysis allocation;
the actual analyzer refuses those before construction. Quotation skips them
without returning their semantic error, preserving earlier work/control/compiler
errors and import's inventory-before-compile order. It performs no semantic
analysis or spine selection. Byte/count/Layout overflow is a storage refusal.
Construction bounds sum occurrences, including replacement overlap, and add cache,
diagnostic-output and inactive-inventory arrays. Retained bounds include the
cache's nested program/diagnostic owners and output/inactive arrays. Material,
inline headers and the full NativeProgram/runtime grant are separate.

After execution or import checking, cache consumption reserves an exact fallible
output vector at the actual summed diagnostic count. Each Diagnostic and its
String move into NoteScriptDiagnostic in sorted node order with the original
graph/node provenance. There are no message clones. Programs and cache entries
are destroyed as ownership transfers. Reservation, nonempty/over-grant and fill
refusal publish no partial result. Import's inactive inventory also uses checked
fixed storage. Existing allocator/layout/grant/insertion checks govern the map
and vectors; no new Clippy allowance is introduced.

Seven new project tests compare the real cache/import paths with the frozen
3cc00592 BTreeMap builder and old diagnostic-copy/inventory loops. They compare
work, full code, constant bits, inputs, graph/node keys and diagnostics across
repeated/reordered/missing graphs, valid/malformed source, active/inactive scripts,
control failures and exact/short source-work budgets. Count-cap and cyclic topology
cases check first-error order. Frozen cache programs also produce complete
identical material through the unchanged execution path; canonical scripted
preparation returns the same diagnostic rows. Oversized inactive source stays
inactive, including Source-output graphs.

Actual allocation-counter witnesses verify allocation-free quotes, construction
peaks, exact retained cache backings and failed-owner cleanup, including retained
compilation diagnostics. Consuming transfer allocates exactly its output array
(and nothing for an empty result), with no String allocations. Real reservation,
layout, aggregate, over-grant and nonempty-result faults refuse and release all
cache owners. Existing fixed-map fill/refusal tests and complete material/Script
FP/math/stack/rendering/recording witnesses remain covered. No dependency added.

The frozen cache, import inventory and diagnostic chain match their parent after
canonical rustfmt, preserving literal string content. Only shared imports/types,
receiver/caller/name/visibility and a lifted diagnostic-expression wrapper adapt
the old code. Its BTreeMap, graph collection, growing inactive vector and cloned
message/collect behavior remain independent of the new quote/map/transfer.
Compilation, graph-analysis and control-evaluation algorithms are shared; the
compiler quote gains the typed slot accessor and preflight slot metadata. Initial
targeted Clippy caught let-and-return in the new frozen wrapper; the unchanged old clone/collect expression is returned directly. No
post-code-review Rust repair was needed.

The [quality receipt](phase-10b-script-cache-quality-results.json) retains all
19 successful final core commands, eleven Rust source hashes, log hashes,
package-qualified summaries, exact oracle audit and reader provenance.
synth_project_v2 has 153 passing library tests; synth_script retains 171 and all
six portable integration tests pass. The final core gate has no warnings/errors.
The [document gate](phase-10b-script-cache-document-gate.json) checks the final
three Markdown files. No feature, dependency, build configuration or phase exit
calls for the additional complete-gate matrix.

The [design consultation](phase-10b-script-cache-design-review.txt) and
[code read](phase-10b-script-cache-code-review.txt) found no concrete defect.
Readers used configured gpt-6.1-terra with fresh context; no independently
attested provider metadata is claimed. They read without edits, tests, delegation
or synth MCP. Completed tool FINAL_ANSWERs have no numeric CLI status. These are
same-family reads under AGENTS.md's authorized waiver, not different-family
independent reviews. The
[restricted Claude attempt](phase-10b-script-cache-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The user
selected Terra fallback and prohibited Gemini/agy. No merge or release.

The full NativeProgram compiler/preparation inventory and runtime-byte grant,
actual native combined-host/private PCM qualification, recording replace/recovery,
job consumers, adapters and all 10C–10E obligations remain required under the
full Phase 10 objective.
