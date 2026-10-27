# Phase 10A captured patterns, notes and arrangement source joins

Status: bounded implementation verified; final documentation evidence is recorded
below. Full 10A Work and P07 remain binding.

## Falsifier and scope

Extend the [captured song](phase-10a-legacy-song-source.md) preparation with actual
Pattern, Note and PatternPlacement fragments. A dropped nonempty source field,
source-local note identity confused across patterns, lost coincident placement,
wrong source track, publication before final checked graphs, or live allocation
consumed by failure falsifies this step. Consequential false claims, contract
holes and unsafe boundary assumptions block acceptance; optional detail does not.
No existing public interface, serialized contract, dependency or unsafe change.
The six original proposals and editor supplement remain unchanged and pending.

The new capture wrapper requires patterns and arrangement arrays, with byte,
pattern, total-note, per-pattern-note and placement caps before each owned entry.
Objects and nested note payloads are closed, duplicate/unknown keys refuse.
Required fields and defaults match actual V1 serde, established by controls:
Pattern description is empty by default, processors empty and note_graph absent;
Note defaults preserve legato, glide, expression, ornament, lane and note_graph.
Ornament has whole-object defaults, independently from expression member defaults.
Source duration and ticks are actual u32 or u64 domains, not inferred native sizes.

## Identity, order and retired allocation authority

Use typed source PatternKey(u32), scoped NoteKey(pattern key plus u64 local ID)
and existing TrackKey(u16). Zero source values are valid where actual serde
permits them. Duplicate declarations within a source owner refuse. Allocate fresh
PatternId/NoteId in sorted source-key order, but retain exact source note order
in note_order. Preserve pattern pool source order in the report, not as identity.
The source next_note_id is retained and validated as an exclusive cursor above
every live note ID; source exhaustion or a cursor not above live notes refuses.
Record its replaced-authority disposition. It is not a native ordinal or a count
of slots to reserve.

ADR-0014 explicitly says full V1 conversion starts a fresh V2 namespace because
retired V1 history cannot be recovered from survivors. Additive import uses the
real destination's checked monotone authority and remaps all imported identities;
no identity-preserving import is supported. Old cursors remain captured conversion
input and explicit replacement receipts. The new persisted high-water advances
for every minted native entity and retains destination history. This step does
not close the remaining six song-cursor/full-open obligations or claim to recover
retired source history. Never overwrite the real native floor with old counters.

Actual arrangement placements have no saved placement ID. Give every captured
occurrence a source index for reporting, allocate a fresh PlacementId for each
occurrence, preserve duplicate/coincident multiplicity and source tie order, and
join patterns/tracks through typed maps. Source index is a capture occurrence
address, never a persisted native identity or a reconciliation rule. Retain exact
start, optional length including zero, Clip/Repeat, transpose and gain; reject
invalid scalar or checked end overflow rather than applying saturating arithmetic.

## Note semantics and unsupported joins

Preserve hidden onsets, absent duration versus explicit zero, pitch, velocity,
legato, both glide-from variants/interpolations, vibrato, accent, gate, ghost,
probability and all ornament meanings/defaults. Finite binary32 values pass
checked native units; legacy Velocity/NormalizedValue own explicit saturation,
which is reported with raw input retained. Negative times/rates/gain or nonfinite
values refuse rather than relying on incidental legacy arithmetic. An empty
expression block follows actual V1 normalized() semantics and gets an explicit
normalization receipt; raw content is retained. Source ornament count0/1 and
spacing0 remain authored no-op/minimum-gap intent, not repaired to defaults.

Editor NoteLane maps to NoteLaneIntent under the new NoteId, independently of
track/source identity. The master's accepted vestigial per-note-track removal
applies only after actual playback controls establish that Note.track never
selects a source: arrangement placement track and its instrument supply context.
Keep the exact nullable raw track in a RemovedVestigial receipt; do not turn it
into lane or concrete dependency in a reusable pattern. Static searches alone do
not qualify this conclusion; vary absent/alternate/dangling source values in an
actual V1 sequencer control and observe identical events with placement track.

Nonempty pattern automation, rack processors, pattern/note graph references must
refuse explicitly before publication until their complete typed graph/timing
joins are integrated. An empty supported pattern subset is not full legacy
conversion: root graph pools, repeating fixed-target automation law, pending
Chord/Arp contracts and full Note/Mod/editor obligations remain open. Do not
silently drop unsupported fragments or claim their semantic equivalence.

## One real owner and required verification

Add an additive request containing the existing song request plus captured
timeline. Reuse private mixer staging, append song state, then timeline state
using the staged mixer track map, and perform existing sealed library/graph-set
capture and whole-root validation once. No temporary owner, public arbitrary
candidate/floor or intermediate snapshot. Preserve old import behavior. Typed
reports for patterns, scoped notes, placements and fields join all existing
song/mixer/instrument/library/graph receipts through one checked snapshot.

Test actual V1 serde/default/saturation controls, per-note track playback,
all nested enums and note lanes, scoped duplicate note IDs across patterns,
source reordering and explicit note order, repeated placements, cursor refusal,
missing/duplicate/unknown/invalid fields and exact/one-over caps. Test strict
reload/central independent copy, every smaller measured identity budget, foreign/
stale/late failure and original-root/floor preservation. A new named common Core
witness must import real source patterns/notes/placements with song/mixer data,
then immediately render nonzero audio after one publication with no native edit.
Keep the application Project-only and Core use in the existing named oracle.

