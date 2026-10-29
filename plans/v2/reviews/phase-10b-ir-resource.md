# Phase 10B immutable IR resource analysis

Status: core/release gates and independent design/code/repair/evidence reads pass,
2026-10-29. No phase exit.

GraphIrBuilder now completes one fallible resource analysis after every original
builder check and the modulation prepass. GraphIr remains immutable. An analysis
failure returns the existing typed IrError::Storage and destroys partial owners;
no successful graph or compile is returned. The native checked_ir mapping already
preserves this as Fault::IrStorage. Default/empty graphs have the equivalent empty
analysis without heap allocation. Authored/normalized contents alone still define
equality and Debug; the private derived cache is excluded. Cloning an entire graph
and caller-owned nested data remain separate operations outside this component.

Four retained arrays contain sorted node identity/original-position entries,
original-position typed island labels, first-encounter summaries and ascending
unique voice-sum sources. Binary node lookup and borrowed island/source views
replace repeated construction in report counts, magnitude binding and sampler
preparation. Union-find keeps same-scope edge/modulation joins and smaller-position
roots. NoteIsland keeps the original u32 saturation and summary-slot merging law;
it is an ephemeral label, never authored persistent identity. Missing node lookup
still returns None.

One cold analysis computes tuning/sample payload attribution by content, note
magnitude summaries, sample-positioned modulation rows, peak port fan-out and its
sorted tie, busiest sends, reached mono output and exact per-port input expansion.
Cached values preserve missing-tuning references, playability/FirstMatch source
magnitudes, voice multiplicities, source-port Mono fallback, summed-port work,
stealing's single-voice sum and saturation laws. Resource queries and remaining borrowed
rate-dependent node/history/program scans allocate no scratch. Producer-range
scratch now uses a borrowed iterator. Control indices still saturate in u32;
identity indices still sum in u64 with two per-producer span tables.

IrResourceStorageQuote checks every retained and scratch Layout without allocation.
It prices four node-bounded retained arrays plus nine scratch arrays: parents,
summary positions, tuning/sample index sets, fan-out ports, modulation targets,
send scopes, input cables and boundary candidates. All exact grants and insertions
are checked. IrBuildStorageQuote and IrStorageQuote compose their peak/retained
backing, including the old still-live build workspace. Actual accessors include
the retained cache. The existing native graph quote composes this enlarged IR
construction bound without a new dependency or shape field. Native own-array and
returned-array controls remain separate from Core preparation and nested leases;
no whole-native peak/grant is supplied. Fixed/growing input assembly keeps its
existing scope; this change bounds the new analysis in both paths.

Parent 97448fd7 supplies ten frozen IR methods and three compiler counters. Their
full bodies preserve original maps/vectors/content comparison and algorithms after
only names, visibility, helper dependency and namespace adapters. The existing
builder oracle only initializes the new cache after its original checks; that
shared adapter does not independently verify the cache. The ten separate resource
oracles do. The old report oracle changes only its range iterator argument.
Structural extraction and canonical rustfmt compare these complete bodies against
the parent.

Controls compare every scalar, full island summaries and per-node labels/lookups,
ordered sources and both-layout expansion counts on default, eight rich reordered/
selection/tuning variants and 240 generated cyclic/mixed-scope/modulation graphs.
The rich fixtures are readable IR metadata controls, not admitted render graphs;
they include real playable envelopes, duplicate PCM content, distinct/shared
scope tunings, Script metadata and pre/post-fader sends. Resource queries, complete report
arithmetic and quotes have safe-counter nonallocation controls. Whole report
construction uses only its explicit feedback/path/edge copy allocations across
feedback, voice, capacity-declaration, singleton and FirstMatch fixtures. Direct
analysis observes all thirteen reservations with peak and net retention exactly
equal to its quote; each fails without retained bytes/allocations, and the next
rank succeeds. Every rank now checks its exact reservation name. The complete
builder also faults all 22 workspace/analysis ranks without leaked owners, checks
the nine-workspace/thirteen-analysis role boundary, then succeeds. Fixed/growing logical equality/Debug,
iterator wide sums/span counts and the saturated label constructor have controls.

The forbidden FirstMatch-trigger branch now scans its initial report's advisory
rows before returning its unchanged sampler semantic error. It adds no validation
warnings and preserves error priority over profile-limit refusals. A real Boolean
modulation into that trigger plus an exceeded cost advisory checks the error,
unanalysed estimated report and exact matching warning row. This closes the
existing consistency gap assigned by the report-envelope component.

The [design consultation](phase-10b-ir-resource-design-review.txt) completed with
terminal exit 0 and found no concrete blockers. It inspected the builder failure
boundary, cache immutability/default, scalar laws, saturated labels, complete
ownership overlap, native quote composition and iterator/advisory choices. The
readers use fresh restricted Claude CLI processes with Read/Grep/Glob only: no
edits, tests, constraint authoring, delegation or synth. No provider/model-version
attestation is inferred. The [initial code read](phase-10b-ir-resource-code-initial-review.txt)
found no blocking defects but identified a shared node lookup in one oracle, a
wrong internal newtype and inferred rather than asserted fault origins. The
oracle now uses the original scan, ModulatedControlRowCount owns the control-row
unit, and all allocation roles are checked explicitly. The
[focused reread](phase-10b-ir-resource-code-review.txt) completed with terminal
exit 0 and found no blocking defects; all three findings are resolved. The
[final evidence read](phase-10b-ir-resource-evidence-review.txt) completed with
terminal exit 0 and found no blocking defects. Its nonblocking notes distinguish
source-inspected no-validation-warning/u32 saturation laws from the dedicated
advisory-presence/u64 iterator controls. The author also confirmed that ignored
test names/reasons match the committed parent logs. No Rust changes followed the
focused code read.

The [quality receipt](phase-10b-ir-resource-quality-results.json) retains all 19
successful final core commands and five supplemental checks on thirteen frozen
Rust sources. Resource controls and full report arithmetic pass in release; the
public IR storage tests and non-test release library check pass too. Core results:
1199 default library tests with one pre-existing ignored test, 1344 mixed-library
tests with two pre-existing ignored tests, all 18 boundary tests, and 121 default/
127 mixed native integration tests. Command UTC times, source/log hashes, warning/error scans and exact review
outputs/dispositions are retained. The
[document gate](phase-10b-ir-resource-document-gate.json) checks the final
NOW/frame/report Markdown bytes and all 52 documentation-checker tests. Restricted readers inspect recorded provenance; mechanical author
SHA-256 comparisons supply the cryptographic recomputation their allowlist cannot
perform. Remaining compiler warning,
lowering/prepared-kernel/producer storage, caller copies, shared/nested retained
owners, complete native grant, actual combined-host/private PCM qualification,
recording replace/recovery and concrete jobs/adapters remain required 10B work.
Complete all 10B then stop; do not begin 10C-E. No shipping dependency, persisted/
wire meaning, feature/build configuration, merge, release or phase exit change.
