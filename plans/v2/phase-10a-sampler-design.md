# Phase 10A multizone sampler design draft

Status: independently consulted staged migration. The standalone selector is
qualified; the active singleton map/player migration below is implemented and
qualified against its legacy baseline. Full multizone integration remains blocked. This does not
amend ADR-0026, enable multiple zones in the renderer, change a wire/persisted
contract, or accept the sampler exit. Current MapBeyondOneZone refusal remains.
No unsafe code or shipping dependency is proposed. The full voice/project/GUI
criterion remains binding.

## Baseline that required migration

At the baseline before the bounded migration, Core SampleMap already held
Vec<SampleZone>, while PreparedNode::Sampler flattened one zone into its common
record and NodeState had no selected-zone cursor. The gate used one range and
scalar ONE, and compilation bound one root frequency. The bounded migration
below replaces that storage and qualifies the legacy player against it. A full
multizone consumer still needs the proposed selection/context contracts. Mere
EditorMetadata preservation proves none of those runtime paths.

## Proposed full multizone map and player shape

Use one immutable prepared map representation for both one and multiple zones.
A PreparedSamplerZone contains the existing resolved sample slot, ranges, root,
root frequency in the owning scope's tuning, precomputed fine factor, region,
loop and gain. PreparedSamplerMap owns its ordered zone array and an explicitly
named selection index. A sampler's common node controls (level/sensitivity,
start offset/play mode/direction) remain separate from per-zone data. PCM is
still owned once per plan through the existing prepared sample table.

The player shape is the same for every zone count: a cursor belonging to that
prepared map, stored pitch frequency, position/rate/velocity, playback/fade and
held gate. No zone count or PCM buffer becomes per-voice heap ownership. Selecting
a zone changes the cursor and uses the selected zone's root and playback bounds;
it does not change the player type or resize voice storage. The initial one-zone
consumer must use this same shape before a two-zone consumer can be qualified.
Adding a parallel prototype without migrating that consumer is insufficient.

A cursor is a typed local array slot, never an authored SampleZoneId or persistent
identity. It is valid only against its originating immutable prepared map. A
render-side selection packet also carries existing plan/node/occurrence ownership
until it reaches the matching physical voice row. The kernel receives the local
slot only after those owners are checked. Public/private APIs must prevent a
slot from another map/plan being treated as a valid selection by equal ordinal.

## Selection component

The first component is explicitly FirstMatch, not a silent change to ADR-0026's
undecided Core multi-zone policy. It is independently preparable/testable while
production admission still refuses more than one zone. Project's current policy
is one prospective consumer, not authority to change all Core behavior implicitly.

For each of 128 keys, prepare ordered velocity intervals. Use the monotonic bit
codes of nonnegative finite binary32 values in [0,1], canonicalizing both signed
zeros to code zero. This avoids discretizing live float velocities to MIDI steps.
Include zero, each applicable lower endpoint, each inclusive upper endpoint plus
one code, and the domain end sentinel. Between adjacent boundaries the set of
matching authored zones is constant; select its first authored zone or a gap.
Merge adjacent intervals with equal results. A query binary-searches interval
upper codes and returns a borrowed selector-bound token or explicit no-match. Its storage
is immutable, and query contains no allocation, lock, I/O or logging.

Preparation must preflight checked worst-case work and storage from the zone
count before allocating: at most 2N+1 intervals per key, no more than the finite
velocity-code domain; straightforward construction examines at most
128*(2N+1)*N candidate ranges. The prototype takes explicit typed limits for zone
count, preparation work, scratch bytes and prepared bytes; it has no arbitrary
implicit default. Accounting includes fixed owner/header arrays, boundaries,
interval payloads and allocated capacity, rather than only their used lengths.
Fallible reservation errors are propagated. Excess/overflow refuses before any
partially prepared object escapes. Later profile integration must use existing
memory/work admission authority; a standalone caller-supplied prototype budget
is not a renderer resource certificate.

Interval counts fit u32 and queries perform at most 32 interval comparisons per
key; keys are validated 0..127. Preparation enforces this structural bound. The
query never linearly walks authored zones. Tests must cover endpoint neighbors,
both zero signs, overlap priority, keys outside ranges, gaps, one/two/empty maps,
all keys, limits/overflow and agreement with a simple independent range oracle.
Numerical selection is exact in the existing float domain, not a timing claim.

## Sample-positioned selection and existing controls

