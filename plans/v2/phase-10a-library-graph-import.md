# Phase 10A atomic library and captured graph import

Status: implemented and verified for one captured library/graph preparation;
full 10A Work and P07 remain open.

## Falsifier and current obstruction

The [sealed WAV boundary](phase-10a-legacy-sample-assets.md) proves original/PCM
provenance; the [captured module graph](phase-10a-sampler-module-graph-conversion.md)
proves saved values, explicit bindings and topology. They cannot yet compose
without publishing samples first, because sampler binding validation reads the
published destination. A library-first revision surviving a later graph failure,
colliding library/node/edge IDs, a foreign/stale base accepted for publication,
a caller substituting sample bindings, lost source dispositions or altered saved
metadata falsifies this continuation. Consequential contradictions block
acceptance; optional implementation detail does not.

## One staged source and allocation continuation

Introduce a nonserializable central import plan capturing the owner's immutable
destination, SavedNativeModules, LegacyBundleMetadata and the source-ordered
sealed WAV captures. Bound input entry count and aggregate original plus canonical
PCM bytes before additional library staging. These are payload limits, not total
heap/OOM/archive guarantees. No ZIP I/O or persisted schema changes.

Keep every source entry's index, exact key, shape and original/PCM identities in a
report. Multiple entry spellings for one positive V1 SampleId select the last
entry in caller-supplied archive order, matching SampleLibrary::add_with_id's
replacement. Report the selected/shadowed dispositions explicitly. Retain the
complete manifest entry ledger, selected/shadowed metadata resolutions and
unmatched metadata indices; source order is evidence, never canonical identity.
Identical ZIP entry names require the container adapter's by_name qualification
in 10D; this service consumes exactly the supplied sealed captures.

Allocate fresh sample/map/zone identities for each surviving positive source ID
in sorted typed-ID order, and a named explicit empty map for the unassigned zero
binding. Source IDs never become canonical ordinals, including aliases or large
u64 values. Preserve every surviving library sample, including unreferenced ones.
Continue allocation from that private floor into the existing module plan and
then topology edges. Keep the original current destination token throughout;
never manufacture or publish an intermediate DocumentRevisionOwner.

Refactor private helpers only: existing public module and sampler planning APIs
continue to validate the published sampling data as before. The new plan alone
can pass its private staged SamplingData into shared sampler binding validation
and continue the module allocation floor. Expose no caller-controlled public
sampling/floor override. Host constructor/descriptor/effective snapshots retain
their existing explicit trust boundary.

## Metadata versus playback and final preparation

SampleAsset retains sealed original/PCM provenance and authored root/crop/loop
metadata. Manifest/header conflicts retain the existing explicit refusal. The
one-zone map uses full decoded frames, full key/velocity ranges, root note or
V1's default 60, zero fine tune and unity gain. Its loop is absent because V1's
LoadSampleData omits crop/loop. Do not silently apply those saved defaults to
playback. Root fallback and full-frame/no-loop projection are named in the
report. Source-rate and full stereo/performance/native fidelity remain unqualified;
this does not resolve them by changing persisted intent.

Prepare the captured graph with staged bindings, then admit exact effective
snapshots through the existing whole-batch service. Check the current destination
before returning the final PreparedDocumentSnapshot. Attach library/assets,
graph, its effect order where applicable, positions in a fresh GraphLayout and
final allocation in one candidate, run the normal full canonical validation and
owner.prepare, and let the existing owner.commit perform the final revision
check. Return the retained topology/library report with the preparation.

The caller supplies a typed canonical GraphLayout scaffold with empty nodes and
groups. The operation preserves its explicit scope/viewport, replaces its
placeholder ID with a fresh central ID and fills only captured positions. An
explicit typed graph-scope check applies even to an empty module source; full
canonical ownership validation additionally checks all imported positions;
there is no legacy editor-scope inference or schema fallback. Existing layouts
are retained. This avoids constructing either pending editor representation in
production code; all six proposal artifacts remain unchanged.

