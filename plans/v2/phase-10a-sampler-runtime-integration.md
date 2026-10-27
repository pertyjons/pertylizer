# Phase 10A sampler timed-selection integration proposal

Status: integrated runtime implementation in progress, following the reviewed
proposal under the explicit fresh-context same-family waiver. This is not
sampler/phase acceptance. The working tree now has explicit FirstMatch admission,
typed timed selection, common-player zone changes and compiled transport cuts;
its final uncommitted review and risk-selected gates remain open. Legacy maps
retain singleton admission and host profiles disable selection by default. The
renderer's actual-filled control-run prerequisite is
[qualified separately](phase-10a-timed-control-runs.md).
A nonshipping captured Project-to-Core conformance bridge now renders the same
canonical map with one/two zones and checks PCM-budget and node-cents refusals.
Complete all required witnesses and saved-performance lowering before acceptance;
a parallel player is insufficient.

Falsifier: an accepted two-zone note can read the wrong owner/zone/root at its
first frame, a miss or seek can resurrect an old sample, scalar composition can
be bypassed, or actual retained/scratch/work allocations can exceed admission.
Any unfilled item below blocks acceptance. Optional implementation detail does not.

## Explicit policies and common shape

Keep SampleMap::new(zones) as the legacy singleton-admission policy. Add an
explicit Core FirstMatch construction/policy (Rust-only, no serde/wire). Only
an explicitly enabled host profile admits it. A canonical Project FirstMatch
map lowers through this explicit policy; it cannot silently change every Core
consumer. Empty maps remain valid editing data but receive a named runtime
refusal, as the existing zero-zone refusal does. Reverse/PingPong and source-rate
mismatch remain explicit refusals. Every zone is validated, not only a zone a
particular test note happens to select.

One/two zones retain PreparedNode::Sampler, PreparedSamplerMap and the same
NodeState::Sampler (cursor, retained effective pitch, derived rate, position,
velocity/playback/fade/held). No additional per-voice heap owner or new player
variant is needed. Idle may retain an owner-valid previous cursor; multi-zone
scalar gate-on is inaccessible, so idle cannot reanimate it without a new
note-context selection. Miss and cut explicitly reset the player before any
same-frame composed pitch/velocity writes. No cursor is transferred across plans.

The initial FirstMatch consumer accepts the Core's existing allocator-backed
fresh occurrence starts, including steals, rather than claiming V1 legato or a
saved mono-held-key performance lowerer. A Core map needs a playable voice-island
consumer; a global/keyless map is refused. This does not declare the complete
Phase 10A Work goal done while saved performance lowering remains unqualified.

## Typed timed items and order

Replace the scratch element with offset plus a typed action: Scalar {control,
value}, SamplerSelection {opaque map/cursor or explicit Miss}, SamplerCut.
Do not store ordinals in ParameterValue. Migrate every scalar kernel/caller to
the scalar branch; only the sampler consumes selection/cut. A scalar kernel
never interprets a context as a parameter. Keep the whole implementation in
scanned code, including the selector's pure query/resolve functions, moved to a
hot.rs file if needed. Do not whitelist an allocating selector module by name.

Render/hot selects while it owns the note key/velocity and validated
NotePreparedBinding. A checked selector token exposes a crate-private typed
ordinal only after owner validation; no linear zone scan or value equality is
used to translate it. Prepared map constructs a cursor only for its own plan,
map and in-bounds zone/sample owner. Context emission uses the note's physical
parameter row, not its shared prepared slot. The kernel validates that cursor
against its prepared map and current resources before reading PCM.

Within each resolved event, emit selection/miss before scalar note magnitudes.
Retain the event scratch's (sample position, arrival) order and the counting
sort's stable node-local append order. A steal's existing retirement/reset
sequence must precede the displaced new note start. Each frame consumes ALL
its actions before emission; scalar pitch/velocity/gate remain composed through
the current SlotState path, including modulation, override and expression. A
selection updates the source and rederives rate from stored effective pitch;
the following pitch write can then update both. A fresh gate uses the selected
zone's region and start offset on that first frame. Two starts at different
positions in a quantum must observe their own maps/PCM, not the final selection.
Same-position starts are applied in established arrival order.