Do not encode a zone ordinal into ParameterValue or reinterpret scalar ONE.
Keep existing gate/pitch/velocity meanings. Introduce a separate typed internal
sampler-context item (not an external command or wire field), selected from the
note's key and velocity while render/hot still has both. It is prepared against
the current plan and routed to the note's physical voice instance. It cannot
be a quantum-boundary mutation: two notes at different offsets in one quantum
must see their own selection at their own frame.

The eventual timed-control representation must distinguish context selection
from scalar parameter controls. A note-start group applies reset/release for the
retired occurrence, then selection, then the existing effective pitch/velocity
and gate controls at the same frame. Explicit ordering must survive scratch
sorting and aliases; relying on the current trigger-first declaration is invalid.
Pitch still flows through the existing effective parameter layers (including
bend), and selected root/fine tuning is used when turning that pitch into rate.
A combined start packet that bypasses those layers is not permitted.

The stored pitch makes selection/root changes independent of which scalar
control was most recently received. All controls for a frame complete before
that frame is emitted. Crop/loop/sample and rate must be read from the new zone
on the very first emitted frame, including a nonzero start offset.

First admission is limited to qualified polyphonic note-start lifetimes. Selection
is made on a genuine fresh trigger and held through its release/fade. A no-match
starts no sample and increments the existing out-of-zone diagnostic. A new voice
must not retain an old occupant's sample on a miss. Multi-zone legato, mono held-
key retargeting, and direct keyless scalar triggering remain named refusals until
their laws are separately qualified; no current one-zone law is changed by this
proposal. The one-zone path retains its existing scalar controls and trigger law.
These exclusions need actual compiler/command admission, not comments or silence.

Every added internal context item is counted in note expansion, timed scratch,
capacity admission and event work. Equal-time reset/selection/pitch/gate tests,
voice stealing, note-off/fade, release reassignment, seek and history reconstruction
must cover this item. The proposed seek cut is not established by current code: existing boundary
trigger-down starts a fade or is ignored in OneShot. A separate reset/cut and
cursor-clearing mechanism must be defined; scalar history cannot restore a
selection. Integration remains blocked on this contract.

## Retirement and state transfer

Prepared zone/sample storage belongs to its plan for as long as any renderer or
retired voice reads it. PCM leases obey existing plan retirement. A local zone
cursor is never copied into a new plan by ordinal. Current sampler voice state
is excluded from global migration; keep that refusal. New-plan voices initialize
from the new map; old-plan voices retain their old map while retiring. Any later
compatible sampler-state transfer needs an explicit zone/asset/tuning mapping
and its own admission proof. This proposal does not extend transfer eligibility.

## GUI model boundary

Canonical source remains SamplerDefinition.map -> SampleMapId -> ordered zones
with stable SampleZoneId/SampleId, plus the current graph/node/layout IDs. Define
a non-serializable editor projection over those exact public authored types:
map rows use SampleZoneId, waveform content uses the selected zone's SampleId and
canonical asset lease, controls use SampleZoneSettings, and all node layout stays
in EditorMetadata. One and multiple zones use the same projection/row type.
A missing/removed selected zone is explicit absence; never reuse its vector row.
Transient selection, waveform caches and leases are not canonical project data.

The projection is not a second editable project model. It emits typed zone
intent for the later Application operation boundary; it cannot publish a mutable
candidate directly. The [native editor component](inventories/sample-map-editor-boundary.md)
now implements this map projection and an actual non-shipping egui consumer.
It renders one/two zones with the same source/view/row types, tests real pointer
interactions through a privileged host, and preserves the sampler node/layout.
Component source reviews, the full Main gate and four focused model
compositions pass under explicit review waivers. The verification record is
[the editor result](reviews/phase-10a-sample-editor-quality-results.json). No shipping native
GUI is enabled and the legacy SampleSelect path is unchanged. Runtime contracts
still block the full exit; no shipping dependency or wire change is authorized.

## Stopping and qualification

A prepared selector alone does not accept the sampler exit. The generic map/player,
frame-positioned ownership/ordering, resource charges/refusals and editor projection
must be implemented or supported by a complete reviewed design proof; unfilled
contracts block acceptance. Actual multi-zone rendering remains refused until
all runtime admission and conformance checks pass. No new policy is activated by
this draft. A qualifying independent design consultation is required before the
real-time implementation; final uncommitted review/gates remain risk-selected.


## Consultation findings and component contract

