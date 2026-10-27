# Phase 10A captured instrument headers and atomic shell creation

Status: bounded implementation verified under the documented branch-only review
waiver; full 10A Work and P07 bind. No phase exit.

## Falsifier and missing creation boundary

The [graph-set service](phase-10a-library-graph-set.md) fills existing canonical
slots but cannot yet create imported instruments without publishing empty shells
first. Allocate the actual instance, owned patch/channel and both graph identities
privately from the real original snapshot, then feed those captured empty graph
slots into the same library/module/order/topology preparation and one publication.
A published empty shell surviving later failure, identity reuse/collision,
foreign/stale acceptance, a field silently defaulted/normalized/omitted, or a
reference inferred from name, position or numeric equality falsifies this step.
Consequential contradictions block acceptance; optional implementation detail
does not. No synthetic intermediate DocumentRevisionOwner is permitted.

## Captured source and complete header field ledger

Parse a bounded raw InstrumentState array, not a whole project envelope. Enforce
byte/count limits before additional owned entries, exact closed instrument and
Patch object shapes, duplicate/unknown keys and strict required fields. Retain
every exact original entry and all field/default/interpretation dispositions.
The legacy synth_core::InstrumentId includes zero; zero is not unassigned here.
Sort typed legacy IDs for fresh allocation and reject duplicate declarations.
Large u64 IDs never pass through float, order or display names.

Capture every current header field: id/name/channel/volume/pan/muted/solo,
key_range/transpose/oversampling/category/description/color, allocation/stealing,
unison detune/spread, max voices, velocity amplitude/filter sensitivities and
sidechain_source_id. Preserve each authored raw token and missing versus explicit
null. Reuse canonical checked units and the existing metadata/settings adapters;
keep those reports, rather than reconstructing values from a future GUI/engine.

Apply documented V1 interpretation rules explicitly with reports: channel zero
is omni and larger u8 values clamp to16; MIDI range endpoints saturate via the
legacy note domain then sort; VoiceCount saturates to1..128; NormalizedValue and
BipolarValue own their documented saturation. Reject nonfinite/unrepresentable
raw numbers before those legacy constructors. Oversampling2/4 map toTwo/Four and
all other u8 values map toOne; category codes0..7 map by explicit meaning and
unknown codes map toUncategorized. Retain the source values in the report; do
not silently canonicalize them. Allocation/stealing default toPolyphonic/Oldest;
max voices8, detune10, sensitivity1/0 and other defaults must match actual V1
serde/installation evidence. Volume must fit the current canonical unit fader;
values V1 can hold outside that native domain refuse as unqualified input rather
than silently saturating or repurposing a separate trim.

Map performance and channel mix to their native fields. Neutral instance trim,
patch output trim, project-default tuning and absent glide override are named
new-model defaults, not copied global controls. Reuse SavedPatchMetadata for the
seven patch metadata fields and SavedEmbeddedPatchSettings for preview offset,
explicit effect order and accepted project-path setting removals. Report solo's
accepted ADR-0013 session omission without changing authored mute.

The complete Patch source retains modules/connections/groups/settings and
metadata. Split module sources into voice/effect declarations using the shared
V1 classification, reject unsupported scope instead of filtering it away, and
pass the captured arrays through existing value/topology/order admission. Empty
groups are valid; nonempty group conversion remains explicitly unqualified while
the editor scope/nullable color contract is pending. A non-null sidechain source
also refuses ordinary import: actual V1 uses post-effects/pre-fader signal from
the previous callback, and source-channel identity alone cannot qualify timing.
Retain the raw source and name those boundaries; do not invent a delay field or
silently publish a native current-block tap. Full qualification still binds.

## One private root, one real destination

Add private helpers accepting a centrally built candidate while retaining the
real original ProjectSnapshot. Existing public single-graph/graph-set planning
continues to use its original snapshot and error order. No public API accepts an
arbitrary allocation floor or unqualified candidate. The new operation alone
allocates five fresh owned identities per source instrument, assembles native
headers/empty graphs into its private candidate, then calls the shared library
and graph-set machinery. Library allocation follows shell allocation, then all
module nodes, graph edges and fresh layouts. The graph-set preparation uses the
private candidate, never a published or manufactured shell owner. Full canonical
validation and the existing final owner/revision commit remain mandatory.

An explicit focus choice keeps destination focus, clears it or resolves one
captured legacy source ID to the newly allocated instance. ID0 resolves normally;
a missing requested source refuses. Preserve unrelated destination content.
Native graph inputs/scaffolds and actual constructor/descriptor/effective
snapshots retain their existing explicit host boundary. Channel effect order
comes from the retained embedded settings, including duplicate/default/unlisted
reports; voice cables come from the same retained Patch. A caller cannot replace
those orders/cables with another source while claiming captured import.

## Required evidence and limits

Use actual V1 InstrumentState serde/defaults, category mapping, core saturation
and project installation/save controls. Test ID0, sparse/large/duplicate IDs,
equal names, all u8 channel/category/oversampling/voice interpretations and
ordered/reversed key ranges; optional field presence/null, exact/one-over
byte/count caps, unknown/duplicate/invalid fields, source-order independence,
solo omission and all scalar/performance/mix/metadata/settings values.

