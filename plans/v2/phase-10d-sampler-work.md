# Best-effort V1 Sampler nodes and resource maps

Status: Qualified root Sampler component. The
[focused implementation reread](reviews/phase-10d-sampler-focused-review.txt)
accepts the report repairs, and the
[quality receipt](reviews/phase-10d-sampler-quality-results.json) records all 33
repository/consumer checks passing. The
[scope correction review](reviews/phase-10d-sampler-scope-review.txt) confirms the
real Mod Grid Sampler and Matrix Control Script boundaries. The full original
10D scope remains active. The qualified
[sample library](phase-10d-sample-library-work.md) supplies resources.

## Scope, contract and falsifiers

This component covers root instrument Patch.modules Samplers. Mod Grid has exact
case-sensitive lookup, an f32-only parameter representation and no project
hydration; it remains a separate required 10D consumer. Mod Matrix owns slot
Control Scripts, not nested Samplers; those scripts belong to the remaining
project converter. Shared constructor knowledge does not activate the Mod Grid
Sampler route.

Convert every supported Sampler authoring scalar and its selected resource under
ADR-0102. Materialize native maps/zones, return staged values, remaining central
allocation and immutable traces or fail. Publish nothing and activate no renderer.

A guessed ID, name/index/PCM-based retargeting, lost supported field, unreported
source numeric/type conversion, narrowed object ID, silent hydration/root
change, inaccurate alias history, dangling reference, budget bypass or partial
publication falsifies this component. Runtime unavailability cannot justify
losing supported native authoring. No audio-parity verdict is produced.

## Source facts and interpreted reference classes

Expand the frozen catalogue with the actual Sampler constructor, descriptor,
choices, ports and setter laws for both source versions. Existing eighteen
reference-free meanings/controls remain unchanged. The constructor has typed
sample ID zero, pitch tracking true, level 0.8, sustain/forward modes, velocity
sensitivity one, fine tune zero and start offset zero. Capture actual V1 values;
descriptor defaults are not substitutes.

Replay recognized Patch parameters in BTreeMap key order, using normalized
source type-ID-first/display-name-second lookup. Interpret ParamValue before
applying the setter. A valid sample_id object produces SampleSelect on any
recognized key, including a scalar descriptor; it changes selection, not that
scalar. Unknown keys are omitted without executing their value.

Classification is explicit:

- A valid object sample_id is an exact u64 reference, including zero. Never pass
  it through a scalar getter or binary32. Additive object fields get their own
  unknown-field omissions.
- Numeric, bool and choice inputs on the selection descriptor follow the actual
  ParamValue/template route. Binary32 numeric interpretation precedes the pinned
  saturating/truncating u64 conversion. Thus 16777217 selects 16777216, 3.7 selects
  3, true selects 1, negative values/false/unknown choices select zero, and a
  representable source number overflowing binary32 can select u64::MAX. These
  are valid interpreted references, not malformed identities. Report every
  numeric/type/choice normalization before binding the resulting typed ID.
- Zero means an unassigned map. A positive interpreted ID resolves solely
  through LibraryWaveBindings. Retained, Omitted and Undeclared are the actual
  available classifications: ambiguous and corrupt resources both fall under
  Omitted/InvalidAsset, and this API does not claim to distinguish them.
- Malformed/invalid ParamValue leaves (including bad sample_id objects, null and
  arrays) are deliberate per-leaf best-effort repair; V1 can reject the whole
  project for them. Apply the declared native constructor default of the looked-up
  descriptor. For a selection descriptor this resets to zero, rather than
  reusing an earlier positive reference or omitting the node as an owned-identity
  error. A malformed value on a scalar descriptor resets that scalar only; it
  cannot be guessed into a reference write. Report the structural difference and
  native default. Invalid owned module identity/topology keeps its existing
  owner-omission rule and is not relaxed here.

