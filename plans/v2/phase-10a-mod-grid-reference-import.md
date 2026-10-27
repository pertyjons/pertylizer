# Phase 10A Mod Grid reference families

Status: bounded consultation found no consequential defects under the standing
fresh same-family branch-only waiver. The refined source adapter and containment
checks are implemented. Four source controls pass in default and headless builds,
all 329 document controls and eleven local Mod Grid controls pass. The bounded
earlier code read found no consequential defects under the same waiver. All 45
actual repository commands pass against 238 pinned Rust hashes. A fresh Claude
independent code/audit review subsequently found no consequential defects.
Whole Phase 10A remains open. All eight approved format scopes stay integrated.

## Containment and retained history

Admit Control Script and ModMatrix definitions as Mod Grid module data using the
existing serialized shapes. Keep Audio Script domains refused at this control
boundary. Preserve the public error enums and DTO constructors; this is additive
admission, not a changed meaning for previously accepted input. No feature,
manifest, dependency, unsafe or shipping edge changes are proposed.

Share Script binding validation through a crate-private borrowed node-definition
view. Ordinary graphs keep their current wrapper; Mod Grids supply only their
hosted module definitions, never Macro/Target/Transport/MIDI/tap nodes. Validate
all retained bindings, including unused rows and nested Matrix Control Scripts.
Signal and native-parameter bindings require a containing root module; Script
parameter bindings resolve the exact root or real nested child and retained local
ID. Existing public validate_targets may find a Mod Grid by its exact GraphId;
do not pretend it is an ordinary DSP graph or introduce a new DspGraphRole.

Register hosted modules under a separate crate-private Mod Grid module role.
Matrix traversal selects this local role instead of the ordinary DSP-node role.
Matrix endpoint ownership still requires the same containing GraphId;
cheap nodes and nested children cannot impersonate ordinary module endpoints.
Validate Matrix parameter selectors against the exact containing module definition
and its retained Script history. Existing external automation/target routes keep
their current ordinary-graph admission law; do not silently expose grid internals
as externally addressable nodes merely by registering their local role.

Extend the private Script visitor used for revision floor restoration/collection
to include every Mod Grid root Script and nested Matrix Script. Keep Note YAMS on
its separate stateless occurrence law. The existing single owner.prepare still
restores retained parameter history before full validation. Copy uses the existing
shared NodeDefinition remapper and must prove fresh state/child IDs and remapped
binding/slot endpoints. Do not simply remove the old blanket refusal while leaving
binding, role, parameter-history or copy traversals incomplete.

## Actual saved-source adapters

The existing private pre-library reservation allocates a ScriptStateId for each
saved Mod Grid Script node. Source graph/node numbers never supply native IDs.
A fresh V1 ScriptModule in this builder has no installed program or declared
knobs; the source config contains no program text. Check actual constructor and
effective snapshots are empty and produce an explicit empty-source Control
Script with empty bindings. Preserve each saved numeric value in the existing
Script-v2 parameter state as an inactive reservation/value: allocate owner-local
IDs deterministically from sorted exact source keys, validate ParameterKey and
finite ScriptKnobValue, and retain the key/raw/local-ID mapping in the plain
ignored-in-V1 receipt. These entries are retained authored data, not active source
declarations; no program is installed or synthesized. Missing parameters produce
empty history/values. This uses the already approved meaning of inactive retained
Script values and changes no serialized shape. A later authored program edit may
reuse those reservations under the existing history law; that is not a claim
about V1's current empty effective snapshot. Authored seed remains independently
stored as before. No host callback supplies a native definition or staging owner.

For Matrix, reuse the existing complete sixty-five-role snapshot/slot machinery
through a private direct-numeric entry. Lookup exact descriptor type IDs and call
the actual parameter.with_f32 on the checked direct V1 f32 value, including enum
index coercions and bipolar/boolean effective behavior. Existing Patch string
addresses, alias handling, buffered decoder and validation remain unchanged.
Raw/default receipts retain those interpretations. Effective snapshots must agree
with the entire projected configuration before extraction.

