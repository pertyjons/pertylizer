# ProjectDocument serialization boundary audit

Scope: the last Phase 10A exit criterion, "Serializing ProjectDocument requires
no GUI or engine snapshot." This audit concerns the current authoring type and
its reviewed isolated extensions. It does not make the unfinished root a native
file format, resolve the ownership/value ledger, approve a model break or accept
the whole phase. The final independent read accepts this one criterion after
clean complete gates; the verification record captures that qualification.

## Type and construction boundary

[ProjectDocument](../../../crates/synth_project_v2/src/document.rs) is a transparent
serialized wrapper around ProjectCandidate. Candidate validation canonicalizes
owned data, checks identity/reference structure and verifies asset references;
it returns the candidate without retaining the asset bank. Serialization is
an ordinary Serde operation on that captured value, not a call on an engine,
GUI, live revision owner or compiler.

The root has eighteen fields in Main. The pending Mod Grid root proposal adds
one authored-definition pool. The field families below were read through their
local structs/enums and checked for runtime holders and custom encoding. This
is an author type-closure audit, not a proof inferred from a grep result.

| Root field | Authored closure | Boundary finding |
|---|---|---|
| allocation | AllocationState, namespace/high-water values | Retained identity issuance data; not AllocationAuthority or an open-instance counter. |
| seed | Option<ProjectSeed> | Authored deterministic seed, not a runtime RNG object. |
| metadata | ProjectMetadata, Author | Strings and optional structured author intent. |
| default_glide | GlideTime | Checked scalar seconds. |
| default_tuning | TuningId | Stable reference. |
| tunings | TuningDefinition, ScaleDefinition, KeyboardMapping, TuningProvenance | Authored intervals/mapping/reference/provenance; no prepared frequency table. |
| sampling | SamplingData, SampleAsset/Map/Zone and settings | Source intent and canonical asset hashes; no decoded PCM lease or asset bank. |
| patterns | Pattern, Note, articulation and relative lanes | Authored note values, order and typed references; no sequencer cursor or event queue. |
| note_graphs | NoteGrid, configurations, edges and output | Authoring strings/values/semantic ports and IDs; no parsed program, VM or evaluator cache. |
| automation_clips | AutomationClip, node slots and relative lanes | Portable authoring references/curves; no resolved address cache. |
| placements | Pattern/automation placements and bindings | Explicit stable references and authored time/mix values. |
| transport | Tempo/meter/loop/section authoring data | No active playhead, recording state or transport instance. |
| instruments | InstrumentInstance, owned PatchDefinition, ChannelStrip, performance | Plain graph/configuration and typed control/ownership values; no voice pool or processor instance. |
| tracks | InstrumentTrack / AutomationTrack and automation | Authored bindings/mix/sends; no per-track live meter or channel runtime. |
| master | MasterBus and its graph/order | Authored volume, graph and order, not a processed output buffer. |
| returns | ReturnBus and graph/mix/order/sends | Same authored value/reference boundary. |
| automation | ProjectAutomationLane, targets and points | Authored targets/curves, not prepared control events. |
| editor | EditorMetadata, layouts/groups/node positions, note lanes/row grid | Typed persistent presentation intent; no egui widgets, selection or popup/compile state. |

GraphDefinition reaches all 21 currently declared NodeDefinition variants.
Sixteen native configurations contain their complete declared settings. The
remaining Script/Oscillator/Amplifier/Sampler/ModMatrix variants are likewise
value DTOs; ModMatrix's child Control Scripts retain source, parameter intent and
bindings rather than compiled VMs. ScriptDefinition's compilation and binding
resolution helpers do not make their returned prepared objects into fields.
The pending nullable-color and requested-octave extensions remain values; the
pending ModGridDefinition pool reaches the same NodeDefinition vocabulary and
its own plain scope/assignment/target/tap values.

There are seven custom serialization paths in this closure: six local Serialize
implementations plus ModulationSource::Macro's serde-with function.
AssetId, EntityOrdinal, ProjectNamespace, AllocationHighWater and ProjectSeed
format retained primitive data; KeyboardMapping serializes its owned ID and
128 authored degrees. macro_source::serialize calls MacroSource::id, a pure
match yielding its static semantic name; the consumer retains a velocity macro.
Other root-family encodings derive Serde or use pure conversions, including
MsegDefinition's checked MsegFields struct conversion. The structural review found Arc/Mutex holders in separate
Allocation/Copy/Revision owner types, not in ProjectCandidate's field closure.
Those runtime owners may coexist in the library; they are not ProjectDocument.
A normal dependency graph alone would not establish this distinction.

## Executable normal-consumer witness

The standalone [consumer manifest](../../../crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml)
has its own workspace/lock and normal Project/Core/Serde dependencies. Project's
dev-only Sound Core and V1 oracles are not available to this consumer. The
boundary test checks positive package/version output, forbidden packages,
Project's all-feature normal/build closure and the consumer's all-kind closure
for all targets. Graph resolution permits Cargo downloads so a cold CI cache
does not have to contain other platforms in advance. It also requires the
resolved package/version pairs to match
the main workspace rather than silently testing newer library releases.

The consumer uses public authoring constructors and canonical bytes only. It
includes all 21 NodeDefinition variants, sixteen uncompileable child Control
Scripts plus an uncompileable ordinary and Note Script, explicit tuning, and
one referenced PCM asset/map/zone. The graph variants are in master.effects;
instruments, returns, automation clips/root lanes, track automation, tempo/meter
changes, sections and editor layouts/groups/note lanes remain empty in this
witness. Script parameter states and bindings are empty; ModMatrix source is a
velocity macro and destinations are null. Those unpopulated paths rely on the
independently reviewed type closure, not a constructive value test. The PCM
bank is dropped before repeated byte
serialization. Reconstructing a candidate with an empty bank fails; rebuilding
the bank independently permits validation and an identical round trip. Thus
this is not a decorative unreferenced asset or an empty-root witness.

Negative controls reject an unknown runtime_snapshot root field while retaining
user prose containing the same words. No string blacklist is used to remove
authored content. The two original serialization tests create no engine, GUI, VM, device, live
revision owner or runtime snapshot. A separate automation-only test module now
exercises the Application revision owner; it does not participate in either
serialization witness. Its test binary has only the resolved normal model
closure plus its own Serde use.

This witness is constructive, not an exhaustive set of every authoring value.
The derive/custom-serializer type audit supplies the remaining field/branch
argument. New NodeDefinition variants fail its exhaustive vocabulary match
until they acquire a witness. Future root/serializer changes still need review;
this audit cannot approve unimplemented module kinds or prove native-file
loading, bundle fidelity, routing/rendering or other Phase 10A exits.

CI explicitly lints the standalone consumer and checks its targets at the
workspace MSRV. Its local target directory is ignored by git and excluded from crate_boundary
source scans; the boundary witness uses a separate
child target under the caller's target directory. CI explicitly puts standalone
Clippy/MSRV build output under the repository's root target, outside crates/.
The boundary scanner skips directories named target at any depth; no authored
module directory has that name in the audited tree. Other repository source
scans are unchanged.
