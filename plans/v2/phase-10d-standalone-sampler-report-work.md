# Captured standalone conversion producer and report

Status: the captured report codec, private coverage ledger and complete Patch/
GroupTemplate producers are implemented and independently reviewed with scoped
verification. Full core/repository qualification remains due before commit or
Phase 10D exit.
Archive/recovery/application approvals and full Phase 10D acceptance are separate.

## Additional report profile

Provide an explicitly selected captured producer for Patch and GroupTemplate.
It returns a real validated native package and a complete captured conversion
report together. Existing plain standalone constructors, their report format
version 1, project report versions 1-5 and native package/project formats retain
their current output and meaning. Add standalone report version 2 only through
the new producer; do not switch an existing writer or reinterpret old fields.

The existing `pertylizer.v1_standalone_conversion_report` header keeps its source
digest/kind, current-V1 module profile, catalogue and native-kind/namespace/digest
meanings. Version 2 adds two scoped inventories, in fixed order: `standalone` and
`library_export`. Each inventory uses the existing name/ordinal/kind/bytes/sha256
member shape. The export additionally declares its actual project version and
the fixed binding policy `explicit_declared_library_export_v1`. That policy
states that availability is relative to this selected export, with no original
session, hydration, project-default or V1 audio-equivalence claim.

Every row carries a typed `source_scope` followed by its actual `source_document`
member and pointer. Scopes are derived from exact capture identity; callers do
not choose them. Primary convenience records use the standalone capture's actual
`source` member. Export project/metadata/WAV coordinates stay in the export's
capture. Equal bytes or labels cannot substitute for either capture. The report
retains the pair and copied diagnostic values, with no native asset leases or
publication/storage authority. Existing row serializers stay unchanged for the
older profiles.

## Reference history and exact final resources

Use a new captured-only typed reference action, issued from an actual standalone
node trace. Record the exact source SampleId, route and numeric/type/choice
observations, resolution `available`/`omitted`/`undeclared`, and assignment
`superseded`/`final`/`owner_omitted`. Historical availability describes staged
resources only. It is not a native map destination claim.

An optional owner graph/node identifies the actual retained native node. A
`final_binding` may name a native map and optional sample only for the final
assignment of a retained node, after checking the exact expected definition and
actual packaged resource values. An omitted owner has neither a native owner
nor a final binding; all of its events use owner_omitted, while their resolution
and original event order remain intact. Historical intermediate map/sample IDs outside the package
must never be serialized as destinations or native ValueChange fragments.
Superseded inputs remain source-qualified observations even if another node
keeps that resource in the package. No project hydration fields/policies apply.

Decoded-sample witnesses keep the existing fixed WAV law and explicit intended
source/native identity pairs, restricted to the final package's retained samples.
Adapt target lookup to actual package resources without admitting project
SamplerResourceEvidence or enabling decoded evidence in plain standalone V1.
Distinct sample entities sharing PCM remain distinct. Evidence is prepared from
the actual capture/decoder; do not decode again without a work allowance.

The library trace verifies retained expected sample values and emits their
metadata/decode diagnostics. A valid decoded source resource outside the final
closure receives an explicit captured-only `resource_not_selected` omission,
with no native entity mapping. This is a captured-only typed exclusion action,
not a freely supplied Omission reason. Its private evidence binds the actual
decoded WAV, source/native intended pair and absence of that native Sample from
the final package. A matching real unused metadata record must receive its own typed
exclusion, bound to its actual census-owned record coordinate. Suppress that
unused owner's targeted apply/default rows, whose destinations are outside the
package. Preserve record-level structural/identity/dependency/shadowing errors
and table-repair qualifiers rather than reclassifying failures as selection.

Retain real metadata-record provenance separately from constructor/default
anchors. The implemented table provides the actual selected record for each
staged, decoded native SampleId. For undeclared/omitted resource records, the
coverage implementation additionally retains their source SampleId and record
coordinate in a private typed failure-census proof; there is no native SampleId
for that case. The metadata census issues this proof, separately from the staged
sample table, and its emitter checks the actual source record ID and scope. Suppress unused samples' constructor/default diagnostic rows; they
consume no source value and grant no coverage. In particular, never turn a
constructor row at metadata.json root into an omission. Retained samples'
constructor rows remain anchor-only even when they share that coordinate with
real metadata records. Corrupt/aliased/unsupported resources and record-level invalid identity,
structure, dependency or shadowing keep their true failure dispositions.