A miss resets playback/held/fade/pitch/rate and counts exactly one out-of-zone
diagnostic per affected sampler. Its scalar trigger-on is omitted, while other
magnitudes can still update their composed slots. A later valid note selects
before its gate and cannot inherit the missed occupant. An invalid/foreign
context is a failed internal ownership check. Resolve its map/zone/PCM completely
before mutating cursor or player. On failure, zero output from the current frame
to quantum end and leave the action loop through the ordinary final state-store
path. Retain exactly the state reached BEFORE the invalid action, including valid
actions earlier in this same frame and all earlier emitted frames; consume no
later actions and commit no invalid cursor. Do not roll back earlier valid state,
turn ownership failure into no-match, or emit the preceding sample on failure.

## Scalar trigger capabilities and lifecycle

Preserve every legacy singleton route, including keyless trigger, modulation,
SetParameter, history restore, miss-tail behavior and ordinary release fade.
For explicit FirstMatch maps, retain trigger addresses and every physical row
for discovery and restoration coverage. Address visibility is NOT authority to
write: public note_magnitudes_of() returns NoteMagnitudeTarget.parameter, so a
caller can recover the slot regardless of address lookup. Introduce a typed
ParameterWritePolicy on compiler-owned parameter targets: Scalar or NoteContext.
FirstMatch triggers are NoteContext; singleton triggers remain Scalar. Public
clients cannot change the plan's immutable target policy. Keep the address list
complete, so host/mixed_targets.rs still covers every compiled row without a
second incomplete identity/coverage table.

A NoteContext target permits an external scalar gate-down of numeric zero,
including signed zero, but NEVER a nonzero SetParameter. At compiled stream
admission and raw live resolve_events, check that policy after existing owner/
slot/scope validation and before any slot mutation; reject/counter nonzero writes
with a named diagnostic. Apply it also to slots recovered from the public
magnitude API. Controller writes/restores and IR modulation of a NoteContext
target are refused regardless of value; authored automation/controller bindings
to that target are refused before publication. Other scalar pitch/velocity
targets remain Scalar. Zero is not permission to select or start a sample; it
retains ordinary gate-down behavior, which OneShot can ignore. Transport cuts
remain separate and stop OneShot explicitly.

This deliberately accepts caller-constructed zero writes as well as generated
exclusive catch-up zeroes. No trusted-origin bit or new external payload is
needed. Exclusive catch-up currently emits SetParameter (stream.rs:1338-1386;
schedule/hot.rs:563-578), while ScopedRestore is mixed-only; both routes satisfy
the same zero-only rule. Do NOT reject ordinary SetParameter zero while relying
on the mixed-only payload to restore an exclusive plan. Tests exercise exclusive
generated catch-up, a public caller zero, a nonzero caller through both public
slot accessors, and mixed zero/nonzero ScopedRestore.

For these targets admission also proves authored gate base zero, no controller
layer, no modulation edge and no per-note expression route to that trigger, so
zero composes to zero; a scalar zero cannot become a positive gate through an
unexamined layer. Private note expansion remains the only positive gate writer.
Neither hiding a constructor nor checking only a lowerer is a capability fence.

Private note expansion and ordinary note release are distinct engine-origin
routes and may write their internal trigger through existing composed helpers;
they are not external SetParameter. The public ScopedRestore payload receives
an explicit narrow rule: a NoteContext row accepts ONLY exact numeric zero,
after the existing plan/compiled-span validation, and rejects a nonzero restore
before any row in that group mutates. This matches exclusive SetParameter's
zero-only gate rule rather than granting restoration an implicit on capability. Controller restores to NoteContext rows
are refused. Generated catch-up must prove zero for these rows off-thread and
fail preparation before activation publication if its reconstruction yields
nonzero. Note edges do not enter trigger history (write_magnitudes already skips
triggers); external scalar writes can retain only zero, and its authored base
is zero. Do not silently substitute zero for a corrupt nonzero history.