The consultation permits only the standalone selector. Runtime integration stays
blocked on: singleton keyless cursor initialization and legacy miss/tail behavior;
modulation/direct SetParameter/history/ScopedParameterRestore trigger routes;
the prepared table's plan-side home and scope-specific root-frequency storage;
actual scratch tie sorting/order rather than a stated ordering wish; seek cut
versus ordinary release; IR-side resource estimation before lower allocates;
canonical pitch_tracking and combined node/zone fine tuning; explicit Core
policy carriage; and a non-circular GUI model baseline/falsifier. None is solved
by the component. The earlier generic-player sections are design requirements,
not a complete implementation contract or permission to change one-zone laws.

The component owns copied Core SampleZone data and flattened per-key interval
runs. A returned choice borrows its originating selector. Dereference through
another selector fails explicitly; no public free slot/ordinal is exposed. It
cannot become a voice cursor type by default. The selector has no plan/kernel,
parameter, Project or GUI dependency, and no production admission call site.

Both query velocities and range endpoints canonicalize signed zero. Construction
uses an explicit selection sort, not an unaccounted library sort. Define one
logical work unit for each fixed bounded builder step: source-zone copy; key
setup/finalization; endpoint bookkeeping; sorting comparison/swap; interval
bookkeeping; candidate range evaluation; and merge/emission. No variable builder
loop is outside that accounting. This is not wall-clock, allocator or CPU-cycle
accounting. With B=2N+2, a conservative bound is
N + 128*(4 + 3N + B*(B-1)/2 + B + (B-1)*(N+2)).
The builder checks this bound before allocating and also charges actual steps.
No dedupe pass is hidden: equal adjacent endpoints are skipped in the accounted
interval pass. The full profile/work-row integration is still open.

Preflight checks requested retained/scratch layouts before any reservation.
Fallible exact reservations may return extra capacity: measure that capacity,
refuse and drop if either byte cap is exceeded, before building or publishing.
Keep reserved capacity after merging; do not shrink/reallocate. Retained charges
include the selector/header/row array and actual zone/run vector capacities;
scratch charges include its vector header and actual boundary capacity. The
caller already owns the input map. Allocator metadata/RSS rounding is outside
this logical-layout budget. It is not a strict process-RSS or temporary allocator
peak guarantee, and is not a renderer resource certificate. No partially prepared
selector escapes on reservation, overflow, capacity or work failure.

The query and checked choice dereference are allocation-free from their first
call, verified with the existing library allocation guard; no new unsafe harness
is introduced. Keys/velocities are typed, rows are private and immutable, and a
u32 segment-count bound makes binary lookup at most 32 interval comparisons.
The prototype does not expand the renderer purity region or admit a new event.

## Bounded next migration: active singleton through a generic map/player

Status: author proposal requiring a new independent design consultation before
real-time code changes. This is narrower than enabling the unresolved multizone
runtime, but it replaces an actual one-zone-specific prepared representation.
It is not an alternate test-only player. It cannot close the sampler exit alone.

The existing accepted Core input remains exactly one zone, forward direction,
stream-rate PCM and the existing loop constraints. Preserve all existing scalar
trigger/pitch/velocity/modulation/SetParameter/restore routes and ordering. The
new player starts/reset with zone zero of its one-zone map; a keyless trigger
therefore has the same zone as today. Note-range filtering still writes no
trigger on a miss while pitch/velocity continue, including any legacy tail.
Ordinary release, OneShot/Sustain/Loop behavior and seek's existing trigger-down
behavior are unchanged. No selection/context item or new gate law is added.
The multizone/legato/keyless policies of the larger draft remain unimplemented.

### Revised migration contract after the Trigger repair

This section supersedes the original bounded-migration draft read by the first
consultation. The qualified Trigger fix is the baseline; its corrected multivoice
range behavior must remain. Generic map/player storage is a necessary migration
step toward the full sampler requirement, not acceptance of that requirement.
The standalone selector stays outside admission and rendering for this step.

### Storage and preparation

PreparedSamplerMap and PreparedSamplerZone are public opaque types with private
fields, crate-only preparation, and no serialization. The map owns an immutable
boxed ordered zone slice. Each zone holds the existing SampleSlot, key/velocity
ranges, root key/frequency, fine factor, region, loop and gain. SamplerMapSlot is
a public opaque PlanId plus local map index, with a crate-only constructor.
PreparedNode::Sampler remains Copy and carries that map slot plus the existing
common level/sensitivity/start-offset/play-mode fields. CompiledPlan owns a
boxed map slice, so retained record count equals length before publication. PCM retains its current
separate content-deduplicated table. Maps are per sampler node, without dedup,
because the same authored map can have different root frequencies in two scopes.