Give the export project primary a dedicated captured-only exclusion action with
the fixed policy `declared_library_export_project_excluded_v1`. Its private
evidence admits only the exact pair's library-export primary at the root and
never the standalone primary or metadata. It explicitly excludes all project
state. Its new JSON presence shape is `captured_document` with exact byte length
and SHA-256, rather than embedding the whole song JSON. The original JSON stays
inspectable through the retained capture. This action's exact document exclusion
can cover that primary's leaves; a generic root omission cannot. Charge its
small encoded observation and both inventories against report bytes before
completion. Every export member must receive a disposition. Do not carry unused
resources merely to let the old project reporter validate them. Existing report
profiles reject all these new actions and presence shapes.

## Complete producer and completion boundary

Create the captured report builder only inside the model's complete producer.
It is not a new public constructor for arbitrary manual builders. The producer
owns the library, graph and source-owner traces and must successfully consume
them before returning the package/report pair. Failed emission poisons builder
completion and fails the conversion; no partial report is returned as complete.

The Patch path reuses actual standalone metadata, settings, outputs and groups,
plus caller-owned native creation values. The template path reuses actual
metadata and interfaces and caller-owned layout creation values. Both use the
captured graph entry points and exact final-node resource projection. All IDs
come from the shared checked batch. Source-less context stays null; tuning,
glide, seed, source-project defaults, role, output and effect order are not
invented. Existing named topology/no-retained-template refusals remain explicit.

In addition to required successful trace stages, completion checks source-leaf
coverage in both captures, including empty JSON containers and every blob or
directory root. Apply the following closed rules, with exact capture scope,
member and RFC 6901 component boundaries:

- Exact, Normalized, ValueChange and reference actions cover only the actual
  JSON leaf they address. A checked DecodedSample action covers its actual WAV
  blob root; accepted blob/directory omission dispositions cover their own root. They never cover descendants. Root creation/default
  anchors grant no coverage, even though their native destinations are valid.
  Unqualified actions grant no data coverage at any depth.
- Compound transfers require the trace to emit the actual per-leaf checked
  mappings. An object Sampler reference records its sample_id child; extra
  fields receive their own checked omissions. Container-level transfer rows
  may remain diagnostics but cannot hide missing child dispositions.
- Descendant coverage requires private, typed subtree-disposition evidence
  issued by the interpreter that actually omitted the owner/value. Generic
  record/record_at calls cannot mint it. Permitted issuers are: graph declaration
  or missing-resource owner omission; record/catalogue unknown-field census;
  whole-value input rejection with checked native replacement or absence;
  metadata structural/record rejection, invalid record identity, shadowing,
  or missing/omitted-resource dependency census; a frozen-law known-ignored-field
  interpreter; the real unused metadata-record exclusion;
  and the exact export-project exclusion above. Each claim binds its original
  coordinate and accepted disposition row. It is registered only after that
  row succeeds and is checked against the final target where relevant.
  Metadata MissingAsset/DependentOmission evidence binds the actual record's
  source ID to the declared export's undeclared/omitted resource resolution;
  InvalidIdentity binds the census's rejected record, not a constructor anchor.
  Known ignored fields include non-script modules' scripts values and metadata
  sample_rate/channels/frame_count values, even when they are compound. Their
  evidence verifies the actual schema role and immutable interpreter decision;
  a SourceIgnored reason alone grants no subtree credit. These are the closed
  issuer categories. Any other compound disposition must emit checked per-leaf
  omission/transfer rows under the same admitted indexes and report budgets,
  rather than silently introducing another subtree issuer.
- A rejected non-object parameters pool receives an explicit InvalidValue
  omission and whole-value rejection evidence. Non-array tags receives the
  same explicit loss alongside its native-default diagnostic. Neither case
  inherits coverage from a generic normalization row. Whole-table metadata
  SourceMetadataStatus::Rejected alone grants nothing: salvage may retain rows.
  Only the actual structural-rejection/record-census evidence can cover the
  specific container it discarded.
- Valid empty interpreted collections without a native collection counterpart
  receive a captured-only typed empty_source_container observation, issued by
  the actual field interpreter (for example an empty metadata samples table
  or parameter map). It verifies the empty raw container and its schema field
  role, and describes no native entity or execution. It cannot be minted from
  an arbitrary coordinate or standalone root. Existing truthful empty-array
  native mappings can still cover their addressed empty leaf directly.

The subtree evidence is a private producer coverage ledger, not a new native
field or a public completeness grant. A public Omitted row by itself covers
only an addressed leaf. An export-project exclusion is a deliberately specified
whole-document policy; it cannot be substituted for ordinary owner omissions.
Missing required stages or leaves block completion. In particular, root creation
rows or unused default anchors cannot hide an unreported existing metadata
leaf of a retained sample. A retained sample with no real metadata record is
valid and uses anchor-only constructor diagnostics; no record is fabricated. Absent-member diagnostics remain justified only by the
export's completed inventory.