Mixed restoration groups continue to derive from the complete parameter address
list and cover the same compiled row set. Derive a zero-only restoration rule
from each target's NoteContext policy, not from user-supplied strings or a second
unchecked mapping. Scoped restore validation enforces it; hidden/inaccessible
rows are not introduced. MixedTarget user automation/parameter bindings reject
NoteContext writes, while internal restoration coverage still includes these
rows. Preserve existing live/compiled partition checks, and test nonzero public
restores with valid slots/spans as well as stale/foreign spans. This closes the
actual magnitude-slot leak and the current mixed partition coverage failure,
rather than relying on the privacy of ParameterSlot constructors.

Ordinary release retains the selected sample through OneShot or its fade, using
existing gate-down semantics. A transport/mixed compiled-boundary cut differs:
queue SamplerCut for FirstMatch sampler rows in exactly the existing compiled
scope, alongside the gate-down; do not cut live rows. Cut resets player so
OneShot cannot survive a seek. It is applied before catch-up scalar restores.
Scalar history can restore pitch/velocity/base layers, but never synthesizes a
selection or positive trigger for FirstMatch. Boundary zero-trigger restore is
allowed and harmless while idle. A later real note supplies context before gate.
Singleton seeks remain unchanged. Add cuts both to ended-note adoption and
crossing/gate-row catch-up paths; queueing only live notes misses compiled tails.
Existing exact/structural continuation refuses sampler storage. Old renderer/map
ownership persists through retirement; cold reclamation remains off-thread.

## Admission and exact charges

The standalone FirstMatchSelector already has checked N/byte/work preflight and
fallible reservations. Add an explicit disabled-or-enabled sampler selection
limit group to the host profile; existing constructors/defaults remain disabled.
An opt-in builder takes typed positive zone/work/prepared/scratch capacities,
so no unmeasured magic multizone cap is silently enabled for shipping profiles.

Preflight the aggregate over node/scope-specific prepared maps: sum zone counts,
sum conservative logical preparation work, sum retained selector bytes and max
construction scratch (maps prepare sequentially). Include both prepared-zone
payloads AND the selector's retained copied authored zones/runs/header, not PCM
again. Aggregate retained bytes also participate in existing immutable-plan
memory admission. Add explicit report rows for selector work/zones/preparation
scratch rather than pretending off-thread scratch is a renderer buffer. Reject
all checked overflows before allocation. Per-map prepare uses its exact
preflight requested layouts as local caps; if returned Vec capacities exceed
those caps, drop/refuse instead of publishing an understated report. Account
aggregate actual retained values against preflight before a plan escapes.

One selection item per trigger destination is charged in BOTH IR-side and
compiled max_writes_per_note, even on a miss. Source trigger magnitudes are not
reinterpreted as another parameter. Count and write passes use the same node mapping and reserve a bound covering
every actual item. A range miss need not fabricate a scalar gate: the kernel
slice ends at actual control_fill, never reserved capacity. A node append also
checks its reserved end before touching backing storage, so slack cannot expose
stale packets or overwrite another node. The wider typed scratch element's actual size feeds
all timed/adoption/prepass storage formulas. FirstMatch boundary cuts add one
item per affected sampler row to queue and timed scratch bounds, including mixed
preflight/coverage and rehearsal counters. Stable ordering needs no extra sort
or temporary uncharged vector. Query work is at most 32 interval comparisons
per selected sampler (independent of authored zone count); node/write limits
bound the total, with no per-note preparation or linear scan hidden in render.

## Project-to-Core consumer

Add an off-thread bridge over captured canonical SampleMap/SampleAsset leases,
ordered IDs and scope tuning. PCM keeps the existing plan ownership/dedup;
zone IDs are canonical only, cursor ordinals local only. Root is resolved with
the scope's prepared tuning. Same map used under another tuning prepares another
root table. Shared authored IDs never become a Core array index.