NodeState::Sampler adds a public opaque fixed cursor whose private fields are
its map slot and typed local zone index. Its crate-only production constructor
always selects zone zero. A nonzero-zone constructor is cfg(test) only and checks
that the zone exists in the selected map. No production command, serialized
input, restore path or control changes this cursor. Existing player position,
rate, velocity, playback, fade and held fields remain. No voice owns a vector.

Each node prepare call receives a mutable control-side PrepareContext constructed
inside the lowering loop with that node's optional scope tuning, plan identity,
and the map builder. Other preparer signatures change mechanically. Sampler
preparation preserves direction/map-count/sample/rate/loop validation order and
appends no map until every refusal check passes. Root frequency is prepared with
that node's scope tuning, with the existing zero root when absent; the old
post-prepare root assignment is removed. No claim that absent tuning always
produces silence is made. Note-scope admission still refuses absent tuning.
The temporary map builder reserves the sampler-node count before appending,
then converts into a boxed slice; no spare vector capacity remains in the plan. Temporary allocator capacity/peak compiler RSS are not
renderer memory certificates; allocation remains off the audio thread.

### Early resource estimate and attribution

Keep GraphIr::sample_bytes unchanged: distinct PCM data plus one SampleSlot per
sampler node. The new additional map charge is the logical map-record header
plus ordered zone payloads, minus that already-charged one SampleSlot, floored at zero separately for each
node. A missing map adds zero new map bytes; an empty map uses its header and
zero zone payloads before that per-node floor. Neither case may reduce another
node's charge.
For every admitted singleton, combined sample_bytes plus additional map bytes
therefore counts each actual SampleSlot exactly once, alongside every new map
header/zone field. Tests must tie the combined charge to the representation and
prove low-memory refusal before map preparation. Rewrite the existing
equal_samples_are_held_once_and_the_charge_is_what_the_plan_holds witness to
check combined attribution, and correct the sample_bytes prose about the slot
now residing in a prepared zone. Checked arithmetic falls back to the maximum resource amount on overflow,
without subtracting from that maximum sentinel; the existing finite-profile
resource-limit policy then applies. No universal overflow-refusal claim is made
for a custom maximum-limit profile. Unsupported shapes remain refused during
lowering even if the sentinel fits such a profile. No wrapping arithmetic or
floating resource unit is added.

All three build_report inputs include the extra map bytes before lower can
allocate maps. The estimate uses the IR map's full authored zone count even for
unsupported multizone input. A memory refusal may consequently precede the
lowering-time MapBeyondOneZone/direction/rate/loop refusal when the budget is too
small. With adequate memory the same named unsupported-input refusals remain.
Invalid/missing maps are never admitted; exact held-storage claims apply to
admitted singleton maps. ResourceReport row meanings/units/policy stay unchanged.

Static per-node charging still uses the entire PreparedNode/NodeState enum size;
shrinking one sampler payload can change the width/contributor of every record.
Update the Sampler declaration's hand-written prepared/state payload tuples to
its map-slot/common fields and cursor/player fields. Keep the widest-payload
guard tests intact; do not weaken them to accommodate stale figures. host_table_bytes
must separately include both boxed-map length times map-header size and each
boxed zone payload; its conservative overlap with renderer rows is unchanged.
The two-level host attribution must not omit the nested zone arrays. No selector
interval table, new preparation-work resource or peak-RSS claim is introduced.

### Bounded read path and fallback

NodeResources/NodeIo gain a public Default empty SamplerMapResources view. Its
private fields are the optional owning PlanId and borrowed map slice. The render
walk supplies the actual plan owner/table. A separately testable resolver checks
that cursor.map equals the PreparedNode map slot, slot.plan equals the view owner,
map/zone indices are in bounds, and the selected SampleSlot has the same owner.
It returns Option of a borrowed prepared zone, with no allocation or operation
scan. Default resources, a foreign plan with equal local indices, a foreign map
cursor or an invalid index return None before the kernel reads any zone fields.

