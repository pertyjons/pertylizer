# Independent instruments and shared-track authoring boundary

Status: qualified full Phase 10A instrument-copy/shared-track authoring exit.
Independent semantic review and the complete repository gate accept the scope
below; the remaining phase exits are not implied. No schema, shipping consumer or native
rendering behavior changes in this work.

## Requirement and authoritative boundary

An independent instrument copy owns a newly identified patch and channel, with
fresh owned graph/node/edge identities and remapped internal references. Several
tracks may explicitly reference one instrument while preserving their individual
performance mixes, every send and separate track/instance automation. Differing
shared-track controls remain valid native editing data until execution is qualified.
This is the existing master-plan ownership law, not a new gain-composition policy.

The public copy service is DocumentRevisionOwner::plan_instrument_copy followed
by the source-qualified CopyIdentityPlan::copy_instrument materializer, destination
custody check, whole-candidate preparation and commit. It uses the same identity
closure/rewrite kernel as other copy operations. No new duplicate implementation
or direct allocation/publication authority is introduced by the witness.

## Normal dependency consumer

The non-shipping serialization_probe fixture depends normally on synth_project_v2, synth_core and
serde_json. Its dependency closure excludes both synth engines, GUI and device
libraries; the existing crate-boundary graph control checks that closure and now
requires both new test names to execute. These are public API calls, without test
oracles exported by synth_project_v2.

instrument_ownership::actual_copy_owns_remapped_patch_channel_and_layouts uses:

- A sampler patch plus a nonempty two-node channel insert graph, a real edge,
  explicit reverse insert order, output references and two associated layouts.
- Same display names on instruments, insert descriptions, tracks and buses;
  reference meaning comes from typed identity, not those names or pool positions.
- Actual copy planning, materialization, candidate validation and publication.
  Source/copied owned identity closures are disjoint and equally sized. Patch,
  channel, graph, node, edge, endpoint, insert-order and layout references are
  checked against source-qualified remapping; graph-node checks use IDs.
- A different copy plan's bindings over the same source IDs must fail with
  ForeignBindings before any publication or document-byte change.

Same-current-document copy intentionally retains existing global sample-map and
tuning references and ProjectDefault intent. The new fixture exercises the latter;
explicit-definition retention is supported by the source-qualified reference
resolver and existing copy_instrument_conformance tests in tests/document.rs.
Those are external references, not
instrument-owned identities. A foreign-import default policy is not required
here; cross-document policies have separate existing coverage. The test does
not assert that every reference in the document must receive a fresh ID.

instrument_ownership::shared_track_controls_and_automation_survive_copy_edit_and_reload
uses two actual instrument tracks and placements bound to the same instrument.
Before validation it captures the authored instrument and complete track values,
then requires exact preservation. The two tracks retain different volume/pan/mute
values and two sends each, in opposite bus order with distinct levels, pre-fader
and enabled settings. Their owned closures exclude the referenced instrument and
channel; sharing creates no channel per track.

Track-volume, instance-trim and channel-volume automation lanes have separate
IDs, explicit typed owners, values, times and curves. Complete track equality
covers every lane and send field through copy publication, copy-only editing,
serialization, validation and a fresh open. Patch output trim, instance trim and
channel volume are distinct nonunity values. Patch-trim automation has separate
existing root ProjectAutomationLane coverage in tests/document.rs; it is not a
fourth track lane in this witness. Copy-only edits change those scalar values,
a sampler definition and a channel-node description; the original instrument is
unchanged and the exact edited copy survives reload. The captured old snapshot
remains unchanged too.

## Stopping rule and limits

Any owned-ID overlap, stale internal reference, source mutation, lost gain stage,
send or lane, unexpected normalization, or failed native validation blocks this
exit. Static review of the shared materializers and existing broader copy tests
must support the general ownership claim; the constructive fixture alone is not
an exhaustive proof over all possible configurations.

This qualifies authoring storage/publication and identity behavior only. It does
not establish DSP multiplication order, shared-instance execution expansion,
LOWER fidelity, a Project-to-Core adapter or an enabled native application reader.
The existing equal-control/equal-send rendering subset remains separate. Native
editing validity must not be described as qualified rendering. Other Phase 10A
ownership-ledger, identity, sampler and reusable-clip requirements remain open.

The existing [LOWER shared-control corpus test](../../../crates/pertylizer/src/lowering/tests/phase8.rs)
requires a named refusal for differing shared-instrument track controls. That
legacy execution evidence is retained; this new fixture does not reinterpret it
as native rendering support.


## Qualification

The [verification record](../reviews/phase-10a-instrument-copy-quality-results.json)
retains the independent full-exit read, repaired table/scope wording, the normal
consumer's eleven executed tests and complete Main gate. Eight focused checks
per isolated model composition also pass, with exact source/proposal restoration.
The code changes are test-only and preserve the existing copy/materialization
law. The explicit editing-only clause remains in force; this accepts the whole
stated storage exit and no native rendering behavior.