SamplerDefinition owns pitch_tracking and node fine_tune, while each canonical
zone has its own fine tune. Both canonical cents types preserve any finite f32;
Core Cents currently permits only +/-12000. Lowering checks that supported domain
and refuses out-of-range node/zone values explicitly; it must not clamp or narrow
the saved schema. Combine their accepted values in binary64 before powf, giving
a fine factor within 2^-20..2^20, and update rate finite-bound evidence. Tracking
uses effectiveFrequency/root*factor; nontracking uses factor alone (V1
sampler.rs:414-470), while retaining effective pitch for coherent state. No note
key is converted to frequency by a kernel. Common prepared controls carry the
explicit tracking/fine policy; voice state stays the same. No shipping lowerer
is enabled until this bridge and its corpus limits are qualified.

## Required witnesses

- Actual compiled and live two-zone first-frame output, key/velocity overlap
  priority/gaps/endpoints/signed zero, root/fine/tuning/PCM/region differences,
  offset start, and two positions plus same-position arrivals in one quantum.
- Nonzero selected cursor survives release/fade, resets on steal, miss and cut;
  new note does not reuse an old root/asset; orphan owners cannot select a zone.
- Pitch modulation, direct writes and bends remain composed; malformed context
  is rejected under every owner/map/slot permutation without mutating a cursor.
- All singleton audio/route/seek controls remain bit-exact (including the already
  accepted bounded loop remainder amendment). Explicit multizone keyless/trigger
  route refusals are exercised across public APIs, not merely by searching code.
- Seek/catch-up/mixed compiled cuts stop OneShot, retain live rows, do not restore
  scalar-history selection, and permit a new valid note later. Retirement holds
  the actual nonzero zone's map/PCM until cold disposal.
- Report-vs-preparation bytes/work/slot counts, exact/one-over limits, multi-node
  aggregates, reservation failures/overcapacity, no partial publish and no render
  allocations. Full purity scan and core/full repository gates as risk requires.
- Same canonical/project/editor data grows one to two zones without changing its
  node/layout/player types, then the actual bridge renders those two zones.

## Consultation record and current limits

The full design read identified the public magnitude-slot capability leak and
mixed restoration coverage failure caused by hidden addresses. The first focused
reread identified exclusive catch-up's ordinary SetParameter payload, which the
mixed-only ScopedRestore exception could not cover. The repaired design retains
addresses, uses a compiler-owned NoteContext policy and permits scalar zero on
both exclusive and mixed routes while refusing nonzero writes. The final focused
read finds no remaining defect in that repair or its zero-composition premise.
Invalid-context state retention is explicit, and actual-length control borrowing
is a separately tested implementation prerequisite.

All consultations use fresh-context same-family waivers because Claude is quota
blocked and Gemini failed client authentication. They are not qualifying
independent reviews for merge to main/release. See the
[design results](reviews/phase-10a-sampler-runtime-design-results.json).
The design-stage witness list above remains the runtime frame. Later owned-patch
and saved-source work supplies additional controls; the
[current exit trace](phase-10a-exit-evidence-trace.md) separates the structural
sampler growth criterion from the specifically assigned saved-performance
lifecycle proof. Complete saved-performance execution is not an extra
prerequisite for that structural criterion. Final acceptance still requires
current evidence, review and risk-selected gates. All six model breaks are
approved and integrated. Explicit test consumers enable FirstMatch; shipping
consumers remain unchanged. Master status is six checked/two open,
and the entire Phase 10A Work scope remains binding.


The [owner/context matrices](phase-10a-sampler-owner-matrix.md) qualify the stated
finite malformed-address classes through actual plan resolution and the shared
player. They close a same-plan other-sampler prepared-slot acceptance with a
constant-time existing-map witness and retain singleton Scalar policy. This is
not full saved-performance, host concurrency, P07 or phase acceptance.