Raw numeric references deliberately retain the source's interpreted meaning;
no raw-token-to-exact-object-ID shortcut is allowed. Scalar fields continue to
prefer native-representable raw requests under the existing qualified selector.
Reference normalization diagnostics retain the original JSON in the common
entry source.json and the exact resulting u64 in a typed reference observation.
Do not duplicate the JSON inside the action or encode its u64 as f32 evidence.
Compare the interpreted scalar's exact value with the u64 result; converting the
result back to f32 misses the 2^64-to-u64::MAX saturation case.

## Actual hydration and deliberately retained authoring

V1 project hydration independently consults the exact sample_select key, only
when it contains a typed positive SampleId. It requests that resource regardless
of the final stored selected ID. Numeric/bool/choice exact-key values and aliases
have no hydration request. These are project-load/live-load/WAV-export facts;
snapshot-based renderers can separately hydrate the live selected ID.
A later-sorting recognized scalar key carrying a
SampleId object can select B after the exact key requested A; V1 can then retain
B as its selected ID while loading A's PCM/root. Do not reduce this to a silent
alias case. The source needs_sample_reload flag is not evidence of another load.

Each retained-node trace keeps the final interpreted selected source ID, the
optional exact-key hydration-request ID, and V1's metadata-derived root for that
request where knowable. Requested hydration is not an unsupported claim that
corrupt/omitted source bytes were actually loaded. For uniquely retained supported
resources, the frozen bundle/command/engine laws establish which buffer/root the
request installs; other availability cases are explicitly unqualified.

The native node binds the valid authored selected resource, even when V1
requested another resource or none. Report that difference per node with both
source IDs/absence in the structured observation, exact source coordinates and
an unqualified execution capability. The strict source adapter's selected-versus-
hydrated refusal remains unchanged.

Project hydration passes no crop or loop into V1 Sampler.load_sample_data. The
native bridge therefore uses full physical frames and no zone loop/crossfade.
Retain converted Sample.defaults crop/loop/crossfade as inactive library authoring
metadata; do not copy them into the active Sampler zone. Existing native loop
advance/reverse-end differences still get their own documented diagnostics.

The native zone uses the converted Sample's root key, or the observed C4 default
when absent. If best-effort metadata salvage changes that root from V1's whole-
table fallback, report an explicit per-node metadata-root-repair difference with
source/V1/native root keys. Likewise report a root difference when V1's hydration
request names another resource. The library's document-level repair notice alone
is not sufficient. Root-note numeric evidence is safe only for bounded MIDI keys;
resource identity never uses it.

The qualified library needs a read-only source observation for whole-table
validity and V1 root-note resolution, scoped to its exact capture, plus typed
retained-pair iteration. Add and qualify this API without changing existing
library outcomes, native bytes or its aggregate omitted classification. Reuse its
source metadata decoder; do not create a second divergent V1 table interpreter.

## Derived native representation and active dependency boundary

Use one derived map per retained source Sample and an empty zero-selection map
when Sampler conversion requires it. Superseded valid writes then have real
owned targets for history. Equal PCM never merges Sample/map identity. Allocate
maps/zones in numeric source-ID order from the caller's central batch, with zero
ordered first but never used as an ordinal. Admit map/zone counts before allocation.
Derived unreferenced maps remain explicit owned library objects. Calling resource
preparation always creates the empty map, even when later nodes are omitted; a
parent with no root Sampler scope does not call it.

A positive map has one stable zone referring to its bound native Sample. Use
KeyRange::FULL, VelocityRange::FULL, unit zone gain, zero zone fine tune,
FirstMatch selection, full physical frame region and no zone loop. Its root is
selected as above. The generated map name is the Sample name, solely presentation.
Empty selection has no Sample/zone. Node fine tune, level and start offset stay
separate. Verify complete maps/zones/samples against the final candidate. No
re-decode, external file read or native asset lease is needed by a trace.

A well-formed positive final selection with an Omitted/Undeclared resource omits
the Sampler and each dependent graph reference. It never falls back to another
resource or to zero. A superseded unavailable-resource write is explicitly
omitted at that assignment, without a fabricated native projection; a later
valid selection can retain the node because its final dependency is valid.
Until overwritten, an unavailable positive selection remains unresolved rather
than silently retaining an earlier positive map. Malformed leaves instead follow
the declared descriptor-default rule above. This distinguishes unavailable known
resources from invalid value repair and from invalid owned identity.

