# Sample mapping and authored tuning boundary audit

Scope: the two Phase 10A exits for one-to-many sample zones and authored
project/default/per-instance tuning references. The sampler criterion is not proven and remains open. The independent read
supports the tuning criterion; the complete repository gate now passes. No schema,
API or shipping dependency changes are proposed by this test-only audit.

## Shared captured root

Four new tests in the standalone normal-dependency consumer use two real
sampler-bearing InstrumentInstances with distinct owned patches/channels and
persisted GraphLayouts. Both sampler nodes reference one stable SampleMapId.
The source starts with one real referenced PCM asset and one zone. The fixture
also holds two authored TuningDefinitions with distinct IDs and identical display
names: one project default at A4=440 Hz and a non-octave two-degree scale at
A4=432 Hz, with its own keyboard mapping and retained source-text provenance.
One instance selects ProjectDefault; the other selects the explicit second ID.

The root uses the existing public types and normal Project/Core dependencies.
It does not create an engine, GUI widget, device or frequency-table serializer.
The source-text provenance is deliberately opaque text, not a qualified Scala/KBM
import. Actual scale/mapping fields are the authored authority.

## Sample model evidence and boundary

A zone carries its own ID, SampleId, key/velocity ranges, root/fine tuning,
region/loop and gain. SampleMap holds an ordered Vec of these zones with an
explicit FirstMatch policy; SamplerDefinition holds its SampleMapId. The same
schema represents one and two zones. One can reference different canonical
sample assets without moving sample ownership into a node or voice.

The witness adds a distinct SampleAsset with different real canonical PCM bytes
and a fresh zone ID. One case splits keys at 63/64 with full velocity ranges;
the other splits velocities at 0.5 with overlapping inclusive boundaries.
Each case checks all 128 keys at four velocity values (0, 0.5, the next binary32
value above 0.5, and 1): 512 selections per case. The midpoint overlap selects the
first zone. A separate reversed-order round trip selects the other zone at the
tie while retaining its ID, proving order is authored policy rather than identity.

Both additions publish through DocumentRevisionOwner with the new asset bank.
The entire InstrumentInstance vectors (including performance, patches, sampler
references and channels) and EditorMetadata remain identical. The map ID and
original zone ID remain stable; the original SampleAsset is unchanged. Root
reload is byte-identical with the admitted canonical bank. These check instrument/performance-authoring, project and persisted editor
metadata only. They do not exercise or prove runtime voice or GUI-model
compatibility.

Sound Core's existing sample::SampleMap holds Vec<SampleZone>, but its other
voice-level structures remain one-zone-shaped. PreparedNode::Sampler embeds one
sample slot, key/velocity ranges, root/frequency, region, loop and gain.
NodeState::Sampler has no selected-zone field. The on-edge expansion checks the
single zone and writes a bare ONE trigger; root-frequency binding addresses
that one zone. The kernel receives frequency rather than the key needed for
selection. Multi-zone playback therefore needs a new prepared representation,
per-voice selection and trigger/expansion/root-frequency contracts. Whether that
is a compatible extension rather than a replacement is unproven. A concrete
voice/GUI implementation or design proof is still needed for the full criterion.

Current preparation refuses two zones as MapBeyondOneZone; the named refusal
test passes. Project's select_zone is explicitly an authoring/conformance helper,
not the admitted audio selector. Its FirstMatch order does not qualify a future
Core selection policy; ADR-0026 leaves that policy undecided. No first-zone
fallback or multi-zone playback is claimed.

There is no active canonical V2 GUI consumer in the application; existing GUI
code does not consume these Project types. The witness checks persisted
EditorMetadata and the stable sampler-node/map boundary, not an implemented
multi-zone editor. A widget/engine consumer must still be implemented against
this model. The independent reader must decide whether this is the full named
Phase 10A data-model criterion; if voice/GUI implementation is required to prove
it, leave the criterion open. Do not substitute only project serde for that claim.

## Authored tuning evidence and boundary

TuningDefinition owns ID/name, authored scale, keyboard mapping, reference key,
reference frequency and optional provenance. ProjectCandidate names a default
TuningId. PerformanceSettings stores an explicit ProjectDefault or Definition
selector; no prepared table is a field of any of these types. The reference
walk validates default and explicit instance targets by kind/ID.

The test crosses both default IDs with reversed tuning and instrument pools.
Inherited selection follows the default ID, explicit selection remains on its
chosen ID, and the inherited selector stays ProjectDefault after reload. The
same display names cannot identify them: the initial resolved references have
different IDs and reference pitches. The test's small selection adapter uses
public IDs; it is not a new native compiler or runtime dispatch implementation.

Derived tables for both definitions are captured, discarded before root reload,
and independently rebuilt from the restored authored definitions. All 128
frequency bits agree per ID on this build. This is a reconstruction demonstration,
not independent evidence: the pure derivation follows from equal authored inputs.
It does not prove table exclusion or numerical/cross-platform precision. The
actual exclusion controls are the type closure, unknown-field refusals and
byte-identical authored reload. Root bytes, full tuning definitions and selector intent
round-trip identically. Four prepared/cache field names are specifically rejected
as unknown fields, using a 128-entry table as payload. The serialized definition
has exactly its seven authored fields. Missing default/instance tuning IDs inside
allocation high water fail with precise missing-identity diagnostics.

This proves preservation and authority boundaries, not Scala parsing, a Sound
Core preparation adapter, a playable instrument, or Phase 10B operation admission.
The tests use the privileged revision primitive only for the sampler publication;
it is not a shipping frontend capability. Other Phase 10A gaps, observation
modelling, and pending model approvals remain separate.


## Core singleton runtime migration under qualification

Manual Core IR preparation now derives a plan-owned boxed map/zone bank. Each
sampler node gets its own scoped root frequencies while PCM remains content-
shared; a voice owns only a fixed map/zone cursor and legacy player scalars.
Prepared map/sample addresses carry process-local plan ownership and are never
canonical sample/map/zone identities. The hot resolver validates that ownership
before reads. Project sample/map/zone and tuning definitions remain authored
truth; these new derived structures have no serialization implementation.

The Core migration's current tests cover representation, ownership, memory and
legacy playback laws. Saved ProjectDocument-to-Core preparation and the GUI
criterion remain open. No additional tuning or sampler exit follows from this
runtime change; final independent review and complete verification are pending.


The bounded Core singleton migration is now qualified in
[its verification record](../reviews/phase-10a-sampler-map-quality-results.json).
Its ten new tests and retained legacy sampler oracles cover the derived ownership,
layout and playback scope above. Full Main verification, focused independent
production/evidence reads and exact isolated composition checks pass. Prepared
sample addresses are owner-qualified; the renderer supplies both maps and PCM
from its same plan. These are derived manual-Core-IR resources, with no canonical
serialization. Project-to-Core adapter, admitted multizone policy/context and
GUI-model acceptance remain separate open requirements; no new phase exit follows.