The kernel resolves once before the sample loop and otherwise preserves scalar
controls/arithmetic. Unavailable map/sample resources fill the output with zero
and return before controls are consumed, retaining position/rate/velocity/playback/
fade/held/cursor exactly like the existing unavailable-sample fallback. This is
not an observable corruption diagnostic from the void kernel; tests inspect the
resolver refusal and fallback output/state separately. Trigger uses the checked
NotePreparedBinding and owner-checked map slot to read zone zero directly
without per-voice state, and returns no write
on missing/foreign resources. Its existing internal caller counts that absence
as outside-zone; no separate new corruption counter is claimed.

Reset in the sample loop rebuilds only legacy SamplerRun fields and leaves the
zone-zero cursor unchanged. NodeState::initial creates that cursor. Keyless
trigger, pitch/velocity changes on a missed note, legacy fading tails, start
threshold/interpolation/loop math, and seek/restoration laws remain unchanged.
Kernel-only tests may build two-zone data and independent checked cursors to show
that the same player representation reads either zone; these are representation
witnesses, not multizone timeline selection or compiler admission. Only cfg(test)
can choose a nonzero cursor until those other runtime contracts are qualified.

### Continuation, retirement and stopping rule

Both exact and structural continuation explicitly refuse either nonempty sampler
map bank, in addition to the current sample/script exclusions. Classify the new
field in the exhaustive CompiledPlan destructure. Global migration remains unable
to copy samplers. This prevents cursor copying into another plan regardless of
sample-table accidents. Existing old-plan renderers retain maps with their plan;
no callback clones or drops a new map owner. The compiler's public opaque binding
and the resource view enforce plan identity independently of equal local indices.

Update every repository-local kernel-interface consumer, including stereo tests
and EVD-0009/EVD-0010 examples. Their recorded figures remain pinned to their
recorded source revision; compiling an updated harness does not reproduce or
requalify those measurements on a changed layout. Do not edit recorded figures
to fit the new representation without a separately controlled measurement.

Falsifiers are any drift from the qualified legacy singleton render and miss-
diagnostic baseline (resource figures/contributors intentionally change); a new trigger route, seek or reset law; double-charged SampleSlot or
omitted nested host payload; allocation before the logical immutable preflight;
incorrect shared-map root tuning; accepted foreign map/cursor/PCM owner; a copied
sampler cursor through continuation; any allocation/lock/log in rendering; a
production-reachable nonzero cursor; or a kernel-only witness described as
admitted multizone support. Resolve design blockers before real-time editing,
then obtain final independent uncommitted review and the complete repository gate.
No shipping edge, unsafe, persisted/wire change, policy or context protocol is
authorized by this migration. The full Phase 10A sampler requirement stays open.


### Consultation outcome and first isolated repair

The bounded migration consultation completed successfully as a review process,
but found five blocking issues. The active code still uses the old one-zone
player. The blockers are: an existing state/prepared index mix-up in Trigger;
public kernel fields require public opaque slot/view types; both exact and
structural continuation must explicitly refuse nonempty map banks; zone-count
refusal precedence and existing SampleSlot attribution must avoid double charge;
and missing/foreign-map fallbacks must specify unwritten trigger diagnostics and
silent kernel state retention. Nested host-table bytes, enum-wide record sizes,
and evidence-example provenance also need explicit treatment before migration.
The complete read is /tmp/pertylizer-10a-singleton-map-design-consult.txt (exit 0).

First isolate and fix the existing Trigger bug, as framed in phase-10a-work.md.
A three-voice fixture with an earlier voice node reproduces the defect before
repair: key 59 is accepted by a zone restricted to 60..64. Bind a PreparedSlot
off-thread instead of interpreting NodeSlot as an immutable-record address.
This corrects the documented range contract, deliberately changing the defective
accepted trace. It does not implement the proposed prepared map/player migration,
enable two zones, or resolve the remaining migration blockers. Exact and
structural continuation must validate their own prepared bindings, with matched
structural bindings normalized across different local prepared indices.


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


### Revised migration consultation outcome

The focused reread in /tmp/pertylizer-10a-map-revised-design-review.txt (exit 0)
finds no remaining blocking contract hole; real-time implementation may start
with author repairs to accounting/wording. The text now fixes the retained bank
as a boxed slice, specifies per-node floored subtraction and missing/empty-map
figures, preserves existing limit/refusal precedence including missing sample
resources, keeps the widest-payload tests intact while updating declarations,
names the existing combined-charge witness, and separates render/miss diagnostics
from changed resource figures. Trigger reads zone zero without voice state.
The reader did not author the frames or delegate. Final uncommitted review and
complete verification are still required; no extra phase exit is accepted.