Before implementation obtain a fresh design consultation on cursor replacement,
vestigial track controls, occurrence multiplicity, source saturation/defaults and
private staging. Final code/semantic reviews, complete repository gate, normal
consumer controls, both pending-proposal compositions and fast documentation
checks remain required. Qualifying readers are unavailable under the existing
recorded condition; the fresh same-family branch-only waiver cannot qualify a
merge or release. Full master five checked/three open remain unchanged.


## Actual source controls discovered during implementation

Placed and orphan-preview controls vary absent/null/matching/alternate/dangling
Note.track and observe identical complete V1 event arrays, with the explicit
placement or preview source and track context. This qualifies the scoped
vestigial disposition; source track is retained raw in its receipt and does not
become a reusable-pattern dependency.

Actual Ornament serde demonstrates that {} is not simply Ornament::default():
the explicit member serde(default) on dynamics invokes OrnamentDynamics::default
(Flat), overriding the struct-level Ornament default (Crescendo). The converter
uses Flat when dynamics is absent, with a control against actual serde. Other
whole-object/member defaults and all explicit dynamics variants remain separate.
The initial constructor-based assertion failed and is excluded. No existing V1
reader/default or native model is changed.

Actual V1 PlacementLoopMode serializes snake_case clip/repeat. Its enum names
are not the wire tokens. A direct actual-serde control rejected an initial
PascalCase fixture, which is excluded; the converter now requires the actual
lowercase source vocabulary and defaults to repeat. Native loop vocabulary is
already lowercase, so no invented source alias is admitted.


## Final verification scope

Eight new application tests pass, including actual V1 playback/serde controls,
all nested enum projections, exact and one-over source caps, scoped identities,
source-order ties, zero/absent duration, hidden notes, explicit loop modes,
strict reload, independent copy and every smaller full allocation budget.
The new named Project/Core source-timeline witness starts with no native
patterns, placements or tracks, imports one real source pattern/note/placement
with the existing song/mixer/library/graph data, and immediately produces the
independently authored nonzero ramp audio after one publication. No native
pattern/placement scaffold or post-publication edit supplies its notes.
The existing song-only audio regression remains and the full bridge suite has25
tests. Application/Core dependency controls and manifests remain unchanged.

Development failures are excluded: initial strict JSON API names in a test were
corrected to the existing decode_json/CanonicalJson interface; actual serde
corrected ornament dynamics and placement loop vocabulary as above; the first
Core run overlapped the loop-vocabulary repair and was superseded by the passing
full25-test bridge. Clippy's test initializer diagnostic was repaired without an
allowance. Final complete delivery gates and both full-tree private proposal
compositions run only on the finalized source bytes.


## Negative-case repair from the uncommitted review

The first fresh code reader found P2: a mutation using pointer_mut on an absent
optional field inserted an unrelated unknown pattern field instead. Those cases
passed without probing the intended processors/graph/glide/expression/ornament/
loop boundary. The repair inserts each value into its actual parent object and
asserts that the intended pointer contains that value before invoking import.
No production code changes. The partially completed gate/proposal runs are
excluded; the active compiler commands finish before stopping their drivers.
Obtain a focused fresh review of this evidence repair and repeat all34 commands
and both private compositions on final bytes. A zero review exit alone does not
accept the reported finding.


## Recorded result

Eight new application tests bring that suite to122; one new named Project/Core
source-timeline witness brings the bridge suite to25. The final frozen source
passes all34 complete repository/evidence/configuration/MSRV and isolated Core
commands, including548 Core library tests and one ignored, plus ten checks in
two complete private proposal compositions. The original six proposal patches
and existing editor supplement remain unchanged and unapplied to Main.

Actual V1 controls verify note-track independence for arranged and orphan-preview
events, source defaults/units/enum vocabulary, positive and zero/absent durations,
hidden notes and all nested authored note fields. Fresh typed maps distinguish
local note IDs across patterns; explicit note order and duplicate placement
multiplicity survive source reorder, strict reload and central independent copy.
Every smaller full identity budget and foreign/stale/late graph failure leaves
the real live document/revision/assets/floor unchanged; exact demand succeeds.

The new nonzero audio witness starts without native patterns, placements or
tracks and imports its actual V1 pattern/note/arrangement with the song, mixer,
instrument, sealed library and graph set. The note starts at960 inside the
explicitly accepted90-to180 period ramp, its pattern lasts3840 ticks, and44100
frames rendered with stop4000 match the independently authored half-amplitude
reference immediately after one publication. No native note scaffold or later
edit supplies the imported timeline. The previous song-only regression remains.

The first code review found P2 in negative-test mutation, with no concrete
production defect. The finding was reported, repaired at each intended parent
object with an asserted pointer, and accepted by a focused fresh reread. All
partial first gate/proposal runs and development failures above are excluded;
only final reruns on the repaired source support this result. Fresh design,
code/focused and final semantic reads use the documented same-family branch-only
waiver because qualifying readers remain unavailable; it cannot qualify merge
or release. Fast documentation52unit/diff results, final semantic outcome and
exact frozen inputs are recorded in the
[quality results](reviews/phase-10a-timeline-source-quality-results.json) and
[full-tree proposal proof](reviews/phase-10a-timeline-source-patch-application-results.json).

Nonempty source pattern automation/rack/graph references explicitly refuse;
complete graph-pool/automation/editor/full-root conversion and the remaining
six song-cursor obligations remain required. Captured value reconstruction is
not all-domain V1 timing/random/DSP parity. Full Work/P07 and sampler/compiler/
service/lifetime qualification still bind. Five master exits stay checked and
three open. No phase exit, staging, commit or merge is claimed.