Build source endpoint bindings from the actual V1 per-type, one-based instance
assignment: factory-hosted module nodes are inserted in source BTreeMap node
order, each type has its own checked counter, and opaque source node keys are not
instances. Resolve those captured source addresses to the pre-reserved native
nodes and actual descriptors. Missing/ambiguous/unqualified endpoint roles refuse
rather than guessing or silently deleting a slot. The currently accepted import
still refuses unsupported families, so they cannot acquire an unqualified mapping
by appearing before a represented module. Stored-only effects remain separate
required work, not falsely hosted modules in this derivation.

V1 ModMatrix.process is a no-op and Voice applies its routing separately; Mod
Grid invokes its ModuleGraph directly. Verify that asymmetry before claiming
runtime fidelity. These adapters qualify data/reference/default conversion only.
The development-renderer Mod Grid refusal remains until actual execution is
implemented and qualified. The asymmetry and expanded containment require this
bounded consultation before implementation.

## Falsifiers and stopping rule

Native controls must cover root and nested Script history across prepare/restore,
state/child identity uniqueness, copy/remap, strict reload, valid local bindings,
cross-grid/cheap/missing endpoints, Native-on-Script, unreserved Script IDs and
unsupported Audio domains. Reject invalid unused bindings too. Existing ordinary
Script/Matrix and external target controls must continue to pass.

Actual V1 factory/set/get import controls must cover empty Script and retained
inactive numeric values, their exact local IDs and values after reload/copy; all Matrix roles/defaults and direct numeric choices;
source type-instance mapping with reused local keys and multiple same-type
modules; complete effective mismatch; strict reload/copy; fresh revision-zero
opening, data-only receipts and failed admission before registry mint. Failure
must preserve owner revision/allocation/document and allow retry. Add each new
application test support file to the exact named dev-consumer declaration and
restrict its include to native_project_parameters.rs.

A false behavior/custody/runtime claim, lost raw/default/reference/history value,
reference to the wrong source instance or graph, weakened dependency fence,
failed gate or consequential review defect blocks acceptance. Optional detail
does not. Stored-only intent, assignment multiplicity/order, seed and tap/runtime,
whole ownership/value/default/conversion evidence, assigned S007/P07 and final
phase acceptance remain required. No master checkbox closes by this adapter alone.

## Focused method refinement

The initial consultation accepted the containment/import frame. During author
self-audit, refine ignored Script value custody from receipt-only evidence to
persisted inactive Script-v2 parameter state, using its existing approved history
and value law. Preserve the empty source and actual empty V1 constructor/effective
checks; no active declaration or executing program is invented. The focused reread found no consequential defects before the refinement was
built. Native inactive names/values and local IDs now survive reload/copy.
The internal Mod Grid module role also preserves the exact existing external
NodeRole rejection, rather than relying on a later missing-parameter diagnostic.

## Implemented evidence boundary

The four native controls cover root/nested binding closure, retained history
through deletion/restore, strict reload and shared independent copy, invalid
unused references, same-role cross-grid references, cheap/child/nonexistent
endpoints, Native-on-Script/unreserved IDs in Matrix source and destination, and
child/state aliasing. Existing exact external NodeRole controls pass unchanged.

Four source controls decode the saved graph with actual V1 serde and use the
real ModuleGraph.add_module/set/get sequence for instance numbers and effective
snapshots. They cover repeated source-local keys in separate grids, two LFO
instances, all sixty-five Matrix roles and direct numeric coercions (including a
halfway f32 boolean witness), inactive Script values/IDs after reload/copy, fresh
revision-zero opening, plain receipts and failure before registry mint. Missing
bindings, invalid names, unknown Matrix keys and partial/wrong effective contexts
refuse while preserving the owner and permitting retry. Existing public Patch
Matrix behavior is unchanged. All four source controls also pass with serde_json/float_roundtrip enabled.
No actual Mod Grid execution is qualified here.

## Verification receipt

The [quality record](reviews/phase-10a-mod-grid-reference-import-quality-results.json)
retains the exact fifteen-path Rust delta, consultation/refinement/code reviews,
actual complete gate and focused controls, current-reference audit updates,
baseline preservation and remaining full-goal obligations. It accepts this
bounded reference/value import and containment work only; it closes no master
criterion or runtime/fidelity obligation.

The source-instance control uses actual V1 serde and ModuleGraph numbering, but
shares the converter's numeric-key iteration. It is not an independent ordering
oracle. Native containment and source mapping checks retain their stated scope.
The completed independent read covers this extension; earlier waiver receipts
remain historical and no whole-phase/main/release acceptance is claimed.
