# Standalone Sampler node replay

Status: intermediate node-stage implementation with an independent final review.
Complete native
package construction/resource closure, captured reporting and runtime remain
required. Existing standalone constructors and report guards are unchanged.

## Contract and falsifier

Use the actual StandaloneSamplerCapture pair: node parameters/coordinates belong
to its standalone primary, while every source SampleId is resolved ONLY against
the deliberately selected, separately captured V1 library export. Bindings must
be from that exact replayed export Arc and catalogue revision, not an equal-byte
capture, original pre-replay export or another pair. Keep both immutable scopes
alive in a dedicated StandaloneSamplerNodeTrace. No synthetic ProjectFile,
merged coordinate space, source-project defaults or original-session claim.

Reuse the existing Root ModuleState native-first scalar/reference law for Patch
and GroupTemplate: BTreeMap assignment order; source ParamValue decoding before
setters; exact u64 object IDs on any recognized Sampler key; existing binary32
numeric/bool/choice selection conversion; invalid selection repaired to zero;
unknown keys omitted; final unavailable positive selection produces no node.
Do not substitute exact-decimal identity for the source's numeric setter law.
The source catalogue version comes from the standalone current-V1 module profile;
the export's actual project version remains separate.

The standalone entry point must verify the resources' exact live AllocationBatch
identity and its candidate namespace against the actual AllocationAuthority,
including its current generation. It mints its graph ID itself in that batch;
each node replay rechecks the same batch/generation and mints its node ID there.
Expose a StandaloneSamplerGraph scope rather than accepting arbitrary raw target
IDs from the caller. Foreign namespace, sibling batch and stale generation fail
before node allocation. Package/graph assembly may use the scope's typed graph
ID; the node stage still grants no publication authority.

The replay kernel must keep source capture and resource capture separate.
Project Root and Mod Grid callers retain the same same-capture requirement,
lookup profiles, project exact-key hydration observations, trace policies and
serialized V1-V5 bytes. Standalone replay deliberately makes NO project hydration
observation: the selected export is a binding input, not proof of a V1 project
load or live standalone engine buffers. Native authoring and scalar fields are
still converted; no audio-equivalence claim is implied.

Add a separate public conversion/result/trace type for standalone nodes. Expose
read-only expected definition, scalar/reference observations, selection and
repair state plus the actual pair/bindings. Do not expose a project trace or a
project report emitter through this type. A distinct internal standalone scope
must be rejected before constructing project SamplerResourceEvidence or using
existing project trace emission. The old wire scope remains a separate closed
RootPatch/ModGrid evidence scope. No new policy string, existing report version
or report field acquires another meaning.

A returned SamplerDefinition references an actual staged map from the resource
bindings; unavailable final resources return None with full reference history.
This is intermediate allocation, not a validated standalone package or owner
publication. Earlier/superseded mapped references and their native map IDs may
be outside a future exact package resource closure. Do not serialize those IDs
as final package membership or silently carry unused resources to make admission
pass. The [resource projection](phase-10d-standalone-sampler-projection-work.md)
now selects the supplied final nodes' exact resources; complete graph assembly
and captured-report design remain required. An old scalar/report API cannot
certify complete resource conversion merely because a scalar trace is available.

Falsifiers: wrong/foreign export accepted; a raw foreign graph/node target or a different/stale
allocation batch accepted; source coordinates issued by the
export or vice versa; project hydration evidence on standalone input; source
kind/version substitution; lost alias ordering or unsupported numeric shortcuts;
missing final resource turned into an empty successful node; fields dropped to
fit runtime support; standalone traces entering project wire; or claiming final
package/report completion from intermediate maps. Any such defect blocks
acceptance. Optional implementation detail does not.

## Verification and review

Consult an independent reader about the dual-source replay/trace boundary and
project-wire isolation before acceptance. Final review covers the finished
kernel, wrappers, project evidence-scope guard and this declared stage together.
Tests use both source kinds with actual captured WAV/metadata exports and the
same live allocation batch: selected/unassigned/overwritten references, exact
large IDs and numeric source normalization, invalid/default/unknown inputs,
missing/corrupt/aliased resources, preserved native scalar fields, source/export
coordinate custody and foreign-capture/catalogue refusal. Rerun existing project
Sampler resources/report fixtures and the actual standalone corpus. Evidence
and affected Rust gates apply; full Phase 10D remains active.


The independent design consultation found an allocation-authority hole in the
initial frame: it required tests to use the same batch without requiring the
entry point to enforce that. Findings were read and reported before the graph
scope and per-node batch/namespace/generation checks above. The implementation
must mint both target IDs rather than claiming provenance for arbitrary caller
IDs. Scalar trace access remains read-only by reference. The [final artifact review](reviews/phase-10d-standalone-sampler-node-uncommitted-review.txt)
confirms that the repaired identity boundary enforces the exact batch, namespace
and authority lifetime and mints its own target IDs. No code defect blocks this
stage. Its documentation and coverage findings were read and reported before
repair. Direct unit controls now exercise project-evidence/report refusal,
foreign catalogue revision and a mismatched namespace in the actual same batch;
the integration fixture includes metadata and an unknown parameter key. All three direct controls and all seven amended integration controls pass. The full core Rust gate remains required before
commit; this component review does not waive it.
