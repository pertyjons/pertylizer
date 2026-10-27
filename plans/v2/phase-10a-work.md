# Phase 10A: Implementation Work

Status: Complete under accepted [REV-P10A](reviews/phase-10a-exit-review.md),
2026-10-27. Started 2026-10-21 from accepted REV-P00B at `621b6b04`.
This working history retains dated intermediate states; the exit review and
current specifications supersede its older open/pending/fidelity statements.

## Current model authorization

On 2026-10-25 the user explicitly approved all six listed model API/format breaks.
The [approval record](phase-10a-approved-model-breaks.md) supersedes earlier
pending-approval status for those scopes and records their combined integration.
Historical evidence below retains the status at the time it was written. Approval alone closes no exit criterion; the final exit review separately
qualifies completion.

## Current native completion and V1 import policy

[ADR-0102](decisions/ADR-0102-best-effort-v1-project-import.md) records the user's
2026-10-26 best-effort V1 project import decision. Native V2 schema, identities,
reference traversal and every enabled execution consumer still require complete
qualification. The standalone product converter, frozen V1 source catalogue and
visible loss reports belong to 10D. It preserves supported authored content and
reports prescribed replacements/omissions and unqualified behavior; V2 does not
acquire V1 emulation as a model requirement.

Historical requirements below for whole V1 performance/timing/seed fidelity or
strict ordinary-project conversion are superseded by that accepted policy and
the current STATE/FORMAT/PID/LOWER specifications. Existing strict adapters remain
bounded development controls. Their enabled native consumers still require the
existing identity, scheduling, publication, admission and real-time proofs.
The original native field/ownership scope is not reduced and no exit checkbox
closes from policy approval. The four retained observation replacements are
implemented and qualified as native authored configurations. Final independent
review accepts the complete native scope separately from importer fidelity.

## Current authored observation settings

The native model adds LevelMeter, Oscilloscope, SignalMonitor and SpectrumAnalyzer
settings under ADR-0027. Peak-hold time, display time/gain/trigger and initial
paused-display intent use existing checked value types. No captured samples,
FFT frames, subscriber state, peaks or freeze snapshots enter the schema.
Initial paused intent is distinct from a runtime subscription's current state.
For both waveform views, time_scale is the full capture-window duration in
seconds, not seconds per division. A zero window is retained editing intent
that needs a host diagnostic instead of an empty capture. The normalized
trigger_level selects threshold 2 * value - 1 on the pre-display-gain left input;
0.5 is a zero crossing. Gain scales displayed waveform/spectrum magnitudes only,
and peak_hold is the meter's peak-retention duration in seconds.
The node's graph edges retain the observed-signal references; no buffer or host
handle is needed for serialization, copying or independent reopening.

The four variants are additive serialized capabilities: all formerly valid
native input retains its existing meaning. Their Rust enum extension is covered
by the user's standing API approval. Exhaustive identity/Script/parameter
visitors and central copy consumers are updated together. The module register
now gives the four observation replacements actual native field addresses;
this is schema evidence, not an implemented V1 converter or observation runtime.
Existing development execution consumers explicitly refuse unqualified kinds.
The shared reference-free corpus grows from sixteen to twenty configurations;
its standalone normal-dependency root covers all twenty-five native node variants.
Value/copy/normal-consumer controls and the 49-command complete/conformance
gate pass. Independent code and focused field-semantics reads accepted the
implementation. Three remaining factual record corrections were author-audited.
The [verification record](reviews/phase-10a-observation-quality-results.json)
retains exact commands, hashes and findings. Whole-phase acceptance is recorded in REV-P10A.

## Current saved editor group import

The complete Phase 10A objective is accepted in REV-P10A. V1 is a separate conversion
source: after import the document uses native V2 identities and ownership.
The user permits clean Rust API breaks and structural simplification. Product
source omissions follow ADR-0102 and are reported; native saved values are never
silently reinterpreted. The bounded source controls here retain their strict
development policy.

The saved-group adapter now joins each instrument's captured voice and effect
identities into an existing instrument-scoped editor surface. It retains names,
positions, collapsed state, member/port order, labels, optional colors and empty
authored groups. Source group keys, including zero, allocate fresh native IDs.
Six-digit colors gain opaque alpha; valid spelling normalizes to RGBA, and the
original source remains in import receipts. Invalid color text, absent members,
conflicting membership, duplicate keys and foreign references refuse the whole
candidate before publication. Exposed ports must exist uniquely in the captured
module descriptor with the requested direction; effects with no declared ports
cannot supply group endpoints. Amplifier/StereoOutput output exposures named
left/right normalize to out_l/out_r. This intentionally repairs an old broken
V1 group exposure rather than claiming identical V1 behavior; the original
source spelling remains in the receipt. Different supplied voice/effect
viewports refuse rather than silently choosing one. V1 source-number decoding is used before
native coordinate validation.

Actual ProjectFile controls cover fresh opening, strict reload and independent
namespace copy. A separate direct-instrument control covers its preparation
route, one publication and unchanged owner after conflicting viewports. These
are import/editor-state proofs, not V1 DSP compatibility. Independent code
review accepted the endpoint repair after a focused reread; its requested
normalization note is now included. The editor-group baseline passed all 49 repository/conformance commands
without warnings before the subsequent observation additions; 201 application controls pass in default and headless
configurations. The [verification record](reviews/phase-10a-editor-groups-quality-results.json)
retains command/log hashes, source hashes and the independent findings/repair.
This slice does not accept Phase 10A.

## Approved MIDI and Note Delay request formats

On 2026-10-26 the user explicitly approved both separate component format
proposals. Both exact patches are applied; all 25 paths match the previously
verified combined composition. The [integration record](phase-10a-approved-request-formats.md)
records current verification and the limited review qualification. There is no
remaining approval request for these two changes or the six earlier breaks.

The [MIDI component](phase-10a-mod-midi-request-proposal.md) retains the complete
zero-based u8 channel request under version 2. The
[Note Delay component](phase-10a-note-delay-request-proposal.md) retains full u32
spacing and u8 repeats under version 2, with bounded effective types. Its approved
LIMIT-0045 amendment supersedes the historical S007 stored-range interpretation
below, preserving valid native full tails, zero echoes and running products.
Old unversioned components reject clearly without migration. The direct component
register now has 90 addressed paths and 14 conversion gaps among 104 source paths; these are
address counts, not whole-phase conversion or fidelity coverage.

Full Mod Grid source conversion, ownership/value/default/conversion evidence,
assigned S007/P07 fidelity and final whole-phase acceptance remain required.
Master status remains seven checked and one open. Historical preapproval receipts
retain their original status; this authorization supersedes it for these scopes.

## Approved Mod Grid order and multiplicity

The user explicitly approved the ninth component scope on 2026-10-26. The exact
reviewed version-2 patch is applied; the
[integration record](phase-10a-mod-grid-order-integration.md) owns current
verification. Native graph/node/edge sequences and repeated assignments retain
authored order through import, reload and copy, with unchanged stable identity.
Old nonempty native pools reject clearly without migration. All 49 actual-worktree
repository/conformance commands pass without warnings; the private proposal results remain historical.
Full dynamic runtime and whole Phase 10A acceptance remain open.

## Current bounded static master execution

The later [static master slice](phase-10a-static-master-mod-grid.md) qualifies
one closed Global Macro-to-master-volume shape in the development compiler.
Five native controls and independent actual V1 audio/build witnesses pass;
the focused independent Claude reread accepted the numerical/effect-order
repairs, and all 49 actual repository/conformance commands pass without warnings.
The [quality record](reviews/phase-10a-static-master-quality-results.json)
retains exact source hashes, the incremental delta, review reports and receipts.
All other Mod Grid execution remains unqualified. The separately prepared
[versioned order change](phase-10a-mod-grid-order-integration.md) is now approved
and applied. Its record owns verification of the combined worktree.
Whole Phase 10A remains open; nothing is staged,
committed, merged or released.

## Current Mod Grid Script and Matrix adapters

The [reference-family route](phase-10a-mod-grid-reference-import.md) now admits
Control Script and ModMatrix data with separate internal module roles, local
binding/selector checks and root/nested Script history-floor traversal. Script
values ignored by the fresh V1 host persist as inactive Script-v2 values with
local IDs; no program or active declaration is invented. Matrix uses the actual
direct numeric decoder and captured per-type V1 host-instance bindings.

Four source controls pass in default/headless builds, alongside all 329 document
and eleven local Mod Grid controls. All 195 application controls pass. Design,
focused inactive-value and earlier code reads used the standing branch-only
waiver. The subsequent fresh Claude independent code/audit review found no
consequential defects. All 45 actual repository/conformance commands pass against
238 pinned Rust hashes.
Stored-only effects, assignment multiplicity/order, seed/tap/
actual runtime, whole ownership/value/default/conversion, assigned S007/P07 and
phase acceptance remain required. All eight approved format scopes stay integrated.

## Current Mod Grid sampler adapter

The [sampler adapter](phase-10a-mod-grid-sampler-import.md) now joins direct
numeric sample selections through the staged library's owned bindings. Actual V1
constructor/set/get snapshots qualify the selected source ID and all seven scalar
fields; raw/default receipts retain request interpretation. This is data import,
not hydrated V1 audio or modulation execution. Four focused controls pass in
default and headless builds; all 191 application controls pass. Code review found
no consequential defects under the standing branch-only waiver. All 45 actual
repository/conformance commands passed against 236 pinned Rust hashes; final
receipt and focused declaration-repair review found no consequential defects
under the same waiver. Script/ModMatrix, stored-only intent, runtime and whole-phase acceptance
remain required. All eight approved format scopes stay integrated.

## Current joined Mod Grid data import

The [joined route](phase-10a-mod-grid-project-import.md) now reserves Mod Grid
identities before library capture and finalizes nonempty pools inside the same
checked project candidate, before the existing single owner preparation. Notes,
assets, mixer, timeline and layout stay together. Additive source/context/open
APIs retain existing empty-pool API signatures. Data-only opening reports and
receipts expose no staging owner or preparation capability.

Seven focused controls pass in default and headless builds, including all eleven
qualified voice families, exact target/channel binding, fresh revision-zero
opening, strict reload, namespace copy, allocator exact/one-under and unchanged
owner/late registry failure controls. All 187 application tests pass. The design
consultation and code review found no consequential defects under the standing
branch-only waiver. All 45 actual repository/conformance commands passed
against 235 pinned Rust hashes. Final receipt review found no consequential
defects under the same waiver. The development renderer explicitly refuses Mod Grid execution until
qualified, preventing silent loss of modulation in audio evidence.

Represented Sampler/Script/ModMatrix, stored-only intent, assignment multiplicity,
order, seed and runtime/tap fidelity remain required, together with the full
ownership/value/default and assigned S007/P07 audit. These are not waived by the
data-import witness. Master status remains seven checked and one open; all eight
approved formats remain integrated. Earlier pending-method/opening statements
below record the preceding source-only state and are superseded for this route.

## Current Mod Grid source reconstruction

The [source reconstruction frame](phase-10a-saved-mod-grid-source.md) implements
bounded closed capture of the full saved Mod Grid pool, all six node kinds and
four target families, raw/default/seed/MIDI requests and graph-local source
identities. It retains assignment/cable order and dormant module data without
requiring runtime support. Actual V1 serde/graph controls pass: all 180 application
tests, fourteen focused headless controls and the shared Note Grid key matrix.
The actual lexical witness corrected both Note and Mod captures' acceptance of
keys outside V1's u32 wire language. No valid serialized meaning changes.

All 45 actual repository/conformance commands pass cleanly. The implementation
and final source/receipt reads found no defects under the standing branch-only
waiver. The [quality record](reviews/phase-10a-saved-mod-grid-source-quality-results.json)
retains all commands, hashes, exact delta and preservation evidence.
The ProjectFile entry still refuses nonempty Mod Grid pools: joined allocation,
target/host/seed/tap and represented reference-family conversion remain required.
The custody method still needs a concrete design and independent consultation
before implementation. Whole ownership/value/default and assigned S007/P07 work
remain binding; master status stays seven checked and one open. No phase
acceptance, stage, commit, merge or push occurs here.

## Current Mod Grid parameter preparation

The [parameter preparation frame](phase-10a-mod-grid-parameters.md) adds exact
numeric descriptor-keyed preparation for actual V1 voice modules. It preserves
the source's direct f32 decoder separately from Patch's buffered decoder, raw
receipts and constructor defaults. Eight focused controls pass in default,
headless and explicit float_roundtrip runs, including 387 actual descriptor maps,
eleven constructors, dormant MSEG and refusal/retry. All 45 actual repository/
conformance commands pass without warnings or errors. The implementation read
found no defects under the standing branch-only waiver. The final source/evidence
read also found no defects and verified all receipts in the
[record](reviews/phase-10a-mod-grid-parameters-quality-results.json).

This prerequisite does not reconstruct the saved pool or qualify all stored-only
or reference-family values, routing, host seed or tap timing. Full Mod Grid source
conversion and the original ownership/value/default and S007/P07 obligations
remain required. Master status is seven checked and one open. All eight approved
format breaks remain integrated; no stage, commit, merge or push occurs here.

## Current exact-source mixed ownership

The [mixed source frame](phase-10a-exact-source-mixed.md) implements exact input
through the existing shared mixed owner, including actual fresh-source seeks,
fixed-content loops and uninterrupted live sampler playback. Focused source,
resource/refusal and audio witnesses pass. All 45 complete repository/conformance
commands pass cleanly. The [verification record](reviews/phase-10a-exact-mixed-quality-results.json)
retains the failed trials, repairs, focused review and defect-free final
source/evidence receipt read under the standing branch-only waiver. The explicit host split preserves authored voice
totals; opt-in conformance keeps Core a development dependency. Exact
compatible continuation remains a typed refusal. Whole S007/P07, other assigned
fidelity and ownership/value acceptance remain open.

## Current exact-source loops

The [exact loop frame](phase-10a-exact-source-loops.md) adds prepare_exact to the
existing exclusive loop owner. Exact references survive cold pairing into the
existing runtime tokens; all profile, stealing, density and storage checks stay
shared. Thirty loop tests and actual fresh-source loop/reload/audio controls pass.
The finite-source seek witness now explicitly requires audible reference output
after the crossing release, closing a weaker long-note/finite-PCM setup. Complete
repository verification and bounded review now pass; the
[verification record](reviews/phase-10a-exact-loop-quality-results.json) retains
all 42 clean commands, the defect-free source read and final source/evidence
receipt read under the standing branch-only waiver. The newer mixed source
work above extends this evidence; other assigned S007/P07 fidelity and whole
ownership/value acceptance remain open.

## Current exact-source activation

The [exact activation frame](phase-10a-exact-source-activation.md) adds the ordinary
candidate path without converting exact references to keyed input. All 68
transport tests and the actual fresh-source same-key seek/reload/audio witness
pass. One shared addressed walk retains the existing transport lifecycle and
failure guards. The [verification record](reviews/phase-10a-exact-activation-quality-results.json)
retains all 42 clean complete commands, the defect-free bounded source read and
the final source/evidence receipt read. All remain under the standing branch-only
review waiver.
The later [exclusive exact-loop work](phase-10a-exact-source-loops.md) adds fixed
repetition. Mixed ownership, other assigned S007/P07 lifecycle and fidelity,
retained ownership/value coverage and whole phase acceptance remain open.

## Current crossing-note gate restoration

The [crossing-gate repair](phase-10a-crossing-gate-restoration.md) prevents an
omitted pre-seek note's release from cutting an independent suffix voice or an
audible displaced fade. Checked exclusive spans preserve actual held instances;
loop emission derives spans from current reminted identities and charges their
worst-case count and scratch storage. The
[verification record](reviews/phase-10a-crossing-gate-quality-results.json)
retains the complete 42-command gate and focused branch-waiver reads. Its first
run exposed missing real-time checker coverage; the repaired checked region and
complete rerun pass. This necessary shared primitive does not itself implement
exact-source activation or complete S007/P07 or the ownership/value exit.

## Current fresh source to owned audio

The [fresh source/audio frame](phase-10a-fresh-source-audio.md) now routes the
supported root through actual fresh opening into the common Core compiler and
player, retaining the original additive controls. The central twelve-kind
pattern/note corpus, canonical reload/recompile, aggregate two-placement refusal
and actual V1 channel/master effect controls pass. The
[verification record](reviews/phase-10a-fresh-source-audio-quality-results.json)
retains the targeted evidence/Rust/consumer-guard/MSRV gate and fresh semantic
read under the standing branch-only waiver. The prior complete gate remains
captured evidence for unchanged implementation/configuration, not new harness bytes. Host seed
choice and the independent V1 default-tuning reference are explicit. The actual
original exact-stream API excluded seek suffix/activation/mixed input. The newer
[exact activation work](phase-10a-exact-source-activation.md) addresses finite
ordinary seeks, and [exclusive exact-loop work](phase-10a-exact-source-loops.md)
adds fixed repetition. Newer mixed source work above extends the verified lifecycle scope; broader assigned lifecycle
remains open. Opening or origin replay alone does not discharge them. No master checkbox is promoted.

## Current fresh-namespace source opening

The [source opening frame](phase-10a-legacy-project-source.md#fresh-namespace-source-opening)
now has an additive registry entry for the supported ProjectFile 1.1 closure.
A private staging owner reuses existing checked joins; the context callback sees
only source data and typed ID bindings. The initial design read caught snapshot
exposure through the old graph-plan getter; a separate data view repairs it and
the focused design reread found no consequential defect. Code review then found
staging captures in old additive receipts; separate capability-free open receipts
preserve conversion diagnostics without those captures. The focused reread found
no remaining defect in that boundary. Final instance minting
follows all conversion and canonical validation. Revision-zero fresh opening,
128-key authored V1 tuning, strict reload/copy, source focus/cursors and failure
atomicity pass. The [verification record](reviews/phase-10a-fresh-project-open-quality-results.json)
retains the clean 42-command complete repository/conformance gate and the fresh
reader results under the existing branch-only waiver. This is not whole ownership/value, S007/P07,
phase exit, merge or release acceptance; seven/one master status remains.

## Current stable-reference acceptance

The [complete current-source audit](phase-10a-stable-reference-audit.md) classifies
every accepted persisted carrier, central copy path and enabled canonical
logical identity/seed consumer. Its original acceptance read found no
consequential defect and verified 207 Rust inputs, 81 inventory fingerprints and
the captured 42-command gate. The fresh-opening follow-up above verifies the
current 210 Rust inputs and 92 inventory fingerprints, retaining the unchanged
canonical model/copy/seed classification. The local evidence/docs gate and 52
unit controls also pass. The established branch-only waiver cannot qualify merge to main or release.
Master status is seven checked/one open: exhaustive retained-value ownership,
assigned S007/P07 lifecycle/fidelity and final whole-phase acceptance remain.
Earlier reference-open statements below describe their prior bounded evidence.

## Current joined reference/copy trace

The [joined reference proof](phase-10a-reference-copy-trace.md) connects the
modern root, native configurations, hidden Scripts, Mod Grids, all nine parameter
target families and both editor scope kinds. It verifies 318 declarations,
303 reference positions, 606 missing/wrong-kind controls, independent copy/reload
and actual current-schema import publication. All 42 repaired repository/
conformance/focused commands pass; the bounded design/code reads report no
defects under the established branch-only waiver. Complete current source/type
and enabled logical identity/seed consumer audits remain required. The master
reference and ownership exits, plus assigned S007/P07, remain open.

## Current request-value trace

The [joined source/value proof](phase-10a-note-request-value-trace.md) qualifies
both full-u8 requested octave and Chord count domains, actual V1 omitted defaults,
real canonical publication, strict reload and independent copy. The Note/Mod
component witness reads its 87-address/17-gap register directly; layout v2 and
native All reservations are explicit, with no hidden proposal-pointer rewrite.
All 41 repaired repository/conformance/focused commands pass without warnings.
A bounded source read and focused dependency-control reread report no defects
under the established branch-only waiver. No whole-phase checkbox changes;
remaining complete ownership/reference and assigned S007/P07 work stay open.

## Current exit trace

The [requirement reconciliation and joined sampler proof](phase-10a-exit-evidence-trace.md)
removes the extra universal-DSP prerequisite and qualifies same-model second-zone
growth across actual GUI/publication and owned voice rendering for both key and
velocity axes. All 39 current repository/conformance commands pass. A fresh
bounded read reports no defects under the documented same-family branch-only
waiver; merge/release still require a qualifying different-family reader.
Master status is six checked/two open. Exhaustive retained-value ownership,
complete reference/copy/seed joins and specifically assigned saved-source
lifecycle/fidelity work remain required before whole-phase acceptance.

## Scope and stopping rule

The objective is the entire Phase 10A work list and exit gate in the master plan,
interpreted through Current PID/APP/STATE contracts. A small passing model does
not close the phase. Phase 10B operations, 10C durable history and 10D ZIP codecs
remain separate, but every 10A reference/schema/seed and saved-note-processing
obligation must have actual implementation/conformance evidence before exit.

## Requirement-to-evidence plan

| Requirement | Planned observable falsifier | Current state |
|---|---|---|
| Complete canonical document and V1 field mapping | A retained STATE entry lacks an exact canonical field or an approved removal; serialization needs an engine/GUI snapshot | Root, neutral timeline, saved Note Grid and Script source/state/history model; all six model breaks are approved and integrated; exhaustive retained-value/source joins remain |
| Typed stable IDs and allocation history | Numeric/noncanonical/zero identity accepted; an allocator-state-stale batch commits; deletion/restoration/reload reuses a committed ordinal | Reviewed foundation and integrated root census; full copy/history integration remains |
| Central owned/reference traversal and copy/import | Copied internal references target originals; external references bind by position/name; a failed copy changes allocation/content | Owned closure/ID planning, DSP/instrument/attached-layout, sampling/assets, authored tuning, timeline, Note Grid/attached-layout and per-root bus and transport/section walkers plus aggregate editor copy implemented; current-schema prepare_copy integrates materialization, binding/resource admission and prepared publication; independent current-schema document copy/new-namespace lifecycle implemented; full catalogue/compiler and production consumer qualification remain |
| Patch/instance/track/channel ownership | Independent duplicates share editable patches; shared-instance tracks lose their own controls, sends or target kinds | Reviewed root ownership and distinct mix/send data; independent copy/shared-track storage qualified by normal-consumer publication/reload and full gate. Runtime conformance remains a separate obligation outside this exit |
| Sampling assets/maps/zones | Adding a second zone requires replacing a voice, project or GUI data model; canonical source/metadata becomes a prepared-only cache | Sampling/map/zone copy and selected canonical-asset transfer integrated with root conformance; Sound Core and complete-service integration remain |
| Authored project/default and instance tuning | Round trip loses tuning overrides or substitutes prepared frequency tables for authored definition | Reviewed root catalog/default and instance reference round trips; Sound Core integration remains |
| Neutral patterns, placements and automation | A relative clip accidentally names one concrete track/instrument; automation-only track needs dummy audio objects | S006 integrates neutral notes/patterns, reusable automation clips, explicit placement bindings and authored transport; reusable-source storage/lookup independence qualified by full-vocabulary review and public normal-consumer conformance. Saved event compilation remains |
| Editor/analyzer metadata | Reorder/copy retargets editor references; transient runtime data becomes authored state | Root layouts/groups/focus, row-grid/note-lane intent and aggregate copy conformance; monitor metadata, complete-copy integration and runtime qualification remain |
| Full logical Sound Core identity/seed bridge | Equal ordinals in distinct project namespaces alias, or storage order changes seed inputs | Full note occurrences reach projection/exact-key validation; canonical Script Control/Audio seed/reset and saved Global unordered-Patch binding consumers are tested; full typed derived metadata census and deterministic native LFO physical sources are implemented; complete canonical reference/seed trace and qualification of each enabled consumer remain; unqualified capabilities refuse explicitly |
| P07-R001 saved Note Grid model and lowering | Processor order/timing/occurrence identity or resource bounds are unrepresented but saved input is accepted | Finite graph/Script/scalar execution and interval/frame/exact-edge components implemented; the assigned saved-source publication/seek/coexistence and fidelity witnesses remain; named capability refusals stay |
| Application document-instance-qualified revisions | Reopening or another immutable snapshot accepts a stale document/revision precondition; runtime revision is persisted as authored identity | Registry, immutable root/asset capture and checked publication owner implemented; full operation/lifecycle service remains unenabled |
| Strict schema/validation and semantic round trips | Unknown/missing/duplicate/invalid fields survive decode; invalid references or owners enter validated domain state | Reviewed unfinished root schema/census/asset checks; full model and consumer qualification remain |
| Independent review and complete repository gate | Any unresolved consequential defect, failed gate, or missing actual conformance evidence | Required before phase exit |

## Selected slice

P10A-S001 builds `synth_project_v2`'s identity/allocation foundation as an
experimental workspace member with no shipping dependency edge. Its manifest
split is provisional until a working canonical/compiler vertical slice supports
ADR-0020's final crate-boundary decision. No existing manifest/API/file meaning
is broken by adding this development crate.

`identity` and `identity_table` contain plain domain/derived validation data.
`authoring` is an explicitly separate provisional Application component: its
non-serializable capability retains the allocation floor and generation; its
namespace provider performs off-thread entropy access. These runtime capabilities
are never document fields. The future facade must keep their mutable ownership
away from frontend adapters.

The slice must implement PID's exact string encodings, checked global allocation,
staging/stale detection, OS entropy with injected failure/collision controls and
restoration without high-water rewind within a retained authority. It does not
claim a ProjectDocument or a Sound Core bridge already exists. Its batch token
rejects commits after restoration, another commit or reopening, including equal
saved allocation values. A content-only edit outside the authority still needs
Application's document revision check. Full document-instance tokens are separate.

The new workspace member and dependency require the complete repository gate,
including evidence, feature configurations and MSRV, plus an independent
uncommitted review before commit. Targeted crate tests are development feedback
and do not satisfy that delivery gate.

The older plan's shared patch-definition gate conflicted with the 0B owned-patch
contract. S004 reconciles the living plan with accepted STATE-INV-004; the S001
consultation below remains the historical finding. Shared editable definitions,
including immutable sharing with fork-on-edit, are not introduced by 10A.

## Development evidence and remaining boundaries

The identity foundation includes allocation/encoding and census integration tests
plus compile-fail tests for type and capability boundaries. Targeted development
checks and the required repository gate must be rerun after review repairs; no
pre-repair run qualifies the repaired implementation.

The derived identity table checks a global ordinal census, kind-correct
references, allocation bounds, missing owners and ownership cycles. Its explicit
`require_owner` check verifies an expected exact owner. Validity is independent
of traversal order; the first reported diagnostic need not be. It is not
serialized. The complete schema
must still enumerate every field and enforce its own permitted owner kinds;
passing the generic census cannot prove schema coverage.

The fresh read-only Claude frame consultation identified these outstanding
boundaries, retained here rather than silently weakening their tests:

- The master plan's shared-definition exit gate conflicts with the later
  accepted owned-patch contract. Reconcile the living plan with the accepted
  authority, or accept a successor contract before introducing shared definitions.
- The original allocation-state comparison could not detect a content-only edit
  or reopened instance. The repaired authoring capability guards allocation
  generations and restoration. Full Application revision/instance authorization
  must still surround candidate content publication.
- A reloaded older file does not contain later unsaved allocation history.
  Application must retain the same-namespace continuity floor where continuity
  is claimed; a saved-state round trip alone does not prove this obligation.
- Sound Core's compact node IDs, synthetic processing nodes and script parameter
  reservations need an explicit full-identity bridge. Seed fixtures and their
  existing evidence must be checked before changing seed inputs.
- Saved Note Grid needs owned/reference classifications, stable authored
  occurrence/emission identities, ordering/timing and resource bounds. V1's
  expansion-slot seed fallback cannot become canonical identity.

Stopping rule: a contradictory owner, unclassified reference, unproved seed or
fidelity claim, or unsupported saved-input behavior blocks its consumer and
phase acceptance. The existing lowerer refusals remain in force.

## P10A-S001 verification — 2026-10-21

The repaired component passed the complete repository gate: all 27 commands in
the [quality results](reviews/phase-10a-identity-quality-results.json) succeeded,
with no compiler warnings. Workspace tests include 18 identity/census integration
tests and three compile-fail doctests. The evidence simulator and documentation
checker tests also passed. This verifies this component's delivery gate, not
the unimplemented 10A requirements above.

Fresh read-only Claude review reported allocation rewind/ABA exposure, open
minting on snapshot data and overstated entropy/type/census documentation. The
repair introduced the separate retained authority, generation tokens and
restoration/reopening regressions, and corrected the claims. A focused fresh
reread verified those behaviors and found one contradictory type comment about
`open`; the comment now explicitly names that trust boundary. Its final focused
reread reported no defects. All three review invocations exited zero and used
only Read/Grep/Glob, disabled slash commands and an empty strict MCP setup;
the readers performed their own reviews. No review waiver was used.

After that final documentation-only correction, format/diff checks and the fast
documentation gate passed again. The earlier complete gate is retained for the
unchanged behavior/configuration. P10A-S001 is a reviewed foundation; complete
schema, copy service and Sound Core consumers remain unimplemented.

## P10A-S002 frame — authored tuning

Implement a plain authored tuning definition, separate from prepared Sound Core
tables. Preserve an explicit scale period and ordered degrees (cents or exact
positive rational intervals), a stable mapping identity with all 128 keyboard
degrees, explicit reference key/frequency and optional inert Scala/KBM source
text. A missing mapping entry refuses; do not call V1's extrapolating parser and
mistake its generated frequencies for authored completeness. Project-default
versus explicit per-instance selection uses distinct typed variants.

Falsifiers: a partial mapping is silently completed; a non-finite or nonpositive
reference enters domain state; scale order/period is invalid; duplicate, missing
or unknown fields survive decode; round trip loses non-12-TET intervals, negative
mapped degrees, source provenance or the reference pitch. Frequency derivation
must agree at the reference key and distinguish non-12-TET mappings. A valid
authored definition whose derived frequency overflows refuses preparation,
without replacing its saved scale or mutating any other definition.

This slice does not implement Scala/KBM parsing, ProjectDocument integration or
the Sound Core tuning bridge. Document/instance integration and the bridge remain
required before the full tuning exit claim. Parsing qualification belongs to its
first import consumer; inert source-text storage does not qualify it. Reuse
existing `synth_core` MIDI, cents and hertz units with strict
boundary validation; the dependency remains GUI/engine/system-library free.

The `synth_core` dependency requires the complete repository gate and an
independent uncommitted review before this slice commits.

### S002 review repairs and first-consumer limits

KeyboardMappingId is a distinct kind from generic MappingId/controller bindings.
Each tuning exclusively owns its embedded keyboard mapping. Its exhaustive
declaration helper feeds the global census; one tuning refuses an ordinal shared
with its mapping, and the document census must reject reuse across tunings.

Compare rational pairs by exact u64 cross-products of their u32 components,
including a rational period. Mixed/cents comparisons use f64 logarithmic
evaluation through pinned `libm = 0.2.16` with `force-soft-floats` and default
features disabled. Its inspected configuration disables optional intrinsics and
architecture implementations even when Cargo unifies features. Both log2 and
exp2 use this profile, avoiding host transcendental-library selection. The
version and profile are part of this initial numeric law; change them only with
new qualification before a consumer accepts a different law. Preserve the
original authored intervals on write.
A later change to saved-definition acceptance or pitch meaning after native
consumers exist also follows the explicit approval/versioning rules for persisted
contracts; requalification alone is not approval for that break.
Absent provenance is `null`; a wrapper with both source texts absent refuses.
All optional source fields are explicitly present or null rather than defaulted.
An explicitly present empty string retains an empty source file, a distinct
authored provenance state from no source. Do not trim or normalize source text.

The initial mapping requires an explicit degree for every MIDI key. A future
Scala/KBM importer must refuse `x`/unmapped keys and incomplete mappings until a
separate authored completion/silent-key law is qualified. Source text stored as
inert provenance is not proof of a faithful import. No current importer is
enabled by this slice.

`derive_frequencies` returns a complete disposable table or an error, with no
partial result. It is not the Sound Core prepared bridge and supplies no digest.
The fixed software implementation removes host-libm selection from validation
and derivation. Cross-platform table/digest qualification is still a bridge
obligation; selecting common code is not evidence of executed platform tests.
Linux tests alone cannot discharge that later obligation.

## P10A-S002 verification — 2026-10-21

The final implementation passed all 27 commands in the complete repository gate
without compiler warnings; see the
[quality results](reviews/phase-10a-tuning-quality-results.json). Workspace tests
include 13 tuning tests, the existing 18 identity/census tests and three
compile-fail doctests in `synth_project_v2`. The evidence simulator and document
checker tests passed after the final dependency/profile change.

Fresh read-only Claude review found the rounded rational-order defect and
schema/ownership gaps. A focused reread verified the identity, strict schema,
exact-ratio and complete-table repairs, then identified host-libm dependence in
mixed-scale acceptance. The final focused source/configuration reread found no
blocking defect after the pinned software math change and explicit empty-source
semantics. All three invocations exited zero, performed their own reads with
Read/Grep/Glob, disabled slash commands and strict empty MCP configuration.
No review waiver was used.

Nonblocking observations remain explicit: libm has a required x87 path on x86
without SSE, outside the current release build targets; this is its own code,
not the host math library. The mixed-boundary test proves ordering at its
fixtures; source/configuration inspection proves the selected implementation.
No cross-platform execution or digest qualification is inferred from either.

S002 delivers authored definitions and their validation/derivation component.
The full tuning exit still needs ProjectDocument/default and instance reference
integration and the canonical-to-Sound bridge. Next implementation: canonical
sampling assets/maps/zones and their shared root/reference integration.

## P10A-S003 frame — canonical sampling and immutable assets

Separate content-addressed immutable canonical assets from sample entities and
ordered sample maps. A SampleAsset owns its name/description, optional default
root/crop/loop and inert source provenance; it references canonical PCM and
optional original source bytes by SHA-256 AssetId. Identical bytes do not merge
sample entities or metadata. SampleMap exclusively owns its globally identified
zones; each zone references a sample and owns key/velocity ranges, root, finite
fine tuning/gain, region and optional loop/crossfade. Preserve authored zone
order. The initial explicit selection law is FirstMatch, including overlapping
inclusive ranges; an empty map or unmatched key/velocity selects nothing.

Implement memory-only canonical asset validation under the accepted FORMAT PCM
header/finite-bit law so reference validation uses verified bytes, not caller
assertions about a sample's shape. This is a provisional Project I/O component
outside ProjectDocument, like the separate authoring capability. It is not a
ZIP/file reader, trusted streaming/decode-budget policy or prepared DSP cache.
The 10D reader must admit external storage before constructing these in-memory
objects. Canonical sample positions/counts use fixed-width source-relative units,
never runtime sample time or platform usize identity.

Falsifiers: digest depends on path or prepared audio; PCM header/length/finite
checks accept invalid bytes or erase signed zero; missing/wrong-encoding assets
resolve; equal bytes merge distinct sample entities; zero/inverted/out-of-bounds
regions or loops survive full section validation; crossfade duration is silently
dropped or activated without qualification; unknown/missing/
duplicate fields or clamped persisted velocity survive decoding; a copied or
reordered map retargets a zone; a second zone requires another model; an error
partly changes the validated asset store. The initial Sound Core one-zone and
direction/crossfade limitations remain explicit consumer refusals, not schema
removals or a claim of qualified multisample rendering.

The new hashing dependency and persistence/identity scope require the complete
repository gate plus an independent uncommitted review before commit. Root
ProjectDocument, exhaustive copy/import traversal and Sound Core preparation
remain full-phase requirements after this component.

### S003 review repairs and fidelity boundaries

The native JSON numeric boundary classifies original number text against exact
decimal zero and one before any floating-point conversion. Coefficient/exponent
inspection rejects out-of-range decimals even when f64 parsing would round them
to a bound, and nonzero inputs that underflow to binary32 zero refuse. It uses
the already available RawValue capability through a direct serde_json dependency;
no arbitrary-precision arithmetic or new native envelope is introduced. Normal
in-range binary32 rounding is explicit; exact decimal-to-f32 equality is not required (it would reject the
serializer's own shortest decimals such as `0.1`). Unit values canonicalize
signed zero to positive zero as declared domain behavior. PCM remains bit
preserving. SampleVelocity is a distinct type from generic normalized controls.
Interior decimals convert directly to f32 after exact bounds classification,
avoiding double rounding through f64. Nonzero magnitude must remain nonzero at
storage precision; otherwise it refuses. Rounding to another nonzero binary32
value, including one, uses the declared nearest representation.
Zone gain/fine-tuning retain every finite binary32 bit, including signed zero;
their authored equality compares those bits rather than collapsing the signs.
Native readers must pass original JSON text through this validation; an earlier
lossy `Value`/f64 conversion cannot recover discarded decimal digits. Root schema
decoding must preserve raw scalar access, including through enum/field dispatch.
This is an explicit first-consumer obligation for 10A root integration and 10D,
not a qualification of the still-unimplemented native reader or service adapters.

Single-asset immutable leases survive store replacement independently of a
whole-store clone. Batch admission stages a new store and returns it only when
every insertion succeeds; Application must commit its document/allocation
candidate together with that store under a revision check. Debug output reports
asset metadata/counts rather than dumping byte payloads. PCM construction takes
frame-major interleaved samples; shape/count cannot identify planar data.

Source inspection after review found `synth_sampler/src/library.rs`'s
`update_loop_region` test storing a 64-frame crossfade on a 60-frame loop.
`LoopRegion.crossfade` is stored metadata with no playback reader in the current
sampler. The initial invented fit-within-loop constraint was therefore removed:
crossfade is an authored source-frame duration, not a read offset. Region and
loop endpoints remain bounded by their source and playback region. Preserve the
crossfade value in library defaults and explicit zone intent; a future consumer
must qualify a nonzero zone crossfade before activation. V1 conversion must
retain metadata and separately qualify the zone execution intent; it cannot
silently turn previously unused metadata into a new audible effect. This is
source evidence and a storage regression, not executed crossfade parity.

## P10A-S003 verification — 2026-10-21

The final repaired code passed all 27 commands of the complete repository gate
and capability checks, with zero compiler warnings. Actual command results are
saved in [sampling quality results](reviews/phase-10a-sampling-quality-results.json).
The project crate now runs 50 tests and four compile-fail doctests; S003 adds
19 runnable tests and one compile-fail test. The numeric oracle checks 6,003
exact decimal-bound classifications against integer arithmetic. An additional
midpoint regression distinguishes direct binary32 rounding from double rounding.

Fresh read-only Claude review identified lease/admission claims, premature
numeric rounding, signed-zero equality and source-fidelity boundaries. Repairs
were followed by focused rereads. The fourth invocation found no consequential
defects in the final direct-f32 repair. All four readers exited zero, used only
Read/Grep/Glob, disabled slash commands and empty strict MCP configuration, and
did not delegate. No review waiver was used. Source and tests received author
diff review as well.

This completes the S003 component, not Phase 10A. ProjectDocument, global
reference traversal/copy, the saved Note Grid lowerer and full Sound identity
bridge remain required. Asset verification is memory-only; no native ZIP reader,
source-admission budget or new crossfade DSP qualification is claimed.

## P10A-S004 frame — document ownership, targets and candidate publication

Apply accepted STATE-INV-004 and APP-INV-001 to the older living master plan
before implementing the root. This is reconciliation with the reviewed 0B
contract, not a successor ownership choice or rendering qualification. Update
10A's work/exit, 10D's converter mapping, the target partitions, the track/mixer
architecture and the GUI/risk guidance together. Completed Phase 8 evidence
remains scoped to its existing renderer; it is not canonical-document ownership.

The root must have one exhaustive declaration/reference traversal across owned
instrument patches/channels, typed track bindings, sample maps/zones, tuning,
patterns/placements, automation, processor graphs, mappings and EditorMetadata.
No schema-free parameter/reference bags and no conversion through lossy JSON
Value before scalar validation. Separate document validity from compile/host
admission so valid unrenderable native content stays repairable. Preserve both
track and instance mix stages plus every send. Snapshot revision is Application
lifetime state under APP; persisted source data cannot authorize a later open.

Candidate validation needs the allocation batch's prospective high-water mark
without first committing it. Add a generation-checked read-only candidate snapshot
rather than publishing allocation before content validation or reconstructing
private allocation internals through JSON. A stale, foreign or failed batch must
not produce a usable candidate. A successful preview changes neither authority
nor generation and is not a reservation or commit; Application revision/instance
routing remains 10B's service boundary. The later 10A revision owner supplies the
in-memory precondition/publication primitive that routing must use.

Falsifiers: a plan clause still prescribes shared editable patches/channel per
track or persists solo/runtime voices; plan reconciliation removes the editing-
only distinction or waives fidelity; a failed candidate validation advances the
published allocation; a preview can be issued after invalidation or changes
the authority; previewing one authority with another's batch succeeds. Full
root/copy/Sound/Note Grid acceptance remains required after this staging support.

The plan reconciliation requires independent semantic review. Allocation staging
is identity-sensitive and requires the core Rust gate plus an independent
uncommitted review before commit. A consequential contract/identity finding
blocks acceptance; optional implementation detail does not.

### S004 semantic review repairs

The initial fresh Claude read found no consequential Rust defect, but blocked
plan acceptance on a duplicate channel owner in the target tree, the Objective's
old shared-patch wording and ADR-0011's still-open conversion choice. The repaired
tree explicitly references instance-owned channels from MixerGraph. The Objective,
10A/10D work, architecture and register now follow accepted ADR-0034/STATE.
ADR-0011 had no authored record: its registered question is superseded by that
accepted decision, not a new unreviewed conversion choice. The two living state
ledger cells that referred to it now name owned metadata or 10D envelope work.

TrackPerformanceMix.Volume and Source.Channel.Volume are separately shown in
relative automation examples and GUI guidance. A source self-audit additionally
found old wording permitting unresolved references: invalid/missing required
bindings now explicitly refuse candidate publication, while valid unrenderable
native content retains the approved editing-only distinction. These ownership,
conversion and reference repairs require a focused semantic reread. The staging
code is unchanged apart from exercising the returned identity table in its tests.

A focused reread confirmed the ownership/conversion/revision repairs but found
four remaining old missing-reference clauses in the same master plan. The final
source audit and repair cover deletion policy, its conformance bullet, binder
wording and the 10D round-trip gate together. No dangling typed reference is
legalized by a diagnostic. This is a plan correction; canonical target decoding
and deletion tests are still due before their implementation consumer.

Relative source paths carry no concrete source identity. An explicitly absent
optional track binding therefore yields a compile/binding diagnostic and retains
native editing-only intent; it does not invent a missing entity or silently
retarget/clear lanes. Any concrete ID in a target or binding still requires full
kind/owner resolution. This follows the existing unassigned-track and valid-
unrenderable laws. Root target-schema conformance must test both cases, and
ordinary V1 conversion still refuses unqualified source behavior. The final
focused reread covers this distinction as well as the four deletion repairs.

The next focused read accepted the four deletion repairs and source-absence
case, but found two ambiguities introduced by that repair: a removed script
parameter key is not a missing entity ID, and the old relative Node(NodeId)
example accidentally captured a concrete graph. The final target wording now
separates entity/declared-owner resolution from current compiled-interface key
availability. ADR-0008's retained script parameter reservations, including
removed names, must persist; absent active slots diagnose without retargeting.
Closed field/key/value validation still applies. This does not claim canonical
script persistence is implemented.

Reusable clips own typed NodeBindingSlotId declarations; each placement explicitly
binds them to document nodes or permitted absence. A slot cannot capture a source
by name, ordinal equality or position. Concrete binding nodes resolve against
their actual declared document owner; absence/mismatch with the placement's
current source context is a compile diagnostic, not a second ownership census.
Missing entities/slots or contradictory explicit owners still refuse publication.
Root conformance and central copy traversal must include these declarations and
bindings before the consumer is enabled. This supplies the target frame before
building its schema; the final semantic reread is its independent consultation.

## P10A-S004 verification — 2026-10-21

The allocation candidate preview, authority-generation checks and discard path
pass three new integration tests. The project crate now runs 53 tests plus four
compile-fail doctests. The complete repository gate and capability checks pass
all 27 commands without compiler warnings. Actual commands/results are saved in
[document staging quality results](reviews/phase-10a-document-staging-quality-results.json).

Four fresh read-only Claude invocations exited zero. The initial review found
no consequential Rust defect; its three plan findings and the subsequent
missing-reference/target ambiguities were repaired with focused semantic
rereads. The final reader found no blocking defect in the semantic-key and
clip-slot repairs. All invocations performed their own reads with Read/Grep/Glob,
slash commands disabled and strict empty MCP configuration. No review waiver
was used. Complete source/test and plan diffs received author review.

Optional implementation details remain for the root schema: native-node static
key validation, the concrete script reservation-key representation (distinct
from entity allocation), and track-owned ThisTarget addressing. They are not
implemented or qualified by this framing. The first consumer must specify and
test them. No broader reviewer restart is required for those fillable details.

S004 removes the ownership contradiction and supplies the target frame/staging
primitive before root implementation. It does not implement ProjectDocument,
relative target consumers, complete copy traversal, the saved Note Grid lowerer,
or the full Sound identity/seed bridge. All remain in the full-phase matrix.

## P10A-S005 frame — canonical root and cross-section references

Implement the canonical root in the experimental project crate, without a
shipping reader/writer or engine dependency. The first root implementation
integrates owned instrument patch/channel graphs, distinct track and channel mix,
explicit shared-instance bindings, automation-only tracks, canonical sampling,
authored tuning/default selection and typed editor metadata. It remains an
unfinished 10A schema until the full musical timeline, retained native node
catalog, controller/processor graphs, script identity persistence, exhaustive V1
field map, central copy service and Sound bridge are integrated. No V1 input is
accepted or silently projected into this unfinished schema.

Use closed typed node configurations rather than schema-free parameter bags.
Native configuration grows with the retained catalog; a small initial vocabulary
is development coverage, not a new disposition for the remaining retained
modules. Semantic port/parameter keys have checked encodings; typed entity
references always resolve document-wide by kind and declared owner. Rendering
port/type/cycle/interface availability remains compiler work, not fabricated
host qualification. Explicit absolute automation targets keep track, channel,
instance trim and patch output trim distinct. Track-owned ThisTarget lanes use
an explicit optional owner binding, without inventing clip slots for a track.
Reusable clip slots and placement bindings remain the next timeline integration.

Validate one global declaration/reference census across every implemented root
section and canonical asset closure before constructing ProjectDocument. A
candidate is separately deserializable; an invalid candidate is never a validated
document. The root keeps original JSON scalar validation paths: no internally
buffered enum or Value conversion around normalized values. Unordered pools are
canonicalized; user-authored instrument/track/chain/layout order is preserved.
Application instance/revision authority and immutable asset storage remain
outside the persisted document. No engine/GUI snapshot participates in encoding.

Falsifiers: a duplicate ordinal across tuning/sampling/instrument/editor sections
passes; a focus/target/send/sidechain/layout reference resolves by name or wrong
kind/owner; two tracks sharing an instance lose differing controls or sends;
automation-only content requires a dummy channel; decoding narrows away invalid
normalized decimal digits; separate gains/trim stages merge; a missing/corrupt
asset enters ProjectDocument; partial root coverage is reported as phase exit.
The core Rust gate plus independent uncommitted review is required before commit.
The review must cover the final root scope, with consequential reference/contract
findings blocking acceptance and optional implementation detail not blocking it.

S005 retains STATE-0062's per-instrument preview octave separately from
STATE-0008's global keyboard preference; it does not copy the latter into the
root. Source inspection also preserves all four V1 automation curve forms,
including checked exponential strength, and YAMS-compatible case-sensitive ASCII
identifier keys. The root's initial oscillator/amplifier/sampler configurations
are closed authored data, not a claim that all their settings render in V2.

### S005 review repairs and remaining consumer boundaries

The fresh Claude review after its quota reset found four defects: duplicate
same-target sends lacked an unambiguous binding identity; multiple layouts for
one graph could compete for node positions; keyed node positions were not
canonicalized; root volume/trim values admitted an unapproved signed-gain law.
The repaired root uses one send per (source track/bus, target bus), including
bypassed sends, and one layout per graph. Group membership and each direction's
exposed endpoint list reject duplicate keys while preserving authored order.
Node-position entries are an unordered node-keyed map serialized in NodeId order;
layout/group/port presentation order remains authored. There is no implicit z-order
in the positions list.

Root channel volume uses the accepted normalized domain. Other root levels/trims
are finite nonnegative LinearGain; gain/duration zero has one positive form.
Signed sampling ZoneGain remains its separately approved phase-inverting type.
FM amount and oscillator unison count now have distinct BipolarAmount and
UnisonVoiceCount types rather than reusing pan or allocator-limit concepts.

The reference corruption control now requires the actual census Missing error,
not any failure that a later structural check could hide. Sampling zone-to-sample
references additionally enter the same global walk, with section validation
still checking verified asset shapes/bounds. Root unknown/missing-field controls
and raw-decimal rejection run through nested enum paths. Topology, current
interface availability and host qualification remain compiler work; no native
runtime consumer is enabled. The focused reread must verify these consequential
repairs before commit.

The focused read accepted the send/layout ordering, numeric/type and census-test
repairs, then found one remaining group ambiguity. V1's editor load enforces
exclusive membership and filters exposed ports to members. The root now rejects
a node in more than one group of its layout, and rejects exposed endpoints whose
node is not in that group. Regression candidates use fresh group identities and
valid same-graph nodes so a different identity/owner error cannot mask either
condition. Group and port order is preserved; no first-group-wins repair occurs.

## P10A-S005 verification — 2026-10-21

The final root code passes the complete repository gate and capability checks:
27 commands, no compiler warnings. Actual results are saved in
[root quality results](reviews/phase-10a-root-quality-results.json). The project
crate runs 68 tests plus six compile-fail doctests; S005 adds 15 integration tests
and two compile-fail checks. Root serialization/validation requires neither GUI
nor engine state; the package's normal dependencies contain no engine/frontend.

The first Claude attempt exited one at its session quota without reviewing the
change. After the reported reset, a fresh read-only full review and two focused
rereads exited zero. The final group reread found no blocking defect. All readers
performed their own reads with Read/Grep/Glob only, disabled slash commands and
strict empty MCP configuration; no review waiver was used. Repairs and author
self-audits covered sends, layouts/groups, canonical node positions, normalized
channel volume, nonnegative levels, canonical gain/time zero, distinct FM/unison
newtypes and actual census-error controls. The complete gate was rerun on the
final repaired source.

An earlier configuration check linked stale local project metadata that omitted
new exports. A package-local Cargo clean followed by a full rerun passed without
source/configuration workarounds. That failed attempt is not the delivery record.
No cross-platform, native renderability, V1 conversion or phase-exit qualification
is inferred from these checks.

ProjectDocument remains an unfinished 10A schema. Next: neutral musical patterns,
reusable automation clips, explicit placement bindings and the complete timeline;
then retained catalog/processor/script fields, exhaustive V1 field mapping,
central owned/reference copy traversal, canonical revision and full Sound
identity/seed integration, including P07-R001's saved Note Grid lowering. Every
full-phase requirement in the matrix remains binding.

## P10A-S006 frame — neutral timeline and explicit placement bindings

Integrate typed clip-relative time, patterns/notes, automation clips, placements,
sections, authored transport loop, tempo/meter maps and editor row/lane intent
into the unfinished root. Retain hidden events beyond clip length. Preserve
per-note duration absence/zero, legato, glide, expression/vibrato and ornaments;
remove the approved vestigial per-note track ownership. Note Grid references,
processor graphs and their saved-input lowering remain P07-R001/S007 work before
any native event consumer is enabled; no V1 input is projected into this partial
schema and no retained processor field is silently removed by a converter.

Patterns and automation clips own globally identified node-binding slots and
relative automation lanes. Only placements contain concrete node bindings.
Every placement explicitly supplies each declared slot once, including permitted
null absence. Slots/lanes must belong to the referenced source asset; concrete
nodes resolve globally by kind/actual owner. Source absence or a different current
instrument context yields a typed unavailable binding, never a guessed new node.
Track-owned ThisTarget and reusable automation-clip ThisTarget use the automation
track's explicit optional target owner. Note patterns reject ThisTarget because
their placements cannot have that track kind. Pattern placements require an
instrument-track kind (its instance binding may be absent); automation clips may use either current
track kind. No dummy instrument/channel is created.

Keep unordered note definitions keyed by NoteId and an explicit note_order
permutation for authored simultaneous-event ordering. That order is not occurrence
identity. Preserve authored placement/lane order and stable chronological section
order (including equal-start ordering/multiplicity); canonicalize asset and binding maps
by stable IDs. A storage reorder cannot change a resolved target.
The full Sound occurrence/seed bridge and runtime source admission remain separate
full-phase obligations; this increment does not infer them from serialization.

Tempo declarations name Step or LinearPeriod explicitly under accepted ADR-0049,
not V1's logarithmic ramp law. The default precedes the first applicable change;
a change at zero overrides it without deleting the stored default. This increment
stores/validates declarations; it neither reimplements sample-time conversion nor
claims ramp rendering fidelity. Stored note ends, placement extents, ornament
figure spans and section extents use checked fixed-width arithmetic. This does not qualify absolute expanded event
times: placement/repeat offset plus note release, and signed lead-in events before
clip origin, still require the saved-event compiler's explicit boundary/fidelity
policy and checked arithmetic before any native event consumer. That consumer
must diagnose unrepresentable event times, never saturate them. Meter units/grid
counts and section lengths are positive; loop endpoints are ordered. Editor row
resolution and note voice lanes live only in EditorMetadata.

Falsifiers: a reusable source captures an instrument/track/NodeId; a binding slot
from another asset passes; a missing/foreign-typed node resolves; rebinding a track
silently retargets an old node; missing slot entries are guessed; notes/points past
length disappear; note_order duplicates/omits an owned note; numeric overflow is
saturated; runtime time/GUI caches enter authored data; partial timeline coverage
is claimed to close 10A. Run the complete repository gate and an independent
uncommitted semantic/code review before commit. Consequential ownership/timing/
fidelity contradictions block acceptance; optional implementation detail does not.

### S006 author review repair boundaries

Relative track pitch is a distinct performance target; normalized values retain
V1's -48..=48 semitone encoding. One source owns at most one lane per identical
relative target, following V1's per-target lane uniqueness. This is not a writer
precedence policy: aliases through different slots or concurrent placements may
still resolve to one target. The first automation compiler must diagnose such
conflicts under the master plan's multiple-writer rule, rather than select a
winner by traversal order. Pure target lookup does not execute writers.

Tempo shapes describe outgoing segments and reach the successor tempo; a final
LinearPeriod holds constant. The root's derived segment lookup pins baseline,
zero-time override and trailing-segment behavior without sample-time conversion.
Ornament spans use (count - 1) * max(spacing, 1) for counts above one; zero/one
hit counts are no-op intent. Stored spacing zero retains V1's minimum-one-tick
expansion meaning and is not rewritten during serialization. The saved-event
compiler must enforce strictly increasing hit onsets after curve rounding, as
well as check the anchored OnBeat figure end and signed LeadIn start. Lead-in
positions before clip zero remain authored intent whose execution and V1 truncation fidelity require P07-R001's saved-input qualification. Absolute
expanded release overflow likewise remains a compiler refusal obligation. The
schema/local extent checks alone do not establish schedulability or 10A exit.

Native ornament count retains the authored value without truncation. LIMIT-0044
in the resource-limit inventory classifies 64 hits as a node capability under
ADR-0021, not a persisted domain maximum. V1 instead caps saved counts 65..=255
to 64 during playback (`ornament_hits`); its effective span then uses 63 gaps.
The native checked span intentionally uses the raw count and is not a V1 fidelity
claim above 64. The future native compiler must refuse counts above its declared
node capability rather than truncate them. Ordinary V1 conversion must refuse
these capped-source cases until an explicit fidelity disposition is qualified;
copying the raw count and claiming equivalent playback is forbidden. No native
event consumer or converter is enabled by this storage/lookup increment.

## P10A-S006 verification — 2026-10-21

The complete post-repair gate passed all 27 commands without compiler warnings;
see the [timeline quality results](reviews/phase-10a-timeline-quality-results.json).
The project package now has 83 passing executable tests and six compile-fail
examples. Tests cover neutral shared patterns, hidden notes/points, duration
absence versus zero, complete placement binding maps, missing, wrong-kind and
foreign-owner references, two instruments reusing one pattern, no retargeting after a
track rebind, outgoing/trailing tempo declarations and editor-only lane/grid intent.

The first fresh read-only Claude review reported seven findings: missing track
pitch, impossible pattern ThisTarget, duplicate relative lane targets, overstated
extent checks, unspecified ramp direction, section length/order and missing
reference controls. The repaired implementation and frame address those findings.
The first focused reread accepted them and found a false zero-ornament-spacing
claim. The next focused reread accepted the minimum-one-tick repair and requested
an explicit above-64-hit fidelity disposition. The final documentation-focused
reread accepted the recorded native capability/conversion boundary with no
consequential defects. All four invocations exited zero, used Read/Grep/Glob with
slash commands and MCP disabled, and performed their own reviews. No review
waiver was used. The final documentation-only boundary clarification also passed
the fast documentation gate and diff checks.

S006 supplies the declared timeline data and pure semantic target/tempo-segment
lookup, not rendering, sample-time conversion, automation writer arbitration or
V1 conversion. P07-R001 still requires saved Note Grid configuration, stable
occurrences, complete expanded-time checks, bounded source admission, explicit
fidelity dispositions and saved-input lowering before a native event consumer.
Full catalog/script/controller coverage, central copy/remapping, Application
revision and logical Sound identity/seed integration also remain required. The
whole Phase 10A objective is active; this increment does not close its exit gate.

## P10A-S007 frame — saved Note Grid and event compilation

Resolve all of P07-R001 before Phase 10A exits: owned canonical Note Grid data,
explicit ordering/timing/occurrence identity, saved-input lowering, finite source
admission and explicit V1 fidelity dispositions. The retired rack is converted
into actual graph nodes/connections by a qualified converter, never persisted as
another linear rack. This work is not complete merely because graph DTOs exist.

First integrate the complete authored node vocabulary and pure off-thread graph
analysis. Root-pooled note graphs use GraphId, with NodeId/EdgeId owned by that
graph. Pattern and per-note graph references must resolve to a root-pooled graph,
not a patch/channel DSP graph. Existing typed editor layout references can address
both graph roles. Persist node descriptions/source/configuration and explicit
source-or-node terminal output; never persist VM programs, processing-order
caches or execution buffers. Node/edge pools are unordered and canonicalized by
identity. Authored lists such as chord intervals/custom arp offsets preserve order.

Edges explicitly distinguish note-stream links and Value/Gate control links.
The initial analyzer validates the retained linear stream interface plus its
modulation DAG, derives order without using declaration position and diagnoses
cycles, unsupported ports, duplicate input writers and stream fan-in/fan-out.
These are compile diagnostics on an otherwise editable document. Analyzed graph
metadata is not an admitted event source or a renderer. Inert/disconnected nodes
remain authored content; graph membership alone never implies emission.

Do not adopt V1's tick/pitch/buffer-slot fallback as native occurrence identity.
The full event compiler must carry namespace-qualified authored origin, stable
placement/note/generator identity, loop pass and a semantic per-node emission path.
Storage order and execution slots are not seed inputs. It must handle hidden
notes with active note-scope generators/lead-in ornaments, checked signed local
and absolute expanded times, release obligations and exact same-time ordering.
An absent duration is not an invented fixed gate. A saved script compilation
failure is a diagnostic, never silent pass-through.

Resource/fidelity constraints: LIMIT-0045's 7680 delay ticks and 16 repeats are
format domains. Other resource ceilings (32 graph nodes via HostProfile, 64 ornament hits, 16
ratchet subdivisions and chord/arp arrays via node contracts) remain compile/admission controls,
not truncating deserializers. V1's saturation, clamping, source rescans, inert
spines, frame-rate arps and weaker random keys each need explicit dispositions
and saved-input tests before conversion/playback claims. The existing named
refusals in the application lowerer remain until that qualification exists.

Falsifiers: a DSP graph satisfies a saved-note-graph reference; foreign nodes
satisfy graph/editor endpoints; a storage reorder changes analysis or seeds;
missing output is guessed from minimum ID; a cycle/ambiguous input is accepted
by analysis; numeric/schema errors become defaults; derived state is persisted;
a mere graph schema/analyzer is claimed to resolve P07-R001. Compile/identity/
source-admission contradictions block acceptance; optional detail does not.
Use the complete repository gate and fresh independent review before commit.

### S007 design consultation and carried consumer boundaries

The fresh read-only Claude consultation exited zero and found one immediate
analyzer defect in the proposed edge-only interpretation: V1 reads raw source,
upstream pitch configuration and the final stream without drawn edges. The model
now declares those reads. Analysis includes terminal-to-StreamOnset dependencies,
so same-tick envelope feedback is diagnosed rather than adopting V1's silent
SourceOnset fallback. Unconnected processor heads receive the seeded stream after note-scope graphs,
ornaments and per-note probability; generator heads generate independently.
RawNotes is the separate undecorated source slice read by source-context nodes.
Pattern-bound analysis records all seeded note/graph dependencies, including
hidden notes; it does not recursively execute or admit those sources. Explicit Source output bypasses the spine.
Value/Gate are currently interface labels carrying the same scalar input, as in
V1; this increment introduces no separate gate-evaluation law.

The consultation also identified the following full S007 blockers. They remain
assigned work before the saved-event consumer and Phase 10A exit, not waived:

- Choose the event owner/publication path explicitly. ADR-0060's exclusive finite
  AuthoredRuntime source cannot simply host looping arrangements beside compiled
  tracks: seek, activation and coexistence require their admitted contracts.
- Define pass-local phase, generated onset windows, tails and placement-end cuts.
  V1 playback resets pattern ticks and look-back at each pass; its freeze path
  can bake tails that playback never emits. Do not infer one from the other.
- Qualify V1's total 7680-tick look-back product cap as well as the accepted
  LIMIT-0045 field domains. A delay of 7680 with 16 repeats is valid stored data,
  but V1 emits at most one echo through that window. Delay/ratchet also stop below
  gain 1/127. Their native law and converter disposition need explicit tests.
- Include LIMIT-0043's 128-event tick buffer, LIMIT-0046's depth-two look-back and
  LIMIT-0048's 960-tick stream-envelope window in non-dropping admission. V1 drops,
  shortens or falls back under those bounds. Single-note graph context disables
  look-back, changes the envelope source and leaves a shortened dry ratchet;
  pattern and single-note use of one pooled graph need separate qualification.
- Specify random draw domains independently of occurrence identity. V1 graph
  ProbabilityGate repeats its mask across loop passes while per-note probability
  rerolls. V1 patterns share graph draws between placements, and rack migration
  precompensates Humanize's host salt. Raw slot-based keys cannot be native seeds;
  changing these behaviors cannot be described as V1 random-stream fidelity.
- Handle rack+graph shadowing, dangling graph fallback, last-file duplicate Value
  writers, cyclic-graph pass-through and migration truncation after 32 stages.
  Native references are strict and analysis never imports those fallbacks. A
  qualified converter must diagnose/refuse or explicitly account for them.

Native ArpOctaves validates 1..=4 and normalized settings validate exact 0..=1;
V1 values outside those domains need conversion dispositions rather than
permissive native decoding. Examples of explicit intrinsic aliases include: ArpRate Ticks(0)
means minimum one tick, MilliHertz(0) means minimum one millihertz, and Euclidean
pulses saturate at the number of steps (zero steps is silent). The stored raw
values are retained. These named node laws do not license platform-capacity
truncation. Only a millihertz arpeggiator declares a tempo read. Script
source/reservation/interface preparation and actual transformed event production
remain full-phase work. The current
analyzer neither executes scripts nor certifies source capacity, timing, random
fidelity or playback. It operates only on a validated immutable document and
explicit analysis budgets; its result is derived metadata, never persisted data.


### S007 uncommitted review repairs

The independent uncommitted review identified a cross-role hole introduced by
sharing NodeId across graph kinds. The central reference walk now classifies
DSP nodes and enforces that role for existing absolute Node targets and placement
node bindings. Note Grid nodes cannot masquerade as DSP targets; another DSP
owner can still produce the explicit contextual unavailable result under S006.
Editor endpoints retain exact graph ownership in both directions.

Analysis distinguishes SeededNotes from RawNotes and records pattern-bound
per-note graph dependencies without filtering hidden notes. It declares Tempo
only for millihertz arpeggiators. An explicit node output must be terminal on
the note-stream axis; selecting a node with a stream successor is an analysis
error, not a silent output tap. Ratchet figure spans are checked, node-owned
configuration errors name the node, and bounded integer range errors include
the rejected value.
The node boundary decodes RawValue directly so adding context does not round
normalized decimals through f64 before validation.

LIMIT-0050's 64 Step-LFO entries and 64 script-note inputs are additional node
capacities for the future compiler. V1 ignores Step-LFO entries past 64; native
storage retains the full vector and requires an explicit source-cap/fidelity
refusal or qualified disposition instead of claiming identical playback. The
new topology/role/port tests do not qualify those future execution capacities.

## P10A-S007 first implementation verification — 2026-10-21

The saved graph model, role-aware reference validation and off-thread analysis
passed the complete repository gate after repairs: all 27 commands succeeded
without compiler warnings; see the [model quality results](reviews/phase-10a-note-grid-model-quality-results.json).
The project package has 96 executable tests and six compile-fail examples. The
new cases cover all twelve authored node kinds, exact decoding through the root,
seeded versus raw source dependencies, hidden note links, implicit feedback,
terminal selection, every declared port refusal, both editor ownership directions,
DSP target roles and node-aware diagnostics with rejected bounded integer values.
These witnesses establish
model/analysis behavior, not transformed-event or rendering fidelity.

The fresh Claude design consultation found the implicit-read problem and the
consumer-boundary blockers recorded above. A separate fresh uncommitted review
found the DSP/Note role hole, seeded/raw conflation, tempo-read overstatement,
alias wording, output taps, ratchet spans/diagnostics, missing LIMIT-0050 coverage,
missing negative controls and stale status claims. Repairs and their focused
reread closed every blocking finding. The reread reported no blocking defect and
three non-blocking improvements: qualify the alias list as examples, narrow the
range-value claim to bounded integers, and pin the original decimal through the
root node decoder. Those received author audit and the final regression/full gate;
they change no reviewed production contract and require no further broad review.
All three Claude invocations exited zero, used only Read/Grep/Glob with slash
commands/MCP disabled and did not delegate. No independent-review waiver was used.

This is the first implementation within S007, not completion of S007 or P07-R001.
The full saved-event compiler, runtime/publication owner, occurrence/seed domains,
pass/window/release rules, non-dropping source admission and saved-input fidelity
qualification remain required before its consumer or Phase 10A exit. The existing
application lowerer refusals stay in force. Remaining catalog/script/controller
coverage, exhaustive V1 field mapping, central copy/remapping, Application revision
and full logical Sound identity integration also remain full-goal obligations.

## P10A-S008 frame — exact compiled note references

S007's saved-event compiler needs an output path that releases the exact logical
note it emitted. The current compiled payload addresses releases/expression by
(node slot, key), newest first. Two equal-key notes with crossing release times
cannot be lowered faithfully through that interface. This is an observed adapter
boundary, not permission to map native identity to pitch or execution position.

Proposed implementation: add an explicitly identified compiled-input API with
opaque transient note references, alongside the existing keyed-input API. All
note-on/off/bend/expression operations on the new input carry the reference.
References are distinct from project IDs, runtime minted NoteIdentity and PRNG
seed identity. The native compiler retains its full namespace-qualified logical
origin and emission path; an off-thread map assigns transient input references.
Never compact the logical origin into the transient reference or use that
reference as a seed. Duplicate on references, foreign/mismatched references,
release-before-on and updates to unrelated notes refuse before minter mutation.

Use one internal pairing/stealing/lifetime authority for both input APIs, not a
second hand-written copy. SameNote/Oldest victim selection remains by the current
policy; an exact release/update addresses its own note, including stolen-note
bookkeeping and displaced fade tails. Equal-key crossing lifetimes must release
the requested occurrence rather than the newest one. An input reference cannot
alias a replacement occurrence after its source has ended or been stolen.

The added path must use ordinary compiled-producer admission and publication,
with Compiled provenance. It is not ADR-0060's exclusive AuthoredRuntime source.
Admission, stamping preflight/commit, history/suffix/activation and repeating-loop
walks must either implement exact references coherently or refuse an explicitly
unsupported new operation before mutation. No callback allocations, second
publication arbiter or unadmitted stream is introduced. The saved-event consumer
remains disabled until its full timing, identity, capacity and fidelity proof.

The existing v2-lowering feature links an experimental engine into a shipping
target. Its existing public keyed API and current SOUND behavior therefore stay
unchanged in this additive proposal. No persisted/wire/protocol/manifest break or
unsafe code is authorized by this frame. If an unavoidable public break is found,
prepare a concrete isolated proposal instead of applying that break to the active
worktree. Do not hide a breaking change behind an optional default or key fallback.

Falsifiers: off A ends overlapping equal-key B; a stolen source's later expression
updates its successor; the preflight uses a different pairing rule than commit;
activation or loop replay drops/reinterprets the reference; two independent
input sources alias; global/local reference exhaustion wraps; a native source
bypasses the compiled share; source labels enter seed inputs; existing keyed
consumers or their contract change. The complete repository gate, evidence gate
and independent review cover any implementation before commit. This is a
prerequisite of the full S007 compiler, not an alternative completion criterion.

### S007 logical occurrence implementation frame

Implement the full logical source value needed by the exact-input bridge before
choosing any compact input reference. It retains project namespace, stable
placement/pattern and source-note or generator identity, distinct placement and
transport pass coordinates, and an ordered semantic emission path. Generator
identity includes its bound host and signed local trigger; node emission steps
include host, node, operation role and a typed emission ordinal. Arpeggiator roles
add the actual output step tick as a signed coordinate, not the input-note onset.
Other branch identities have no redundant caller-supplied timestamp.
These are semantic coordinates, never a vector storage index or voice slot.

Factories operate on a validated document and verify placement/pattern ownership,
source note membership, generator kind and graph binding, and the host/kind of
emission steps. A note-scoped step belongs to the originating note; pattern steps
belong to its placed pattern. The source value is derived compiler metadata,
not Serialize/Deserialize project data, a minted runtime identity, a PRNG seed or
proof that an event is eligible, schedulable or admitted. No event-time or seed
law is inferred merely from constructing it. Full event lowering and admission
remain required within S007 and before 10A exit.

Falsifiers: equal ordinals in different namespaces compare as one source; two
placed/repeated/generated origins alias; source ownership is guessed by name or
position; a foreign graph/host can append an emission; namespace or logical path
is reduced to a hash/compact label; storage reorder changes the value. Test those
negative controls and preserve no-serialization as a compile-fail boundary. Use
the full delivery gate and fresh independent uncommitted semantic/code review.

### S008 design consultation and selected additive route

The read-only Claude consultation exited zero. It confirmed ordinary Compiled
admission/publication can carry exact notes because references resolve off-thread,
but identified four blocking constraints. Resolve them in the implementation:

1. Keep the existing exhaustive public payload/error enums and keyed event sizes
   unchanged. Select a separate exact public input/admitted type family over a
   crate-private shared representation/authority. Add exact preparation entry
   points, never variants/fields to the old public family or a lossy conversion.
2. Validate issuer/reference uniqueness, on-before-release/update and consistent
   slot/key over the complete exact artifact at admission, before splitting it
   into history/suffix/loop intervals. Policy-aware tail handling must agree with
   commit, including fade displacement and stolen-reference accounting.
3. At exact activation, a release/update whose source was cut at the boundary
   must not become a whole-slot gate-zero that silences a new suffix occurrence.
   Omit the already-cut source event or refuse the operation before mutation.
4. Existing mixed structural-continuation witnesses are keyed. Exact input must
   not enter them without a reference-structure bijection proof. No conversion
   to keyed input or payload-only continuity comparison is permitted.

The first engine implementation must provide whole-artifact exact admission,
ordinary exclusive compiled stamping/scheduling and end-to-end rendering with
exact same-key pairing, expressions, steals and tails. Reuse the internal
OpenNotes lifecycle authority by carrying address in its predicate, not tag T.
One admitted artifact has one addressing family. Its source issuer owns checked,
non-reused references; the merged native stream builder owns assignment for all
tracks/placements. References are labels that each replay binds to fresh runtime
occurrences, not persisted or seed identities.

Exact activation/loop counterparts may be implemented only with the constraints
above; any unavailable operation is excluded by the exact type family or refused
before mutation, never passed through keyed walkers. Existing mixed/continuation
entry points accept keyed artifacts only and receive no exact conversion. Source
and operation capability limits must be explicit before a native consumer. This
increment cannot claim S007's loop/seed/publication question resolved by input
addressing alone. Pass-varying probability requires finite pass unrolling or a
separately admitted dynamic source; repeating a fixed compiled template is not a
reroll. Preserve all existing keyed behavior and account exact storage separately.


#### Logical occurrence review repairs

The independent read identified unsigned derived ticks, ambiguity between raw and
ornament-main names, an ambiguous arpeggiator tick and an unstated Script case.
Derived generator triggers and arpeggiator output steps now use signed i128 local
ticks. Chord/echo/ratchet/ornament branches are named by semantic role/ordinal,
without a separately supplied timestamp. Actual event timing belongs to the
compiled note record and remains a checked lowering obligation. An arpeggiator
step tick is the produced step's tick, so successive outputs of one held source
cannot reuse its input onset as the step coordinate.

An ornament's main hit normalizes to the incoming source identity: LeadIn's last
hit or OnBeat's first. Grace hits add their own branch. Existing prefixes that
become a main-hit alias under an edited snapshot are rejected as noncanonical.
There is one stored value for the main source, not both a plain and decorated
name. This metadata is a structural source description, not a computation of
eligibility or a canonicalization of physically equal audio. Qualified event
lowering must construct one note record and carry its identity to both on/off
edges; the bridge must not independently reconstruct a release name from time,
pitch or an alternative derivation.

The path records creation/retiming, not processing history. Scale quantization,
probability filtering, Humanize and the retained one-to-one Note Script transform
preserve the incoming occurrence on kept events; dropped events emit nothing.
V1 NoteScriptTransform mutates or drops one input through NoteOutputs pitch,
velocity and duration, without an emit/onset output. Its transformed note can
therefore keep its complete logical identity without inventing a Script emission
role. Actual script compilation/evaluation and its seed law remain S007 work.

### S008 implementation and review repairs

The additive `schedule::exact` family uses issuer-scoped, non-reused transient
references on note edges. Whole-artifact admission checks reference uniqueness,
ownership, slot/key consistency and lifecycle before ordinary compiled
preparation. The shared OpenNotes address predicate carries the reference;
stealing policy still selects by its existing slot/key/order rules. References
are discarded during stamping and do not enter renderer payloads or seeds.
Existing keyed public payload/error enums and event sizes are unchanged.

Supported operations in this increment are exact admission and exclusive compiled
preparation/rendering at an anchor before or at the first event. Exact activation,
seek, loops, mixed continuation and offline owners are excluded by the distinct
input type. They are not obtained by converting exact input to keyed input.
No prepared-byte owner accepts this family yet. These are implementation limits,
not waivers of S007's saved compiler, pass, seed or source-admission obligations.

Claude authored the initial engine implementation. A fresh Codex reader found
two consequential defects: an accepted displaced-tail update rendered after its
release, and absolute plan coordinates could overflow an otherwise representable
placement. Codex authored focused repairs: updates after the authored release
are refused even while the displaced voice remains reserved; the admission walk
uses distances from the first plan event, with actual engine-clock overflow
checked during preparation. Regression tests cover both refused late updates
and high-coordinate audio equivalence/failed-placement rollback.

The original logical-occurrence review was by a fresh Claude reader. Its focused
reread could not run because Claude reached its session limit. Gemini was tried
as another model family but authentication returned `UNSUPPORTED_CLIENT` before
review. Fresh Codex readers therefore perform the AGENTS.md approved same-family
waiver reads for the occurrence repairs and Codex-authored engine repairs. These
are recorded as waivers, not independent reviews or phase-exit acceptance. The
initial Claude-authored engine scope received its separate independent Codex read.

### S007 occurrence / S008 verification — 2026-10-21

The repaired source passed all 27 commands of the complete repository gate with
zero compiler warnings; see the [occurrence and exact-input quality results](reviews/phase-10a-exact-note-quality-results.json).
The project package has 103 passing runnable tests and seven passing compile-fail
doctests. The engine library has 1,031 passing tests and one existing ignored
test, including twelve exact-input tests. The two focused repair reads and the
work-log read exited zero without remaining actionable findings, under the
same-family waivers recorded above.

This completes the logical-occurrence and first exact-input increments. It does
not close S007/P07-R001 or Phase 10A. Saved graph execution/lowering, full logical
Sound Core identity and random-domain integration, finite source qualification,
the remaining canonical catalog and central copy/remapping remain required.

### S007 authored-source preparation frame

The next compiler stage prepares immutable raw and ornament-expanded source
records for one placed pattern/pass. It retains full logical provenance, signed
local onset, authored absent/zero duration, per-note graph binding, glide and
expression intent. It visits every note in authored tie order, including hidden
notes. Sorting expanded onsets is stable; storage order is never source identity.
This is input material for note-scope/pattern processing, not an eligible event
window, probability decision, admitted source or saved-input playback consumer.

Use a caller-supplied total record capacity and the retained 64-hit ornament
compile ceiling. Count raw plus expanded records before expansion; refuse rather
than truncate or publish partial output. Zero/one-hit ornaments remain no-ops;
zero spacing means one tick. Main hits preserve source identity and expression;
graces have their own ordinal branch, no legato/glide/expression, and a minimum
one-tick gate. Preserve negative lead-ins for later window qualification.

Native onset curves use exact positive rational nearest rounding (ties upward),
then strict increasing spacing with both endpoints pinned. This deliberately
avoids V1's binary64 rounding at large spans; it is not a V1 bitwise-fidelity
claim. Grace durations use exact floor of gap times the authored binary32 gate.
Velocity ramps retain V1's binary32 0.35-to-1 law. Grace pitch offsets use nearest
integral semitones (ties away from zero); an out-of-MIDI result refuses with the
source note ID instead of V1's silent skip. Converter dispositions for these
differences remain required. No persisted meaning or existing consumer changes.

Falsifiers: hidden/grace sources disappear before graph/window processing; main
identity differs from its source; unsigned wrapping occurs near zero; None
becomes a fixed duration; large-span endpoints or gate products round through
floating point; a failed budget changes the document; storage reordering changes
sources. Verify these against actual prepared records. Independent uncommitted
review and the core Rust/evidence gate remain required before delivery.

### S007 authored-source preparation verification — 2026-10-21

`note_sources` implements the preparation frame above. Nine new integration tests
cover signed/hidden material and pending graph/expression intent, stable authored
ties, capacity refusal without mutation, large-span exact timing, no-op/zero
spacing and strict curves, out-of-range pitch refusal, gate extremes/subnormals,
velocity ramps and fractional semitone rounding. The project package now has
112 passing runnable tests and seven passing compile-fail doctests.

All 27 commands of the complete repository gate passed without compiler
warnings; see the [source preparation quality results](reviews/phase-10a-note-sources-quality-results.json).
Formatting, workspace Clippy and workspace tests were rerun after the last
test-only addition. A fresh read-only Codex review exited zero without
consequential findings. This is an AGENTS.md same-family review waiver: Claude
remained unavailable before its session reset and Gemini authentication had
rejected the installed client, as recorded in S008. It is not a qualifying
different-family review or phase-exit acceptance.

This prepares source material only. Note-scope execution, probability/random
domains, pattern processors, placement/pass window and cut laws, Sound Core
lowering/admission and explicit converter fidelity qualification remain S007
work. Existing application refusals remain; Phase 10A is active.

### S007 deterministic transform execution frame

Execute ScaleQuantize, Chord, Delay and Ratchet over the prepared finite source
records, first through each note's bound graph and then the pattern graph.
Analyze the complete graph, but execute only its explicit stream spine. Active
unimplemented processors/generators refuse preparation by graph/node; disconnected
content is retained without being executed. This is transform material, not an
eligible playback window or admitted event stream. Keep the original prepared
raw/ornament material alongside it: probability, expression execution, generators,
control inputs, scripts and pass/window/cut qualification are still unfinished.

Use distinct typed budgets for source preparation, maximum material records in
any intermediate/merged stage, and work charged for input visits and emitted
records. These are finite preparation controls, not renderer bytes or CPU-time
claims. Refuse overflow/capacity with no partial result. Validate active node
capacities even on empty input: eight chord intervals and sixteen ratchet hits,
never truncation. Native graphs may still be edited outside those capacities.
Bound source preparation before caching programs for distinct note-graph hosts;
an undersized source budget must not first allocate a program for every note.

Preserve full logical occurrence through quantization and dry delay/no-op nodes.
Name chord branches by authored interval ordinal even when strumming sorts them;
name echoes/retriggers by their semantic ordinal and graph host. Chord strum
orders pitches up/down, preserving authored order on equal pitches. Stable onset
sorts retain incoming-note then emitted-branch order for equal times. Note scope
always precedes pattern scope. These are source-note orders, not final on/off
edge ordering. Check signed onset addition; retain absent durations except where
Ratchet explicitly replaces the gate with finite subdivisions.

Native transforms consume their actual upstream records, including ornaments,
instead of V1's strum/source rescans and timing-prefix replay. Scale quantization
finds the nearest valid MIDI member with ties upward, including beyond V1's
six-semitone edge search; an empty mask passes through. Chord out-of-range tones
refuse rather than silently disappear; an empty chord intentionally emits none.
Delay emits dry plus every configured echo (zero delay is a no-op), including
zero/sub-MIDI-step velocity and the full delay-times-repeat product. Ratchet
zero step or count zero/one is a no-op; otherwise its first subdivision retains
an explicit zero gate, later hits stop at the source's finite end and the final
hit is clipped to the remaining duration. An indefinite source yields the stated
finite count of step-length retriggers. Velocity decay uses repeated binary32
multiplication without V1's 1/127 cutoff. These explicit native laws require
converter dispositions, not a claim of V1 fidelity. No shipping consumer changes.

The existing analyzer conservatively retains strum's and Arpeggiator's legacy
RawNotes and UpstreamPitchView declarations. The native executors use spine
ordering and actual incoming records, not those
declared sources as an execution recipe. Reconcile the declarations with the
selected full native compiler before source-admission/consumer qualification.

Falsifiers: topology/declaration reorder changes output; scopes alias or reverse;
an unsupported active node silently passes; nested delays hit V1's depth/product
caps; same-key branches alias; a budget failure returns a truncated prefix;
duration absence becomes an unrelated default; an inactive node runs. Inspect
actual note records and occurrence paths. Run the complete repository gate and a
fresh independent uncommitted review (or the explicit AGENTS.md waiver).

### S007 deterministic transform verification — 2026-10-21

`note_transforms` executes the four specified deterministic stages over complete
source material in note scope and then pattern scope. Ten new integration tests
cover edge-derived ordering, shared-graph host identities, ornament strum and
authored tone ordinals, scale ties/MIDI edges, three nested full-reach delays,
ratchet finite/zero/indefinite gates, active unsupported/fan-out refusal, merged
material/work budgets, source bypass/no-ops and large signed local offsets.
The project package has 122 passing runnable tests and seven passing compile-fail
doctests.

Author self-audit found program caching preceded source capacity checks. The
repair bounds source material before caching distinct graph programs, while
retaining active-program preflight before any transform execution. Its focused
reread and the original uncommitted review exited zero without consequential
findings. Both use the AGENTS.md same-family waiver: Claude remained unavailable
before its 23:50 session reset and Gemini rejected the installed client, as
recorded in S008. These are not qualifying different-family phase-exit reviews.

The repaired code passed all 27 commands of the complete repository gate without
compiler warnings; see the [transform quality results](reviews/phase-10a-note-transforms-quality-results.json).
This is unfiltered transform material, not full saved-input lowering or a
playback/admission claim. The other eight node kinds, random/probability and
expression laws, pass/window/cut and final edge ordering, source admission,
conservative analyzer-read reconciliation and converter fidelity qualification
remain required before S007/P07-R001 or Phase 10A exit.

### S007 native note-random profile and seeded transforms frame

Add a separate seeded preparation API/type/error family; preserve the existing
four-stage API, exhaustive error enum, limits and its unfiltered behavior. Require
an explicit project seed (including valid zero); missing is a diagnostic, never
an implicit default. The new entry executes Humanize and unmodulated
ProbabilityGate as well as the four deterministic stages, and per-note authored
probability gates each entire articulation before its note-scope graph. Preflight
still validates installed active programs even if probability would reject all
input. Connected probability controls remain explicitly unsupported until their
actual scalar evaluators are implemented; never ignore an edge.

For per-occurrence domains 1–4, the native note-random v1 input is prefix/domain
tagged and fixed-width big-endian: project seed and all 128 namespace bits;
placement/pattern IDs; a
pass-policy tag and both u64 passes when included; complete authored/generated
origin; every tagged emission-path step and its typed coordinates; then optional
node host/ID/local seed. A terminated sequence frames the path. SHA-256 mixes the
complete input and its first 24 bits give an exact binary32 draw in [0,1).
Digests/draws are randomness only, never compact identity or serialized state.
No pitch, current velocity, storage index, declaration/tie order, mutable PRNG
counter or transient engine note reference enters the input.

Use distinct domains for per-note probability, graph probability, Humanize
velocity and Humanize duration. Per-note probability includes both pass counters
and gates all ornament/emission descendants of that authored note together.
Graph probability and Humanize omit both counters deliberately, repeating their
mask/feel across passes. They include placement identity, unlike V1's shared
pattern-placement draws. All these per-occurrence processor draws include their
host, node ID and local seed plus the full incoming source/emission path. Threshold/range edits
reuse their draws. V1's tick/pitch/slot keys and rack seed precompensation are not
native fidelity claims. Converter dispositions remain required.

Humanize has separate velocity/duration draws. Velocity saturation to [0,1]
is an explicit intrinsic law. Duration uses exact nearest integer multiplication
by the computed binary32 factor, ties upward; retain None and explicit zero,
give positive gates a minimum one tick, and refuse u64 overflow instead of V1's
rounded/saturating duration cast. Zero amounts preserve values. Probability has
exact 0/1 boundaries; intentional rejected records are counted separately from
resource refusals. Existing material/work/source limits still apply.

Falsifiers: distinct full-width inputs alias through omitted framing fields;
storage reorder changes draws; graph masks change merely on pass advance;
per-note masks cannot reroll; amount/threshold edits reseed; velocity and duration
share a draw; a control edge is ignored; missing seed means zero; a large gate
saturates silently; an existing four-stage result or error changes. Pin a golden
byte-profile vector and inspect actual prepared notes and rejection counts.
Run the complete repository gate and a fresh independent review or its explicitly
documented AGENTS.md waiver. This does not close the full Sound Core node-seed
bridge, all Note Grid execution, saved-input source admission or Phase 10A.

### S007 note-random / seeded transform verification — 2026-10-21

The separate seeded API implements the declared native profile, Humanize,
unmodulated ProbabilityGate and whole-articulation per-note probability. Existing
four-stage preparation remains unfiltered with its original public types/errors
and work behavior. Source and active-program budget checks still precede
execution; connected probability controls refuse explicitly.

Five new unit tests pin the byte profile, full-width field participation,
pass/domain policies, exact draw endpoints and checked duration products. The
golden SHA-256 vector is
`4abc1494c728d7fe4fea44874586e6733729756df3e8749bea0a4e8f5582d86c`, independently
encoded with Python hashlib/struct. Eight integration tests cover explicit
missing/zero seeds, coincident same-key tie reorder, pass invariance/reroll,
independent velocity/duration domains, articulation-wide filtering and counted
rejections, threshold nesting, connected-control refusal, placement variation
and nonmutating large-duration overflow. The project package has 135 passing
runnable tests and seven passing compile-fail doctests.

All 27 commands of the complete repository gate passed without compiler
warnings; see the [note-random quality results](reviews/phase-10a-note-random-quality-results.json).
Formatting, workspace Clippy and workspace tests were rerun after strengthening
the coincident-note tie test. The fresh uncommitted review exited zero without
consequential findings, using the AGENTS.md same-family waiver: Claude remained
unavailable before its 23:50 session reset and Gemini rejected the installed
client. This is not a qualifying different-family phase-exit review.

These builtin draw domains do not replace ADR-0060's Note VM seed contract.
Script/state identity and the full Sound Core logical-node seed bridge remain
required, together with the remaining six node kinds, scalar-control execution,
other expression laws, pass/window/cut and final-edge lowering, source admission,
converter dispositions and the rest of the Phase 10A model/copy obligations.

### S007 scalar-control execution frame

Add a controlled seeded preparation entry point with a separate error family;
preserve existing entry points, error enums and their accepted behavior. Execute
connected NoteLfo, StepLfo and SourceOnset Envelope sources at each receiving
ProbabilityGate input record's actual signed local onset. Value/Gate are the
same normalized scalar interface and a connection overrides the configured
threshold. Prepare only control sources reaching an executed spine; retain
inactive content without evaluating it. Refuse active step tables above 64
entries, never truncate. Source and graph budgets precede cached preparation;
each scalar sample is charged as a work visit. These are still finite transform
materials, not window/source admission or a shipping consumer.

StepLfo uses Euclidean floor division/modulo for negative ticks, empty tables
produce zero and zero step length freezes the first entry. LFO period zero
freezes phase; authored phase one aliases zero consistently. Compute signed tick
remainder and phase-wrap/square-half decisions exactly before continuous-shape
floating evaluation. This avoids large-tick rounding wrapping the end of a
cycle prematurely. Use pinned libm sine and binary64 intermediate waveform
arithmetic, then round the computed normalized output to binary32. Wrapped tiny
phases and triangle end distances retain their accurate complements without
subtractive cancellation. Saturate computed floating roundoff at the waveform's
mathematical [0,1] bounds. Computed underflow is
ordinary waveform rounding, not permissive external-input decoding.

SourceOnset envelopes use sorted raw authored onsets: all notes for pattern
scope and only the owning raw note for note scope, including hidden and
probability-rejected authored notes. Ornaments/echoes do not become raw triggers.
Before the first trigger the level is zero; latest onset retriggers; positive
attack/decay spans retain their complete range, without the legacy stream scan.
Both spans zero are silent; zero decay has a peak at exactly attack end.
StreamOnset feedback remains an analysis-cycle refusal, never a SourceOnset
fallback. No independent non-feedback scalar consumer is introduced. Script scalar
inputs remain pending with Script execution.

Falsifiers: a control edge is ignored; samples use the original onset after
retiming; signed or huge ticks wrap incorrectly; source contexts leak between
notes; ornaments retrigger raw envelopes; long tails are shortened to 960 ticks;
inactive oversized tables refuse; active tables silently truncate; budgets
permit uncharged evaluations; a cycle degrades to pass-through. Verify actual
prepared notes and pure scalar boundary vectors. Native signed/full-range and
waveform precision differences need converter dispositions, not inferred V1
fidelity. Run the complete gate and independent review or its recorded waiver.

### S007 scalar-control verification — 2026-10-21

The controlled seeded entry point implements the frame above, with a separate
error family and active control-source cache. Earlier entry points retain their
explicit control refusal. Four new unit tests cover waveform quarter points,
signed/frozen clocks, exact huge wrap/half decisions, tiny phase/complement
survival, step-table laws and complete source-envelope tails/zero cases. Eight
integration tests cover actual retimed threshold sampling, Value/Gate override,
pattern versus note raw scope, probability-rejected raw triggers, active/inactive
step capacity, charged work/refusal, cycle diagnosis and negative ornaments.
The project package has 147 passing runnable tests and seven passing compile-fail
doctests.

All 27 commands of the complete repository gate passed without compiler
warnings; see the [scalar-control quality results](reviews/phase-10a-note-controls-quality-results.json).
The fresh uncommitted review exited zero without consequential findings. This
uses the AGENTS.md same-family waiver: Claude remained unavailable before its
23:50 session reset and Gemini rejected the installed client, as recorded in
S008. It is not a qualifying different-family phase-exit review.

SourceOnset Envelope is executable; StreamOnset feedback is diagnosed as the
declared analysis cycle and never replaced with raw-source behavior. No separate
scalar observation or Script consumer is claimed. Arpeggiator, Euclidean and
Script execution, other expression laws, full Sound Core identity/seed bridging,
pass/window/cut and final-edge lowering, source admission, converter fidelity
and the remaining canonical catalog/copy requirements still block Phase 10A exit.

### S007 finite Euclidean generation frame

Add an explicit GeneratorWindow [start,end) in signed local ticks and a separate
generated-material entry point, retaining earlier APIs' generator refusal. The
window bounds generator triggers only: authored sources and downstream tails
are not clipped or cut by it. This is not playback eligibility, arrangement
unrolling or source admission. Empty windows are valid; reversed windows refuse.

Execute a Euclidean spine head independently of incoming notes. Source-independent
pattern heads skip note-scope compilation, ornaments and per-note probability;
retain raw notes for SourceOnset controls. For a note-scope generator, retain its
raw host even when hidden, skip unused ornament expansion, and apply the host's
per-note probability before generation. Do not compile unused source branches or
charge them as expanded material. Check the raw host-count budget before caching
per-host graph analysis, then prepare only the selected seeded expansions.

Enumerate step boundaries, not every tick. Zero steps/pulses/step length are
silent; pulses saturate intrinsically to steps. Signed Euclidean division gives
phase-consistent negative boundaries; rotation uses the retained Bresenham law.
All u32 steps/pulses/rotation participate without V1's narrower field limits.
Charge each probed boundary and each emitted record; huge sparse windows must
refuse work exhaustion rather than scan indefinitely or return a prefix. A next
boundary beyond i128::MAX ends enumeration because no later in-domain trigger
can belong to the window; it is not a saturating event time.

Generated identity retains namespace/placement/passes and host, generator NodeId
and exact signed trigger. Duration is the node's explicit one-step gate; no
dummy authored NoteId, expression, glide or legato is invented. Downstream
finite ends must fit the signed local domain before material emission; renderer
clock/tempo/cut representability remains later qualification. Downstream
transform/control laws remain the qualified native laws. Pattern and note host
identities are distinct even for one shared generator graph. Rejected note-host
articulations are not generated, so rejection statistics count actual discarded
material, not hypothetical generator output. Inert generators remain data.

Falsifiers: empty patterns cannot generate; hidden note hosts are skipped;
unused oversized ornaments or scripts block a pattern generator; output aliases
across hosts; sparse probes bypass work limits; half-open boundaries duplicate;
time overflow wraps; downstream tails silently disappear. Inspect generated
records and original raw/selected source material. Use the complete repository
gate and independent review or its explicitly recorded waiver. Arpeggiator,
Script, final time/cut lowering and the full Phase 10A requirements remain open.

### S007 finite Euclidean verification — 2026-10-21

The generated-material entry point implements the bounded Euclidean frame and
selected source preparation. Two new unit tests cover window validation, signed
ceil boundaries, empty windows and domain-edge absence. Nine integration tests
cover empty-pattern generation, signed rotation/adjacent windows, downstream
tails, hidden note hosts, unused scripts/ornaments, silent/effective/full-u32
configuration laws, sparse-probe and material refusal, finite-end/domain-edge
checks and controlled downstream probability. The project package has 158
passing runnable tests and seven passing compile-fail doctests.

All 27 commands of the complete repository gate passed without compiler
warnings; see the [Euclidean quality results](reviews/phase-10a-note-euclidean-quality-results.json).
The fresh uncommitted review exited zero without consequential findings, using
the AGENTS.md same-family waiver: Claude remained unavailable before its 23:50
session reset and Gemini rejected the installed client, as recorded in S008.
It is not a qualifying different-family phase-exit review.

Generator trigger bounds do not assert final playback eligibility, tempo/frame
conversion, placement/pass cuts, on/off ordering or source admission. Finite local
ends are checked, but renderer-time qualification still remains. Arpeggiator and
Script execution, other expression laws, the full Sound Core identity/seed
bridge, converter fidelity and remaining canonical catalog/copy obligations
continue to block S007/P07-R001 and Phase 10A acceptance.

### S007 project physical-clock frame for arpeggiation

MilliHertz arpeggiation must use the complete authored period tempo map rather
than sample one BPM or accumulate rounded tick lengths. First prepare an
immutable project-clock snapshot with signed integer and half-tick queries.
This is the dependency for physical-rate onset bracketing and later time
qualification; it does not implement the arp or replace Sound Core's final
sample-frame conversion. Placement/pass-to-song binding is still separate.

Reuse SOUND-INV-019/ADR-0049's cumulative-seconds expression and operation order:
step linear term `beats * 60 / bpm`, with the period-ramp quadratic term added
to that same value. Equal-endpoint ramps share the step expression. Prefixes
remain unrounded; a zero-time change overrides the baseline, a trailing ramp
holds, and negative pre-roll extends the declared baseline before zero. Tempo
queries use Sound Core's convex period interpolation and endpoint roundoff bound.
Normal Project dependencies remain engine-independent; a development-only Sound
Core dependency cross-checks integer-query frame results at several sample rates.

Use checked private newtypes for signed song ticks, half-tick clock points,
finite signed seconds and segment capacity. Limit doubled positions to +/-2^53
so half-ticks remain exact (integer ticks through +/-2^52); out-of-domain points
and tempo changes refuse instead of rounding coordinates. Check segment capacity
before allocation. Reject non-finite prefixes/results. Interval queries require
ordered endpoints and reject distinct times that collapse or reverse in binary64;
do not claim all extreme ramps are monotonically representable. Computed zero
intervals are valid. This adds no persisted representation or entropy/state.

Falsifiers: period ramps become BPM ramps; changed tempo is ignored; rounding
each segment drifts against Sound Core; a point is rounded into the clock domain;
a flat ramp differs from a step; negative pre-roll adopts the zero-time override;
tiny intervals after huge prefixes silently become zero; capacity failure mutates
the document; normal dependency direction acquires Sound Core. Verify actual
seconds, boundary/interval refusals and cross-core frame conformance. Run the
complete gate and independent review or its explicit waiver. Full arpeggiator,
Script, source admission and the whole Phase 10A objective remain open.

The fresh review found that the new dev-only oracle correctly failed the old
single-consumer boundary assertion. Add one named Project conformance exception:
pin its exact dependency declaration and sole integration-test source, and keep
the Cargo-resolved default/all-feature normal/build edge prohibitions. This
permits no normal Project-to-Engine edge or additional shipping consumer. The
boundary repair requires a focused reread and a complete gate rerun.

### S007 project physical-clock verification — 2026-10-21

Eight new integration tests cover constant/step/period-ramp clocks, zero-time
override versus negative pre-roll, trailing and flat ramps, exact signed
half-tick coordinates, capacity/non-finite/domain refusals without document
mutation, collapsed/reversed intervals and Sound Core conformance at 44.1, 48
and 96 kHz. The initial conformance test exposed a one-ULP tempo-query difference:
the repaired implementation divides both distances into beats before forming
the interpolation fraction, in Sound Core's expression order. The project
package has 166 passing runnable tests and seven passing compile-fail doctests.
All 13 Engine dependency-boundary tests pass with the named test-only oracle.

The fresh review identified the old single-dev-consumer assertion; its repair
received a focused reread with no remaining consequential findings. Both readers
exited zero using AGENTS.md's fresh same-family waiver: Claude's session reset
was still pending at 23:50 and Gemini had rejected its installed client, as
recorded in S008. This is not a qualifying different-family phase-exit review.

All 27 complete-gate commands passed without compiler warnings; see the
[physical-clock quality results](reviews/phase-10a-note-clock-quality-results.json).
The no-default-features check initially reused metadata lacking the new module;
a targeted package rebuild did not refresh the workspace's distinct artifact.
After `cargo clean -p synth_project_v2`, that check and all remaining
configuration/MSRV checks passed without a source change. Earlier successful
checks were retained for the identical source tree. Resolved normal dependency
trees for Project and Sound Core contain no edge to each other; the executable
boundary checks also cover target-specific and all-feature normal/build edges.

This clock is a prerequisite for physical-rate arpeggiation, not its execution
or a renderer admission proof. Placement/pass clock binding, Arpeggiator and
Script execution, final event lowering/admission, the full identity/seed bridge,
converter fidelity, catalog and copy obligations remain within active Phase 10A.

### S007 placement/pass physical-clock binding frame

Bind one occupied musical placement pass to the authored song tempo snapshot
before implementing physical-rate arpeggiation. `Repeat` advances by the neutral
pattern's positive source period and shortens the last pass at the effective
placement end. `Clip` admits pass zero only and leaves any extension beyond one
source period silent. An explicit zero-length placement has no occupied pass.
These are the existing placement laws, not a new serialized meaning.

Keep a typed immutable binding with stable placement ID, pass, signed song
origin and descriptive local end. Reject an out-of-range pass before allocating
the tempo snapshot; multiply full u64 pass/period values in u128 before checking
the effective extent. Never truncate, wrap or bind by collection position.
Local-to-song addition is checked. The clock's narrower exact coordinate domain
refuses unrepresentable prepared points without invalidating editable data.

Do not clip mapping queries at zero or the descriptive local end: negative
lead-ins and downstream tails need the real neighboring tempo. Transport passes
revisit the same song time and must not multiply the tempo map's position.
Return absolute song seconds and let interval queries subtract endpoints after
integrating every intervening authored tempo change; never sample one BPM for
the whole local interval. A prepared clock owns its snapshot across later edits.

Falsifiers: Clip invents additional passes; a partial Repeat pass becomes full;
zero override becomes a default length; huge pass arithmetic aliases pass zero;
negative lead-ins clamp to the placement start; a tail samples the last in-clip
BPM; tempo edits mutate an existing prepared snapshot; invalid pass requests
allocate the tempo map or mutate the document. Verify translation and actual
seconds, refusal order and signed/domain boundaries. Run the core gate and a
fresh review or its recorded waiver. Arpeggiator execution, final playback cuts
and the full Phase 10A obligations remain open.

### S007 placement/pass physical-clock verification — 2026-10-21

Ten new integration tests cover repeated/partial passes, Clip extensions and
short cuts, zero versus absent overrides, full-width pass multiplication,
signed lead-ins/tails and half-tick translation, period-ramp intervals,
immutable tempo/position snapshots, structural versus exact clock domains,
wrong/missing placement kinds, and shared-pattern placement identity. Refusal
order checks show empty/out-of-range passes precede tempo capacity allocation.
The project package has 176 passing runnable tests and seven passing compile-fail
doctests. The source files add no feature, dependency or persisted field.

All 19 commands of the core Rust gate plus evidence/documentation and capability
checks passed without compiler warnings; see the
[placement-clock quality results](reviews/phase-10a-placement-clock-quality-results.json).
The fresh review exited zero with no consequential findings. It used AGENTS.md's
same-family waiver because Claude's 23:50 quota reset was still pending and
Gemini had rejected its installed client as recorded in S008. It is not a
qualifying different-family phase-exit review.

The occupied-pass binding and owned tempo snapshot are implemented. They do not
clip source material or qualify renderer events. The next dependent work is
full Arpeggiator execution across its modes and tick/physical rates; timing
prerequisites do not close S007/P07-R001. Script, final lowering/admission,
identity/seed bridging, converter fidelity and the remaining canonical model,
copy and revision obligations continue to block Phase 10A acceptance.

### S007 finite Arpeggiator execution frame

Add a separate finite preparation entry point so earlier transform families
retain their named Arpeggiator refusal and exhaustive error enums. Execute all
eight modes over the actual incoming note records, after note-scope processing.
Up/Down and mirrored modes sort pitch stably, AsPlayed retains onset/tie order,
Chord emits all held members, and Custom selects the lowest pitch at the
earliest held onset. Apply the declared octave range, velocity ramps, legato,
latch and continuous pattern phase. No-duration input sustains; zero-duration
input holds nothing. Latch reads the chord just before its latest positive-duration end.
Bound held membership to 16 and Custom offsets to 16 by explicit refusal, never
V1's truncation. MIDI-range failure refuses rather than discards a voice.

The finite half-open window bounds Arpeggiator trigger probes, not downstream
tails or final playback. Probe each local integer tick with charged work, and
charge every held-source scan, physical-index comparison and gate search. Named
and explicit tick rates use checked integer grids, exact binary32 swing/gate
products, minimum-one gates and clipping at the next swung onset. Stored zero
rate aliases retain their declared minimum-one interpretation.

MilliHertz uses absolute physical pulses from the phase anchor through the
complete placement-bound period map. Quantize to the half-tick bracket
`[time(t-0.5), time(t+0.5))`; ties move to the next integer tick. Binary-search
the nondecreasing physical *pulse index*, whose positive-period multiply/add
is monotone even under rounding, rather than assume arbitrary Core clock ramp
queries are monotone. Check all queried half/integer clock points for strictly
increasing seconds, refuse two pulses in one tick or an exhausted exact index
domain, and find the physical gate end by charged forward tick probes. Keep
finite tick ends and the full next-step gate law, including outside the trigger
window. Refuse numerical collapse or exhausted work; do not switch to one BPM,
accumulated rounded steps or silent output loss.

Extend full incoming occurrence paths with actual step tick and voice ordinal;
generated steps reset source expression/glide and stamp the configured legato.
Random mode uses a distinct native-note-random domain with full namespace,
project seed, placement/pattern, host/node and actual step/phase anchor. It must
not seed from storage order, pitch, a chosen source member or truncated IDs.

Falsifiers: an upstream strum/echo is re-read as a raw chord; a reset/latch changes
with the requested window; equal pitches destabilize selection; a physical rate
drifts or follows one sampled BPM; half-tick ties duplicate; gate searches omit
work or drop tails; over-cap chords truncate; random draws alias namespaces or
change on storage reorder; earlier APIs lose their refusal. Verify all modes,
composition, windows, physical rates, identity and nonmutating refusals. This
does not enable saved-input rendering or close the other Phase 10A obligations.

Clock samples are cached by exact point in an ordered map. Each inserted sample
must be strictly between its sampled neighbors, including across silent gaps
and out-of-order gate lookahead; adjacent-only checks would not establish that.
There are at most four new point samples per charged trigger/gate probe, so the
cache is bounded by the caller's work budget. Every generator is instantiated
only within the supplied finite trigger window. A chain of generators therefore
does not reconstruct generated prehistory outside that window. Do not claim
cross-generator playback-window partition invariance: dependency-window/context
selection still belongs to the pending saved-event compiler/admission work.

The independent Claude review found two blocking contract/identity defects:
Chord used the held-set position as a voice ordinal, and continuous phase had
no defined negative-time grid. Chord now emits one child per incoming occurrence
per step with ordinal zero; neighbors cannot rename that child or reroll its
downstream randomness. Continuous phase extends its pattern-zero grid backward:
signed Euclidean step indices select cycle members, and negative odd steps have
the same positive swing delay. Physical pulse indices extend symmetrically
through the exact binary64 domain; reset phase still starts at its own anchor.

Tick-only and Arpeggiator-free programs validate placement occupancy without
preparing or reading the tempo map. Only an active millihertz node on an invoked
stream spine requests the tempo snapshot and its capacity/domain checks; an
inactive millihertz node does not. Held-capacity refusal scans all incoming
records and reports the actual required count, while retaining at most 16 held
references. The clock-order guard has its own out-of-order/predecessor/successor
and nonmutating-refusal test. These repairs require a focused independent reread.

Signed-grid self-audit found an additional domain-edge trap: an unswung base
can be below `i128::MIN` while its positive swing places the actual onset in
range. Match the signed Euclidean remainder against the swing offset instead
of constructing that base. A finite Euclidean-to-Arpeggiator test at
`i128::MIN` retains both in-range onsets and the downstream tail. This numerical
repair needs a focused timing reread and affected gate commands.

The focused Claude reread found no remaining blocking code defects, but caught
an overbroad earlier description of note-random v1. Domains 1–4 are the
per-occurrence 24-bit draws described above. Arpeggiator selection is separate
domain 5 under the same version prefix: fixed-width big-endian project seed,
all 128 namespace bits, placement/pattern, tagged host, node, signed actual
trigger tick and phase anchor; no pass-policy byte, incoming path or local seed.
It reduces the first 64 digest bits modulo the positive cycle size. Passes are
deliberately omitted, repeating the random pattern for matching step/anchor
coordinates across passes. Full namespace/ID/seed and coordinate separation are
tested. Domain tag 5 separates this preimage from domains 1–4; their bytes and
results are unchanged. Legacy RawNotes/UpstreamPitchView reconciliation now
explicitly includes Arpeggiator as well as strum before saved-consumer acceptance.

### S007 finite Arpeggiator verification — 2026-10-22

The separate Arpeggiator preparation entry point executes all eight modes over
actual incoming records, including note-then-pattern scopes and finite
Euclidean input. It preserves earlier preparation signatures, exhaustive error
families and named unsupported-Arpeggiator refusals. Qualified scalar controls
and downstream transforms share the existing pipeline and budgets.

Twenty-six new integration tests cover ordered/mirrored/Custom cycles, Chord
octaves/velocity/legato and full paths, integer swing/gate and zero aliases,
all named divisions and full-u64 products, latch/reset/continuous phase,
adjacent windows for complete incoming material, physical drift/ramp/swing and
half-tick ownership, placement-pass tempo changes, collision/precision refusal,
empty/over-cap/ignored Custom data, indefinite/zero sources, negative ornaments,
upstream strums and echoes, note-scope probability, both processing scopes,
random storage-order stability, neighbor-edit identity/downstream-randomness
stability, material/work/40-held refusal, MIDI-range refusal, no-tempo tick and
inactive-node cases, empty authored Euclidean input, signed continuous grids,
and the signed extreme-base swing regression. That regression now asserts both
onsets and durations, including the tail beyond its trigger window.

Two new unit tests exercise full namespace/ID/seed/random-key separation and
ordered clock samples with out-of-order insertion and nonmutating refusal.
The project package has 204 passing runnable tests and seven passing compile-fail
doctests. All 19 core/evidence/documentation/capability gate commands passed
without compiler warnings; see the
[Arpeggiator quality results](reviews/phase-10a-arpeggiator-quality-results.json).
Affected gate commands were rerun after the timing/identity repairs and final
test-coverage repair; unchanged commands remain from the repaired core run.

Claude performed a fresh read-only independent review and two focused rereads,
all exiting zero with delegation, shell and MCP tools unavailable. The first
review's two blocking findings and smaller dependency/count/coverage issues
were repaired as recorded above. The first reread cleared the code repairs and
identified the random-profile documentation contradiction; it is corrected.
The final timing reread confirmed the signed remainder proof and corrected
documentation. Its sole minor test/doc mismatch was repaired with explicit
duration assertions and affected checks. No review waiver is used for this
Arpeggiator scope; the earlier component waivers remain historical.

This completes finite Arpeggiator execution, not S007/P07-R001 or Phase 10A.
Generated-prehistory/dependency-window selection and analyzer declaration
reconciliation, Script and remaining expressions, final time/cut/event lowering,
source admission, the full Sound Core identity/seed bridge, converter fidelity
and remaining canonical catalog/copy/revision obligations are still required.

### S007 saved Note Grid Script execution frame

Implement the saved one-to-one Note Grid transform, not ADR-0060's standalone
Note YAMS producer. Reuse `synth_script`'s no-knob `note_event` compiler and
`synth_core`'s bounded `eval_note` VM; add no normal Project-to-Engine edge.
Compile every active Script before executing material, including empty or
probability-rejected inputs. Invalid source refuses the entire preparation with
its graph/node and source diagnostics; never pass through an uncompiled script.
Keep source text and the editable document unchanged. Retain compilation
warnings in the returned artifact instead of discarding them.

This transform resets registers per incoming event. It preserves the full
incoming occurrence on kept notes and creates no emission role. A new native
note-random domain seeds the VM from the explicit project seed, full namespace,
placement/pattern, both passes, complete origin/path, host/node and the fixed
Note Grid Script role. No pitch, buffer slot or mutable cross-event counter is
seed material. Shared instance zero is constant; state cells do not persist
between these stateless invocations. DSP/Mod Grid saved ScriptStateId and local
parameter reservations, and the full Sound Core seed bridge, remain separate
10A requirements. Do not claim the standalone producer's seed profile is already
bridged by this transform-specific native key.

Bind the dialect's four incoming fields and `in1`–`in4`. Unwired scalar
inputs explicitly read zero; connected inputs use qualified scalar evaluators at
the actual incoming onset and the existing raw-onset trigger context. Refuse
unsupported bindings and evaluator failures instead of replacing them with zero.
The compiler also inserts implicit Cr for dynamic lag time and Beat for pulse,
although explicit context identifiers are rejected in the note dialect. Freeze
the existing 750 Hz coefficient reference for both constant and dynamic lag;
bind implicit Cr to that value and Beat to projected local tick / 960. This is
a fixed event-profile coefficient, not elapsed device time or cross-event state.
The VM's dt-based operations still use dt=0; that does not freeze lag's separately
compiled alpha. Other engine contexts remain unsupported. Preserve complete
incoming NoteExpression intent: Script reads/writes pre-expression velocity and
duration, with expression execution still ordered afterward.
The VM's binary32 interface receives an explicitly rounded binary32 view of
exact tick/duration integers; None duration reads -1. Unwritten fields retain
their original exact types/values. Implement the wide-integer projection with
checked integer bit arithmetic, not precision-loss casts or changes to identity.

Keep the VM's existing computed non-finite-to-zero law. Negative written
velocity drops one event before other field effects. Written finite pitch
rounds/clamps to MIDI 0..127, velocity and gate saturate to 0..1. Negative written
duration restores None; nonnegative duration rounds with ties upward and
saturates to the native u64 tick maximum. Gate multiplies that resulting exact
integer duration and rounds again, including an explicit zero; it does not
invent a duration for None. Computed saturation is a Script output law, never
a repair of persisted or external numeric input. Native wide timing and seed
differences still need converter fidelity dispositions before a saved consumer.

Use a separate preparation capability/error family so older entry points keep
their named Script refusal. Bound source bytes before invoking the compiler,
charge compilation source bytes and a conservative bytecode instruction count
per evaluation against preparation work, and propagate all material/work
refusals without a partial result. Count Script drops separately from probability
rejections. Reuse active graph/program caches and scalar controls; the finite
generator-world/context limitations of the Arpeggiator entry remain explicit.

Falsifiers: compile failure silently passes notes; source bytecode/state enters
the saved model; one event changes another's state/randomness; a source reorder
changes the seed or a high identity bit is lost; an unconnected input differs
from zero or a connected input is ignored; unused fields lose integer precision;
VM outputs violate the sentinel/round-then-gate law; source/VM work goes uncharged;
a failure mutates the document or publishes a prefix. Get a focused independent
design consultation on the VM/seed/numeric boundary before building, then run
the complete dependency-change gate and an independent final artifact review.

The independent design consultation identified host-libm dependence, implicit
Cr/Beat bindings, variable-cost ScaleSnap, parser-stack exposure, non-monotone
VM sanitization, ADR scope and missing seed details. Resolve them before the VM
boundary is built:

- Add an isolated portable note compiler/evaluator capability using the existing
  pinned soft-float libm for both constant folding and VM transcendentals. Keep
  all current compiler/evaluator entry points on their unchanged Host profile;
  do not globally alter V1 or V2 DSP Script output. The native path reuses the
  same bytecode/VM with a statically selected portable math path.
- Bound source bytes before lexing/parsing. The portable compiler bounds parser
  recursion and validates AST depth before recursive lowering/constant folding.
  Prove worst bounded source shapes on a normal 2 MiB preparation stack; the
  instruction limit alone does not bound parser or AST-drop stack usage.
- Weight each opcode conservatively, including ScaleSnap's three passes over
  its table, instead of calling raw instruction count an execution bound.
- VM StoreOut sanitizes computed NaN/+Inf/-Inf to zero before sentinels: an
  overflowed duration becomes Some(0), overflowed negative velocity is retained
  at zero, overflowed pitch becomes MIDI zero and non-finite gate becomes zero.
  Pin these consequences; this is not a non-finite runtime-fault promise.
- This Project-time one-to-one evaluator is not a program installed into Sound
  Core IR. ADR-0008's retained voice/ScriptStateId identity and ADR-0060's minter,
  release authority and seed bridge are not replaced or claimed by this role.
  They remain required for their consumers and the full 10A bridge.
- Use note-random domain 6 with the existing per-occurrence fixed-width preimage,
  both pass counters, complete source/path and tagged host/node, and local seed
  zero as the fixed transform role. Feed the first 64 digest bits big-endian to
  RegisterFile::new with instance zero; its normal splitmix initialization stays.
  Pin an independent golden vector. Unlike builtin graph draws and V1, Script
  rand rerolls across passes deliberately; converter dispositions must name it.
- The input view uses IEEE nearest-even, while written duration and gate use
  nearest ties-up. Signed -0 velocity is retained and -0 duration is Some(0).
  Script gate allows zero and saturates written duration, unlike Humanize's
  positive minimum and overflow refusal. Unwritten fields remain exact.

The second design consultation found that the Host compiler accepts deeply
nested constant subtrees beyond its lowering-depth cap, that constant interning
merges signed zeros, and that min/max do not define a portable zero sign. The
new entry point deliberately has its own bounded acceptance profile: source
bytes <=4096 before lexing, parser descent <=64 and every constructed AST
subtree <=32, including constants, declaration roots and discarded recovery
operands. Bound construction itself rather than only checking the completed
AST, so parsing, folding and recursive destruction all remain shallow. The
existing Host entry points keep their acceptance and math rules. A Host-accepted
script exceeding these native limits needs an explicit converter refusal; it
must never be labelled lossless merely because Host compilation succeeded.

The experimental profile is named `native-note-yams-v1`: binary32 arithmetic,
workspace-pinned libm 0.2.16 with force-soft-floats for transcendentals, power and
remainder; min chooses negative zero and max positive zero when operands compare
equal at zero. A single NaN is ignored by extrema; two NaNs become canonical
NaN. Portable constant interning distinguishes bit patterns, including signed
zero. Constant and runtime operations use the same rules. This name records a
new experimental evaluator, not an existing format migration or a shipping
consumer claim. Before saved-input admission, bind the profile explicitly in
the accepted format/lowering contract and qualify conversion. Any later profile
change that alters saved meaning needs an explicit version and the user's
specific break approval; a dependency bump alone cannot authorize that change.

Remaining converter dispositions include portable versus Host math, the native
parser/AST limits, fixed Cr/Beat instead of V1's zero implicit contexts, u64
versus V1 u32 duration saturation, pitch clamping versus V1 invalid-pitch skip,
and both-pass random rerolls. Lag's constant and dynamic nonpositive-time paths
remain distinct, as in the compiler; fixed Cr does not make them equivalent.
Pulse resets its edge state per event, so it selects the first beat of each
group, not only a boundary instant. Beat uses two binary32 roundings: project
the signed incoming local tick, then divide by 960 from the same local origin.
The full Script stage, weighted charging, seed vectors, context/control binding
and saved consumer remain unimplemented while this frontend/VM prerequisite is
being verified. These open requirements continue to block S007 and Phase 10A.

The first independent implementation review found a missing floating-point
mode precondition, a profile-mixing API hole, missing accepted-boundary stack
cases and extra retained Host parser frames. Its suggested Clippy warning was
not reproduced by the clean workspace Clippy run, but the remainder branch was
flattened for clarity. Repair the consequential findings before acceptance:

- Return opaque PortableNoteProgram from the native compiler. Expose inputs,
  bytecode and constants read-only for binding/budgeting, but no Host script or
  into_bound conversion. Its evaluator always selects the portable VM.
- Native compilation and the opaque evaluator require IEEE nearest-even and
  gradual underflow. Runtime opaque-operand probes refuse FTZ/DAZ or changed
  rounding before folding or register mutation. No CPU-register writes or new
  unsafe code are introduced. The low-level Core entry documents this explicit
  precondition. Existing DenormalGuard on both x86_64 and aarch64 deliberately
  causes a diagnostic/refusal; no claim is made that force-soft-floats alone
  overrides a caller's hardware environment.
- Exercise accepted 4096-byte sources at the 64-descent/32-subtree limits,
  constant folding, dynamic lag lowering and final destruction on 2 MiB, plus
  immediate over-limit refusals and Host acceptance of those same refused
  native shapes. Keep no additional wrapper frame on Host recursive paths.
- The first full workspace test found the source-purity scanner did not qualify
  the new exact software math calls/imports. Keep both extrema bodies in its
  scanned region and add their exact origin-checked imports. Qualify only the
  twelve named pure software libm functions, with a test pinning the exact
  version/default-feature/force-soft-floats declaration; primitive bit moves
  remain nonallocating. Do not exclude a production suffix or whole module from
  scanning. Host run::<false> still statically discards portable math branches.

A focused independent reread must cover these repairs, including the changed
purity qualification, before commit. Re-run the complete repository gate because
the repair changes the frontend dependency list and the cross-configuration
native compilation/evaluation contract.

The focused reread accepted the environment probes, opaque program, parser
construction limits and purity qualification. It found the accepted stack corpus
still lacked deep nonconstant lowering and retained two stale API comments, plus
an untested 4097-byte edge. The lag case was independently corrected to a dynamic
note_vel argument while that read was in flight; add explicit depth-32 dynamic
unary and binary sources as well, test 4097-byte prelex refusal, and rerun both
optimized and completely unoptimized 2 MiB child tests. Correct the low-level
Core comment: its precondition remains the direct caller's responsibility;
opaque PortableNoteProgram is the checked frontend surface, not a type barrier
around every arbitrary manually constructed Core bytecode program. A focused
reread of this stack evidence is required before acceptance.

### S007 native Script frontend/VM prerequisite verification — 2026-10-22

Implemented additive portable scalar math, a bounded native note compiler and
opaque PortableNoteProgram evaluation, with checked floating-point environment
preconditions and exact integer-view/output-law helpers. Existing Host compiler
and evaluator entry points retain their math and acceptance rules. The integer
helpers currently compile only in Project's unit-test module; integrating them
into the actual Script stage remains required.

Verification passed on Linux: all 22 Rust commands of the complete repository
gate, including workspace tests, release-mode probe, both application feature
configurations and Rust 1.98, plus the five documentation/evidence/capability
commands. No compiler warnings were reported. After the final test/comment
repairs, affected formatting, Script Clippy/tests and Engine purity tests passed
again. Script has 152 unit tests and six integration tests; the purity suite has
15 tests. Project has 207 runnable tests plus seven compile-fail doctests. The
accepted/refused stack corpus passes in both the normal optimized profile and
with CARGO_PROFILE_DEV_OPT_LEVEL=0 and CARGO_PROFILE_TEST_OPT_LEVEL=0; each child
uses a 2 MiB stack and exercises dynamic unary, binary and lag lowering.

Claude independently reviewed the uncommitted change and consequential repairs
with read-only tools, empty MCP configuration and delegation disabled. The final
focused read found no remaining defect in the corrected dynamic binary evidence
and inspected the successful unoptimized run log. No review waiver was used.

This is a prerequisite, not completed saved Script execution or Phase 10A exit.
The Script stage still needs precompilation/binding, weighted budget charging,
full-occurrence seed vectors, event output application, retained diagnostics and
converter qualification. Saved-input admission remains refused. Generated
prehistory, expression and final event lowering, the full seed/identity bridge,
canonical catalog, copy/reference traversal and application revision obligations
also remain active under the requirement matrix above.

### S007 Script stage integration frame

Integrate the reviewed portable frontend into a new finite scripted preparation
capability. Precompile all invoked active Script nodes before any event runs,
including empty/rejected streams; charge source-byte admission before compiling.
Preserve older preparation APIs' Script refusal. Cache programs by stable node,
qualify all four scalar bindings and implicit Cr/Beat, and keep diagnostics with
graph/node provenance. Charge each event's opcode weight, including 3*len extra
for ScaleSnap, input sampling and environment probes before evaluation. Separate
Script velocity-sentinel drops from probability drops. Preserve occurrence and
all expression/glide/legato metadata on retained one-to-one results.

Falsifiers include an invalid active Script hidden by an empty stream, partial
material escaping a failure, identity or exact unwritten timing changing,
control wiring silently reading zero, pass/namespace aliases in the Script VM
seed, an uncharged large ScaleSnap table or discarded warning diagnostics.
These changes do not enable saved-input playback or waive any remaining 10A
requirement. A new normal Project-to-frontend dependency requires the complete
repository gate and independent final review.

The integrated capability compiles only invoked active stream-spine Script nodes
and preserves older preparation entry points' refusal. Cached portable programs
bind note fields, four optional normalized controls, implicit Cr=750 and
Beat=projected incoming local tick/960. Per-event registers reset at instance zero;
kept records retain their complete logical occurrence, expression, glide and
legato. Source byte admission is charged before compilation; evaluation charges
16 fixed invocation units, source-register fills, every opcode, three table
visits per ScaleSnap element and connected scalar samples, in addition to the
existing transform/emission charges. These are defined preparation work units,
not a CPU instruction count or latency promise. Failures return no material.

Script velocity-sentinel drops have a separate count, and compilation diagnostics
retain graph/node/span provenance. The seed adds only native domain 6; domains
1–5 keep their prior laws. Domain 6 includes both pass counters, full namespace,
origin/path and host/node with local role seed zero. Its independent Python
hashlib/struct oracle uses u32 emission ordinals, u64 IDs/passes/seeds and signed
i128 ticks, all big-endian; it also reproduces the existing domain-3 golden.
The new digest is d8353e15afb7dd90efcdc00840eeaf9dc21c3c7744b7543227aaec4addac86b5;
its VM seed is 0xd8353e15afb7dd90 and first rand(0,1) binary32 bits are 0x3d5e4b60.
This key is the Project-time stateless transform role, not the unfinished Sound
Core installed-script state/parameter reservation and seed bridge.

The independent implementation review found no blocking behavioral defect and
three low-severity issues. Flatten the new error family so execution failures
are not labelled input failures and the same transform error has one surface;
keep all older error families unchanged. Replace pitch-via-TickSpan rounding
with a MIDI-specific helper over private unit-neutral integer arithmetic. Save
the independent encoder as scripts/project_note_script_seed_oracle.py so its
old/new digest and first-VM-draw claims are reproducible from the repository.
Targeted regression cases exercise real Arpeggiator collision and missing-seed
errors, MIDI rounding and implicit Beat/pulse binding. A focused independent
reread covers these contract/domain/evidence repairs before commit.

### S007 finite Script execution verification — 2026-10-22

Implemented prepare_scripted_note_transforms with active precompilation, all
four scalar bindings, implicit Cr/Beat, domain-6 per-occurrence VM seeds,
weighted finite work accounting, retained warnings and separate Script drop
counts. Kept occurrences and expression/glide/legato intent remain intact;
unwritten wide timing is preserved exactly. Pitch and duration now attach their
own domain types after shared private integer arithmetic. No persisted schema,
shipping consumer or older preparation API/error family was changed.

On Linux, all 22 Rust commands of the complete repository gate and the five
documentation/evidence/capability commands passed without compiler warnings.
The Project package has 223 runnable tests and seven compile-fail doctests.
The independent Python seed oracle also passed. Claude reviewed the uncommitted
implementation and the consequential error/domain/oracle repairs with read-only
tools, empty MCP configuration and delegation disabled. No review waiver was
used. Its final low-severity test gap was corrected by using pulse inputs at
10, 20 and 1000 ticks: the first two prove per-event register reset and the last
proves the Beat binding. No runtime code changed for that test repair; author
self-audit, formatting, Project Clippy and all Project tests passed again.

This completes finite one-to-one Script execution, not S007/P07-R001 or Phase
10A. Generated prehistory/dependency-window selection, analyzer-declaration
reconciliation, remaining expressions, final time/cut/event lowering and saved
source admission still need implementation/qualification. Converter dispositions
must bind the native profile and describe its V1 differences. The complete
Sound Core identity/seed bridge, retained catalog/script reservations, central
copy/reference traversal, application revision and other matrix obligations
remain active; the full objective has not been narrowed to this component.

### S007 post-graph note-shape scalar frame

Prepare accent, ghost and duration gate after the complete note-scope/pattern
Note Grid pipeline, never before Script. Probability already runs before the
note graph and must not be rolled again. Keep vibrato and glide intent for the
later physical/voice bridge; do not claim those are executed by scalar shaping.
Return a distinct owned shaped-note artifact with its unchanged post-graph input
record and separately typed effective NoteVelocity/optional TickSpan, so the
future event compiler cannot mistake the pre-expression and effective fields.
Keep old preparation entry points unchanged.

Proposed native law, subject to a bounded independent design consultation before
building this boundary: accent defaults to one; compose its binary32 value with
0.4 for ghost, multiply the incoming velocity, and saturate the computed result
to [0,1]. Preserve exact unity without V1's EPSILON bypass. Gate leaves None and
legato durations unchanged. For positive durations, multiply the exact u64 by
the binary32 gate, round ties upward and apply a minimum of one. Preserve an
explicit zero input duration as zero instead of inventing a positive note. Keep
unwritten duration exact. Record the near-unity accent, wide integer arithmetic
and explicit-zero differences as converter obligations. No saved consumer is
enabled; zero-length edge causality remains governed by ADR-0023 and must be
qualified at final event admission rather than silently repaired here.

Require nearest-even/gradual-underflow before the complete new preparation,
including graphs with no Script. Expose the existing portable-note environment
check without altering existing compiler/evaluator entry points. Use checked
finite work accounting: one visit plus each present accent, ghost and applicable
gate operation, in addition to the input transformation work. Return no partial
artifact on any failure and leave ProjectDocument unchanged.

Falsifiers: a Script sees already-shaped velocity/duration; the same expression
is applied twice; an explicit zero becomes one or None; a legato/None duration
is shortened; wide gate arithmetic loses integer bits; malformed input is
silently normalised; changed FP mode changes output without a refusal; shaping
changes occurrence identity or loses vibrato/glide intent; budget failure emits
partial material. The independent consultation must challenge the proposed zero
and rounding laws against canonical data and event-causality contracts, without
authoring the frame. Full S007 and Phase 10A obligations remain active.

The independent design consultation found four holes in the initial scalar
proposal. The following corrections bind the implementation frame; the earlier
proposal is not an acceptance claim:

- Exact integer/binary32 multiplication differs from V1's binary32 product then
  integer rounding even at ordinary lengths: 5 * 0.7f32 becomes 3 natively but
  4 in V1; 15 * 0.7f32 becomes 10 versus 11. Converter qualification must name
  this double-rounding difference, not describe it as wide-integer-only.
- A zero post-graph duration includes both authored zero and computed zero from
  Script or other processing. Preserve either as zero in the shaped data, even
  with an expression gate. Record that V1 may instead resurrect a gated zero
  into one tick, affecting neighbouring same-key notes and storage-order ties.
- P10A-S007's final saved-source event lowerer owns zero suppression, before
  that consumer can be enabled: an effective finite zero, or a positive finite
  interval collapsed to zero by final clipping/clock-to-frame projection,
  emits no on/off edge, obtains no compiled note reference and cannot join or
  release another occurrence. Negative/reversed projection refuses preparation.
  Keep a suppression disposition naming each affected logical occurrence.
  This explicitly selects the native suppression direction already used by
  SOUND-INV-030; it does not change Phase 9's V1 oracle-compatible consumer.
  ADR-0023 supplies causal ordering only, not this suppression policy. The
  final saved-source lowerer, its zero/neighbour/cut/quantization integration
  tests and converter disposition remain mandatory unfinished S007 work.
- Scalar shaping must preserve the complete input sequence, including equal
  onsets and retained zero records. The final lowerer stably filters suppressed
  records; it must still preserve a surviving occurrence's own causal edge
  sequence under ADR-0023. Reordering is an explicit falsifier in both stages.
- A distinct record alone cannot make same-typed input/effective values
  interchangeable-proof. Use privately constructed EffectiveNoteVelocity and
  EffectiveNoteDuration wrappers for the effective fields, with explicit
  accessors to the underlying domain values. Keep the original post-graph
  record available as diagnostic intent, and expose only vibrato/glide/legato
  for subsequent voice work. The future saved-source lowerer takes shaped
  records, not an arbitrary NoteSourceRecord slice. Compile-fail tests cover
  accidental input/effective substitution; no claim is made that a deliberately
  bypassing consumer cannot reapply the retained metadata. The preparation API
  itself always starts from ProjectDocument and applies scalars exactly once.

A focused independent design reread must validate these corrected obligations
before the scalar execution boundary is built. No existing persisted format,
shipping consumer or older API is changed by this proposed native capability.

The focused design reread found no blocking hole. Clarify its remaining lowerer
wording: native suppression also changes V1's ungated-zero neighbour effects;
any final clipped/projected interval of zero is suppressed, including until-cut
notes with no written duration. Reversed intervals refuse. The diagnostic input
accessor is explicitly labelled as such; direct voice-intent accessors do not
re-expose shape scalars as instructions. Final lowerer/consumer qualification
remains mandatory. Implementation reserves 16 fixed work units for the shared
FP preflight, then charges transformation work plus one shaping visit and each
present accent/ghost/applicable gate operation. These are admission units rather
than CPU-instruction or latency measurements.

The independent implementation review accepted numeric laws, ordering, FP checks
and unchanged older APIs, and found three interface/accounting defects. Repair
before acceptance: normalize every input-pipeline work refusal to the outer
NoteShapeError::Work with the caller's original capacity and optional failing
node; charge an expression gate only for a positive non-legato finite duration;
consume the scripted artifact into owned preparation parts and move each input
record into its shaped record instead of cloning and retaining a second vector.
Remove the aggregate transforms() escape hatch, label authored source_intent as
diagnostic data, and add a compile-fail output-slice substitution test. Keep
imports at the module top. Regression tests cover cache work, event work and
scalar work failures, plus exact zero-gate work accounting. A focused independent
reread covers these contract and admission repairs before commit.

### S007 post-graph scalar shaping verification — 2026-10-22

Implemented prepare_shaped_note_transforms after the complete scripted note
pipeline. Accent and ghost compose in the declared binary32 order; duration
gates use exact u64/binary32 products, ties upward and the positive-input
minimum of one. Zero, until-cut and legato duration intent is preserved. The
stage retains input order and diagnostic intent, with privately constructed
effective velocity/duration types. It consumes and moves the input records;
there is no retained second post-graph vector or unlabelled aggregate input
slice. A shared existing FP probe is now publicly available and runs before the
full new preparation, even without active Script nodes. No CPU-register writes,
unsafe code, persisted fields or shipping consumer were added.

All 22 Rust commands of the complete repository gate and all five
documentation/evidence/capability commands passed on Linux without compiler
warnings. The Project package has 231 runnable tests and ten compile-fail
doctests. Eight shaping integration tests cover scope order, retained intent,
exact ordinary/wide gate arithmetic, zero/None/legato, near-unity accent, stable
equal-onset order, FP refusal and cache/event/scalar work-budget failures with
the original caller capacity. Three new compile-fail cases distinguish effective
values and output slices from pre-expression data.

Claude independently challenged the design and reviewed the uncommitted code,
then accepted the consequential work/error/ownership repairs in a focused read.
It used read-only tools with empty MCP configuration and delegation disabled.
No review waiver was used. Its optional suggestions were not acceptance defects;
the current explicit work-normalization path preserves caller capacity and node.

This completes finite accent/ghost/gate shaping, not S007/P07-R001 or Phase 10A.
Vibrato and glide remain retained voice intent for the physical/voice bridge.
Final clipping, clock/frame projection, stable zero suppression/dispositions,
causal edge generation, generated-prehistory/dependency-window selection,
analyzer reconciliation and saved-source admission still require implementation
and integration evidence. The full model/catalog/copy/revision/identity/seed and
converter obligations in the requirement matrix remain active.

### S007 native dependency reconciliation frame

Before saved event/window compilation consumes analysis, distinguish the original
whole-graph V1-oriented view inventory from active native evaluator dependencies.
Preserve external_reads() and its existing values for compatibility/fidelity
inspection. Add an explicit native view and selected-terminal active-node closure
through both note and scalar edges; never use stream_spine alone to select control
source dependencies. Scope this view to non-edge note/time views; project seed,
logical occurrence and fixed Script profile remain explicit preparation inputs.
Source passthrough still uses seeded_input() with no synthetic node identity.

Native Arpeggiator and strummed Chord consume the incoming stream represented by
note edges or the seeded head; they do not read a second global raw/pitch view.
Physical-rate Arpeggiator still reads Tempo. SourceOnset Envelope controls still
read the authored onset context; StreamOnset keeps its FinalStream declaration
and existing cycle refusal. Constant/step/note LFO inputs add no such views.
Inactive nodes stay in whole-graph validation/topological ordering but cannot
add an active native dependency. Source output has an empty active closure.

Falsifiers: a connected scalar source is omitted; an inactive raw/tempo source
pollutes the selected native view; a generator head is falsely marked seeded;
a native Arpeggiator or strum requests V1-only raw/pitch context; physical-rate
preparation stops requesting its tempo snapshot; old inventory/cycle/port tests
change meaning. Update native tempo selection to the explicit view and qualify
with topology plus execution tests. This is not source admission or prehistory
selection itself; those and the full Phase 10A matrix remain active. Run the
core Rust/evidence gate and independent uncommitted review before commit.

The native recipe match is exhaustive over all current node kinds and ArpRate
variants, so adding a kind/rate cannot silently inherit an empty read set. The
active view is conservative over drawn topology: every connected scalar input
participates, including a Script port its bytecode might not sample. Program
and event-specific pruning is not claimed by topology analysis. Existing global
cycle/port validation, whole-graph inventory and seeded-input policy are retained.

The independent review found one alleged raw-context mismatch for a generator
head with an active SourceOnset Envelope, and accepted the closure, compatibility,
cycle and recipe checks otherwise. Author verification found that allegation
misread the two loops in prepare_selected_sources: selection skips ornament
expansion/counting, while raw.push(source) still runs for every unselected note.
No executor repair is needed. Add a focused regression with two authored onsets,
a deliberately oversized unused ornament, Euclidean -> ProbabilityGate and the
raw-context Envelope: seeded input remains unused, raw count stays two, expanded
count is zero and only generated onsets 10/20 pass (zero is rejected). The test
passed. A focused independent reread checks that evidence against the actual
materialization loop and completes the review before acceptance.

### S007 native dependency reconciliation verification — 2026-10-22

The analyzer now exposes the selected terminal's active closure through both
note and scalar edges and a separate native non-edge view inventory. Native
tempo preparation consumes this inventory. Full-graph port/cycle validation,
topological ordering and the original V1-oriented inventory remain intact.
Source passthrough retains its explicit seeded-input requirement without a
synthetic node; generator-headed streams do not acquire that requirement.

Six integration tests cover incoming strum/Arpeggiator streams, source
passthrough, generator-to-Arpeggiator execution, connected raw-onset controls,
inactive versus active physical-rate clock requirements, and raw-onset context
without unused ornament expansion. The Project package passes 237 runnable
tests and ten compile-fail doctests. All fourteen Rust commands of the core
gate and five documentation/evidence/capability checks passed without compiler
warnings. After adding the final regression, format, Project Clippy and the
complete Project test suite passed again.

Claude's focused independent reread verified the actual raw materialization
path and the discriminating regression, refuted the initial allegation and
reported no consequential defects. The final read-only invocation exited zero,
with slash commands, MCP and delegation disabled. No review waiver was used.

This completes analyzer reconciliation only. It does not admit saved sources
or implement dependency-window/prehistory selection, final clipping, frame
projection, zero suppression/dispositions or causal event generation. Vibrato
and glide execution and the full model/catalog/copy/revision/identity/seed and
converter obligations remain open; S007/P07-R001 and Phase 10A remain active.

### S007 bounded musical-interval frame

The next saved-event compilation stage consumes the owned, exactly-once shaped
artifact and resolves candidate musical intervals before Sound Core frame
projection or exact-reference issuance. Start from ProjectDocument through one
new preparation entry point, so the source placement, both pass coordinates,
generator window, limits and original work capacity are known. Keep the complete
request and namespace in the result, including empty output. This is not a
saved-source admission proof, activation, seek or a complete query context.
Existing preparation entry points and shipping refusals remain unchanged.

Use separate typed onset-selection bounds [start, end) and an explicit release
boundary at or after that end. Empty onset selection is valid; reversed bounds
or an earlier release boundary refuse construction. Selection bounds must lie
inside the supplied generator window, or preparation refuses before evaluation.
This necessary containment is not sufficient for generated-prehistory coverage:
delayed/transformed material can depend on earlier triggers. Preserve the actual
generator window in the result and keep that stronger source-context obligation
open. No caller may infer full playback-window coverage from this artifact.

For a finite effective duration, compute the source end by checked i128 addition
before selection; overflow refuses even for an otherwise unselected record.
Suppress an explicit zero (authored or computed); otherwise select by unchanged
source onset only. Never clamp a note start to the lower selection bound or
synthesize a chase note. A selected positive finite interval ends at the lesser
of its natural end and the release boundary. An absent duration ends at the
explicit release boundary, without guessing from another note's pitch. Choosing
selection and release bounds is a future compiler/owner policy, not a default
pass or placement truncation. Finite tails can therefore extend past the onset
selection end. Glide/vibrato retain their original onset epoch.

Record a typed release reason: Natural, ReleaseBoundary (a strictly shortened
finite end), or UntilBoundary. An exactly equal natural end remains Natural.
Do not make legato joins or infer session boundary events. The later owner must
qualify boundary release versus compiled release coexistence before publication.
Any chosen native tail/placement policy that differs from V1 requires a converter
disposition; this component selects no such automatic policy.

Preserve every shaped record in one ordered disposition list, as either a
privately constructed positive interval or suppression with its complete shaped
intent and a reason. Zero-duration suppression takes precedence over outside-
selection suppression. Suppression affects this stage and subsequent edge
emission only: raw source onsets may already have influenced controls upstream.
Retain full occurrence identity, effective scalars, vibrato/glide/legato and all
preparation diagnostics. Use distinct private-wrapper start/end types rather
than bare LocalNoteTick effective endpoints, with explicit conversion getters
and compile-fail substitution tests. Retained shaped intent is diagnostic input;
it must not be consumed as an effective interval aggregate.

The output is one alternative candidate for the named scope, never a concatenable
admitted stream. There is no merge/publication API here. A future full compiler
must reject duplicate full logical occurrences across candidates before issuing
references. Within this preparation reject repeated logical occurrences too.
Disjoint onset selections using the same source context and release boundary
select each occurrence only once and leave its release unchanged; head-clipping
is forbidden, so window partitioning cannot manufacture a second onset. Source-
context partition invariance is not claimed for independently evaluated generator
windows. The final compiler's uniqueness and context checks remain mandatory.

The stage moves the owned shaped records rather than retaining a second vector.
It runs off-thread and returns no partial artifact. Charge one extra work unit
per shaped record, including suppressions, against the original caller capacity;
this is a declared admission unit, not a CPU measurement. Preserve that capacity
and optional failing node in work diagnostics from every upstream stage. Document
and external allocation authority remain unchanged on error. No compiled
reference, engine dependency or sample coordinate is introduced. Later frame
projection must also report/suppress collapsed intervals before reference issue.

Falsifiers: zero becomes positive; an absent duration becomes a guessed gate;
selection shifts a start or changes a neighbour; finite tails are cut at the
selection end; natural and boundary endings become indistinguishable; retained
intent/identity or equal-onset order changes; unchecked endpoints wrap; an
invalid selection/generator/release relation passes; diagnostics lose caller
capacity; failure returns partial output; a candidate claims admission or full
prehistory. Ask an independent design reader to challenge these laws before
implementation. False behavioral claims, contradictions or an unfillable
contract block acceptance; optional detail does not. Use the core Rust/evidence
gate and independent uncommitted review before commit. The entire Phase 10A
requirement matrix remains active.

The initial design consultation found that one intersecting cut conflated onset
selection and tail policy, head clipping silently introduced chase semantics,
end causes and context were lost, cloned/chopped candidates lacked a composition
law, the zero-isolation claim overstated upstream behavior, and endpoint/budget
interfaces needed qualification. The corrected frame above separates selection
from release, never shifts starts, retains reasons/context, states candidate
uniqueness/composition obligations and confines zero suppression to this stage.
A focused independent reread must confirm those repairs before implementation.

The focused design reread exited zero and found no blocking defect in the
corrected frame. Optional interface advice is adopted: positive intervals expose
effective velocity and retained voice intent directly, with pre-interval duration
available only through explicitly diagnostic shaped_intent. Generator containment
checks start >= window.start and end <= window.end. The Arpeggiator's own finite
window-end hold remains source-generation context, not this stage's release rule.

### S007 bounded musical-interval verification — 2026-10-22

Implemented prepare_note_intervals from ProjectDocument through the complete
shaped pipeline. It retains namespace and the complete source/selection/release
request, checks generator containment before evaluating sources, rejects repeated
logical occurrences, and moves each shaped record into one ordered disposition.
Privately constructed positive intervals keep their original onset, typed start
and end, effective velocity, voice intent and Natural/ReleaseBoundary/
UntilBoundary reason. Suppressions retain their complete shaped intent and a
ZeroDuration or OutsideSelection reason. The result exposes no unlabelled
pre-interval output aggregate. No persisted fields, dependencies, shipping
consumer, sample-time authority or compiled-reference issuance changed.

Eight integration tests and one endpoint-overflow unit test cover the stated
bounds, release, zero, order, source-context partition and budget laws. Two new
compile-fail tests distinguish prepared endpoints from source/start coordinates.
The Project package passes 246 runnable tests and twelve compile-fail doctests.
All 22 Rust commands of the complete repository gate and all five documentation,
evidence and capability checks passed on Linux without compiler warnings.

Claude's independent design consultation identified the initial cut/activation/
context holes; the focused corrected-design read accepted their resolution.
Its independent uncommitted implementation review found no consequential defect
and confirmed that the budget test really exercises a failing Script node.
All three read-only invocations exited zero with MCP, slash commands and
delegation disabled. No review waiver was used. Optional observations do not
block acceptance: the tail test uses zip without its own length assertion
(other disposition tests assert cardinality); duplicate/full-i128-overflow
errors are defensive paths currently unreachable from validated document inputs;
the overflow helper itself is tested. The verification record is supplied here.

This completes candidate musical-interval resolution only. Choosing native pass,
placement and transport release policy, qualifying generated prehistory, final
clock/frame projection and frame-collapse dispositions, cross-candidate identity
checks, causal edge generation and exact-stream source admission remain required.
Vibrato/glide execution, fidelity/converter qualification and the complete
catalog/model/copy/revision/identity/seed requirements also remain open. Neither
S007/P07-R001 nor Phase 10A is complete, and saved-source consumer refusals remain.

### S007 Sound Core frame-projection frame

Add bounded off-thread musical-interval projection to Sound Core's tempo module,
where the existing sample conversion already lives. It accepts positive absolute
MusicalTick intervals with opaque owned caller payloads, plus explicitly omitted
payloads, and consumes one owned TempoMap. It has no Project dependency and adds
no workspace member, manifest edge or shipping consumer. Project integration is
qualified through the existing tests/document.rs dev-only oracle. ADR-0056 and
its resolved dependency/source checks stay unchanged; ADR-0020 remains deferred.

The Project adapter in that conformance test starts from one immutable document,
prepares the complete NoteIntervalRequest sources and placement/pass bindings,
and constructs the full Sound tempo map from that same borrow. Add a consuming
Project API returning owned dispositions and a privately constructed diagnostic
context (namespace, request, sources, counts, diagnostics and source work). Move
records through the boundary without retaining a second shaped vector. This is
an actual Project/Sound projection conformance case, not a shipping compiler.
A complete native compiler/owner and its total source/projection budget remain
required before saved-source admission; this component does not claim them.

Core's projection accepts the complete merged batch before converting anything,
not separately projected per-placement fragments. Its owned output retains the
exact TempoMap, publicly readable sample rate and every queried absolute musical
interval, together with the original payload and ordered disposition. This
preserves the mapping authority at hand-off without treating namespace as a
revision or attempting semantic equality of separately built maps. There is no
concatenation, publication or alternate-map constructor for prepared output.
A later consumer must take this coherent artifact and use its map/rate; merging
batches from different maps or adding intervals requires a fresh complete
projection, including the cross-candidate observed-order check.

For each positive absolute musical interval call TempoMap::position_of on both
endpoints. Its current domain, full tempo-map prefix and single half-away-from-
zero frame rounding remain the sole sample conversion. Project integration
first translates local endpoints through the placement/pass binding with
checked signed arithmetic, rejecting negative/non-u64 song coordinates before
constructing MusicalTick. Never round origin and local duration independently,
clamp a negative selected point, synthesize a chase note or reset the tempo map
at a placement. Keep local intent and release cause in the opaque Project payload.

Check observed musical-point order across every queried endpoint in the complete
batch, including nonadjacent lookahead from different placements. Greater musical
time cannot map to an earlier frame; equal frames are permitted. Equal projected
endpoints produce an explicit collapsed-frame disposition with the full original
absolute interval and owned payload. Project's earlier musical suppressions pass
through as omitted payloads without clock queries. An inversion or unrepresentable
point refuses the entire preparation. No reference or on/off edge is issued.
Opaque payload identity, seed, voice or source semantics are not interpreted by
Core; a final compiler still checks full logical uniqueness and source context.

Use typed projection limits for input count and work. Count every input,
including omissions, before allocating output; charge one work unit per retained
tempo segment, one per input and two per positive interval, cached or not. These
are declared preparation units, not CPU/latency measurements. The already-built
map's memory belongs to its constructor; the input/output/observed-point count
is bounded by the supplied input capacity. Return no partial prepared output.
Project's source stage validates the existing portable arithmetic environment;
Core's standalone projection must also validate it before calling the map, even
for an empty batch. Do not add unsafe or real-time work.

Falsifiers: dependency/source guards change meaning; a second document supplies
the conformance case's clock/binding; local and frame positions substitute
implicitly; conversion differs from TempoMap at nonzero placements/repeats or
ramps; origin/local rounding replaces absolute conversion; a collapsed interval
becomes positive; an observed cross-input inversion passes; map/rate/absolute
coordinates are lost; caller payload order/content changes; negative coordinates
saturate; a capacity failure yields partial output; or this candidate is claimed
as source admission. Require focused independent design reread, then independent
uncommitted review and the complete repository gate. Contradictory or unfillable
clock/ownership claims block acceptance; optional detail does not. Full Phase
10A obligations, final causal edges, native owner, generated prehistory, automatic
cuts, cross-candidate identities, voice execution and total compiler admission
remain active.

The initial independent design challenge found that the proposed normal-edge
adapter crate would violate ADR-0056, the output dropped its mapping authority,
and per-placement order checks could miss cross-candidate inversions. That
proposal is withdrawn without changing any dependency guard or asking to weaken
it. The corrected frame keeps the projection in Core, owns the map/rate and
absolute coordinates, and projects the whole merged batch once. The Project
conformance test remains inside the existing dev-only oracle permission. A
focused reread checks these repairs before implementation.

The focused design reread exited zero and found no blocking defect. Its map-
construction caveat remains explicit: Core checks the current thread before
queries, not the earlier environment that built a supplied map. The Project
conformance adapter probes before both construction and querying. No general
cross-thread map-construction certificate is claimed. Projection uses its own
positive absolute range type because the existing recording interval belongs to
the simulated-ingress feature; no feature forwarding or dependency guard changes
are introduced. The implementation adds a real extreme-ramp inversion fixture:
two inputs each project successfully alone, but their merged queried endpoints
reverse order and the complete batch refuses. This checks the actual TempoMap
alongside the observed-point neighbor tests, without changing ADR-0049's law.

### S007 Sound Core frame-projection verification — 2026-10-22

Implemented tempo::projection::project_intervals in Sound Core with positive
absolute ProjectionInterval inputs and opaque owned payloads. The prepared batch
owns its exact TempoMap, exposes its sample rate and retains every projected
absolute interval. Ordered dispositions distinguish positive frame pairs,
collapsed pairs and upstream omissions. Cached and uncached endpoint visits
participate in the declared work count. The observed-point map checks both
neighbors across the whole input batch before insertion; a failure returns no
partial artifact. No reference, event edge, engine epoch or publication owner is
created. Existing tempo rounding and dependency/source guards are unchanged.

Project exposes into_compilation_parts to move the dispositions and their
privately constructed source/diagnostic context. Four new tests in the existing
dev-only conformance file prepare sources, placement/pass bindings and the
full tempo map from one immutable document. They cover absolute single rounding
(25 frames rather than independently rounded 13 + 13), repeated placements,
ramp projection with the full map retained (zero-time override and trailing
declaration included) at 44.1/48/96 kHz, negative local
lead-ins translated before the absolute-domain check, retained context/identity,
and musical-zero versus frame-collapse dispositions. The rational ideal is not
substituted for Sound's actual floating-point expression near a half-frame.

Seven Core integration tests, one observed-point unit test and two compile-fail
doctests qualify positive ranges, moved non-Clone payloads, map/rate retention,
input/work limits including omissions and cache hits, empty-batch FP refusal,
domain refusal, collapsed neighbours and the real cross-input ramp inversion.
The Project package passes 250 runnable tests and twelve compile-fail doctests.
All 22 Rust commands of the complete repository gate and all five documentation,
evidence and capability checks passed without compiler warnings. The headless
check initially loaded obsolete metadata lacking both new APIs; preserving and
regenerating only those two metadata files made the identical command pass with
no source change, after which the remaining configuration gate passed.

The independent design challenge rejected the initial normal-edge adapter and
missing mapping/cross-input context. The corrected-design reread and fresh
uncommitted implementation review found no consequential defects. These three
qualifying read-only invocations exited zero with MCP, slash commands and
delegation disabled. An earlier implementation-review invocation was cancelled
after a targeted test exposed its incorrect one-segment work budget; it is not
counted as a review. The corrected two-segment regression and complete gate
passed before acceptance. No review waiver was used. Optional public diagnostic
fields grant no capability. Keep the conformance adapter's tempo-capacity check:
source preparation need not build a tempo clock when no active node requires it.

This completes bounded Core frame projection and its Project conformance bridge,
not the native compiler or saved-source admission. Total composite source and
projection budgets, full snapshot revisions and cross-candidate identity checks,
causal merged event edges, exact-reference assignment, automatic cuts and
generated prehistory, voice/vibrato/glide execution, fidelity/converter work and
the remaining catalog/model/copy/identity/seed requirements remain active.
S007/P07-R001 and Phase 10A stay open; no shipping consumer was enabled.

### S007 exact note-edge compilation frame

Connect the owned whole-batch Core projection to S008's existing exact compiled
stream admission, without another lifecycle, caller-supplied issuer, normal
edge or shipping consumer. Add an off-thread builder under schedule::exact.
It consumes one PreparedIntervalProjection<T>; T implements a borrowed intent
trait exposing its full logical key and optional typed note target. Key: Ord
compares the complete identity. The key has one source in T, never a separately
stored duplicate. Project's test-local wrapper returns the occurrence directly
from its retained NoteIntervalDisposition, satisfying the orphan rule without
cloning a second key. Core does not hash/compact the key or use it as a seed.
A target has NoteSlot, KeyIdentity and validated velocity. Snapshot its value
once during preflight; subsequent edge generation uses that checked snapshot.
The trait requires a stable key and a lawful ordering during preparation.

Before issuing references, reject duplicate full keys across every input,
including omissions/collapses; reject every supplied foreign-plan target;
require a target for every positive frame interval; compare the retained map's
sample-rate bits with CompiledPlan. None is explicit absence, allowed only when
no edges emit. Whole-input validation does not let a suppressed note emit or
join anything. Preflight errors name original projection input indices. An
admission refusal retains the sorted edge-to-input table for any indexed Core
cause; rate, global capacity and issuer-space errors apply to the whole batch.
Indices are diagnostics/order positions, never persistent identities or seeds.

Each positive frame interval issues one fresh transient exact reference and two
edges with the same target/key/reference. Omitted/collapsed inputs issue none.
Retain the per-input optional-reference table, sorted edge-to-input table,
complete owned projection/map/rate/source intent and admitted exact stream in
one privately constructed output. Create a local issuer after source/target/
count/work preflight. Its nonce can be consumed on later admission failure;
it is never reused and is not Project allocation or runtime NoteIdentity.
No external issuer, document or runtime minter is mutated. Empty and entirely
suppressed batches yield an empty admitted stream and no note references;
an issuer nonce is still required by the existing exact admission API.

This new finite note-only producer emits in the order
(PlanPosition, release-before-start, absolute musical tick, input order).
Musical ticks therefore order equal-kind events even after frame quantization.
Only events equal in frame, kind and musical tick use input order: it is an
explicit caller-declared tie order that can affect stealing and rendered audio,
not evidence of canonical Project track/placement order. That native compiler
obligation remains. Own edges have distinct frames, preserving causality.
The conformance request slice is fixture order, not semantic-order qualification.

This release-first law differs intentionally from Phase 9's V1 keyed lowering:
it reverses note-on-first at equal musical ticks and removes a sub-frame overlap
when an earlier onset and later release quantize onto one frame. Keep that native
quantization difference as a converter/fidelity obligation; do not alter Phase 9
or ADR-0023's cross-producer rules. Different-tick starts within one frame follow
musical order regardless of input permutation. Controller/automation/bend/
expression and legato joining remain unimplemented by this note-only builder.

Use typed event-count/work limits before edge/reference allocation. The work
includes projection's recorded work, one preflight visit and one reference-table
entry per input, one unit per issued reference, and one generation plus one
ordering unit per edge. These are declared bookkeeping units, not comparisons,
CPU/latency or total compiler cost. Generic-key comparison, existing admission's
hash/lifetime/steal walk and complete Project source execution still need their
own composite admission qualification. Existing exact admission checks its
per-quantum share and full lifecycle. Return no partial stream or keyed fallback.

Qualify actual rendering through prepare_exact and the ordinary arbiter/renderer
with plan anchor PlanPosition::ZERO; the session owns the engine-time anchor,
not the retained tempo map. Crossing equal-key notes use at least two voices,
no stealing and distinguishable velocities; compare their render with the sum
of each alone and with the wrong keyed pairing. At full one-voice capacity,
a release/retrigger tie under Oldest must produce zero released-after-steal.
Callback partitions must preserve samples. Test musical-tick tie ordering,
explicit equal-tick input ties, omitted/collapsed references, full-key duplicates,
missing/foreign/rate targets and event/work refusals. Project conformance uses
real full occurrences from one captured document and an explicitly fixture
voice; it does not claim a canonical patch compiler. Its note-target adapter
refuses legato, glide or vibrato intent rather than silently dropping it.

Falsifiers: identity aliases or a key disagrees with source intent; a collapsed
input obtains a reference; a later release ends a different equal-key note;
quantized different-tick starts follow storage order; exact equal-time input
order is falsely claimed inaudible; full-capacity release ties steal; foreign
bindings/rates pass; refusal changes runtime minters; work resets; source voice
intent is silently ignored; or the artifact claims native source/seek/loop/mixed
admission. Require focused independent design reread before implementation,
independent uncommitted review and the complete repository gate. Contradictory
or unfillable contracts block; optional detail does not. Full Phase 10A remains.

The initial design consultation accepted Core admission compatibility and found
ordering and duplicate-key authority holes. The corrected frame retains musical
ticks in the tie key, declares caller tie order audible, reads identity directly
from source intent, retains admission error mappings, names native V1 differences
and session anchoring, limits the bookkeeping claim, strengthens rendering
falsifiers and refuses unexecuted Project voice intent. The focused reread checks
these identity/ordering repairs before the boundary is implemented.

The focused design reread exited zero and found no blocking defect. The linear
test voice has no voice-index seed or post-sum gain, so the two-term render can
be compared bit-for-bit with the sum of each source alone. A separate Oldest
test demonstrates the audible effect of explicit exact-tick input order; no
permutation-invariance claim is made there. The implementation keeps borrowed
keys in a BTreeMap and snapshots each target exactly once. The Core builder
retains its whole projection directly; no Project dependency or new projection
decomposition API is required.

The independent implementation review accepted the code and matrix changes and
found one consequential test gap: equal-tick release/retrigger tests could not
distinguish release-first from musical-tick-first ordering. Add the one-voice
Oldest case A = [0,14), B = [11,200) at 30000 BPM/48 kHz; release tick 14 and
start tick 11 both project to frame 1. Assert zero releases after steal and the
release-before-start edge order. The repaired nine-test Core suite passes.
A temporary tick-first sort-key mutation makes this new test fail with one
release after steal; the reviewed implementation is restored byte-for-byte and
the complete Core integration suite passes again. A focused independent reread
checks this falsifier repair; the rest of the implementation review is retained.

### S007 exact note-edge compilation verification — 2026-10-22

Implemented schedule::exact::notes::admit_projected_notes over one owned projected
batch and the existing exact-stream admission. A borrowed intent trait reads the
full logical key from its sole source and snapshots each typed target once.
Preflight checks every input's key and supplied plan binding, positive-frame
target presence, sample-rate bits, finite event capacity and projection-inclusive
bookkeeping work. Only positive intervals receive fresh references and paired
on/off edges. The result retains projection/map/source payloads, optional
per-input references, sorted edge origins and the admitted stream; admission
failures retain edge origins too. No external runtime minter is changed.

Edges follow frame, release-first, absolute musical tick and declared input tie
order. This is the new note-only producer's policy, not a change to Phase 9 or
ADR-0023. The frame above records the intentional equal-tick/sub-frame native
ordering differences and remaining converter qualification. No native global
track/placement tie-order or complete compiler-cost claim is inferred.

Nine Core integration tests pass. Crossing equal-key voices with different
velocities render as the bit-identical sum of each alone in the linear fixture,
and differ from the wrong keyed newest-first pairing. Irregular callback
partitions preserve samples; an omitted source changes no audio. Full-capacity
exact-tick and quantized different-tick release/retrigger cases produce no
release-after-steal. Exact-tick caller order is separately proven audible under
Oldest. Other cases qualify one-shot target snapshots, namespace-aware full
keys, omitted/collapsed/empty references, binding/rate/event/work refusals and
admission error origins while an existing runtime stream remains usable.

Two new Project tests use source-owned LogicalNoteOccurrence values directly,
checked key/velocity conversion and a clearly labelled fixture voice through
the ordinary renderer. The note-target adapter refuses unexecuted legato, glide
and vibrato intent. It is test-only and does not lower the authored patch. The
Project package passes 252 runnable tests and twelve compile-fail doctests.
All 22 Rust commands of the complete repository gate and all five documentation,
evidence and capability checks passed without compiler warnings after the test
repair. The recurring obsolete Core check metadata was preserved/regenerated;
the identical headless command then passed without a source workaround.

Claude independently challenged the initial identity/order design, accepted its
focused repair, reviewed the implementation and identified the missing
different-tick falsifier. The focused implementation reread accepted that test
and its mutation evidence with no consequential defect remaining. All four
qualifying read-only invocations exited zero with MCP, slash commands and
delegation disabled; no review waiver was used. The mutation produces one
unwanted steal under tick-first ordering; the restored implementation produces
zero. The exact one-line mutation diff and restored source hash were preserved
with the local verification logs, and the final source hash was checked again.

This completes the finite Core note-edge builder and Project occurrence
conformance, not the native saved-source compiler or P07-R001. Snapshot revisions,
native cross-track semantic order and context, total composite admission,
automatic cut/generated-prehistory policy, control/automation/voice event merging,
vibrato/glide/legato execution, full sound-node/Script seed bridging, fidelity
conversion and the remaining catalog/model/copy requirements remain active.
S007 and Phase 10A stay open. No manifest, persisted/wire contract, dependency
guard or shipping consumer changed.

## PID-INV-005: Canonical Control/Audio Script identity frame

The existing Project `LogicalNodeIdentity` retains namespace and positive local
ordinal, but Core Script seeds still use the compact IR `NodeId`. Implement an
additive canonical Script constructor carrying an immutable, full-width logical
node identity and a positive script-state selector for that node's single
program. The selector does not disambiguate duplicate canonical node claims. Core owns its
plain input types, without a normal Project dependency. Its existing constructor
continues to serve experimental callers with its unchanged seed law. Canonical
Control/Audio compilation must retain the complete logical value, and seed from
project seed, both namespace halves, all node/state bits and declared voice
identity. Compact IR IDs, program order, runtime tables and source text are not
seed inputs. A domain-separated ordered SplitMix64 fold is a seed hash, never a
replacement identity or a collision-free promise. The canonical constructor is
not the ADR-0060 authored Note seed route; refuse canonical Note compilation.

Falsifiers: rendering changes when only compact IDs or declaration/partition
order change; changing either namespace half or high node/state bits has no
observable effect in the selected fixed fixtures; an independent byte/word
oracle disagrees; zero canonical ordinals enter a program; two compact Script
nodes claim one canonical node; failed compilation mutates the retained identity;
or the completed program loses its logical identity. Use both Audio and Control
runtime paths, retain legacy seed regression coverage, and compare actual output
bits. Do not infer cross-platform floating-point qualification from these tests.

The Project-to-Core conformance adapter remains in the already-permitted
`tests/document.rs`; no shipping consumer, format, dependency, or persisted
meaning changes. Existing Script parameter reservations remain experimental local
keys; this step does not claim their missing canonical schema/persistence, full
native/derived-node identity mapping, revision ownership, or the complete
PID-INV-005 bridge. Those remain required for Phase 10A. A false seed/identity
claim, alias, accidental Note admission or unimplementable contract blocks this
step; optional implementation detail does not.

### Identity frame consultation and resolved choices

The fresh read-only Claude consultation found three blocking gaps: the older
SOUND-INV-028 NodeId wording conflicted with PID's full-width law; Project has no
owner or persistence for a Script-state selector yet; and relational legacy
randomness tests did not pin the old mixer. Reconcile SOUND-INV-028/029 with PID,
explicitly retain state-selector ownership/persistence as unfinished, and capture
a pre-dispatch legacy golden against the unchanged implementation. A zero
canonical node ordinal or state selector is refused by checked Core constructors;
legacy state selector zero remains supported. The selector selects one program's
stream, not an additional node. Derived processing nodes remain a separate mapping.

Use a consuming IR-node rebinding method that preserves retained parameter keys;
canonical seed inputs remain unchanged, while experimental seeds retain their
existing compact-ID dependence. Test only independently observed Script outputs
when changing compact IDs, avoiding floating-point fan-in ordering effects. Keep
full canonical identity on both ScriptProgram and PreparedScript. The prepared
resource size participates in existing accounting; ScriptProgram is an off-thread
compilation artifact and is not retained by CompiledPlan. Canonical Note
compilation refuses before mutation. Experimental IR may still mix identity
styles, but no saved canonical consumer is enabled or qualified; its future
admission must refuse legacy Script inputs. The Project adapter refuses a missing
project seed and is explicitly an identity conformance probe, not patch lowering.

The canonical seed fold starts with SplitMix64(project_seed XOR
0x5049445343520001), then applies SplitMix64(previous XOR word) to, in order,
namespace high half, namespace low half, positive node ordinal and positive
state selector. Namespace halves are unsigned big-endian 64-bit words. The domain
constant identifies the canonical Script/node law; only node identities can enter
this typed path. Voice folding and VM register initialization retain their
existing law. The whole identity remains separate from the resulting 64-bit hash.
The final independent uncommitted read must cover these repairs, specification,
implementation and evidence together.

### Canonical Script identity implementation and development evidence

Core now retains the complete namespace/ordinal in a checked node-only input,
with a checked positive state selector in `CanonicalScriptIdentity`. Script
compilation dispatches explicitly between canonical and experimental seed laws;
`with_ir_node` preserves all local parameter reservations for recompilation.
Graph IR refuses two Script resources claiming one canonical node, even with
different state selectors, while equal ordinals in distinct namespaces remain
distinct. Both compiled and prepared programs retain the full canonical value;
no seed hash is used for equality or duplicate detection. No audio-thread lookup,
allocation, locking, seed reconstruction, or new dependency is introduced.

Six `logical_script_identity` integration tests observe actual Control/Audio
random output under recompilation, compact IDs zero/u32::MAX, reversed declaration
order, one-sample and uneven callbacks, and each selected full-width seed input
change. They also cover duplicate-node refusal, zero boundaries, retained removed
parameter keys, failure atomicity, canonical Note refusal and offline latency
compensation. An initial offline assertion incorrectly inspected sample 64 of an
already latency-compensated result; the corrected test compares that whole result
to direct stream output after its 64-frame latency and checks its first sample.
The production seed code did not change for this test correction.

The independent Python oracle `scripts/project_script_seed_oracle.py` pins the
canonical program seed `0ed34931f292b17e`, voice-0 seed `089f8c43de1b2601`, voice-7
seed `b975b5c6bf3fd818` and first VM draw bits `3f63173e`. The Core integration
tests pin the first-draw bits. Two Core unit tests pin
the program/voice seeds, test single-bit changes across every namespace byte and
all 64 node/state bits, and retain the experimental golden `9f294d18645a2571` calculated
from the original seed law before dispatch was changed. The passing test log
alone does not certify which source bytes a compiler read; the independent final
review instead verifies directly that the experimental mixer is unchanged. The Project test-only identity
probe exercises validated-root reorder/semantic round trip, a separate full-width
typed input and explicit missing-seed refusal; it compiles a probe program rather
than claiming to lower the authored oscillator into a Script. Targeted Project
checks pass 253 runnable tests and 12 compile-fail examples. These checks do not
replace the repository gate or independent final review.

### Final independent identity review

A fresh read-only Claude process reviewed the final uncommitted implementation,
Current Sound/PID contract reconciliation, oracle and conformance tests, including
the design consultation's consequential repairs. It exited successfully and
reported no blocking defects. Its wording findings were read before repair:
identify integration tests as the first-draw golden owner, limit the prepared-size
accounting claim to PreparedScript, and say duplicate Script programs rather than
duplicate canonical nodes. Author self-audit covers those wording repairs. The
review confirmed the legacy mixer is unchanged directly in the diff; the earlier
passing log alone is not a source-provenance certificate.

Author audit also strengthens canonical Note refusal with a valid experimental
Note program and the exact canonical refusal diagnostic, avoiding a false pass
from invalid source. This changes no production contract or behavior. Global
Control/Audio runtime coverage and voice-fold unit vectors do not qualify a
Voice-scope canonical renderer or its reset/migration behavior. That qualification,
full native/derived logical-node mapping, persisted Script-state/parameter
reservations and the other Phase 10A matrix obligations remain open.

### Canonical Script identity verification — 2026-10-22

The complete repository gate passes all 27 commands without warnings or errors:
22 Rust/configuration/MSRV commands, the deterministic evidence documentation
gate, its 49 unit tests, the 513-entry capability census and its 10 unit tests,
and diff whitespace validation. After strengthening the valid-Note refusal test,
rerun workspace Clippy, workspace tests and formatting all pass; the later
mixed-transfer Clippy/configuration commands already inspect the strengthened
fixture. The independent seed oracle and six targeted rendered integration tests
also pass. The initial Clippy failure was a redundant message-less `must_use`
attribute; its final message preserves the builder warning without a lint
exception. No cache repair, dependency/configuration change or review waiver was
needed. Final logs and command results are under
`/tmp/pertylizer-10a-sound-identity/`.

This implements the full logical Script input/seed/retention component and its
Global runtime conformance. It does not close Phase 10A: the complete requirement
matrix above, including canonical state/parameter ownership, native/derived-node
mapping and Voice-scope qualification, still governs completion.

## Canonical Script authoring and retained parameter history frame

Implement the missing Project ownership/persistence half of the canonical Script
identity boundary. Add a globally allocated, positive typed ScriptStateId entity,
owned by its Script graph node and included in the existing root census. This
entity selects the node's single program's random stream; it does not allow two
programs to claim one logical node. Source/domain/state and complete retained
parameter history belong to plain authoring data. Source syntax or unresolved
current compiled interfaces must not prevent valid editing-only documents from
round-tripping. Keep arbitrary UTF-8 source text, including text beyond compiler
limits, for editing-only repair; source admission belongs to compilation/host policy. Do not
store bytecode, prepared VM cells or compiled state layouts.

Use a node-local typed u16 ScriptParameterId reservation under ADR-0008, distinct
from globally allocated entity ordinals and runtime parameter slots. Persist all
reserved names, including removed names, and an explicit required nullable next
ID: Some(0) is empty; None means the entire u16 space was consumed. Validate
unique ASCII identifier names, injective IDs, and the complete dense issued range
below that cursor. A truncated ledger without its promised rows must refuse.
Canonicalize row ordering without changing IDs. New reservation staging returns
a new value and publishes nothing on exhaustion; no API deletes or reassigns a
reservation. Explicit reservation-intent order may allocate new names but never
reassign existing ones.

Add a checked plain Core history import/export boundary and canonical constructor
that consumes validated history. Import must refuse duplicate/invalid names,
aliased IDs, missing issued rows and entries beyond the explicit cursor. Export
must preserve removed names and exhaustion. Experimental source-edit compilation
retains its staged allocation law. Canonical compilation instead refuses any unreserved declared name and never allocates or
changes the saved ledger. Project's conformance adapter stays in tests/document.rs, restoring real Script identity/history and checking
parameter IDs across source reorder, removal, rename, save/reload and IR rebinding.
No new normal dependency edge or shipping reader/compiler is enabled.

Falsifiers: a reservation silently changes target after reload/recompile; a
failed reservation/compile changes active data; a zero/duplicate state
entity or an unowned state entity enters a document; source-invalid editing data cannot survive validation;
an unknown/missing/malformed schema field is ignored; output depends on declaration
or reservation storage order; or cursor exhaustion wraps/reuses a removed ID.
Use root semantic round trips, exact rejection fixtures and the actual Core
compiler. The stopping rule is a false claim, reference/identity alias or missing
contract an implementer cannot fill; optional detail does not block this step.

This is the canonical Script authoring foundation, not full native Script
lowering. Stable external source bindings, active interface/parameter-value
execution, native/derived mapping, Voice runtime qualification, the remaining
retained DSP catalogue and the complete Phase 10A matrix remain required. Keep
all current named saved-input refusals until their full obligations are met.

### Authoring frame consultation and allocation authority repair

The fresh Claude consultation found two blocking holes: compile-success-driven
writeback would let a runtime observation mutate canonical content, and undo
could restore a lower local allocation cursor. Read these findings before
implementation of the Project boundary. The initial Core history import/export
prototype does not settle either ownership question; repair canonical compilation
before admitting its conformance adapter.

Choose an explicit Application source-commit operation with plain inputs
`source` and `reserve_names` (ordered typed parameter names). The latter is an
explicit authoring intent, never a compiler/host/graph result or editor-buffer
observation. Staging reserves those names, retaining every previous name and ID;
publication commits source and complete history together. Missing names remain
valid editing-only authored data but canonical lowering refuses them. A GUI or
CLI must submit the same explicit operation inputs for the same revision; no
reservation occurs because a runtime compiler happens to run. This primitive
supports the future Phase 10B operation without claiming that service exists.
Invalid/oversized source text remains saved; validation does not invoke a parser
or compiler. Note Grid Script remains on its separate authored occurrence law.

Classify the local reservation cursor and tombstones as non-decreasing allocation
history. A logical-node-qualified retained Application authority protects them
across source commits and content restoration, rejecting stale prepared changes.
Undo/redo keeps the longer compatible complete prefix, never removes names or
reassigns IDs, and refuses conflicting histories rather than renumbering either.
State/entity allocation still uses the common global allocator. Deleting or
restoring content cannot authorize reuse while this authority is retained;
10C must retain the corresponding authority/floor for absent nodes and across
Script-state identity replacement; runtime parameter addresses are node-local,
so a state replacement never releases the node's reserved IDs.
Reopening starts from the saved complete history under a fresh Application
instance; missing history is not rebuilt from currently active source names.

Reconcile Current APP/SOUND and the living master-plan paragraph with these
canonical rules, distinguishing ADR-0008's Phase 7 experimental allocator from
read-only canonical compilation. Local reservation IDs and the required nullable
cursor encode as canonical decimal JSON strings, including zero, bounded to u16;
only the new globally allocated ScriptStateId uses positive PID entity encoding.
Automation still targets names, never these local numbers. Names reuse
ParameterKey's grammar. Trusted FormatReadLimits/host limits will bound input
storage; no compiler-size ceiling is silently made a validity rule.

### Authoring implementation and actual consumer checks

Project now embeds Control/Audio Script definitions in the closed graph schema,
with an allocator-issued ScriptStateId owned by the graph node, explicit domain
and audio layout, verbatim source and complete checked local name/ID history.
Zero global state IDs, duplicate owners and allocation-bound violations refuse
root publication. History uses a required nullable canonical decimal-string
cursor and explicit rows, checking every issued ID, duplicate name/ID and key
encoding; lexical serialization is independent of row storage order. UTF-8 text
is preserved without parsing or applying runtime compiler ceilings.

The non-serializable ScriptAuthoringAuthority stages explicit source/name intent,
retains a complete non-decreasing history, rejects stale prepared edits and
preserves that floor during content undo. The floor belongs to the logical node,
including across ScriptStateId changes: runtime local parameter addresses name
the node, not its random-state selector. The document-instance-qualified revision
authority is still a Phase 10A obligation. Complete operation publication/routing
and durable history services remain 10B/10C obligations, including removed-node authority retention; this
capability is a tested allocation primitive, not a claim those services exist.

Core imports/exports checked plain history and refuses unreserved canonical
parameters without allocation. Its previous experimental constructor keeps its
compile-success allocation behavior; all repository-local canonical tests are
updated to provide their authoring reservations. No shipping caller uses that
new canonical entry point, and no persisted/wire meaning or dependency edge
changes. Source/domain/state/history round trips feed the real Core compiler in
the already-permitted Project test adapter, with matching IDs after removal,
rename, reload and IR rebinding. An explicitly committed reservation survives a
later compile failure and undo, and the removed name regains its original ID.
Unreserved names and malformed/oversized source remain saved editing-only content
but refuse compilation. Control, mono Audio and stereo Audio domain/layout
restoration are checked. The initial stereo fixture accidentally used CV output
syntax; correction uses YAMS's existing out.left/out.right spelling without any
production change. The first root-test compile also needed an ordinary fixture
clone to end a borrow before moving the candidate.

Core history tests exercise malformed import, complete reconstruction and all
65,536 retained IDs; an existing final ID still compiles while a new canonical
name refuses without mutation. Project tests cover canonical encoding, required
and unknown fields, arbitrary source preservation, staging/undo/stale capabilities,
conflicting histories and permanent exhaustion without partial publication.

The final author audit keeps reservation history keyed by the logical node rather
than by the replaceable Script-state entity. The capability test restores another
state selector on the same node while retaining the longer history; namespace or
node mismatch still refuses. This closes a potential numeric-address alias when
an authored state selector changes. The canonical Rust parameter allocator change
is confined to the experimental Core and its repository-local test consumers;
shipping experimental consumers keep the original constructor and behavior.

### Final Script authoring independent review and bounded repairs

A fresh read-only Claude reviewed the uncommitted implementation, all new files,
Current APP/SOUND/master reconciliation and actual tests. It exited successfully,
reported no blocking defects, and confirmed B1 (compile-owned allocation) and B2
(cursor rewind under undo) are repaired in code rather than merely documented.
Its primitive/service distinction remains explicit: node ownership/publication
must be resolved by the caller, and 10B/10C must route restoration and retain the
floor while nodes are absent. The review requires no waiver.

Read its non-blocking findings before repair. Correct the earlier identity probe's
stale no-state-owner comment; qualify the matrix's compiler claim as test-only;
document ownership resolution on staging/restoration; test both node and namespace
mismatch; and assert exact Duplicate/BeyondHighWater census errors. Clarify that
source-commit preparation may derive explicit name intent from submitted source
alone with a deterministic host-independent parser; failure preserves source and
publishes no partial discovery. Runtime compile cadence still allocates nothing.
Correct the diagnostic-only invalid-name error to name the parameter rather than
misdescribe an invalid history. These repairs change no reviewed allocation,
identity, persistence or publication contract and receive author self-audit plus
affected gates rather than another broad independent review.

### Script authoring verification — 2026-10-22

The final complete repository gate passes all 27 commands without warnings or
errors: 22 Rust/configuration/MSRV commands, deterministic evidence documentation
validation, its 49 unit tests, the 513-entry capability census and its 10 unit
tests, and whitespace validation. The final run includes all bounded review
repairs. Project runs 264 tests and 12 compile-fail examples; new Core history
checks run three integration tests alongside the six prior logical Script render
checks and 13 experimental Script regressions. Independent Claude design and
uncommitted implementation reviews completed successfully, with no open blocking
finding or review waiver.

The first no-default configuration attempt read older Core/Project metadata that
lacked the new unconditional modules/APIs, despite passing compiled/test targets.
A verbose failing invocation identified exactly
`libsynth_engine_v2-5d68618775f52b4c.rmeta` and
`libsynth_project_v2-40ed602b668fb155.rmeta`. Both files and their hashes were
preserved before regenerating metadata. The regenerated configuration command
and final 27-command repository run pass. The separate review
repairs improve diagnostics, comments and fixtures; no feature, dependency, cfg
or compatibility workaround was added. Logs and final command results are under
`/tmp/pertylizer-10a-script-authoring/`.

This completes the Script source/state/parameter-history model and checked
allocation/restoration primitive. Full Phase 10A remains open under the complete
matrix, including the document-instance-qualified revision authority, external
Script bindings and values, native/derived Sound identity mapping, Voice runtime
qualification, the full retained catalogue/V1 map, central copy/remapping and the
remaining saved-note compiler/admission obligations. No saved canonical consumer
is enabled by these conformance tests.

## Application snapshot revision authority frame

Implement the explicit remaining APP-INV-001 / 10A snapshot obligation in the
provisional Application-side module, outside serialized ProjectDocument. Use
separate OpenInstanceId, RevisionOrdinal, ProjectRevision and ExpectedRevision
newtypes. The external token is exactly 32 lowercase hex digits, colon, canonical
unsigned decimal u64 (including zero). A parsed precondition is data, never
publication/allocation authority. Root persistence contains none of these values.

One Application-owned registry covers all opens in that Application lifetime.
It mints 128-bit tokens using trusted OS entropy (injectable for tests), uses
at most eight attempts, and remembers every successful token until
the registry ends, including retired opens. A trusted typed registry capacity
bounds retained token storage; exhaustion refuses rather than removing exclusions.
Reload/concurrent opens of identical namespaces still mint distinct tokens. This
is an application-lifetime scope, not a global uniqueness guarantee. This factory
prepares a new independent document owner; it does not expose active-project
replacement or bypass APP-INV-005's later host-retirement lifecycle.

Bind each published revision to immutable validated ProjectDocument and canonical
asset snapshot leases. Opening validates the complete candidate against the exact
captured assets before minting a token and starts at revision zero. Preparation
checks the instance-qualified expected revision, stages/validates the complete
candidate and all fallible storage off audio, and checks u64 counter exhaustion.
A prepared candidate exposes no proposed ProjectRevision: two unpublished
candidates must not claim the same authoritative revision for different content.
Serialized mutable-owner commit checks the captured base and private owner
capability again and swaps prepared state; only an actual changed publication
advances once. An unchanged normalized document retains the exact current
snapshot/revision and publishes no replacement asset set. Old snapshots keep
immutable content/assets after later commits or owner retirement.

Within an owner, candidate namespace changes refuse. Preserve the maximum global
entity allocation high-water and complete node-local Script reservation floors,
including temporarily absent nodes and Script-state identity changes. Conflicting
histories refuse rather than remap. Reconcile already-known asset identities by
encoding and actual bytes, never digest equality alone, before accepting incoming
capture data. This is a privileged publication primitive, not a public wire
operation: 10B typed operations must still validate authority, fresh creation IDs,
reference effects, resource budgets, operation results and history effects. Fresh
factory open does not discover unsaved floors from another independent lineage;
10D reload must carry the retained lineage floors before switching instances.

Falsifiers: equal authoritative revisions identify different snapshots within the
registry lifetime; concurrent/retained same-namespace opens alias; failed entropy,
eight collisions, registry/counter exhaustion, stale or foreign work changes the
active snapshot; content changes after capture; no-op advances a revision; older
Script/tempo document fields or canonical PCM/source-byte assets can be paired
with a newer revision; source histories or global
allocation rewind under restore; or a snapshot wrapper can be serialized as a
project. Check actual root edits, retained assets, two competing preparations,
content ABA, strict external encodings, controlled entropy/collisions and checked
counter boundaries. False claims, aliasing or an unimplementable contract block;
optional operation/service detail does not.

This implements revision-qualified immutable capture and its publication owner,
not the complete 10B operation facade, 10C history/save service, 10D open/ZIP codec,
10E wire boundary or runtime activation. No shipping consumer, dependency edge or
existing persisted/wire meaning changes. The entire 10A matrix remains the phase
completion criterion.

### Revision frame consultation and resolved boundaries

The fresh Claude consultation confirmed the token/registry/staging/ABA model but
required six clarifications, read before building the publication owner. Normalize
by canonicalizing, merging the global allocation maximum and compatible Script
histories, then validating the complete candidate during preparation. Compare
canonical serialized document bytes after normalization, so all authored bits,
including signed zero, count. This avoids relying on numeric PartialEq for
non-canonicalized floating fields. A ZoneGain +0/-0 fixture must advance revision.
A no-op at the maximum ordinal succeeds without advancing; a changed publication
at that boundary refuses. Unpublished preparations expose no proposed revision.

The global high-water floor only prevents rewind. This privileged snapshot
primitive cannot distinguish restoration of an absent entity from reuse of its
ordinal, and does not satisfy PID's complete
`delete_undo_trim_reload_never_reuses_committed_id` obligation. Fresh creation
admission still belongs to typed operations. Script floors additionally retain
the complete name/ID map, so conflicting restoration is refused. In-memory floor
ownership and instance/revision checks now land in the 10A foundation as required
by the master plan. The earlier 10B/10C deferrals refer to service routing and
durable retention: 10B routes operations through the guard, 10C protects history
and trimmed/absent owners, and 10D carries retained lineage into a fresh reload.

A revision owns exactly its document-referenced canonical asset closure (currently
all SamplingData.asset_references, including original source bytes), with required
encodings; unreferenced incoming payloads are not admitted into that revision.
A separate owner-lifetime index retains every previously admitted payload lease
for byte/encoding reconciliation, including after removal from a later revision.
It is not the current document's asset set or prepared DSP data. Compare actual
bytes on repeated AssetId; conflicting bytes or encodings refuse. Host resource
admission must account for this retained storage before enabling a consumer;
this primitive does not claim complete memory/admission-service qualification.
Old snapshots keep their exact referenced payload leases independently. Cache
keys spanning open owners must include OpenInstanceId rather than namespace.

The registry has at most eight total attempts, not eight retries. A minted token
remains excluded if the later active-open lifecycle is abandoned. Its lifetime
is one Application registry; no cross-application global uniqueness is claimed.
The concrete factory prepares an independent owner, not replacement of the active
runtime. All fallible normalization, asset closure/index preparation and encoded
comparison buffers precede publication. The counter-boundary test seam stays
private to tests and cannot restore/mint an arbitrary live ordinal in production.

### Revision owner implementation and development evidence

Application-side revision types and the retained registry are separate from the
serialized Root. Every owner starts at ordinal zero under a fresh registered
128-bit instance; strict expected-token parsing confers no publication authority.
The registry has an explicit trusted token capacity and exactly eight total
collision attempts, retaining exclusions after owner retirement. Snapshot handles
clone immutable document/asset leases; wrappers are deliberately not serializable.

The owner stages canonicalization, global high-water merging, complete Script
floor retention, reference-closure asset selection, owner-lifetime byte/encoding
reconciliation, root validation and canonical JSON comparison buffers before
publication. It compares serialized authored bits rather than relying on float
PartialEq, so signed zero is retained. A private checked-counter helper handles
MAX and no-op-at-MAX without a production ordinal-restore API. Commit repeats the
base check plus private owner custody and swaps prepared state, with no token
mint, encoding, validation or allocation after the last successful precondition.
Unpublished preparations expose a candidate document but no proposed revision.

The root conformance tests exercise same-namespace concurrent opens, retired
token exclusion, strict external preconditions, two competing preparations,
stale no-op, content ABA, normalized lower-high-water no-op, exact signed zero,
failed validation/namespace/entropy, asset closure/provenance lease retention,
absent-node Script floor conflicts and state replacement. Independent application
registries intentionally make no global uniqueness promise; private custody still
rejects their foreign drafts/handles even with coincident raw tokens. Four unit
tests cover encoding, eight-attempt/capacity/entropy behavior and u64 counter
boundaries. An asset-level simulated collision retains the old payload after
reference removal and refuses readmission with unequal bytes. Current targeted
Project checks pass 279 tests and 13 compile-fail examples. An initial test build
caught an ignored must-use asset ID; the repaired fixture uses it to assert that
unreferenced incoming payloads are absent from the published closure.

These are the 10A snapshot/metadata and publication primitives, not a shipping
facade or a replacement for 10B operation authority/fresh-ID/history admission.
The raw privileged snapshot path cannot distinguish restoration from same-kind
entity ID reuse. Full PID non-reuse, durable history/reload, runtime activation,
normal consumer admission and the rest of the 10A matrix remain governed by their
own requirements. The in-memory floor/revision foundation is now implemented;
earlier service deferrals do not move this 10A requirement into a later phase.

### Revision implementation review and focused repair scope

A fresh read-only Claude review accepted all M1-M6 corrections and found no
blocking defect in the final implementation. Read the findings before repair.
Clarify the earlier S004 sentence as 10B service routing rather than deferring the
10A checks themselves. Parsed ExpectedRevision now exposes only instance/ordinal
claims, never a ProjectRevision value manufactured from arbitrary input. Keep the
trusted entropy-injection hook as with NamespaceGenerator; ordinary production
open selects OS entropy and no wire consumer can supply a callback.

The admission index now skips byte scanning only for pointer-identical immutable
Arc payloads; independently admitted objects still compare actual bytes and
encoding, including simulated collisions. This avoids rescanning PCM data during
metadata-only edits. DSP graph canonicalization and Script-floor traversal now
share immutable/mutable graph iterators rather than a third location list. A
root test exercises patch, channel, master and return graph locations, reversed
node pools and an empty restored history in each. The absent-node restoration
also supplies empty history and verifies the complete retained prefix returns.
These identity/admission repairs require a focused independent reread.

A supplemental capture test recompiles old/new Script source and observes old/new
tempo through their own snapshots and revision checks. Its first version changed
only default tempo while the general fixture's tick-zero override still owned the
interval; the corrected fixture starts with an explicit override-free baseline.
This changes no production clock or revision behavior. Current targeted Project
checks pass 281 tests and 13 compile-fail examples. The counter/MAX proof remains
at the private helper used by prepare, with no public ordinal-restore API.

### Revision error-role repair after focused reread

The focused Claude reread confirmed the immutable-Arc fast path, graph iteration,
empty-history restore and source/tempo capture, but found one blocking false
claim: public error variants still exposed a parsed ExpectedRevision as a
ProjectRevision. Read and report that finding before repair. Preserve the stronger
role boundary by changing both ForeignInstance/StaleRevision `expected` fields
to ExpectedRevision, keeping `actual` as the owner's authoritative ProjectRevision.
A typed regression matches both errors and requires the expected field to remain
ExpectedRevision, so changing it back fails compilation. The clock-capture test
also rebuilds the old clock after publication, symmetrically with old Script
recompilation. No counter, allocation, asset or commit rule changes. This repair
requires a focused reread of the error-role boundary before acceptance.

### Revision owner final verification — 2026-10-22

The independent Claude error-role reread accepted the focused repair with no
remaining blocking finding. Parsed expected claims cannot produce authoritative
ProjectRevision values through public accessors or error fields. Instance-first
and full-revision checks remain in prepare and commit; immutable old source,
tempo and asset captures retain their original observations after publication.

All 27 verification commands passed: the complete repository gate, including
EVD-0016 evidence, mixed feature configurations and Rust 1.98, plus capability
coverage and its unit tests. Rust commands reported no compiler warnings. The
final targeted Project run passed 282 runnable tests and 13 compile-fail examples.
No Cargo metadata workaround or feature/configuration change was needed. Final
verification records are in /tmp/pertylizer-10a-revisions/quality-results.json;
these local logs supplement the checked-in conformance tests and are not durable
evidence artifacts required to reconstruct the implementation.

This completes the instance-qualified immutable snapshot and checked publication
primitive. Full PID creation/copy authority, complete retained catalogue coverage,
saved-input compilation/admission and the other Phase 10A matrix requirements
remain open. Operation routing, durable history and project ZIP codecs retain
their respective 10B, 10C and 10D owners. Phase 10A is not accepted or closed.

## Central duplication: owned-closure analysis frame

The next 10A implementation target is PID-INV-003's shared duplication/remapping
service. Begin with the validated ownership census rather than a second schema
list or a JSON field-name rewrite. Given explicitly selected typed entities,
compute the complete transitive owned closure, normalize overlapping roots and
retain deterministic entity order. An entity referenced by a member is not owned
merely because it is reachable through a reference: tuning, sample maps, buses,
tracks and shared Note Grid graphs require the later explicit binding policy.
Graph layouts are document-owned, so selecting a graph does not implicitly select
its referring layout. A product-level duplicate can explicitly add that layout
and its groups to the selection before closure analysis.

The closure is immutable derived analysis, not an allocation capability, a source
snapshot token or a complete copy request. Namespace qualification identifies the
local ordinal domain but does not prove the originating Application revision.
The later service must compute the closure from the captured source snapshot,
not accept a separately supplied closure based only on namespace equality. Derived
closures may compare equal across different revisions and carry no source custody.
The service must stage one fresh injective mapping and asset reconciliation,
rewrite all classified references and explicit orders, validate the whole destination and atomically publish content/allocation.
It must not expose this analysis as permission to publish a partial copy.

Falsifiers for the closure algorithm: a selected entity is missing or has the
wrong kind but analysis succeeds; a descendant is omitted; an ancestor, sibling
or unrelated document root is added; overlapping selections duplicate entities
or leave a nonminimal root frontier; storage/declaration order changes output;
or failed selection changes the census/allocation. Empty selection yields an
empty analysis and grants no publication authority. Use the already validated
acyclic ownership graph, an off-thread reverse owner index and iterative traversal
so a deep chain does not recurse on the process stack. Full model/reference
coverage and transactional copy conformance remain required after this step.

### Owned-closure review and test corrections

The independent read-only Claude review found no algorithm defect. Read its four
findings before repair: the root fixture did not independently exclude sidechain
returns or project automation; a high-water assertion inspected a new fixture;
a deep test could not deterministically prove stack behavior; and source custody
needed an explicit same-captured-snapshot requirement. The root test now compares
an independently enumerated exact instrument/patch/channel/graph/node/edge/Script
state set and explicitly excludes the present sidechain return graph and project
automation lanes. Remove the vacuous allocation assertion. The deep-chain test
checks complete results for 20,000 entities including the root; source inspection,
not an assumed stack overflow threshold, establishes that both census and closure traversal are
iterative. The frame now requires computing from the captured source snapshot;
namespace and derived closure equality cannot substitute for revision custody.
No production algorithm or current authority boundary changed in these repairs.

### Owned-closure verification — 2026-10-22

The focused Claude reread confirmed the four repairs and found only a minor
count error in the log. Correct it to 20,000 closure entities including the root
(19,999 descendants); this changes no algorithm, test or acceptance conclusion.
All 27 repository/evidence/capability commands passed without compiler warnings.
After the test repairs, repeat formatting, workspace Clippy and workspace tests,
plus the fast documentation gate and diff check; all six passed. Targeted Project
validation passes 287 runnable tests and 13 compile-fail examples. Local command
records are in /tmp/pertylizer-10a-closure/quality-results.json; reconstruction
relies on the checked-in source/tests rather than retaining those local logs.

The shared ownership-census analysis is implemented and reviewed. It is not the
complete duplication service: fresh injective mapping, exhaustive reference
classification/rewriting, typed external bindings, asset transfer and atomic
destination publication remain required. The full Phase 10A matrix stays open.

## Snapshot-bound copy identity planning frame

Continue the central PID-INV-003 service by capturing actual immutable source
and destination ProjectSnapshots and deriving the owned closure internally from
that source's validated census. Do not accept a caller-supplied closure qualified
only by namespace. Preserve the source document and its exact canonical asset
leases for all later reference rewriting; retain the captured destination for
owner-custody/current-revision checking before the later publication step.

Build one deterministic kind-preserving injective mapping in ascending source
ordinal order, allocating every owned entity through the existing checked global
AllocationBatch rather than introducing a second allocator implementation. The
finite EntityKind dispatch must be exhaustive, including ScriptState and NodeBindingSlot. Typed lookup
first validates the source kind/ordinal and then requires membership in the owned
closure; an external reference must not silently retain an equal ordinal through
this owned lookup. Local Script parameter reservations, parameter/port keys and
asset digests are not global entities and are not allocated by this map.

The same-namespace asymmetry required design consultation before code:
a captured source may be an independently edited file copy with a higher retained
allocation mark than the destination. Allocating above only the destination floor
could reproduce a source logical ID. Consulted rule: when namespaces match, stage
from the maximum source/destination retained high-water mark; otherwise stage
from the destination floor alone. The complete operation must later publish that
candidate mark with copied content, never commit allocation separately. Identical
ordinals across different namespaces are allowed because full logical identity
includes the namespace; no identity-preserving merge is introduced.

Falsifiers: a map omits or duplicates a closure member; a destination identity has
another kind; typed external/wrong-kind lookup succeeds; equal namespaces permit
a source logical ID to survive as a copied ID; exhaustion, discarded planning or
stale/foreign destination checking changes either published snapshot/allocation;
or a later source edit changes the captured source/asset view. A stale destination
must be detected by private snapshot custody and revision, not namespace or raw
revision equality alone. Empty selection stages no identities and must not raise
the destination high-water mark. This is identity planning only: exhaustive typed
model/reference rewriting, explicit import bindings, asset reconciliation and
atomic content/allocation publication still block complete copy and 10A exit.

### Copy identity planning consultation and resolved frame

A fresh read-only Claude consultation found no blocking error in the proposed
maximum rule, but required captured-snapshot freshness and
private destination custody to be explicit. Accept the permanent high-water raise
on a successful nonempty same-namespace copy, including the loss of remaining ID
space near MAX; overflow refuses, never rotates or silently limits the closure.
This is ordinary checked allocation, not a new identity-preserving merge mode.
Freshness covers the captured source only, not later entities in an independently
edited source lineage. Historical source snapshots are allowed and remain pinned.
Same namespace never classifies a source as in-document; later external-reference
binding must establish actual snapshot custody and reference continuity.

For a nonempty closure, open a temporary private AllocationAuthority over the
captured destination allocation with the chosen floor using with_high_water;
never restore or commit a live authority during planning. Retain no public batch
handle. Empty selection opens no batch and returns the exact destination record.
The source floor comes solely from the captured source document. Later serialized
publication must check is_current on the captured destination and then prepare/
commit in that same owner sequence; matching raw revisions is insufficient.

Owned lookup requires an explicit plan-qualified CopySourceId token, constructed
by validating a local source ID against this captured source census and closure.
Destination IDs cannot be passed directly to remap_owned, and a token from another
plan refuses even if source/destination namespaces and raw IDs coincide. Explicit
qualification interprets a local ID in this plan's source; it cannot infer which
external document a caller meant. The complete typed model traversal must supply
the actual source fields rather than requalifying destination fields. No automatic
source/destination ID conversion or external-reference fallback is introduced.

### Copy identity planner implementation and development checks

The provisional Application module now retains source/destination snapshots,
rebuilds the source census, computes its owned closure and stages an injective
all-kind map through a private temporary allocation batch. It retains neither a
live allocator nor a commit-capable batch. Empty selection preserves the exact
captured destination allocation; equal namespaces use the maximum captured mark
for nonempty planning. Source tokens carry private per-plan custody; owned lookup
validates kind and membership before qualification, and remap rejects another
plan's token. The destination guard checks snapshot pointer custody plus revision.
Neither preparation nor dropping a plan mutates the destination document/floor.

Development Project checks pass 292 runnable tests and 14 compile-fail examples.
Two unit tests check every current entity kind, injectivity, namespace-qualified
freshness, partial exhaustion and empty selection. Three root conformance tests
check deterministic overlapping selections, qualified/external/wrong-kind lookup,
Script-state mapping, pinned source/assets after edit/retirement, a historical
source captured before a later mark increase, source-ahead max/empty behavior,
partial exhaustion with an unchanged real destination, coincident raw revisions
across independent registries, no-op preservation and content-only staleness.
A compile-fail example rejects passing a destination NodeId directly to remap.
The first development run caught three unused must-use publication values in test
fixtures; assertions now check each publication's actual owner/effect. Targeted
Clippy passes without warnings. Full gate and independent review follow before
commit; complete model rewriting/import binding/publication and all other 10A
requirements remain active. No persisted/wire meaning or shipping edge changes.

### Copy identity planner independent review

The independent uncommitted Claude review found no blocking defect and confirmed
snapshot custody, both maximum-floor directions, empty selection, all 24 kinds,
source qualification and partial exhaustion. Its minor findings were read before
repair: record the completed consultation as an outcome rather than a dangling
instruction, clarify reuse of one allocator implementation rather than one live
allocator instance, and distinguish signature-based non-publication guarantees
from runtime test observations. The resolved frame above records the consultation
outcome in this repository; no external consultation file is required to recover
the decision.

Non-publication follows from retaining only immutable snapshots/plain candidate
records and from planning/checking through shared owner references; no live batch
or mutable destination authority is returned. The unchanged-state assertions are
regression observations, not independent proof of an otherwise mutable commit.
Likewise immutable-Arc custody establishes source immutability; capture tests
exercise the public observations across an actual Published source change. The
source test additionally asserts the changed name and increased mark on that
publication before rebuilding an identical map from the historical snapshot.
These repairs change only tests and clarification, not an identity algorithm,
source/destination authority boundary or the reviewed allocation conclusion.

### Copy identity planner verification — 2026-10-22

The independent uncommitted review accepted the identity planner with no blocking
finding. Clarifications and stronger source-publication assertions preserve the
reviewed algorithm and authority boundary; author self-audit checks those repairs.
All 27 repository/evidence/capability commands passed without compiler warnings.
After the test repair, repeat formatting, workspace Clippy/tests, both workspace
all-target configuration checks, the fast documentation gate and diff check;
all eight affected commands passed. Final targeted Project checks pass 292 runnable
tests and 14 compile-fail examples. Local records are in
/tmp/pertylizer-10a-copy-plan/quality-results.json; checked-in source/conformance
remain the reconstructible evidence rather than those temporary command logs.

This completes snapshot-bound staged ID planning, not the full duplication
service. Exhaustive model/reference rewriting, explicit import bindings, asset
transfer and atomic copied-content publication remain required, along with every
other open Phase 10A matrix requirement. No normal canonical consumer is enabled
and Phase 10A is not accepted or closed.

## Copy reference binding and DSP graph rewriting frame

Continue the central copy service with one plan-bound typed external-binding
resolver and the first actual schema rewriter: complete current DSP graphs.
Classify a source as in-document only when DocumentRevisionOwner.is_current
accepts the exact source snapshot while capturing the destination. Equal namespace,
local IDs or raw revision tokens never establish that classification. An older
snapshot, including one from the same owner, needs explicit external bindings
because the present publication primitive does not prove reference continuity.

Within the owned closure, every reference uses the staged map. For external
references from the exact captured destination snapshot, retain the validated
existing destination target and reject explicit override bindings. Every other
source requires explicit typed source-to-destination bindings, validated against
both captured censuses. Reject missing/invalid/wrong-kind targets, repeated binding
keys and attempts to override owned mappings. This step handles required entity
references; optional permitted absence and its containing model fields still need
explicit implementation before the complete service is enabled. Binding two
source references to one existing destination is allowed; fresh owned mappings
remain injective. Additional role/owner/parameter compatibility is checked by the
containing schema and complete candidate validation, not inferred from equal IDs.

Bindings borrow their actual CopyIdentityPlan, cannot be attached to another plan,
and do not expose a public raw-ID remapping bypass. Source-ID interpretation is
internal to trusted typed model traversal; caller-provided source/destination
binding pairs are explicit qualification boundaries. No live owner or allocator
changes during binding or graph materialization. Later publication must still
check private destination custody and validate the entire copied candidate.

Materialize a DSP graph only by selecting its ID from the captured source's shared
four-location graph traversal. Do not accept an arbitrary caller-supplied cloned
graph. Require the graph and its complete descendants in the planned owned closure;
a Note Grid graph is a different role despite the shared GraphId kind. Rewrite
graph/node/edge IDs, endpoint references, output and ScriptStateId through the same
map; preserve captured pool iteration, port keys, descriptions, source text, domains,
local Script parameter history and all scalar configuration. Sampler.map is a
required entity reference handled by the shared binding resolver. Exhaustive
struct destructuring and enum matching make newly added graph/config fields fail
to compile until classified; no wildcard or JSON field-name rewrite is allowed.

Falsifiers: a copied edge/output targets an original node; an imported sampler
binds to an equal ordinal without an explicit binding; an older or foreign source
is treated as current in-document; an explicit bad/duplicate/internal binding
partially changes the binding set; foreign-plan bindings are accepted; a required
binding failure yields a partial graph or changes destination state; Script source,
local reservation history, scalar config or authored order changes; or a non-DSP
GraphId passes this rewriter. Exercise actual fixture graphs and canonical root
validation after attaching a copied graph to a staged destination candidate.
This graph component does not complete other schema walkers, optional reference
absence, asset transfer or transactional copy publication. Full 10A stays open.

### Copy reference consultation: blocking corrections resolved before code

The fresh read-only Claude consultation found B1 and B2, read and reported before
implementation. B1: the three ordered graph locations include their associated
ChannelStrip.insert_order or master/return effect_order in the copy unit. Extend
the shared immutable DSP capture to carry structural role, graph and associated
order. Return one CopiedDspGraph bundle with the graph and its remapped order;
all order entries use the same staged map as nodes. Node/edge pools are unordered
and remain canonicalized by the root; their iteration is preserved by cloning,
not asserted as musical intent. Authored order means those explicit order vectors.
Conformance attachments explicitly replace an existing matching ordered graph
and its order in a staged candidate, without a second ID-remapping path. Incoming
references to a removed graph/node still make whole-root validation refuse;
retargeting such owners and full container duplication remain separate work.

B2: Current PID requires exact-target retention for in-document external references.
Reject explicit overrides, including redundant identity bindings, for that case.
Only non-current-source imports/history sources accept explicit external binding
pairs. Older same-owner snapshots deliberately use this stricter import path until
10B/10C prove reference continuity; this is not qualification of history paste.
Source imports currently consume an open-instance registry token, which 10B/10D
must budget. A private plan classification captures is_current during planning;
no live timing-dependent reclassification or namespace inference is permitted.

Each bind call validates its entire typed pair before insertion; failure preserves
all earlier valid preparation pairs and never changes a published document. The
complete request still must finish all binding/model/asset work before publication.
Reject duplicate and owned-source keys. Bindings borrow the plan and a private
plan-token check prevents passing them to another rewriter plan. Keep missing
binding, missing entity and kind mismatch diagnostics distinct. Future whole-copy
validation must account for all classified references and any request binding
consumption; graph materialization is not that whole-copy completion boundary.

Opaque leaves for this graph walker are validated scalar newtypes/enums, strings,
PortKey, ScriptSourceText and node-local ScriptParameterHistory; none contains a
global persistent entity ID. A crate-private exhaustive helper inside scripts.rs
rewrites ScriptStateId without wildcard reconstruction. Materialization of a graph
whose selected owned SampleMap is also remapped requires that later sampling
walker before root admission; positive graph-only attachment tests leave that map
external. The full scope/stopping rule above remains unchanged.

### Copy graph/reference implementation and development checks

The planner records exact source-is-current-destination custody during capture.
Required bindings borrow their plan, validate complete same-kind pairs before
insertion, reject owned keys/duplicates/in-document overrides, and resolve owned
maps before external retention or import lookup. The raw local-ID resolver is
private to typed model traversal. A private token check rejects foreign-plan
binding sets even when all raw tokens/IDs coincide. Missing bindings and invalid
source/destination identities retain distinct structured diagnostics.

Shared immutable DSP captures now carry all four structural roles and the relevant
explicit order. The graph rewriter reads captured source fields only and returns
one graph/order bundle. Graph, node, edge, Script state, endpoint, output and order
references use the same staged mapping. Exhaustive struct patterns list all fields
(no struct-rest pattern) and match every configuration variant (no wildcard arm).
Explicit scalar-field value patterns mark opaque clone-preserved leaves. The
Script helper destructures its private fields and preserves domain, source and
complete local reservation history while replacing global state identity.

Targeted Project checks pass 300 runnable tests and 15 compile-fail examples.
Eight root tests cover all current configurations, internal references and Script
state, automatic exact-snapshot retention, denied overrides, explicit same- and
cross-namespace import bindings despite equal raw revisions, failed binding pair
preservation, foreign-plan refusal, historical same-owner import requirements,
all four roles, nontrivial authored order and whole-root publication of explicit
channel/master/return replacements, absent output/empty order, Note Grid role and
partial selection rejection, owned-map precedence and refusal of a replacement
with unrewritten incoming references. A compile-fail example rejects cross-kind
binding pairs. Initial test compilation caught overlapping indexed container
borrows; borrowing each container once resolves that fixture error. Targeted
Clippy passes without warnings. Full gate and independent review are required
before commit. General copy/import attachment, optional absence, remaining model
walkers, assets, full catalogue and other 10A requirements remain open.

### Copy graph/reference review: substantive positive-root coverage repair

The independent uncommitted review confirmed the graph/order and binding algorithms,
including B1/B2, but found one evidence defect: positive root publication covered
only Amplifier graphs. Sampler, Script and edges had only structural DTO checks,
so the claimed positive external-map attachment coverage was not established.
Read and report this finding before repair. Add an authored channel fixture with
Script, sampler and edges, excluding incoming references to the replaced graph
before capture rather than deleting content during copy. Copy its complete graph
and explicit order with the shared map, preserve its external sampler target,
validate/commit the whole root and inspect fresh node/state ownership. Then restore
empty local history under the fresh copied Script node; an Unchanged commit must
show the newly created owner retained its complete floor. A focused independent
reread must verify this new positive evidence before acceptance. No production
algorithm or binding/attachment contract changes in this repair.

### Copy graph/reference focused reread outcome

The fresh Claude reread accepted the positive-root repair with no blocking defect.
It verified source cleanup before capture, actual Oscillator/Amplifier/Sampler/
Script/edge content, nontrivial order, external map retention, fresh Script
ownership and the new node's floor via Unchanged restoration. Read its optional
findings before author repairs: additionally assert published order in both ordered
publication tests, fresh published graph/edge IDs and absence of the old Script
state. These are stronger observations of the same reviewed test method; no
production or authority changes and no further broad review is needed. The
implementation section now records the current eight root tests and 300 runnable
Project tests; final affected-check results follow before commit.

### Copy graph/reference final verification — 2026-10-22

The independent review and focused positive-root reread accepted this declared
component after the coverage repair. Optional published-order/fresh-ID assertions
were author-audited and tested without changing the reviewed production method.
All 27 repository/evidence/capability commands passed without compiler warnings.
After final test repairs, all eight affected formatting, workspace Clippy/tests,
all-target configuration, fast documentation and diff commands passed again.
Final Project validation passes 300 runnable tests and 15 compile-fail examples.
Local command records are in
/tmp/pertylizer-10a-copy-references/quality-results.json; checked-in source/tests
remain the durable implementation/conformance record.

Current DSP graph/order content and required reference resolution now have an
actual common rewriter with positive whole-root publication evidence. This is
not complete project duplication/import or a general attachment operation. Other
model/reference walkers, permitted optional absence, binding consumption checks,
assets and atomic complete-copy publication remain required. Full catalogue,
saved-input compilation/admission and the rest of the Phase 10A matrix remain
active; no shipping canonical consumer or persisted/wire meaning changes here.

## Instrument and associated-editor copy frame

Continue the shared copy service with InstrumentInstance, its owned patch/channel,
performance references and associated GraphLayouts. A plan_instrument_copy helper
selects the instrument plus document-owned layouts whose graph is its patch or
channel graph before creating the common closure/map. Direct materialization from
a manually selected plan refuses if an associated source layout was not selected;
editor intent is not silently dropped. Groups remain owned by the selected layout.
Return one instrument/layout DTO bundle; actual whole-candidate publication still
uses the captured destination check and existing prepared-owner swap. Project-wide
focus, row grid and note-lane intent are not duplicated by an instrument request.

Reuse the existing DSP graph/order rewriter for both containers, including Script
source/state/history, and exhaustively classify every instrument, patch, metadata,
channel, performance, layout, group and exposed-port field. One owned-only map
rewrites layout graph/node/group endpoint references, just as DSP endpoints do.
The shared required-reference resolver handles source explicit tuning and sidechain. Preserve every scalar/description,
trim/mix stage, viewport, group setting and authored order. Group and layout identity
is independent of graph/node identity. No save overlay or runtime state is copied.

Two reference-policy choices require consultation before code. Preserve the existing
public required-binding API and diagnostics; add a model-binding wrapper rather
than changing its contract. A sidechain omission is explicit per copied source
InstrumentId, not global per BusId/ChannelId, so omitting one optional sidechain
cannot erase required references or another instrument's sidechain. Allow omission
only for an existing external sidechain in a non-current-source import; reject
owned-target omission, in-document overrides, absent-source requests and duplicates.
Without that request, a present import sidechain needs its ordinary typed binding.
An absent source remains absent; internal sidechains always use the fresh map.

ProjectDefault tuning is a symbolic reference, not an implicit entity binding.
In-document copying preserves that authored variant. A non-current-source import
must explicitly choose FollowDestinationDefault or Definition(existing TuningId)
in model bindings before a ProjectDefault instrument can materialize. The former
keeps ProjectDefault intent; the latter creates the explicit Definition chosen by
the caller. Neither defaults by equal namespace or numerically equal tuning IDs.
Source TuningSelection::Definition fields always use the common owned/external
entity resolver; a caller-selected destination Definition policy never does. A
future whole-project copy can explicitly preserve the symbolic destination-default
role while its root walker remaps that root's default tuning; this component does
not materialize tuning definitions or change root defaults itself.

Model bindings borrow the actual plan and keep their required-binding set private.
Their public bind method delegates typed pair validation; there is no mutable
reference getter through which a caller can swap in foreign-plan bindings. Default
Definition targets validate against the captured destination census. Materializers
check plan custody again and only read actual source records. Unused policy/binding
consumption and complete model/asset publication remain whole-service obligations.

Falsifiers: duplicate shares patch/channel/graph/Script/group IDs; copied editor
references target originals; a failed binding/omission/materialization changes
published content or valid earlier preparation choices; importer silently follows
another project's default or drops a sidechain; in-document or owned-target omission
is allowed; empty sidechain invents a connection; or source scalar/mix/order/history
intent changes. Publish an actual independent instrument plus layouts through root
validation, check old/new owners and source independence, and exercise explicit
cross-document tuning/sidechain policies and missing-binding refusal. Keep the
complete Phase 10A matrix and remaining schema/asset/copy obligations open.

### Instrument copy consultation: blocking corrections resolved before code

The fresh read-only Claude consultation found three blocking frame errors, read
and reported before implementation. First, associated layout graph/node/group-port
references must use owned-only remapping, not an external binding resolver.
Materialize layouts only when their graph is this copied instrument's patch or
channel graph, and require all associated layouts and their groups in the common
closure. No standalone layout-only import or reattachment is enabled here.

Second, default-tuning policy is explicitly per copied source InstrumentId. The
bind_default_tuning request validates an actual selected source instrument whose
stored selection is ProjectDefault. Reject in-document requests, requests for a
source Definition selection, missing/unselected sources and duplicate policy keys;
failed validation preserves every prior valid choice. FollowDestinationDefault
preserves the symbolic variant, while Definition validates and directly uses an
existing destination TuningId. Only a source Definition field passes through the
source-to-destination entity resolver. A destination policy ID must never be
reinterpreted as a source ID.

Third, correct the omission falsifier to reject in-document or owned-target
omissions; imported external sidechains may be explicitly absent. An omission
request also requires that its InstrumentId is actually in the plan's closure and
has a present source sidechain. Per-instrument omission does not modify generic
BusId/ChannelId bindings needed by any other model. Any existing declared master
or return BusId is a valid stored sidechain target under the current root schema;
this preserves editing data and makes no new runtime-routing qualification claim.

Compare layout node positions by mapped identity, not by vector position: their
pool is canonicalized by NodeId. Preserve group member and exposed-port list order.
Positive root tests append the instance and associated layouts in captured source
layout order and verify that insertion explicitly. Add new policy/omission errors
in a new non-exhaustive model wrapper error, preserving the current public required
reference error contract. Other scope and full-phase stopping rules remain intact.

### Instrument/editor copy implementation and development evidence

Instrument selection adds both associated graph layouts before the common global
map is staged. Materialization requires those layouts and reads actual captured
source records, returning the independent instance and layouts together. Patch
and channel graphs/orders reuse the existing rewriter; all instance, performance,
metadata, mix, layout/group/port fields have exhaustive classification. Associated
editor references use only owned IDs, while source explicit tuning and sidechain
references use the shared required-binding resolver. No public raw-ID resolver or
mutable reference-set replacement was added.

The new non-exhaustive CopyModelError wrapper preserves the existing required
reference error API. Model policies are keyed by selected source InstrumentId.
Imported ProjectDefault selections require an explicit destination symbolic or
existing-definition choice; destination policy IDs never traverse the source map.
External sidechain omission is explicit per instrument and cannot affect another
reference's BusId/ChannelId binding. Owned or absent sidechains and in-document
reference intent cannot be overridden. Target validation uses the captured
existing destination census; master and return buses retain the current stored
sidechain law without implying runtime feedback/routing qualification.

Targeted Project checks pass 308 runnable tests and 16 compile-fail examples.
Eight new root conformance tests publish independent instruments with both patch
and channel layouts, groups/exposed ports and Script state; preserve scalar/mix/
metadata values, append order and global editor/track intent; edit a copy without
changing its source; publish both explicit default-import meanings; import two
instances with different per-instance defaults/omissions despite one shared bus;
retain/remap absent/owned sidechains; refuse missing policy, missing associated
layout, wrong/foreign/unselected context, duplicate choice, invalid destination
kind and in-document override. A compile-fail example checks the wrapper's
same-kind binding boundary. Large container construction was split into focused
performance/patch/channel helpers without lint allowances. Targeted Clippy passes
without warnings; full gate and independent review remain required before commit.
The complete copy service, remaining schema/asset walkers, full catalogue, saved
note admission and other Phase 10A matrix obligations remain active.

### Instrument/editor independent review and focused repairs

The independent uncommitted Claude review found no production correctness defect,
but identified missing negative conformance for imported explicit tuning, present
external sidechain and sampler references, and missing/unselected import policy
sources. Read and report those findings before repair. Add a staged import test
that refuses each missing reference in resolution order before all three typed
bindings allow whole-root publication. Add an actual unselected source instrument
and a missing ID in a cross-document plan; both omission/default requests must
produce precise membership errors and preserve earlier valid per-instance choices.

The reviewer also found a redundant, unreachable UnrelatedLayout public error.
Remove that unpublished variant and the duplicate private helper guard; the actual
captured-layout filter in copy_instrument remains the authoritative association
check, and owned-only mapping still refuses unrelated/unselected targets. Add the
missing destination guards to both publications in the scoped two-instance test.
The focused reread must verify association remains bounded at the public entry
and the new negative tests reach sidechain failure after resolving tuning. No
required-binding API or source/default/omission policy changes in these repairs.

### Instrument/editor focused review and final verification — 2026-10-22

The fresh Claude focused reread found no defect in the repairs. It confirmed the
three missing-reference errors are reached in order, source membership errors
cannot be masked by other policy guards, prior valid choices survive, both scoped
publications now check destination custody, and associated editor selection is
still bounded at the public instrument entry with owned-only rewriting. Current
implementation counts above include all eight new root tests.

All 27 complete repository/evidence/capability commands passed without compiler
warnings. After the private guard/error cleanup and added conformance, rerun all
11 affected commands: formatting, workspace build/Clippy/tests, both workspace
all-target configuration checks, Rust 1.98, workspace docs, the fast documentation
gate and diff check. All passed. Final Project validation passes 308 runnable tests
and 16 compile-fail examples. Local command records are in
/tmp/pertylizer-10a-copy-instrument/quality-results.json; checked-in source/tests
and this resolved decision record remain the durable artifacts.

Independent instance/patch/channel and associated editor content now materialize
through the common map with actual whole-root publication and import conformance.
This is not the complete project copy/import service: remaining model walkers,
asset transfer, binding consumption, resource admission and atomic complete-copy
publication still require implementation. Full retained catalogue/V1 field mapping,
saved-note compiler/admission, Sound identity/runtime qualification and every
other open Phase 10A matrix requirement remain active. No shipping canonical
consumer, persisted/wire meaning, unsafe code or final crate-boundary decision
is introduced by this component. Phase 10A is not accepted or closed.

## Sampling copy and selected-asset transfer frame

Continue central duplication with SampleAsset entities, SampleMap/owned SampleZone
content and their canonical bytes. Materialize every selected sample/map from the
actual captured source, using the existing global owned mapping and required
reference resolver. Sample maps own zones, not referenced sample entities: an
unselected sample reference retains a validated in-document target or requires
an explicit import binding. Selecting both samples and maps rewrites zone.sample
to the fresh selected sample. Keep authored zone order and selection policy;
sample/map pools remain canonicalized by identity.

Private exhaustive helpers inside sampling.rs classify SampleAsset, SampleSource,
SampleOrigin, SampleDefaults, SampleMap, SampleZone and SampleZoneSettings fields.
Only global entity identities/references change. PCM AssetId and optional original
source-byte AssetId retain exact content identity, along with all metadata, inert
path hints, defaults, key/velocity ranges, root/tuning, playback region, loop and
gain. Digests, frame/range/gain types and MIDI/scalar values are opaque non-entity
leaves. No preparation cache, relinking, decoder or file/ZIP I/O is introduced.

Return one CopiedSampling DTO with the combined captured destination sampling
section and staged canonical asset store. Include exactly the captured source
payload closure of selected SampleAsset records, never every source payload or
an unselected sample's bytes. Merge it with captured destination assets through
the existing actual-byte/encoding reconciliation; digest equality alone is not
acceptance. Shared immutable payloads can reuse their Arc leases. Validate the
combined section against the plan's candidate allocation and staged assets before
returning it. A map-only import bound to a shorter destination sample must refuse
without clamping its zone region or contained loop. Existing destination samples/maps stay intact.

Captured destination assets are the current referenced set, not the owner's full
retired-asset evidence. The later serialized owner.prepare must still check its
lifetime admission index and private revision custody before publication. No live
state or allocation is committed by sampling preparation. Full-root conformance
must attach both returned section and assets, use the plan allocation, check the
destination and publish through the existing prepared owner. General whole-copy
binding consumption, resource admission and remaining model walkers stay open.

Falsifiers: zone order/selection or authored settings change; zones bind equal IDs
across documents without an explicit binding; selected sample IDs are reused or
metadata is dropped; unselected source payloads enter the staged destination;
original source bytes are lost; byte/encoding collisions are accepted; an invalid
bound region is silently changed; source-owner retirement invalidates new leases;
or any preparation failure changes the active document/allocation/assets. Exercise
an actual multi-zone/sample import through root publication, map-only binding
failure/success, unequal target frame bounds, duplicate PCM deduplication and a
real same-byte/different-encoding conflict. Keep the full Phase 10A scope open.

### Sampling copy consultation and resolved coverage

The fresh read-only Claude consultation identified B1: a selected zone without its
owning selected map could receive a staged ID and then be silently dropped. Read
and report B1 before implementation. This aggregate sampling materializer does not
reattach standalone zones. Verify that every planned destination Sample/SampleMap/
SampleZone identity is materialized exactly once by the generated sampling records;
otherwise refuse the entire preparation. Add an explicit zone-only refusal test.
Other selected model kinds belong to their own walkers and are not materialized
by this component. Correct the map-only bounds wording: zones own regions/loops,
while defaults belong to sample entities.

Use CanonicalAssets.referenced_snapshot for the selected sample payload closure
and CanonicalAssets.retain_admitted for immutable-Arc byte/encoding reconciliation.
Compare the DTO's asset key/encoding set exactly to captured destination references
union selected source closure, before owner.prepare can prune unreferenced data.
Exercise a current-store same-byte/different-encoding refusal and a retired-only
conflict where preparation succeeds but final owner.prepare refuses against its
retained index. A SourceBytesV1 payload containing exact PTYPCM2 bytes supplies a
real encoding conflict; artificial unequal-byte digest collisions remain covered
by the existing private asset reconciliation fixture.

Close the earlier graph component's selected-Sampler.map gap with a combined
instrument/layout/map/sample import through full-root publication: the sampler's
fresh map and zones' fresh samples must actually exist in the admitted document.
Source owner/snapshot/plan retirement must leave published payload leases valid.
Bindings to different-rate/channel audio retain the explicit destination choice;
this component validates stored frame bounds and makes no runtime fidelity claim.
The complete-copy and full-phase stopping rules remain unchanged.

### Sampling copy implementation and development evidence

Private helpers exhaustively classify sampling records and preserve all non-entity
content. The common map rewrites sample/map/zone IDs and required zone.sample
references; authored zone order is untouched. An actual generated-identity coverage
check consumes the planned destination Sample/SampleMap/SampleZone set exactly
once, refusing zone-only selection rather than silently advancing allocation.
The combined destination section is validated against staged allocation/assets.
Selected samples alone supply the PCM/original-byte closure. Reconciliation reuses
immutable Arc payloads while retaining actual byte and encoding checks; the final
owner still enforces retired-asset evidence independently.

Targeted Project checks pass 316 runnable tests and 16 compile-fail examples.
Eight new root tests cover combined instrument/layout/map/sample import and physical
source retirement, exact DTO/published asset key sets with an excluded source
sample, equal-PCM entity deduplication, overlap/first-match authored zone order,
metadata/default/loop/gain retention, map-only missing sample bindings, shorter
bound sample refusal, in-document sample-only duplication without retargeting old
maps, current encoding conflict, retired-only conflict, standalone-zone rejection,
empty selection and foreign context. The retired conflict drops the old destination
capture before preparation so only the owner-lifetime index retains its PCM
encoding evidence. Cross-document same-byte conflicts use public constructors,
not fabricated hashes. Combined root publication closes the prior selected-map
sampling dependency for the current instrument/DSP component.

Initial Clippy rejected a redundant bare must_use attribute on the paired result;
add a domain-specific message requiring sampling/assets to be attached together,
without a lint allowance. Targeted Clippy now passes without warnings. Full gate
and independent review remain required before commit. This does not close the
complete-copy service, other model walkers, resource/binding admission, full
catalogue, saved-note execution or the rest of the Phase 10A requirement matrix.

### Sampling copy independent review and focused conformance additions

The independent uncommitted Claude review found no blocking production defect,
confirming coverage, selected closure, reference handling, bounds, collision scope,
retirement and combined root publication. Read its two non-blocking gaps before
repair: missing in-document map copy with unselected/selected samples, and equal
canonical content arriving through independently allocated payload objects.

Add a map-only/single-selected-sample in-document pair through full publication:
unselected sample targets remain exact, selected ones use the common map, all
zone settings/order and asset keys remain intact. Add an independently constructed
same-PCM cross-document import: prove the incoming and existing canonical payload
objects differ, compare bytes and exact asset keys, and verify reconciliation
retains the existing destination lease rather than pinning an additional identical
payload alongside lifetime evidence. Both sample entities survive publication with
one canonical PCM entry. These tests strengthen the same reviewed copy method;
a focused reread verifies the new branch coverage. No production behavior changes.

### Sampling copy focused reread outcome

The fresh Claude reread accepted both added branches with no blocking defect.
It confirmed that the mixed in-document map checks both owned and retained sample
targets and that pointer checks really compare independently allocated canonical
payload objects before verifying destination-lease retention. Its optional gaps
were read before author repairs: additionally compare the entire published map
with the checked DTO, assert published sample count/new-sample membership, and
assert the independently equal PCM still has the destination object after full
publication. These strengthen the same reviewed method and change no production
or authority boundary. The current implementation counts now include all eight
sampling root tests and 316 runnable Project tests. Final affected checks follow.

### Sampling copy final verification — 2026-10-22

The independent uncommitted review and focused reread accepted this component with
no blocking defect. Optional stronger published-map/sample/lease assertions were
author-audited and tested without changing the reviewed production method. All
27 complete repository/evidence/capability commands passed without compiler
warnings. After final conformance additions, all eight affected formatting,
workspace Clippy/tests, all-target configuration, fast documentation and diff
commands passed again. Final Project checks pass 316 runnable tests and 16
compile-fail examples. Local command records are in
/tmp/pertylizer-10a-copy-sampling/quality-results.json; source/tests and this decision
record are the durable artifacts, not those temporary command logs.

Selected sampling entities and their canonical payload closure now participate in
actual combined instrument/editor/map/sample root publication, with explicit
map-only import bindings and both current/retired asset-conflict evidence. This
completes the current sampling copy/transfer component, not general project copy,
resource/binding admission or the full Phase 10A matrix. Tuning/timeline/track and
other remaining model walkers, complete-copy publication, retained catalogue/V1
field coverage, saved-input compiler/admission and Sound runtime integration
remain required. No shipping consumer, persisted/wire meaning or unsafe code is
introduced; Phase 10A is not accepted or closed.

## Authored tuning copy and copied-default binding frame

Continue the common copy service with TuningDefinition and its exclusively owned
KeyboardMapping. Read selected definitions only from the captured source; assign
both fresh identities through the existing plan. Exhaustive private helpers inside
tuning.rs classify the definition, scale, mapping and optional provenance fields.
Preserve name, exact scale/period/degrees, all 128 authored MIDI key degrees,
reference key/frequency and original Scala/KBM text. Scale intervals/degrees and
reference units are opaque non-entity leaves. No derived frequency table is stored
or used as replacement authoring truth, and no source text is reparsed on copy.

Return a CopiedTunings DTO containing the combined captured destination catalog
and selected fresh definitions. The catalog pool is canonical by TuningId; append selected captured definitions
and canonicalize by identity. Fresh mapped IDs follow source ordinal order and
lie above existing destination IDs, so append order also satisfies this law; no
collection order is authored identity. Verify every planned destination Tuning/KeyboardMapping
identity is materialized exactly once. A mapping-only selection without its owning
selected tuning refuses rather than silently advancing allocation. Validate the
combined catalog's identity/ownership census against the staged allocation; final
whole-root validation/publication and private destination custody remain required.
Other selected model kinds belong to their respective walkers.

Source performance Definition references already use the shared resolver and will
therefore point at a selected copied tuning automatically. Close the complementary
ProjectDefault import case through a new additive
bind_default_to_copied_tuning(source InstrumentId) policy request. It validates a
selected source ProjectDefault instrument, refuses in-document override, requires
the captured source root's default tuning in the owned closure, maps that tuning
and explicitly stores a Definition pointing to the planned fresh tuning. The
caller requests the authored symbolic-to-explicit change; it is never an automatic
fallback. Existing FollowDestinationDefault and Definition(existing destination ID)
requests retain their meanings and public enum/error contracts. Keep copied-target
policy representation private so a fresh planned tuning is not validated as an
existing destination entity or passed through the source map twice. One policy per
selected instrument; invalid/unselected target or duplicate request preserves all
prior valid preparation choices.

Positive conformance must publish imported instruments plus copied tunings and
associated layouts in one root, verify mapping ownership and all preserved source
fields, and derive all 128 frequencies before/after only as an off-thread test
observation. Exercise source explicit Definition and source ProjectDefault with
the new explicit copied-default policy, in-document retention/denial, missing target
selection, mapping-only refusal, empty/foreign context and per-instrument policies.
Existing project default remains unchanged during this catalog append operation;
a future independent whole-project root copier owns its own default-role remap.
No new cross-platform frequency bit-parity or runtime Sound bridge is qualified.
The full Phase 10A scope and remaining model/service/catalog/compiler gates stay
open. Losing authored fields, identity/owner aliasing, implicit default conversion,
partial materialization/publication or a policy validation error that mutates prior
choices blocks acceptance; optional implementation detail does not.

### Tuning copy consultation and resolved precision

The fresh read-only Claude consultation found no blocking contract hole. Its
non-blocking clarifications were read before implementation. Catalog order is
canonical by TuningId, not authored presentation order. Validate the combined
catalog with private IdentityTable::validate over every definition's declarations
at the plan allocation before whole-root publication. Test exact scale cents and
reference frequency bits, including a negative-zero unison, rather than relying
only on numeric PartialEq. Preserve Some("") versus absent provenance and exercise
both single-text provenance forms. Duplicate policy rejection applies across both
binding methods in both orders; a source Definition selection also refuses the
new copied-default request. Failed requests preserve earlier valid choices.
No public DefaultTuningCopy variant is added and no existing binding meaning changes.

### Authored tuning copy implementation and development evidence

Private exhaustive helpers clone authored definition/scale/provenance fields and
all 128 keyboard degrees while replacing only the two owned identities. The
aggregate walker verifies exact generated Tuning/KeyboardMapping coverage and
validates the combined canonical catalog with IdentityTable before returning it.
Mapping-only selections refuse; existing destination default and definitions are
not replaced. Frequency tables remain disposable observations outside the DTO.

The additive copied-default request reads only the captured source root's default
and requires its owned selection. A private policy target distinguishes existing
destination choices from a planned copied definition; the public DefaultTuningCopy
enum and old method meanings remain unchanged. Both methods share source-policy
validation and one per-instrument duplicate map. Invalid/unselected target and
cross-method duplicate refusals retain earlier valid choices. Source explicit
Definition fields still use the common owned/external reference resolver.

Initial targeted Project checks passed 320 runnable tests and 16 compile-fail examples.
Four new root tests cover both imported selection forms through actual publication,
all source fields and unreduced ratios, negative-zero cents/reference-frequency
bits, all 128 mapping degrees/derived pitches, absent versus empty/single/both-text
provenance, mapping ownership, canonical catalog order, retained destination default,
in-document explicit remap and symbolic retention, duplicate methods in both orders,
unselected copied-default target, non-default request rejection, mapping-only refusal,
empty selection and foreign policy context. Targeted Clippy passes without warnings.
Full gate and independent review remain required before commit. Other model walkers,
complete-copy admission/publication, catalogue, saved-input compiler and all remaining
Phase 10A matrix requirements stay active; no runtime Sound bridge is qualified.

### Tuning copy independent review and conformance repair

The independent uncommitted Claude review found no production implementation
defect. It identified missing evidence for mixing copied-default and existing
destination-default policies for two imported instruments in the same root; the
older per-instrument test exercised only the existing method. Its additional
coverage observations were same-namespace-only positive imports and no explicit
assertion that the signed-zero fixture retained negative zero. These findings
were read and reported before the following test-only repair.

The added root test imports two ProjectDefault instruments and their associated
layouts plus one authored tuning across distinct project namespaces. One
instrument explicitly selects the copied definition; the other either follows
the destination default or selects its existing definition. Both policy
installation orders are exercised. Whole-root publication checks both resulting
instrument references, unchanged destination default, catalog size, fresh mapping
ownership and all copied tuning fields. The authored fixture now asserts the
negative-zero source bit pattern before any copying. The focused reread found no
blocking defect and confirmed the mixed-policy and foreign-namespace coverage;
its optional signed-zero strengthening is also applied in preserved(), checking
the actual validated captured source rather than only the candidate fixture.
No production contract, binding rule, ownership rule or copy method changed in
these test repairs. Author self-audit and affected verification follow.

### Authored tuning copy final verification — 2026-10-22

The independent uncommitted review found no production defect. Its conformance
finding was repaired with actual two-instrument publication; the focused reread
accepted that repair with no blocking defect. The optional captured-source
signed-zero assertion was author-audited and tested without changing the reviewed
production code or evidence method. Five new root tests now cover this component.

All 27 complete repository/evidence/capability commands passed without compiler
warnings. After the final test assertion, all eight affected formatting,
workspace Clippy/tests, all-target configuration, fast documentation and diff
commands passed again. Project tests total 321 runnable tests and 16 compile-fail
examples. Local command records are in
/tmp/pertylizer-10a-copy-tuning/quality-results.json; the source, conformance tests
and this work record are the durable evidence rather than those temporary logs.

Selected authored tunings and their keyboard mappings can now join copied
instruments and layouts in validated root publication. Imported symbolic defaults
require an explicit choice, including the selected copied definition, without
changing the destination root default. This completes this tuning-copy component.
Remaining timeline/track/Note Grid and other model walkers, complete-copy
admission/publication, retained catalogue/V1 field coverage, saved-input compiler
and Sound runtime integration still block full Phase 10A acceptance. The phase
remains active; no persisted/wire contract, shipping consumer or unsafe code was
changed.

## Timeline copy frame

Extend the existing captured-source copy plan with patterns/notes, reusable
relative automation clips/slots/lanes, both track variants and their automation,
both placement variants and project automation. These are ordinary authored data
walkers using the same owned-ID map and required external-reference resolver.
Document-owned Note Grid graphs are referenced rather than implicitly selected;
their own materializer remains required. This component neither changes a schema
nor enables the saved-input compiler or complete-copy publication service.

A CopiedTimeline DTO contains combined destination sections, with no authority to
publish. Preserve destination entries and append selected source roots in captured
order; canonical pattern/clip pools are sorted by identity. Preserve all note
fields, authored note_order, lane/point/send/placement/track ordering, optional
absence, hidden note onsets, zero versus absent lengths, relative target variants,
parameter keys and mix stages. Exhaustive field/variant matches classify all
identity-bearing data. Scalars remain typed leaves; no clipping, conversion or
runtime table generation occurs. Copy-owned notes, slots and lanes use fresh IDs.
Relative Node targets use their fresh owned slot; placement slots and concrete
nodes, track instance/send/target references, note-graph references and all
absolute target owner variants use the shared resolver. A selected external
reference is remapped; exact in-document references retain their target; imports
require explicit typed bindings. Optional null stays null and never substitutes
for a missing required binding.

Check exact generated coverage for Pattern, Note, Clip, NodeBindingSlot, Track,
Placement and AutomationLane against the plan map. Selecting only an owned child
without its materialized parent refuses; project automation lanes are valid roots.
Other entity kinds remain the responsibility of their own walkers. Whole-root
validation must still check reference owners/roles, slot source compatibility,
send roles/collisions and destination custody, including after multiple external
references are deliberately bound to the same target. A DTO is not admission.

Conformance must actually publish combined selected timeline sections, verify
all mapped identities and both reference policies, two differently configured
tracks sharing an instance, automation-only tracks without audio objects,
relative slots and explicit unassigned nodes, authored order and values. Exercise
both placement variants, absolute owner variants, source-only graph bindings,
missing import bindings, foreign binding contexts, orphan child selection, empty
selection, and whole-root rejection of incompatible slot bindings without changing
the active root. Also compose with copied instrument/editor materialization so
owned source instance/node targets resolve through the same plan. Falsifiers are
lost authored data, aliasing an original owned entity, an implicit import binding,
partial coverage or failed preparation that changes the active document. These
block acceptance; optional implementation detail does not. The full 10A scope,
Note Grid/bus/editor walkers, complete-copy admission and runtime qualification
remain open.

### Timeline copy implementation and development checks

The new captured-source walker materializes all selected patterns/notes, relative
clips/slots/lanes, both track variants, placements and project automation through
one plan. Its DTO holds five combined plain destination sections. Public DTO
fields carry unvalidated model data, not snapshot, allocator or publication
capabilities. Exact per-kind coverage rejects orphan notes, slots and owned lanes;
root project automation lanes remain directly selectable. External note-graph
references stay explicit and do not acquire ownership through copying a pattern.

The initial four root conformance tests compose timeline materialization with an independent
instrument/editor copy in-document and across different namespaces, exercise all
six concrete automation owner variants and all relative target variants, compare
notes including expression/glide/ornament, and check differently configured shared
instance tracks, both placement forms, root lanes and nullable bindings. A
placement-only import rejects a deliberately incompatible slot owner during whole
root preparation with the active destination unchanged, then publishes with valid
explicit bindings. Empty selection, foreign bindings and owned-child-only requests
have separate checks. Development compilation caught a test calling a private
census method and an unused must-use closure; the test now uses the public closure
API and asserts membership without widening the production API. Targeted checks,
independent review and the repository gate must pass before this component commits.
The Phase 10A stopping rule and all remaining matrix obligations stay active.

Development root tests also exposed two mistaken test assumptions about the first
node after canonical pool sorting. Assertions and placement bindings now use the
stored explicit source target IDs rather than a graph-vector position. All four initial
timeline root cases passed after that repair. The final negative import checks
name each missing pattern/track/slot/node binding and require the precise
placement-slot owner mismatch during whole-root validation. Targeted Clippy
passed without warnings before those assertion-only strengthenings; the full gate
below covers the final source.

### Timeline copy review findings and conformance repair

The independent uncommitted Claude read found no production-walker defect. It
identified two blocking evidence gaps: import fixtures reused matching local ID
numbers despite different namespaces, and no missing Some reference was tested
against silent conversion to null. These findings were read and reported before
repair. The review also suggested clarifying attached instrument layouts versus
remaining note-lane/other editor metadata, checking precise refusal reasons,
additional orphan owners and send-collision coverage. The precise slot-owner
refusal assertion was already added while the review was running.

Destination test fixtures now start allocation above 256 prior ordinals in a
different namespace. The existing default fixture still starts at the unchanged
zero floor; helpers take typed AllocationState rather than rewriting data IDs.
Every positive imported external target is asserted different from its source
number. The placement-only case checks the published destination pattern, track,
slot and node IDs, rather than comparing them against source bindings. Five
missing-Some cases cover track instrument, automation-track target, pattern graph,
note graph and placement node; each requires the exact MissingBinding diagnostic
with the source identity and leaves both active owners current. No production
method or contract changed. Focused independent reread and affected checks follow.

### Timeline copy final verification — 2026-10-22

The independent uncommitted review found no production defect. Both consequential
evidence findings were repaired; the focused independent reread accepted the
repairs with no blocking defect. Its optional documentation observations are
resolved here: the earlier four-test counts describe initial development, while
the final module contains five root tests. The single-return-bus expectation
helper remains limited to its explicit one-bus fixture rather than qualifying
multi-bus collisions. No reviewed production code changed during test repairs.

All 27 complete repository/evidence/capability commands passed with no compiler
warnings. After the final conformance repairs, all eight affected formatting,
workspace Clippy/tests, all-target configuration, fast documentation and diff
commands passed again. The final Project package has 326 runnable tests and 16
compile-fail examples. Local command records are in
/tmp/pertylizer-10a-copy-timeline/quality-results.json; implementation, tests and
this work record are the durable evidence rather than those temporary logs.

Patterns/notes, reusable clips/slots/lanes, instrument and automation tracks,
placements and project automation now use the central copy map and explicit
reference resolver. Actual whole-root conformance composes them with independent
instrument/attached-layout copying and tests both owned targets and disjoint-ID
import bindings. This completes the timeline-copy component, not the full copy
service or Phase 10A. Note Grid, bus and remaining editor materializers, atomic
complete-copy admission/publication, retained catalogue/V1 mapping, saved-input
compiler and Sound runtime qualification still remain. No persisted/wire contract,
shipping edge or unsafe code changed; Phase 10A stays active.

## Note Grid copy frame

Continue the central copy service with saved Note Grid graphs and their associated
layout intent. Select graphs explicitly: patterns and notes hold document-owned
references and never implicitly own a graph. The same existing plan remaps graph,
node, edge and associated layout/group identities; edge endpoints, terminal node,
layout graph/node/group endpoints all use the owned map. Preserve every authored
configuration, source text, random seed, description, graph color, edge signal and
input port, and saved layout intent. Exhaustive configuration/structure matching
must expose future identity-bearing additions for classification. Native Note Grid
Script stores source text only; no DSP ScriptStateId or compiled program is invented.

Return the combined destination graph pool and a delta of selected fresh layouts
with no publication authority. Append that delta exactly once alongside other
materializers; existing destination layouts are never included in the delta.
Associated layouts must be selected rather than silently omitted. Check exact
materialized coverage against the selected identities drawn from captured Note
Grid graphs and their associated layouts, including children selected without a
parent. Other DSP/editor kinds belong to their own materializers. Root validation
and destination custody still apply before publication. Unrenderable authored
Script text remains editable/copyable; this qualifies no runtime compilation.

Conformance must publish all retained configuration kinds with fresh identities,
rewritten edges and terminal, associated layout/groups, and copied patterns/notes
pointing at the new graph through the same plan. Verify original snapshots and
existing destination graph/layout entries stay unchanged. Test standalone Source
terminal/empty graph, orphan node/edge/layout requests, missing associated layout,
empty selection and foreign binding context. Imported copies use a disjoint
ordinal range; no external graph-name or slot-order inference is permitted.
Lost configuration/layout fields, original owned-ID aliases, skipped planned
identities or a failed preparation changing the active root blocks acceptance.
The remaining bus/editor/complete-copy/compiler/runtime and full 10A gates stay open.

### Note Grid copy implementation and development evidence

The saved-data walker uses the existing source capture, common owned map and
associated-layout helper. It exhaustively classifies all twelve configuration
variants and the Arpeggiator fields; source strings and seeds remain authored
leaves. Graph/node/edge/output and layout/group/member/port references are rewritten
without constructing runtime programs or DSP ScriptState identities. Coverage
checks include only captured Note Grid/associated-layout identities so selected
DSP content remains another walker's responsibility. Layout extraction preserves
captured source layout order even when that differs from canonical graph order.

The positive root test publishes copied neutral patterns, all retained node
configurations (including deliberately invalid Script source), all signal/input
edge forms, Node and Source terminals, a separate empty graph and both associated
layouts. The two other tests cover missing/orphan selections and empty/foreign
contexts, with an unchanged publication in the empty case. Source layout order deliberately differs from
graph order. Copies preserve groups, exposed ports, viewport and node positions.
The import destination starts above 256 ordinals in another namespace. Missing
layout and orphan graph node/edge/layout/group requests refuse; empty and foreign
contexts are explicit. Existing destination content, original snapshots and all
materialized mapped identities are checked. Independent review and the complete
repository/evidence gate follow before delivery. This implements stored graph
copying, not saved-source compilation or the remaining full Phase 10A obligations.

### Note Grid independent review and composition repair

The independent uncommitted Claude review found no blocking defect and confirmed
exact coverage, stored configurations, reference rewriting and source/layout
ordering. Its findings were read and reported before repair. NoteInput and
NoteSignal now use explicit exhaustive matches, so future variants require
classification. The shared editor-section composition hazard is resolved now:
CopiedNoteGrids.layouts contains only fresh selected layouts, like
CopiedInstrument.layouts; the graph pool remains combined destination data.
Callers append the layout delta once. This changes only this uncommitted DTO's
shape, not an existing published API or persisted schema. The frame above is
updated to the final rule. Tests retain destination layouts and preserve source
layout order under that composition.

The evidence wording now distinguishes the one positive publication test from
the negative-context and unchanged-publication tests. Optional assertions also
check each exposed-port direction separately, existing destination patterns,
empty-graph layout references and fresh layout/group IDs. A focused independent
reread covers the exhaustive identity classification and layout composition
repair; affected checks must pass on the final source.

### Note Grid copy final verification — 2026-10-22

The independent uncommitted review and focused reread accepted the final Note
Grid component with no remaining defect. The final layout delta composes without
overwriting other materializers; signal/input variants are exhaustively matched.
All 27 complete repository/evidence/capability commands passed without compiler
warnings. After the identity-classification and composition repairs, all eleven
affected formatting, build, documentation, MSRV, workspace Clippy/tests,
all-target configuration, fast documentation and diff checks passed again.
Project tests total 329 runnable tests and 16 compile-fail examples. Local command
records are in /tmp/pertylizer-10a-copy-note-grid/quality-results.json; the durable
artifacts are the implementation, conformance tests and this work record.

Selected saved Note Grid graphs now materialize through the central map with
fresh associated layout intent and pattern/note references in actual root
publication. The remaining buses, other editor metadata, complete-copy admission,
catalogue/V1 mapping, saved-input compiler and Sound runtime requirements remain
active. This is component verification, not Phase 10A exit or a renderability claim.
No persisted/wire contract, shipping dependency or unsafe code was changed.

## Master and return bus copy frame

Continue the common copy map with a per-bus materializer. CopiedBus distinguishes
Master and Return data; it neither replaces a singleton role nor appends to an
active root. A caller explicitly attaches the prepared bus and its fresh layout
delta to a whole candidate. Master replacement must still validate all remaining
destination references; no incoming reference is silently retargeted. Return
copies preserve metadata, mix, send order and every send value. Required send
targets use the common owned/external resolver and never disappear on a missing
binding. Stored routing is not a newly qualified rendering law.

The selected bus owns its effects graph, nodes, edges and Script state. Reuse the
existing DSP graph/order walker and verify the captured Master/Return role and
required authored effect order. Associated source layouts must be explicitly
selected and are copied in captured source order through the same helper as
instruments and Note Grid. Exhaustively classify the bus, mix, metadata and send
fields. This per-root API refuses an unselected source bus; the complete-copy
service still owns global materialization coverage and resource admission.

Conformance must publish copied returns with owned and explicit external sends,
selected track sends targeting a new return, and explicit master-role replacement
with fresh graph identities and unchanged authored values/order. Import fixtures
use disjoint local ordinals. Check Script source/history/state remapping and fresh
associated layouts, original snapshots and destination entries. Negative cases
cover missing external sends, a return send bound to master, two distinct source
send targets bound to one destination return, a missing associated layout, foreign
bindings, an unselected bus and a master replacement leaving an incoming reference
to the old role. Failed candidates must leave the active snapshot unchanged.
Lost send/graph/layout fields, old owned-ID aliasing or implicit role/reference
replacement blocks acceptance; optional implementation detail does not. Other
editor intent, complete-copy service, catalogue, saved compiler and full 10A
obligations remain open.

### Bus copy implementation and development checks

The per-root CopyIdentityPlan.copy_bus API qualifies the selected captured BusId,
returns an explicit CopiedBus Master or Return variant and reuses the existing
DSP graph/effect-order and associated-layout walkers. Layouts are fresh deltas,
matching instrument and Note Grid composition. Return metadata/mix/send fields
are exhaustively classified; required targets use the same owned/external map.
Master attachment remains an explicit candidate edit, with no automatic deletion
of old-role layout or incoming references. Global materialization/resource
admission remains the complete-copy service's responsibility.

Four root tests exercise returns composed with a copied track, owned and disjoint
external bus targets, preserved sends and distinct mix data, ordered effects with
AudioStereo Script source/parameter history and a fresh ScriptStateId, associated
layouts, and explicit master replacement. Negative checks require MissingBinding,
SendRole, DuplicateSend, LayoutNotSelected, unselected-source/foreign-context
refusals and the exact missing old-master incoming reference on replacement.
The initial development build caught a mistaken ScriptDomain variant name and an
unused mutable test binding; the corrected fixture uses the declared AudioStereo
variant without changing production schemas. Repository verification and an
independent uncommitted review follow. The full Phase 10A scope remains active.

### Bus copy final review and verification — 2026-10-22

The independent uncommitted Claude review found no blocking defect, false claim
or missing required evidence. It confirmed exhaustive bus-field classification,
source/role custody, shared graph/state/order remapping, explicit send targets,
layout deltas and actual publication/refusal checks. Optional stronger test
assertions are not evidence of additional implementation scope; bus-layout groups
remain covered through the same shared helper's instrument/Note Grid tests. The
status row retains the precise authored-tuning and attached-layout wording.
No production or conformance repair was required after the reviewed gate.

All 27 complete repository/evidence/capability commands passed without compiler
warnings, including workspace tests, V2 configurations and MSRV. Project tests
now total 333 runnable tests and 16 compile-fail examples. Local command records
are in /tmp/pertylizer-10a-copy-bus/quality-results.json; source, conformance tests
and this work record remain the durable artifacts.

Selected Master/Return buses can now materialize through the common plan with
fresh graph/state/layout identities and explicit routing references. Master-role
replacement still needs a deliberate candidate edit and whole-root validation;
old incoming references are never retargeted implicitly. Global materialization
coverage, complete-copy/resource admission, remaining editor intent, retained
catalogue/V1 mapping, saved-input compiler and Sound runtime qualification remain.
The full Phase 10A objective stays active. No persisted/wire contract, shipping
dependency or unsafe code changed.

## Aggregate editor copy frame

Add one editor aggregate over the same captured copy plan. The complete-copy
composer must use this as its single candidate.editor writer; per-model layout
deltas remain standalone conveniences and must not also be appended. Require all
source layouts attached to selected graphs to be selected. Selected layouts may
only accompany their selected owned graph; unsupported reattachment to an existing
graph refuses. Preserve captured layout order and all saved positions, groups,
ports and viewport values through the common helper. Verify exact selected layout
and group materialization, including orphan-group refusal.

Copy note-lane intent only for selected owned notes, remapping NoteId while
preserving the exact VoiceLaneIndex; absent intent stays absent. Merge fresh
layout/lane data with the captured destination. An explicit EditorProjectIntentCopy
policy chooses KeepDestination or CopySource for project-level focused instrument
and row grid. CopySource retains source null focus exactly; a non-null focus uses
the same owned/in-document/explicit import resolver. A missing Some import binding
refuses rather than becoming null or taking the destination's focus. Row-grid
values are typed authored data; no transient selection, scroll cache or widget
state is introduced. Exhaustively classify EditorMetadata and its nested fields.

Conformance must publish instruments, Note Grid, neutral patterns and the one
editor aggregate together, proving associated layouts are included once, focus
maps to an owned copied instrument under CopySource and stays at the destination
under KeepDestination, and row-grid policy is explicit. Import fixtures use
disjoint local ordinals. Check editor lanes zero, 255 and absent, explicit external
focus binding, null versus Some focus, exact layout/group coverage, missing layout,
unsupported reattachment, orphan group, empty and foreign contexts. Whole-root
validation and private destination custody still precede publication. Lost saved
intent, implicit focus bindings, duplicated/dropped layouts, missing copied-note
lane assignments or failed preparation changing the active root blocks acceptance.
Global complete-copy/resource admission, catalogue/V1 mapping, saved-input compiler
and runtime qualification remain part of the full active 10A scope.

### Aggregate editor copy implementation and development checks

The new copy_editor API prepares one combined EditorMetadata section and
EditorProjectIntentCopy explicitly chooses project focus/row-grid disposition.
Layouts use the existing owned helper with exact layout/group coverage and no
standalone reattachment fallback. NoteLaneIntent entries follow only selected
owned notes; lane indices are copied exactly and absent entries remain absent.
Non-null copied source focus uses the shared reference resolver; null is retained.
Per-model layout deltas must not also be appended when using this aggregate.

Three root conformance tests pass, including in-document and disjoint-ordinal
import publication with both project-intent policies. Instruments, Note Grid and
patterns compose with a single editor section, every expected layout appears
exactly once, lanes zero/255 follow copied notes and a third unassigned note stays
unassigned. Separate imports test missing and explicitly bound Some focus versus
source null, differing row-grid values and source-owner currency. Context tests
require exact unsupported-layout, missing-layout, orphan-group and foreign-binding
diagnostics; empty copy commits as Unchanged. Targeted Clippy passes without
warnings. Independent review and the repository gate follow before delivery; the
full 10A objective and complete-copy/catalogue/compiler/runtime work stay active.

### Aggregate editor copy independent review

The independent uncommitted Claude review found no blocking defect and confirmed
layout/group coverage, source order, note-lane preservation, explicit focus/grid
policies, private context checks and actual composed publication. Its findings
were read and reported before repair. Minor documentation clarifications now
state that per-model layout deltas and the editor aggregate are alternative
composition paths; they must not both be appended. The editor status row retains
monitor metadata and complete-copy integration as remaining work. These are
comment/status clarifications of the reviewed implementation, not behavior changes.

The aggregate's per-layout equality checks deliberately reuse already qualified
instrument/Note Grid helper outputs; those earlier tests separately inspect the
saved fields. Bus-layout aggregation and stale destination checks remain enforced
by the generic graph/layout filter and publication custody, without claiming a new
aggregate-specific runtime test for those cases. Catalogue, V1 mapping, complete
copy admission, saved-input compilation and runtime remain outside this component.

### Aggregate editor copy final verification — 2026-10-22

The independent uncommitted review accepted this component with no blocking
defect. No behavior repair was required. API comments/status clarifications were
author-audited; behavior bytes stayed unchanged, and formatting, Rustdoc, the fast
documentation checker with its 49 tests and diff checking passed again. All 27
complete repository/evidence/capability commands passed with no compiler warnings.
Project checks contain 336 runnable tests and 16 compile-fail examples. Local
command records are in /tmp/pertylizer-10a-copy-editor/quality-results.json; source,
conformance tests and this work record remain the durable evidence.

The current editor schema can now compose through one copy aggregate, including
saved note-lane intent and explicit focus/row-grid disposition. Remaining transport
section/clock copying, complete materialization/resource admission and publication,
retained catalogue/monitor metadata and V1 mapping, saved-input compilation and
Sound runtime qualification still block the full Phase 10A exit. No shipping edge,
persisted/wire contract or unsafe code changed; the goal remains active.

## Transport and section copy frame

Complete the current schema's remaining transport materializer. A captured plan
copies only selected document-owned Section IDs through the common fresh map.
Preserve section name/kind/start/length/color and multiplicity; combine destination
sections with the selected source sections, then stable-sort by start as the root
canonicalizer does. Destination sections precede source copies at equal starts,
and captured source order at equal starts is retained. Verify exact planned
Section coverage, not a count-only approximation.

TransportClockCopy explicitly chooses KeepDestination or CopySource for default
tempo, tempo changes, default meter, meter changes and authored loop. Exhaustively
classify these structures and preserve typed authored values. No section or
placement is rescaled, clipped or translated. No runtime position, sample clock
or host loop state is introduced. CopySource with zero selected sections is an
explicit clock-value replacement. KeepDestination with no section selection is
always a no-op; CopySource can also be unchanged when the source clock values
already equal the destination's. Root validation and destination custody still precede publication.

Conformance must publish selected sections under both clock policies, checking
fresh IDs, disjoint imported ordinals, exact source/destination clock intent,
ramps, meter changes, disabled versus absent loops and section values/order.
Exercise equal-start sections in both documents, empty KeepDestination/no-op,
empty CopySource clock edit and foreign binding context. Losing section intent,
implicit clock replacement, changed equal-start tie order, partial materialization
or a refusal changing the active root blocks acceptance. Root metadata/default
roles, complete materialization and resource admission, catalogue/V1 mapping,
saved-input compiler and runtime still belong to the active full 10A objective.

### Transport copy implementation and development checks

The captured-plan transport walker uses the common ID map for selected sections
and verifies exact Section materialization. It returns a combined section pool
with stable start ordering, preserving destination-before-source ties and captured
source tie order independently of ordinal or selection order. The explicit clock
policy copies either captured destination or source tempo/meter/loop data without
rescaling sections or deriving runtime timing.

Three root conformance tests and targeted Clippy pass without warnings. The
positive test publishes selected sections in-document and into a disjoint-ordinal
namespace under both policies. Source equal-start order deliberately differs from
ID order and caller selection order, and an unselected section stays uncopied.
Other cases verify no-op empty KeepDestination, foreign bindings and an explicit
clock-only CopySource publication with unchanged allocation/sections, including
disabled and absent source loops. Complete repository verification and independent
review follow before delivery; complete-copy/root-role/resource admission and all
remaining catalogue/compiler/runtime requirements stay part of active Phase 10A.

### Transport copy independent review and evidence precision

The independent uncommitted Claude review found no blocking defect. It confirmed
exact Section coverage, authored field preservation, stable equal-start ties,
explicit clock policy, context/custody and actual publication. Findings were read
and reported before repair. The frame now states the exact no-op law:
KeepDestination with empty selection is always unchanged; CopySource replaces
values and also stays unchanged when the clock values already match. The existing
empty-selection test now commits both equal-value policies as Unchanged. One
source section has a distinct color so hard-coded or swapped section colors can
fail the positive test. The API comment explains combined sections and required
candidate/custody validation. No production behavior changed; affected checks
follow without restarting the accepted implementation review.

### Transport copy final verification — 2026-10-22

The independent uncommitted review accepted this component with no blocking
defect. The exact no-op wording and optional color/equal-clock assertions were
author-audited without changing the production behavior. All 27 complete
repository/evidence/capability commands passed without compiler warnings. After
the final assertion/comment changes, all eight affected formatting, workspace
Clippy/tests, all-target configuration, fast documentation and diff commands
passed again. Project checks contain 339 runnable tests and 16 compile-fail
examples. Local command records are in
/tmp/pertylizer-10a-copy-transport/quality-results.json; implementation, tests and
this work record are the durable evidence.

Current-schema transport/section data now participates in the common copy map,
with explicit clock-value disposition and stable authored ties. Complete root-role
composition, global materialization and binding-consumption checks, resource
admission and atomic complete-copy publication remain, along with all retained
catalogue/V1, saved-input compiler and Sound runtime requirements. The full Phase
10A goal stays active. No persisted/wire meaning, shipping dependency or unsafe
code changed.

## Complete current-schema copy preparation frame

Build the prepared merge path for the current ProjectCandidate schema using all
existing materializers, one captured plan and one injective owned map. This is
not retained-catalogue completion, independent-document fork/lifecycle, a shipping
consumer, 10B's exclusive operation facade, saved-input lowering or runtime
qualification. The public privileged low-level prepare/materializer APIs remain;
consumption and resource-admission guarantees apply specifically to prepare_copy.
The full Phase 10A objective and those outstanding obligations are preserved.

The owner checks private destination custody before preparation. Explicit policies
choose destination or source project metadata/default tuning/default glide/seed,
transport clock and editor project intent. These global value replacements can
change the meaning or renderability of existing destination content; they are not
identity-reference retargeting or claims of preserved sound. Source seed None is
retained, even when it makes consumers unrenderable. FollowDestinationDefault
remains symbolic ProjectDefault and follows the final chosen root default; a
fixed prior definition needs Definition(existing ID). Glide override None retains
its existing authored absence/inheritance law, not an invented fixed-source glide.
Unlike the tuning import policy, it introduces no new reference to a source tuning
entity. Equal-value root policies are consumed choices and may be unchanged.

Master policy KeepDestination requires the source master not selected;
ReplaceSelectedSource requires it selected. Replacement explicitly removes exactly
the old destination master's owned closure plus its associated graph-layout/group
intent. A private editor aggregation variant excludes only those computed old
layout IDs; the public copy_editor API stays unchanged. Other incoming destination
references are never rewritten or dropped and must still pass root validation.
No arbitrary destination-edit disposition list is introduced. The exact difference
between before/after identity censuses must equal the mapped fresh set and this
explicit old-role removal set, in both directions. Every root field is exhaustively
classified. Unsupported/orphan selections refuse rather than advancing allocation.

Retain the binding-consumption obligation: reject unused explicit external pairs,
per-instrument default choices and sidechain omissions. Build a private operation
context by copying input choices after admission, with a fresh shared off-thread
Arc/Mutex usage tracker. Record only after successful resolution, and hold guards
only for set insertion, never across nested resolver calls. Repeated use is
idempotent. Poison/deferred audit failure must prevent prepared publication; a
module-private poison test is injection evidence, not a production-failure claim.
Keep both binding types' existing Send/Sync/UnwindSafe/RefUnwindSafe traits, checked
against baseline before changing their fields. Do not derive public Clone or add
a closed CopyReferenceError variant. Never count uses from an earlier operation or
from model outputs not attached to the candidate. Per-model discarded layout
conveniences contain only owned references; the editor aggregate is the single
editor writer. Root policy enums are always applied; master selection mismatch
refuses, while equal-value root policies are not unused requests.

Resource limits are typed host policy checked before model-content and audited
choice cloning, after existing plan/census/input-binding allocation. Measure
selected entities, supplied choices, combined captured document JSON lengths
(count both captures even for the same snapshot), final prepared encoded document
length and final referenced canonical asset bytes counted once per asset ID.
The captured-input budget includes unselected authored content. Final asset bytes
include the captured destination's referenced assets, exclude unreferenced source
payloads, and do not bound new physical payload allocation or owner-lifetime
retention/comparison cost. JSON byte limits bound measured data/artifact volume,
not peak heap or hard execution time. Exact final lengths come from the prepared
snapshot after canonicalization/floor restoration, via private accessors. Checked
arithmetic refuses overflow. No limit clamps or changes authored content.

Falsifiers: a missing/extra fresh identity or undeclared old identity removal,
unclassified root field, unused supplied pair/policy accepted, stale/audited uses
leaking across attempts, poison still prepared, capture/owner bypass, budget
quantity/overflow accepted, or failed preparation changing owner content,
allocation/high-water, revision or asset capture. Evidence must actually publish
all current sections together with disjoint import IDs, explicit policies and
source leases surviving source teardown. Isolate missing/unused bindings,
unsupported/orphan selection, master-role errors and dangling incoming refs,
same-namespace independent owners, stale plans and poisoned audit. Limits need
exact-limit passes and one-over refusals, huge single-entity source text, shared
asset counting/unselected source assets, and decimal-width growth from low source
IDs to destination high-water near 10^19. Admission must precede binding resolution
on an over-budget/missing-binding input. No partial publication or allocation is
accepted. Full copy service consumers and the rest of the 10A matrix remain open.

### Complete-copy design consultation and resolved asymmetries

The fresh read-only Claude consultation identified concrete frame holes before
implementation: master's associated layout was outside its owned closure; global
default replacement changes existing content; root policies needed explicit
consumption/no-op laws; the old low-level prepare path bypasses any new gate; and
encoded byte budgets cannot claim heap/time or lifetime-asset limits. These were
read and reported before the resolved rules above. The private editor variant,
exact old-role removal set, final-root default interpretation, explicit scope of
admission and distinct measured byte quantities resolve those choices. Audit
guards never enclose nested resolution; each operation gets a fresh tracker.
The final implementation and evidence still need a fresh independent uncommitted
review; this consultation neither authored that implementation nor accepts it.

### Complete-copy implementation and development evidence

DocumentRevisionOwner.prepare_copy now materializes all selected current-schema
roots through the common map. It uses one editor aggregate, explicit root/master/
clock/editor policies, exact fresh/removed identity-set checks and the existing
prepared-snapshot/commit boundary. Only the computed old master closure and its
associated layout/group intent can be removed under explicit replacement; other
incoming references still validate. Whole-schema classification is exhaustive.

A private fresh audited binding context records successful external resolutions,
default-tuning policies and sidechain omissions. Guards cover only set insertion;
poison or inconsistent/unused consumption refuses before returning a prepared
snapshot. Public contexts remain untracked and do not derive Clone. The retained
Send/Sync/UnwindSafe/RefUnwindSafe contract passed before and after adding the
private tracker. Private unit tests cover repeated use, distinct unused choices,
operation-local state and intentionally injected poison; these do not claim a
natural production poison path. Measured byte addition refuses overflow.

Typed admission checks selected entities, supplied choices and both captured JSON
lengths before audited/model clones. Private prepared-content accessors measure
final canonical/restored JSON and referenced unique asset bytes after preparation.
These are data-volume limits; prior planning/binding allocation, peak heap/time and
owner-lifetime asset retention remain outside that claim. No bytes are silently
clamped, re-encoded or interpreted as another asset role.

Twelve integrated root tests pass: complete current-schema import and in-document
duplication, original destination entities and source lease survival, final-root
ProjectDefault tuning and absent glide override, operation-local reusable choices
after budget/unused refusals, exact and one-over limits for all five quantities,
huge single-node Script content with constant entity count, admission before a
missing binding, 20-digit fresh-ID growth exceeding the final-byte budget, shared
asset counting excluding an unselected large source asset, equal namespace/raw
instance tokens with distinct owner custody, stale plans and prepared commits,
unsupported child/master selection, equal-value/no-op root policies, retained
incoming master references and asset encoding conflicts. Destination
snapshot document/asset pointers and revisions are checked after refusals. Four
new private audit/admission tests and the trait integration test also pass.

Development compilation caught an unused planned test import and the test helper
assuming AssetEncoding had Ord; the helper now deduplicates by AssetId and checks
encoding agreement, without adding an ordering meaning to the production enum.
Targeted Clippy passes without warnings. A fresh independent uncommitted review
and the full repository gate follow. This does not complete independent project
fork/lifecycle, the full retained catalogue/V1 mapping, saved-input compiler,
Sound identity/runtime qualification or the whole Phase 10A objective.

### Complete-copy independent review and evidence repair

The independent uncommitted review found no blocking implementation defect and
confirmed the frame's identity, singleton, audit, admission and custody rules.
Its consequential evidence findings were read and reported before repair. The
full-import source now differs from the destination in every clock field and in
row grid; guards assert those differences, and the published result checks every
chosen source clock field and row grid. This falsifies a composite that silently
passes KeepDestination to either submaterializer.

The large-source admission-order test first proves the same missing-binding plan
fails with the exact source default-tuning MissingBinding under generous limits,
then requires the captured-byte admission error under the constrained limit. The
work record corrects decimal growth to twenty digits (10^19) and narrows pointer/
revision refusal evidence to the destination owner actually checked. Source-owner
currency remains checked in its stated successful cases. No production behavior
changed. Focused independent reread and affected verification follow.

### Complete current-schema merge final verification — 2026-10-22

The independent uncommitted review found no blocking implementation defect;
the focused reread accepted every consequential evidence repair with no remaining
defect. The final import test proves every source clock/row-grid policy through
the composite, and admission-order evidence first proves the missing-binding
premise. No production repair was required after the reviewed implementation.
All 27 complete repository/evidence/capability commands passed without compiler
warnings. After the final evidence assertions, all eight affected formatting,
workspace Clippy/tests, all-target configuration, fast documentation and diff
commands passed again. Project checks contain 356 runnable tests and 16
compile-fail examples, including twelve composed-root tests, four private audit/
admission tests and the baseline/post-change binding-trait check. Local command
records are in /tmp/pertylizer-10a-complete-copy/quality-results.json; implementation,
conformance tests and this work record are the durable evidence.

prepare_copy now provides complete selected current-schema merge preparation,
identity-delta and binding-consumption admission, measured resource limits and a
validated draft for the existing serialized commit. Its guarantees apply to this
entry point; privileged low-level preparation remains available until the 10B
facade. Independent-document duplication/new-namespace lifecycle, the full
retained catalogue/monitor/Script binding-value model and V1 mapping, complete
saved-input lowering/admission and Sound native/derived/Voice identity/runtime
qualification remain required by the full active Phase 10A objective. No shipping
consumer, persisted/wire meaning or unsafe code changed; this is not phase exit.

## Independent current-schema document copy frame — 2026-10-22

The next component closes the current-schema independent-copy lifecycle, using
one rewrite kernel with existing-document merge. Falsifiers are a retained source
namespace, aliased full logical identity, lost or misdirected field/reference,
leftover provisional entity, inherited exhausted source allocation cursor,
instance admission before complete validation/resource admission, or registry/
source mutation after refusal. This does not close the whole Phase 10A scope.

The authored design received a fresh independent Claude consultation before the
new lifecycle implementation. It found no core falsifier and identified seven
contract/wording holes. Findings were read and reported before incorporation:
share result checks over document/encoded length/assets rather than an existing
owner's prepared revision; keep an actual snapshot in the public existing-target
wrapper; add a new non-exhaustive error rather than extend closed public errors;
count generated tuning choices and provisional encoded bytes; historical Script
history belongs to the captured snapshot; the caller maintains admitted namespace
exclusions; tuning reuse avoids inventing a scale, not asset conflicts.

A private CopyContext holds the captured source, census/closure, single injective
map, allocation candidate, nonce and source-is-destination fact. Its target view
is either a real snapshot or validated plain initial-document data. Public
CopyIdentityPlan retains its actual destination snapshot and unchanged public
methods; its bindings privately borrow the shared context. The new target is
never a fabricated snapshot or revision capability. Existing copy walkers forward
to the context; no second serialized or ad-hoc identity rewrite is introduced.

The provisional new target has exactly four allocated identities: an empty master
bus/graph and one authored tuning/keyboard mapping. Every other entity collection
is empty. Source default scale/mapping content supplies the provisional tuning;
the source encoded-byte lower-bound check precedes this clone. Allocation starts
from zero in the new namespace, never the source high-water. All source census
entities are selected and mapped from provisional floor four. The exact delta
check permits removal of only those four provisional entities. The final cursor
therefore includes four intentional holes plus the copied live entities, with no
retained source-origin map. Source u64::MAX allocation is not new-project exhaustion.

The registry's independent-copy entry point automatically excludes the captured
source namespace in addition to caller-supplied admitted namespaces. The caller
must add the returned namespace to its own admitted set; the instance registry
stores runtime instance tokens, not namespace reservations. Namespace generation
and final instance mint use OS entropy with separate trusted injected test hooks
and their existing eight-attempt collision limits. A generated but unadmitted
namespace does not reserve an application instance.

All root/clock/editor intent copies from the source, including symbolic instance
ProjectDefault, absent glide override and optional seed. Generated explicit
FollowDestinationDefault choices count toward the policy limit; the final root
default names the copied source definition. Fixed tuning and all other references
use the same required resolver. Captured byte admission includes source plus
provisional JSON; result admission measures final JSON and unique referenced
canonical asset bytes. Planning and binding allocation, peak heap/time and later
owner-lifetime asset retention remain outside these data-volume bounds.

Shared initial-document preparation performs root validation, exact referenced
asset selection, initial Script-floor collection and encoding. The new allocation
already covers the provisional floor, and a new lifetime's admitted asset set is
its referenced set. Historical snapshots retain their own saved Script parameter
history, not a source owner's later floor; every copied node has a fresh logical
identity. After usage audit, exact identity delta and result admission succeed,
only the application's shared registry mints the final runtime instance. No
scratch registry, temporary opened document or fallible post-mint work is used.
No persisted/wire contract, existing public API, shipping dependency or unsafe
code changes. Full catalogue/V1 mapping, saved compiler and Sound qualification
remain explicit Phase 10A obligations.

### Independent-copy conformance and review findings

Seven new root conformance tests pass: every serialized current-schema field is
compared modulo an independently expected ordinal map; declarations, references
and orders must remap even when an old ordinal would still be valid. Other
fields and Script parameter-local history remain exact. Both fixed and symbolic
tuning and present/absent project seed are exercised. Exact asset leases survive
source teardown. Separate cases cover source u64::MAX, historical metadata and
Script history despite a later source floor, source/caller namespace exclusions,
eight collision attempts, entropy/capacity/final-instance collisions, all five
resource refusals before final mint and successful reuse after refusal. Public
plan, source-token and binding Send/Sync/unwind traits compile. Ordinary editable
uncompilable Script text remains authoring data, not a copy refusal.

The independent uncommitted review found no high-risk contract defect. It found
that provisional/final data preparation errors were labeled "final opening";
they now have a separate Preparation diagnostic, while only registry admission
uses Open. An unused new identity-error alternative was removed. Requested item
placement above private test modules and updated module descriptions were also
applied. The reader predicted an items-after-test-module Clippy gate failure;
the actual complete gate passed without that warning before the placement change,
so this prediction is not recorded as an observed failure. Findings were read and
reported before repair. Focused diagnostic/placement reread and affected checks
follow; no identity, admission ordering, serialization or rendering law changed.


### Independent current-schema copy final verification — 2026-10-22

The fresh independent uncommitted review and focused diagnostic/placement reread
accepted the final implementation with no remaining defect. Every preparation
error is distinguished from final registry admission. The present seed premise
was checked directly: the base fixture sets Some(ProjectSeed::new(u64::MAX));
the symbolic-tuning pass deliberately sets None, and the field oracle preserves
both values. No full compiler, state-migration or phase-exit conclusion is drawn.

All 27 complete repository/evidence/capability commands passed without compiler
warnings. After the diagnostic/placement repair, all eleven affected formatting,
build, workspace Clippy/tests/docs, configuration, MSRV, fast documentation and
diff commands passed again. Project checks contain 363 runnable tests and 16
compile-fail examples, including seven independent-copy tests. Local full/repair
records are /tmp/pertylizer-10a-independent-copy/quality-results.json and
repair-results.json; the implementation, conformance tests and this work record
are durable evidence. Public existing-copy signatures and preparation auto-traits
remain intact. No shipping dependency, persisted/wire meaning or unsafe code changed.

Independent current-schema project duplication now creates a new namespace,
fresh owned IDs and one revision-zero application lifetime through the same
rewriters as merge. The full Phase 10A objective still requires retained catalogue
and Script binding/value/monitor coverage, exhaustive V1 ownership mapping,
saved-input compilation/admission, Sound native/derived/Voice qualification,
remaining central-service consumer qualification and the final accepted boundary.

## Canonical Script Voice qualification frame — 2026-10-22

The next scope qualifies actual Voice-scope canonical Control/Audio Script
identity, beyond the existing Global tests. Falsifiers are silent/unadmitted
playing probes, compact-node or storage-order dependence with identical sum
order, lost full-width seed components, voice-instance streams incorrectly
shared, or callback-partition dependence under the same admitted event geometry.
No saved Script compiler or native-node mapping is claimed by this qualification.

A fresh independent Claude consultation accepted the current seed implementation
but identified five frame holes, read and reported before test implementation.
The oracle must use absolute time since renderer preparation: every instance
runs even while silent. A free note-on, same-note retrigger or released-index
reuse does not reset Script state. Only preparation and a non-retrigger steal's
Reset restart its counter. Control defers an interior-quantum reset to the next
boundary; Audio resets at its exact frame. This records existing behavior and
makes no product-law change. Different instances need distinct-window evidence,
not an assumption that every individual reduced random draw must differ.

Keep each summed port at no more than two inputs, or retain its relative source
ID order, so bit comparisons do not confuse changed floating-point addition
order with identity. Fix producer declarations/order/ranges, exact event sequence,
stealing policy and retirement state, not merely the voice count. Compare freshly
opened independent streams when recompiling/rebinding; both structural voice
continuation and global Script state migration retain their existing refusals.

Use real admitted compiled events, envelope/velocity destinations and the common
scheduler/publication store. Pin at least two admitted voice indices. Independent
Python-generated seed/VM golden values must check each isolated voice and their
mixed sum, alongside nonzero/changing output and exact declarations. Whole,
single-frame and irregular callbacks cover the same timeline including priming.
Keep optional project seed/refusal and Script parameter reservation contracts
unchanged. If a new production reset/identity asymmetry appears, consult before
altering real-time code; otherwise add conformance without a new runtime law.

### Voice probe implementation and development evidence

Six new integration tests pass for canonical Control, mono Audio and stereo Audio
programs through two real voice instances. Each uses one compiled producer/range
of two, explicit held capacity/policy, exact events and freshly opened streams.
A velocity-silent held note isolates either index without changing the geometry.
Sixteen independent Python VM draws per index and their float32 sums are fixed
in the test; Control checks the eight audible quantum draws before release.
The namespace words, high node/state values and project seed match the existing
Global oracle. Amount is an active local parameter with its retained ID; an
unused removed parameter remains reserved across fresh compilation/rebinding.

Whole, single-frame and irregular callbacks agree after compact Script rebinding
and graph storage reorder, with one authored cable per port and exactly two
voice terms at the final output sum. Separate high bits in
both namespace halves, node/state ordinal and project seed change actual output.
Release/reuse preserves the continuously running stream through the silent gap;
a same-note retrigger steal preserves it too. A different-note zero-fade steal
restarts Audio at frame 257 and Control at boundary 320. The post-reset golden
sequence, not only its first value, is checked. Scheduler completion and zero
late-event counts accompany sample comparisons.

The initial test fixture correctly received LayoutMismatch when connecting a
stereo Script to the mono Amplifier. The repaired stereo fixture preserves both
channels, uses an explicitly bound per-voice envelope input inside the Script and
connects its stereo output directly to the stereo output node. It does not add
an implicit narrowing or change a native kernel. Development also caught the
reserved built-in name gate, missing test imports and a checked frame conversion;
the fixture now uses amplitude_env and explicit checked conversion. Production
code, persisted schemas, public APIs and both continuation refusals are unchanged.
Full repository/evidence verification and fresh independent review follow. This
is actual IR/VM voice qualification, not a saved Script binding schema/compiler,
all native/derived Sound identity, or whole Phase 10A completion.


### Voice independent review and evidence repair

The independent review accepted the production-behavior descriptions and
independent fixed-word/VM oracle, including isolated voice indices, stereo
per-instance envelope binding, release/reuse and reset cadence. It identified
that a two-audible-voice sum could hide swapped streams after rebinding/reorder,
and that an already-audible zero-attack retrigger could pass if dropped. Findings
were read and reported before repair. Rebinding/storage-order comparisons now
isolate each voice as well as comparing their sum. The retrigger starts from two
silently held indices and makes key 61/index one audible at frame 256; it must
match that index's already-running absolute-time stream after the declared carry.
A dropped event stays silent, wrong index uses a different oracle stream and an
incorrect reset replays an earlier window. The boundary avoids confusing the
stereo probe's quantum-held envelope binding with sample-timed audio reset.

The reader also requested parameter-reservation assertions; the current helper
explicitly compares complete parameter history and canonical identity before and
after compilation and requires the active amount control to have ParameterId::FIRST.
The final output sums two voice instances; the record no longer calls it a
single-input sum. No production code or runtime law changes. Focused reread and
affected verification follow.


### Canonical Script Voice final verification — 2026-10-22

The fresh independent uncommitted review and focused reread accepted the final
six tests and their bounded conclusions. Both isolated voices remain pinned under
reorder/rebinding, the silent-to-audible retrigger is observable, and compilation/
rebinding explicitly preserve the full parameter history. The stale single-input
code comment was corrected to describe one authored cable per port and a final
two-voice sum. No semantic production repair was needed.

All 27 complete repository/evidence/capability commands passed without compiler
warnings. After the evidence repairs, all eight affected formatting, workspace
Clippy/tests, all-target configurations, evidence/documentation and diff commands
passed again. The six new engine integration tests cover Control, mono Audio and
stereo Audio at 48 kHz with the declared two-index geometry. Existing Project
checks remain 363 runnable tests and 16 compile-fail examples. Local records are
/tmp/pertylizer-10a-canonical-voice/quality-results.json and repair-results.json;
test constants, assertions and this record are durable evidence. The independent
Python generator imports no repository code and reproduces the recorded seed,
per-voice draws and float32 sums.

This qualifies those canonical IR/VM voice seed, reset and deterministic replay
paths through fresh streams, not a saved Script binding/value schema/compiler,
arbitrary geometry/retirement changes, nonzero-fade variants, Script continuation,
all native/derived identities or Phase 10A exit. The remaining full objective and
its named consumer refusals stay open.

## Reference-free retained configurations frame — 2026-10-22

Status: implemented, independently reviewed and verified. On 2026-10-22 the
maintainer explicitly approved the concrete API break adding these sixteen
variants to the closed public NodeDefinition enum. This approval covers this
reviewed bundle; it does not authorize future enum additions. Existing four
variant meanings and existing serialized inputs remain unchanged. New kinds
have new external tags, and an older prototype reader must refuse them rather than reinterpret them. No shipping reader/manifest/protocol,
production dependency or unsafe code changes. This is not Phase 10A exit.

The scope is the sixteen remaining reference-free authored shapes: AudioInput,
Chorus, Compressor, Delay, Distortion, Envelope, Eq, Filter, Lfo, Limiter, Mixer,
Mseg, Noise, Reverb, StereoOutput and WavetableOscillator. Existing Oscillator,
Amplifier, Sampler and Control/Audio Script represent five musical capabilities
in four variants. This slice brings configuration shapes to twenty variants for
twenty-one of the twenty-two retained musical capabilities; ModMatrix, observation
replacements, complete Script binding/value data, Mod Grid and actual compiler/
runtime/V1 qualification remain separate required work. Shape counts do not mean
those musical capabilities have qualified native rendering.

Falsifiers are a retained persisted parameter missing or given the wrong unit,
an unknown/missing/nonfinite/out-of-domain value accepted or silently clamped,
runtime/prepared data in serialization, Mseg references changing under storage
reorder, a persistent ID copied as an ordinary scalar, or a false runtime/
conversion conclusion. New schema types and integration are one reviewed bundle;
do not commit provisional public types and then reshape them without approval.

### Design consultation and source corrections

A fresh independent Claude consultation identified five blocking frame gaps,
which were read and reported before dependent implementation. Mseg now includes
loop_enabled and time_scale, with a count separate from segment addresses. Any
0..15 sustain/loop address remains valid, including inactive addresses and inverted
loops; V1's guarded loop and sustain+1 release laws remain lowering obligations.
Delay Time is a write-both macro, not a third stored value. Chorus delay/feedback
and Mixer dither are unimplemented declared helpers, not persisted state; they
are excluded without removing a legacy API. StereoOutput dither is retained.
A complete field/domain table resolves source clamping and unit ambiguities.

The focused design reread accepted those repairs but found unchecked BeatDivision
was still undefined. A new AuthoredBeatDivision validates a finite strictly
positive value before entering native fields. A final focused read accepted this
law, the fixed Mixer tuple and the deliberate signed-gain domain choice with no
remaining blocker. The actual source constructors/setters and get_params were
read while drafting; enum membership alone was not treated as persisted behavior.

### Canonical value domains and execution subsets

Canonical quantities describe editable authoring, independently of the first
renderer's supported subset, as permitted by the accepted valid-but-unrenderable
project policy. No new consumer is enabled here. Unsupported values, including
nonfinite derived rates/durations, require explicit eventual compiler admission
refusal; they must never reach an unchecked kernel or become a silent clamp.

| Type | Canonical stored domain and unit |
|---|---|
| LinearGain | Existing finite nonnegative linear amplitude; positive zero |
| SignedAmplitude | Finite signed Gain; positive zero; Mixer input inversion allowed |
| UnitValue / BipolarAmount | Existing exact decimal [0,1] / [-1,1] laws |
| CurveShape | Distinct typed curve over the exact bipolar law |
| AuthoredSeconds / AuthoredMilliseconds | Finite nonnegative durations, explicit units, positive zero |
| Frequency / ModulationRate | Existing finite positive / nonnegative Hz |
| TimeMultiplier | Finite strictly positive scalar |
| AuthoredDecibels | Finite signed dB, positive zero |
| CompressionRatio | Finite ratio >=1, with exact decimal lower bound before narrowing |
| QualityFactor | Finite strictly positive dimensionless Q; not a normalized value |
| ContinuousBitDepth | Finite fractional [1,16] bits; exact decimal bounds before narrowing |
| ChorusVoiceCount | Strictly positive u32; no saturating core constructor |
| Octaves | Existing integer whole-octave unit, full i32 domain; never semitones |
| PhaseCycle | Finite [0,1), positive zero; external values never wrap |
| AuthoredBeatDivision | Finite strictly positive quarter-note beats per interval |
| MsegSegmentSlot / MsegActiveCount | Fixed 0..15 parameter address / separate 1..16 count |

Every physical scalar rejects nonfinite values and nonzero input that underflows
to zero. Representable positive subnormals remain valid positive authoring data;
any unqualified derived timing remains an admission refusal. Signed Mixer inputs
preserve what the source setter/processing permits but deliberately broaden its
advertised nonnegative descriptor range. This is an explicit native domain choice,
not a claim about every V1 facade. Phase 1.0 refuses rather than wrapping; a
nonrepresentable interior decimal that narrows to 1.0 refuses too.

Initial V1 execution subsets include delay .001..2 seconds and feedback <=.95,
Chorus one to four voices, compressor ratio 1..20 and its time clamps, Envelope/
Mseg time scale .01..10, LFO rate >=.01, Wavetable octave -2..2, and descriptor
sync divisions .125..4 versus the core helper's .125..16. These are not silently
imposed as canonical physical bounds. Eq Q is a true Q in the new shape: V1's
NormalizedValue path and setter/descriptor discrepancy remain explicit 10D/native
fidelity work. No conversion is claimed to reproduce data a V1 path did not save.

### Complete field map for this draft

Every field below is required and every record denies unknown fields. Closed
musical choice enums retain their declared vocabulary. No caches, runtime buffers,
compiled programs, device handles or live observation state enter these shapes.

| Definition | Authored fields and types |
|---|---|
| AudioInput | level: LinearGain |
| Chorus | rate: ModulationRate; depth/mix: UnitValue; voices: ChorusVoiceCount |
| Compressor | threshold/makeup: AuthoredDecibels; ratio: CompressionRatio; attack/release: AuthoredMilliseconds; mix: UnitValue; sidechain_enabled: bool; sidechain_filter: Frequency |
| Delay | mode: DelayMode; time_left/time_right: AuthoredSeconds; feedback/mix/high_cut_position: UnitValue; tempo_sync: bool; sync_division: AuthoredBeatDivision |
| Distortion | mode: DistortionMode; drive/tone/mix: UnitValue; bit_depth: ContinuousBitDepth |
| Envelope | attack/decay/release: AuthoredSeconds; sustain/velocity_sensitivity: UnitValue; time_scale: TimeMultiplier; attack_curve/decay_curve/release_curve: CurveShape |
| Eq | low/mid/high_frequency: Frequency; low/mid/high_gain: AuthoredDecibels; mid_q: QualityFactor; mix: UnitValue |
| Filter | mode: FilterMode; cutoff: Frequency; resonance/key_tracking/morph: UnitValue; drive: LinearGain; envelope_amount/cutoff_mod: BipolarAmount; model: FilterModel |
| Lfo | waveform: LfoWaveform; rate: ModulationRate; depth: UnitValue; phase: PhaseCycle; tempo_sync/retrigger: bool; sync_division: AuthoredBeatDivision |
| Limiter | ceiling: AuthoredDecibels; look_ahead/release: AuthoredMilliseconds; mix: UnitValue |
| Mixer | input_levels: eight SignedAmplitude values; master: LinearGain; mute/limiter_enabled: bool |
| Mseg | active_count: MsegActiveCount; sustain_segment/loop_start/loop_end: MsegSegmentSlot; loop_enabled: bool; time_scale: TimeMultiplier; sixteen segments with slot/time/level/curve |
| Noise | noise_type: NoiseType; level: LinearGain |
| Reverb | room_size/damping/width/mix/decay/diffusion: UnitValue; pre_delay: AuthoredSeconds; low_cut: Frequency |
| StereoOutput | level: LinearGain; pan: Pan; mute/limiter_enabled/dither: bool |
| WavetableOscillator | table: WavetableSelect; position: UnitValue; detune: AuthoredCents; octave: Octaves; level: LinearGain; glide_time: GlideTime |

Delay high_cut_position preserves the tone key's positive direction: 0 means
200 Hz and 1 means 20000 Hz. Time belongs to a future write-both macro target,
not stored independent state. Compressor sidechain_enabled is intent alongside
the existing instrument-level source; it does not qualify full sidechain execution.
Reference-free effect main ports are declared as in/out for the eventual graph
consumer. Stored configuration can appear in all four captured DSP graph roles;
actual port/capability/role execution still needs qualified compiler admission.
This adds no new endpoint-declaration check to existing storage validation.

Mixer input_levels[N-1] is the fixed domain tuple for input_N / inN, N=1..8,
not a presentation-order identity. Mseg stores sixteen explicit semantic slots,
sorts by slot and rejects repeats; exact length and unique 0..15 values prove
coverage. Segment values are typed seconds/UnitValue/CurveShape. The static
seg{i}_time, seg{i}_level and seg{i}_curve keys are constructed from the checked
slot and typed parameter role, independent of storage order. No slot is allocated,
registered in the global census, remapped or cast into a persistent entity ID.
A future insert-middle operation must rewrite/refuse affected addresses rather
than silently reinterpret them. V1 inactive-slot initialization is a 10D loader
obligation; no loss/recovery claim is made here.

### Implementation and development evidence

The new native module has strict DTOs and checked quantities. A private whitelist
of PlainNativeValue types constrains generated scalar copying: adding a persistent
ID/reference field cannot silently inherit Clone-based copy semantics. Mseg's
private invariant-bearing data canonicalizes all slot records and exposes immutable
accessors. Graph walking, shared copy rewriting and both revision-owner matches
handle every new variant; no second duplication algorithm or runtime mirror is added.
The existing canonical float parser was mechanically factored for reuse; its
finite/underflow behavior is unchanged. Exact coefficient/exponent comparison
precedes narrowing for fractional bit depth and compression ratio.

Seven standalone schema tests cover all sixteen shapes: deterministic round trip,
every missing/unknown field, choice rejection, wide canonical values, strict
numeric/phase/count bounds, exact decimals adjacent to 1 and 16, and Mseg ordering/
inactive/inverted/duplicate/coverage cases and parameter keys. Three root tests
pass: every new configuration through all four captured graph roles in independent
copy, exact byte-preserving aggregate import with fresh node IDs/owners, and all
sixteen replacements preserving retained Script floors on restoration. Native
slots do not consume global IDs; equal re-preparation remains a no-op.

Development caught a ratio just below 1 rounding up through the generic scalar
macro; the ratio now checks the exact decimal lower bound before narrowing, and
the original refusal test passes. A fixture initially named ChannelStrip's order
field incorrectly; it now uses insert_order and separated mutable field borrows.
Targeted all-target Clippy passes without warnings. The full repository/evidence
gate and independent review are recorded below. Passing tests alone did not
authorize the enum break; the explicit approval recorded above satisfied that separate delivery condition.


### Reference-free configuration review and final checks

The independent uncommitted review found no blocking code defect and verified
the exact decimal, scalar, Mseg, typed copy and revision behavior. It required
status wording to reflect actual approval/gate outcomes before commit and noted
a missing Mixer tuple rejection test. The test now refuses seven/nine entries;
it also refuses unimplemented legacy fields and Delay macro/alias names using
valid value types, removing a canonical field when necessary so duplicate-field
rejection cannot hide an erroneously accepted alias. Author self-audit and
appropriate affected checks cover this test-only repair; no production repair
was requested by the reader.

The first configuration gate selected stale generated metadata that omitted the
native module, despite the current lib.rs declaring it. Verbose rustc output
identified libsynth_project_v2-40ed602b668fb155.rmeta; its content and dependency
list lacked the new types. Only that generated file was removed. Rebuilding the
same no-default all-target command passed, and the selected rebuilt metadata now
contains ContinuousBitDepth. No source/build setting was changed to mask the
failure. The complete 27-command repository/evidence/capability gate then passed
without compiler warnings. Command records and the initial failure are preserved
in /tmp/pertylizer-10a-retained-configs/. After the final Mixer/alias repair,
formatting, all-target Project Clippy and all 373 runnable Project tests plus
sixteen compile-fail documentation tests passed without warnings. The fast
documentation gate and its 49 tests also passed. The maintainer then approved
the sixteen-variant API break before commit. No codec, shipping dependency or
consumer is enabled by this approval; newly named tags are rejected by older
closed prototype readers, and no existing serialized version changes meaning.


## Equal Script seeds retain separate logical programs — 2026-10-22

Falsifier: distinct full canonical Script identities that produce the same
64-bit seed are merged, share VM/control/output storage, or a parameter write
reaches the other program. A random seed is not an identity key. This component
changes tests only; it changes no seed, Core API, persisted meaning or renderer.

The actual-render test equal_random_seeds_do_not_merge_distinct_logical_programs
uses independently chosen full node/state tuples that collide in the fixed-word
seed fold. Each single-program render must match the other, with the existing
first-draw bit golden excluding silence. The joined plan uses identical source,
defaults and retained local parameter histories for both programs, requires two
prepared programs with both full identities, and resolves two distinct parameter
slots for their equal local parameter IDs. One audio path has gain 0.5 and the
other unity. An explicit scheduled write changes only the second program's local
offset; bit-exact asymmetric sums distinguish wrong-target writes, shared values,
shared output, code/seed deduplication and shared random-register advancement.
Empty-event and targeted-event runs cover both Control and mono Audio programs,
whole and irregular host blocks. Mix duplicates the mono results to both output
channels; the expected samples account for the stream's one-quantum carry.

The first independent review confirmed the collision/arithmetic but identified
that different source texts left identical-code deduplication untested. The
repaired test uses identical source and asymmetric per-node control. A focused
independent reread accepted that repair without consequential defects. The
unchecked seed literal in a comment was removed; the test instead pins the
independently generated VM draw and observes the colliding rendered streams.

The core Rust gate, deterministic evidence/documentation checks and capability
checks passed (19 commands, no compiler warnings). After the test-only repair,
formatting, workspace all-target Clippy, workspace tests, mixed-transfer all-target
Clippy and diff checks passed again without warnings. All seven tests in the
logical_script_identity integration target pass. Command output and review
records are under /tmp/pertylizer-10a-script-seed-collision/. This qualifies this
collision case for fresh global programs, not saved providers, voice migration,
state continuation or universal collision-free randomness. The complete Phase
10A objective, missing binding model and existing named consumer refusals remain
open.


## ModMatrix owned-child and fixed-role frame — 2026-10-22

Status: implemented, independently reviewed and verified; no production consumer
or Phase 10A acceptance. On 2026-10-22 the maintainer explicitly approved adding
the boxed public NodeDefinition::ModMatrix variant. This specific approval is
separate from Native16 and covers no future Project API break. Existing twenty
variants retain their meanings and serialized inputs. The new mod_matrix tag is
rejected by older closed prototype readers. No existing serialized version or
field changes meaning, and no manifest, shipping edge or unsafe code changes.

Falsifiers: a position becomes global entity identity; graph references retain
source identities on copy or resolve by old names; a hidden/disabled child or
reference escapes validation/remapping; child IDs enter ordinary DSP endpoints
or automation; parameter-history restoration uses a parent or position key;
or the proposal silently activates a compiler with incomplete Script bindings.
Any such failure blocks this component. Optional implementation detail does not.

### Identity and ownership decision

Each optional route Script is a genuine globally allocated NodeId with its own
ScriptStateId. Ownership is GraphId -> ModMatrix NodeId -> child Script NodeId ->
ScriptStateId. No new entity kind, inline seed tag or compact identity scheme is
introduced. MappingId remains the controller-binding kind. The document's
existing global census and owned-closure allocator cover the children. A matrix
with sixteen Scripts has a 33-entity closure: itself, sixteen child nodes and
sixteen states; referenced peer nodes do not join that owned closure.

Sound Core keeps its one-program-per-logical-node rule and all current seed,
getter and admission behavior. A future provider must supply the child's full
namespace and ordinal plus its own state, never the parent or position. The
previous parent-plus-inline-selector Core proposal was withdrawn. It would have
required a new program-owner domain, changed metadata size/admission and changed
the normative one-program-per-node rule, while genuine child nodes already fit
that rule. Full identities stay distinct even when their 64-bit seeds collide;
the preceding actual-render component qualifies that distinction.

The sixteen fixed positions are predefined parent parameter roles, with checked
0..15 position values and slot_1 through slot_16 parameter keys. They are not
allocated entities or presentation-order identities. Every position is required,
canonical ordering is by position, and duplicates, gaps or invalid positions
refuse. Static amount/enabled automation remains on its original parameter role
if future commands exchange contents. Any future direct child-parameter address
follows the child's NodeId instead. No content-exchange command is implemented.
Undo/redo restores original child/state IDs and retained floors; only new
program authoring allocates new IDs. The boxed variant avoids making every
ordinary GraphNode hold the sixteen-slot payload inline.

### Actual routing facts and validation

Source inspection corrected an erroneous grid-eligibility assumption. Grid size
is presentation only: ModMatrix::mod_routings returns all sixteen positions and
Voice::resolve_routings_into_cache iterates them without consulting grid size.
An enabled routing requires a destination. With a Script, its output replaces
source-times-amount and may run without an ordinary source; without a Script,
the ordinary source must exist. Hidden by grid is not execution-inactive. The
source parameter comments and discovery descriptions describe that actual
behavior; no V1 processing or stored meaning changes.

All present node references are checked even when disabled, missing the opposite
endpoint, hidden or unused by the Script path. Each must have both the exact
containing graph as owner and ordinary DSP-node role. Source forms distinguish
six existing macros, a node/port signal and a node/parameter with explicit Base,
Automated or PreviousResolved layer. Destination is a typed node/parameter pair.
No instance number or spelling chooses a canonical entity. Child Scripts cannot
be cable/output endpoints, insert-chain members or generic DSP automation targets.
Port/key existence, execution scope, graph-role support, dependency cycles and
resource cost still require the future qualified compiler. Storage acceptance
alone does not qualify those consumers or V1 conversion.

### Script interface boundary

ControlScriptNode validates the Control domain and retains description, source,
state and local reservation history. Control/Audio ScriptDefinition still lacks
the complete binding/current-value interface; this draft does not claim to fill
that separate 10A obligation. External module-like tokens in source text are
lexical binding selectors, never graph identity. A qualified Control/Audio
provider must capture explicit typed targets, validate them and remap all such
references on copy; text may remain unchanged only alongside remapped bindings.
No native provider calls V1 into_bound or guesses a same-spelled module.

Until that interface is implemented and qualified, saved Control/Audio programs
requiring external graph inputs are not admitted for playback. Core's current
explicit-binding compiler already returns a spanned error for an unbound source.
Authorized typed incoming edges may prepare ControlIn/AudioIn runtime bindings
without a duplicate persisted authority. Unconnected-port and fan-in policies
remain part of that domain's compiler qualification; no zero fallback is silently
introduced. This boundary applies to Control/Audio ScriptDefinition and the new
children, not Note Grid's already separate typed-edge/portable-input semantics.
A future V1 converter must resolve qualified old-owner/kind/local-ID inputs once
and write typed bindings, or refuse ambiguity; conversion is not implemented here.

### Copy, restoration and development checks

The reference-bearing configuration has an exhaustive rewrite branch, separate
from the scalar native whitelist. Ordinary references use the shared operation's
typed required-binding resolution; every child NodeId and ScriptStateId uses its
owned mapping. Scalars, fixed roles, source text and captured local reservations
are preserved. No second duplication algorithm or origin map is added. Private
exhaustive Script visitors include children at every graph role, including
hidden/disabled slots, so both floor scans retain histories by the real NodeId.

Five standalone tests pass for deterministic ordering/round trips, all required
and unknown nested fields, position coverage, numeric bounds, explicit source/
macro/layer variants, child domain/ID encoding and parameter keys. Five root
tests pass for ownership/33-entity closures, prohibited DSP-role escape, hidden
reference validation and duplicate identities, cross-document aggregate rewriting,
independent duplication and history restoration after parent removal plus content
exchange. Siblings have deliberately different reservation histories to expose
position-based restoration. Conflicting history refuses without publication;
identical re-preparation remains a no-op. The first aggregate fixture incorrectly
looked at a pre-existing destination instrument; it now finds the graph using the
plan's remapped GraphId. Targeted all-target Clippy passes without warnings.

Fresh read-only Claude consultations accepted the identity/ownership proposal
with focused repairs for controller MappingId reuse, positional semantics,
reference-bearing copy, actual grid/script behavior and lexical Script bindings.
A final scope reread accepted preserving Note Grid's separate input law. No
reviewer authored these frames or delegated the reviews. Final uncommitted review,
repository checks and the specific approval are recorded below.


The final uncommitted review found no ownership, copy, history or role defect.
It required repairing remaining false legacy source/grid help text and adding
missing nested-field rejection cases before claiming exhaustive closure tests.
The corrected descriptions now distinguish scalar source absence from Script
routing and visible grid positions from the sixteen retained routings. Added
cases remove/add fields in the child definition, reservation-history object and
parameter-source address; the unknown grid choice also refuses. Hidden invalid
signal and parameter sources are additionally tested with no destination, so
missing the opposite endpoint cannot hide their reference checks. No processing
or schema law changed in these repairs; final affected verification and a focused
semantic reread preceded the API-approval question.


The focused reread accepted the description and closure repairs, and caught
stale generated discovery schemas. The schema drift integration test then
refused them as expected. Running the repository gen_schemas binary regenerated
schemas/descriptors.json, schemas/project.schema.json and schemas/patch.schema.json.
An author JSON-tree comparison permits only changed description leaves: exactly
seven descriptions differ, with every key, array length, value, validation rule
and choice otherwise identical. No wire or persisted meaning changes. The final
repository gate is rerun over these artifacts; command and audit records are in
/tmp/pertylizer-10a-mod-matrix/. The targeted Clippy run above is development
feedback; the complete gate covers the cross-package description changes.


All 22 Rust/configuration commands then passed without compiler warnings. The
documentation/evidence gate correctly rejected the two changed ModuleState
review fingerprints, because its complete-declaration digest includes discovery
text. Only project:ModuleState and patch:ModuleState hashes are refreshed after
the description-only audit; their linked identity rows and reasons are unchanged.
The dated EVD-0023 refresh records this limited re-review without changing its
checker, classifications or original historical source claim. The final evidence
and inventory controls rerun over this manifest before commit.


### ModMatrix final verification and specific approval

The complete 27-command repository/evidence/capability matrix passes on the final
Rust/schema contents without compiler warnings: all 22 Rust/configuration/MSRV
commands and all five evidence/documentation/capability/diff commands. The final
standalone Project run passes 383 runnable tests and sixteen compile-fail tests;
the schema drift/example tests pass all three cases. Final hashes retain the
thirteen Rust/schema artifacts used for this verification. Initial schema drift
and fingerprint failures are recorded separately rather than hidden as passes.
The evidence checker still enforces the complete reviewed declarations.

Independent final review and focused rereads accept ownership, copy, floor
restoration, corrected descriptions, seven description-only generated changes
and the two bounded review-fingerprint updates. The last semantic review found
no blocking defect; minor wording was clarified without changing the contract
or checks. Reader exit statuses were checked. Approval of the one new boxed
NodeDefinition::ModMatrix variant was given explicitly by the maintainer on
2026-10-22 after the final review and checks. This completed the separate delivery
condition; the Native16 approval alone did not cover it.
No whole Phase 10A, binding-interface, saved renderer or converter exit is claimed.


## Stored Script knob values in fresh Core preparation — 2026-10-22

Frame before implementation: Project's retained Script value model needs a Core
input distinct from source defaults and local identity reservations. Add checked
sparse initial-value overrides to a compiled ScriptProgram, replacing any prior
override table; absence selects the declaration default and an empty table resets
all overrides. Refuse duplicate, inactive/retired/unknown or out-of-range values,
with no clamp. Keep source discovery metadata, identity/history, code and seed
unchanged. One selected checked value must initialize both the central parameter
base and the VM local sources off-thread. No real-time function or migration law
changes, no saved Project consumer or complete binding/value schema is enabled.

Falsifiers: a refused table publishes partial changes, identity/defaults change,
the two initializations disagree, layer reads see the wrong base, host partitions
or voices alter results, default random goldens change, or added runtime storage
is unaccounted. The private override map increases off-thread IR metadata; no
peak-memory or zero-allocation claim is made. Actual prepared resource reports,
Control/Audio rendering, metadata/refusal cases, layer reads and voice behavior
must be checked. The Core Rust/evidence gate and independent uncommitted review
are delivery conditions; implementation and outcomes are recorded below.


### Initial-value implementation and development checks

The additive with_initial_values builder stages a new private sparse map, validates
all rows before replacing it and returns a nonexhaustive typed error on duplicate,
inactive or out-of-range IDs. initial_value exposes the selected checked value
and range for an active parameter. Both compiled ControlSpec defaults and prepared
VM local sources call the same selector; ScriptParameter.default and its source
declaration remain unchanged. No existing public field/signature, serialized
contract, feature/dependency, unsafe code or real-time function changes.

Five new integration tests pass: default/identity preservation and refusal cases;
sparse replacement through actual Control and mono/stereo Audio output under
whole, irregular and one-frame callbacks; equal prepared resource reports for
otherwise identical programs; retained IDs selecting the correct asymmetric
values after declaration reorder; and Base/Automated/PreviousResolved readers
starting from the selected base. The source-default metadata stays discoverable.
A unit test checks both the central target and the prepared local-source value,
so a renderer overwrite cannot mask an incorrect bootstrap value.

The actual-voice target passes all seven cases, including a new initial-value
case for each domain with each voice isolated and with both mixed. A power-of-two
amount change scales the existing actual random streams exactly, including when
node declarations are reversed and callbacks partitioned differently. The six
previous voice/seed/reset cases still pass. Targeted all-target Clippy passes
without warnings. Prepared resource-report equality is observed for these shapes;
it is not a peak/off-thread memory claim. The source IR's private map can allocate,
while PreparedScript, renderer-held structures and source counts are unchanged.

All nineteen Core Rust/evidence/capability gate commands pass on the final Rust
contents without compiler warnings. The independent uncommitted Claude review
found no blocking defect and required no repair; its actual exit status was zero.
Command results, review output and verified source hashes are retained in
/tmp/pertylizer-10a-script-initial-values/. This component supplies checked fresh
preparation only. Complete saved
Script binding/current-value data, Project provider and native/derived mappings,
conversion fidelity, migration and the whole Phase 10A acceptance remain open.


## Retained Script parameter state foundation — 2026-10-22

Frame before implementation: pair complete local name/ID reservation history with
sparse authored knob values in a checked standalone ScriptParameterState. Values
select stable local IDs, independent of declaration order. Require finite binary32
values and reject duplicate or unreserved IDs; canonicalize rows by ID. Preserve
signed zero, negative values, extrema and representable subnormals. Source-specific
range/active-slot checks belong to fresh Core preparation, so broken source remains
editable. Missing value rows select source defaults; explicit rows preserve authored
values. This does not assert V1 edit equivalence: a converter must materialize V1's
stored values explicitly.

Pure reservation and sparse replacement operations preserve existing content on
failure. Retaining a historical state's allocation floor must keep its historical
values, never import the later floor's values. Removed source declarations can
retain both their IDs and authored values. The conformance adapter selects only
active Core IDs before applying checked initial values; retained rows do not become
active merely because they remain stored.

Falsifiers are acceptance of unknown/missing fields, duplicate/unreserved values,
noncanonical output order, lost or aliased retained values, future values imported
by undo, silent numeric underflow/clamping, or incorrect actual Control/Audio output
after reload and declaration reorder. This additive standalone model does not yet
change ScriptDefinition, its copy/publishing contracts or existing persisted input.
Binding/value schema integration still requires its specific break approval. Core
gates and an independent uncommitted review precede delivery; no production saved
reader, complete provider, resource/lifetime qualification or Phase 10A exit is
claimed.


### Parameter-state implementation and development checks

The new script_parameters module has a checked finite ScriptKnobValue, strict
ScriptStoredValue rows and ScriptParameterState coupling a complete history with
sparse values. Its constructor and deserializer both reject duplicate and
unreserved IDs and sort rows by local ID. Scalar equality compares binary32 bits,
including signed zero. Pure with_values replaces the table, reserve extends only
history, and retain_floor preserves this content's values while retaining the
longer compatible history. New errors are nonexhaustive; existing types, inputs,
features and dependencies are unchanged.

Four standalone cases and one Core conformance case pass. They cover canonical
byte output and scalar-bit round trips; missing/unknown nested fields and duplicate JSON fields; numeric,
duplicate and unreserved-value refusals; atomic replacement/conflicting-floor
refusal; and reservation/restore without importing future values. The test-only
Core adapter preserves the saved history and canonical identity, selects authored
values by active stable ID, and exercises actual Control/mono/stereo audio after
reload, reordered declarations and source absence/later presence across fresh
preparations. All use whole, irregular and one-frame callbacks. Sparse absence
uses the declaration default. A retained
value outside a changed source range remains valid authoring content but refuses
Core preparation without clamping. No production adapter is added.

The Core/evidence gate and independent review are still pending at this point.


Independent review found no blocking defect. The first workspace run correctly
rejected the new standalone test target's use of Sound Core: crate_boundary pins
that oracle to tests/document.rs. The actual rendering case and its unchanged
adapter were moved into that existing authorized conformance target; the four
standalone model cases remain separate. No guard, allowlist, dependency or
configuration changed. Affected checks and the remaining Core gate run on this
final placement. The review's optional wording note is addressed by stating the
source absence/later-presence coverage as fresh preparations, not an implemented
source editor or production saved provider.


### Parameter-state final verification

All nineteen distinct Core Rust/evidence/capability gate commands pass without
compiler warnings. The unchanged production source's initial build and feature
Clippy results remain applicable; formatting, workspace Clippy and the complete
workspace test command reran after relocating the conformance case, followed by
all remaining Core commands and the five evidence/documentation/capability/diff
checks. The original placement failure is retained separately. Both independent
review and the focused placement reread found no blocking defect; actual reader
exit statuses were zero. Final source hashes, command outcomes and review records
are in /tmp/pertylizer-10a-script-parameter-state/. No existing serialized contract
changes, and full binding/value integration and whole Phase 10A remain open.


## Draft versioned Script value integration — 2026-10-22

Frame before implementation: integrate the checked ScriptParameterState in root
Control/Audio Script definitions and ModMatrix Control Script children. Replace
the old unversioned parameters object with required version 1 and parameter_state
containing history and values. Reject unversioned input, unsupported versions and
missing/unknown fields. The constructor's fourth argument becomes the checked
state; source/restore and corresponding authoring/revision error payloads use its
typed error. Existing parameters remains the history accessor, while parameter_state
exposes full authored content and with_values stages a checked replacement table.

Copy classifies every field and preserves local IDs/values while remapping only
global node/state identities. Owner floors remain histories, never current-value
stores: undo must restore historical values even after deletion or child exchange.
Falsifiers are acceptance of old/malformed input, lost or aliased values across
copy/reload, future values imported by floor restoration, identity/seed changes
from a value edit, or structural rejection/clamping of an editing-valid value that
only the source-specific Core range disallows. Complete root/child persistence,
copy and lifecycle tests plus actual Core conformance are required. Production
providers and full Script bindings remain unqualified.

This is a concrete draft for a new specific approval, not covered by the Native16
or ModMatrix variant approvals. Independent review and the Core/evidence gate
precede the question; no commit of this break before the maintainer's answer.


### Versioned value integration implementation and development checks

The draft ScriptDefinition now requires numeric version 1 and the checked
parameter_state. The former unversioned shape refuses; unsupported, fractional,
string and missing versions refuse. No default or migration is added. The fourth
constructor argument, stage_source error and ScriptAuthoringError::Data and
RevisionError::Script payloads change as framed. parameters still exposes history
for allocation-floor consumers. Copy's exhaustive field classification preserves
version/domain/source/parameter_state content and replaces only its global state
selector.
The new with_values stages checked content without mutating a snapshot or seed.

The standalone Project run passes 392 runnable tests and sixteen compile-fail
cases; targeted all-target Clippy passes without warnings. Four added tests cover
closed versioned/nested data, full Project reload into actual Core rendering for
Control/mono/stereo, root historical-value restoration after later edits/deletion,
and child historical values following real IDs after parent deletion and child
exchange. Nonempty asymmetric/retired/signed-zero values now participate in the
existing aggregate import, independent-copy and whole-field equivalence fixtures;
child copy comparisons include the entire parameter state. Empty historical
child content restores empty values while retaining its old ID floor. The first
copy-equivalence test correctly caught its own old path classifier treating local
IDs under the renamed field as global identities; that oracle is updated to the
new parameter_state path, preserving exact value/history comparison.

The test-only saved Script adapter now reads values from validated Project data
and selects only active IDs before checked Core preparation. Actual output is
0.84375 for asymmetric reordered knobs under whole, irregular and one-frame
callbacks. Out-of-range stored values remain editable authoring data but refuse
this preparation. This is still a local/constant-only conformance adapter, not a
production graph provider or general Script binding compiler. The draft remains
uncommitted pending final Core/evidence checks, independent review and explicit
approval of this specific persisted/Rust API break, including ModMatrix children.


### Specific approval scope for versioned Script values

- Persisted break: every ScriptDefinition, including each ModMatrix Control Script
  child, requires version 1 and parameter_state.history/values. The former
  unversioned parameters shape is rejected. No migration or backward reader.
- Rust break: ScriptDefinition::new takes ScriptParameterState as argument four;
  stage_source returns ScriptParameterStateError. ScriptAuthoringError::Data and
  RevisionError::Script now carry that error rather than ScriptDataError. All
  repository consumers are updated in the same draft.
- Retained content: source/domain/state identities keep their meanings; local IDs
  remain allocation history. Sparse stored values follow those IDs, including
  retired rows. An absent value selects the source declaration default. A
  source-range mismatch refuses Core preparation while preserving editable data.
- Scope: root and child persistence, copying and historical value restoration.
  No binding schema, production saved provider, converter activation or whole
  Phase 10A acceptance. This specific approval is pending.


### Versioned value review repairs

Independent review found the production behavior correct but gaps in root copy/import
checks and whole-field numeric equality: common-copy checks compared only history,
aggregate import omitted root states, and JSON number equality could hide
a signed-zero change in whole-document copy. Root graph-copy checks now compare
checked parameter_state values directly. Aggregate import checks each root Script's
state with a positive coverage guard as well as every child. Whole-field numeric
comparison retains exact JSON number equality and additionally compares floating
bits, so -0.0 cannot equal 0.0. Stale standalone/before-integration comments are
corrected. No admission, persistence, copy or restoration behavior changes.
Affected checks and a focused evidence reread precede the approval question.

An additional configuration check exposed a stale generated Core .rmeta: its exact
file lacked both the committed initial-value builder and error, while current
source already declared both. The verbose rustc invocation
identified the consumed artifact. Only that generated file was copied aside and
removed for rebuild. The initial failure summary, a separate verbose rerun consistent with
that failure, and the stale artifact/digest are preserved in
/tmp/pertylizer-10a-script-values-integration/. The first plain log was overwritten
by the successful retry, so it is not claimed as preserved. No source guard,
feature, dependency or cache-wide cleanup suppresses the failure. Configuration
checks rerun against rebuilt metadata before claiming success.


### Next binding-interface consultation, still unimplemented

A separate independent design consultation and focused reread accept the repaired
provisional frame for the next Control/Audio Script binding slice. This is not
binding implementation, persisted approval or Phase 10A acceptance. The initial
reader found a name-based dynamic-knob escape and loss of the authored audio-layout
expectation. The author repaired both and the source/scope corrections before the
focused reader found no remaining blocking contradiction. Both reader exits were
zero. Frames and reads are retained in /tmp/pertylizer-10a-script-bindings/.

The proposed next implementation must carry these constraints:

- Module selectors are lexical keys, never canonical graph identity. Typed target
  references are separate; only actual compiled Module inputs select active rows.
  Default instance syntax canonicalizes; stored member spelling includes parser
  keyword members. Existing oversized-instance parsing is not silently changed.
- Static native parameter keys refuse root/child Scripts. Script knobs require
  the target Script's retained local ID. Child ownership reaches its containing
  graph through its real ModMatrix parent; a child's direct parent is not its
  graph, so checking that child target needs both ownership levels.
- Authored AudioSignal rows retain expected mono/stereo layout and channel. Core
  checks that declaration against the compiled target. No automatic reinterpretation
  when a target Script changes layout; unsupported preparation remains editable.
- Every retained row validates its concrete target even when unused. Whole-graph
  copy remaps all same-graph targets as owned; external rebinding is refused here.
  Root and child copy paths must enumerate every new reference, not clone it.
- The proposed authored Physical and NormalizedDescriptor representations remain
  explicit at each named Core parameter layer; Core does not yet provide the
  normalized transform. Normalization needs validated plan metadata or refusal.
  No blanket V1 conversion rule: its port-first resolution, raw Kinetic exceptions,
  previous-host-block port/structural-input reads and feedback differ from Core's
  current-quantum signal and per-sample audio laws. Each legacy source category
  still needs qualified value/layer/timing mapping or a named conversion refusal.
- Intrinsic/local input meanings and typed incoming edges supply their respective
  providers; unsupported context/scope/input providers never become implicit zero.
  Note Grid's separate established portable-edge/unconnected-zero law is unchanged.
- Delete/restore refuses invalid dependent references unless the explicit candidate
  operation also removes/rebinds their rows. Never silently clear hidden bindings
  or merge current bindings/values into historical content through an ID floor.
- The remaining reviewed frame constraints also bind: unique rows sorted by full
  lexical selector; missing active selectors refuse with source provenance;
  Signal/AudioSignal cannot target children or Note Grid nodes; Constant targets
  require checked finite values; source edits preserve identity, seed and retained
  values; encoding is closed with required fields and no implicit defaults.
- Any eventual binding schema break includes ModMatrix child definitions. If the
  values-only version 1 lands first, bindings need a new explicitly approved
  version and old-version rejection; version 1 cannot be silently redefined.

The current ModMatrix source/destination schema remains a data-only model. Its
own static-key-on-root-Script escape must likewise refuse or gain typed local-ID
addressing before compiler qualification. Full source/provider/converter fidelity
still blocks complete Phase 10A qualification and the relevant first consumer.


### Versioned value draft final checks

All 27 distinct repository/evidence/capability commands pass without compiler
warnings, including the eight configuration/mixed/MSRV commands. After the
review repairs, formatting, workspace Clippy, complete workspace tests and
workspace documentation reran, followed by the evidence/documentation/capability
gates. No repair changes features, dependencies, build behavior, a cross-configuration
contract or production behavior. The additional configuration failure is retained
as the initial result summary plus its diagnostic rerun; rebuilt metadata contains
the committed Core builder and error. No failure is counted as a pass.

The focused code/evidence reread accepts the root copy/import/numeric comparisons
and comment repairs. Its remaining factual log-preservation correction is now
made, and all required post-repair checks have recorded successful results. A
bounded semantic read of this corrected record and the separate next-binding
consultation summary still precedes the approval question. Final command outcomes
and seven verified Rust source hashes are retained in
/tmp/pertylizer-10a-script-values-integration/. The draft remains uncommitted and
its specific approval remains pending; no complete Phase 10A exit is claimed.


The final record-only semantic review accepts the corrected log account, gate
composition and provisional binding-summary scope. Its remaining delivery
condition is rerunning the five documentation/evidence/capability/diff commands
after the final record edit and refreshing the result manifest; the reader
explicitly requires no reread for that mechanical completion. Actual zero reader
completion statuses are recorded in observed-review-exits.json in the component's
temporary verification directory. This final rerun changes no Rust source.
Specific maintainer approval remains pending and the draft is not committed.

### Resumed verification — 2026-10-23

The previous temporary verification directories were absent on resumption. The
first resumed suite combined successful commands before and after a package-cache
cleanup; that split suite is superseded for acceptance. It established successful
process exits but did not establish that every reused artifact represented the
then-current draft. The durable result manifest is
[Script value quality results](reviews/phase-10a-script-values-quality-results.json).

The all-features failure and verbose reproduction identify consumed metadata at
libsynth_project_v2-40ed602b668fb155.rmeta. Its constructor location and missing
accessor match the committed source rather than the worktree draft. Its recent
write time does not establish who wrote it. The historical writer and root cause
remain unidentified; this record does not claim that ordinary stale-file reuse
explains the incident. The metadata, original failure log and diagnostic rerun
were preserved before cargo clean removed only synth_project_v2 generated
artifacts. The unchanged all-features command then passed. Command 17 from before
that cleanup is not evidence that the draft compiled in that configuration.

A subsequent complete 27-command post-repair run passed without compiler warnings.
Its default build, Clippy, tests, no-default-features, all-features and MSRV logs
explicitly show synth_project_v2 compilation/checking. This replaces the earlier
split run. Further wording/owner-test repairs below require affected checks again.
Additional Project verification uses a new private target directory with no copied
artifacts, independently of the unexplained shared-target writer. The manifest
now records another complete 27-command pass after the final repairs, four
successful isolated Project checks and seven final Rust source hashes matching
the current worktree and the private runner snapshot.
The final no-default-features, all-features and MSRV logs all explicitly check
synth_project_v2. The private test run passes 392 tests and sixteen compile-fail
documentation cases. Every successful compiler command has zero warnings.

The first fresh independent-review attempt failed with a DNS EAI_AGAIN error;
it is not a completed review. The fresh read-only Claude review after network
access became available completed with exit zero and no blocking behavior defect.
Its five non-blocking findings were read and reported before repairs.

The wider state-error payloads are an intentional API choice, not a necessary
consequence of persisting values: the existing checked state operations already
return ScriptParameterStateError, and the definition/authoring/revision boundary
now propagates that shared error. Source reservation and floor retention currently
produce only its History variant. Specific approval includes this choice.

The remaining four suggestions are implemented: outer errors avoid repeating the
history label; the private version decoder uses a thiserror type; aggregate import
requires a root Script with nonempty values; and the saved-project/Core-rendering
test edits values, proves unchanged allocation, project seed, canonical Script
identity and state, and checks the new audible result for Control/mono/stereo.

The focused reader accepted those repairs but found the split-run evidence issue
above, ambiguous revision-error wording, and missing owner-path coverage. Those
findings were read and reported before repair. The revision error now describes
allocation reconciliation, which applies to ordinary forward edits as well as
restoration. The root lifecycle test now first publishes a values-only edit
through DocumentRevisionOwner::prepare/commit and verifies unchanged allocation,
project seed and complete Core ScriptIdentity before later source editing,
deletion and historical restoration. All required gates pass after these final
repairs. The final focused independent reread completed with exit zero, accepted
all three repairs and explicitly requires no further reread. Its two optional
provenance clarifications are recorded: the initial private-target bootstrap log
is included, and hash enforcement is distinguished from the workspace gate
compilation evidence. No feature, dependency or build behavior changed.

Specific persisted/Rust API break approval and the commit remain pending. Script
bindings and the other full Phase 10A obligations remain open.

### Script binding table implementation frame — 2026-10-23

While the values-only break awaits explicit approval, implement the already
consulted binding vocabulary as an additive standalone component. This does not
change ScriptDefinition version 1 or any existing serialized field. The later
root/child integration still needs its own concrete version/approval boundary.

The falsifiers are a lexical selector resolving identity implicitly; a duplicate
selector accepted after default-instance canonicalization; missing active Module
input falling back to zero; an unused dangling, foreign-graph or wrong-role
target accepted; native parameter spelling addressing a root/child Script;
dynamic knobs addressed without a reserved local ID; audio layout/channel intent
lost on reload; or a copied target retaining its old global node ID. Validate
references against a validated document, including real parent ownership for
ModMatrix children. Preserve source compiler instance parsing, explicit parameter
layers/representations and editable layout expectations. This component does not
qualify port/descriptor/range execution, normalized transforms, intrinsic
providers, root persistence, lifecycle integration or a production compiler.

The standalone implementation now supplies closed required records, finite
signed-zero-preserving constants, canonical selector sorting and duplicate
refusal, active Module-input selection, full retained-target graph validation
and exhaustive pure target rewriting. Root/child Script knobs use retained local
IDs; static keys refuse both roles. Audio expectations and parameter layers and
representations survive serialization without claiming compiler admission.
Ten added conformance tests cover the parser/compiler boundary, malformed data,
remapping failure atomicity, real validated graph ownership, hidden children,
foreign parents, Note Grid's own Script node, child exchange/reload, and actual
Core Control/mono/asymmetric-stereo samples across whole/irregular/single-frame
callbacks. The actual Core adapter intentionally handles constants only.

The first unit probe used the compiler's default ModMatrix dialect, which refuses
local parameter declarations. The test now requests the Control Script dialect.
The workspace gate then caught the Core oracle reference in the new standalone
test binary: the existing boundary permits that reference only in document.rs.
The unchanged adapter/test body was moved into that permitted conformance file;
no boundary allowlist or dependency changed. The targeted boundary control passes.
The original failed workspace log remains under
/tmp/pertylizer-10a-binding-table-gate/.

A fresh independent read found no consequential defect in this standalone scope
and completed with exit zero. Its optional child-in-foreign-graph and Note Grid
Script-node tests are now present; both pass. No implementation behavior changed
after the read. Its noted owner-to-table association, self-target/feedback law,
exact Core compilation input ownership, port/descriptor/range/layout admission
and normalization remain obligations of the actual root/compiler integration.

The next shared-target gate passed the default workspace tests but failed the
no-default-features configuration because its tests consumed metadata without
the new module export. A verbose reproduction identifies
libsynth_project_v2-40ed602b668fb155.rmeta. The failure logs and exact consumed
metadata are preserved in /tmp; neither a writer nor a root cause is asserted.
Acceptance now requires the full 27-command repository gate in a new private
target directory, with no copied artifacts and a source-hash guard after every
command. All 27 commands now pass without compiler warnings; all eleven guarded
Rust source hashes still match the worktree. The private workspace run includes
402 Project tests and sixteen compile-fail documentation cases. The complete
configuration/mixed/MSRV commands pass too. Outcomes, log/source digests, the
independent code-review result and both preserved failed gate attempts are in
[binding table quality results](reviews/phase-10a-script-bindings-quality-results.json).
The bounded semantic read of this final evidence record completed with exit
zero and no consequential finding. It confirms the private-target provenance,
source guard, 402/16/10 counts, failure accounting and stated integration limits.
The final record-only documentation/evidence/capability checks run after this
status edit. The previous values-only approval remains pending; no binding data
has been added to ScriptDefinition version 1 and nothing has been committed.

### Version 2 binding integration draft frame — 2026-10-23

Integrate the reviewed table into every ScriptDefinition, including hidden
ModMatrix children. Keep version 1's values-only meaning intact: the new draft
requires version 2 and bindings.rows, and rejects both unversioned input and
version 1 without migration. This supersedes the pending values-only proposal
as the intended eventual delivery, not as approval. The specific combined
persisted/Rust break still needs maintainer approval before any commit.

The constructor gains a required fifth checked-table argument. Document errors
identify the owning Script and binding cause. The complete candidate walks every
binding reference and validates each table in its actual containing graph,
reaching children through the real ModMatrix parent. Source edits, value edits
and history-floor reconciliation preserve the snapshot's own binding content.
Delete/restore must refuse invalid dependent rows before publication unless the
explicit candidate also removes or rebinds them. Graph and child copy must
exhaustively remap every binding target through the central owned-ID mapping.

Falsifiers are version-1 acceptance under the new meaning, missing or unknown
binding fields accepted, a hidden/unused/foreign/wrong-role target surviving
document validation, copied targets still pointing at source entities, local
knob IDs changed by copying, or later bindings leaking into historical content
through an allocation floor. Test real root/child reload, copy/import and owner
publication lifecycles, including source-invalid but structurally valid editing
data. Self-references remain editable data; actual signal-cycle and parameter
layer admission stays with the qualified compiler. Native port/descriptor/range,
normalized transforms, complete intrinsic providers and whole 10A acceptance
remain open. The saved constant-only Core adapter must consume the persisted
table rather than reconstruct bindings from display names.

The draft now implements that frame. The new bindings field is mandatory and
version 2 is the only accepted definition version. Both root and hidden child
references enter the global census, then all rows are checked against the actual
containing graph through the real parent. Root and child graph copying use the
central owned-ID mapping for every binding target. Source/value edits and floor
reconciliation retain authored snapshot content; no current bindings are imported
through an allocation floor. Document errors identify the owning Script and cause.

Eight added integration tests cover full root/child round trips and closed fields,
old-version rejection, unused/wrong-role/foreign/dangling references, failed
deletion atomicity, restoration of both populated and empty historical binding
tables after later edits, graph copy, published aggregate import, independent
new-namespace duplication with nonempty values, and saved canonical Core output.
The last test reads actual persisted root and child tables and runs whole,
irregular and one-frame callbacks for Control/mono/stereo. Child preparation is
an individual global Control Script, not a qualified ModMatrix execution graph.

Structural discovery found 24 directly named constructor calls; compilation
caught one additional fully qualified call. All are updated in the same draft.
The first Clippy probe rejected a redundant must_use annotation on the builder;
the builder now states its explicit candidate-placement reason without a lint
allowance. These development failures precede the clean acceptance run.

The complete 27-command gate passes in the private target from the standalone
table run, including configuration/mixed/MSRV coverage. All fifteen changed Rust
source hashes remain unchanged across every command; compiler commands report
no warnings. The workspace run contains 410 Project tests and sixteen compile-fail
documentation cases. Independent code review completed with exit zero and no
consequential finding, confirming the version boundary, actual graph association,
root/child remapping, local-ID/bit-exact preservation, publication/floor behavior
and the stated constant-only Core adapter scope. Four optional observations
require no behavior repair: narrower failure assertions, asymmetric saved stereo
coverage, the explicitly bounded global child adapter, and canonical input sorting.

The final outcomes, source/log hashes, review and specific approval scope are in
[version-2 binding integration results](reviews/phase-10a-script-binding-integration-quality-results.json).
The bounded semantic read completed with exit zero and no consequential finding,
confirming the private-target/source-guard record, counts, version rejection and
stated approval/integration limits. Final record-only checks follow this status
edit. This combined proposal supersedes the pending values-only version-1 delivery: it rejects unversioned and
version-1 input, requires history/values/bindings for every root and child,
changes the constructor and Script error payloads, and adds DocumentError's
owning-Script binding diagnostic. Explicit maintainer approval is still pending;
no commit, complete compiler qualification or whole Phase 10A exit is claimed.

### Single-compilation Script preparation frame — 2026-10-23

Before general providers can resolve authored targets safely, expose the exact
portable input list used by Core's eventual bound program. Add an immutable,
off-thread prepared-source object in Core, with private source/AST/bytecode,
domain and rate. It exposes inputs and their source spans, then consumes itself
while binding against a staged ScriptIdentity. Existing compile_control/audio/
note methods remain wrappers with the same diagnostics, identity transaction,
canonical history checks, state layout, work accounting and rendering behavior.
No renderer hot-path or persisted Project shape changes in this slice.

Falsifiers are a resolver observing a different compilation from the executable,
lost source spans or latent layout diagnostics, a failed bind consuming parameter
IDs, preparation changing a canonical seed/history, or changed Control/Audio/Note
output through the existing wrappers. The saved Project constant adapter must
resolve directly from the prepared Core inputs and bind that same object, removing
its separate compiler probe. Complete signal/parameter/intrinsic providers,
normalization, native graph lowering and full Phase 10A remain open.

The additive PreparedScriptSource API now owns the source, AST, portable code,
domain, rate and accumulated diagnostics behind private fields. The existing
compile wrappers delegate to its prepare/bind sequence. Layout errors remain
latent until bind so the existing diagnostic aggregation is unchanged. Binding
still allocates only on a staged identity and publishes it only on success;
canonical reservation checks and the canonical Note guard remain in force.
Prepared sources may be cloned and each copy bound independently; consumption
is per instance, not a linear single-use capability. Every bind is checked.

The saved Project constant adapter now resolves directly from prepared.inputs
and binds that same object. Its separate portable compiler probe and guessed
quantum-rate calculation are removed. Missing Module rows can report the prepared
source span alongside the owning Script. This remains a local/constant-only
adapter, not a complete saved graph compiler or a provider for unsupported inputs.

Five new Core tests pass: owned source/input/span provenance, failure rollback
and retry, canonical read-only reservations, complete program/identity equality
between wrappers and preparation at two rates and three domains, aggregated
layout/binding errors, and actual Control/mono/asymmetric-stereo output. Existing
Note behavior is covered by the existing wrapper and repository suites; no public
prepared Note constructor is introduced. An initial unused test import was
removed before the clean gate, without a lint allowance.

Independent uncommitted review completed with exit zero and no consequential
finding. It checked the moved compilation/binding bodies against their original
behavior, full error aggregation, mutation boundary, input provenance and the
absence of validation/Note bypasses. The complete private-target 27-command gate
passes without compiler warnings and all seventeen guarded Rust hashes still
match. Actual outcomes, log/source digests and the bounded review are in
[Script preparation quality results](reviews/phase-10a-script-preparation-quality-results.json).
Final record-only checks follow this status edit. The version-2 Project break
approval remains pending and nothing is committed. Full Phase 10A remains open.

### Authored logical-node bridge frame — 2026-10-23

Add an off-thread, graph-borrowing map from full logical node identity to an
explicit IR NodeId. Construction rejects duplicate logical or execution addresses,
missing installed nodes, and mismatches with a canonical Script's own identity.
Lookups retain the graph borrow and check actual installed output-port direction,
domain and layout, including program-specific Script interfaces. Compact IDs are
supplied explicitly, never computed from canonical ordinal, order or display name.

Falsifiers are aliasing through high ordinal or namespace bits, accidental rebinding
after graph mutation, accepting a Script under another canonical identity, resolving
an absent logical node, or accepting an input/wrong-domain/wrong-layout port as an
output. Reordering declarations and changing compact IDs must preserve which full
identity resolves to each semantic node. This map covers explicitly supplied
authored nodes only: compiler-derived nodes, native seed derivation, parameter
providers, complete saved lowering and Phase 10A acceptance remain unqualified.
No persisted shape or existing API changes in this slice.

The first independent read found two consequential defects before acceptance.
Input and output ports occupy separate ID spaces, so lookup by ID alone rejected
real effect outputs when the input appeared first. Output lookup now selects
both ID and direction, with a Gain regression containing both ports. The forward
Script check also allowed an installed canonical Script's identity to address a
native node while leaving that Script unmapped. Construction now checks installed
canonical claims in both directions; the regression attempts exactly that alias.
An output-only miss reports no output port rather than an input's interface.

The first complete-gate attempt was intentionally stopped during workspace tests
after commands 1–6 passed, before changing its guarded source snapshot. It is an
incomplete development attempt, not acceptance evidence. A fresh complete run and
focused independent reread cover the repaired boundary.

The focused independent reread completed with exit zero and no remaining defects.
It checked the repaired lookups against actual Core declarations and the graph
builder's canonical Script census. Five integration tests and the graph-borrow
compile-fail doctest pass. The fresh complete 27-command gate passes, including
mixed configurations and MSRV, with no compiler warnings; all nineteen guarded
Rust source hashes remain unchanged. The reviewed boundary and actual source/log
digests are recorded in
[authored logical-node bridge results](reviews/phase-10a-logical-node-map-quality-results.json).
Final documentation/diff checks follow this record-only update. This is partial
authored mapping and installed output-interface qualification; no derived identity,
native seed or complete provider/phase claim is made. The combined version-2
Project break approval remains pending and nothing is committed.

### Logical physical Script-source providers frame — 2026-10-23

Extend the authored map with actual installed parameter discovery and checked
physical Script-source construction. Parameter metadata must come from the same
ControlSpec used by admission, including a Script program's active retained IDs,
finite ranges, original declaration defaults and separate installed initial values. Static catalog discovery shares that
projection; it must not become a second parameter table. Native declaration
defaults remain declaration defaults, not guesses at authored IR bases.

Control, exact-layout audio and explicitly selected physical parameter-layer
sources resolve full identities through the borrowed graph. Sealed source claims
survive binding and must agree with identities installed on the final graph.
Absent or retired
parameters and non-addressable controls refuse. Audio channel selection must fit
its declared layout. These checks do not replace final whole-graph admission:
scope, dependency cycles, resource limits and the destination program's provenance
remain checked by Core compilation. A provider source retains logical provenance;
it is not itself an admission capability.

Falsifiers are discovery disagreeing with admission, active local parameters being
resolved by name or declaration position, retired reservations becoming executable,
a changed Script initial value losing its range, wrong-layout/channel reads being
accepted, or produced sources changing layer/output semantics or bypassing scope
refusal. Tests must feed resolved sources into actual bound programs and render
them. No normalized transform is invented: this slice explicitly implements the
existing physical representation only. Full saved graph compilation, intrinsic
providers, derived identities, native seed qualification and Phase 10A exit remain.
No persisted shape or existing API semantics change.

The implementation projects ParameterDescription through one ControlSpec helper
shared by static discovery and installed graph lookup. Logical parameter lookup
requires an active writable control and uses its retained ParameterId. Checked
control/audio/physical-layer source methods reuse the existing installed-output
checks; final Core compilation still owns executable admission.

Five new Core tests pass. They compare native installed discovery with its catalog,
distinguish a native declaration default from its authored base, preserve dynamic
Script IDs/ranges/installed values, reject missing/retired targets and bad audio
shape/channel/domain, and render Base/Automated/PreviousResolved reads together
with a native base after compact-ID/declaration changes. Actual Control plus
asymmetric per-sample stereo providers agree across whole, irregular and single-frame
callbacks. A Voice-to-Global parameter read retains final scope refusal and its
source span. Initial fixtures used a nonconstant state initializer and expected
scope refusal at graph build instead of compilation; both test assumptions were
corrected before the passing run, without changing Core's existing execution law.

One saved-Project test additionally reloads real root-to-child and child-to-root
parameter bindings and stored knob values, resolves the actual local IDs through
the map and renders both as global Core programs. This test adapter explicitly refuses descriptor-normalized
bindings with the owning Script and compiled source span; that demonstrates
adapter-error propagation, not a production normalization policy. The constant-only
probe remains available; a resolver-injection helper shares its exact preparation,
identity and saved-value path. This does not qualify whole ModMatrix execution,
static native-key translation, saved signal graphs or a production compiler.

The first independent review identified a consequential assembly gap: plain numeric
ScriptSource results lost logical provenance between the source fragment and the
final graph. The repair carries private logical-source claims into ScriptProgram
and verifies them against identities installed on the final IR nodes. Canonical
Scripts install their existing identity automatically; authored native nodes use
an explicit logical-node builder. Final IR census rejects native/native and
native/Script identity collisions. Source fragments remain off-thread assembly
inputs; retargeting their compact slots in a later graph must now refuse.

The reader also found ambiguous discovery defaults, a saved test using local ID
zero at position zero, and wording that overstated test-adapter normalization
refusal. Installed metadata will distinguish the original declaration from an
optional installed Script initial value. The saved test must use a nonzero local
ID at declaration position zero. Normalized refusal is only an explicit policy
of this test adapter; no production normalized provider is claimed. The first
complete gate was stopped before repairs and does not count as acceptance.

The repaired providers return sealed LogicalScriptSource values. The new
bind_with_logical path accepts ordinary constants plus logical bindings, refuses
unchecked nonconstant bindings, and retains claims aligned with the exact compiled
inputs. Final binding validation checks each claim against the installed source
node's full identity before admission. Existing numeric compile wrappers retain
their behavior. A Script initial value is now separate from its original default
in InstalledParameterDescription; public ParameterDescription keeps its declared
meaning.

Eight Core tests now include compatible-node substitution at the same compact
slot for native/Script parameters, control and audio sources, with both wrong and
missing installed identities. Further regressions cover native/native and
native/Script identity collisions, missing native tags and transactional rejection
of duplicate or unchecked bindings. The saved provider uses local ID 1 at its
only declaration's position 0 in both root and child directions. Its explicit
normalization policy remains test-only. A Clippy development check exposed growth
of a shared value-type error payload; the diagnostic retains the required full
identity, offending compact node and source span without duplicating the actual
identity, preserving Copy errors and avoiding a lint exception. Targeted Clippy
passes after that repair. A focused independent reread and fresh complete gate
remain required for these identity-boundary repairs.

The focused reread found three further boundary defects. Claims now pin the
stable semantic NodeKindId as well as full identity, so a Script local parameter
cannot become a native parameter with the same numeric ID under the same node
identity. Script table positions do not participate in this guard. The map's
reverse census now covers all installed native and Script identities; an untagged
slot cannot shadow a tagged native owner even for metadata lookup. Finally,
bind_with_logical stages the whole ordinary bind before combining its diagnostic
list with unchecked-binding errors, retaining latent layout and parameter errors
without publishing the staged identity. Ten Core regressions pass, including
same-identity/different-kind substitution, native reverse-shadow refusal and exact
ordinary-diagnostic-prefix preservation. NOW.md's snapshot was already corrected
after the review's input snapshot; its current state also records these repairs.
That complete run passed commands 1–7, then stopped during command 8's backend
retirement tests before these repairs; it remains incomplete evidence. A further focused read precedes the final complete gate.

The final focused read completed with exit zero. It accepts the semantic-kind
pinning, complete forward/reverse census, input alignment, wrapper compatibility,
transaction boundaries and current bounded records. Its remaining finding is
purely diagnostic: an ordinary successful bind's warnings were dropped when an
unchecked binding caused the outer refusal. The repair preserves that warning
prefix as well. An eleventh regression uses an actual constant-array-index warning
and proves the full ordinary warning prefix survives while the caller's parameter
allocation remains unchanged. This diagnostic-only repair uses author self-audit
and its affected test under review-protocol item 6; identity/admission behavior is
unchanged. All eleven targeted Core tests pass. The final complete delivery run
starts from this source snapshot; earlier partial/stopped runs remain separate.

The final private complete delivery gate passes all 27 commands without compiler
warnings, including the evidence simulator, workspace tests, mixed configurations
and Rust 1.98. All twenty-two changed Rust source digests match the snapshot
checked after every command. The actual outcomes, all three independent reads,
the diagnostic-only post-review repair and separate failed/stopped development
attempts are in
[logical physical Script-source results](reviews/phase-10a-logical-sources-quality-results.json).
Final documentation/diff checks follow this record-only update. This establishes
the checked physical provider/installed-identity boundary and the bounded saved
local-ID probe, not a complete saved graph compiler. Derived identities, native
seed derivation, static-key translation, descriptor normalization, intrinsic
providers, catalogue/field mapping, saved Note Grid lowering and whole Phase 10A
acceptance remain open. The version-2 Project format/Rust break approval remains
pending and nothing is committed.

### Saved Script-graph compiler oracle frame — 2026-10-23

Move the existing per-program saved probes into a whole requested-graph
conformance compiler inside Project's already permitted tests/document.rs oracle.
No normal dependency, shipping route, manifest, schema or final physical crate
split changes. ADR-0020 remains deferred until working vertical slices justify it.
The full phase still requires the retained native catalog, complete providers,
Note Grid, ownership stages and eventual compiler boundary.

The input is one validated immutable document, an exact captured GraphId, an
explicit bijective Project NodeId to compact Core NodeId table, a distinct
renderer-output address and an actual HostProfile. Resolve IDs by full document
namespace and ordinal. Reject missing/extra/duplicate associations and collision
with the output address. Never assign persistent meaning from rank or port label.
Only the stateless renderer Output boundary uses the separate supplied address;
it is attributed to the requested GraphId in diagnostics and is not a bindable
canonical node. This does not settle stateful derived identities or their seeds.
The oracle accepts only captured Patch graphs with no authored processing order.
Channel, Master and Return roles carry an explicit effect/insert order and refuse
by role before compilation; that order is never silently dropped. A borrowed
DspGraphCapture retains both role and optional processing order from the central
validated capture. Every accepted Script and renderer Output runs at
ExecutionScope::Global in both passes. This does not qualify the patch's actual
voice/instrument-instance scope or any channel/bus ownership, order, gain stage or
whole-song routing. Core's checks of the installed global scope do not prove those
missing mappings. Their full 10A obligations remain unchanged.

The first unordered-graph consumer covers every saved Control/mono/stereo root
Script and every active Module input in that eligible Patch graph: constants, mono control,
exact-layout audio channels and physical Script-local-ID parameter layers. Resolve
the semantic out key explicitly. Validate every retained row's concrete installed
interface, including unused rows. Missing active rows retain owning node and source
span. Core owns final cycle, scope, layout, work/resource and memory admission.
Unsupported native/ModMatrix nodes, structural Script cables, static native keys,
descriptor normalization and intrinsic providers beyond the existing local knob,
sr/cr/first_sample paths refuse by name; no actual source falls back to zero.
An absent output on a nonempty graph and a control-domain audio output refuse.
The empty graph's explicit no-output case may use Core's existing silent empty
plan. Mono-to-stereo output follows Core's declared conversion; stereo-to-mono
remains a refusal. All unrelated document graphs are retained without being
claimed as compiled by this requested-graph oracle.

There is an assembly asymmetry requiring independent design consultation before
implementation: parameter reads can refer to self or form previous-layer loops,
so topological binding alone cannot construct all source interfaces. Prepare each
source exactly once. In a private, unadmitted interface-only source graph, bind
clones of those exact prepared compilations with explicit scratch constants for
Module inputs only. Apply the same canonical read-only parameter history and
stored active values. Reject unsupported intrinsic inputs before this step.
This graph supplies only installed identity/kind, output interfaces and active
parameter declarations/initial metadata; dynamic input ports and dependencies
are deliberately not evidence. It is never compiled into a plan, returned,
rendered or used as the final graph builder. It owns no VM execution.

Bind clones of the same prepared compilations again with all actual persisted
rows resolved through the sealed logical providers. Build a new final graph only
from these actual programs, preserving their full claims and source-generated
dependency edges. Check the metadata used for resolution agrees between the
interface and actual programs. Final Core admission must still reject substitutions,
algebraic signal cycles and mismatched layout. Self/previous-parameter references
must follow existing Core layer semantics. A successful result exposes the admitted actual plan plus its resource report and
actual-program/source-owned warnings, never interface programs or a partly
prepared graph. Core admission refusals also retain their complete report and
advisory warnings. Interface-pass warnings must not be duplicated.

Falsifiers: any scratch constant reaches executable output; a missing or unsupported
input becomes an implicit zero; a stored local ID is confused with declaration
position; a reference or callback partition changes identity/output; self/previous
references need a guessed node order; unrelated native content is silently
compiled or dropped; profile rate/layout is guessed; or the original document
changes. Reloaded graph audio, asymmetric stereo, parameter layers, insertion/
compact-ID/reordering changes, explicit output/domain/layout failures, unused bad
rows, missing bindings, signal cycles, and ordinary Core resource refusal must
supply actual conformance evidence. A false interface-equivalence claim blocks
this method; no production compiler or Phase 10A exit is claimed by this oracle.

The independent design consultation completed with exit zero. It accepted the
fixed output/parameter interface equivalence, exact prepared-source reuse,
self/previous-parameter references, final admission and existing dependency boundary,
but found the missing execution-scope decision. The frame now explicitly fixes
both passes and the renderer boundary to Global and excludes owner/voice scope
qualification. Final uncommitted review must inspect this repaired scope together
with the actual compiler. The existing saved preparation helper has meanwhile
been factored to accept the actual rate and preserve typed preparation failures,
without changing its existing probe outputs.

The implementation now uses a separate ActualGraph type at the admission call,
while InterfaceOnly supplies only the resolution map and comparison metadata.
The original declaration, installed initial value and signed-zero bits are compared
between both program sets. A pure ProjectDocument::dsp_graph lookup reuses the
central captured-graph iterator for every DSP owner location; both the binding
validator and this oracle share it. It infers no execution scope. Typed saved
preparation errors preserve diagnostic payloads before final admission.

The first eight graph tests passed. Additional tests retain source warnings once,
retain Core conversion/advisory warnings and complete reports on success/refusal,
reject active and unused retired targets and out-of-range active stored values,
and check all captured graph locations. Initial development failures included
an unused scaffolding check, the missing Renderer trait/imported GraphId, allocation
state moved before a whole-candidate borrow, and one result-wrapper call site.
A warning test incorrectly assumed Core had no advisory on a resource refusal;
the actual output carries AudioScriptWork for the two audio programs (one global
instance each). The repair checks those real advisories, rather than discarding
them. These development attempts precede the acceptance run.

All eleven targeted graph tests now pass without compiler warnings, and targeted
Project Clippy passes. The audio tests reload actual documents, combine saved
control, stereo-channel, local-ID parameter and constant bindings, change compact
addresses through u32::MAX, reverse declarations and add an unrelated Script.
The rate-sensitive intrinsic test distinguishes 48/96 kHz values and checks the
first_sample one-shot and explicit mono widening across whole, irregular and
single-frame callbacks. Self/previous and cross-parameter reads succeed without
a binding order; an actual signal self-cycle refuses. Tests also cover complete
association validation, active/missing/unused/retired rows, unsupported providers,
source value ranges, output/key/domain/layout/seed failures, empty silence,
source-owned warning cardinality, real Core advisories and the final four-node
resource report. The central immutable graph lookup is exercised across every
captured DSP role. This remains an all-Global requested-graph oracle with the
frame's native/owner-scope/production/compiler obligations still open.

The first code review found one blocking contract hole and two test gaps. The
graph-only view hid required effect/insert order for ordered owner roles. The
new public immutable DspGraphCapture exposes the same central role and order, and
the oracle refuses Channel/Master/Return chains by role, including empty/singleton
chains. Positive fixtures now create unordered Patch graphs with fresh owned
instrument/patch/channel identities; no ordered intent is ignored. The public
graph-only convenience lookup remains metadata-only and infers no processing law.

Further regressions use the valid out key against wrong actual signal domains
and audio layout even in unused rows, and match the exact missing-output and
wrong-key failures. Actual scheduled automation now distinguishes all three saved
parameter layers, including previous-quantum timing, across callback partitions.
All fourteen targeted graph tests pass. The status observation referred to a
superseded review snapshot; NOW.md now also states the repaired role boundary.
A focused independent reread must verify this processing-order refusal and its
remaining full-phase obligations before the complete delivery gate.

The focused independent reread completed with exit zero and no blocking code
defect. It confirms the immutable role/order capture, unconditional refusal of
ordered owner roles, fresh unordered fixtures, actual unused-interface checks,
exact output diagnostics, scheduled parameter-layer timing, prepared-source reuse,
interface equality and ActualGraph-only admission. Its sole remaining finding
was an ambiguous pending/completed status sentence in NOW.md. That editorial
sentence now records the actual completed read; author audit and final document
checks cover the status repair. Targeted Project Clippy passes after removing a
redundant Copy clone in a fixture. The final complete private-target gate starts
from this frozen source snapshot; no format approval or whole-phase acceptance
is implied.

The final private complete gate passes all 27 commands without compiler warnings,
including the deterministic evidence simulator, workspace and mixed configurations,
release probe, documentation, capability coverage and Rust 1.98. Every one of the
twenty-two guarded Rust source hashes remains unchanged across the commands. The
fourteen graph tests pass in the workspace run. Actual source/log digests, all
three independent reads and the separate development failures are recorded in
[saved Script-graph compiler results](reviews/phase-10a-saved-script-graph-quality-results.json).
Final document/diff checks follow this record-only update. This is a working
non-shipping, Global, unordered-Patch vertical oracle. It qualifies neither ordered
owner processing, voice scope, native catalogue execution, complete providers,
production compiler boundaries nor whole Phase 10A exit. Those requirements and
saved Note Grid lowering remain open. Specific version-2 Script format/Rust break
approval is still pending and nothing is committed.

### Derived processing identities with full owners — 2026-10-23

Give compiler-created processing stages a separate full identity at the Core
boundary: typed positive-u64 owners with the complete namespace, plus a closed
semantic stage role. Cover graph output, patch/instance trim, track performance
mix and target-qualified sends, channel mix/limiting, and master/return input,
fader/limiting and target-qualified return sends. No vector position, module
prefix, display name, compact address or numeric send rank identifies a stage.
Track and return sends use the stable target Bus identity: current document
validation already rejects duplicate sends to the same bus for one owner.

Construction checks positive owner ordinals and refuses cross-namespace compound
send identities. Owner kinds remain distinct types. The caller still supplies a
validated document census and verifies the actual owner's role; these Core inputs
neither mint nor prove a Project owner exists. A derived role labels identity,
not a qualified kernel, execution scope, processing order, parameter interface,
state-transfer law or RNG stream. Those consumer obligations remain open.

Install derived identities separately from authored logical Node identities in
IR. Refuse repeated derived identities before admission, preserve the existing
compact-address collision check, and reject treating a derived stage as an
authored node even for map discovery. Expose exact derived lookup on the immutable
IR. Existing untagged/legacy IR and authored Script wrappers remain unchanged.
The saved unordered-Patch oracle must tag its stateless renderer Output with
its captured Graph identity and retain that origin with the admitted artifact.
No synthetic identity is stored back into ProjectDocument.

Falsifiers are truncating namespace/ordinal bits, equating different owner kinds,
roles or send targets, accepting zero/cross-namespace construction, deriving from
collection position, permitting duplicate derived identities, addressing a derived
stage as an authored Node, or changing audio merely by tagging/reordering/remapping
compact addresses. Tests must include actual admitted rendering and the saved
oracle's renderer-boundary origin. This closes only the declared identity/census
boundary, not derived-stage execution, seeding, full owner processing or Phase 10A.
No persisted shape, manifest, dependency, unsafe code or shipping route changes.

Four new Core tests pass: every owner constructor rejects zero and keeps the
full ordinal/namespace, all fourteen declared roles and send targets stay distinct,
cross-namespace compound sends refuse, duplicate derived/compact aliases refuse,
and derived stages cannot be mapped as authored Nodes. Actual admitted audio is
unchanged by tagging the renderer boundary and remapping compact addresses through
u32::MAX. A compile-fail case rejects an authored Node identity as a Graph owner.
The existing fourteen
saved graph tests also pass and now check the actual captured Graph owner on the
oracle result's renderer-output origin; CompiledPlan itself carries no such tag.
Owner/kernel/order/seed qualification
for the remaining declared roles is still a separate consumer obligation.

The fresh independent Claude review reports no blocking defects. Its three minor
observations are resolved as follows: the compile-fail description now states its
actual authored-Node versus Graph-owner case; the retained origin is explicitly
in the oracle result, not CompiledPlan; and DuplicateDerivedNode deliberately
reports the two compact addresses without duplicating the full owner payload in
the shared Copy error. This keeps error size within the existing Clippy gate.
No identity or admission repair was needed; author audit covers these record-only
clarifications. The complete private-target gate follows this reviewed snapshot.

The final fresh-context Claude confirmation completes with recorded exit zero
and reports no defects. It verifies the clarified oracle-result origin and
compile-fail scope. Its optional test note is that different owner kinds use
different fixture ordinals; their distinct closed enum variants already prevent
aliasing, and roles sharing one owner are directly covered. No repair is needed.

All 27 complete repository gate commands pass without compiler warnings in the
private target, including the evidence simulator, workspace and mixed-feature
tests, release-mode resource probe, documentation and Rust 1.98. The runner checks
all twenty-four changed Rust source hashes after every command; none changes.
The [derived identity verification record](reviews/phase-10a-derived-identity-quality-results.json)
records actual command/log/source digests and both review outputs, with an explicit
zero exit status captured for the final confirmation. Final fast documentation
and diff checks follow this record-only update. No format approval, commit or
whole-phase acceptance is implied; the declared remaining consumers and Phase 10A
exit obligations stay open.

### Saved native LFO and static parameter bridge — 2026-10-23

Extend the existing immutable unordered-Patch graph oracle with saved native LFOs
alongside Scripts. Resolve the native out key to its actual Control interface and
the closed rate/depth parameter keys to their retained Core ParameterIds. Never
use a descriptor's display name, parameter declaration position or module prefix
as identity. All active and retained binding rows still validate against actual
installed interfaces. The same exact native configuration and full authored Node
identity enter both interface and actual graphs; only the latter is admitted.

Map each deterministic saved waveform exhaustively, preserving authored rate,
depth and canonical phase without clamping or V1 default substitution. Use the
existing bipolar Core law. Tempo-synced and retrigger-enabled execution remains
an explicit owner-attributed refusal; inactive sync division stays authored data.
Random shapes remain an explicit refusal because the existing native seed contract
is unqualified. Other native kinds, cable paths, ordered owners and normalized
reads keep their named refusals. No saved format, dependency or shipping route
changes. This is the next native consumer, not full catalogue acceptance.

Falsifiers: reloaded physical values are replaced by declaration defaults; native
rate/depth are addressed by display name or ordinal; a stale/unknown key or wrong
signal domain survives an unused row; compact remapping, declaration order or
callback partition changes audio; a tempo/retrigger/random mode silently renders
as a different mode. Test saved reload, both profile rates, actual audio and actual
parameter-layer writes. Acceptance stops on a false translation or contract hole;
optional future catalogue detail does not block this declared consumer.

The eighteen targeted graph tests pass, including four new native-LFO regressions.
Reloaded saved inputs render all four deterministic waveforms with actual phase,
rate and depth at 48/96 kHz, preserving audio across declaration reversal, compact
remapping through u32::MAX and whole/irregular/single-frame callbacks. Independent
analytic waveforms check physical output, with a bounded sine-rounding tolerance;
callback/address/order comparisons remain bit-exact. Static rate/depth reads use
authored bases, not declaration defaults, and actual depth automation distinguishes
Base, Automated and PreviousResolved timing. Unused invalid native keys, valid-key
wrong domains and absent ports refuse at the Script owner. Tempo sync, retrigger
and both random shapes refuse at the native owner even with no active reader.
Targeted Project Clippy passes without warnings. A fixture compile initially used
raw float constructors for typed ModulationRate/BeatDivision wrappers; switching
to their existing typed constructors repaired it without changing production APIs.
The independent uncommitted review is running before the frozen-source gate.

The independent review exits zero with no blocking defect. It identifies an
unrecorded V1 fidelity difference and asks for precise status and error assertions.
Inspected V1 lfo.rs clamps free-running rates through Hertz::LFO_RANGE (0.01–50 Hz);
this native Project consumer intentionally uses the existing Core finite physical
frequency law without that clamp. Thus 375 Hz executes at 375 Hz and zero freezes
phase. These are native V2 semantics, not a qualified V1 conversion at those
extremes. Canonical authored values already permit that range, and no existing
serialized value or V1 lowerer changes meaning. The consumer does not claim V1
fidelity outside its matched execution law.

The initial complete gate continues against its frozen source snapshot. After it
finishes, strengthen length/error/span assertions, add actual zero-rate evidence
and correct the module/status descriptions. These are test and record repairs;
the admitted execution and identity boundaries are unchanged. Repeat affected
format, Project tests/Clippy, documentation and diff checks after the repairs.

The complete frozen-source gate passes all 27 commands without compiler warnings.
After the review repairs, all six affected commands pass again: fast documentation,
49 documentation-checker tests, format, workspace Clippy, workspace tests and diff
checks. Nineteen saved graph tests pass; the Project document suite now has 310
passing tests. The added zero-rate Sawtooth retains exactly its authored phase.
Active and unused invalid rows now assert the specific native-key/port/domain
failure, exact owner and span availability; every analytic audio comparison checks
length, and remapping/order/callback comparisons remain bit-exact.

The stronger error test first expected a nonexistent Identifier wrapper in the key
Debug representation. Inspection of the key type and actual failure corrected that
expectation; no implementation changed to satisfy it. The repairs change tests,
comments and records only, so author audit and affected checks satisfy review
protocol 6 without reopening the accepted identity/admission boundary.
The [native-LFO verification record](reviews/phase-10a-native-lfo-quality-results.json)
keeps the complete gate's source snapshot and a separate final source snapshot with
all repeated affected commands and log digests. Only the test file differs between
those snapshots. The requirement matrix and NOW.md now state the actual bounded
consumer rather than leaving all native/static mapping marked unimplemented.
Final document/diff checks follow this record-only update. Remaining catalogue,
owner/Voice, seeds, Note Grid, field mapping and production boundaries still block
whole Phase 10A acceptance. Specific Script version-2 break approval remains pending;
no commit or format approval is implied.

### Canonical field-routing audit — 2026-10-23

The ownership ledger now carries a concrete current-model routing row for each
of its 65 STATE entries. Its existing checker still proves source ownership only:
1359 persisted V1 schema leaf paths have exactly one owner through 83 rules, with
17 entries outside project JSON. The new appendix explicitly does not equate that
source census with complete leaf-level V2 mapping or conversion qualification.

Reading actual V1/V2 declarations found the separate Mod Grid root/reference gap,
missing authored observation shapes and optional V1 versus required V2 group color.
The initial draft incorrectly treated constant-only TrackMode as a missing varying
setting; the independent review below corrects that claim and identifies the actual
pattern-automation target/time-domain gap. No gap becomes an implicit removal,
shared-instance overwrite or generic graph alias. The 22 retained musical kinds are represented by 21
configuration variants because Control/Audio share Script; that count still proves
neither exhaustive parameters nor musical execution.

Falsifiers are an invented target field, two canonical owners for one authored
value, a retained field silently removed, conflating outside/session state with
authoring data, or claiming this entry-routing audit proves all 1359 leaf mappings.
The appendix preserves the existing accepted dispositions and shipping behavior;
no Rust, schema, feature or dependency change is made in this audit. An independent
semantic read and fast documentation gate must verify it before delivery.

The first independent semantic review exits zero but reports three blocking
defects and a routing omission, all read before repair. Pattern-local automation
with explicit Instrument/Track(Some)/Global/Module targets cannot be mapped into
ClipLane's RelativeTarget; the corrected row names this model/conversion gap and
existing absolute song-time owner types without pretending extraction preserves
repeating clip authoring. Bundle sample metadata now maps id/name/root/crop/loop
and crossfade to SampleAsset/Defaults/Loop, with rate/channels/frames checked against
the canonical PCM asset. It is the stored carrier of the sample library, not a
second canonical copy. TrackMode is a schema-pinned Polyphonic constant, so its
remaining explicit disposition is separate from any instance voice policy.
Legacy Pattern.processors now explicitly routes through 0B-08's verified Note Grid
conversion or named refusal, never V1's truncating migration. A focused independent
reread must verify these changed conclusions; unchanged rows reuse the first read.

The focused independent read exits zero and accepts the repaired actual field
routes, automation gap, processor-rack conversion/refusal and complete stored sample
metadata map. It reports two remaining documentation defects. Its frame quotation
was collected before the author self-audit replaced the stale four-gap sentence;
the current frame explicitly records the constant-only correction and actual
automation gap, as checked again after reading the finding. The second finding
asks that the constant-field disposition's open status explicitly block the first
phase exit checkbox. That sentence is now explicit; neither the disposition nor
the phase's already-open acceptance conclusion changes. These are consistency and
status clarifications, covered by author audit and final document checks under
review protocol 6. No broad third review or schema change is required.

The current appendix has exactly 65 unique routing rows, matching the 65 defined
STATE entries. The original ownership checker still passes 1359 leaves/83 rules/17
outside entries, and all 49 documentation-checker tests pass. All 24 Rust source
hashes match the previous accepted repaired native-LFO gate; this audit changes
only the ledger, NOW.md and this work record. The first review and focused reread
logs are /tmp/pertylizer-10a-field-routing-review.txt and
/tmp/pertylizer-10a-field-routing-rereview.txt, with captured zero exit statuses.
The new map makes remaining canonical-model decisions and conversion work concrete;
it does not close any Phase 10A exit checkbox or grant a persisted/API break.

### Canonical Mod Grid definition frame — 2026-10-23

Implement the complete six-kind Mod Grid definition as additive authoring types:
hosted retained NodeDefinition plus explicit optional seed, Macro, Transport,
MIDI CC, explicit track-source-channel or channel/bus tap and target sink. Use globally allocated GraphId,
NodeId and EdgeId, stable TrackId assignments/taps, semantic port keys and explicit
absolute versus host-relative track targets. Retain graph/node descriptions,
optional graph color, scope and dormant assignments. Existing GraphLayout carries
node positions separately in EditorMetadata; runtime processing order, instances,
CC caches, tap samples and modulation output are never serialized.

Hosted configurations reuse the closed typed retained NodeDefinition rather than
revive arbitrary V1 ModuleType/f32 maps. An explicit seed is authored input, not a
qualified random stream; compilation/conversion must refuse unqualified laws.
Target-relative depth accepts only finite physical values, with its numeric unit
owned by the resolved destination. JSON uses direct binary32 lexeme parsing and
rejects nonzero underflow; equality preserves signed-zero bits. No clamp or implicit
destination exists. Hosted Script/ModMatrix graph-reference containment remains
unqualified and those kinds refuse locally, rather than being left to a root
census that has no containment rule.

A checked definition canonicalizes unordered declarations/assignments/edges and
rejects local identity aliases, dangling graph endpoints, duplicate assignments,
repeated input bindings and impossible grid-native port directions. Actual hosted
module port availability, cycles, scope/provider/seed/resource admission and all
external references remain compiler/root-census obligations. Store oversized
valid definitions without the V1 32-node cap. Global scope may retain dormant track
assignments and host-relative target intent; accepting storage does not permit a
renderer to silently drop an unresolved target.

This adds no ProjectCandidate field or published reader. Root integration, shared
copy traversal and full snapshot census remain required and need their concrete
API/persisted break approval. The new types do not change existing serialized
inputs or existing public variants. Falsifiers: a V1 ModGraph member has no typed
home/disposition, any identity is positional, nonfinite/unknown/missing values
survive, serialization order depends on insertion order, or a storage check claims
execution/publication authority. Target complete local model conformance and an
independent semantic/code review before the risk-selected gate.

Seven targeted Mod Grid tests pass. They retain all six kinds, full u64 seed,
independent tap/target versus assignment references, both scopes with dormant
assignments, every transport/track parameter choice and separate typed GraphLayout
positions. Closed-field mutation tests reject every missing member and injected
runtime/unknown fields, including explicit absent seed/color. Numeric tests reject
invalid MIDI, noncanonical seeds/IDs and exact out-of-domain normalized decimal
lexemes even when nested in a hosted configuration. Local duplicate identities,
assignments, input bindings and impossible native directions refuse. Permutations
of nodes, edges and assignments serialize identically with 59 nodes; u64::MAX
Graph identity survives. Hosted cycles/unknown interfaces remain stored intent and
explicitly are not admitted. All sixteen retained reference-free fixtures round
trip through the hosted definition without an untyped parameter map.

The expanded hosted-fixture test initially compared binary32 storage against the
original JSON double 0.99; its actual stored value is 0.9900000095367432. The repair
compares the hosted typed definition against independently decoded NodeDefinition
and verifies its stable round trip, preserving the existing numeric law. No
production behavior changed to satisfy that test. Author audit also removed a
conditional skip from the closed-field test so every listed object path must exist.
The independent uncommitted read is running before the delivery gate.

The independent code/semantic review exits zero and reports four defects, all
read before repair. Depth decoding now uses the existing direct-lexeme scalar
decoder, rejects nonzero underflow and preserves signed-zero equality. Audio taps
now state a position: TrackSourceChannel follows a stable TrackId to the captured
source channel, never the track's performance contribution, while Point reuses
AudioTap with concrete ChannelId/BusId and TapPosition. V1 Master maps to the
root master's real BusId; the first repair's choice of PreFader was not a
qualified V1 signal mapping, as the reread below makes explicit. Source-channel
resolution and signal fidelity still require the captured root and compiler.

The first relative-target repair added a local PerformanceMix/Pitch vocabulary
and string-key resolver. The focused reread below rejects its claimed shared law;
that draft resolver and vocabulary are removed in favor of existing RelativeTarget. Hosted Script
and ModMatrix now refuse locally with named kinds until graph-relative containment
is defined; even empty nested configurations do not bypass that boundary. Other
hosted retained configurations remain data only, with actual interfaces and runtime
admission unqualified. No ProjectCandidate field, shipping route or existing input
changes. These repair the new draft types within this uncommitted change.

All ten targeted tests pass, including direct and nested single-rounding/underflow
checks, signed-zero round trips/inequality, exact relative-to-absolute target keys
and missing-host refusal in the superseded draft resolver, positioned tap storage
and both hosted reference-kind refusals. A focused independent reread must verify these semantic
repairs before the complete gate.

The focused reread exits zero and identifies one remaining blocking defect: the
claimed shared absolute Track key law did not exist. Final storage now reuses
RelativeTarget directly, admitting only ThisTrackPerformanceMix and ThisTrackPitch
for the legacy host-relative vocabulary. No duplicate ModTrackTarget, string-key
law or Mod Grid resolver remains. Other clip contexts (source channel/trim, node
slots and ThisTarget) explicitly refuse until a Mod Grid binding law exists. The
existing clip resolver and AbsoluteTarget representation are unchanged. A future
root/compiler consumer must check the host's actual track kind and availability,
including NotInstrumentTrack behavior, and use one shared target interpretation;
this local definition grants no resolution or admission authority.

The reread also identified test/record gaps. Nested nonzero underflow/overflow is
now actually tested through the full ModGridDefinition. Typed tap tests cover
concrete ChannelId and BusId at all four positions; bus 400 is synthetic and is
not claimed to be any captured root's master. Track-source-channel position is
checked separately. No V1 Master conversion has been implemented or tested.

Source inspection records the remaining V1 tap fidelity obligations explicitly:
Track taps read the referenced instrument's post-effects, pre-fader buffer. Muting
returns before refreshing that buffer, so the tap holds the last unmuted block;
the later bus mute does not silence this read. Master reads the previous block's
mix buffer after master effects and
metronome click, before master volume. The block-late reads and follower law must
be qualified against native scheduling. PostEffects versus PreFader has not yet
been given a distinct executable law in the prototype AudioTap vocabulary. Merely
storing PreFader proves neither click inclusion nor mute ordering. A conversion
therefore must qualify an exact supported signal point or refuse; no lossless V1
map is claimed from the tap shape. Source: synth_engine/src/mod_grid.rs level reads,
pertylizer/src/mod_grid_build.rs track-to-instrument resolution, and the instrument
and master process ordering in synth_engine.

All eleven targeted tests now pass. These changes keep the declared component as
locally checked authoring data and remove the invented resolution claim rather
than change any established target contract. A final focused read must verify the
shared vocabulary, revised fidelity claims and strengthened tests before the gate.

The final focused code read exits zero and accepts the decoder, shared relative
vocabulary, typed tap storage, hosted refusals and eleven tests. It finds one
remaining source-record error: the Track tap is not post-mute. Inspected
Instrument::last_output_interleaved returns effect_buffer; muted processing returns
early without refreshing it, while bus muting happens later. The corrected record
now states the held last-unmuted buffer, not silence/post-mute behavior. This does
not change code or claim a qualified converter. A final source-fact confirmation
is limited to that repaired claim; all accepted code scope reuses the completed
read. The prior post-mute statement is withdrawn rather than retained as a source
conclusion.

The final source-fact confirmation exits zero and finds no defects in the corrected
held-buffer account. It verifies the getter, early muted return, both Mod Grid
read paths and later bus mute; the code/test scope reuses the already accepted
focused read. All 27 complete gate commands pass without compiler warnings in the
private target, including evidence, workspace and mixed-feature configurations,
release-mode probe, documentation, capability coverage and Rust 1.98. All twenty-six
guarded changed Rust hashes stay unchanged after every command. The eleven new
Mod Grid tests pass in the workspace run.

The [Mod Grid definition verification record](reviews/phase-10a-mod-grid-definition-quality-results.json)
contains source/log digests, all four independent read outputs and the separate
development oracle failure. Final fast documentation/diff checks follow this
record-only update. This verifies the additive local model, not a Mod Grid root
pool, external reference/role/allocation census, shared copy traversal, descriptor
resolution, actual compiler/VM/source admission, V1 converter or renderer. Those
requirements and the other canonical field-map/catalogue/observation/Note Grid
obligations stay open for whole Phase 10A. No commit, root-field break, existing
Script format approval or whole-phase acceptance is implied.

### Mod Grid root-integration proposal frame — 2026-10-23

Prepare a complete reviewable proposal in the isolated worktree
/tmp/pertylizer-10a-root-proposal. The active worktree keeps its existing root
schema until specific approval. Add a required mod_grids pool to ProjectCandidate,
include every graph/node/edge in the global census, classify hosted definitions
through the same exhaustive walker as patch graphs, validate all retained
assignment/tap/absolute-target references, and admit associated EditorMetadata by
exact graph ownership. A TrackSourceChannel tap requires an instrument-track
role; an unbound instrument selection remains editing data, not a zero source.

Copy whole selected Mod Grids through the existing qualified copy context, with
fresh owned graph/node/edge IDs and deliberate external bindings for assignments,
taps, target owners and hosted sampler maps. Preserve all scalar/seed/scope/port
intent and relative target vocabulary. The aggregate editor copier owns layouts;
partial graph selections and missing/unused bindings fail atomically. Integrate
whole-namespace independent copy using the same materializer. No compiler, tap
signal fidelity or execution admission is inferred from canonical validation.

This proposal requires explicit approval for its Rust and persisted prototype
break: mod_grids becomes mandatory, including an explicit empty array. Existing
unversioned prototype JSON lacking it fails clearly; no default/migration/shim is
added. Keep this prototype root unversioned in the proposal because the current
STATE-0001/0002 contract assigns the native file envelope/version to Phase 10D.
Approval must explicitly cover this unversioned prototype break; it grants no
shipping reader/manifest/protocol or unrelated Script-version approval. The
proposal will be tested and independently reviewed before that approval request.

Falsifiers: a retained Mod Grid reference escapes the namespace/role/ownership
census; a Mod Grid node widens existing DSP automation/placement roles, or a Mod Grid fills a Note Grid role; editor/copy
references change target on reorder; copying omits a field or silently binds by
name/ordinal; independent copy leaves references in the old namespace; or a failed
copy advances allocation/content. Required proof includes real saved root reload,
wrong-kind/owner/missing targets, distinct remapped graph/node identities,
selected-graph external bindings, full independent copy, allocation rollback and
complete risk-selected verification. Full Phase 10A exit remains separate.

Before the independent review, the isolated proposal passed all Project tests
(including its initial five root tests and 315 document tests) and Project Clippy.
Those results describe the superseded proposal; repaired-source results follow below. The nonempty saved pool reloads without
engine/frontend snapshots, joins global graph/node/edge ownership and editor
references, rejects the old missing-pool prototype input and duplicate cross-graph
identities. Inactive references still receive kind/existence checks; wrong tap
track roles refuse, while an unbound instrument remains editing intent. The independent review found two role widenings: Mod Grid nodes were accepted by generic DSP targets/placement bindings, and Document-owned Mod Grids by Note Grid references. These findings blocked the initial proposal; their repair and focused reread are recorded below.

Selected copies require explicit source-qualified bindings even for equal ordinals
in another namespace. The serialization oracle permits only named identity fields
to change; scalar values, ports, seed strings and numeric-looking names remain
exact. Missing bindings, missing associated layouts, partial graph selections,
unused bindings and resource refusal leave destination content/allocation unchanged.
Independent copy remaps assignments, hosted sample-map refs, taps, absolute owners,
external DSP node targets and editor references into the new root namespace, preserving
relative targets and full explicit seed. Review and complete gates follow; this
still authorizes no main-worktree schema break or runtime admission.

The two blocking review findings were repaired by keeping Mod Grid nodes outside
existing generic DSP automation and placement roles, including hosted native
modules. GraphDefinition registers its own DSP nodes; the shared NodeDefinition
walker only declares ownership and retained references. Mod Grid absolute Node
targets therefore address existing patch/channel/master/return DSP nodes; Mod Grid
node targeting remains unqualified. A separate Note Grid role census rejects Mod
Grids in both pattern.note_graph and note.note_graph without weakening ordinary
GraphId identity/ownership checks. The seven focused root tests pass, including
all fourteen Mod Grid nodes across five automation/placement/absolute-target
contexts, both Note Grid reference sites, exact MissingBinding refusal and direct
layout endpoint/position checks. The first full gate was deliberately interrupted
after command 7 passed to repair the reviewed roles; its partial results do not
qualify the repaired source. A fresh complete gate and focused independent reread
were launched against the repaired proposal. No approval is inferred.

The focused independent reread accepted both role repairs and the strengthened
copy/layout tests with no code defect. It found only a stale status paragraph in
the isolated NOW.md and stale progress wording here; those record-only findings
were reported and corrected by author audit. No additional code change was made.

The repaired proposal completed all 27 repository gate commands with exit zero
and no compiler warnings, including EVD-0016, all 317 document tests, feature and
MSRV 1.98 coverage. All 34 changed Rust source hashes remained fixed after every
command. The primary worktree's 26 previously verified Rust source hashes are
unchanged. The code-only proposal delta is saved in
reviews/phase-10a-mod-grid-root-proposal.patch with baseline/proposal hashes and
review/gate logs in reviews/phase-10a-mod-grid-root-proposal-quality-results.json.
Its 13 paths are confined to synth_project_v2; git apply --check with whitespace
errors enabled passes against the current primary worktree. No root schema
change is applied there. The explicit required-field/unversioned-prototype break
approval remains pending; no existing Script version approval is implied.

### Type-qualified module parameter routing frame — 2026-10-23

The root schema walk collapses same-named parameter leaves across ModuleState's
oneOf branches. STATE-0026 needs the type discriminator as well as each key:
frequency/time/type do not name one common domain across the catalogue. Record
all exact branch/key pairs from the current project schema, with explicit
retained field addresses, named whole-capability refusal for the accepted 49
Defer kinds, and open authored-observation gaps for the four Replace kinds.
This does not replace the 1359-leaf source census or close the whole field-map
exit gate. Parameter addresses do not establish conversion, defaults, clamping,
choice decoding, key precedence or audible fidelity.

Falsifiers: any schema type or parameter lacks exactly one map entry; a retained
address fails to exist in an actual serialized NodeDefinition; a canonical
configuration field is unaccounted for; a renamed/deleted key survives as stale
coverage; or a deferred/observation entry silently becomes a successful import.
Use exact-set schema controls and mutation tests, plus Rust deserialization and
serialization of all retained configuration shapes to verify actual field
addresses. Derived fixed segment/slot roles are explicitly distinguished from
source values and globally allocated identities. The Delay time link-both alias
and Sampler sample-to-map reference require separately stated conversion work.

The acceptance stopping rule is a false target field, uncovered retained key,
incorrect role or claim that this field-address proof qualifies conversion.
Independent semantic review will inspect the final mapping and controls. No
existing Rust API or persisted document changes are authorized by this frame;
the Mod Grid and Script version proposals remain pending independently.

The type-qualified map currently covers all 75 schema branch discriminators and
559 keys: 242 retained parameter keys, ten observation-gap keys and 307 keys in
accepted deferred capabilities. The final 24 Python mutation controls and seven Rust
controls pass. The Rust controls deserialize/serialize all 22 retained type cases, verify their actual
canonical variant and field-address coverage, reject missing or extra real
configuration fields, and check fixed MSEG/matrix roles after reverse declaration
order. Project Clippy and the 50 documentation-checker unit tests pass. The
field-address qualification remains separate from conversion and whole-phase
completion. Independent semantic review and the risk-selected gates follow.

Source inspection found an additional census limitation while drafting: Script
and AudioScript descriptors add installed-program parameter declarations and
get_params emits their stored knob values, but gen_schemas instantiates default
modules without source. Its Script branches therefore list zero static keys.
The GUI patch save loop matches live descriptors to engine parameters and writes
these dynamic values into ModuleState.parameters. They are STATE-0026 values,
not source text under STATE-0029. The map now declares generated_schema_only and
records both dynamic source-pattern gaps, with existing parameter_state.values
and reserved parameter_state.history addresses in the unapproved Script draft.
This does not claim these dynamic names are enumerated or converted. The V1
schema and both pending format approvals remain unchanged.

The independent semantic review found no false target among the 242 retained
mappings. It found an alias bypass in the evidence controls: any source key could
be marked alias to evade duplicate-field ownership. The repair allows only
Delay.time, requires its exact time_left/time_right fields and their two named
value owners, and refuses relabelling that alias as independent state. Five new
Python controls include the reported tone-to-mix bypass, changed/missing alias
targets and owners, alias relabelling, and accepted scope-table count drift.
The final counts are 24 Python field-map controls, seven Rust oracle controls and
50 documentation-checker controls. Direct test-script invocation now works; the
hook checks exact failure labels. Stale counts and the ambiguous other-state
wording were reported and repaired. outside_static_keys now explicitly means
outside the static key map, regardless of whether the field is also STATE-0026.
A focused independent reread and affected evidence/documentation gates follow.

The focused reread accepted the alias repair but found a second evidence bypass:
exact pointer comparisons missed ancestor/descendant claims, so a scalar key
could target all /slots, /segments or /input_levels and hide a lost field inside
the merged leaf set. The repair rejects every ancestor/descendant overlap across
parameter addresses, generated roles and outside-static-key subtrees; exact
Delay.time aliases remain the sole declared overlap. Two further mutation
controls cover all three nested kinds and both generated/exclusion subtrees.
All 24 Python field-map controls pass, as do the unchanged seven Rust oracles
and 50 documentation-checker controls. The focused overlap reread and affected
checks follow; field-address evidence remains separate from conversion.

The focused overlap reread found no defect. The final affected evidence/docs
commands pass without warnings; the unchanged Rust fixture/map source hashes
retain the completed package fmt/Clippy/test results. The verification record is
reviews/phase-10a-module-parameter-fields-quality-results.json, including all
three review reports, command logs and current guarded input hashes. All 26
previously verified Rust sources remain unchanged; the sole added Rust path is
the field-map integration oracle. The separately reviewed Mod Grid proposal
still passes git apply --check against its original main-worktree code baseline.
No staging, commit, format approval, runtime admission or whole-phase acceptance
is inferred from this evidence.

### Canonical pattern processor-rack preparation frame — 2026-10-23

Source recheck confirms V1 TrackMode has one Polyphonic member and the existing
lowerer only matches it exhaustively. It does not justify writing an instance
allocation setting. Its explicit representation disposition remains open.

Implement an additive provisional Application preparation operation for an
ordered rack of the four existing rack processor kinds (ScaleQuantize, Chord,
Arpeggiator and Humanize). Persist it through the existing single NoteGrid model:
fresh globally allocated graph/node/edge identities, explicit note-stream links
in authored rack order and an explicit terminal. An empty authored rack creates
a named pass-through graph. Keep per-stage descriptions and graph metadata.
The operation binds the graph to a declared pattern and prepares one immutable
revision containing that binding, content and allocation state. Existing pattern
graphs are refused rather than overwritten, so this operation cannot silently
drop a graph shadowed by a legacy rack. Other NoteGrid kinds are explicit input
refusals rather than filtered or partly converted stages.

Falsifiers: stages or custom offsets are truncated to a legacy fixed capacity;
node-pool order determines processing; an unsupported stage is silently skipped;
a missing/existing-graph pattern is modified; stale/foreign preparations publish;
a refused operation advances content/allocation; or another preparation can
reuse committed identities. Use the existing snapshot-qualified preparation and
no-fail commit primitive, check caller graph capacities, and validate the full
candidate before returning. Negative tests must include exhaustion mid-allocation,
span/analysis refusal, stale and foreign bases, and competing preparations.
An actual saved/reloaded graph must retain order and drive the existing finite
native note preparation in that order after node declarations are reversed.

Acceptance stops when any stated identity, custody, preservation or order
falsifier holds, or when the operation leaves an unresolved publication contract.
Additional implementation detail for a future V1 converter or execution compiler
does not block this authoring operation and is not accepted by its tests.

This creates canonical authoring data, not a V1 importer, faithful conversion,
event-source admission or shipping operation. No V1 schema, persisted V2 field,
existing API signature, manifest or shipping dependency changes. The existing
Script and Mod Grid format proposals remain separately unapproved. An independent
uncommitted review and the complete repository gate cover this identity/revision
boundary; no whole-phase acceptance is inferred.

The additive rack preparation operation now passes nine focused tests and
Project Clippy. One preparation contains the graph, explicit chain, final output,
pattern binding and complete allocation snapshot; only the existing owner.commit
publishes it. A 48-stage rack retains all stage configs/descriptions, including
80 custom arp offsets and a full-width Humanize seed. All eight non-rack kinds
refuse at their request position; node/edge limits, missing pattern, existing
graph and invalid span fail without publication. Exhaustion after allocating a
graph and its first node preserves the owner and permits an exact empty-rack
retry. Competing, stale and foreign operations refuse; restoring content predating
the graph retains the allocation floor. A nonfirst selected pattern changes only
its new graph/binding/allocation and preserves unrelated and per-note graphs.

The finite native order oracle starts at MIDI 60: Chord(+1) then C-only quantize
returns 60, while the reverse returns 61. Relabeling node identities so chain
order is descending, reversing storage and reloading the saved root preserves 60.
This proves this saved authoring chain drives the existing bounded preparation;
it does not qualify V1 fidelity, full Note Grid compilation or source admission.
The complete gate and independent review were launched for the identity/revision
scope; their terminal results are recorded below.

The independent uncommitted review found no defect in the implementation, nine
tests or fixture. It found the absent explicit stopping rule and ambiguous
pending/completed gate wording in this frame; both record-only findings were
reported and corrected by author audit. No Rust repair was required.

V1 add_processor inserts by chain_stage rank (quantize, chord, arpeggiator,
humanize). This authoring operation preserves the caller's supplied order,
including the deliberately noncommutative Chord-before-Quantize oracle. A future
V1 adapter must audit actual saved-rack reconstruction, duplicates and shadowing
and supply the verified effective source order or refuse; this operation does
not authorize normalizing arbitrary saved input by rank or qualify that adapter.

The source audit found a separate STATE-0040/0044 Chord representation gap. V1 derives
serialization for [i8; MAX_CHORD_INTERVALS] and raw u8 count, while intervals()
returns a clamped live prefix without rewriting them. Canonical Chord holds an
all-active Vec and native preparation iterates the full vector. Neither slicing
the bank nor copying it whole is a proven lossless mapping of the two saved
values. The ledger records that source finding with a falsifier and blocks a
successful V1 conversion claim until a representation or named refusal is
verified. No model change, removal approval or existing Vec reinterpretation is
made. The canonical authoring operation remains qualified only for its supplied
V2 configs, including large authoring values, not for legacy bank/count input.

Both complete repository gate runs passed all 27 commands with no warnings:
31 changed Rust paths in the primary worktree and 39 in the isolated Mod Grid
proposal. The latter now includes the new rack operation, parameter field
controls and its fixture's explicit required empty mod_grids pool. The refreshed
root proposal patch has 14 paths against the current main-worktree baseline;
its only additional delta is that fixture field, and git apply --check passes.
The root contract and original specific approval scope are unchanged. Records
are reviews/phase-10a-note-rack-quality-results.json and the refreshed
reviews/phase-10a-mod-grid-root-proposal-quality-results.json. No patch is applied,
no format approval is inferred, and no commit or phase acceptance is claimed.

The independent source-gap review confirms the bank/count finding but identified
its missing Note Graph scope. V1 NoteModuleConfig::Processor stores the same
serialized Chord, and rack migration copies the processor into that graph pool.
The ledger now blocks a lossless conversion claim for both STATE-0040 racks and
STATE-0044 Note Graph nodes, including already-migrated graphs. This record repair
changes no model or runtime code; a focused scope reread follows.

The focused Chord scope reread found no defect. It confirms the same serialized
bank/count in both racks and graph nodes, including already-migrated racks, and
no defined direct canonical representation preserving both with the same active
subset. Both review reports and their repaired-scope conclusion are retained in
the rack and refreshed Mod Grid proposal verification records. This is a named
remaining Phase 10A requirement, not an accepted removal or model change.

### Chord bank/selection isolated proposal frame — 2026-10-23

Prepare a reviewable change in /tmp/pertylizer-10a-chord-proposal; keep the primary
model unchanged until its specific persisted/Rust API break is approved. Keep the
full ordered intervals bank and add required selection to NoteGridConfig::Chord:
All selects the complete bank, while Prefix(ChordPrefixCount) retains a raw u32
requested count and derives only min(count, bank length) as active. Raw count and
inactive bank values are never rewritten. V1's eight-value bank and every raw u8
count can map directly to the bank and Prefix without losing the inactive tail.
This representation does not qualify V1 timing, seed, source or conversion law.

All existing repository-local Chord consumers must change together: span checks,
finite preparation fan-out/work and emitted tones, occurrence ordinal checks,
exhaustive copy classification and fixtures. Existing all-active native input
must explicitly request All. Missing selection in the old unversioned prototype
fails clearly; no serde default, compatibility reader or migration is added.
The prototype remains unversioned until 10D's native envelope, an explicit part
of the required approval. No existing interval-vector meaning is silently changed.

Falsifiers: a raw prefix or inactive value changes on save/copy; an inactive tone
emits or admits a forged occurrence; an inactive tail charges active fan-out or
span; activation bypasses checked overflow or the existing fan-out ceiling;
Prefix beyond the bank emits invented tones; or old missing-selection JSON loads
successfully. Test all 256 V1 raw counts, empty/zero/large selections, strict wire
rejection, nondefault selection in central copies, finite prepared notes and
occurrence names, and activation failures. Acceptance stops on a false retention,
selection, identity, boundary or resource claim, or an unresolved contract hole.
Optional importer/compiler design detail does not accept that future consumer.

Run independent semantic review and the complete repository gate on the isolated
proposal. Also test composition with the separately reviewed required-ModGrid
root proposal, then restore the standalone Chord proposal and verify hashes.
The two approval scopes and the existing Script-version scope remain distinct.
Only after a concrete reviewed/tested patch exists will this new break be put
forward for specific approval; no approval is inferred from the overall goal.

The isolated Chord proposal has the required explicit All/Prefix selection,
retaining the complete bank and raw requested prefix. Seven new tests pass,
including all 256 V1 raw u8 counts through saved/reloaded canonical roots and
finite native preparation. Inactive extreme pitches and an 80-value tail do not
emit or charge live fan-out/work/span. Activation still triggers pitch/span or
fan-out refusal. ChordTone occurrence ordinals are checked against the active
prefix, and strum preserves original active-bank ordinals after pitch sorting.
Central selected-copy fixtures now contain an inactive nonzero bank and Prefix;
whole independent copies check both inactive-tail retention and raw count 255.
Old root/node/config JSON lacking selection fails clearly with the owning node
in the node diagnostic. Every existing local native fixture explicitly chooses
All; no default or compatibility reader was added.

### Optional group-color extension to the isolated model proposal

STATE-0031 is another demonstrated representation gap: V1 ModuleGroupState.color
is Option<HexColor>, while the primary ModuleGroup requires ProjectColor. Extend
the same isolated model proposal with required color: Option<ProjectColor>.
Explicit null preserves absence; Some preserves RGBA, including fully transparent
color as distinct from absence. Missing color still fails; no serde default,
implicit palette assignment or string-color importer is added. This is a Rust API
break and an extension of prototype values, requiring its own explicit inclusion
in the new proposal's approval scope. The prior Root and Script scopes stay distinct.

Falsifiers: None becomes an RGBA/default value; explicit transparent color becomes
None; unknown/missing/invalid fields are accepted; colored native values change
on save; or central copies lose the distinction. Validate actual serialized and
reloaded roots for None, transparent Some and nontrivial RGBA Some, plus strict
boundary failures and independent copies. Acceptance stops on a retention,
identity, presence or contract failure. This does not qualify V1 hex parsing or
UI fallback policy. The extension will receive independent review and a complete
combined gate; the earlier standalone Chord run does not qualify it.

The Chord semantic review found no blocking code defect. Its diagnostic assertions
were strengthened to require the exact owning-node context, and stale primary
versus proposal evaluator wording was corrected. The closed enum keeps the
repository's deny_unknown_fields annotation; its unit/newtype alternatives are
actually closed by the external-tag codec, which the rejection tests exercise.
The initial standalone gate was deliberately terminated during workspace tests
for the declared optional-group-color extension; those partial results do not
qualify the final combined model change. Both original proposal scopes remain
separate from the new Chord/group-color approval scope.

The optional-color extension passes actual ModuleGroup and complete-root cases
for None, transparent Some and nontrivial RGBA Some. Missing color, unknown
fields and invalid RGBA input refuse; independent central copies preserve the
three states. Existing colored constructors explicitly wrap Some. The complete
Project tests pass in /tmp/pertylizer-10a-canonical-field-fixes-project-tests-2.log.
This extends the isolated proposal to two declared model changes; a fresh full
gate and independent optional-color review follow before approval is requested.

The optional-color review found no code defect. It found a stale NOW evidence
pointer to the first compile-failing development attempt; the correct complete
Project test run is /tmp/pertylizer-10a-canonical-field-fixes-project-tests-2.log.
The isolated status is corrected to the terminal evidence and primary/proposal
scope. The failed attempt is never counted as a passing verification.

The review also exposed the full legacy color boundary: HexColor is a String,
load_groups_from_patch/group_states preserve it verbatim, and group_color uses
accent_cyan when parsing fails. Thus invalid Some text can display like None
while remaining different saved data; valid six-digit/case spellings also retain
their source text. Option<ProjectColor> models native absence/valid RGBA only.
A converter must give unparseable Some a named refusal before publication unless
an explicit representation/disposition is selected; substituting None or fallback
RGBA is unapproved data loss. Valid spelling normalization and implicit six-digit
alpha also need a qualified conversion law. No text removal, hex parsing, display
fallback or whole-field conversion acceptance is inferred from this proposal.

The focused optional-color reread confirmed the source facts and code qualification
but found the first-exit blocker still named only absence. The blocker now also
requires the invalid-Some refusal/representation and valid spelling/alpha law;
approving nullable native color does not close the complete V1 field mapping.
The isolated NOW section is consolidated around passed run 2 and completed code
reviews, with the current full gate and Root composition separately pending.
This repair changes record scope only, and receives a focused conclusion reread.

The final isolated canonical field-fixes proposal passes all 27 complete gate
commands without warnings, guarding 38 changed Rust inputs. Its composition with
the independently reviewed required-ModGrid root patch also passes all 27,
guarding 45 Rust inputs. Exact combined hashes were verified before reversing
only the Root patch; the complete standalone hash set was verified afterward.
The restored standalone proposal still accepts Root reapplication, while its
nine-path code-only delta applies cleanly to the unchanged primary code baseline.

The reviewed/tested artifacts are
reviews/phase-10a-canonical-field-fixes-proposal.patch and
reviews/phase-10a-canonical-field-fixes-proposal-quality-results.json. Approval
must specifically cover required Chord selection (including the Rust API break,
old missing-selection rejection and unversioned prototype decision) and required
nullable ModuleGroup.color (Rust API break and explicit native absence). Native
file envelopes remain 10D, no compatibility reader/default/migration is added,
and legacy invalid text/normalization is still unqualified. The existing Root and
Script-v2 approval scopes remain distinct. No primary model, commit or whole-phase
acceptance is implied by these two successful isolated runs.

### Source schema map and tuple census repair

Question: does the ownership census actually descend into declared graph maps
and tuple positions? The current walker treats patternProperties and
additionalProperties maps and prefixItems tuples as opaque leaves. That omits
NoteGraph/ModGraph node configuration fields, saved map keys and key-range ends.
The previous 1359 count describes the old traversal, not full nested coverage.
Historical evidence retains its original measured figures.

Extend the declared-path notation with {} for map values, {key} for persisted
map keys and [index] for tuple positions; [] still denotes homogeneous elements
(or an explicitly declared tuple tail). Union alternatives merge equal paths, retaining scalar alternatives even beside
containers at the same path, so this remains an ownership census, not a type-qualified conversion map or a
JSON Schema instance validator. Only explicitly declared value schemas are
expanded; implicit unconstrained extra properties are not invented as fields.

Falsifiers: a real graph-node field remains hidden; a newly inserted nested field
is not enumerated; map keys or tuple ends disappear; recursion fails to terminate;
or a more specific map-key/value ownership rule cannot win. Exercise these with
synthetic controls and mutations of the actual project schema. A traversal or
ownership failure blocks acceptance. Run the evidence documentation gate and an
independent semantic review. No persisted Rust model or approval scope changes.

Superseded first repair, before the ownership rereads: the first independent
review found a blocking ownership contradiction and two control/claim gaps, read
and reported before repair. Hosted ModuleNode.params
values and descriptor keys now route to STATE-0026 via an 84th rule. The four
ModuleState sub-concepts reading is narrowed to its patch/master/return locations;
mixed graph-node metadata maps stay STATE-0044. The 75-kind static ModuleState
parameter map does not qualify hosted ModuleNode descriptor-map conversion.

Scalar union alternatives now retain a leaf at the parent path even when another
alternative expands children there. This adds 14 actual source positions, such
as AudioTap.source = Master and Arpeggiator.rate's unit alternatives, that the
old container subtraction hid. That intermediate census was 1451 paths: 12 old opaque
paths replaced by 104 paths, with 84 rules, 65 entries and 17 outside entries.
End-to-end controls now demonstrate main() rejecting unclaimed map keys, map
values, tuple positions and scalar union alternatives; 27 ownership tests pass.
The repair changes the reviewed evidence method and ownership conclusion, so it
requires a focused independent reread and repeated affected gates. No production
model, target field mapping, format approval or phase acceptance changes.

The focused reread accepted the walker code, all 27 controls and all 1451 paths,
but caught a second ownership contradiction: widening the prefix rule did not
widen STATE-0026's Engine owner, graph dirty term or instrument/module-addressed
undo. Source verification confirms GUI ModuleNode params are graph config edits
in SharedSong, using its song revision and SetModGraph snapshot undo. Preserve
that existing STATE-0044 ownership instead of conflating it with Engine modules.
The exception is now explicit in the map explanation and both canonical routing
rows; the speculative 84th rule is removed, returning to 83 rules. No authored
value has two owners. A control pins both hosted key/value paths to STATE-0044.

The same reread found loose arithmetic wording: only two of the 14 restored
scalar alternatives lie under the old opaque map subtrees. The final wording
therefore says 12 opaque paths removed, 90 expanded map/tuple paths added and
14 scalar alternatives restored, rather than implying all 104 are descendants
of the 12. Current counts remain 1451 paths, 83 rules, 65 entries, 17 outside.
Only the ownership explanation/routing, its control and count wording change;
the independently accepted walker source stays frozen. A focused ownership-only
reread verifies this conclusion, with affected controls and evidence gate repeated.

The ownership-only reread confirms hosted STATE-0044 ownership, the canonical
configuration target, its control and the 83-rule arithmetic. It finds the older
STATE-0026 row also omitted master/return undo and dirty tracking. Source tracing
now distinguishes instrument SharedGraph parameters (graph revision,
SetModuleParameter) from EngineState master/return effect snapshots (global
fingerprint, SetChainEffectParameter). EffectChain::set_param emits
SetEffectParameter with instrument_id None for master and
SetReturnEffectParameter for return chains. Command publication updates the
same snapshots project_apply::build_effect_states serializes and
global_fingerprint hashes. Both GUI undo actions share the 600 ms merge window.
These source claims are checked against code, not inferred from action names.

STATE-0026's owner/mirror/dirty/undo cells and the comparison paragraph now state
both paths. The prior 84-rule attempt is explicitly marked superseded, and the
90 expansion paths versus 14 scalar alternatives wording is made unambiguous.
The previously accepted walker, controls, hosted owner and canonical routes do
not change. A focused final register-cell reread checks this remaining factual
repair; affected documentation/evidence checks repeat. No source behavior changes.

The final register-cell reread finds no blocking defects and confirms both source
owners, dirty terms, undo paths and the shared 600 ms merge window. Its optional
NOW arithmetic wording is clarified to say 14 scalar-alternative paths are added;
this changes neither method nor count. The refreshed verification record is
reviews/phase-10a-source-census-quality-results.json. It preserves the superseded
initial attempt, records all bounded review findings/repairs, final source hashes,
12 removed and 104 added paths, and terminal passing affected checks. All 31
changed Rust paths/hashes still match the prior complete gate. No format/model
approval, V1 conversion acceptance or Phase 10A exit checkbox is implied.

### Saved Note/Mod graph field-address evidence

Question: which exact existing canonical fields can receive the 104 declared
STATE-0044 source paths? The ownership prefix alone cannot answer it. Build an
exact source-path register with either checked serialized field addresses or a
named unresolved mapping. Each address is relative to a named serialized Rust
component case, never a graph declaration index. Homogeneous source elements use
array wildcards; literal indices are allowed only for fixed RGBA channel roles.

Falsifiers: a source path is missing/extra; an address names the wrong component
kind, a container or a nonexistent field; an array maps only its first element;
a gap becomes an implicit removal or successful import; or the map claims runtime,
root integration, value conversion, default reconstruction or fidelity from a
field's existence. Mutation controls must demonstrate source-coverage and target
failures. Actual Rust serialization checks the addresses; independent semantic
review checks that the addresses mean what the source values describe.

The primary Chord bank/count gap and unapproved alternative stay explicit. Mod
Grid addresses refer to the existing standalone definition, not an approved root
pool or compiled execution. Legacy target resolution, dormant note-input ordinals
and master-tap timing require explicit findings rather than an invented key law.
A missing/false address or uncontrolled coverage claim blocks acceptance; optional
implementation detail does not. Use the evidence documentation gate, targeted
Project fmt/Clippy/tests and an independent semantic read. No persisted model,
Rust API, feature, production consumer or approved removal changes in this scope.

The register now enumerates all 104 STATE-0044 paths: 89 addressed paths and 15
named gaps. Its initial 21 Python tests (20 mutation controls), 51 documentation controls,
workspace formatting check and Project Clippy pass without warnings. Three Rust
oracle tests serialize actual canonical component types, then check all declared
leaf/unit pointers, reject nonexistent/container/component targets, and demonstrate
that array wildcards visit a malformed tail rather than only the first element.

Source inspection confirms NoteConnection.to_input is a serialized defaulted u8,
and stream-edge validation ignores it; value/gate validation checks its ordinal
against the destination's inputs. Native NoteInput has Notes or Control(PortKey).
The map therefore does not disguise dormant-ordinal loss as a port rename. It also
keeps hosted descriptor conversion separate from the ModuleState static-key map,
and does not invent a global/module/track target resolver or a Master tap position.
These are explicit unresolved relationships, not accepted removals.

The first independent semantic read checked all 89 initial addresses against the
actual Rust types and found them correct. It found four nonblocking defects:
duplicate target ownership was not controlled; Mod Module port strings omitted
their descriptor dependency; the MIDI selector constraint misdescribed the source
encoding/clamping; and target-only tap position was not explicitly reserved. It
also corrected the test count to 21 tests including one positive agreement case.
Findings were read and reported before repair. The initial Main/Root/field-fixes
27-command runs pass, but their evidence-method snapshots precede these repairs.

The repair normalizes case variants to one logical component for ownership and
permits only the exact two node-key/description-key identity joins. Note/Mod layout
witnesses are separate, and neither source may claim fields whose construction
law is unresolved. Source scalar paths cannot claim vector wildcards. Python
controls and Rust mutations exercise these failures. A unique same-shaped field
permutation still requires semantic review; no automatic meaning proof is claimed.

Source verification shows MidiCcState::get clamps a saved zero-based channel to
15, while native MidiChannel is 1..16. V1 raw values 16..255 are defined stored
input, not invalid source values. The selector therefore moves from the address
set into its own explicit mapping gap: intermediate counts are 104 paths, 88 addressed,
16 gaps. The two native selector positions remain checked under an unqualified
target law. No lossy normalization, refusal policy or model change is selected.
The register also reserves target-only tap position, note input/terminal,
edge/layout identities/references and alpha, and states that hosted Module ports
depend on the unresolved descriptor mapping. Five Rust oracle tests and 30 Python
tests now pass; affected gates and a focused method/conclusion reread follow.

The focused reread confirmed the 88 then-current addresses, but found a nested
witness alias escape, unreserved definition/target subtrees, missing layout
construction fields and an omitted pre-existing Phase 9 MIDI refusal. Findings
were read/reported before repair. Metadata-node config and graph/layout component
collections now delegate to separately typed cases; direct address entry is
refused. Inverse witness coverage requires every nondelegated leaf to be claimed
or reserved. Typed subtree reservations cover hosted definitions and target
resolution; groups/viewport and empty-list construction are explicit. The Phase 9
MidiCcSelector::from_saved refusal is recorded as an existing runtime policy,
without claiming it decides canonical storage or silently replacing that policy.

Author source audit additionally found three analogous stored-range mismatches:
Arpeggiator.octaves is saved raw u8 and clamped at use; NoteDelay saves full
Duration and raw repeats, while live lookback/count are bounded. Primary native
storage restricts octaves to 1..4, delay to 7680 and repeats to 16. These three
source rows become explicit storage-range gaps; their typical-value native field
positions remain reserved/witnessed. Current counts are 104 paths, 85 addressed,
19 gaps. No source value is reclassified as invalid or silently normalized.

The isolated selection proposal's test consumer declares its new selection slot
as an unqualified extension target, alongside the required All fixture field;
this does not map source count or approve the model. Primary code has no such
extension. Seven Rust oracle tests now pass, including nested-witness bypass,
unresolved subtree and omitted target-leaf failures. These method/conclusion
repairs require a focused reread and repeated affected gates.

The final focused read finds no blocking defects in the method, reservations,
range/MIDI conclusions or inverse coverage. It independently accounts for all 38
component cases, 19 gaps and the 15 target laws. It confirms the two proposal-only
consumer adaptations do not qualify source count or approve the model. Two minor
record findings are repaired by author audit: the reservation list now explicitly
names octave/delay-tick positions, and the earlier 88/16 count is labelled
intermediate. Neither repair changes method, conclusion or source code; no broad
rereview is required. Final full gates, proposal alignment/restoration and final
document/diff checks are recorded before delivery.

The final Main, Root and field-fixes snapshots pass all 27 complete repository
gate commands without warnings, guarding respectively 32/40/39 Rust inputs plus
eleven checker/schema/evidence inputs after every command. The combined snapshot
passes the same full gate with 46 Rust inputs. Its exact hashes are checked before
reversing only the Root patch; standalone 39-Rust hashes and path set are restored,
and Root reapplication passes. No partial/failed run qualifies these final inputs.

reviews/phase-10a-note-mod-graph-fields-quality-results.json records this proof.
The existing proposal records now reference the final source snapshots and logs.
Root's 14-path code delta remains byte-identical. The field-fixes patch grows from
nine to ten paths solely to adapt the new oracle's Chord fixture and explicitly
reserve its proposal-only selection field; no source-count mapping follows. Its
new delta applies to Main and the original model approval scopes stay pending.
A record-assembly helper initially tried hashing a legitimately absent baseline
file in Root's added-path manifest. The helper was repaired to check expected
absence; the original patch was restored before a clean rerun, preventing duplicate
appends. That failed assembly is not a gate or a passing validation result.
Final record/link/diff checks complete the documentation-only delivery update.

### Remaining project-source field routes

Question: which current canonical fields, approved omissions or explicit gaps
cover the 231 declared source paths outside STATE-0026 and STATE-0044? A complete
source register must not treat the existing 65 ownership rows as field proof.
Build an exact path register with typed component addresses, bounded references
to the existing module/graph evidence, accepted omission authorities or named gaps.
Delegating a legacy rack field must retain the graph map's current gap status and
must not qualify rack ordering, conversion or saved-source admission.

Falsifiers: a source path is missing/extra; a raw ID, field discriminator or array
index is silently reused as native identity; a removal has no accepted authority;
a delegated gap becomes a mapped value; an address enters another component's
subtree or names an unclaimed target; or field existence is presented as value,
default, identity-conversion, runtime or first-exit acceptance. Typed Rust
serialization and negative controls verify the address surface; an independent
semantic read verifies the field meaning and omission authorities. Same-shaped
semantic permutations remain a review obligation, not a claimed automatic proof.

Source and native domains must be inspected while mapping; invalid assumptions
about defaults, colors, ranges, legacy targets or allocation floors become gaps,
not hidden normalization. No pending model approval is inferred. Use the evidence
and documentation controls, relevant Rust verification and the complete gate for
the cumulative cross-package work before delivery. False claims or a contract
hole block acceptance; optional implementation detail does not.

The remaining-source register explicitly accounts for 231 paths: 161 projected
component addresses, ten accepted omissions, 21 processor-field references,
three module-variant routes and 36 named gaps. The source partition now totals
1451 = 1116 merged module-parameter paths + 104 graph paths + 231 other paths.
It is still generated-schema-only evidence, not every actual saved value or an
executable migration. Dynamic Script descriptors and outside-schema sample/bundle
carriers are not manufactured into the schema proof.

Actual typed serialization supplies every projected address, including a real
ProjectCandidate default-glide field, both MIDI selector shapes, optional note
components and distinct mix/send/metadata owners. Unprojected component fields
are not a complete target-coverage claim. Three Rust controls exercise the address
surface, duplicate/projection entry and vector-tail/empty-witness/coverage loss.
The first development attempts exposed an incorrectly encoded TuningSelection
fixture and a case-variant ownership key mismatch; both were corrected before the
passing oracle run. These failed development attempts never qualify the result.
The original 24 Python controls and documentation-gate failure hooks pass initially.


The independent semantic read found two blocking record defects: automation point
addresses bypassed owner-dependent target dispatch, and the required V1 track
instrument binding was described as optional. Before repairs, all findings were
reported. The register now keeps all thirteen automation target/point paths in
an owner-dispatch gap: Track(None) has relative native candidates, while fixed
objects still require a binding/repeating-time law; no ClipTick/SongTick choice
is inferred for the shared source path. Required V1 instrument IDs map toward
native Some only after resolution; default 0 is a real identity and dangling
references need an explicit diagnostic, not silent None or a dummy.

The same read identified focus 0's ambiguous absence/real-ID encoding and the
loader's first-instrument fallback, now a named unresolved gap. Master/return
ordered effects arrays need explicit effect_order reconstruction independently
of node identity. Cross-graph patch groups need a partition/grouping or refusal
law after patch/channel splitting; one GraphLayout cannot own both graphs. Both
native MIDI shapes are witnessed, while their source value translation remains
unqualified. These corrections yield 161 addresses and 36 gaps, plus the unchanged
ten omissions, 21 graph routes and three module routes. Three new controls stop
automation-point and focus promotion and the false all-fixed Track label. Removed
point/focus projections no longer imply those unresolved source routes. The
initial four full gate runs predate this repair and do not qualify its final
inputs; affected checks and a focused semantic reread follow.


The focused reread accepts all six semantic repairs; its remaining blocking item
was a stale 31-gap count in the register's prose limit. That prose now says
"Named gaps" without duplicating a mutable count. The initial control count is
restored to 24, with three additional controls yielding the final 27. These are
record corrections, not a change to field routes, data, proof method or model.
Unused allowed-case entries identified by the reader remain harmless: mandatory
gap dispatch prevents those source paths from becoming addresses, and the actual
Rust witness set excludes them. The reader did not require another focused read
for these record repairs; author audit and affected checks verify them.

All four final full gates pass 27/27 without warnings: Main 33, Root 41,
field-fixes 40 and combined 47 changed Rust files, plus fourteen guarded evidence
inputs each. The composition is reversed and exact standalone hashes/path set
are restored before record assembly. Both code-only patch deltas remain unchanged
at 14 and ten paths and apply-check in either order. The subsequent limit-text
correction is recorded separately from those full-gate evidence hashes, with no
field-row change and with affected documentation/checker/Rust projection checks.
No full gate from before a semantic repair qualifies that repair. The new record
is reviews/phase-10a-project-source-fields-quality-results.json. No phase exit,
V1 converter, root publication or pending model-break approval follows from this
component-projection/source-partition evidence.

### Requested arpeggiator octaves: isolated model proposal

Question: can the canonical arpeggiator retain all 256 V1 saved u8 octave requests
while preserving the existing effective 1..4 playback law? V1's ordered/chord and
custom evaluators both compute octaves.clamp(1, 4); the current canonical
ArpOctaves rejects 0 and 5..255 before storage. Retention must not replace the
requested value with its derived effective count.

Prepare an isolated proposal: Arpeggiator.octaves becomes ArpOctaveRequest, a
private-field u8 newtype with explicit requested() and effective() accessors.
ArpOctaves remains the bounded effective count. Only execution calls effective();
serialization, root reload, rack authoring and central owned copy retain the raw
request. Existing encoded 1..4 values keep their shape and behavior. The numeric
storage domain widens; the Rust field type breaks. Neither change is applied to
the main worktree without specific user approval. No default, legacy alias,
migration, unsafe, dependency, source identity or native envelope is introduced.
The prototype encoding remains unversioned; its existing valid values retain
the same meaning, while older readers clearly reject newly admitted outliers.
Native file-envelope/version work stays in 10D.

Falsifiers: any u8 request fails exact save/reload/root/copy retention; execution
uses the raw count or changes notes, articulation or occurrence identity compared
with the corresponding 1..4 native baseline; an invalid primitive enters the
newtype; or the proposal is described as full V1 arpeggiator/source fidelity.
Exercise all 256 requests, all eight modes, velocity modes, native clock contexts,
root/owned copy and strict numeric decoding. The broader source conversion,
held-note semantics, raw delay domains, dormant edge input and MIDI selector
still need their own law. Scope the independent read to this final code delta
and evidence, against the unchanged baseline. False retention/execution claims
or contract holes block acceptance; optional implementation detail does not.


The independent reader accepts the four-path code delta without blocking defects.
It confirms both V1 octave evaluators clamp 1..4, the unique effective() call at
the native execution boundary, strict request decoding and the unchanged
exhaustive copy classifier. Three non-blocking observations remain explicit:
the field registers must be aligned when landing, execution comparisons share
native baselines constrained separately by scalar/absolute tests, and the
all-request copy fixture contains one graph and exercises independent copy.

Landing obligation after specific approval: deliberately update the primary
note-mod-graph-fields.json octave storage-limit reason, its
stored_note_parameter_range classification/control in check_note_mod_graph_fields.py
and test_check_note_mod_graph_fields.py, and the primary wording in the ownership
ledger. Retain any unqualified V1 conversion/source-fidelity obligation. This
is a prerequisite to claiming that storage gap resolved, not implicit acceptance
of the model or an upgrade of the current source map.

Six new tests pass. All 256 requests survive config/root save and reload, rack
preparation/publication and independent owned copy. The eight-mode tick corpus
compares 2048 request executions to the native 1..4 baselines; another 288 contexts
cover six endpoint requests, eight modes, three velocity modes and named/physical
clocks with gate, swing, legato and continuous phase. Equality includes note
articulation, occurrences and work, not merely pitch. No V1 importer or full
held-note/runtime fidelity is claimed.

Development failures do not qualify results: the initial exploratory command
mistakenly selected the primary private target and failed a must-use publication
warning. Passing checks use a fresh dedicated proposal target. A 0.2 float fixture
was replaced with exact 0.25 after full JSON comparison exposed rounding. Longer
clock windows exceeded the existing 100000 test work cap; both compared candidates
now use the same explicit 1000000 test cap, with no production budget change.
The first patch assembly also exposed EOF test-insertion overlap with a parent
proposal; moving the new tests beside the existing arpeggiator tests makes the
four-path patch apply cleanly to Main and both parent proposals.

Standalone and Root-plus-Chord/color composition pass all 27 repository commands
without warnings, including MSRV 1.98, freezing 36/49 Rust and fourteen evidence
inputs through each command. The composed snapshot is checked before reversing
only the two parent patches; standalone hashes/path set are restored. Parent
code patches remain byte-identical and their original independent reviews apply
to unchanged content. The new record is
reviews/phase-10a-arp-octave-request-proposal-quality-results.json. No primary
model change, pending approval, source-map promotion or Phase 10A exit follows
from this isolated preparation.

### Delay retention and per-node semantic audit

Question: which V1 Delay request values and node semantics can the primary model retain, and which
direct-fidelity claims would be false? This precedes a model change. Source spacing is Duration(u32)
and repeats is u8; primary DelayTicks accepts <=7680 and DelayRepeats <=16. Existing valid in-domain
configurations already differ at the node level; widening the types alone cannot settle that.

Run both real implementations on a controlled authored impulse: local onset 0, pitch 60 and duration
960. Primary cases use velocity 1 and feedback 1. Use one active Delay, no note-scope binding, other
processors, ornaments, expressions, probability or controls. A mandatory d=100/r=2 positive control
must emit three notes on both sides, proving neither graph is inert or bypassed. Check exact graph
output/topology and the single source in each fixture. V1 bake_counted allocates its full lookback
pool internally; assert every reported drop count is zero. Native preparation must succeed under
explicit graph/source/material/work limits and bind the single node as output. These controls do not
qualify nested lookback depth, scratch-buffer overflow or multi-source capacity.

Use an explicit common half-open local-onset window [0,W). Pin the native pattern length to W,
placement start to zero, no override and Clip loop mode. V1's bake length is exactly W, not a
freeze-derived tail or live-loop range. For kernel rows, W contains every candidate native echo
onset and the source onsets relevant to the isolated limit. Retention-only rows declare no
observation window or velocity test. Assert no native material is excluded by the observation
window. Do not claim freeze, live looping, boundary carry-over, negative lead-ins or final audio
behavior. Convert both local tick types relative to the independently verified dry onset, and
compare sorted multisets of onset, duration, pitch and velocity. The projection preserves duration
and overlap observations but does not qualify V1/V2 same-pitch release ownership or audible overlap
behavior.

Primary cases include dry/zero-spacing/no-repeat controls, d=7680/r=2 with W=15361, and interior
cap-crossing cases d=481/r=16 and d=1000/r=8. Feedback 1 separates the per-probe reach cap from gain
cutoff and multiplication rounding. The repeat-16 clamp is a separate source dimension. Integer
outliers first round-trip through actual V1 serde. Windowed kernel rows also execute there; the
full-u32 spacing row is retention/refusal only. Then observe native type/decoder rejection with
explicit fixture field names delay_ticks -> delay. That fixture is not a production converter or
qualified import law. Do not forge invalid native data.

Secondary observations distinguish the actual gain cutoff from output velocity: with input velocity
0.5 and feedback 0.5, V1's sixth echo is below 1/127 in output velocity but retained because its
gain is 1/64. Also observe feedback zero and a non-binary feedback value. V1 powi and native running
products are distinct operations; exact binary cases cannot qualify general decay. No existing
native consumer is claimed to reconcile these per-node differences. Native material deliberately
retains full tails and zero-velocity echoes, as its existing nested-delay test requires. These
results are not audible regressions, not a later generic velocity/window filter, and not approval to
persist runtime buffer limits or alter valid native output.

Defaults and parsing are explicit observations: V1 serde defaults missing fields to 480/3/0.6;
native fields remain required. NormalizedValue currently uses serde(from=f32) and From<f32> calls
new(), clamping finite outliers to [0,1]. The prior NoteDelay comment calling it transparent was
stale and is corrected. Observe that parser law rather than claiming decoded V1 feedback retains
outliers; there is no raw JSON lexeme preservation or production default-reconstruction claim. The
direct native decoder still rejects out-of-domain feedback. Integer request retention, parser
normalization and node execution must be reported separately.

Falsifiers: mismatched impulses, inert/bypassed nodes, cropping, drops, unavailable lookback or
native budget account for a difference; normalization is hidden; gain cutoff becomes an
output-velocity filter; per-node reach becomes a pattern window; raw literals become decoded-source
values; or the corpus is presented as complete conversion/playback/storage coverage. False
conclusions or contract holes block acceptance. Before selecting a raw-request model, resolve the
coupled spacing/repeat/gain laws and their occurrence/random identities, default reconstruction,
rounding, overlap, depth and boundary dispositions. No existing native semantic break or prior
pending model break is approved by this audit.

The first independent consultation identified missing positive controls, duration and
multiset/window alignment, gain-versus-output-velocity confusion, source scope limitations and
general feedback rounding. Findings were reported before repair. Its feedback-storage observation is
corrected against the current NormalizedValue serde/from implementation. The revised frame is
independently checked before building the harness or selecting a model.

The focused design reread confirms the gain/reach counterexamples and current NormalizedValue
parsing, and identifies six remaining harness controls. Findings were reported before
implementation. The final artifact will implement and be independently reviewed for these controls;
this is not acceptance of a raw-request model or a claim that any future filtering stage exists.

All cases share the same source/native fixture builders, varying only explicit parameters and the
declared observation extent. Both builders verify their one source, active single-node spine and
node output; a matching positive d=100/r=2 control uses those same builders. Every V1 decode checks
raw spacing/repeats and feedback bits against intended decoded inputs, so ignored/misspelled keys
cannot masquerade as retention. Native failures must match the direct typed range error and value
for DelayTicks or DelayRepeats, or the normalized-unit error; unknown fields and missing fields are
separate parser controls, never range evidence.

The gain-cutoff rows fix d=100, r=8 and feedback 0.5, paired at input velocities 1 and 0.5. Thus
echo 7 is possible under count/reach, and the same source onset set proves the cutoff is independent
of input velocity. The non-binary row fixes d=100, r=12 and feedback to the same decoded binary32
value on both sides. Both feedback and input-velocity bits must match before execution. Exact binary
rows compare velocity bits on matching onsets; the non-binary row records bits without requiring
equality or a particular ULP difference. Sorting uses onset, pitch, duration and total_cmp for
velocity; none of these floats is an entity key.

The native [0,W) check is solely a harness observation filter. Pattern length and placement pins
describe the fixture but do not enforce a native material window or stand in for future Clip
behavior. No native record may be discarded by the filter; an independently verified dry onset
anchors local tick conversion on both sides. V1 bake_counted really walks 0..W, with W large enough
for all tested native echo onsets. These are different execution interfaces; the audit observes a
bounded projection and never claims same-stage playback equivalence.

For non-binary observations, record rustc -vV, host target and the test profile (opt-level 1
inherited from profile.dev here). powi precision is unspecified in the installed Rust documentation;
results describe that build, not a universal rounding contract or a reference result for every
toolchain/release profile. The final independent uncommitted read covers the implemented controls
and this repaired frame together, as permitted by the one-review-per-scope rule.

The first uncommitted review confirms decoded values, active builders, gain cutoff, bit-matched
non-binary input and parser controls, but finds aliased measurements: spacing 480 made repeat 16,
reach 7680 and the bake end coincide. The source-repeat rows and full-u8 sweep now use spacing 100
and W=7681; echo 17 would be at 1700, inside both reach and bake. Thus its absence can observe the
repeat clamp alone. The spacing 7681 row uses W=7682, including its first candidate echo. The
full-u32 spacing row is explicitly retention-only: it performs no cropped kernel probe, claims no
execution observation and still checks serde retention/native refusal. These findings were reported
before repair; the earlier 27-command Main run and captured traces do not qualify the repaired
inputs.

The same read found a stale Ratchet cross-reference to the old serde-transparent comment; both
defensive-clamp comments now match actual From<f32> parsing, with no executable change. The new
dev-only legacy oracle edge is pinned to its exact manifest declaration/table and direct literal
import in the audit. A resolved all-target/all-feature normal/build tree check forbids shipping
authoring from reaching V1. The literal source scan does not claim complete indirect test-module
reachability. A focused independent reread covers these boundary/method repairs and the affected
complete repository gates are rerun before acceptance.

The focused reread accepts all repaired semantic claims. Its remaining low-risk controls are now
explicit: the resolved Cargo tree must positively contain the Project root, synth_core and
synth_script before absence of V1 can pass. The current frame limits execution/window statements to
kernel rows. A retention-only row has no window, velocity or exact-bit-check fields: these are
required only inside the closed kernel context, preventing unused values from looking observed. No
node law or model choice changes with these controls. Focused final verification covers this
boundary/control cleanup; prior passing logs keep their exact inputs.

The final bounded read accepts the semantic cleanups, positive Cargo-tree output checks and
kernel-only context schema. Its remaining evidence request is satisfied by a new boundary run and
the final complete gates. Editorial spacing/line wrapping uses author audit; no further semantic
scope changed. The first failed compile used two private import paths and an unused import; public
paths were corrected before five passing tests. Earlier aliased/cropped traces are superseded and
never qualify the repaired method.

The final 27-command repository gates pass without warnings: Main 36, Arp 39 and combined 52 Rust
inputs, with 29 manifest/config/schema/checker/fixture/semantic inputs frozen after each command.
The combined source is verified before reversing Chord/color then Root, restoring exact Arp 39
hashes/path set. Model patches retain their original bytes and approval scopes. The Arp record now
uses the refreshed standalone/composed snapshots; Root/color records keep their exact earlier
private snapshots and link the new common-audit/all-proposal composition evidence.

A first concurrent Main run failed the unchanged mixed_source_bridge continuous cadence test at
callback 51 with Unprepared(ready 12992, required 13248). The exact command passes in isolation (120
passed, two ignored), without a runtime change; the cause is not claimed. Final full runs are
serialized across worktrees and must pass. No failed, partial or superseded run qualifies final
inputs.

The new artifact is reviews/phase-10a-delay-semantic-audit-quality-results.json. It embeds the 16
actual rows, compiler/profile context, design consultations, uncommitted review/rereads, targeted
logs and exact hashes. Fifteen rows observe kernels; one full-u32 row observes only serde retention
and native refusal. The field-name projection remains a test fixture, not an importer. All five
audit tests, the positive dev-dependency boundary control and 52 documentation controls pass. No
source-map promotion, model policy, pending approval or phase exit follows.

### Headless ProjectDocument serialization exit audit

Requirement: serializing ProjectDocument requires no GUI or engine snapshot.
Audit this exact last exit criterion without treating it as the whole phase,
the sole-authority migration, a complete field catalogue or native file delivery.
Current root/candidate declarations and their transitive authored types must be
read, not inferred from a test name or from one empty JSON root.

Constructive witness: a standalone, non-published Cargo fixture outside the main
workspace member set depends normally on synth_project_v2 and its domain/Serde
requirements only. Its resolved dependency graph must positively contain the
fixture, Project, Core and Script, and exclude the application, both engines,
sequencer, GUI/audio-device/runtime libraries. Check all dependency kinds and
targets/features for that fixture, not a workspace graph that activates Project's
dev oracles. It must build and execute with normal dependency resolution; a
unit-test binary that already links an engine is not the independence proof.
The main boundary test invokes it with a dedicated Cargo target directory.

The consumer constructs and validates an authored root from plain values and
canonical asset bytes. Include a referenced PCM asset, explicit tuning data,
native graph configuration and retained uncompileable Script text, so bytecode,
frequency tables and audio buffers cannot stand in for missing authoring data.
Drop the validating asset bank before serializing the captured ProjectDocument.
Verify deterministic repeated serialization, retained Script/asset/tuning intent
and successful later candidate reconstruction with an independently rebuilt
canonical asset bank. Do not create an engine, VM, device, GUI, live revision
owner or engine snapshot. Audit custom serializers and opaque wrapper fields;
a dependency graph alone would not exclude a hidden Mutex or skipped cache.

Falsifiers: the standalone fixture activates engine or frontend dependencies;
constructing/serializing the root needs a snapshot or compilation; a custom
serializer queries mutable/global runtime state; the document holds runtime
objects behind an apparently plain field; the fixture only covers an empty
root while claiming the type closure; or this ability is called native-file,
missing-field, approved-model or whole-phase acceptance. The model has known
unimplemented/isolated sections. State which current and isolated root shapes
were checked; do not claim absent content is serialized or silently mark other
exit requirements complete.

An independent semantic read of the final type audit, consumer and evidence
must assess whether this criterion itself is proven at the required scope. If
unfinished/pending model boundaries leave that claim unproven, leave its checkbox
open rather than weaken the criterion. Run the complete repository gate plus
the standalone consumer checks before any exit acceptance. No pending schema/API
approval is inferred, and no native file or shipping consumer is introduced.


The initial independent read blocks acceptance on cold-cache graph resolution
and an omitted serde-with path. Graph queries now permit locked Cargo downloads
before the offline consumer build. Seven custom paths include the pure macro
name encoder; a non-null velocity source exercises it. Reconstructed documents
must serialize to identical bytes, not just PartialEq. The record names empty
root families, Script parameter/binding state and null destinations explicitly.
Fixture Clippy/MSRV checks are explicit in CI and the local complete gate; its
local target is ignored. A focused independent reread must assess these repairs
and the unchanged named criterion before any checkbox changes.


The focused reread finds the new CI commands absent from the documented complete
gate and a source scan that still traverses nested target directories. Add the
two explicit standalone commands to the shared instruction file, exclude target
directories from rust_sources, and guard that instruction file in final runs.
The prior final-main2 sequence is superseded; final qualification follows a clean
focused reread of the completed repair, then all three complete gates. Mseg's
pure checked struct conversion is named accurately rather than called primitive.


The final focused read finds no blocking defect in this criterion. Its minor
command discrepancy is repaired by running the literal standalone gate commands;
CI directs their output outside crates/. The boundary-scan wording is narrowed,
its existing any-depth target-name exclusion is explicit, and the final runner
also freezes the five audit/status/ownership/master-plan documents. Acceptance
still requires final clean Main3, Arp3 and combined3 runs. Any later acceptance
record or checkbox edit repeats the fast documentation gate and records its
final document hashes. No further broad review is required for editorial repairs.


Final qualification: Main3, Arp3 and combined3 each pass all 29 commands without
warnings/errors, freezing 37/40/53 changed Rust inputs and 39 other inputs.
The final independent read permits acceptance of the unchanged serialization
criterion after these gates. Both patch orders produce identical combined code;
standalone Arp is restored exactly and all model patches remain unchanged.
Only the last Phase10A exit checkbox is checked. Seven others remain open; no
pending schema/API approval, native-file delivery or whole-phase acceptance is
inferred. The acceptance/status records receive the fast documentation gate
again with final document hashes in the new serialization verification record.

### Automation-only track exit audit

Requirement: an automation-only track requires no dummy instrument, channel
strip or meter. The existing model has a separate AutomationTrack with exactly
id, metadata, enabled, optional target and owned automation lanes. Validate the
actual no-audio-object case with authored points and both absolute and relative
control intent; a lane with no points or a serialized field-name search is not
enough to establish the whole requirement.

Falsifiers: root validation/reload/publication creates or demands an instrument,
channel or meter; an optional unbound target is guessed from another entity;
automation placement needs an instrument track; audio-source-relative resolution
fabricates a source; unknown audio/runtime fields are accepted; or the evidence
claims parameter dispatch/rendering from semantic target resolution. The normal
consumer must retain track/lane/placement IDs, curves and points through reload
and target/enable changes. A missing concrete target must fail specifically;
permitted absence must remain explicit. No production/schema/API break is needed.

The independent read must judge the exact named Phase10A criterion against the
actual type/validation/publication closure, not redefine it around a convenient
empty fixture. Saved engine control dispatch, parameter availability and runtime
admission are separate incomplete work; this audit cannot silently qualify them.
Keep the checkbox open until the final semantic review and complete gate pass.


The independent read finds no blocking defect and permits this exact criterion
after the complete gate passes. Three documentary scope notes are added without
changing the reviewed conclusion: track-owned relative lanes currently have no
resolver, observation shapes remain an open modelling gap requiring a future
recheck, and positive target coverage is the master bus only. Clip resolution,
track intent storage and engine dispatch are kept explicit. No production or
model behavior changes follow from the review.


Final qualification: Main passes all 29 complete-repository commands without
warnings/errors, freezing 38 changed Rust and 40 other inputs. Standalone Arp
and all proposals combined pass six targeted normal-consumer/boundary/Clippy/MSRV
and documentation commands each, freezing 41/54 Rust and the same 40 inputs.
These are not claimed as new complete proposal gates; all existing Rust except
two test files is identical to their earlier full-gate snapshots, with only the
new test module added. Both model-patch orders agree and standalone Arp is
restored exactly. All model patches remain unchanged and pending approval.

The independent reader accepts this exact criterion after the full Main gate.
The automation-only exit is checked; six other exits remain open. The existing
serialization audit is clarified to distinguish its original two owner-free
witnesses from the separate automation lifecycle module's Application owner.
No serialization behavior or type-closure conclusion changes. Final acceptance
and status records receive the fast documentation gate again with final hashes.

### Sample mapping and authored tuning exit audit

Audit the exact sample-zone growth and authored tuning round-trip exit criteria.
Construct a captured root with sampler-bearing instrument patches, owned channels,
two distinct authored tunings, project-default and explicit per-instance selection,
and persisted editor layouts. Start from a real referenced one-zone PCM asset;
add a second key or velocity zone without changing the instrument/patch/channel
or editor model. Preserve map identity and original zone identity. Check boundary
selection, authored overlap order, root reload and revision publication.

Falsifiers: adding a zone needs a new sampler/voice-authoring/schema/editor type;
existing sampler references or editor identities change; a map selects by an
unrelated pool position; authored tuning selectors follow name/vector order;
reload replaces scale/mapping/provenance with a prepared table; or an unsupported
multi-zone map is claimed playable. Discard derived frequency tables before
round-trip and rebuild them only from the retained authored definition. Reject
prepared-cache fields and missing tuning entities explicitly.

Inspect the actual Sound Core map/zone/player types and the frontend boundary.
The engine's current named MapBeyondOneZone refusal and the absence of a native
V2 GUI consumer must be stated, not hidden behind a serde-only witness. If the
full sampler criterion needs an implementation this evidence does not provide,
leave it open; do not weaken the criterion to get another checkmark. The tuning
criterion can be judged independently. No schema/API break or shipping consumer
is introduced. Final acceptance needs the independent semantic read and complete
repository gate; other phase obligations and pending approvals remain binding.


Independent findings: the sampler exit is not proven, irrespective of green
gates. Project storage/EditorMetadata preservation does not exercise runtime
voices or an active GUI consumer. PreparedNode embeds one zone, NodeState lacks
selected-zone state, the trigger carries only ONE, and root-frequency binding
is one-zone-specific. A concrete implementation or design proof across those
boundaries is required. The test is renamed to instrument/editor metadata
preservation; the requirement matrix now names voice/project/GUI so it cannot
silently narrow the exit. Project FirstMatch conformance is not Core selection
qualification. Derived-frequency rebuilding is a demonstration, not independent
proof of excluding prepared state. The tuning type/round-trip/refusal evidence
is supported at its exact scope after the complete gate. No sampler checkmark.


Final qualification: Main passes all 29 complete-repository commands cleanly,
freezing 39 changed Rust and 41 other inputs. Standalone Arp and all model
proposals combined each pass six targeted normal-consumer/boundary/Clippy/MSRV
and documentation checks, freezing 42/55 Rust with the same 41 other inputs.
These are not new complete proposal gates; production Rust is identical to the
previous complete-gate snapshots, with only test consumer extensions. Both patch
orders agree, standalone Arp is restored exactly, and all model patches remain
unchanged and pending approval.

Only the authored tuning exit is checked. The sampler exit remains open even
though project storage and the new tests pass: its voice/GUI boundaries need
concrete design or implementation evidence. Three of eight exits are checked;
five remain open. No sampler runtime, native GUI, format, admission or unrelated
model approval follows. Acceptance/status records receive the fast documentation
gate again, with final hashes recorded separately from frozen pre-acceptance
sources. Next sampler work must address its actual voice/GUI gap, not repeat the
narrower project persistence test as if it completed the criterion.

### Multizone sampler design and selector frame

The previous turn made progress: authored tuning is accepted, and independent
review falsifies sampler closure from project/editor persistence alone. Work now
addresses the actual voice boundary. Before implementing any real-time change,
write the concrete prepared-map, per-voice cursor, event ordering, memory/work
admission, retirement and editor projection design and obtain an independent
design consultation. The reader critiques the authored design; it does not write
the criteria. No sampler exit closes on a selector prototype alone.

The first implementation component is a separately named FirstMatch selector,
prepared off-thread from existing Core SampleMap zones. It must accept arbitrary
finite binary32 NoteVelocity values, not only MIDI's discrete values, and include
range ties, gaps and both zero encodings. It must not change current sampler
admission or silently import Project's policy into Core. The actual kernel,
trigger and GUI wiring remain explicit following work.

Falsifiers: two zones require a distinct selector type; inclusive ties/gaps differ
from ordered authored ranges; negative zero changes selection; query allocates,
locks, logs, panics or scans unbounded zones; preparation allocates before checking
bounded work/scratch/prepared requirements; a slot escapes its immutable map as
persistent identity; selection controls are encoded in the old scalar gate;
selection/pitch/gate ordering depends on accidental declaration order; old-plan
slots are copied into another plan; or this preparatory component is called a
playable sampler/GUI/phase exit. A false claim, contract hole or unsupported
safety assumption blocks the design and its integration.


The independent design consultation permits the standalone selector only. Runtime
integration is blocked on singleton keyless/miss semantics, all trigger routes,
prepared storage and scope tuning, actual timing-sort order, seek/reset, early
resource estimation, pitch-tracking/node fine tuning, explicit policy and GUI
baseline. The design records those findings without claiming to solve them.
Selector ownership is bound to its own object, reservations use preflight plus
post-capacity refusal/drop with no shrink, both zero endpoints normalize, and all
variable builder loops have explicit logical work accounting. The implementation
must remain outside kernel/admission/plan; no sampler exit follows.


The final selector read finds no blocker in this component. Minor repairs add
negative-zero low/both-endpoint cases, narrow the storage-test name to its actual
coverage, distinguish an impossible internal work-bound breach from a caller
WorkLimit, and correct the older local-slot wording to selector-bound token.
The capacity/overflow helper tests do not force a real allocator failure or a
post-reservation surplus-capacity path; those paths rest on code inspection and
checked wiring, not an exercised OOM claim. No algorithm, resource contract,
real-time integration decision or sampler-exit conclusion changes.


Standalone selector final verification: all 29 Main repository commands pass
without warnings/errors, freezing 43 changed Rust and 42 other inputs. Arp-only
and combined proposals pass seven focused selector/library and normal-consumer
checks each, freezing 46/59 Rust with the same 42 other inputs. These are not
new complete proposal gates. Shared new Core code is qualified by the full Main
gate; model code-only deltas remain unchanged. Both patch orders agree and the
standalone Arp snapshot is restored exactly. No model proposal is applied to Main.

The verification record is reviews/phase-10a-sampler-selector-quality-results.json.
It retains design/code findings and repairs, exact source hashes, actual command
logs and the unchanged two-zone refusal. Six tests qualify the preparatory index,
not a voice cursor, admitted sampler, runtime policy or GUI model. The current
three checked/five open exit requirements are unchanged. Consulted blockers1-8
must be resolved before real-time integration; another project serde witness
cannot substitute for that work. No unsafe code or shipping dependency was added.

### Singleton sampler migration into a generic prepared map

The previous turn made progress: the standalone selector is implemented/reviewed,
but it does not close the sampler criterion. The next concrete change migrates
the active one-zone kernel to one generic plan-owned prepared-map/player shape.
Before editing that real-time path, obtain independent design consultation for
the bounded migration contract in phase-10a-sampler-design.md. It does not enable
multizone admission, add context events, change scalar gate/pitch/velocity laws,
introduce a Project consumer or settle the full runtime design's other blockers.

Falsifiers: any accepted legacy one-zone trace changes; keyless triggering stops
working; an out-of-range note cuts a legacy fading tail that previously continued;
reset or seek acquires new semantics; map data allocates before the new variable
immutable-byte estimate is checked; two scopes share an incorrect root frequency;
a cursor from another map/plan resolves by equal local index; a kernel allocates,
locks or logs; retirement drops data while an old voice reads it; or hand-built
two-zone kernel data is called admitted/rendered multizone support. Generic table
and cursor shapes must be shared, while production MapBeyondOneZone remains.

### First repair: typed magnitude-to-prepared binding

The singleton migration consultation found an existing bug: Trigger reads
prepared_nodes using NoteMagnitudeTarget.node, a NodeSlot into per-instance
state. With an earlier voice node and more than one voice, this differs from
the node's shared PreparedSlot and can bypass authored key/velocity ranges.
Repair this before migrating the player. This deliberately corrects an accepted
multivoice trace that violated ADR-0026; the earlier migration's unchanged-trace
falsifier excludes this documented defect. No persisted or wire format changes.
The experimental Engine Rust API may gain an explicit PreparedSlot binding under
the standing approval, with all local consumers updated together.

The repair binds the prepared slot off-thread, uses constant-time array access
on the audio thread, and preserves state-slot addressing for control writes.
Falsifiers: an earlier replicated node still makes an out-of-zone note sound;
valid range endpoints stop sounding; the miss diagnostic changes from one per
rejected note; the renderer scans operations or allocates to resolve the binding;
or structural continuation compares unrelated local prepared indices instead of
checking each plan's binding and normalizing the matched records. Missing or
foreign bindings must fail closed. Re-run sampler/continuation tests, obtain an
independent uncommitted review, and run the core gate before delivery. The other
singleton migration consultation blockers remain open; no sampler exit follows.


The first isolated-repair review confirms the index correction but finds that a
bare PreparedSlot in the public target can be mixed from another plan/node, and
that a non-Sampler Trigger record still falls through to ONE. The repair now
uses an opaque NotePreparedBinding containing plan, state node and prepared slot;
the hot path checks its owner/node plus the parameter's node/control, and Trigger
requires a Sampler record. Tests include mixed foreign and same-plan bindings,
a wrong in-range record kind, and mismatched parameter routing. Continuation
checks the opaque binding before normalizing the compared owner/local addresses.
A stale render-purity comment is corrected. The before-log is an earlier version
of the regression scenario, not the identical final test body. These repairs
require focused independent reread and renewed affected verification; they do not
implement the generic map/player migration or accept any additional phase exit.


Focused reread confirms the production binding/continuation repair and earlier
wording fixes, but finds that adversarial tests used velocity 1.0, already outside
the fixture's 0.5..0.75 zone. Author repair uses accepted velocity 0.5 with an
explicit Some positive control, isolates binding owner/node checks with the real
Sampler record, adds a same-node/wrong-control case, and asserts both accepted
and rejected lookups inside the allocation probe. The binding documentation now
says mixed bindings are detected/refused when used. Production behavior and the
reviewed contract/conclusion are unchanged; this test/minor wording repair uses
author self-audit and renewed affected verification under the review protocol.


Final isolated Trigger repair verification: all 29 Main repository commands pass
without warnings/errors on 50 changed Rust and 42 other frozen inputs. The
standalone Arp and combined proposals each pass eight focused checks: complete
Engine library tests in default and mixed-transfer configurations, crate boundary
and normal-consumer witnesses, fixture Clippy/MSRV, documentation and diff check.
The 50/53/66 Rust snapshots retain every earlier changed Rust hash and add
the seven repair paths. These are targeted composition
checks, not new complete repository gates for those proposals.

Four deliberate private-worktree mutations remove the binding owner, binding
node, parameter-control check or Sampler-record requirement individually. Each
makes the accepted-input regression fail as required. All mutations are restored
before qualification. Both model patch orders produce identical source hashes,
and the standalone Arp snapshot is restored exactly. Model patch bytes and
pending approval scopes remain unchanged; no model proposal is applied to Main.

The record is reviews/phase-10a-sampler-binding-quality-results.json, including
the original defect reproduction, both independent reads, author test repair,
all command/source/log hashes and failed mutation probes. Production code was
accepted on the focused read; its test-only and minor wording finding was
repaired with author audit and renewed verification under the review protocol.
The two-zone admission refusal still passes. No unsafe code, persisted/wire
change, shipping dependency or additional 10A exit was introduced. Three checked
and five open exits remain; the generic prepared-map/player migration is still
pending the other consulted contract/accounting/fallback decisions.


### Resume generic map/player migration after the qualified Trigger fix

The previous goal turn made authoritative progress: a reproduced multi-voice
range defect is fixed with opaque plan/node-bound prepared addresses, independent
production review, meaningful positive-control/adversarial tests, four failing
guard-removal probes, all 29 Main commands and two exact isolated compositions.
The five remaining phase exits are unchanged. The next available safe action is
to revise the bounded map/player contract against the consultation findings.

The revised section in phase-10a-sampler-design.md resolves public opaque API
visibility, exact/structural continuation refusal, full-zone estimate/refusal
precedence, legacy SampleSlot attribution without double charge, nested host
bytes, enum-wide record accounting, missing-resource output/state/diagnostics,
and production zone-zero/reset boundaries. The initial consultation is retained
as historical findings. Request a focused independent reread of these decisions
before real-time implementation. The reader must not author replacement frames.
Acceptance stops on a false claim, contradiction or unfillable contract hole.
No model proposal is applied and no additional phase exit is accepted here.


The focused revised-map consultation completed with no blocking contract hole.
Its accounting/wording findings were read and reported before repairs: retain a
boxed bank, floor the already-attributed slot subtraction per node with explicit
missing/empty cases, use the existing saturation/limit policy, update Sampler
payload declarations rather than weaken guard tests, rewrite the combined-charge
witness, and state zone-zero Trigger lookup separately from per-voice cursors.
The reviewed section is repaired accordingly. Implementation can now proceed
inside the unstable Engine boundary and repository-local kernel consumers.


The bounded map/player code is implemented and undergoing qualification. The
plan owns boxed map/zone slices, Sampler common records carry typed map slots,
and each voice holds one map-bound fixed cursor. Context preparation is per node
with scoped root tuning; map/PCM owner checks precede reads. The resolver and
zone leaf reads now live in sample/prepared/hot.rs inside the purity scan's
explicit region. resolve_zone is distinct from parameter composition; that rule
is kept intact. Only the constant borrowed-plan-view accessor is justified
outside the region. No production nonzero cursor constructor is introduced.

The ten new tests cover checked resources and zero-allocation two-zone kernel
representation/reset, unavailable resource output and unchanged state, logical
map attribution, exact-limit/pre-issuance refusal, unsupported-zone refusal
precedence, constructor rejection of unknown maps, scope-qualified roots through
stable authored node identity, nested host bytes, and explicit map-bank-only
refusal of exact/structural continuation. The 20 existing sampler oracles remain,
with the sample-sharing witness rewritten to check combined map attribution.
The two-zone witness is kernel-only; compiler admission remains MapBeyondOneZone.
Full repository verification and final independent review are still owed.


The final code read finds no correctness, real-time, retirement or identity defect,
but blocks the resource-evidence claim on weak tests. Author repair counts the
reported immutable row against held renderer records/input bindings/PCM/maps;
uses a counterfactual no-map limit and an initial structural-refusal report;
and sets the unsupported-zone limit to the physically held singleton estimate.
The reset fixture now spans two quanta and asserts Playing before reset, rather
than ending the region before the reset arrives. The EVD-0010 opening sentence
is repaired. These evidence repairs require focused independent reread and
renewed verification. No production behavior or phase-exit conclusion changes.


Final bounded map/player qualification: the focused reread closes all four code-
review findings. The new resource tests compare reported bytes with held records,
input bindings, PCM, boxed maps and latency data; the initial refusal report is
checked before latency analysis. The singleton-held limit discriminates full
unsupported-zone storage. Reset is exercised while Playing over a two-quantum
region. Six private negative controls fail as intended, then every source/input
is restored. The one-zone-estimate probe stops at the direct estimator assertion;
its budget consequence follows by reasoning and the all-reports probe, not a
separate empirical budget failure for that mutant. No broader claim is made.

All 29 Main repository commands pass without warnings/errors on 64 changed Rust
and 42 other frozen inputs. Each isolated model composition passes eight targeted
Engine-library default/mixed, boundary/normal-consumer, fixture Clippy/MSRV and
documentation/diff checks, on 67 standalone-Arp and 80 combined Rust paths. Both
patch orders agree exactly and standalone Arp is restored. Other previous changed
Rust hashes outside the declared 22-path migration are unchanged. These focused
proposal checks are not new complete repository gates. Proposal patch bytes and
pending approval scopes are unchanged; none is applied to Main.

The record is reviews/phase-10a-sampler-map-quality-results.json. It retains both
design reads, production code review and focused evidence acceptance, the exact
source/log/gate hashes, explicit private annotation self-audit, failed controls,
and restoration proof. All ten new witnesses and 20 legacy sampler oracles pass;
all 15 purity checks pass with the new resolver/zone reads inside the scanned
region. The production path remains zone zero and MapBeyondOneZone admission.
Kernel-only two-zone reads demonstrate generic player representation, not an
admitted selector, policy, event context, Project adapter or GUI implementation.

The active singleton now uses the generic map/player shape; the full sampler
requirement and the other four open exits remain unaccepted. No unsafe code,
shipping dependency edge or persisted/wire change is added. No commit is made
while the separately proposed canonical contract breaks await specific approval.

### Normal-consumer instrument duplication and shared-track exit witness

The previous goal turn made authoritative progress: the active singleton now
uses generic maps and fixed cursors with independent review and exact full gate.
The five open exits remain. The next acceptance scope is the entire independent-
instrument/shared-track storage criterion, using the public normal dependency
consumer and actual revision publication/reload. Existing internal copy tests
provide useful supporting evidence but do not replace this combined witness.

Falsifiers: source and copied owned identity closures overlap; patch/channel/
graph/node/layout references keep source-owned IDs; editing the copy changes the
original; two tracks bound to one instance lose either gain stage, sends or
separate track/instance automation; different shared controls fail native editing
validation; or serialization/reload changes any of that data. A missing required
copy policy must refuse before publication. Sample-map/tuning pool references
retained by in-document copy are deliberate external references, not owned IDs
that should be remapped. No rendering, LOWER expansion or native execution law
is qualified by this authoring witness. No saved schema or production API change
is planned. Keep the exit unchecked until independent semantic review and the
complete repository gate accept its full scope.


Source inspection fixes the copy-witness policy premise: same-current-document
copy deliberately retains exact existing external references and ProjectDefault
intent; it must not request a foreign-import default policy. The negative control
uses another plan's bindings over the same source identities and requires a
ForeignBindings refusal with no publication. Cross-document import policy remains
covered by earlier dedicated tests and is not claimed by this in-document probe.


The independent full-exit read finds no blocking implementation/test defect and
supports the declared authoring/storage scope, conditional on the complete gate.
Its mandatory record repair separates runtime conformance from this exit in the
requirement table. Minor repairs name synth_core explicitly, distinguish new
ProjectDefault coverage from code/existing-test explicit-tuning coverage, and
state that patch-trim automation has separate existing root coverage. The public
witness now also rechecks the captured pre-edit snapshot bytes after publication.
The exit stays unchecked until the complete gate passes. No rendering law changes.


The full independent-instrument/shared-track authoring exit is accepted after
independent semantic review, the required table/scope repairs and all 29 Main
repository commands passing cleanly. Both isolated model compositions pass eight
targeted checks each, preserve unchanged proposal bytes and restore exactly in
both patch orders. The new public normal-dependency witnesses execute inside the
crate-boundary control; all 11 consumer tests pass without engines or GUI.

The record is reviews/phase-10a-instrument-copy-quality-results.json. It preserves
source/log hashes for 65 Main, 68 standalone-Arp and 81 combined Rust paths and
43 other inputs. Only four test paths differ from the previous qualification;
no saved schema, production API, runtime law or pending model approval changes.
The master-plan exit is checked only after those checks and the review condition
are satisfied. This advances Phase 10A from three checked/five open to four
checked/four open exits. Remaining ledger, identity, sampler and reusable-clip
requirements remain binding; full Phase 10A acceptance is not claimed.


### Reusable-source independence qualified — 2026-10-24

The complete reusable-pattern/automation-clip exit now passes independent semantic
review and the public normal-dependency witnesses in the serialization consumer.
One source of each kind retains identical authored bytes on two instruments,
through committed track/node rebindings and after every concrete track/instrument/
placement is removed. The shared Document-owned Note Grid remains an intentional
neutral source dependency. All relative variants, assigned/null slots, exact
foreign-owner refusal, closed schema, reload and fresh open are covered.

The audit is inventories/reusable-source-boundary.md and the verification record
is reviews/phase-10a-reusable-source-quality-results.json. All 29 Main commands and
eight focused checks per isolated model composition pass cleanly. Source/log
hashes cover 66 Main, 69 standalone-Arp and 82 combined Rust paths plus 44 other
inputs. Only three test paths differ from the previous qualification. The model
proposal bytes, source restoration and both patch orders are verified unchanged.
The exit count is five checked/three open; complete ledger, stable-reference and
sampler voice/project/GUI requirements, P07 and remaining Work obligations still
bind full Phase 10A acceptance. No runtime or serialized-contract approval is
inferred and no commit is made.


### Stable Script parameter-reference gap and isolated completion frame — 2026-10-24

The [parameter-reference frame](phase-10a-parameter-reference-design.md) and
[development record](reviews/phase-10a-parameter-reference-design-results.json)
make one remaining stable-reference hole executable: ordinary automation and
ModMatrix accept a Script knob key even when its explicit Script has no retained
parameter reservation. Existing Script bindings already use owner-local IDs.
This is a persisted identity-contract gap, without a running-engine claim.

A fresh same-family design reader found no blocker after Claude's quota and
Gemini's client/authentication failure made qualifying readers unavailable. The
record names the required review waiver; no independent-review claim is made.
An isolated shared selector/history-check foundation passes two new tests, five
existing binding tests and fifteen consumer tests plus package Clippy. The old
acceptance counterexample is temporary, not the intended law. Complete format,
validation/copy/resolver integration, review/gates and explicit break approval
remain. Main Rust is unchanged; the phase stays five checked/three open.


### Parameter references integrated in the isolated Root composition — 2026-10-24

The [implementation boundary](inventories/parameter-reference-boundary.md) and
[integration record](reviews/phase-10a-parameter-reference-integration-results.json)
cover all nine parameter-target families with a common native-key/Script-local-ID
selector. Known Script owners require a reserved ID, including retired knobs;
wrong kinds, name-only selectors and missing IDs fail with exact context/owner.
Explicit unbound intent is retained and checked when bound. The six new normal
consumer witnesses cover round-trip, old-input refusal, atomic publication and
real independent namespace copy. The unchanged copy walkers preserve local IDs.

All 497 Project tests, twenty normal-consumer tests, package/consumer Clippy and
fifteen crate-boundary checks pass. A fresh same-family code reader reports no
blocking defect; the required waiver and unavailable-reader evidence are explicit
in the record. No qualifying-independent-review claim is made. The full gate is
running against 79 frozen Rust paths and 46 other inputs; Arp/color compositions
and exact restoration still remain. The parameter-only seventeen-path patch
requires the separately pending Root patch and is not approval-ready yet. Main's
66 changed Rust paths remain identical to the previous qualification. Legacy V1
field/conversion gaps, all pending approvals and the five-checked/three-open phase
status remain unchanged; full 10A acceptance is not claimed.


### Parameter proposal qualified for specific approval — 2026-10-24

The seventeen-path parameter-selector patch now passes its complete 29-command
primary gate, nine focused checks per Arp/combined composition, and exact source
restoration in both patch orders. The integration record preserves 79/81/87 Rust
source hashes and 46 other inputs per composition. Root, Arp and Chord/color patch
bytes are unchanged. No name-based legacy conversion is qualified by these tests;
field inventories retain their existing explicit gaps.

Fresh-context same-family design/code review reports no blocking defect; both
waivers and unavailable-reader evidence are explicit in the record and cannot
qualify merge to main or release. The proposed break is explicit tagged native/
Script parameter fields, old-string rejection and no migration in the unfinished
unversioned Project prototype. Specific new approval and the separately pending
Root approval are required before applying to Main. The five-checked/three-open
phase status and complete remaining Work scope remain binding. Main Rust is
unchanged and no commit is made.


### Native sample-map GUI component qualified — 2026-10-24

The [component audit](inventories/sample-map-editor-boundary.md) and
[verification record](reviews/phase-10a-sample-editor-quality-results.json)
qualify the captured map projection and actual non-shipping egui consumer.
One/two/empty maps share one canonical map/zone/view path; selection follows stable
identity and rejects stale/wrong-lifetime requests, and current PCM uses one
immutable asset lease. Typed requests cannot publish. Actual pointer clicks add,
select, reorder and remove zones through a privileged test host using real owner
admission, preserving the sampler definition and nonempty layout. A stale click
cannot change revision/content. Existing no-GUI serialization remains separate.

Design, pure-model and widget/harness reads report no consequential defect under
explicit same-family waivers; no qualifying-independent-review claim is made.
All 31 Main checks and eleven focused checks per four pending-model compositions
pass. Both patch orders match and standalone sources are exactly restored.
Source/log hashes cover 72/75/88/85/93 Rust paths and 51 other inputs. Pending
Root/parameter/Chord/Arp patch bytes and approval scopes remain unchanged.

The component changes no canonical schema, existing API or shipping dependency.
The legacy SampleSelect GUI is not migrated and multizone rendering remains
refused. Selection/context/order/seek/resource/policy and full Project-to-Core
runtime integration still block the complete sampler exit. Master-plan status
stays five checked/three open; every other Phase 10A Work obligation still binds.


### Active sampler loop work bounded — 2026-10-24

The [loop-work contract](phase-10a-sampler-loop-bound.md) and
[verification record](reviews/phase-10a-sampler-loop-quality-results.json)
repair a reachable callback hang: an admitted finite extreme pitch made repeated
loop subtraction stop progressing. The old compiled render regression times out
in a bounded subprocess; the repaired path uses one subtraction and at most one
remainder, with explicit multiple-wrap rounding in ADR-0026/SOUND-INV-026.
All twenty legacy sampler tests remain bit-exact, and two new regressions cover
admission, four compiled playback cases, fine-tune endpoints, short/nonzero loops,
fractional multiple wraps, interior-quantum pitch recovery, release and no render
allocation. All 31 Main checks and eleven focused checks per four model
compositions pass; both patch orders agree and exact standalone sources restore.

Design and final-code reads find no defects under the named fresh-context
same-family waiver; they cannot qualify merge to main/release. Pending proposal
patch bytes and approval scopes remain unchanged. No schema, public Rust signature, unsafe
code or shipping dependency changes. Multizone runtime integration and all other
Phase 10A Work obligations remain open; master status stays five checked/three
open. No changes are committed.


### Common sampler player retains effective pitch — 2026-10-24

The [pitch-state contract](phase-10a-sampler-pitch-state.md) and
[verification record](reviews/phase-10a-sampler-pitch-quality-results.json)
implement the stored effective Frequency required by the multizone player.
An owner-checked test-only rebind formerly read the new PCM at the old zone's
rate. The same player now rederives rate from retained pitch and the resolved
root/fine factor, without another pitch write. An exact 19-TET/rebind oracle,
idle/gate/off/RESET controls and composed renderer/voice-steal output verify
the invariant with zero kernel/render allocations. All 22 old sampler/loop
tests and four old map tests remain green. The registry charges the added
Frequency; existing widest-state and resource controls remain enforced.

All 31 Main checks and eleven focused checks per four model compositions pass.
Both patch orders match and exact standalone sources restore. Design and final
code reads find no defects under the named same-family review waiver; these
reads cannot qualify main merge or release. The clean experimental Core enum
change uses the standing Rust API approval and updates its local literal.
There is no persisted/wire change, unsafe code or shipping dependency change.
Pending proposal patch bytes/approval scopes remain unchanged. Timed selection,
ownership/order/cut/resource/policy and Project-to-Core integration remain open;
master status stays five checked/three open and the full Phase 10A Work scope
remains binding. Changes are uncommitted.


### Timed control runs exclude stale capacity — 2026-10-24

The [run-boundary audit](phase-10a-timed-control-runs.md) and
[verification record](reviews/phase-10a-control-run-quality-results.json)
repair a public compiled-path counterexample: an out-of-zone note could read a
positive trigger left in a preceding quantum's unwritten scratch tail and
restart its sample. Kernels now borrow actual writes only. A node append also
checks its own reserved end before global backing storage, preserving the next
node's sentinel on overflow. Global and node-local shortages remain separately
exercised with exact required/written/rejected counters; new render/append calls
are allocation-guarded. All existing producer/prepass/adoption and sampler/
pitch/loop tests remain green.

All 31 Main checks and eleven focused checks per four model compositions pass.
Both patch orders agree and exact standalone sources restore. Final source
review finds no defects under the named same-family waiver; it cannot qualify
main merge/release. No schema/wire/API/profile-capacity change, unsafe code or
shipping dependency change is made. Pending model patch bytes/approval scopes
remain unchanged and no changes are committed.

The [full timed-selection proposal](phase-10a-sampler-runtime-integration.md)
now records reviewed repairs for public trigger-slot capability, mixed row
coverage and exclusive versus mixed zero-restoration routes. Consultations are
explicit waivers; no implementation or multizone acceptance is claimed. Actual
selection/cut/profile/policy and Project-to-Core integration remain outstanding.
Master status stays five checked/three open and the entire Phase 10A Work scope
remains binding.


### Explicit FirstMatch sampler integration — 2026-10-24

The [runtime integration work](phase-10a-sampler-runtime-integration.md) now has
an actual bounded note-context consumer on the common sampler player. Explicit
host opt-in admits selected maps; legacy singleton policy remains separate.
Compiled/live first-frame selection, range priority/endpoints, root/fine/pitch
tracking, misses, foreign-context writeback and compiled-only OneShot cuts have
rendered controls. The mixed cut retains live nonzero-zone playback. A
nonshipping captured canonical map/tuning/PCM bridge renders the same map with
one/two zones while retaining its node/layout/map identity and old snapshots.

The [quality record](reviews/phase-10a-sampler-runtime-quality-results.json)
records 31 successful Main checks and eleven checks for each of four proposal
compositions, identical patch orders and exact restored sources. Review found
and repaired preflight timing, incomplete map-byte accounting and canonical
field indices; its final bounded read finds no defects under the explicit
same-family branch waiver. Shipping dependencies and persisted contracts are
unchanged; pending proposal bytes/approval scopes remain unchanged.

This is component progress. Remaining runtime/corpus witnesses, complete saved
performance lowering, value mapping and reference qualification still bind.
Master status stays five checked/three open. Changes remain uncommitted.


### Captured full-pass note-source preparation — 2026-10-24

The [saved performance integration frame](phase-10a-saved-performance-integration.md)
and [quality record](reviews/phase-10a-placement-source-quality-results.json)
add an actual capture-qualified source API across the existing transform,
shape and interval pipeline. It derives the entire occupied pass, retains its
revision/request/context and excludes out-of-domain stream history before
later processors, while preserving RawNotes and standalone signed behavior.
Direct V1 tick controls distinguish suppressed delayed onset110 from natural
release130 and prevent grace-5 from echoing at5. A generator control preserves
trigger60 for echo80; partial repeats, explicit stop/work refusals and old
capture retention after commit are also exercised.

The same change strengthens sampler evidence for polyphony, steal/stale-release
isolation and two-node aggregate preparation/layout limits, with all sampler
render helper calls guarded against allocation. All 31 Main checks and eleven
checks per four proposal compositions pass; exact path sets, both patch orders
and restored standalone sources agree. Reviews use the named fresh-context
same-family branch waiver; they cannot qualify merge/release. Pending proposal
patch bytes and approval scopes remain unchanged. Changes are uncommitted.

The full owned-patch/performance renderer, combined source admission, complete
V1 fidelity/value mapping and reference audit still remain. This source API is
not a renderer certificate or an enabling decision. No phase exit is accepted;
master status stays five checked/three open and the entire 10A Work scope binds.


### Actual owned-patch development rendering — 2026-10-24

The [owned-patch integration frame](phase-10a-owned-patch-integration.md) and
[quality record](reviews/phase-10a-owned-patch-quality-results.json) connect one
captured instance's actual Sampler/Envelope/Amplifier graph, saved full-pass
sources and exact note admission to rendered audio. The development adapter
reads real track/performance/tuning/trim/channel/master fields and refuses
unqualified active fields and policies. Equal shared-track controls use a
separate instance-owned derived role. Actual lowered nodes retain their full
logical identities and scopes. A shared PCM bank stages preparation atomically;
selector preflight respects caller caps and aggregate source/projection/event
limits refuse combined overruns.

Eighteen sampler bridge tests include actual output/cable/envelope controls,
independent velocity, saved Delay and tempo, shared-instance sources, nonzero
zone selection, old-capture lifetime and exact gain order across the voice sum.
Actual-path rendering is allocation-guarded. The first full gate caught the
three missing test-support paths in the dependency boundary allowlist; the
exact-path repair and focused read preserve normal/shipping prohibitions.
All 31 Main checks and eleven per four proposal compositions pass after repair,
with both patch-order controls and exact standalone restoration. Reviews use
the named fresh-context same-family branch waiver; merge/release remain excluded.
Pending patch bytes and five approval scopes are unchanged. No commit is made.

This is a development consumer, not the complete saved-performance renderer or
P07 fidelity acceptance. Full catalogue/multi-instrument/voice semantics,
additional audio/lifecycle/failure corpus, V1 value/default mapping and reference
audit remain required. No shipping route or phase exit is enabled; master status
remains five checked/three open and the entire Phase 10A Work scope binds.


### Actual native values and constructor defaults — 2026-10-24

The [native value reconstruction frame](phase-10a-native-value-reconstruction.md),
[actual default inventory](inventories/native-parameter-defaults.json) and
[quality record](reviews/phase-10a-native-values-quality-results.json) add a typed
Application helper for all eighteen retained reference-free configurations.
Complete shared Param slices become actual closed NodeDefinitions; missing,
duplicate, foreign, alias and reference-bearing inputs refuse atomically with
owner/path diagnostics. Defaults are not invented. A separate concrete-field
reader checks the actual V1 constructors and set/get behavior rather than
sharing the forward assignments or field-address inventory.

Nine conformance tests cover 168 actual typed constructor values and 659
requests over 169 descriptor fields, including all 51 choice requests. Seven
descriptor/default mismatches are recorded: Delay tone and six MSEG fields.
MSEG's ordinary snapshot omits inactive segments; the reviewed host materializer
reads every actual dormant value without activating it, and incomplete slices
remain refused. Existing zero laws remain explicit. Golden floating values are
compared at declared binary32 width, with controls against disappearing values,
integer narrowing, sign loss and hidden legacy wrapper clamping.

All 31 Main checks and eleven per four proposal compositions pass, including
normal-dependency serialization/GUI witnesses and MSRV. Seventeen boundary tests
keep the actual V1 module oracle test-only. Exact source sets, patch orders and
restored standalone variants agree; pending patch bytes/approval scopes remain
unchanged. The design's MSEG source hole was repaired and reread. Reviews use
the named fresh-context same-family branch waiver, excluding merge/release.
Changes remain uncommitted.

This establishes complete typed-state value conversion for these eighteen
kinds, not raw old-file default reconstruction, reference-bearing conversion,
full V1 ownership/value/ref mapping or complete saved-performance audio fidelity.
Those obligations, the remaining sampler lifetime/failure qualification and the
whole Phase 10A Work scope remain required. No shipping consumer or phase exit
is enabled; the master still has five checked criteria and three open.


### Raw native parameter preparation and value admission — 2026-10-24

The [saved parameter frame](phase-10a-saved-native-parameters.md) and
[quality record](reviews/phase-10a-saved-parameters-quality-results.json) add a
bounded raw ModuleState parameter-object converter for the eighteen retained
reference-free kinds. Actual complete constructors supply missing fields;
original numeric tokens pass through canonical validation before narrowing.
Source lookup and BTree order follow the two actual legacy loader contexts.
Every source key has a resolution/default/shadowing disposition, and invalid
intermediate updates refuse even when a later alias could overwrite them.

Preparation retains authored values. Separate admission compares the draft
against complete actual private V1 getter values and refuses every difference;
a refused draft remains inspectable. Controls keep Q9, Chorus voices9 and
unison200 while refusing their V1 clamps. Twelve application integration tests
include exact decimal/integer/choice boundaries, malformed/duplicate/reference
inputs, one-over bounds, signed zero, Delay alias permutations and inactive
MSEG values. All 528 getter-derived actual ParamValue wire cases admit. These
are parameter-wire controls, not 528 full application project saves.

A real SynthSession countercontrol shows why the synchronous control cache
cannot certify effective load state: it omits Delay's write-only Time alias.
The actual setter/getter result admits and the cache refuses. The actual
build_project_from_engine saver writes those cache values; their reload admits
but cannot recover the original macro outcome. Old saves that omitted dormant
MSEG edits similarly reconstruct defaults without claiming lost-value recovery.
No V1 production cache or saved format is changed by these controls.

All 31 Main checks and thirteen checks for each of four proposal compositions
pass, including the new application integration test/Clippy in every variant.
Eighteen boundary tests preserve the dev-only edge and exact allowed consumers;
source sets, both patch orders and restored standalone variants match. Pending
proposal bytes and approval scopes remain unchanged. Consultation and code
review report no defects under the named fresh-context same-family branch
waiver, which excludes merge/release. Changes remain uncommitted.

This converts raw parameter objects, not whole modules, graphs or projects.
Source identity, layouts, graph edges, assets, other root/note values and all
reference-bearing kinds remain required, as do the full saved-performance and
sampler lifetime/failure/service qualifications. No shipping consumer or phase
exit is enabled; the master still has five checked criteria and three open.


### Whole saved native module declarations — 2026-10-24

The [whole-module continuation frame](phase-10a-saved-native-parameters.md#whole-modulestate-batch-continuation)
and [quality record](reviews/phase-10a-saved-modules-quality-results.json) extend
the qualified raw-parameter component to complete ModuleState arrays for the
eighteen retained reference-free kinds. Every field is decoded, reconstructed
from its actual legacy optional default, converted or refused. Descriptions and
strict finite positions become GraphNode/NodeLayout data; authored scripts on
these kinds refuse instead of disappearing. The raw array has typed encoded-byte
and module-count limits, with capacity checked before each payload allocation.

A trusted source adapter supplies exact source-key-to-NodeId/kind contexts.
Missing/extra/duplicate contexts, reused target IDs, duplicate declarations and
kind mismatches refuse. No prefix, display name or declaration position mints a
canonical identity. Reordering declarations/contexts and explicitly renaming
source keys preserve output IDs and metadata. These are temporary conversion
addresses: V1 ModuleId alias resolution, namespace/freshness and whole identity
fidelity remain source-adapter obligations, not claims made by this helper.

The borrowed whole-batch draft admits only against exactly one complete actual
private V1 effective snapshot per node. Missing/foreign/duplicate snapshots or
any parameter-value disagreement yield no admitted batch and retain every draft.
Admitted output contains ID-sorted node and position declarations with its graph
owner; it does not invent edges, graph output, groups or publication authority.

Nineteen application integration tests pass, including seven new whole-module
tests covering all eighteen actual factory/ModuleState configurations, exact
metadata, absent/empty/null distinctions, every duplicate/unknown/missing field,
source-binding failures, malformed/nested bounds and atomic later-module value
loss. All 31 Main checks and thirteen per four proposal compositions pass with
no warnings. Exact source sets, both patch orders and restored standalone states
match; pending patch bytes/approvals remain unchanged. Design and code reviews
report no defects under the named fresh-context same-family branch waiver,
excluding merge/release. Changes remain uncommitted.

Complete patch/project conversion, source identity qualification, graph edges,
settings/groups/assets and all reference-bearing kinds remain required. Full
saved-performance audio and sampler lifetime/failure/service obligations remain.
No shipping consumer or phase exit is enabled; five master criteria are checked
and three remain open.


### Captured V1 module identities in the central service — 2026-10-24

The [frame](phase-10a-saved-native-parameters.md#legacy-source-identity-and-central-planning-continuation)
and [quality record](reviews/phase-10a-legacy-module-identities-quality-results.json)
add a source adapter beneath the central copy/remapping service. A temporary
legacy address has V1's exact prefix/one-hyphen/u16 parse law, including zero,
leading zeros and numeric plus aliases. The actual synth_engine::ModuleId parser
agrees over 198,269 acceptance/kind/instance/canonical-display controls, including
all 75 types and every u16 value in three spellings. Source addresses are not
canonical V2 references or an identity-restoration policy.

The plan owns the bounded immutable ModuleState array and captures the actual
canonical destination snapshot and existing DSP graph. Malformed IDs, normalized
declaration collisions and prefix/saved-kind mismatch refuse before staging.
V1 may partly load mismatched IDs with warnings; this path explicitly refuses
that unqualified behavior. Fresh NodeIds come from the existing allocation
mechanism above the captured high-water mark in the destination namespace, never
from the old instance number, prefix or declaration position. The prospective
allocation snapshot reserves and publishes nothing.

Normalized references obtain opaque source tokens from one plan. Clones remain
valid there; another capture cannot consume them even with identical source
bytes, namespaces and local IDs. Actual owner custody/current-revision checks
reject foreign equal-token owners, content-only edits and reopen before later
publication. Planned original-key/kind/node contexts integrate with the qualified
whole-module value batch for all eighteen supported kinds; foreign/missing or
duplicate contexts refuse. A compile-fail witness rejects destination IDs used
as source tokens. Seven new identity tests bring the application suite to 26.

All 31 Main checks and thirteen per four proposal compositions pass without
warnings, including actual validated prospective-ID publication and allocation
exhaustion controls. Exact source sets, patch orders and restored standalone
variants agree; pending patch bytes and approval scopes remain unchanged.
Design and code review report no defects under the named fresh-context
same-family branch waiver, excluding merge/release. Changes remain uncommitted.

This qualifies captured source-module identity planning, not complete patch or
project import. New graph/root/instance construction, ports/edges/output, groups,
settings/assets, reference-bearing kinds and publication orchestration remain.
The manually assembled publication control does not claim full metadata/graph
fidelity. Full saved-performance audio and sampler lifetime/failure/service
obligations still bind; five master criteria are checked and three remain open.


### Source voice-graph connections and output projections — 2026-10-24

The [frame](phase-10a-saved-native-parameters.md#voice-graph-connections-and-source-output-continuation)
and [quality record](reviews/phase-10a-legacy-voice-graph-quality-results.json)
extend the central source identity service with bounded raw ConnectionState
preparation. Exact legacy aliases and source-only stereo-port migrations resolve
through captured identities. Actual descriptors validate names/directions and
shared signal compatibility. Every source row remains in a resolution report;
normalized duplicate edges share a fresh EdgeId with an explicit disposition.
Source row reordering preserves canonical edges and processing/output selection.
Fan-in remains represented; cycles and invalid endpoints refuse atomically.

Six new integration tests bring the application suite to 32. All 2,601 actual
native voice-descriptor port pairs agree with real ModuleGraph::connect; 534
accept, with exact processing order, and 2,067 refuse. Real apply_patch controls
confirm source stereo-name migration; command enqueue and control snapshots are
not used as graph-acceptance oracles. Exact/one-over input bounds, malformed and
duplicate fields, alias/duplicate reports, foreign capture/owner checks and
edge-allocation exhaustion are covered.

The author found a boundary missing from the initial low-level output frame:
ModuleGraph's mono selector differs from Voice's StereoOutput/Amplifier/Mixer
priority and per-channel extraction. The repaired projection keeps mono and
selected terminal/left/right endpoints distinct. Focused consultation confirms
the law, and actual Graph/Voice probes use distinguishable nonzero candidates
and different channel buffers. A single canonical GraphDefinition.output is
not claimed to encode that stereo law; native adaptation remains required.

All 31 Main checks and thirteen per four proposal compositions pass without
warnings. Exact source sets, both patch orders and restored standalone variants
agree; pending patch bytes and approval scopes are unchanged. Design, focused
reread and code review report no defects under the named fresh-context
same-family branch waiver, excluding merge/release. Changes remain uncommitted.

This qualifies source voice topology projection, not native audio or complete
patch/project conversion. Effects still need their separate chain conversion;
metadata/settings/groups/assets, new graph/owner construction and complete
publication orchestration remain. Existing named renderer refusals, reference
families, full performance audio and sampler lifetime/failure/service obligations
remain required. Five master criteria are checked and three remain open.


### Embedded settings and voice/channel source partition — 2026-10-24

The [frame](phase-10a-saved-native-parameters.md#embedded-patch-settings-and-instrument-partition-continuation)
and [quality record](reviews/phase-10a-legacy-effect-settings-quality-results.json)
connect captured module identities to one existing canonical instrument's paired
patch and channel graphs. All eighteen native module IDs are allocated once,
partitioned as eleven voice and seven effect nodes, and retain the complete
prospective floor. Voice edges allocate after every staged node. Each child has
its own source-token scope; unrelated graph/instance/partition inputs refuse.

A bounded closed reader reconstructs actual embedded PatchSettings defaults.
Missing whole settings gives bpm Some120; a present empty object gives None,
matching the real V1 decoder. Preview octave remains typed instrument intent.
BPM/master/glide project constants and the derived canvas-size hint keep their
raw values and explicit accepted STATE/ADR removal dispositions. They do not
become patch trim, global mix/tempo or a viewport. This is embedded project
ownership, not a removal or qualification of standalone-patch settings.

All 2,801 order words of length zero through four over seven actual effects agree
with real EffectChain ordering, including alias and duplicate rows. Listed
first occurrences move forward; unlisted effects retain source arrival order.
Two Delay instances retain distinct IDs, different loaded values and proper
alias/duplicate order. Full explicit order is independent of declaration arrival,
while partial/empty
order deliberately preserves that audible source intent. Unknown/non-effect
references refuse; duplicate and appended targets remain reported. A real
project install/save control confirms global-master ownership, applied effect
order and constant patch-setting output, without claiming whole-project fidelity.

The new settings shape test exposed Serde's positional struct-sequence escape.
Settings/canvas and the related source module/position/connection readers now
explicitly require named JSON objects. Regressions reject positional arrays;
this does not certify every canonical whole-document shape. Test assumptions
about an edge display prefix and FIRST instrument ID were corrected against
actual types. Eight new tests bring the application suite to forty.

All 31 Main checks and thirteen per four proposal compositions pass without
warnings. Exact source sets, both patch orders and restored standalone variants
agree; pending patch bytes and approval scopes remain unchanged. Design and code
reviews report no defects under the named fresh-context same-family branch
waiver, excluding merge/release. Changes remain uncommitted.

Whole patch/root construction, metadata/groups/assets, complete canonical
shape/value/reference audits, native stereo/effect/voice DSP and full performance
audio remain required, together with reference-family and sampler service/lifetime
obligations. No shipping importer/renderer or phase exit is enabled; five master
criteria are checked and three remain open.

### Phase 10A — instrument editor surface proposal (unapproved)

The [evidence](phase-10a-saved-native-parameters.md#instrument-editor-proposal-evidence-and-application-order)
preserve one authored group across an instrument's patch and channel graphs via
a checked version2 GraphLayout scope. Nine normal-consumer witnesses, all
thirty-two standalone gate commands and thirteen combined commands pass.
Fresh-context same-family branch-waiver design/code/focused/composition reviews
accept the bounded result, excluding merge/release. Two alternative unapplied
patches cover the current model and the four earlier proposals. The four earlier
patch bytes and approval scopes remain unchanged. Main Rust is unchanged pending specific
approval of this new serialized/Rust break. No GUI, source importer, native audio
or phase exit is claimed; the master remains five checked and three open.

### Phase 10A — saved patch metadata and editor patch repair

The [metadata evidence](phase-10a-saved-native-parameters.md#saved-metadata-evidence)
adds a bounded seven-field saved metadata reader with exact V1 defaults/presence,
inert strings/ordered tags and explicit color normalization. Eight new real-oracle
and lifecycle tests bring the application suite to forty-eight; all thirty-two
Main checks and thirteen per two proposal compositions pass without warnings.
The composition attempt exposed four existing files mispackaged as additions in
the earlier editor patch. Complete-worktree forward/reverse/reapply proof now
replaces the insufficient partial-base proof; source target bytes and approval
scope are unchanged. Fresh-context same-family branch-waiver code, focused and
packaging reviews accept the bounded result, excluding merge/release. Six pending
approvals remain separate. No whole importer, GUI, audio or phase exit is claimed;
five master criteria remain checked and three open.

### Phase 10A — explicit canonical JSON admission

The [boundary and evidence](phase-10a-canonical-json-boundary.md)
add off-thread decode/whole-root validation with typed byte/depth limits,
borrowed-lexeme duplicate checks and strict named-object dispatch. Seven new
normal-consumer tests cover 331 object/duplicate positions, all twenty-one
native kinds, exact scalars/IDs, assets/references and explicit publication.
The twelve-kind Note fixture crosses the boundary; a separate six-kind Mod
adapter control covers local shape. All thirty-two Main commands and thirteen
per two proposal compositions pass without warnings; patch bytes and six pending
approval scopes remain unchanged. Fresh-context same-family branch-waiver
reviews accept the bounded result, excluding merge/release. Generic DTO Serde,
future vocabularies and native/legacy file codecs do not inherit this policy.
No phase exit is claimed: five master criteria remain checked and three open.


### Phase 10A — captured instrument headers and atomic owned creation

The [bounded result](phase-10a-legacy-instrument-shells.md#recorded-result) adds
closed raw instrument/Patch capture, complete header dispositions and five fresh
owned identities per instrument. Headers, library, graphs, settings/order and
focus prepare privately against the original real owner and publish once;
no intermediate shell owner is used. Every u8 oversampling code crosses actual
V1 installation/save, and a newly imported owned patch drives common Core audio
from sealed half-amplitude PCM. The audio witness selects its new identity with
a separate explicit native track edit; legacy track conversion remains open.

All 32 complete repository/evidence/configuration/MSRV commands, two isolated
Core no-default controls and ten private proposal checks pass without warnings; eight new application tests bring that
suite to96 and one new audio witness brings the bridge suite to22. Source-order,
strict reload/copy, late failure/stale/foreign and every smaller identity budget
preserve the original root. Fresh-context same-family branch-only design/code/configuration
reviews have no blocking findings and cannot qualify merge/release. Original six
pending proposal artifacts and editor supplement are unchanged and unapplied.
Full root/song/track/global/return joins, sidechain/editor-group qualification,
full native/performance/stereo/source-rate/P07 and remaining sampler obligations
remain open. Five master criteria stay checked and three open; no phase exit.


### Phase 10A — captured mixer source IDs and atomic joins

The [bounded result](phase-10a-legacy-mixer-joins.md#recorded-result) captures
actual tracks/return/global fragments, keeps source view order and allocates
fresh native identity maps. Separate return-effect carriers join by source bus
ID; controls/sends, header/default/removal and ignored-global/order ledgers stay
available. Explicit active routing, duplicate sends and retained placement-node
scope are importer admission checks; native editing contracts are unchanged.
The existing empty master layout retains its ID, viewport and empty groups.
Instruments/tracks/returns/master/library/graphs/layouts and an explicit native
pattern-placement join prepare privately and publish once. Common Core audio
then consumes the created track immediately, with no post-publication edit.

All32 complete-gate commands plus two isolated Core no-default controls and ten
private proposal checks pass without warnings on final hashes. Ten new
application tests bring that suite to106; one new audio witness brings the
bridge suite to23. Actual installed master/glide observations, every smaller
identity budget, stale/foreign/late failure, strict reload and direct central
independent copy witnesses pass. Design findings and the initial glide observer/
nullable-color fixture failures are repaired; preliminary passes are excluded.
Fresh same-family branch-only design/code/focused evidence waiver applies,
excluding merge/release. Original six proposal artifacts and editor supplement
remain unchanged and unapplied. Full project/song/pattern/arrangement/automation/
Note/Mod/transport/editor conversion, full native effect/send/stereo/performance/
source-rate/P07 and remaining sampler obligations remain open. The master stays
five checked/three open; no phase exit or shipping path is enabled.


### Phase 10A — captured song metadata and explicit transport interpretation

The [bounded result](phase-10a-legacy-song-source.md#recorded-result) adds actual
song headers, independent structured root credit, clock baselines/maps, saved
loop, raw row grid and fresh typed sections to the same original-owner private
instrument/mixer/library/graph preparation. Complete source/default/projection
ledgers remain available after one publication. Existing sections survive;
source keys allocate deterministically without replacing their view order.

Required explicit timing policy refuses followed ramps when V1 timing is
requested, or records accepted ADR-0049 period interpolation. Actual V1 math
observes the difference; flat followed ramps keep the existing conservative
category, and trailing ramps hold. Actual serde controls preserve positive raw
grid values below40 and exact f32/u64 meaning, while malformed zero/fallback
input refuses. Strict reload, independent copy, caps/allocation/late-failure and
foreign/stale-owner tests pass. The named Project/Core bridge immediately renders
nonzero audio from a note inside the imported ramp after one publication.

All34 final complete-plus-extra commands and ten final private proposal checks
pass; eight new application tests bring the suite to114 and one new bridge test
brings it to24. The initial direct Core application reference was rejected by
the complete gate and moved into the existing named oracle without changing the
boundary allowlist or manifests. Preliminary runs are excluded. Fresh design,
code and focused consumer reads accept the bounded result under the documented
same-family branch-only waiver, which cannot qualify merge/release. Six pending
contract proposals and the editor supplement remain unchanged and unapplied.
Full source-root/pattern/note/arrangement/automation/Note/Mod/editor conversion,
full runtime/sampler qualification and Work/P07 remain required. Five master
criteria stay checked and three open; no phase exit is claimed.


### Phase 10A — captured source patterns, notes and arrangement

The [bounded result](phase-10a-legacy-timeline-source.md#recorded-result) joins
actual Pattern/Note/PatternPlacement fragments with the existing captured song,
instrument/mixer and sealed library/graph preparation. Fresh typed identities
qualify notes by source pattern; deterministic allocation is separate from
source note tie order and arrangement occurrence multiplicity. Source cursor
input is retained/validated and replaced by the real monotone native authority;
full-root six-cursor/open conversion remains required. Editor lane intent is
separate from the scoped, actual-playback-proved vestigial Note.track removal.

Actual V1 serde controls catch Ornament member Flat versus constructor Crescendo
and lowercase placement loop tokens; neither is inferred from constructors.
Authored expression/glide/vibrato/ornament fields, saturation/raw receipts,
hidden notes and absent/zero duration survive checked reconstruction. Strict
reload, independent copy, all smaller allocation budgets and foreign/stale/late
failure controls pass. A new named Project/Core witness imports actual source
notes/placements into an empty native timeline and renders nonzero ramp audio
immediately after one publication, preserving the old song-only regression.

Eight new application tests bring that suite to122 and one new Core witness
brings the bridge suite to25. All34 final complete-plus-extra commands and ten
final private proposal checks pass without warnings. The first code reader's P2
negative-case mutation finding was reported, repaired with actual parent insertion
and target assertion, and accepted by a focused reread. Preliminary runs are
excluded. Fresh review uses the documented same-family branch-only waiver,
excluding merge/release; original six proposals and editor supplement are
unchanged and unapplied. Nonempty source automation/rack/graph references refuse
until complete typed joins; full root/graph-pool/automation/editor and Work/P07
obligations remain. Five master exits stay checked and three open; no phase exit.


### Phase 10A — actual Note Grid configs and source-scalar reconstruction

The [bounded prerequisite](phase-10a-legacy-note-config.md#recorded-result)
converts actual twelve-kind NoteModuleConfig fragments with closed byte/array
capture and explicit raw/default/projected receipts. It preserves widths, exact
seeds, enums, zero/no-op fields and ordered banks. Main refuses requests outside
its current representable Chord/Arp domains. The original unchanged pending
models plus a separate Rust-only Chord consumer patch retain all256 requested
counts/octaves and the complete bank in isolated compositions; no approval or
native schema change is inferred from those results.

The first code reader found P2 at raw decimal midpoints. Actual decoder controls
show feature-selected direct f32 and separately buffered untagged ParamValue
paths. Shared private helpers now match those source paths in configuration,
headers/mixer/song/timeline and saved parameter interpretation. Continuous raw
updates pass original native lexical-domain validation before source-f32
normalization; aliases retain raw receipts and cannot hide invalid input.
Canonical native decimal parsing is unchanged. Actual V1 installation, complete
captured-root field controls and an independent plain normal consumer verify the
repair, which a focused fresh read accepts.

The133-test single allowed application oracle includes nine config controls and
two new cross-source midpoint controls; its previous122 tests remain. The Core
bridge remains25. All35 final complete-plus-extra commands and sixteen private
proposal checks pass without warnings, including fixture formatting and full
Project document tests. Initial partial/failed runs, test-organization and patch-
context failures are excluded. Original allowlists, manifests, six proposal
artifacts and editor supplement remain unchanged. Fresh review uses the recorded
same-family branch-only waiver, excluding merge/release. Full source-pool graph/
layout/rack binding, pattern/note references, automation/editor/root/cursor and
all Work/P07/sampler/compiler/service obligations remain; configuration data is
not event admission or audio qualification. Five master criteria stay checked
and three open; no phase exit is claimed.


### Phase 10A — actual pooled Note Grid source topology

The [pool prerequisite](phase-10a-legacy-note-pool.md#recorded-checks) captures
actual Song.note_graphs with closed, byte/local/aggregate-bounded containers,
source graph and scoped node keys, configuration receipts, metadata and canvas
positions. Drawn-edge validation and longest-chain/smallest-source-terminal
selection agree with actual V1 controls. Inert nodes remain authored; semantic
control ports replace execution indices while raw ignored stream input/index
receipts remain. No native IDs, prepared event source or publication is produced.

The first reader found P2: a full map copied the excess String key before
checking capacity. The repaired seed refuses before requesting decoding; a
focused fresh read accepts it and the escaped oversized-key control. All37 final
complete-plus-consumer checks and sixteen isolated proposal checks pass without
warnings, on unchanged158 Rust/82 other inputs. The single allowed application
oracle now has139 tests, six new pool controls; Core sampler bridge remains25.
Original proposals/supplements are byte-identical. Preliminary checks are
excluded and the stopped driver/terminal-child audit is retained. Final evidence
review found no consequential defects under the fresh same-family branch-only waiver, unavailable
for merge/release. Native graph allocation/layout/root binding, retired racks,
pattern/note joins, Script/compiler admission and pool-driven audio remain
mandatory, alongside all Work/P07 obligations. Five exits stay checked, three
open; no staging, commit, merge or push.


### Phase 10A — original-owner Note Grid, retired rack and timeline joins

The [source integration](phase-10a-legacy-note-pool-joins.md#recorded-result)
adds pool/layout/effective-output identity remapping and both pattern/note graph
bindings to the same private instrument/mixer/song/timeline/library/DSP candidate.
Active legacy racks become linear ordinary Note Grids; valid pooled bindings
keep precedence and shadowed rack data remains in unbound graph assets with
receipts. No separate persisted rack or inferred dangling-reference fallback.
Native dependency/control and active Script checking precede the sole prepared
snapshot. Public getters expose reports, with a compile-fail guard against
lower-level preparation bypass. Whole source/random/event/resource fidelity is
not inferred from configuration retention or compilation.

Seven new application controls cover actual V1 precedence and native pitches,
scoped refs/layout/output, rack kinds/domains/receipts/budgets, native failures,
exact allocation exhaustion, stale/foreign/late atomicity, reload and independent
copy consumption. One new Core bridge control imports both source scopes into
an empty timeline/pool, executes Script pitch65 then scale62 and matches varying-
PCM reference audio exactly after one original publication. All39 final complete-
plus-consumer commands and sixteen private proposal checks pass without warnings
on unchanged161 Rust/89 other inputs. Application146, bridge26, Project doctests20;
the existing plain consumer remains27 and Core548 plus one ignored.

Fresh design/code reads found no consequential defects. Author self-audit aligned
the active-rack field receipt with the final binding; focused reread accepts it
and the bounded borrowed visitor. Preliminary failed development/context checks
are excluded and documented; no final gate retry or process interruption. All
original proposals and previous Rust supplements remain unchanged/unapplied;
a separate new Rust-only constructor supplement composes in private editor trees.
Final semantic evidence review found no consequential defects under the fresh
same-family branch-only waiver, unavailable for merge/release. A separate factual
reread accepts repeated actual-Git full-tree checks after the reader's custom
memory matcher stopped on context; original proof and conclusions are unchanged. Full source root/automation/cursors/
Mod/editor and all remaining Work/P07/sampler/compiler/service obligations bind.
Five master exits remain checked, three open; no index, commit, merge or push.


### Phase 10A — complete actual ProjectFile input for additive source import

The [source root entry](phase-10a-legacy-project-source.md#recorded-result) closes
actual ProjectFile1.1/Song vocabulary, routes borrowed raw values with exact
pre-ownership fragment byte admission and privately derives all supported
instrument/mixer/song/timeline/pool captures. It preserves structured top credit
separately from free Song.author. Explicit ExactReference/V1LoadFallback policy
qualifies observable source focus resolution, including real0 and source-order
fallback; unknown pre-save absence intent is not recovered. Existing V1 load
calls the extracted identical read-only helper used by the source oracle.

All six historical typed cursor domains retain raw/default/maxima/stale values,
while final receipts name the checked selected-owner AllocationState replacing
them. Source values never mint native IDs or establish a native floor. This is
additive import retaining its original owner namespace/history; full V1
conversion still requires fresh namespace and full-open qualification. Existing
pattern-local cursor validation and pending/unsupported field refusals remain.

Six new application controls cover actual root serde/defaults/focus, namespace-
qualified authority replacement, exact root/fragment byte boundaries, raw scalar
midpoints, closed/known-version input, credit presence and failure atomicity,
one publication/reload. A new complete-root Core mode feeds the source Script65/
scale62 varying-PCM witness directly from one ProjectFile input. All39 final
complete-plus-consumer and sixteen private proposal checks pass without warnings
on unchanged165 Rust/90 other inputs: application152, bridge27, doctests21.
Original proposals and three Rust supplements remain unchanged/unapplied; no
new supplement. Fresh design/code and final semantic evidence reads found no consequential
defects under the branch-only same-family waiver,
unavailable for merge/release. Full source opening/root/automation/Mod/editor,
remaining typed references/sampler criterion and all Work/P07/compiler/service
requirements stay required. Five master criteria checked, three open; no stage,
commit, merge or push.


### Phase 10A — fallible compiler sampler map-bank preparation

The [map-bank witness](phase-10a-sampler-bank-failures.md) replaces infallible
header-table reservation with a fallible exact reservation before plan identity
issuance, rejects surplus capacity and preserves attributed refusal reports.
An incomplete table from later failed lowering is dropped cold without shrinking
into a partial boxed table. Four tests exercise the actual compiler for one/two
samplers, real reservation errors, successful surplus reservation, unchanged
input and healthy retry, early refusal ordering and the no-sampler path.

All eighteen core-plus-explicit-unit checks pass without warnings. A fresh code
read found no consequential defects under the same-family branch-only waiver,
which cannot qualify merge/release; the final evidence read is recorded separately.
No total compiler allocation, owner-combination, saved-performance, P07 or phase
acceptance claim follows. All pending proposals remain unchanged/unapplied,
with five master criteria checked and three open. No stage, commit, merge or push.


### Phase 10A — compiled sampler zone and selector reservation controls

The [compiled preparation witness](phase-10a-sampler-preparation-failures.md)
passes private cold strategies through the real compiler and shared selector
constructor. Singleton maps reuse their reserved resolved payload. Three tests
cover eighteen compiled allocation/surplus faults across resolved zones and
selector zones/runs/boundaries, both FirstMatch sampler nodes under exact
aggregate limits, singleton storage and legacy multizone refusal. Second-node
faults follow successful first-map preparation; every fault retains the exact
report, leaves input unchanged, refuses publication and permits a healthy retry.

All nineteen core-plus-unit/direct-compiler checks pass without warnings;
existing bank/selector/storage/audio/mixed controls remain green. The preliminary
unused test import failure is excluded and recorded. Fresh code review found no
consequential defects under the established same-family branch-only waiver,
unavailable for merge/release. Final evidence review is recorded separately.
These checks do not qualify total compiler/OS-OOM/shared-owner allocation.
Remaining owner combinations, saved-performance, P07 and full Work remain required. Six approval scopes and
all proposal artifacts remain pending/unchanged/unapplied. Five master criteria
checked, three open; no stage, commit, merge or push.


### Phase 10A — sampler binding and context owner matrices

The [owner/context witness](phase-10a-sampler-owner-matrix.md) reproduces mixed
same-plan prepared slots accepted by both singleton magnitude resolution and
FirstMatch collection. A map comparison against existing parameter metadata
now rejects the other sampler's slot; singleton rows retain Scalar policy and
never produce context cuts. This handles fabricated internal sealed bindings,
not a demonstrated public fabrication route. No new table or runtime allocation.

Two plan matrices cover 1,200 owner/node/address tuples; three kernel matrices
cover 280 context/map/zone and selected PCM-address combinations. They include
positive controls, nonzero selected cursors, complete prior-state retention,
valid prefix/invalid silent remainder, canaries and zero allocation/deallocation
counts. Valid idle stops may retain an owner-valid previous cursor, as the
runtime frame permits. Twenty frozen core-plus-unit/direct-matrix commands
pass without warnings, including existing singleton/audio/seek/mixed controls.
Fresh design and code reads found no consequential defects under the branch-only
same-family waiver; final evidence read is recorded separately. Full Work,
saved-performance and P07 remain required; master 5/8 and all six pending approval
scopes unchanged. No stage, commit, merge or push.


### Phase 10A — current execution-readiness audit

The [readiness audit](phase-10a-execution-readiness-audit.md) checks all thirteen
Work matrix rows and the six saved-performance deliverables against current
source and retained output. It separates actual 27-case owned/bridge evidence
from the one-instance, three-active-kind and neutral voice-policy restrictions,
and records why current component/register counts cannot certify full P07 or
conversion. Exact current code/build inputs permit reuse of the latest core
checks; final full phase gates remain outstanding. The next implementation is
the complete saved vocabulary/composition-to-owned-audio corpus through the
existing path, without waiving graph, routing, voice or source obligations.
Master five checked/three open and six pending approval scopes are unchanged.


### Phase 10A — saved Note Grid/rack to owned-audio corpus

The [saved corpus](phase-10a-saved-note-corpus.md) extends the existing complete
ProjectFile source/original-owner/one-publication path: all twelve kinds in both
contexts, active scalar consumers and stream chains, retired racks and pool
precedence. Forty-one audio configurations compare exact actual V1 deterministic
streams or explicitly classified native random/full-window timing domains, then
use the saved DSP/tuning/PCM with allocation-guarded callbacks. All 34 bridge tests
pass, preserving the 27 older controls. Two actual saved placements add aggregate
source/material/work and duplicate-request refusals.

A reader caught falsely reported timing sites behind a replacing pattern generator.
The regression fails before repair; existing seeded-source analysis now excludes
those hosts and unused graph budgets. Focused reread accepts the repair and exact
test-only boundary pins. Thirty-nine complete-plus-conformance commands and sixteen
private-proposal checks pass without warnings; final evidence reading is recorded
in the linked quality record under the branch-only same-family waiver.

This is bounded execution integration, not full P07/source-fidelity acceptance.
Complete saved graph/routing/voice/seek, resource/history and schema/source joins
remain required. Native note Delay/Ratchet full-window timing differs from V1's
dry-only single-note policy; native random coupling does not prove V1 RNG parity.
Master five checked/three open, six pending serialized scopes and the owned
compiler's whole-performance marker stay unchanged. No stage, commit, merge or push.


### Phase 10A — saved repeated placement passes and explicit stop

The [saved pass corpus](phase-10a-saved-pass-corpus.md) now compiles three occupied
passes of one actual saved Repeat placement from the same original-owner capture.
It covers nonzero song offset, local phase reset, a partial final pass, excluded
prior-pass echo history and explicit stop clipping while saved PCM is audible.
Full event streams and semantic origin/emission paths are checked per pass;
logical occurrence identities remain distinct even when graph draws repeat.
Native Humanize/graph probability preserve pass-independent draws; Script draws
reroll under the existing versioned policy. These are qualified native random
domains, not V1 random-stream parity or an independent random-math proof.

Three new functions preserve all 34 earlier bridge controls, for 37 passing tests.
Twenty-six source configurations provide 32 flattened owned-audio comparisons;
the reference uses the same saved DSP/tuning/PCM in a separate long plain-note
pattern. Independent endpoint/release assertions cover the explicit stop, and
early-stop/unoccupied-pass requests refuse without altering the capture.
Thirty-nine complete-plus-conformance and sixteen private-proposal commands
pass without warnings. Fresh design/code review uses the established branch-only
same-family waiver; final evidence review is recorded in the linked quality record.

This closes the tested repeated-pass integration gap, not full P07 or live
source/publication/seek qualification. Full resource/history/fidelity ceilings,
retained DSP/logical identity, routing/voice and source/schema joins remain.
Master five checked/three open, six pending approval scopes and the owned
compiler's whole-performance marker are unchanged. No stage, commit, merge or push.


### Phase 10A — saved resource/history fidelity and nondropping admission

The [saved resource corpus](phase-10a-saved-resource-corpus.md) compares explicit
native timing goldens with actual V1 resource observations through the complete
source-root/original-owner/owned-DSP path. Both scopes cover delay products beyond
V1's7680 history, gain cutoff and the third nested delay contribution. Actual
single-note V1 timing remains distinguished from native full-window timing.
A program policy disposition names the existing native resource law without
claiming that inert nodes emitted or removing the whole-performance marker.

All41 bridge tests pass, preserving37 prior controls. Twenty-six configurations
provide twelve independent flat-audio controls, eight audible V1 truncation
counterfactuals,32 exact-budget/one-less pairs, six exact-share refusals and eight
prepublication cycle refusals. The unchanged host share is96: source 97/128/129
survive preparation and then refuse exact admission with typed counts, while
V1's separate tick buffer drops one at 129. Source StreamOnset probes isolate
960/961; native active terminal feedback refuses through the real service with
owner revision/allocation/document unchanged, and inert controls render normally.

Thirty-nine complete-plus-conformance commands and sixteen private-proposal
checks pass without warnings. Fresh design/code review uses the established
branch-only same-family waiver; final evidence review is recorded separately.
No native timing contract, persisted format or production algorithm was rewritten.
Full Work/S007/P07, unsupported StreamOnset, live publication/coexistence/seek,
retained DSP/logical identity, routing/voice and remaining source/schema joins
still bind. Master five checked/three open, six pending approval scopes and the
whole-performance marker remain unchanged. No stage, commit, merge or push.


### Phase 10A — actual Project note-pool joins and 32-stage limits

The [saved join corpus](phase-10a-saved-join-corpus.md) now routes invalid note
sources through the actual whole ProjectFile parser. A failing regression exposed
fragment pre-parsing in the test factory; another exposed the production missing
pattern graph diagnostic naming processors. Shared exact caller limits and lazy
fragment parsing repair provenance, and the diagnostic now names note_graph.
Original owner revision/allocation/document remain unchanged on refusal.

Actual V1 Song load sanitation, fallback and rack migration are the oracles for
opposite Value writer orders, cycles, dangling versus absent/empty bindings and
32/33 stages. Single-writer, explicit-null, empty-graph precedence and meaningful
last-stage controls reach actual owned DSP, with exact receipt ownership. Native
33-node/stage graphs refuse before publication; V1's real rack migration loses
its meaningful stage 33. The maximum 7680-by-16 delay fields also render every
configured native repeat in both contexts through the independent resource oracle.

Six new test functions preserve all 41 prior controls, for 47 passing bridge
tests. Twenty-four source configurations give twelve accepted audio references
and twelve typed root refusals. Thirty-nine complete-plus-conformance commands
and sixteen private-proposal checks pass without warnings. Fresh design/code
review uses the established branch-only same-family waiver; final evidence
review is recorded separately. No error variant, format or execution meaning is
changed by the diagnostic fix. Full Work/S007/P07, live publication/coexistence/
seek, unsupported StreamOnset, retained DSP/identity/routing/voice and remaining
source/schema/fresh-opening joins still bind. Master five checked/three open,
six pending approval scopes and the whole-performance marker are unchanged.
No stage, commit, merge or push.


### Phase 10A — actual saved native oscillator, filter and output

The [native DSP increment](phase-10a-native-dsp-integration.md) extends the real
raw ProjectFile source factory and captured owned graph compiler with sine/saw,
static Standard lowpass and terminating stereo output. Actual V1 setters supply
effective import context; typed IR retains every authored logical identity.
Supported waveform/level/filter/output/pitch controls reach allocation-guarded
audio. Unqualified fields and ports refuse. Cable-free enabled matrix routes
refuse before inert classification; disabled-route audio remains unchanged.

Six new tests preserve all 47 prior bridge tests, for 53 passing tests, including
22 source field refusals and source order invariance. The retained fixture tuning
is checked as authored, with adjacent-key 440/880 Hz audio. Limiter selection is
tested above its knee. Thirty-nine complete-plus-conformance commands and sixteen
private pending-proposal checks pass without warnings. Fresh design/code review
uses the established branch-only same-family waiver; final evidence review is
recorded separately. This qualifies saved-to-Core integration only, with no
independent V1 DSP parity or whole-performance claim. Complete catalogue,
modulation identity/execution, voice/routing, source and live-operation work
still bind; master status and six pending approval scopes are unchanged. No
stage, commit, merge or push.


### Phase 10A — actual saved ModMatrix source and LFO routes

The [saved modulation path](phase-10a-saved-modulation-integration.md) adds the
missing bound ModMatrix value/reference converter and real captured LFO routing.
A shared same-source reference index resolves full native IDs, complete 65-role
constructor/effective snapshots agree before publication, and original raw
resolutions/default roles remain inspectable. Unsupported normalized parameter
reads and Script source conversion remain explicit refusals. Ordinary scalar
conversion still refuses reference-bearing matrices.

Actual raw ProjectFile imports now drive four LFO shapes and qualified filter/
oscillator modulation laws. Full matrix owner plus fixed slot role identifies
each immutable Core route, with no proxy DSP node. Hidden slot16, two slots and
two distinct matrix owners retain identity and audible composition; reached LFO
cables, unsupported zero-amount routes and combined one-under capacity refuse.
Seven new bridge tests preserve all 53 earlier controls, for 60 passing tests.
Five private converter contract functions and 18 actual root input refusal
configurations cover raw/reference/effective boundaries and unchanged owners.

Review found and independently reproduced two admission defects: original
amount tokens were range-checked after narrowing, and unknown destination members
could pass. Strict raw bipolar decoding and exact descriptor membership repair
them; the explicit oscillator pitch-only role retains its qualified scale. A
focused reread accepts both repairs. Thirty-nine complete-plus-conformance
commands and sixteen private proposal checks pass without warnings, under the
established fresh-context same-family branch-only review waiver. This is bounded
integration evidence, not independent V1 source-timing, continuation or complete
P07/10A acceptance. Remaining full catalogue/modulation/voice/routing/live/source
work and all six pending approvals still bind. Master status is unchanged. No
stage, commit, merge or push.


### Phase 10A — actual saved channel and master effects

The [saved effect integration](phase-10a-saved-effects-integration.md) executes
captured channel inserts and master effects through the existing qualified Core
SoftClip Distortion, free Mono Delay and Compressor laws. Actual raw ProjectFile
imports retain full identities, separate graph scopes, explicit chain order and
dormant values. Effects run once at the channel/master stages; aggregate source
caps and ordinary history/memory admission remain enforced without higher host
ceilings. Other algorithms and unqualified sidechain/return/send routing refuse.

Nine new bridge tests preserve all 60 prior controls, for 69 passing tests.
Independent real V1 effect processing matches bitwise over the shared dry Core
voice, including noncommuting chains, stereo, both mix policies and loud clipping.
The design read caught saturated reference extraction clipping twice; all dry
extraction now uses FloatHeadroom, and focused review accepted that repair.
Per-delay timing declarations and actual post-note-off echoes verify retained
history; the voice filter still prevents a stated whole-plan tail. Exact source
caps and dry-report-derived memory ceilings distinguish admitted and refused
candidates. The final code read found no consequential defects. All 39 complete
repository/conformance commands and 16 private proposal checks pass without
warnings under the established fresh-context same-family branch-only waiver.
This does not qualify full V1 voice/timing parity, merge/release or Phase 10A.
Full Work/S007/P07, all remaining catalogue/voice/routing/live/source work and all
six pending serialized approvals still bind. Master status is unchanged. No
stage, commit, merge or push.


### Phase 10A — complete saved Distortion processing laws

The [Distortion catalogue](phase-10a-distortion-catalogue.md) adds five fixed
Core processing laws beside unchanged SoftClip: HardClip, Tube, Foldback,
Bitcrush and VariableClip. Actual saved choice IDs select exact IR kinds and
native identities in channel/master scope. Every declaration participates in
discovery, layout, control, memory and timing admission. Bitcrush preserves checked
fractional bit depth and prepares its quantization coefficient off the render
thread; other modes retain explicit dormant depth. Dynamic depth has no slot,
and the new prepared variants do not acquire an unqualified continuation law.

Five new bridge functions preserve all 69 prior functions, for 74 passing tests;
the former HardClip refusal becomes an actual positive conformance case. All six
modes compare with independent real V1 effect processing in both scopes/policies,
with scalar/depth/order controls, stereo extremes, state across quanta, exact
sample reset and rejection of foreign prepared variants. Actual callbacks remain
allocation guarded. The new Core depth test rejects nonfinite and out-of-range
values while preserving fractions. The automatic hot-region scan caught kernel
exponentiation; off-thread coefficient preparation and complete byte attribution
repair it without weakening the scan. Focused review accepted the repair.

All 39 complete repository/conformance commands and 16 private proposal checks
pass without warnings under the established fresh-context same-family branch-only
waiver. This is fresh effect rendering evidence, not full voice/source-timing
parity, dynamic depth, continuation, merge/release or Phase 10A acceptance. Full
Work/S007/P07, remaining catalogue/voice/routing/live/source work and all six
pending serialized approvals remain mandatory. No stage, commit, merge or push;
master status is unchanged.


### Phase 10A — six approved model breaks integrated

The user explicitly approved all six prepared model API/format breaks on
2026-10-25. The [approval record](phase-10a-approved-model-breaks.md) names their
exact scopes and version decisions: ScriptDefinition v2, required root Mod
Grids, Chord All/Prefix and nullable group color, raw Arp octave requests,
Native/Script parameter selectors and GraphLayout v2 scopes. Incompatible older
prototype input rejects clearly without migration; no existing native-file
version is reinterpreted. None of these six scopes still awaits user permission.

Script v2 was already present in the uncommitted draft. Eight correctly ordered
patch/supplement artifacts now integrate the other approved changes and current
library, note-config and note-pool consumers. The alternative standalone editor
patch is not applied. All original proposal bytes and historical quality records
remain unchanged. All 1,225 current Rust files match the previously verified
full composition, allowing explicit reuse of its eight unchanged-source checks.
The actual integrated worktree independently passes all 39 complete repository/
conformance commands without warnings, including the normal-dependency witnesses.
Direct preflight counts are 320 document, 74 bridge and 152 application tests.
A fresh code read found no consequential defects under the established same-family
branch-only waiver; that waiver cannot qualify merge or release.

The five in-progress Delay kernel paths were preserved separately and the exact
qualified baseline restored before integration. Their unresolved design findings
are not approved or qualified by the six model decisions. Full Work/S007/P07,
remaining catalogue/voice/routing/live/source work and the whole-phase completion
audit remain required. Approval alone closes no master criterion. Master status
is unchanged; no stage, commit, merge or push.