Use the existing bounded indexes to enumerate JSON leaves, preserving raw number
text and treating empty objects/arrays as leaves; do not parse through JSON Value.
Use component-aware ancestor lookup bounded by admitted pointer depth and report
rows, rather than an unbounded second index/parser or all-leaf/all-row cross
product. These remain cold work/data limits, not new heap/storage grants.

This boundary applies to the new producer/profile. An existing manual plain V1
builder can still finish after skipping traces; that remains an immutable
diagnostic object without complete captured-producer certification. Do not
claim that native graph data can carry unforgeable producer provenance.

## Falsifiers and verification

Acceptance fails if source scopes merge; an equal-byte foreign capture/trace is
accepted; a historical-only map becomes a packaged destination; final resources
or asset identity change; unused decoded resources are silently discarded or
retained; export project defaults enter the package; old report bytes or accepted
action meanings change; a missing required trace/leaf can complete the new
producer; or a diagnostic object claims original-session/audio/publication
authority. Optional implementation detail does not block acceptance.

Controls must use actual Patch/GroupTemplate roots and declared WAV/metadata
exports, including overwritten/unknown/invalid/default references, unavailable
and aliased resources, independent source/export versions, both retained and
omitted nodes, empty containers, root metadata/settings/groups/interfaces,
Scripts/Matrix and ordinary mixed graphs. Check exact and one-below cumulative
report/native-capture/index budgets. Round-trip actual native packages, verify
the report's package digest, retain source diagnostics after dropping inputs,
and reject changed packages, foreign evidence and missing coverage. Use a
missing-stage/leaf fault to prove the completion check, and pin all older report
fixtures. Run scoped controls, the actual standalone corpus, affected gates and
independent design/final reviews; full repository qualification remains required.


The [initial design consultation](reviews/phase-10d-standalone-sampler-report-design-review.txt)
blocked ambiguous compound coverage, unsafe unused constructor-anchor omissions,
and the undefined export-project disposition. Findings were read and reported
before the closed coverage rules, explicit source-record provenance and typed
export-document exclusion above. Source version controls vary the export's
actual project version; standalone stays on its current-V1 catalogue profile.
This is an additive, explicitly selected report profile with all existing writers
and contracts unchanged, consistent with the earlier additional report profiles;
no existing serialized meaning or native format is approved for change here.
A focused independent reread must verify these repairs before acceptance.


The [focused design reread](reviews/phase-10d-standalone-sampler-report-design-focused-review.txt)
confirms the constructor-anchor and export-project repairs. It blocks missing
subtree issuer categories for metadata identity/dependency failures and known
ignored compound fields. Those findings were read and reported before naming
the additional categories and the bounded per-leaf fallback above. The frame
also makes real unused-record exclusion mandatory, suppresses its unused target
rows, names retained WAV-root coverage and distinguishes missing existing leaves
from a genuinely absent optional metadata record. A final independent artifact
read must verify this repair alongside the source-index/provenance foundations.

Two implementation foundations are implemented without enabling a new
report profile: borrowed JSON-leaf enumeration on the existing capture index,
and actual metadata-record coordinates retained separately from constructor
anchors in LibraryTrace. These were qualified before the complete producer
implementation described below.


The [independent artifact review](reviews/phase-10d-standalone-sampler-report-foundation-uncommitted-review.txt)
finds no blocking contract or foundation-code defect. It confirms the repaired
issuer rules, real-record/anchor distinction, scoped export-document exclusion
and leaf classification. Its non-blocking provenance wording note was read and
reported before distinguishing the implemented staged-sample table from the
outstanding failed-resource source-ID proof above. Its optional notes are kept
explicit: leaf order is pointer order, not source array order; an invalid span
is unreachable because Indexer::walk verifies every immutable span; positional
duplicate/salvage provenance controls can be extended with the complete producer.
No defensive code change or broader method/conclusion change is made here.

All 58 scoped source/library/capture/node/resource controls pass, and all-target
model Clippy, evidence, 52 documentation-checker tests, format and diff checks
pass. The final mixed-source model regression passes 1,921 tests across 106 suites
with four ignored. All eight application builtin controls pass, including both
complete preset/template runtime probes. No foundation-stage check remains
active. These
foundations and the accepted design do not constitute a complete conversion
producer, new report writer or Phase 10D acceptance. Full core/repository gates
remain required before commit/phase exit.


## Complete producer implementation under qualification

The explicit `convert_captured_standalone_preset` and
`convert_captured_standalone_template` entry points now return validated native
packages with mandatory standalone report version 2. They consume the actual
separate capture scopes, library, graph and owner traces; project Sampler
evidence and all additional actions remain closed to older report profiles.
The final-node resource projection excludes historical-only maps and samples.

