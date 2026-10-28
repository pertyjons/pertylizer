# Phase 10B compiler timing-site scratch storage

Status: verified compiler scratch-set component, 2026-10-28. No whole-phase exit.

The development compiler replaces its per-placement and global BTreeSet timing
sites with the existing bounded NativeSet. The keys remain the typed tuple of
note, graph and timing-node identity. Duplicate insertion remains idempotent,
and dispositions retain tuple order. Actual graph analysis and selected stream
spines still determine which sites are emitted; inactive nodes are not output.

A readonly, allocation-free quote visits the supplied snapshot and request
patterns. It counts Delay/Ratchet nodes, including inactive nodes, within the existing raw
source and source-graph node caps. It uses NativeLimits.source.graph.nodes,
not the separate DSP node cap. Successful source preparation checks all raw
notes and every needed graph before site emission. A clipped oversized input
therefore either retains its original source refusal or, for unused seeds,
emits no sites. The counting and emitting paths share the node predicate.
The global bound sums request counts; the local bound takes their maximum.
Each local set is destroyed before the next request. Layout arithmetic checks
the sum of these two simultaneously live backing allocations before either
set is built. Fixed-set construction checks the actual granted capacity.

Six new tests exercise the combined backing allocation and overflow, zero-
allocation quotation, source/DSP cap distinction, exact raw/graph caps, inactive
nodes, shared-graph deduplication, reordered declarations and requests, duplicate
request refusal, unused oversized graphs, and raw-source/active-graph refusal.
The cap-distinction case imports an ordinary real source, then adds canonical
inactive nodes using the allocation authority: the fixture importer has its own
smaller graph-analysis limit. It does not claim import support for that larger
graph. Both mix policies compile the enlarged canonical source. The reorder
case compares actual rendered samples. Two existing selected-stream tests are
also included in the eight passing targeted tests.

The [construction frame](../phase-10b-audio-custody-frame.md#compiler-timing-site-storage-construction-and-falsifiers)
is binding. This quotes only two compiler scratch-set backings. It excludes
inline headers, source analysis, context/input/disposition buffers, IR, scripts,
assets, compiled plans, projected notes and native preparation. It grants no
runtime credit or private native recording authority. The full compiler quote,
native host, recording replacement and all phase acceptance gates remain open.
There are no shipping dependency, persisted/wire contract or unsafe-code changes.

The design consultation found no blocking defect. Its cap-name ambiguity was
resolved by naming source.graph.nodes explicitly and testing it against a
smaller DSP cap. The uncommitted reader found no defect in the quote logic,
but identified missing adversaries for the two clipped walks and a per-note
generator head. Added exact-count tests isolate each cap with timing nodes past
the cutoff, for active and unused patterns. A real per-note generator/timing
chain now verifies that its unused raw seed does not prevent timing-site output.
All eight selected tests pass. The duplicate TimingSiteEntries wrapper was
removed in favor of existing BindingEntries. The focused read confirms all
three repairs and the integration. Its remaining formatting suspicion is contradicted by the completed zero-exit cargo fmt
--check on the same five source hashes; no source repair is warranted. A
non-blocking loose bound assertion in the earlier case is superseded by the
exact-count adversary.

The [design consultation](phase-10b-compiler-timing-sites-design-review.txt),
[uncommitted read](phase-10b-compiler-timing-sites-code-review.txt) and
[focused read](phase-10b-compiler-timing-sites-focused-review.txt) ran directly
through Claude Code with Read/Grep/Glob only, disabled slash commands and strict
empty MCP configuration. They ran no shell commands/tests, edited nothing and
delegated nothing. Terminal tool results report exit zero for each reader.
Local per-message model metadata identifies claude-opus-5-5, a different family
from the OpenAI Codex GPT-6 author; no review waiver is used.

All 32 complete repository gate commands pass without warnings or errors on the
five listed Rust hashes, unchanged at every command boundary and receipt
construction. Default sampler-runtime integration contains 102 passing tests;
the mixed-source feature run contains 106. The [author-collected receipt](phase-10b-compiler-timing-sites-quality-results.json)
retains exact commands, outcomes, source/log hashes and test summaries. Reader
exit statuses are explicitly transcribed from terminal tool results; local model
metadata is recorded separately. Saved reader text strips trailing whitespace
and adds one final newline, which may leave bytes unchanged. Source-state
coverage is limited to those five paths at the recorded boundaries. Normal
Cargo cache reuse is expected; durations are not performance evidence. The
preliminary run was explicitly interrupted during workspace-test compilation
to repair review findings and supplies no acceptance claim.

The final [documentation gate](phase-10b-compiler-timing-sites-document-gate.json)
records the exact NOW, construction-frame and review Markdown hashes before and
after the two successful fast documentation commands. Those hashes must match
the committed files. The full compiler quote, native host and phase exits remain
open under the [completion frame](../phase-10b-completion-frame.md).
