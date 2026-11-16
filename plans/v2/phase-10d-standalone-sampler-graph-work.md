# Standalone Sampler graph integration

Status: implemented, independently reviewed and verified by scoped controls and
model/application regressions. Complete captured package/report production and
full Phase 10D acceptance remain open. Node replay and final-node resource
projection exist; complete standalone package conversion, captured reporting
and Phase 10D acceptance remain required.

## Contract and falsifier

Add explicit graph entry points for a real StandaloneSamplerCapture pair,
retaining its standalone primary as the graph/parameter source and its exact
declared export as the resource source. Patch input produces instrument voice
and channel graphs; GroupTemplate input produces one unhosted graph. Reject the
wrong source kind and catalogue revision before minting any graph ID. Do not
fabricate a source ProjectFile or accept raw destination graph IDs.

Each entry point receives the resource stage's AllocationBatch, its live
AllocationAuthority and the exact SamplerMapBindings. StandaloneSamplerGraph
checks capture, batch identity, namespace and authority generation and mints
the voice/unhosted graph. A Patch entry point then mints its channel graph in
that same checked batch. Ordinary nodes, scripts, matrix children and edges
continue in that batch. A malformed topology can return an omitted outcome
with graph IDs already reserved by this entry point; unused monotonic ordinals
remain reserved in the unpublished batch. This is distinct from the inner
converter's unchanged-batch omission contract, where graph IDs are caller inputs.
Standalone Sampler nodes must use the existing checked
node entry point and its minted node IDs, never a raw ParameterTarget. The
Sampler destination must equal the scope's minted graph.

Reuse the existing graph declaration census, role/parameter law, port binding,
edge migration, layout and omission handling. An unavailable final sample omits
its Sampler and dependent edges through the same ordinary graph census. Preserve
all standalone node conversions, including omitted ones and overwritten resource
events, in a dedicated vector owned by the graph trace. Its read-only slice
feeds the existing exact resource projector; no trace clone or reconstruction
from native values is needed. Graph trace lifetime retains the actual capture
pair even if no Sampler survives.

An explicit captured graph entry point always requires captured reporting,
including malformed/empty/omitted graph outcomes. This is a trace-emission
contract, not completeness authority over arbitrary manual ReportBuilder calls.
The existing GraphTrace report
emitter must reject it before recording any row and poison builder completion.
This includes a graph with no surviving Sampler, so filtering nodes cannot bypass
this emission boundary. A caller can still skip every trace and finish a manual
plain builder; such an object does not certify complete captured conversion.
The future complete captured producer must own report construction and require
all source/resource/graph traces before returning its report. Project Root/ModGrid
evidence, report V1-V5 and the existing plain
standalone report V1 keep their current contracts and producers. This stage adds
no wire version, shipping edge, project context or publication authority. A
separate complete captured-report design remains necessary; graph traces are
intermediate data, not successful conversion reports.

Falsifiers: foreign batch/capture/catalogue accepted; raw graph IDs supplied;
wrong graph role or allocation lifetime; a selected Sampler silently becoming an
empty/default node; missing-sample edges retained; ordinary nodes/parameters
lost while adding Sampler support; source/export coordinates merged; any old
report emitter accepts a captured graph trace or builder completion survives
that refusal; overwritten maps leak into resource
projection; or successful graph staging is presented as a complete standalone
package/report. Any such defect blocks acceptance. Optional implementation
detail does not.

## Verification

Use actual standalone source roots and declared WAV exports for both kinds.
Check a mixed Sampler/ordinary-node graph, migrated/native ports, node layouts,
an overwritten sample selection, unavailable-node dependent-edge omission and
duplicate source-address handling. Project resources from the trace's actual
node conversions and validate a native body using those graph values. Check
wrong source kind, equal-byte foreign capture, sibling/foreign/stale batch and
catalogue refusal before minting. Check the old report emitter directly with
both retained and omitted/no-Sampler outcomes, and ensure builder completion is
poisoned. Rerun ordinary project graph/Sampler and plain standalone corpus
controls, affected Clippy, documentation/evidence controls and independent final
review. Full core/repository gates remain required before commit/phase exit.


The [design consultation](reviews/phase-10d-standalone-sampler-graph-design-review.txt)
found that rejecting GraphTrace emission cannot make an arbitrary plain builder
require missing traces. Findings were read and reported before limiting that
claim to the actual emission boundary and explicitly retaining complete-producer
completeness as outstanding work. No provenance flag on ordinary native data can
prove producer completeness. Final independent artifact review must reread this
repair alongside the emitter and the new graph entry points. The frame also
records reserved graph ordinals on omitted outcomes.


The implementation adds explicit captured Patch/GroupTemplate entry points and
retains the pair and all standalone Sampler node conversions in GraphTrace.
The first graph controls pass for both kinds, including ordinary Amplifier/Delay
nodes, port migration, layout, final sample omission and exact native resource
projection. Native instrument/template fixtures assembled from those graph
values validate and round-trip through their actual package codecs. Their
caller-authored metadata, performance and empty interface values do not certify
complete source metadata/interface conversion; the complete producer is still
required. All 15 standalone integration controls, four direct guards and all-target
model Clippy pass, including the supplemental source/batch/catalogue and report
controls. Wrong-kind/catalogue tests observe refusal; the before-mint ordering
is established by final independent code review, because failed calls consume
and drop their unpublished batch.

The repaired completeness boundary is tested both ways: an empty manual plain
report can bind the actual package digest without graph traces, while emitting
the captured GraphTrace into that actual package's plain builder must refuse
and poison completion. Direct project-builder refusal is also checked for
retained, unavailable, empty and invalid-topology outcomes.


The [final independent review](reviews/phase-10d-standalone-sampler-graph-uncommitted-review.txt)
finds no blocking defect. It confirms the source/identity/resource boundaries,
ordinary graph laws, dependent omissions, actual native fixture roundtrips and
the repaired trace-emission/completeness distinction. Its two non-blocking
wording/evidence notes were read and reported before clarifying execution status
and separating refusal-test evidence from code-order evidence above. These are
documentation-only repairs. The mixed-source model regression passes 1,919 tests across 106 suites with
four ignored. All eight application builtin/receipt controls pass, including
the actual all-68 preset and all-12 template runtime probes. Evidence, 52
documentation-checker tests, all-target model Clippy, format and diff controls
pass. No core/full repository gate or phase acceptance is inferred.
