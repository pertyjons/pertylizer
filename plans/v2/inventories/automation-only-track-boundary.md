# Automation-only track boundary audit

Scope: the Phase 10A exit criterion, "An automation-only track requires no dummy
instrument, channel strip, or meter." Independent semantic
review and the clean complete repository gate qualify this criterion. Other
Phase 10A requirements and pending model approvals remain separate.

## Model and validation closure

[AutomationTrack](../../../crates/synth_project_v2/src/document.rs) is a distinct
Track variant with exactly five fields: id, metadata, enabled, required nullable
target, and owned automation lanes. It has no InstrumentId binding, ChannelStrip,
performance mix, sends or meter. TrackMetadata contains authored name, description
and color. Each TrackAutomationLane contains its own stable ID, explicit target
and authored points. Their types contain no audio processor, device or telemetry.

The document census declares the track and owns its lanes directly. An explicit
target is a reference, not ownership or a request to create an object. Bus and
channel targets must already exist; validation rejects dangling references.
ThisTarget track lanes are permitted on AutomationTrack. Point ordering is
validated for both track variants. Automation placements accept this track kind;
pattern placements require InstrumentTrack. This is a structural authoring law,
not permission to turn control tracks into note-event sources.

The required project-wide MasterBus is an existing BusId with an empty graph in
the witness. It is not an instance-owned ChannelStrip or an automation-track audio
proxy. Its existence does not require an InstrumentInstance, channel or meter.
The normal-consumer dependency checks exclude both engines and GUI/device stacks.
An Application revision owner used by one test is deliberately a runtime authoring
owner, not an audio-engine snapshot; it does not become serialized track data.

## Constructive witness

Three tests in the standalone normal-dependency consumer construct one automation
track, two track lanes with real points, a three-lane automation clip and one
placement. There are no instrument tracks, instruments, patterns, Note Grids,
returns or master effect nodes. Metadata deliberately contains the words
instrument/channel/meter/mix/sends; assertions check object fields, not substrings.

| Case | Observable assertion |
|---|---|
| Enabled/disabled crossed with bound/unbound target | All four roots validate without audio objects and round-trip to identical bytes. |
| Track ownership | Public identity closure is exactly one Track and two AutomationLane entities; no audio object is owned. |
| Real control data | Two nonempty track curves and three nonempty clip curves retain their points, timing and curve declarations. |
| Bound clip ThisTarget | Semantic resolution names the explicit master BusId and volume key. |
| Explicit null clip ThisTarget | Resolution reports NoTrackTarget even while an absolute master-bus track lane remains authored. |
| Clip source-channel and track-mix paths | Both report NotInstrumentTrack rather than inventing a channel or performance mix. |
| Seven forbidden track fields | instrument/channel/mix/sends/meter/mute/solo are independently rejected as unknown fields. |
| Missing target field | Rejected; explicit null remains valid. |
| Missing bus or channel target | Specifically rejected at target.bus/target.channel with the expected missing identity, inside allocation high water. |
| Four target/enable publications | DocumentRevisionOwner prepares/commits each change; track/lane/placement IDs, allocation state, clip data and placement data remain unchanged. |

The boundary test requires all three exact test names to have executed alongside
the two existing serialization witnesses. A successful empty or filtered test
binary cannot qualify this criterion.

## Limits and acceptance rule

resolve_clip_target returns semantic authoring targets; its own contract reserves
parameter availability and renderability for the compiler. These tests do not
claim engine control dispatch, enabled-state execution, parameter-domain
conversion, MIDI behavior, sample timing, native-file delivery or Application
facade admission. Their publication uses the existing privileged authoring
primitive; typed operation admission remains Phase 10B work.

Track-owned ThisTarget lanes have no semantic resolver yet; they are retained
and validated in this witness, not resolved or dispatched. The explicit null
NoTrackTarget assertions apply only to clip lanes. The positive target is only
the master bus, not every TargetOwner kind or self-reference. Additional relative
clip paths take the same non-instrument branch in the inspected code but are
not separately exercised here.

The four observation replacements now have reference-free native authored
settings under ADR-0027. Rechecking this criterion finds no new track owner,
instance/channel requirement or runtime dependency: the Track::Automation
shape and its target/lane checks are unchanged. The standalone normal-dependency
consumer runs the existing automation-only publication, reload and rejection controls with
all twenty-five node variants available, including the four new settings. This
recheck does not qualify an observation runtime or V1 source conversion.

The type closure and concrete lifecycle establish whether the track itself needs
dummy audio objects. An actual requirement for such objects, a fabricated target,
an accepted extra runtime field or an unproven type dependency blocks acceptance.
The independent reader must assess the exact named criterion at its required
Phase 10A scope; if the missing runtime work makes that criterion unproven, leave
it open instead of narrowing its meaning. No approval of an unrelated model break
or acceptance of the whole phase follows.
