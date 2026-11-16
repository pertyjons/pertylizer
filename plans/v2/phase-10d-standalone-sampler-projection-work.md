# Standalone Sampler resource projection

Status: implemented and independently reviewed with scoped verification.
Complete graph conversion, captured reporting and full phase acceptance remain open. The node stage is not yet a complete
standalone converter. This stage supplies the exact sample closure required by
its next graph/package consumer; complete source graph conversion and captured
standalone reporting remain required for Phase 10D.

## Contract and falsifier

Project resources from the final definitions of a supplied set of replayed
standalone nodes. Bind the operation to the same StandaloneSamplerGraph, exact
capture pair and resource bindings, and the resources' current allocation batch
and authority generation. Reject edited definitions, repeated node identities,
repeated source paths, foreign graph scopes and foreign libraries. Do not infer scope from equal bytes
or reconstruct a project capture.

The projection contains each final retained map once, exactly the samples its
zones reference, and exactly those samples' canonical PCM/original asset leases.
An omitted node contributes no map. An unassigned retained node contributes its
empty constructor map. Superseded selections contribute no resources unless
another final retained node uses them. Keep the immutable input captures,
library and node traces unchanged, including overwritten reference events.
Identical canonical bytes may share an asset while distinct sample entities and
map identities remain distinct. Do not remint IDs or reset allocation state.

Verify the bound library's expected sampling values before selecting; verify
each selected asset through an actual immutable lease. Return ordinary native
sampling/assets suitable for the existing package validator. No new serialized
format, project context, publication authority, capture authority, storage grant
or report is created. The complete package validator must still check the
assembled graph/content and exact closure. This service proves closure only
for the supplied nodes, not that a caller supplied every source node.

Falsifiers: a historical-only map leaks into a package; a final selected sample
or asset is missing; a foreign/edited node or library is accepted; two equal PCM
payloads collapse distinct entities; an old trace loses its overwritten event;
projection changes input or allocation; or successful projection is presented
as complete source conversion or a conversion report. Any such defect blocks
acceptance. Optional implementation detail does not.

## Verification

Use actual standalone captures and real WAV exports. Cover overwritten and
shared selections, a final unassigned node, unavailable final selection, distinct
entities sharing canonical PCM, an edited node, foreign capture/graph/library,
stale allocation, and missing assets. Validate an actual native standalone body
from the replayed nodes and projected resources; assert that carrying the full
library instead fails the existing exact-closure check. Check source bytes,
reference history and allocation before/after. Run affected model tests,
Clippy, documentation/evidence controls and an independent uncommitted review.
This does not replace the full repository gate or Phase 10D acceptance.


The implementation selects final maps, their zone samples and actual asset
leases after checking the same live scope and immutable trace/definition
agreement. Replaying a source path twice is refused even when both independently
minted node IDs are valid. Eleven combined standalone integration controls and
16 existing project Sampler controls pass, including the supplemental
foreign-node and source-lifetime assertions. A real bare-patch candidate admits the exact
projection and refuses the complete unused library; distinct sample entities
sharing PCM remain distinct. This test assembles a native fixture from replayed
nodes and does not claim that the source graph constructor/report is finished.


The [independent final review](reviews/phase-10d-standalone-sampler-projection-uncommitted-review.txt)
finds no blocking code defect. Its single blocking documentation finding was
read and reported before repair: the older node frame still described projection
as a future consumer. That frame now describes the implemented per-node
projection while preserving the outstanding complete-graph/report requirements.
The repair changes no code, method, conclusion or contract; author self-audit
and affected documentation checks apply.

The final mixed-source model regression passes 1,914 tests across 106 suites
with four ignored. The evidence gate and 52 documentation-checker tests pass.
The actual application builtin regression passes all eight controls, including
the all-68 preset and all-12 template runtime probes. The final all-target model
Clippy rerun is clean. Fast documentation, 52 checker tests, format and diff
checks also pass after the documentation repair. No verification process from
this projection stage remains active. No full repository gate, commit or Phase 10D acceptance is claimed.
The review payload deliberately bounded the code/two-frame scope; the large
root work log has an uncommitted mechanical status update outside that payload,
and the prior review file is an untracked evidence artifact. No committed HEAD
link or staging is inferred from those files.
