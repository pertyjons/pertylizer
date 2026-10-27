# Phase 10A captured mixer identities and atomic graph joins

Status: bounded implementation verified under the documented branch-only review
waiver. Full 10A Work and P07 bind; no phase exit.

## Falsifier and scope

The [instrument creation service](phase-10a-legacy-instrument-shells.md) creates
owned instruments against the real original snapshot, but legacy tracks/returns
and their separate effect carriers cannot yet join those identities in the same
publication. Capture actual V1 tracks, return_busses and global fragments, then
join them by explicit typed source IDs to newly allocated native identities.
A reference guessed by numeric equality/name/position, reordered track intent,
merged track/instance gain, partial publication, lost raw field, foreign/stale
acceptance or consumed live floor falsifies this step. Consequential false
claims and contract holes block; optional detail does not.

This is the mixer portion of full project conversion, not a replacement for its
remaining song/pattern/placement/automation/Note/Mod/transport/editor obligations.
No new persisted schema, version, dependency, unsafe code or shipping edge is
introduced. The original six proposal artifacts and existing editor supplement
remain unchanged and unapplied to Main.

## Exact captured source and interpretation

Use one bounded capture object containing three actual raw fragments: tracks,
return_busses and global. It is an off-thread capture API, not a new file format.
Global and return_busses may be absent, in which case actual GlobalProjectState
and Song defaults apply; tracks is required. Explicit null is not absence. Root capture keys and nested track/return/send/
global/effect-carrier shapes are closed and reject duplicate/unknown keys.
Track required fields match current V1 id/name/volume/pan/mute/solo/color/mode;
description, instrument and sends use their actual legacy defaults. Return bus
required fields are id/name/volume/pan; mute/solo/color/description/sends have
actual V1 defaults. Preserve every raw fragment/entry/field and disposition,
including absent versus explicit null, source indices and ordered sends.

Separate LegacyTrackKey and LegacyReturnKey wrap the exact u16 source domains,
including zero. Instrument references use the existing legacy InstrumentId,
including zero; missing track.instrument means actual V1 ID0, never unbound.
Reject duplicate declarations, absent instrument targets, missing return targets,
duplicate return-effect carriers and carriers naming no captured return. Never
bind to an equal native ordinal or unrelated existing destination instrument.

Normalize finite, representable track/return/send scalar input only through the
actual documented V1 NormalizedValue and BipolarValue saturation laws, preserving
raw values and interpretation reports. Map RGB TrackColor to explicit opaque
ProjectColor; missing return color uses actual TrackColor default. Keep track
metadata and return metadata separate from their mix data. Track mode currently
has exactly Polyphonic: validate it and report the explicit constant-field
interpretation; do not map it to instance allocation policy. Validate solo and
report accepted ADR-0013 session omission; never encode it as mute.

TrackPerformanceMix, TrackSendBinding and ReturnSend retain all level, target,
pre_fader and enabled facts. Preserve source track/return collection and send
order; allocation order may sort typed source IDs, but native view order remains
captured author intent. Send targets resolve through the captured return map,
including forward references and disabled sends. Native whole-root validation
already requires unique targets in each send list, regardless of flags: repeated
targets receive an explicit unqualified-input refusal before materialization.
Do not merge pre/post-fader taps or enabled/disabled duplicates. This preserves
the native contract while leaving duplicate-target V1 fidelity unqualified.

Existing root validation checks target membership/uniqueness and ownership
cycles, but not send-routing cycles. The new importer must explicitly analyze
the captured enabled return-send graph and refuse active cycles/self sends
before publication. Disabled routes are retained and excluded from that active
analysis; their targets still resolve and obey unique-target rules. Do not
attribute this new admission check to generic root validation or alter the
native editing model through this change.

V1's shared-instrument channel sends are replaced by the last track's list; the
accepted ordinary conversion boundary therefore refuses differing shared-track
mix or send lists rather than asserting native execution equivalence. Equal
controls/sends retain independent native track fields. More than V1's sixteen
enabled resolved channel sends refuses as unqualified truncation; raw disabled
sends remain authored and still need valid targets. Preserve all sends within
the declared source payload limits; never truncate silently. This does not alter
the accepted editing-only native model for differing shared controls.