The private coverage ledger gives ordinary rows only exact-leaf credit. Origin
markers distinguish creation/library anchors and grant no descendant authority.
Immutable trace emitters expand compound omissions into actual indexed leaf
rows, using a component-prefix BTree range rather than scanning every member
for every row. Every emitted row uses ordinary report validation and budgets.
Only the typed export-document and census-bound unused-record actions grant
subtree credit. A generic row inside an origin cannot hide a missing leaf.
Metadata dependency rows additionally require the census-owned source-ID/
record-coordinate witness. Successful emission registers coverage and required
stage completion; a missing stage or existing leaf refuses completion.

Six end-to-end controls pass for the actual Patch and GroupTemplate paths:
source scopes and history/final resources, exact encoded bytes, malformed/
ignored/empty values, metadata salvage/failure/default anchors, owner groups/
interfaces/Scripts/Matrix, and exact/one-below limits for all five report quotas.
Private fault controls cover missing stage/leaf, ambient-origin generic rows,
foreign captures, old profile rejection, changed packages/resources, unused
metadata record identity, and metadata dependency source-ID/scope mismatch. All-target model Clippy
passes. Actual builtin corpus qualification, final independent implementation
review, affected broad regression and documentation/evidence gates remain
pending. No current writer, native format or shipping dependency is switched.


The [final implementation review](reviews/phase-10d-standalone-sampler-report-uncommitted-review.txt)
reported five defects, read and reported before repairs: ambient origin subtree
authority, insufficient unused-record binding, duplicate Sampler rows, missing
scalar-tag loss, and uncovered rejected compound module values. Repairs replace
ordinary subtree grants with explicit bounded per-leaf dispositions; unused
proofs are obtained from the immutable library census by native sample ID and
validate actual record IDs. The graph delegates Sampler parameter diagnostics
once, while malformed metadata/module values have explicit loss rows. Added
controls cover the exact ambient-origin forgery, retained/unused metadata leaf
confusion, changed packages/resources, scalar tags, duplicate counts and rejected
module description/position. A focused independent reread and fresh affected
gates are required before accepting these repairs. The earlier complete-gate
attempt was interrupted for these repairs and is not current qualification.

Rejected group metadata/positions, malformed group/member/interface lists and
invalid template interface labels use captured-only loss rows issued while the
actual field interpreter still holds the present source field. Missing positional
fields do not become whole-record rejection. Patch settings use their recorded
NativeDefault failure at the actual invalid field; source defaults remain
non-loss diagnostics. Older profiles skip every new captured-only loss row.
The expanded compound control includes 23 variants for each source kind.


The [focused implementation reread](reviews/phase-10d-standalone-sampler-report-focused-review.txt)
resolves the ambient coverage, unused-record binding, scalar-tag and compound
rejection findings. It identifies a missing positional Sampler parameter anchor
being mistaken for a discarded module, plus duplicate Matrix parameter and
all-invalid tag-element losses. Findings were reported before restricting
Sampler rejection to an actual field under a present parameter object,
delegating Matrix invalid-pool loss to its own interpreter, and letting the
tags element census alone dispose array elements. A new fault control drops
real id/type/position leaves from a positional Sampler with missing parameters;
those omissions must block completion despite its default reference anchor.
The next focused reread covers these three repairs. The Matrix invalid-object
loss exists in HEAD already; its plain-profile action is unchanged. The earlier
unhosted-parameter changes belong to the separately reviewed template work,
not this report profile. Older report fixture controls remain required.


## Scoped qualification after the final repairs

The [anchor/duplicate focused reread](reviews/phase-10d-standalone-sampler-report-anchor-focused-review.txt)
resolves all three remaining findings without a new defect. It verifies the
positional missing-field guard, exclusive Matrix loss emitter, tags element
census and unchanged plain Matrix action against the supplied HEAD source.
Together with the preceding implementation read and focused reread, this
qualifies the declared complete producer/report scope, not Phase 10D.

All 78 integration controls across standalone nodes, the older standalone report,
project Sampler resources and sample library pass. Five direct captured-report
fault controls and the separate metadata dependency ID/scope control pass.
All-target mixed-source model Clippy is clean. The final mixed-source model
regression passes 1,933 tests across 106 suites with four ignored; all nine
application builtin controls pass. The new captured path constructs all actual
68 presets and 12 templates and verifies their native round trips and report
bindings. The existing separate runtime probes still check their original plain
packages and pinned receipts; this is no claim that the captured packages were
fed through those runtime probes.

The complete-repository attempts were interrupted for the reported repairs.
They are not final full-gate results; the complete gate remains due before
commit/phase exit. No current writer, native format or shipping dependency has
changed. No change is staged or committed.