Implementation-time source verification corrects one consultation premise:
GraphIrBuilder::build rejects unknown node map references (UnknownSampleMap) and
unknown zone sample references before compilation. Missing-map/sample branches
in prepare_sampler are defensive preparation faults, not normally constructible
compiler inputs. The additional-bytes helper still defines missing-map zero and
per-node floored empty-map handling; it cannot reduce a valid node's estimate.
Constructor rejection is tested explicitly. No new accepted input is introduced.


The final code read finds no correctness, real-time, retirement or identity defect,
but blocks the resource-evidence claim on weak tests. Author repair counts the
reported immutable row against held renderer records/input bindings/PCM/maps;
uses a counterfactual no-map limit and an initial structural-refusal report;
and sets the unsupported-zone limit to the physically held singleton estimate.
The reset fixture now spans two quanta and asserts Playing before reset, rather
than ending the region before the reset arrives. The EVD-0010 opening sentence
is repaired. These evidence repairs require focused independent reread and
renewed verification. No production behavior or phase-exit conclusion changes.


### Bounded migration qualification

The active singleton now uses the generic plan-owned maps and fixed cursors.
The production code read found no correctness, real-time, retirement or identity
defect. Its four evidence/document findings are closed by the focused reread;
all exact-source complete/targeted gates and restoration checks pass in
reviews/phase-10a-sampler-map-quality-results.json. The final private must_use
annotation is recorded as a mechanical author audit and covered by a renewed
complete gate. The ten new tests preserve the existing widest-payload guards,
retain all 20 legacy sampler oracles and add meaningful map/resource/reset/owner
witnesses. The hot resolver is scanned rather than hidden behind a call-name
waiver. Historical EVD figures remain pinned; compiling new borrow bundles does
not constitute a new timing measurement.

The qualification is limited to the active singleton representation. Compiler
admission remains MapBeyondOneZone, and a nonzero cursor constructor is cfg(test)
only. Full multizone selection/context/order/seek/policy and actual GUI/Project
adapter requirements remain open. No additional Phase 10A exit is accepted.

## Active player loop-work repair — 2026-10-24

The active singleton player now uses the
[bounded loop advance](phase-10a-sampler-loop-bound.md). This explicitly amends
ADR-0026 only for multiple-wrap rounding: one subtraction followed, if needed,
by a remainder replaces repeated subtraction that can stop progressing at an
admitted finite pitch. The old one-wrap oracle suite remains bit-exact. This
repair does not enable multizone selection or close the full sampler exit.

## Common player retains effective pitch — 2026-10-24

The active common player now implements the
[effective-pitch invariant](phase-10a-sampler-pitch-state.md). It retains the
last composed Frequency and derives rate from the currently resolved zone
at quantum entry and every positioned pitch write. An owner-checked test-only
rebind proves that distinct roots/fine/PCM share that same state shape without
a new pitch write or reverse reconstruction from a rounded rate. The actual
singleton consumer preserves its audio arithmetic and scalar routes.
No production cursor-selection or timed context packet is added; those remaining
contracts and the complete multizone/Project-to-Core integration still block
the sampler exit. The verification record explicitly records the review waiver.

## Integrated runtime proposal — 2026-10-24

The [timed-selection implementation proposal](phase-10a-sampler-runtime-integration.md)
resolves the earlier frame's trigger-capability, mixed coverage and exclusive
catch-up design holes. It specifies explicit policy/profile admission, typed
selection/miss/cut items, stable action order, resource aggregation and the
Project-to-Core bridge. The [consultation record](reviews/phase-10a-sampler-runtime-design-results.json)
records findings, repairs and same-family waivers. This proposal supersedes
conflicting earlier draft choices (especially hiding trigger addresses), not
current admitted behavior. Implementation and the required actual consumers,
conformance witnesses and final review/gates remain outstanding. No phase exit
or multizone enablement follows from the design read.

## Actual timed control runs bounded — 2026-10-24

The active renderer now implements the
[actual-filled control-run invariant](phase-10a-timed-control-runs.md).
Unwritten capacity cannot replay a prior quantum's sampler trigger, and a node
cannot append into the following node's reserved run. Public range-miss and
isolated node/global shortage witnesses pass with correct allocation/counter
behavior. This is an existing renderer-contract repair, not activation of the
full timed-selection proposal. The proposal remains unimplemented.