Global master_volume maps to existing master LinearGain through V1's actual
installed clamp0..2, and global glide_time maps to checked GlideTime through
V1's installed clamp0..5. Preserve the raw finite representable scalar and report
InterpretedV1 for these commands, including negative inputs and values above the
installed maximum. Nonfinite/unrepresentable input refuses before applying those
laws. Do not clip the master to a unit fader or store an out-of-install-range
raw request as its installed meaning. Global octave_offset validates
as i32 and receives its accepted ADR-0013 project keyboard-setting removal.
Defaults must match actual V1 GlobalProjectState: master0.8, glide0, octave0,
empty return/master effects. These replace explicit destination global controls
only through this named mixer import; unrelated destination state is preserved.

## One private allocation continuation

Keep the existing public instrument/single-graph/graph-set planning behavior and
error order. Extract a private shared instrument-header/candidate staging helper
retaining the real original snapshot. The new additive mixer operation calls it,
allocates fresh TrackIds and BusId/GraphId pairs in the same private candidate,
resolves every captured join, then stages one library and the exact union of
instrument patch/channel, return and existing empty master graphs. No synthetic
owner, intermediate shell commit or public arbitrary candidate/floor input.

Require the destination master graph and explicit order to be empty before
filling them; do not overwrite an existing effect chain. The existing master
identity is deliberately the target of the named import. Newly allocated return
buses each own their graph; track references point only at this captured
instrument set. Root candidate validation remains the final authority for all
references, routing and allocation history.

Return effects join by LegacyReturnKey to their captured return, not list index.
Capture each effect module array and derive its complete order from that same
retained array; master uses its own retained array. Global exact-type-ID lookup,
ignored-field reports and strict module identity admission reuse the graph-set
service. Invalid/ambiguous legacy global effect ID repairs remain unqualified
and refuse, rather than silently inventing an identity. Empty graphs still
participate in exact context coverage and layout admission.

An explicit bounded LegacyMixerPlacementJoin may name an existing native
PlacementId (checked Pattern kind) and a captured LegacyTrackKey. Resolve that source key to the
new track and rebind only that placement in this same private candidate. Reject
duplicate/missing/native-automation placement IDs or absent source track IDs;
retain original/new TrackIds and the source key in the report. Keep all other
placement fields and explicit node bindings. The importer must explicitly check
each retained concrete node binding against the new instrument's planned owned
patch/channel graph nodes, using the centrally captured module identity plans.
Reject a binding outside that exact owned scope before publication. Preserve
explicit unbound entries as deliberate editing state; never repair them by a
name/type/ordinal guess. Generic root validation permits cross-instrument DSP
bindings as unavailable editing data, so it cannot supply this import guarantee;
resolve_clip_target later returning DifferentSourceOwner is not acceptance. No name/position/
equal-number fallback, arbitrary native edits or public candidate access.
This is an explicit native placement join to imported tracks, not legacy song/
placement conversion. It supplies a real existing note source to the audio
witness without a separate post-publication edit; full legacy timeline joins
remain required.

As for instrument import, public graph contexts contain only graph ID,
constructor/descriptor/effective observations and layout. Voice cables, channel
order and global effect orders come internally from the same captured source;
callers cannot substitute topology. Retain instrument, mixer, library, module,
ignored-parameter and order reports through one checked preparation/publication.
Foreign/stale prepare and final commit checks still refer to the real original
owner/revision. Existing instrument-only operations remain regressions.

## Required evidence and limits

Compare actual V1 SequencerTrack/ReturnBus/TrackSend/ReturnSend serde defaults,
normalized/bipolar/RGB interpretation and actual project install/save controls.
Test zero/sparse u16 and large instrument IDs, equal display names, forward and
reordered effect carriers, source view order, source-ID allocation determinism,
all defaults/field dispositions, solo/mode removals, both gain stages and complete
send flags. Required/optional/null, duplicate/unknown/malformed nested source,
byte/entry/send/effect caps and exact versus one-over limits must fail clearly.

