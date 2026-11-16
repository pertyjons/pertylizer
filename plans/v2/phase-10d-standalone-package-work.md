# Phase 10D standalone native packages

Status: canonical candidate bodies, exact-resource admission, versioned JSON
members, package-backed planning and preset/template model preparation are
implemented and independently reviewed. Portable package images with explicit
source-provenance policy and source-project extraction are also implemented and
independently reviewed with scoped controls and model-package regression.
Archive I/O, physical runtime/application export custody and the complete
phase-exit qualification remain open.

The [Phase 10D gate](master-plan.md#phase-10d-project-format-v2-assets-and-conversion)
requires standalone patches/templates to use the project's canonical graph,
parameter, identity and asset types. This frame changes neither native project
version 2 nor V1 standalone policy. Archive and recovery approvals are separate.

## Selected envelopes and content

Use new closed `pertylizer-preset` and `pertylizer-template` envelopes, each
initially version 1, with required `format`, `version`, `body` and `assets`.
They cannot dispatch as projects, V1 input or each other. Reuse bounded strict
JSON admission, canonical asset records/paths, digest checks and exact asset
closure. Check versions before owned body/asset decoding. ZIP I/O stays behind
the existing dependency approval. Validated package types are not Deserialize.

A preset's closed content discriminator selects either a canonical
`PatchDefinition` or a complete canonical `InstrumentInstance`. The latter
retains its performance settings and ordered channel inserts. Both retain
canonical `GraphLayout` records and shared `AllocationState`, `SamplingData`
and `TuningDefinition` resources. A bare patch needs no invented instrument,
channel, master, track or project. Its layouts can name only declared graphs.
An instrument may retain its original instrument-scoped layouts.

A template owns a canonical `GraphDefinition`, one graph-scoped canonical
`GraphLayout` and one selected canonical `ModuleGroup`. Its nodes are exactly
the group's members and its edges are internal to that set. Exposed ports stay
canonical `ExposedPort` values. A closed metadata component preserves name,
optional author text, description, category, tags and color. Do not substitute
V1's free-form author for the project's structured author or introduce alternate
module/parameter/port serialization.

Required optional fields distinguish missing from null. Ordering and semantic
digest are deterministic; a package digest has its own domain including kind
and version, and is neither a project digest nor an audio digest.

## Source context and explicit import policy

`source_context` is required and nullable. Null means no genuine source project;
it is not a fabricated default project. Context from an actual source project
contains only conditional inherited values plus explicitly identified provenance:

- `inherited_tuning` is non-null exactly when retained instrument performance
  selects `ProjectDefault`; it names a packaged tuning definition. It is null
  for explicit tuning selections and bare patch/template content. Explicit
  selections themselves reference packaged definitions. A present context uses
  an explicit null for the other cases. No otherwise unused
  default tuning is admitted.
- `inherited_glide` is non-null exactly when retained instrument performance has
  `glide_override: None`. It captures the actual source project's default glide.
  An explicit override needs an explicit null inherited value. Bare content has null inherited values when context is present.
- Source seed is provenance only. Distinguish a known unseeded source, a known
  seed and explicitly redacted provenance. Import never changes the destination
  project seed. ID-derived Script randomness changes when namespace/node/state
  identities change, even with an equal seed; report that qualification rather
  than promising identical randomness or audio.

For null context, symbolic instrument defaults deliberately remain unresolved
until the caller supplies an import/preview policy. There is no inferred tuning
or glide value. A standalone preview must receive explicit host performance
context when the content does not contain one.

Reuse `CopyModelBindings`' explicit default-tuning choices: follow destination,
use an existing destination definition, or materialize the packaged inherited
source tuning as a copied definition. The last choice requires captured context.
Add a corresponding per-instrument glide choice: follow destination, require an
equal captured default, or materialize the captured source value as an explicit
`glide_override`. Missing/incompatible context refuses the choices requiring it.
Record inherited-to-explicit changes and destination-context choices. None may
replace destination project defaults or affect unrelated instruments.

## Template ownership, role and interface

Resolve selected members' actual graph owners before extraction. A group spanning
patch and channel graphs has a named mixed-graph refusal; never merge their
roles. Note Grid and Mod Grid groups have named non-DSP refusals. An empty
instrument-scoped group needs an explicit source graph selection or refuses as
ambiguous. Graph-scoped empty content may remain editing-only data.

Captured templates retain their canonical `DspGraphRole`. Chain roles additionally
retain the selected nodes' exact subsequence of `insert_order`/`effect_order`.
Patch role carries no chain order. An unhosted built-in template explicitly has
no captured role/order; its caller must choose a destination/preview role.
Role-incompatible insertion refuses rather than silently translating scopes.
Every chain binding requires a caller-selected typed insertion point in the
destination chain. An unhosted template additionally requires an exact ordered
permutation of its nodes. No order is inferred from declaration order or topology.
Internal edges are retained, not erased to force chain execution; unsupported
execution remains editing-only with a named diagnostic under the project policy.

Exposed ports are the component's boundary interface. Canonical `graph.output`
retains its intrinsic root-graph meaning; it is not an alias for all exposed
outputs. Extraction reports an original root output outside the selection and
produces no dangling output. Instantiation preserves the destination's root
output unless the caller explicitly selects the mapped template output; an
unavailable output choice refuses. Chain execution continues to use its captured
order, as project chains do. Preview/compilation receives an explicit host role
and inputs, or produces a named execution/context exclusion. Never fabricate
persisted project entities to make a template compile.

Boundary connections and layout-scope projection are reported. Non-member node
positions and unrelated viewport intent are excluded under the explicit group
selection policy; preserve group-local positions. A captured group that cannot
be represented by these canonical types refuses instead of losing its role.

## Exact resources and shared validation

Package admission adds exact reachability, not only the project's permissive
resource validation. Begin at the selected content and required captured tuning
context, follow owned declarations and typed references, then map -> zones ->
samples -> canonical PCM/original-source assets. Do not treat every resource-table
entry as a selected root. Admit exactly the reached maps, samples, tunings and
asset closure; reject extra resource rows as well as missing references.

Project-external taps, sidechains, targets and bindings refuse by named field
and owner. No destination's coincident numeric ID can resolve a package source
reference. Native unsupported configurations/ports retain the project's existing
editing-only versus structural-refusal policy. Do not strengthen that policy
merely to simplify package validation.

Reuse the canonical census, Script bindings, parameter selectors and editor
ownership checks; do not duplicate only today's node kinds. A validated package
capability cannot exist while any required shared check is absent. The shared checks now support body admission without a fabricated project.
Validated bodies retain their actual exact immutable asset store and census;
they grant no file, execution, open-instance or destination-publication authority.

Source bytes and identity remain exact. Preserve/redact is an explicit export
policy, including any seed provenance, and validates original references before
redaction. The ordinary provenance policy retains package identity namespace and
allocation state because serialized references use that scope; it does not claim
to anonymize those values. Unrelated project metadata is not packaged. A future
identity rebase requires a complete reported remap, not partial namespace edits.

## Typed package copying and publication

Introduce a package-backed copy source retaining the actual validated package,
its census, closure, typed graph access and conditional context. Generalize the
existing copy planner/bindings to accept that source alongside a captured project;
never manufacture a `ProjectSnapshot`, master bus or `OpenInstance` as an adapter.
Source references remain qualified within the particular source/copy plan and
cannot serve as destination capabilities or stale references in another plan.

Add an explicit template-instantiation operation for inserting a selected node
set into an existing typed destination graph. Remap every owned declaration,
edge, layout, parameter target and resource reference in one new allocation
batch. Preserve the captured role/order or refuse its binding. Stage and validate
the complete destination candidate, including output and inherited-value policy,
before one publication; failure publishes no declarations or partial resources.
No root-wide `RootProjectIntentCopy::CopySource` policy is used for preset defaults or seed provenance.

A bare patch imports through an explicit create-instrument operation, not through
node-subset insertion or replacement of an existing instrument. The caller
supplies typed creation settings for performance, channel mix, instrument trim
and presentation; newly allocated destination instrument/channel/empty-insert-graph
entities are real results of that operation, never fabricated source context.
The patch's metadata, output trim, nodes and references are remapped intact.
No track is created implicitly. Retain the remapped graph-scoped layout or
explicitly project it to the new instrument scope with a report; the newly
created instrument has no preexisting layout to conflict with. Replacement of
an existing instrument is a named unsupported operation until it has its own
reference-retention and layout policy.

Template insertion binds the source graph/layout containers explicitly to the
typed destination graph and its one existing layout. Merge new group/position
entries into that layout; create a layout only when none covers the destination
graph. Allocate new owned node/edge/group identities and report the container
projection. Mod Matrix and Script references outside the member set refuse;
they are not dropped as boundary cables.

Exact inherited-glide comparison uses `GlideTime` value equality, without a
tolerance. Preview supplies an explicit seed when provenance is unavailable,
redacted or unseeded; provenance never supplies runtime authority. Transport
tempo is caller host context, not an inherited instrument value. Templates,
like presets, explicitly carry the shared allocation/resource state.

## Built-ins and source-less content

A bare canonical native patch uses the bare `PatchDefinition` variant. Actual V1
built-in constructors return `pertylizer::patch::Patch`, which also has settings
including master volume, optional BPM, preview octave, glide and effect order.
Those fields cannot be discarded under the label "bare graph". An explicit
standalone conversion may construct canonical instrument content when needed,
with null source-project context and a report covering every mapped, defaulted
or omitted value. It may not invent a source project or claim that defaults came
from one. V1 standalone loading policy remains unchanged; no automatic project
converter fallback is enabled for patch/template files.
For V1 built-ins specifically, always choose complete instrument content and
report construction/defaults: every actual V1 `Patch` has `PatchSettings`.
The bare variant is for genuine bare canonical native patch content.

Unhosted built-in groups retain their real template metadata and explicit lack of
source project/role. Qualification uses an explicitly chosen execution context
or a named intentional exclusion, not invented persisted source context. All 68
patch constructors and 12 group templates remain required corpus members.

## Standalone V1 source admission frame

Direct built-in conversion must start with the original serialized V1 Patch or
GroupTemplate, indexed at its actual root. Explicit opt-in admission distinguishes
these kinds from ProjectFile sources. It neither wraps input in a project nor
infers a kind from an arbitrary version string. V1 Patch.version is retained
source data; the caller's explicit current-V1 standalone profile selects the
frozen V1.1 module/setter catalogue. This selector is not evidence that the
standalone source had a project version, root seed or inherited defaults.
Native/project envelope markers refuse at this entry point. Project dispatch,
SourceCapture, owner census, project-root record interpretation, global controls,
transport, metadata and project conversion reports continue accepting project
sources only. Standalone admission currently accepts object roots only;
positional Patch/GroupTemplate records refuse explicitly. No application load
fallback changes.

The existing byte/depth/value/pointer admission controls and duplicate decoded-key
refusals apply before graph conversion. Exact text, unknown fields and original
JSON coordinates survive for later dispositions. Malformed graph pools remain
inputs to the existing best-effort graph converter; admission must not fabricate
missing pools or repair them by serialization. Controls must use all actual 68
patch and 12 group constructors directly, plus exact source/index and limit
refusals. Graph decomposition alone does not establish complete package content,
metadata/settings/default reports, native package round trips or compile/audio
qualification; all remain required by the preceding built-in frame.

A changed ordinary project acceptance rule, project-only report/census accepting
standalone input, invented wrapper/context, wrong catalogue selection, lost raw
source location, unbounded indexing or silent envelope reinterpretation blocks
this admission scope. Full standalone conversion remains incomplete until final
canonical content and its source-qualified report are implemented and qualified.

## Standalone conversion report target frame

The conversion report must bind the actual validated result, including its
domain-separated semantic digest, namespace and package kind. A standalone
source must never need a ProjectDocument to emit diagnostics. Reuse the existing
report actions, source locations, canonical node/Script values, quota accounting
and failure poisoning through a private read-only target view over either a real
ProjectDocument or a real ValidatedPackage. Project-specific producers require
an actual project target and fail clearly for packages. Source Patch selects a
complete instrument preset, GroupTemplate selects an unhosted template, and source-less
results require null source-project context. A bare patch is not the conversion
result of a V1 Patch with settings.

Existing project report versions 1 through 5 retain their exact serialized
meaning and bytes. Standalone reports use a separate
`pertylizer.v1_standalone_conversion_report` version 1 envelope with explicit
source kind, current-V1 module profile and native package kind; they omit project
source-version/member claims. Its actions use the existing V5 diagnostic rules,
including source repair and logical Script parameter identity. Serialized
envelope version and internal action profile are separate. Package sample decode
and intended-resource evidence require a future actual standalone resource
capture; plain source admission cannot borrow a project's capture or certify
decoded assets. Such evidence requests refuse and poison completion.

Canonical structural field paths are relative to the actual project or package
body, never a fabricated wrapper. Shared graph diagnostics retain whole-node,
edge, position and same-instrument graph-pair checks. This step supports complete
instrument graph diagnostics; source-less group graph construction still needs
its explicit unhosted conversion policy. Reports retain original source and
bounded copied diagnostics, not native owner/snapshot authority. Limits control
data records/captures rather than physical application memory grants.

A changed existing report, mismatched source/result kind, invented context,
wrong digest domain, foreign candidate, wrong graph owner, stale value/path,
structural Script-state leak, unsupported sample evidence acceptance or unpoisoned
failure blocks acceptance. Controls must exercise real validated package bodies,
existing project report fixtures, source and target mismatch, fields/Script
values, quotas and canonical package round trips. Complete standalone conversion
and the original 80-member compile/round-trip requirement remain outstanding.

## Proposed standalone construction policy

Status: independent design consultation complete; direct preset construction is
implemented and under qualification. Direct unhosted template construction is
also implemented and under qualification. The design consultation itself changed
no application loading policy.

The implementation consumes the actual standalone source at its real root
and produces one complete preset or unhosted template, its exact assets and a
source-qualified report, or a named refusal. A single unpublished allocation
batch supplies every result identity. It must not construct a ProjectFile,
ProjectDocument, project-owner reservation or OpenInstance as conversion input.
The caller supplies the result namespace; it is not derived from source bytes.
Identical source bytes, namespace, creation inputs and profile must produce the
same canonical result and report. Independent conversions with different
namespaces have different qualified identities/digests; reordered source bytes
do not promise the same fresh identity assignment. Reordering collections within
one native result must retain its stable IDs and references.
An explicit runtime qualification host is a destination, never source context.
Existing project producers remain wrappers around shared field/graph kernels;
their accepted source semantics and report bytes must remain unchanged.

### Preset settings and scope

The proposed profile shares the accepted native-first patch graph interpretation
and preserves actual per-instrument patch controls. It does not claim complete
GUI patch-load replay. Global settings are not promoted into instrument controls.
The actual GUI calls `patch_bridge::load_patch` with `apply_global = false`
(`gui/egui_backend/project_flow.rs`); that branch skips master gain and glide,
always applies preview octave and explicitly restores nonempty effect order.
`session::apply_patch` restores octave but does not restore that saved order.
`PatchSettings` also has distinct whole-settings versus member BPM defaults.
These are source-surface asymmetries, not facts about a missing source project.
GUI saving copies current global master gain and app-wide glide into the patch;
headless saving and all 68 built-ins instead leave serializer defaults 0.8/0.0.
The source record does not identify which origin produced those values. They
are global snapshots or defaults, not proof of patch-authored intent, and no
active patch-load path reapplies them. This follows the embedded-project
converter's existing ignored-global policy rather than creating a cross-kind
gain/glide difference.

| Source data | Proposed native disposition |
|---|---|
| Patch name/version/author/description/notes/color/tags | Preserve canonical patch metadata through shared source-field parsers; report each repair or omission. Set the instrument name from the real patch name and report its second destination. |
| `settings.master_volume` | Report a present value as SourceIgnored and retain its exact original source for audit. Native instance trim comes from explicit typed creation inputs; no local gain is inferred from the saved global snapshot/default. |
| `settings.glide_time` | Report a present value as SourceIgnored and retain the exact source. Glide override comes from explicit typed creation inputs, normally null to follow destination glide. Do not disable inherited glide merely because the serializer wrote zero. |
| `settings.octave_offset` | Preserve checked preview intent in `performance.preview_octave`. |
| `settings.effect_chain_order` | Resolve unique retained effect addresses and preserve their explicit order, with the existing checked source-order fallback/disposition policy. Preserve module declaration order separately from processing order. |
| `settings.bpm` | No transport is created. Report a present value as omitted and qualify that standalone tempo is not materialized, including the known constructor default when relevant. |
| `settings.canvas_size` | Report the unsupported canvas-extent hint as omitted. Preserve node/group geometry; width/height are not pan/zoom and cannot become a fabricated viewport. |
| Instrument-only performance/mix/tuning values, instance trim and patch output trim | Require explicit typed creation inputs and report native construction/defaults. These inputs do not override source-controlled name, preview or insert order. No seed, tuning or glide is claimed to have come from a source project. |
| Instrument description/category/color | Use explicit typed presentation inputs and report native construction/defaults; these are distinct from the retained patch description/color metadata. |

Scalar handling must reuse the accepted V1 boundary/default/setter laws and
canonical native domains, including missing whole settings versus missing fields,
non-finite/out-of-domain values and native-first preservation where supported.
It must never silently clamp persisted input or label a native repair as a source
default. Exact scalar transfer does not certify execution equivalence: emit each
scope qualification once at an actual existing source anchor, retaining V5's
owner/capability/source binding rules. Group layout metadata and exposed ports
use the same stable source-address bindings as the graph.

### Unhosted group graph

The selected group interpretation deliberately uses the accepted native-first
patch-load module/address/parameter and graph law, not GUI template-insertion
replay. It operates on the original GroupTemplate root without creating a Patch
wrapper or claiming a source instrument. Exact and SourceRepair graph labels
refer to that selected patch-load law. An additional qualification at the actual
group source root states that the GUI insertion surface is not reproduced.

The differences require explicit controls and dispositions beyond the 12 built-ins:

- A migrated Amplifier `left`/`right` cable gets the existing port-normalization
  rows and a qualification that GUI insertion does not migrate that port. Exact
  patch-load connectivity is not a claim that the GUI accepted the cable.
- A retained Script program/description has its actual transferred values and
  an owner-qualified diagnostic that GUI insertion does not install that program
  or description. Activation is never silently called GUI-equivalent.
- Nonstandard raw IDs such as `a`, and ambiguous duplicate addresses, get named
  identity omissions under the selected address law, despite GUI acceptance of
  arbitrary raw ID keys. They do not silently become a different local identity.
- Mod Matrix/Script references bind only to declared retained local members
  under the patch-load law. Qualify the difference from GUI insertion's raw host
  address handling; unresolved host references are omitted/refused, never
  promoted from an invented destination/source context.
- Empty source groups and groups with no supported retained members refuse by
  name. No fabricated empty package is created merely to attach diagnostics.

Use a real single native graph destination from the beginning. The existing
two-distinct-graph instrument target must remain valid; do not bypass its alias
check, construct two graphs with one identity or flatten an instrument after
staging its source-qualified traces. A separate unhosted target mode shares
module/default/parameter kernels while retaining the frozen source factory's
voice/effect classification for source reference and cable decisions. Equality
of native destination graph IDs must never relax that selected source-role law.
Native-first cable repairs remain explicitly SourceRepair rather than being
called exact accepted source connectivity. Source samplers without actual material retain named missing-resource
dispositions; they do not acquire fabricated playable defaults.

The group owns exactly the retained nodes, positions, one native group and its
validated exposed member references. Preserve actual catalogue metadata and
relative coordinates, with explicit native group-origin/collapsed defaults.
Template name/color also populate the native group's name/color, with both
actual destinations reported, as the V1 insertion surface does.
Origin stays `Unhosted`, source context stays null, and no output, captured role
or processing order is inferred from category or the first exposed port. Invalid
effect cables/ports cannot become valid merely because they were drawn: the
frozen Chorus/Reverb factory descriptors have no connectable ports, despite
authored stereo wires in the actual `Chorus + Reverb` template. Every omitted
wire/interface endpoint needs its own source disposition.

### Qualification and stopping rule

All 68 patch and 12 group constructors remain required. Check every source leaf
has an exact, normalized, omitted or unqualified disposition, while native
construction defaults are separately identified. Validate and round-trip each
actual package with unchanged exact assets and semantic digest. Compile each
through an explicitly identified destination/runtime context or record a named
intentional exclusion; never substitute a source project wrapper. Group effect
chain order and host output are explicit qualification inputs, not persisted
source facts. Missing assets, unsupported nodes, stereo projection and scope
changes remain visible in the report and preclude unearned sound-parity claims.

The design fails on global snapshots/defaults silently becoming patch-authored
gain/glide, gain-stage equivalence claimed across effects/clipping, source factory roles inferred from
native graph identity, fabricated context/order/output, unreported source loss,
unstable IDs, partial publication, or a report that cannot bind the final package.
The resolved ignored-global and unhosted source-law rules are implementation
constraints; the final code still requires its independent risk-selected review.
Full original 10D acceptance remains due.

## Falsifier and stopping rule

A second graph/parameter schema, unresolved or role-invalid reference in a
validated package, extra resource payload, changed implicit default/seed meaning,
mixed-graph flattening, lost chain order, silent loss, wrong dispatch, an asset
mismatch, fake source authority or partial import publication blocks acceptance.
A missing convenience does not. The design itself fails if the selected canonical
types cannot express these ownership/context rules without fake entities.

Required controls include strict missing/unknown/null/version rejection, graph
JSON identity across project/package surfaces, invalid reference/role and Script
selectors, exact closure with privacy controls, mixed-graph/order/output cases,
source-less built-ins, explicit tuning/glide policy, random-remap qualification,
copy-source authority separation and remap rollback. Body census, conditional
context, Script bindings, parameter selectors, editor ownership, chain order and
exact resource/asset closure are implemented and independently reviewed. The
independent reads, repairs and scoped controls are recorded in the
[Phase 10D work log](phase-10d-work.md). Bounded versioned JSON-member decoding
and canonical byte round trips pass scoped controls and independent review.
Package-backed planning and complete-instrument preparation pass independent
review as described below. Bare-patch creation also passes independent review; archive
I/O and application integration still require implementation and qualification.
Template insertion also passes scoped controls and independent review.

## Instrument import implementation checkpoint

The copy context now retains either an actual project snapshot or an actual
validated package. Shared graph, instrument, layout, tuning and sampling
rewriters consult that source directly. Project-only operations require an
actual project source; no package operation manufactures a project, master bus,
snapshot lifetime or open instance. Existing project-plan accessors retain their
actual source snapshot. Package source tokens and bindings remain private to one
captured plan, even when source/destination namespaces or ordinals coincide.

Package planning accepts an explicit selected ownership frontier from the
validated census. Referenced resource roots may be selected for copying or left
external to that frontier and explicitly bound to destination definitions. It
does not silently expand ownership through references. Associated layouts must
be selected. Instrument import uses the existing exhaustive graph/resource
rewriters, validates the complete candidate and planned identity delta, audits
policy consumption, then returns one ordinary prepared destination snapshot.
Only the owner's guarded commit publishes it. Whole-project, bare-patch and
template operations do not acquire this complete-instrument attachment policy.

An instrument with symbolic glide requires an explicit package import choice:
follow destination, require exact equality with captured source glide, or
materialize that captured value as an instrument override. Choices requiring
capture reject absent context. Existing project-copy behavior remains unchanged
when no new glide choice is supplied. Tuning uses the existing explicit choices;
materializing the source default requires actual captured package context and a
selected tuning definition. Neither policy changes root defaults or seed.

The import report retains source/destination instrument and namespace identities,
actual captured context, resulting tuning/glide, consumed tuning resolution,
selected glide policy and a typed ID-remap randomness qualification.
Identity remapping changes ID-derived randomness even for equal seeds; the report
and prepared data do not establish audio equivalence or runtime admission.
Copy input/output limits count canonical body/document data and referenced asset
bytes. They remain data-volume limits, not allocator, execution-time or lifetime
retention grants; source capture/planning precedes those limits as for project
copying.

A foreign/stale source token or binding, destination lifetime/revision mismatch,
unresolved reference, unused choice, missing planned declaration, unplanned
identity, root/default/seed mutation, or publication during preparation blocks
this checkpoint. Required controls exercise real owner commits, missing context,
exact policy/budget boundaries, refusal rollback and source/destination ordinal
collisions. Bare-patch creation, template insertion and portable package images
have their qualified checkpoints below. Source-project export extraction,
physical application custody/integration and full phase-exit qualification remain open.


## Bare-patch creation implementation checkpoint

A separate `BarePatchImportPlan` accepts only an actual bare patch preset and an
explicit selected ownership frontier containing its patch. It retains the same
validated package and destination capture as other package plans. Source remaps
and exactly three typed destination creations (instrument, channel, empty insert
graph) share one provisional allocation batch. Empty ordinary copy planning keeps
its existing no-allocation/no-floor behavior. No source instrument is fabricated.

The caller supplies full typed creation settings for performance, trim, channel
mix and presentation. References in these settings are explicitly destination
references, including any actual provisional creation IDs; whole-candidate
validation must resolve them. These values are not attributed to absent source
performance or inherited defaults. Bare-patch import does not consume source
instrument tuning/glide policies. Its report distinguishes a patch root from an
instrument root and retains the actual source context/provenance and ID-remap
randomness qualification.

Shared patch/resource/layout rewriting preserves patch metadata, output trim,
parameters, source assets, group interfaces and graph-scoped layout intent.
Missing associated layouts refuse; no implicit layout-scope projection occurs.
Source resource roots may be selected or require explicit destination bindings.
The new channel has no inserts. No track or replacement instrument is inferred.

The complete candidate must add exactly the mapped source declarations plus the
three privately staged creation IDs, while retaining all destination declarations.
The ordinary project/instrument delta checker uses an empty creation set and
keeps its existing meaning. Only the operation's private typed creation record
may authorize extra destination identities. Preparation returns one ordinary
owner-guarded snapshot and inspection report; allocation exhaustion, unresolved
creation references, omitted resources/layouts, foreign bindings or stale owner
custody publish nothing. Source selection counts exclude the fixed three real
creations; result JSON byte admission includes their full data. As elsewhere,
these are data-volume limits, not runtime/lifetime retention grants.

A fabricated source instrument, caller-forged creation allowance, extra/missing
created identity, silent replacement, changed root/default/seed, lost patch trim
or metadata, resource/layout omission, or partial publication blocks this slice.
Required controls exercise actual owner commit, exact result byte limits,
exhaustion after source remapping, shape/custody/refusal rollback, layout retention
and explicit destination resource reuse. Template insertion and portable package
images have their qualified checkpoints below. Source-project export extraction,
runtime/application integration and full phase acceptance remain open.


## Template insertion implementation checkpoint

Template insertion selects every actual component node/edge/group and explicit
resource roots from the validated package census. It does not allocate the
source graph/layout as new destination containers. Those two containers receive
explicit reported projection into a captured typed destination graph and its
existing covering layout, or one real newly allocated graph-scoped layout when
none covers it. Source containers cannot become owned-remap tokens. All owned
component IDs, hidden Script state and selected resources still use the shared
qualified mapping service and one provisional allocation batch.

A typed destination selects Patch, Channel, Master or Return. Chain variants
require Start/End/Before/After an existing destination node, never an untyped
index. Actual destination role must match that selection. Captured source role
must match too and its exact chain order is retained. Unhosted chain content
requires an explicit exact permutation; unhosted patch content has no chain
order. Extra/absent order choices refuse rather than infer topology or list
order. Existing chain order outside the inserted subsequence is preserved.

Shared exhaustive node/edge/Script/parameter and group/layout rewriters are
reused. Source graph output is a separate explicit keep-destination/use-template
choice; unavailable source output refuses. Internal edges and canonical exposed
ports remain authored data even for editing-only chain configurations. No
boundary cable is synthesized. Whole-candidate validation and exact planned
identity delta run before one ordinary owner-guarded publication.

Existing graph- or instrument-scoped layout containers retain their scope,
viewport and unrelated entries. New containers have no viewport. Group-local
positions are retained without implicit translation. Source viewport intent is
reported as unapplied. Library template metadata has no matching project graph
schema: retain it explicitly in the report as catalogue metadata not written to
the project; never coerce free-form author text into structured project authors.
Canonical group name/color/interface data is preserved in the actual project.
The report also records graph/layout projections, resulting output and chain
order, source context and ID-remap randomness qualification.

A copied/fabricated container, wrong host role/order, unresolved anchor/reference,
implicit output/default/seed mutation, duplicate covering layout, dropped internal
edge/interface, unreported metadata/viewport disposition, identity-delta hole or
partial publication blocks this slice. Required controls cover all four roles,
unhosted/captured order, existing and new layout containers, output policy,
Script/Mod Matrix remapping, exact budgets, real owner commit and refusal/custody
rollback. Portable package images have their qualified checkpoint below.
Source-project export extraction, runtime compilation, archive/product integration
and the complete 10D exit remain separate outstanding requirements.


## Portable package image implementation checkpoint

An export image consumes a separately owned validated preset/template package,
not a live owner or saved capture. The caller explicitly selects the existing
`SourceProvenancePolicy`. Preserve retains inert sample hints, optional original
blobs and known/unseeded/redacted seed provenance. Redact removes imported path
hints and all optional original-source blobs through the same sample policy as
portable project export, and replaces present known/unseeded seed provenance
with the existing Redacted marker. Absent source context stays absent. Required
inherited tuning/glide context, canonical PCM, graph/layout/content, allocation
namespace/high-water and identities remain authored data.

Names, descriptions, scripts, tuning text and template catalogue metadata are
not heuristically scrubbed. This is the declared source-provenance policy, not
an anonymity claim or namespace rebase. The local report names affected sample
IDs and removed original-asset fingerprints without retaining paths or seed
values; it is not embedded or automatically exported with the package image.
Sample changes are reported in canonical sample order, path before original,
then the one seed-provenance change. Already redacted/absent carriers add no
fictitious change.

Input and resulting native JSON members and asset declarations must satisfy the
same explicit `FormatReadLimits`, so redaction cannot hide an over-limit original
payload. An explicit report-record limit bounds actual reported changes before
mutation/reservation. These are data/member/record limits, not transient heap,
retained-storage or runtime grants. The caller admits any prior cloning and cold
serialization/validation scratch separately. The existing portable-project
retained-storage grant remains unchanged and is not reused as a package quote.
Changed outputs are revalidated with their exact selected immutable asset
closure; unchanged outputs reuse the already-validated checked input capability;
source leases remain strong, with no source rate/encoding/sample retagging.

A seed/path/original blob left under Redact, a private value in the local report,
changed PCM/content/context/identity, a missing/extra output asset, a false quota
or anonymity claim, implicit policy, changed existing project export behavior or
any file/owner/saved-marker mutation blocks this slice. Controls cover both
preset kinds and templates, exact asset bytes/lease survival, policy idempotence,
missing context, shared originals, original-input limits and exact/one-short
report limits. Source-project selection/extraction, physical application custody,
archive I/O and product save/export integration remain separate open work.


## Source-snapshot export extraction frame

Extraction borrows one actual immutable `ProjectSnapshot`; historical captures
are allowed and the local report records the exact source revision/namespace.
It mints no owner, source project or new identity. Explicit preset selection is
complete Instrument or BarePatch. Complete instruments retain both owned graphs,
performance/channel settings and associated graph/instrument layouts. Bare
patches retain only the selected canonical patch; omission of instrument/channel
settings is reported. Their graph-scoped layouts stay intact. Instrument-scoped
layouts are projected to the selected graph with positions/groups filtered;
mixed selected/unselected graph groups refuse. Empty groups follow the explicit
bare-graph selection. Scope projection, excluded record counts and any unapplied
shared viewport are reported.

For bare patches, omitted instrument settings means performance/channel controls,
the insert graph and its processing order. Editor omissions are separate: an
excluded graph-scoped insert layout has one whole-layout disposition, including
its groups/positions/viewport; a shared instrument layout instead reports its
projection and excluded entries. Preset selection does not select project-owned
automation lanes, placement/node bindings, tracks or Mod/Note Grids, including
their inbound references to the chosen instrument. These remain project data.

Template selection identifies a real layout/group and optional explicit graph.
Members' actual direct graph owners must agree and be covered by the source
layout. Mixed graph groups refuse; non-DSP graphs refuse by name. Empty
instrument-scoped groups need an explicit covered graph. Template content is
exactly the chosen group nodes/internal edges, with captured role and exact chain
subsequence. Boundary edges and a root output outside the selection are reported
and omitted; Script/Mod Matrix references outside remain named refusals, not
silently erased or promoted. Selected positions/group/interface data retain their
coordinates. Nonmember position/group counts and the unapplied source viewport
are reported. Template catalogue metadata is explicit caller-authored data;
project structured author fields are not implicitly converted to free-form credit.

Incoming graph-local Script/Mod Matrix references from an excluded root node to
a selected node have a separate disposition per source-root/target pair, using
the shared canonical reference walker. Repeated references within one root are
deduplicated. Project-owned automation, placement/node bindings and other graph
containers remain outside template selection, as for preset selection.

The canonical content walk selects sample maps, then zone samples and their
canonical PCM/original assets, plus explicit or conditionally inherited tuning.
No resource-table row selects itself. Actual source seed and conditional
instrument defaults become source context; no absent source performance/default
is invented. Original selected body and asset closure validate before applying
the already-reviewed explicit portable-package provenance policy and member
limits. A separate selection-report record count bounds actual emitted events;
counts of unrelated excluded entries are aggregate typed counts. These remain
cold data/record controls, not transient or retained heap/runtime grants.
Source cloning and scratch admission remain the trusted caller's responsibility.

A wrong-source/ambiguous graph, mixed-role flattening, missing/excess resource,
external reference promotion, silent boundary/output/scope loss, metadata/default
invention, dropped source capture, incorrect report, implicit provenance choice,
identity rebase or owner/file/saved-marker mutation blocks this slice. Controls
must use real owner snapshots, include instrument and graph layouts, chain roles,
empty/mixed/non-DSP groups, reference refusals, exact resources and strong asset
custody, stable canonical round trips and explicit reports/quota boundaries.
Archive/product integration, physical export custody, built-in qualification and
the complete repository/10D exit remain separate outstanding requirements.


## Actual builtin package and runtime checkpoint

The direct constructors now qualify all 68 actual standalone preset packages
and all 12 actual unhosted template packages through validation, canonical
round-trip, digest and strict source-leaf disposition controls. The runtime
requirement for these 80 builtin packages has a bounded development-host witness:
see the [preset method](phase-10d-preset-runtime-method.md) and
[template method](phase-10d-template-runtime-method.md), their checked-in exact
application inventories and the reviews linked from the
[implementation record](phase-10d-work.md#actual-native-template-runtime-qualification).
All actual packages are imported into explicit native runtime destinations; no
V1 project wrapper is fabricated around standalone source.

All 68 preset cases have intentional first-refusal exclusions of the bounded
development compiler. Of the 12 explicitly hosted templates, two LFO cases
compile and demonstrably affect actual rendered audio, AM Synthesis compiles
silently with its converted loss/inert nodes visible, and nine cases have named
source/binding-qualified first refusals. Native positive controls compile and
render audible audio. No exclusion claims inherent native unplayability or full
V1 performance parity. Earlier component checkpoints' open builtin-qualification
statements are superseded only for this all-80 package/explicit-host scope.
Standalone Sampler source capture, broader sample-map/zone/tuning/profile and
lifetime qualification, archive/product integration, physical export custody and
the complete repository/Phase 10D exit retain their original requirements.
