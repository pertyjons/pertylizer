# Phase 10A joined Mod Grid import design

Status: the bounded consultation found no consequential identity/custody defect
under the standing branch-only waiver. The method is accepted for implementation,
not as implementation or phase acceptance. Full Phase 10A remains open. The
complete source reconstruction is already verified and is reused.

## Chosen identity and custody method

Use a private finalizer immediately before the existing graph-set owner's single
prepare call. Do not produce a partial prepared snapshot and then append grids.
The existing library/batch.rs path first qualifies every captured instrument,
channel, return and master graph, constructs topology/layouts, and updates the
private candidate allocation and sampling. The new finalizer runs there, with
that complete private candidate, before owner.prepare validates and encodes the
complete project. The public result is returned only after the existing Note
Grid source checks and the new Mod Grid checks also succeed.

Reserve every Mod Grid graph/node/edge/layout identity using the staged candidate
allocation authority before finish_mixer captures library graphs. Keep reservation
maps and source plans private. Library topology and layout allocations must start
above that reserved floor. Source graph/node keys and cable indexes are lookup
witnesses only, never native ordinals, allocator floors or guessed references.
Failure discards the candidate and reservations without mutating the real owner.
Represented family-specific state/map identities must join this same reservation/
asset closure before acceptance; they cannot be minted from source numbers.

Refactor the graph-set body into a private candidate builder and a crate-private
finalizer wrapper. The builder exposes no public method or returned staging DTO.
The existing public prepare path invokes an identity finalizer. Add crate-private
forwarding methods through mixer/song/timeline/note-pool without changing their
public signatures or skipping their existing destination, context, source and
script checks. A private staged-note-pool hook reserves Mod Grid identities before
library capture. Its mutable candidate is available only to repository authoring
code, never to an external host callback.

Generic finalizer errors propagate without losing the original source diagnostic.
Existing public exhaustive error/lookup enums and DTO fields remain unchanged;
add conversions and private wrappers rather than new required public fields.
There is one complete owner.prepare, not a separately published inner result.

## Additive source and context routes

Add a source parse entry taking existing ProjectFile limits plus explicit Mod
Grid limits. Preserve the existing parse entry's empty-pool behavior. Both routes
retain existing source/report/focus/cursor laws and use the same private planner.
SavedLegacyProject may gain private source fields; existing public DTO literals
must not gain required fields. All repository-local intended full import/open
consumers must be updated and tested against the joined route.

A new context bundle separates existing instrument graph contexts from Mod Grid
module contexts. Match each module context against the captured scoped source
node/type and its reserved native binding; reject missing, duplicate, extra or
foreign contexts. Constructor/descriptor/effective data comes from actual private
V1 factory/set/get witnesses, never guessed defaults or a caller-supplied native
NodeDefinition treated as proof. Use the already verified numeric preparation
entry for its qualified voice families, including its direct f32 decoder and raw
update/default receipts. Other represented data families need equally explicit
qualification; no family gains a bypass by being called stored-only.

New Mod Grid plan reports and all fresh-opening context/receipt reports expose
only immutable source data and typed bindings.
They expose no staging owner, captured ProjectSnapshot, mutable candidate,
subordinate plan or prepare/qualify method. Additive opening callbacks consume
only those reports and return the new context bundle. Existing callbacks and
LegacyInstrumentGraphContext keep their meanings. Receipt conversion for fresh
opening removes every staging precondition/capability as before. The actual
registry instance is minted only after complete source/context/asset admission.

## Exact binding and data laws

Resolve assignments and explicit track targets through captured LegacyTrackKey
bindings. A missing Track target remains relative to its host; it does not become
the first track. Instrument Volume/Pan target the source channel, not the separate
track performance mix. Module-backed instrument targets use the actual V1 type/
instance-1 convention; generic module targets use the exact captured instrument,
module type, source instance and descriptor type_id. Native/Script selectors must
come from their qualified owner-local vocabulary; names/positions never supply
identity. Reject dangling or ambiguous references instead of guessing.

Retain names, descriptions, nullable color, node positions, MIDI raw requests,
raw parameter/default receipts and authored seeds. Descriptor-aware port binding
must distinguish V1 cheap sources (whose cable source label is ignored by the
actual resolver) from hosted module ports and Target input matching. Any semantic
projection must record its raw source and explicit disposition; never turn an
ignored Target port into an active input. No name match alone qualifies tap
position/timing or module/reference behavior.

Unhostable/stored-only intent, Sampler numeric references and hydration, hosted
Script/ModMatrix containment, assignment multiplicity, execution order, host
seed-before-parameter precedence and previous-block tap timing are explicit
whole-goal obligations. Preserve or explicitly qualify them; never silently
filter them or claim source capture proves native fidelity. The 49 named
ADR-0101 whole-capability deferrals remain allowed, and do not cover represented
families by analogy. No universal DSP execution requirement is introduced.

## Falsifier, controls and stopping rule

A reservation/topology ID alias, changed allocator on failure, altered old empty
import behavior, foreign/stale owner accepted, missing/extra context accepted,
wrong target/gain stage, lost request/default/layout/reference, partial result,
callback/receipt leaking staging authority or early registry instance mint blocks
acceptance. A false behavioral claim or unresolved custody contract that an
implementer cannot fill blocks this design. Optional implementation detail does
not. This consultation accepts only the identity/custody method, not unbuilt
family adapters or complete phase acceptance.

Require a real fresh ProjectFile witness with nonempty pool and existing notes,
assets, mixer and timeline in the same candidate; additive import, strict reload
and independent namespace copy; graph-local key reuse and source u32::MAX without
allocator influence; exact binding and missing/duplicate/foreign/stale/late failure
controls proving unchanged owner/allocation/registry. Compile-fail host reports
and open receipts must continue to lack staging preparation capability. Compare
qualified native data and assigned playback/fidelity against independent actual
V1 witnesses. Run the core/complete repository gates appropriate to the final
change plus a bounded uncommitted review, then retain exact source/log hashes.
Do not close any master criterion until the original whole-phase audit proves it.