Prepare instruments, tracks, two returns, return/master effects and one sealed
sample library from a root without imported shells. The original remains intact
until one publication; strict reload and central owned/reference copy preserve
all joins. Missing targets, differing shared controls/sends, route cycles,
unsupported effect identity repair, late values/layout/context failure and every
smaller identity budget must leave the live document/assets/floor unchanged.
Foreign/stale preparation/commit must refuse. Caller substitution of orders or
cables must remain impossible through this API.

The actual common Core audio witness must select the imported owned instrument
through a track created by this operation, eliminating the previous test's
separate native track-binding edit. Existing native renderer refusals remain:
this witness need not claim effect/send DSP or full legacy song conversion.
Later full Work/P07 qualification still binds; preserving mixer authoring fields
does not establish full audio equivalence. Typed source/payload caps are not a
total cold heap, physical OOM, archive or remaining sampler-service certificate.

Consult shared-track/legacy-send asymmetries and the global-carrier/private-owner
boundary before implementation. Final uncommitted review, all 32 complete-gate
commands plus the two isolated Core no-default controls, both full-tree pending
proposal compositions, final documentation gate and fresh semantic evidence read
are required. Use the documented fresh same-family branch-only waiver if the
qualifying readers remain unavailable; no merge/release qualification.


## Design findings and repair before implementation

The first fresh consultation found three P2 design defects: direct global
controls ignored actual installed clamps, routing-cycle rejection was wrongly
attributed to generic root validation, and the send-preservation promise omitted
the native unique-target constraint. Repair all three above before production
code: report actual finite V1 installation clamps; explicitly analyze enabled
return routing in the new import; explicitly refuse duplicate targets without
merging their authored facts or changing persisted native semantics.

The author also identified a concrete audio-witness join gap: a fresh imported
track has no placement until one is explicitly joined. The bounded native
placement-to-source-track request above addresses it inside the same private
candidate and report; it does not claim legacy arrangement conversion. A focused
fresh reread must inspect these changes and their falsifiers before acceptance.


The focused reread accepted the first three repairs but found that the new
placement text still attributed instrument-scope rejection to ordinary root
validation. That is also false: native editing admits such references and
resolve_clip_target reports DifferentSourceOwner later. The importer now owns an
explicit retained-binding check against the new instrument's planned patch/
channel node sets, before publication; no native schema/validation behavior is
tightened and no unavailable binding is silently repaired. Obtain a focused
fresh reread of this exact scope/identity boundary before implementation.

## Existing master layout preservation

The author inspection found one more composition requirement before mixer
implementation: current root editor validation permits only one layout for a
graph, while ordinary graph-set preparation always appends a fresh layout.
A destination can already have a valid empty master layout. Do not require the
caller to discard that presentation intent or let final admission fail merely
because it exists.

The new operation uses a private graph-set preparation mode for the master
graph only. If that captured candidate has a layout targeting the master,
preserve its stable layout ID, viewport and empty authored groups, and fill its
node positions from the admitted source modules. The empty master graph already
ensures there are no owned node/group-member references to overwrite; verify
this against native ownership validation and preserve all groups rather than
assuming that no empty group exists. Incoming host scaffolds still have no
nodes/groups, and cannot replace captured layout identity/metadata in this mode.
If no master layout exists, allocate the normal fresh layout from the same
continuation. Newly created graphs likewise receive normal fresh layouts.

Keep ordinary public graph-set/instrument preparation unchanged. The preservation
selector is private, applies only to captured requested graphs and can reuse
only a layout already owned by that candidate; no public floor or identity
substitution is exposed. Use the existing targets_graph accessor so the original
pending editor predicate supplement remains byte-identical. Test an existing
empty master layout with viewport and empty group identity across import,
serialization/copy, late failure and both proposal compositions. Obtain a focused
fresh consultation of this composition rule before implementing that mode.


## Actual global-control observation path

The first actual V1 control exposed a harness mistake: build_project_from_engine
with default ProjectBuildOptions saves glide0, because glide is caller-supplied;
it does not read the installed EngineState glide. The corrected observer reads
handle.state.glide_time after actual project installation and drained callbacks,
then passes that measured value explicitly through ProjectBuildOptions. Master
volume is read by the real save builder itself. No expected clamp or requested
value is supplied as the glide oracle. Compare imported globals against those
actual observations across negative/interior/boundary/oversized finite inputs;
keep this distinction explicit in the final evidence and fresh focused review.
This qualifies installed control interpretation, not a claim that every GUI/MCP
save path chooses the same caller-supplied glide value.