## Scalar sharing and report version 5

Reuse the qualified interpreter/native selector and parameter-object history for
the seven scalars, with an explicit Sampler/map constructor seed. A reference
write never resets independently authored scalar fields. Preserve unknown fields,
malformed leaves, native-first values, setter/default fallbacks and alias history.

Use an additional report version 5 for structured intended Sampler resource
observations, while preserving V1-V4 meanings and native format 2. Inherit V4's
header, inventory, source rules and once-only decoded SampleMappings. The library
remains its single producer; node traces verify/use it without rebinding it.

A new sampler_resource action records the source input route, exact interpreted
source_sample u64, intended native map and optional Sample, graph/node owner and
optional exact-key hydration-request source ID. Root observations carry the
requested V1 root when justified, native zone root and metadata-repair status.
These are per-assignment intended resource mappings, explicitly not claims that
a superseded map is the node's final current field. The final node/map relation
and every predecessor/successor are separately captured by the trace and the
existing NodeField/value-change machinery. Defaults record their named policies;
unavailable assignments/nodes use explicit omissions without invented native IDs.
Every recognized reference assignment also retains a typed observation, including
unavailable outcomes: `outcome` is mapped, omitted or undeclared, map/Sample are
null when unavailable, and graph/node are null when the final node is omitted.
A mapped predecessor of an omitted node may still name its real retained map.
`native_json` is null for unavailable outcomes. Numeric/type/choice flags and
the exact interpreted source u64 remain present for every outcome. Each reference
leaf gets one omission disposition when omitted; its hydration request is carried
on the typed observation rather than a duplicate omission row.

Construct resource evidence only from the converter's checked capture/library
plan and complete expected maps/samples/node. No public caller-supplied hashes or
independent source/native tuples can forge it. The builder validates source,
namespace, catalogue, owner membership, intended map/sample closure and the
library's source-to-Sample relation; any mismatch poisons finish. Old profiles
refuse the new action. Missing JSON-member source defaults must use an actual
object-parent absence witness; missing sequence children use their existing
owner. Missing archive members retain their established rules. Pin the exact V5
wire field order, nullable meanings and entry/encoded/capture budgets in fixtures.

V1 project hydration also ignores source sample rate; that difference is covered
by the per-node unqualified execution capability. An omitted node retains its
exact-key hydration-request source coordinate in the omission trace without
claiming that unavailable bytes were loaded.

Every retained node gets an unqualified execution capability. Hydration-request
and metadata-root differences have distinct per-node diagnostics. A positive
hydration request followed by final selection zero still reports that difference.
The hydration-root diagnostic compares the justified requested V1 root with the
final native zone root, including a final empty map; it does not substitute the
selected resource's source root for the resource V1 actually requested. Reports retain
source/scalar/value records, never native asset leases or Application authority.
A report-budget error aborts the complete operation rather than truncating it.

## Evidence and stopping rule

Actual V1 controls pin all constructor/setter/getter values, object versus numeric
IDs, normalized aliases, object identity on scalar keys, exact-key-only hydration,
and the selected-B/loaded-A buffer case. Include both source versions and all nine
Echoing Samplers, not merely its qualified library. Observe ignored project crop/
loop metadata with actual data that would differ if it were active.

Native controls cover zero/unassigned maps, distinct equal-PCM resources, shared
maps, scalar raw preservation, every normalized/default/invalid reference class,
superseded invalid/unavailable writes, final owner/dependent omissions, source and
root observations, identity/capture mismatch, exact budgets and atomic allocation
failure. Verify report lifetimes, native round trips and all eight JSON unions.
Final implementation requires the complete gate and independent uncommitted read.

A false source claim, silent native loss, unfillable report/reference hole or
weakened identity/resource boundary blocks adoption. Optional detail does not.
This is not phase exit, publication or activation of another Sampler source owner.