The chosen existing destination graph must be empty with no saved output/edges,
owned groups, exposed references or layout content to overwrite. Refuse a nonempty graph
rather than claim existing content was imported. This operation fills a fresh
canonical graph slot; creation/conversion of all project/instrument/track shells
and multi-graph root composition remain subsequent work using the same central
service. No master exit checkbox or pending contract proposal changes.

## Required evidence

Use actual V1 bundle loader controls for distinct aliases and last-WAV behavior,
including metadata duplicates and defaults, then actual module constructors,
load/getter values and checked connections in the sole application conformance
file. Prepare two samplers with shared and different library bindings, zero
unassigned and an unused sample. Before commit, assert all original revision,
allocation, graph and assets are unchanged. After one commit, assert one revision
step, fresh globally unique IDs, correct graph/map/zone/sample references, raw
ledger dispositions, exact original/PCM bytes and retained defaults; strict
reload and central copy must preserve the same facts. In the existing named
project V1/Core development consumer, route sealed WAV decoding through this
library/graph operation into the actual owned-patch/common Core renderer. Both
changing the WAV PCM and changing the saved sampler level must affect that same
render; old trusted-map conversion remains a regression control.

Force late effective disagreement, dangling sample reference, bad connection,
nonempty/foreign/stale destination, metadata shape conflict, input count/aggregate
bytes one-over and allocation exhaustion. No failure may publish library content
or consume the live allocation floor. A preparation made stale after success
must fail commit and preserve the intervening edit. Empty-library zero binding
must work. Old public sampler APIs must still refuse staged-only bindings.

Consult the explicit metadata/playback asymmetry and private staging boundary
before implementation. Run the complete repository gate for the new capability,
preserve all six pending patch artifacts and verify application/regressions in
private full-tree copies. Obtain a fresh final uncommitted review and final
semantic evidence read, using the documented same-family branch-only waiver if
the qualifying reader remains unavailable. This cannot qualify merge or release.


## Empty-source scope repair

The first uncommitted review found that node-ownership validation alone leaves
an empty-module source unchecked: a layout on a different existing graph could
be accepted. Add a typed GraphLayout target predicate and refuse a different
scope before graph preparation, regardless of module count. Keep full canonical
validation as well. Graph-scoped scaffolds are the operation's explicit input;
this does not infer or import a mixed instrument editor surface.

The original six proposal artifacts stay byte-identical. A separate
`phase-10a-library-graph-editor-integration.patch` adapts only this new predicate
to the pending editor representation, after either editor proposal chain in
private trees. It introduces no new serialized field, version or approval scope
and is never applied to Main. Actual full-tree forward/reverse/reapplication
proof includes this named supplement. Initial pre-repair runs are excluded;
rerun the complete gate and obtain a focused boundary reread on final code.


## Recorded result

The [quality record](reviews/phase-10a-library-graph-quality-results.json) records
32 complete-gate commands on final hashes and ten private proposal checks, all
without warnings or errors. Eight new application tests bring that suite to 78;
the additional sealed-WAV/common-Core audio test brings the bridge suite to 20.
Original PCM changed by half and saved sampler level changed by half both affect
the same imported owned patch as expected. The old trusted binding/audio control
remains tested. No intermediate library publication occurs.

The first review's empty-source layout defect was repaired and accepted on a
focused fresh reread. Disabling only the scope guard makes the actual regression
with two existing empty graphs fail; matching empty source remains valid. The
first partial gate runs and failed development checks are excluded. A final
mechanical must-use annotation is included in every final frozen-source gate.
The original six proposal artifacts are unchanged; the separate editor accessor
supplement has only the explicit private-tree role described above.

This operation fills one existing empty graph slot. Complete root/instrument/
track shell conversion, multi-graph allocation composition, saved performance,
full native/stereo/source-rate playback and P07 qualification remain required.
This is progress toward those obligations, with no master checkbox change.
