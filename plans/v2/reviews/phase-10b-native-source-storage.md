# Phase 10B native source assembly storage

Status: checked assembly component under fresh-reader waiver, 2026-10-29.
No phase exit.

The native development compiler now reserves exact fallible backing for its
source contexts, projected inputs, replacement disposition array and Core
TempoChange adapter records. Checked insertion cannot grow these arrays. The
input capacity remains the combined material limit, preserving source/material
validation before a later projection-count refusal. Contexts and complete source
payloads move as before. New resource errors carry typed causes without formatting.

The final report bound counts one unqualified marker, one possible static master
marker, channel/master effect nodes, voice nodes, selected placements, one
configured-resource marker and quoted global timing sites. Effect mappers emit
at most one dormant field per accepted node; matrix and inert-node reports are
disjoint. The replacement owner is reserved before moving inherited graph
reports, then placement/configured/timing reports retain their original order.
The old graph disposition allocation remains a separately charged graph owner.

SourceAssemblyStorageQuote counts these four actual Layouts, the adapter changes
separately from tempo-map construction, timing sets, interval projection and
projected/exact note admission. Downstream capacity is the smaller of material
and projection limits because projection refuses an excessive list before its
own arrays. Its conservative construction sum may include nonconcurrent phases;
it is a backing bound, not a measured maximum or CPU/latency claim. Retained
accessors reconcile actual context/report/map/projection/note capacities.

Core quote constructors now accept borrowed tempo ticks and typed producer
metadata before a CompiledPlan exists. Existing slice/for_plan entry points use
the same calculation. A private native ProducerShape supplies both the quote and
actual declarations; mixed ownership uses the selected compiled span rather
than total voices. Quotation does not move the existing mixed-total validation
out of graph declaration construction. Actual plan ranges, compiled producer and
stealing policy must match before source-array construction. Quotes allocate
nothing, execute no sources and issue no identities.

This is a partial assembly quote. Graph/plan/sampler storage, shared placement
preparation, nested context paths/diagnostics, snapshots/assets, existing formatted
error strings, external destructors, later copies, allocator overhead and inline
headers remain separate owners. No whole-compiler measurement is compared with
this partial quote. Full compiler/preparation inventory and runtime grant remain
mandatory before managed native qualification or phase exit. These changes add
no persisted/wire meaning, shipping dependency, feature or unsafe code.

Six default source-storage tests and one mixed-only test measure readonly quotes,
actual retained capacities, all four array backing allocations and separate
actual tempo-adapter peak/retention. Every reservation is faulted through both
the helper and real compiler, with zero net new bytes after refusal. Layout,
allocator, excess grant, full insertion and overflow guards use the real helpers.
Mixed tests verify selected compiled capacity, wrong-plan refusal and the
original mixed-total diagnostic. Two new Core integration tests compare metadata
quotation with for_plan and borrowed tempo-tick quotation with slice quotation,
without allocating; both integration binaries now have four passing tests.

The frozen source assembly and tempo adapter match parent a8349f31 exactly after
canonical rustfmt and declared import/caller/visibility adapters. Original growing
arrays remain in the oracle. Shared graph construction is unchanged except the
semantically equivalent producer-shape declaration factorization, checked by
mixed metadata and refusal tests. Parent comparisons cover both output policies,
repeated and empty sources, material refusals, every projection variant, complete
source/filter/target records and contexts, time endpoints, references/origins,
work, dispositions and real rendered audio. Only fresh global labels are
normalized. Explicit witnesses reach both voice filters, zero-duration suppression,
actual frame collapse, both channel/master dormant effect fields and an inert
voice node; cases cannot pass merely by never reaching the named outcome.

The [quality receipt](phase-10b-native-source-storage-quality-results.json)
retains all 19 successful core commands, thirteen Rust hashes, log hashes,
qualified test summaries, exact oracle audit and review provenance. The default
engine library has 1156 passing tests and one pre-existing ignored test; the
default source integration has 108 passing tests and its mixed variant has 113. The gate has no warnings/errors
and includes deterministic simulator evidence. The final
[document gate](phase-10b-native-source-storage-document-gate.json) checks these
three Markdown documents and runs the documentation-checker tests. No feature,
dependency, build configuration or phase-exit change needs the additional complete
repository matrix.

The [design consultation](phase-10b-native-source-storage-design-review.txt)
found no blocker and identified the separate tempo-change charge and selected
compiled capacity as load-bearing; both are implemented. The
[code review](phase-10b-native-source-storage-code-review.txt) found a validation
gap in projection/source/filter comparisons and effect fixtures. It was reported
before repair. The comparisons and witnessed cases above repair it; the focused
reread found no defects. Initial fixture corrections cleared note_order with
empty notes and kept effects in canonical insert-order topology without graph
outputs. No production repair followed code review and no Clippy allowance was
added. The first core run stopped at the exact conformance file list because
it lacked the two new test-support paths. Adding only those paths preserves the
shipping/default/all-feature dependency checks; a focused boundary reread found
no defects. The final core run repeats every command with the repaired source
set. The superseded failure is retained in the quality receipt.

Readers used configured gpt-6.1-terra with fresh context, without edits, tests,
delegation or synth MCP. No independently attested provider metadata is claimed;
tool FINAL_ANSWERs have no numeric CLI status. These are same-family waiver reads
under AGENTS.md, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-native-source-storage-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The user
selected Terra fallback and prohibited Gemini/agy. No merge or release.

Remaining graph/plan/sampler and shared preparation owners, complete native grant,
actual native combined-host/private PCM qualification, recording replace/recovery,
concrete job consumers, adapters and all 10C–10E obligations remain required under
the full Phase 10 goal.