Starting from a root with no instruments, prepare at least two imported shells
and their sampler/native graphs against one sealed library. Before commit the
original root/assets/floor must be unchanged; one successful commit publishes
fresh owned identities, scopes, values, focus and references together. Strict
reload and central independent instrument copy preserve facts. Actual common
Core rendering must consume an imported owned patch created by this operation,
not a prepublished test shell. Existing graph-set and single-graph paths remain
regressions. Late graph/value/layout failure, dangling focus, unsupported sidechain
or groups, invalid later instrument, foreign/stale owner and shell/library/node/
edge/layout exhaustion must leave no intermediate shell or consumed live floor.

This appends captured instruments to one canonical root. Full project/song/
track/global/return-shell mapping and field joins, pending contracts, full
native/sidechain/stereo/performance/P07 and remaining sampler service obligations
remain open. It is not a full project converter or phase exit. Add no dependency,
serialized field/version, unsafe code or shipping edge. Original six proposal
artifacts and existing editor predicate supplement remain unchanged.

Consult the legacy saturation/removal/timing asymmetries and private candidate
boundary before implementation. Then obtain final uncommitted review, complete
repository/evidence/configuration/MSRV gate, full-tree pending-proposal proof and
regressions, final fast documentation gate and fresh semantic evidence review.
The documented fresh same-family branch-only waiver applies when qualifying
readers remain unavailable; it cannot qualify merge or release.


## Additional isolated no-default test configuration

A package-only all-targets check without default features exposed an existing
sampler-map witness calling the simulated-ingress-only non_voice_state_nodes
helper. Workspace feature unification had masked it. Use the existing ungated
authored_steps accessor and still select each exact authored NodeId; its backing
collection contains the same global/instrument-instance slots. The different
prepared roots and map identities remain the falsifier. This is a test-only
repair, with no production API or feature change.

That isolated check then exposed ten dead-code warnings in preexisting transport
matrix helpers. Compile live-reference renderers, live-event helpers and Start
matrix helpers under the same simulated-ingress feature as their only test.
Other transport tests remain enabled; their shared Session constructor returns
an inert unit reference when the live-ingress matrix is unavailable. Default
and mixed-transfer matrix behavior is unchanged, and no allowance hides warnings.
Run the isolated package all-targets no-default check and the specific sampler
map test without default features in addition to all 32 complete-gate commands.
A fresh focused read must confirm both test configurations and the unchanged
root/map falsifier before accepting the final complete/proposal rerun.


## Recorded result

The [quality record](reviews/phase-10a-instrument-shells-quality-results.json)
records all 32 complete repository/evidence/configuration/MSRV commands, two
additional isolated Core no-default configuration controls and ten
private proposal checks with zero exits and no warnings. Eight new application
tests bring that suite to 96; the new connected audio witness brings the bridge
suite to 22. The final 142 Rust and 74 other gate inputs are hashed. Package-cache
failures and deliberately terminated preliminary attempts are excluded. The
separate package check exposed two preexisting test-configuration gaps described
above; both were repaired and freshly reviewed. All final checks rerun after
those repairs; no earlier partial result qualifies the final code. Final documentation changes receive the fast
gate and a fresh semantic evidence read.

Starting from a root with no instruments, one private preparation creates two
owned instruments, their four graphs, sealed library and focus from captured
headers, metadata, settings, native values, cables and effect order. The real
original snapshot remains shell-free until one publication. ID0, sparse u64 IDs,
equal names, source-order independence, strict reload, independent canonical
copy, late failure and foreign/stale owner checks pass. Measured complete identity
demand is tested at every smaller remaining budget and at exact capacity; no
failed shell/library/node/edge/layout stage consumes the original floor.

Actual V1 serde/core/category controls cover all u8 header interpretations.
Every u8 oversampling code additionally crosses actual project installation,
engine processing and save before comparison with the import. Default and
authored scalar/performance fields and absent versus null dispositions are
checked against actual V1. Complete source entries and field/removal/default
ledgers remain available after preparation/publication.

The common Core audio witness imports a new owned sampler/envelope/amplifier
patch from a root with no instruments and observes the captured half-amplitude
PCM as exact half-amplitude audio. An explicit separate native track-binding
edit selects the newly imported identity after its publication; this witness
does not qualify legacy track conversion. The test layout scaffold is rebound
through its serialized vocabulary so the same witness compiles in both isolated
pending editor compositions. Original proposal and supplement bytes are unchanged.

Design consultation, final uncommitted review and focused configuration reread
found no blocking defect under
the fresh-context same-family branch-only waiver. That waiver cannot qualify a
merge or release. Full project/song/track/global/return creation and field/reference
joins, previous-callback sidechain, nonempty editor groups, unsupported native
scope/fader values, full native effect/stereo/performance/source-rate/P07 and the
remaining sampler service obligations remain open. Six serialized approvals stay
pending; the master still has five checked and three open criteria. Changes stay
uncommitted; no shipping path or phase exit is enabled.
