# Phase 10B note preparation cache/program metadata

Status: verified metadata component under fresh-reader waiver, 2026-10-28.
No phase exit.

Seed selection, graph seed decisions, control graphs/cache, program cache,
program stages, copied program controls and raw onsets now use fixed fallible
backings. A readonly metadata quote counts actual raw hosts, N+1 outer entries
and clipped node counts for every graph reference, conservatively including
unused/repeated references. Source bodies, graph analysis, VM/Script caches,
source partition/material/diagnostics and clocks remain separately owned.
This computed backing quote grants no runtime credit.

SelectedNoteIds is a closed crate-internal fixed sorted ID vector. Source
preparation borrows it in place of its former BTreeSet seam, preserving empty
selection and ignored unused ornaments. Its storage belongs to this metadata
quote, outside the source-body quote. Sorted fixed maps replace seed decisions
and nested control/program maps. They preserve replacement, sorted key iteration
and first-encounter preparation: pattern first, then canonical note-pool order.
Controls borrow root configs; program control copies preserve the original granted
capacity and stages reserve the whole analyzed graph's node count. Canonical
node pools are searched directly without another node lookup allocation.

The quote includes both original and copied control backings per reference.
There remains one program per distinct graph, including a graph shared by pattern
and note roles. Its executions still receive their distinct hosts. Raw onset
sorting/duplicates, stream spine, seeded/tempo decisions, scalar qualification,
fan-out and unsupported-stage rules retain their original behavior. Layout,
allocation and grant/capacity refusals are explicit; no filled backing grows.
Inactive or unused oversized graphs are counted conservatively but never forced
through analysis or execution by quotation.

Seven new tests compare seed/control/program preparation with test-only frozen
originals, including first-encounter cache traversal. They cover shared/distinct
roles, scalar samples, stage/control contents, unused over-cap graphs, inactive
unsupported data, source/graph refusals, empty inputs, reordered declarations,
authored order, tempo inventory and diagnostic priority. Fixed table/set
construction, replacement, copying, exhaustion and injected layout/reservation/
grant failures use actual helpers. One distinct-reference witness measures the
complete metadata allocation sum exactly against the quote, with separately
quoted source-body and graph-analysis allocations removed explicitly. All 118
library tests pass. All 32 complete repository gate commands pass on eight
frozen Rust source paths under the recorded waiver.

The [construction frame](../phase-10b-audio-custody-frame.md#note-preparation-cacheprogram-metadata-construction-and-falsifiers)
was reviewed by a [fresh gpt-6.1-terra reader](phase-10b-note-preparation-storage-design-review.txt),
which found no blocking defect or
unresolved asymmetry. Claude again failed OAuth authentication and could not
refresh, so the user's specified fallback and AGENTS.md fresh same-family waiver
apply. This is not a different-family independent review and will be recorded
as a waiver in the commit. No merge or release is authorized by that waiver.

The remaining full compiler/native grant, actual native source authority and all
whole-phase exits remain open under the [completion frame](../phase-10b-completion-frame.md).
No persisted/wire meaning, shipping dependency edge or unsafe code changes.


The [fresh uncommitted code reader](phase-10b-note-preparation-storage-code-review.txt)
also found no defect. Both were new gpt-6.1-terra agents with no inherited session
context; they read without edits/tests, synth MCP or delegation. Their model
configuration is recorded from explicit spawn requests, not independently
attested provider message metadata. Their completed final answers are retained;
no numeric CLI exit status is claimed for agent reads. The
[unavailable Claude attempt](phase-10b-note-preparation-storage-claude-unavailable.txt)
returned exit 1 and supplies no design/code acceptance. The commit names the
fresh same-family waiver; it does not convert it into an independent family read.

After the code read, the two owned selection/map wrappers received must_use
annotations. Author audit and final gates cover this annotation-only repair;
preparation semantics and storage formulas did not change. No focused
boundary reread is required for it.

The [author-collected receipt](phase-10b-note-preparation-storage-quality-results.json)
records exact commands, terminal outcomes, log/source hashes, named target
headers/summaries, pinned-oracle comparison and explicit waiver provenance.
The final gate has no warnings or errors. It includes 118 canonical library,
334 document, 102 default native-source and 106 mixed-source native tests. Source
coverage is limited to the eight listed Rust paths at command boundaries and
receipt construction. Normal Cargo cache reuse is expected; command durations
are not performance evidence.

The final [documentation gate](phase-10b-note-preparation-storage-document-gate.json)
binds exactly NOW, the construction frame and this review's current Markdown
hashes before/after both successful fast documentation commands. Those hashes
must match the committed files. Whole-phase acceptance remains open.
