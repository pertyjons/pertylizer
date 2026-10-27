# Phase 10A: sample-map editor projection

Status: qualified native GUI model/component under explicit review waivers. No shipping GUI dependency, canonical format change or
sampler runtime admission is proposed. The complete sampler exit stays open.

## Baseline and scope

The actual legacy GUI still issues `SamplerParam::SampleSelect`; it is not a
native ProjectDocument consumer. The canonical V2 source already uses a sampler
map ID and ordered, independently identified zones. The Core singleton player
now uses generic prepared maps, but multizone timeline selection/order/seek and
admission remain unqualified. Neither is fixed by an editor projection.

Implement the native editor model as a non-serializable Application-side
projection over a captured `ProjectSnapshot` and `SampleMapId`. It borrows the
canonical map, zones, settings and samples; it is not another editable document.
The node inspector can follow its existing `SamplerDefinition.map` into the same
map view. Graph/node layout remains in EditorMetadata. A map-level view works
for every canonical user of that pooled map, without a second node registry or
a dependency on the separately pending Mod Grid root proposal.

A single map-editor session has transient selected-zone identity. Its context
includes the open instance, project namespace and map ID. Reordering zones keeps
the selected ID; removing that zone or changing context clears it. No vector row,
name or equal ordinal in another project becomes a replacement selection.
Read-only view construction refreshes this state against the captured root.

## Selection and edit requests

Selection requests are opaque tokens produced by a view. They carry that view's
expected revision and context plus an optional zone ID; applying one checks the
captured revision/context before changing transient state. A stale request must
not modify a newer session. Raw zone IDs may be chosen only through a specific
view, which validates membership in that map. No unqualified ordinal token is
an implicit reference to the currently open document.

Edit intents are new, non-serializable request types with private fields and
read-only accessors. They carry expected revision and map identity. Operations
are append a zone from existing sample/settings, explicitly set an identified
zone's sample and settings, remove a zone, and move an identified zone before
another identified zone or to the end. SetZone also handles a settings-only edit
by retaining the current sample; no implicit crop clamp accompanies rebinding. Append allocates no ID; the future privileged Application operation
must allocate it. Zone/sample membership, same-map order targets and playback
region bounds against the captured canonical PCM are checked when producing an
intent. Reject moving a zone before itself. Whole-candidate validation, fresh-ID
custody, revision admission, reference checks and publication remain Application
authority; no projection API receives a mutable candidate or commit capability.

Selected waveform content uses the selected zone's SampleId and current canonical
PCM asset lease. It must change when a sample/PCM binding changes under the same
zone ID. Region/loop/gain display comes from current SampleZoneSettings, not cached
prepared DSP tables. A lease may outlive the capture but never becomes canonical
project data. Rendering caches and selection are neither serialized nor copied
into EditorMetadata. The projection does not prepare Core resources or touch an
audio callback.

## Non-circular GUI witness

After implementing the model, add an independent non-shipping egui consumer using
Project as a normal dependency. The existing serialization consumer must retain
its no-GUI dependency closure. The egui witness must execute an actual widget
function against one zone, emit an append intent from a UI interaction, use a
privileged test host to publish a second zone, and execute that same widget and
projection types on the resulting map. It must also exercise stable selection
through reorder/removal and stale/foreign-lifetime selection refusal.

The privileged test host is not a shipping 10B operation facade. The new widget
is the first native map consumer; this does not claim that legacy SampleSelect
has been migrated or that production native editing is enabled. Qualification
is limited to the native GUI model/component boundary. Review must assess whether
this is an adequate component witness; it cannot by itself accept the complete
voice/project/GUI sampler criterion. Runtime contracts still block that exit.

## Falsifiers, review and gates

The design fails if a second zone requires another row/model type, editing clones
an authoritative map into GUI-owned mutable data, selection follows vector order
or a foreign lifetime's equal ID, removing a zone silently chooses another one,
a stale request changes state, waveform content stays tied to an obsolete binding,
or any intent publishes without whole-candidate/revision/allocation admission.
A static mock that never runs a real widget is insufficient for the GUI witness.

An independent consultation must resolve the GUI-baseline/component scope and
snapshot/request ownership asymmetry before implementation. A reader must not
author the constraints or delegate the review. A false behavioral claim, hidden
mutable authority, unfilled identity/asset contract or unsupported exit conclusion
blocks acceptance. Optional implementation detail does not.

First qualify the pure projection through normal public dependency tests and
source review; then the real widget/host integration. This does not redefine the
full Phase 10A objective. The complete repository gate is required for the final
feature/dependency increment; Core evidence gates apply if the simulator closure
changes. New fixture commands must enter quality CI and MSRV checks. No unsafe,
shipping dependency or change to any pending contract proposal is authorized.


## Current implementation state

The pure model and actual widget are implemented as described in the
[component boundary](inventories/sample-map-editor-boundary.md). Design and pure
source reviews have no blocking defect under the explicitly named same-family
waivers. Nineteen normal serialization-consumer tests (five new), three actual
widget tests and locked GUI MSRV checks pass. Final widget/CI/harness review has no consequential defect under its explicit
waiver; the complete Main gate and four focused compositions pass with exact
source restoration. The verification record is
[the editor component result](reviews/phase-10a-sample-editor-quality-results.json). Main's accepted schema is unchanged;
no pending contract break is applied and no whole sampler exit is accepted.
