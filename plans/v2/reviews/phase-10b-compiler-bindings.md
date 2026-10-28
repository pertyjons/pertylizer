# Phase 10B compiler binding-table layout

Status: verified partial compiler component, 2026-10-28. This is a partial compiler
backing-storage quote, not a complete NativeProgram byte entitlement, native
backend acceptance, PCM authority or phase exit.

The actual development compiler now uses sorted fixed-capacity Copy-entry tables
for retained authored/derived node identities and simple-kind, active-node and
modulation-matrix scratch sets. Canonical persisted collections are unchanged.
The selected actual binding supplies the authored upper bound, including inactive
patch nodes and channel/master effect nodes. A shared static performance-stage
sequence supplies both derived capacity and emission order: seven stages for
FloatHeadroom and nine for V1Saturation. Compiler binding validation repeats
immutable placement lookup rather than retaining an allocated placement vector.

Checked Layout::array arithmetic yields backing bytes before construction.
Fallible exact reservation refuses an unexpected granted capacity before filling;
new keys beyond the fixed entry limit refuse, while replacement remains in place.
Copy entries own no additional heap. Table headers belong in the eventual
containing-program header quote. This accounts for Rust capacity, excluding
allocator bookkeeping and process residency. Scratch tables are bounded here but
are not included in the retained authored/derived backing-storage quote.

Three table adversaries cover sorted insertion/replacement without allocation,
full-table refusal, layout overflow, unexpected granted capacity, zero-sized
entries and bounded set copy. Three actual compiler tests cover allocation-free
quotation under both output policies, quote/backing agreement, inactive authored
capacity and allocation-free invalid-binding/source-capacity refusal. The common
successful compiler helper also checks retained backing against its quote across
the existing effects, modulation and shared-track fixtures. Actual renderer tests
continue to check callback allocation and audio behavior.

The construction requirements and falsifiers are recorded in the
[audio custody frame](../phase-10b-audio-custody-frame.md#compiler-binding-table-construction-and-falsifiers).
Scratch tables and node/route vectors, dispositions and dormant-effect vectors,
source timing-site and effect-order trees, IR construction, scripts/assets,
contexts, projection/exact-note storage, native plans and preparation owners
remain outside a complete before-construction quote. The runtime storage ledger
still requires the private host to establish that complete quote and retain
native ownership to cold destruction. No manifest, shipping dependency, persisted
meaning, wire contract or unsafe code changes. All remaining 10B and 10C–10E
requirements remain open under the [completion frame](../phase-10b-completion-frame.md).

The [initial Claude read](phase-10b-compiler-bindings-claude-review.txt) found no
blocking code defect. It required an explicit list of excluded scratch and
disposition storage and identified two test gaps. The author clarified the
partial quote and added source-request pass refusal plus actual inactive-node
binding/audio comparison. The [focused read](phase-10b-compiler-bindings-claude-rereview.txt)
found no remaining defect in these repairs. Both readers were restricted to
Read/Grep/Glob, with slash commands disabled and strict empty MCP configuration;
they executed no tests, wrote nothing and delegated nothing.

The first report mistakenly called author and reader the same model family.
The author is OpenAI Codex GPT-6; separate local transcripts for the initial
and focused reads both record claude-opus-5-5 in their message metadata. The focused read explicitly corrects its earlier assumption.
This is a different-family review, with no review waiver. The raw initial report
is preserved rather than silently edited.

All 32 complete repository gate commands pass without warnings or errors. The
compiler source remains unchanged from that run. One test file gained the two
review repairs; eight affected formatting, Clippy, workspace/integration test,
configuration and MSRV checks pass again on final hashes. The
[author-annotated receipt](phase-10b-compiler-bindings-quality-results.json)
records both runs, seven final Rust hashes and the separate documentation gate.
The actual sampler runtime suite reports 100 passing tests after repair.

The [bounded artifact read](phase-10b-compiler-bindings-artifact-review.txt)
confirmed gate coverage and the partial conclusions. It found that only the
initial reader transcript had been recorded. The author inspected the distinct
focused session's message model fields and added both session IDs to the receipt.
This attribution-only repair changes no reviewed accounting or behavior. The
artifact reader executed no tests and inspected recorded hash consistency rather
than independently recomputing hashes.
