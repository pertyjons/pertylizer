# Reusable pattern and automation-clip boundary

Status: qualified full reusable-source authoring/storage and semantic-lookup exit.

## Criterion and falsifiers

A reusable pattern or automation clip contains no accidental concrete track or
instrument dependency. Concrete track, source instrument and DSP node bindings
belong to placement/track context. A pattern may intentionally reference a pooled
Document-owned Note Grid; that graph's nodes and edges are local typed musical
processors, not a source instrument's DSP graph.

The criterion fails if sharing a source between two different instruments alters
its notes, relative lanes or slot declarations; changing a track binding silently
retargets a stored concrete node by display name or vector position; explicit
unassigned slots are guessed; deleting all placements/tracks/instruments prevents
the retained sources from validating; or serialization/reopen changes a source
or its explicit context. A concrete target injected into the closed reusable
schema must be rejected. Validation must also reject slots owned by another source.

Qualification combines an independent semantic audit of the entire reachable
source vocabulary with normal-dependency public API witnesses. Tests alone do not
prove that every future field remains neutral. The scope is authored storage and
semantic target lookup; renderer parameter admission and event execution are not
part of this exit. False claims, contradictory ownership, or a context capture
that the model cannot express explicitly block acceptance. Optional implementation
detail does not.

## Current implementation and constructive witnesses

The closed `Pattern` holds typed identity, text, positive clip length, notes,
explicit note order, owned node slots, relative lanes and optional Note Grid.
`Note` holds typed local timing/pitch/expression/ornament intent and an optional
Note Grid. Their graphs must be Document-owned Note Grids; DSP graph identity
cannot substitute. `AutomationClip` holds identity/text/length, owned slots and
relative lanes. `RelativeTarget::Node` names a source-owned slot, not a DSP node;
`ThisTarget` uses an automation track's explicit target owner. Other relative
variants select track mix/pitch or the bound source's channel/instance/patch.
Text and static native parameter keys are authored selectors. DSP Script knob
automation still needs stable local-parameter-ID qualification under the separate
stable-reference exit; this criterion does not accept display-name knob identity.

The new `reusable_sources` module in the existing standalone normal-dependency
serialization consumer constructs one pattern and one automation clip. Both are
placed on two distinct instrument tracks; the clip is additionally placed on two
automation tracks bound to different channels. Instruments, tracks and slots have
matching display names. Both source forms use all applicable relative variants,
including all three mix parameters and two node slots, one explicitly unassigned.
Pattern and note reference one pooled Note Grid, and notes/points beyond current
clip length remain present. Direct fixture execution currently passes all fourteen
tests, including three new witnesses; fixture Clippy passes with `-D warnings`.
These direct checks are part of the qualification recorded below.

The witnesses compare sources before and after root validation, resolve all six
placement contexts, and round-trip through serialization and a fresh public open.
They then remove every instrument, track and placement and clear all editor
layouts and the focused instrument. The serialized patterns, clips and Note Grids
remain identical.
Owned closures of the sources exclude the concrete tracks/instruments, patches,
channels and source DSP nodes. Pooled Note Grid references are intentional
shared document dependencies, not accidental instrument capture.

A real prepare/commit changes the first track to the second instrument. Both
old concrete node bindings remain explicit and become `DifferentSourceOwner`;
the identically described node at the same position is never substituted.
A second prepare/commit explicitly changes those binding targets, restores all
context resolutions and leaves source bytes unchanged. Captured pre-edit source
bytes remain unchanged too. Closed-schema tests reject concrete owner fields and
absolute targets in reusable sources; an existing slot from the other source is
rejected with the exact owner-mismatch diagnostic, not just an arbitrary error.

The crate-boundary test requires the three new test names, so successful nested
execution cannot silently omit these witnesses. The consumer retains normal
`synth_project_v2`, `synth_core` and `serde_json` dependencies and adds no engine,
GUI, device, production API or serialized contract change.

## Review scope

Independent review inspected the entire current source vocabulary, including
Note Grid configuration and note-expression/ornament values, ownership traversal,
semantic target resolution and exhaustive relative-source copying. The reader also checked the broader existing timeline/copy conformance.
No blocking defect was found. The complete repository gate and eight focused
checks per isolated model composition passed. The master-plan exit is checked
only after that qualification; three other exits remain open.


## Evidence limits recorded by independent review

The current nested source types are closed schemas by code inspection. New
owner-field rejection tests exercise the pattern/clip top levels, not every
nested object. The malformed concrete-node target also lacks a required slot;
it is not an isolated unknown-field negative control. Existing document timeline
tests cover NoInstrument and placement binding-map failures; the previously
qualified automation-only consumer covers an explicit absent automation target.
The new owned-closure assertions enumerate concrete objects and DSP nodes but do
not enumerate patch/channel graph IDs. Full neutrality rests additionally on the
independent inspection of every reachable current source field and enum payload.
No future identity-bearing enum variant is claimed impossible merely because the
current copy walker clones neutral scalar enum values.

The removal witness clears all layouts and focused instrument, retains other
editor intent, and compares source bytes. Under the pending Root proposal,
Document ownership alone does not distinguish Note Grids from Mod Grids; that
proposal's separately reviewed role validation is also required. The combined
gate runs the same normal-consumer witnesses. Exact Clippy commands and flags
are retained in the gate record; a plain successful log alone does not prove flags.

## Qualification

The [verification record](../reviews/phase-10a-reusable-source-quality-results.json)
retains the independent full-vocabulary semantic read, direct fourteen-test
consumer run, complete Main gate and eight focused checks per isolated model
composition. Both patch orders produce identical combined sources and restore
exactly. A private negative control disables the resolver's instrument-owner guard;
the new rebind witness then fails at DifferentSourceOwner as required. The guard
is exactly restored before qualification. All existing pending proposals retain
their original bytes and approval scopes. No production API, saved schema or
runtime law changes in this test-only increment.