## Final layout evidence composition repair

Before final delivery, strengthen the preserved-master-layout witness with a
direct central independent document copy of the imported viewport and empty
group, checking copied master scope, node IDs and all group metadata. Add an
explicit validated native AutomationPlacement kind-refusal control too. These
complete the stated evidence; no production behavior or native contract changes.
The preliminary all-proposals build also exposed a concrete fixture issue: a
Rust ModuleGroup color literal did not compile with the pending nullable-color
proposal. Construct the same explicit RGBA group through its JSON vocabulary so
both current and proposed types accept that exact concrete color. No proposal
artifact or approval scope changes. Superseded drivers were stopped only after
their current child Cargo commands completed; partial results are excluded.
Rerun the full final gate and both full-tree proposal compositions on the final
test bytes, then obtain a fresh focused evidence read.


## Recorded result

The [quality record](reviews/phase-10a-mixer-joins-quality-results.json) records
all 32 complete repository/evidence/configuration/MSRV/normal-consumer commands
plus two isolated Core no-default controls, and ten private proposal checks.
All final commands pass without warnings. Ten new application tests bring that
suite to106; one new connected audio test brings the bridge suite to23. Final
checks freeze145 Rust files and75 other inputs. Preliminary attempts and their
known fixture/observer defects are excluded; full final runs include the
strengthened copied-layout and automation-kind controls.

Captured track and return view order remains authored while typed source-key
maps allocate fresh native identities independently of source/carrier ordering.
ID0, sparse u16 IDs, large instrument IDs and equal names join exactly. Two
independently reordered return-effect carriers fill the correct new return
graphs; master/global ignored-value and complete order reports survive alongside
instrument/header/library/module ledgers. Track/instance controls and all send
flags remain separate. One private candidate publishes instruments, tracks,
returns, master controls, graphs, library, layouts and requested placement joins
in one revision; strict reload and central independent copies preserve joins.

Actual V1 serde/default controls cover metadata/color/mix/send interpretation.
Twelve negative/interior/boundary/oversized finite global inputs cross actual
installation/process observation. The glide observer reads published engine
state and explicitly supplies that measured value to the real save builder;
master is read by the builder itself. This supports installed command-clamp
interpretation and makes no claim about every frontend's chosen glide save option.

Missing/duplicate/unsupported references, duplicate send targets, active return
cycles, truncating send counts, differing shared controls/sends, malformed source,
late graph/context/layout failures and foreign/stale checks leave the original
root/assets/floor unchanged. Disabled routing survives inactive. Every smaller
measured complete identity budget fails; exact capacity succeeds. Existing master
layout identity/viewport/empty groups survive import and reload, and the direct
central independent copy checks copied master scope/node IDs and every group
metadata fact. Concrete RGBA JSON makes that same witness compile under the
pending nullable-color proposal without changing its patch.

The common Core player renders a captured sampler owned by an instrument and
track created in this operation. An explicit existing native pattern-placement
join is in the same preparation and publication: no later track-binding edit is
needed. The sealed half-amplitude PCM produces exact half reference audio. This
is not legacy arrangement conversion or effect/send DSP qualification.

Design consultations found and repaired installed-control clamps, missing active
routing validation, duplicate-target constraints and retained placement binding
scope. A separate consultation accepted private master-layout preservation.
Final uncommitted and focused evidence reads found no consequential defect under
the fresh same-family branch-only waiver. That waiver cannot qualify merge or
release. Final documentation receives the fast gate and fresh semantic review.
Full root/song/pattern/arrangement/automation/Note/Mod/transport/editor conversion,
full native effect/send/stereo/performance/source-rate/P07 and remaining sampler
obligations remain required. Six serialized approvals stay pending and unchanged;
no master checkbox, shipping dependency or phase-exit claim changes. Work remains
uncommitted.
