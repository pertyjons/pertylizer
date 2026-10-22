# Structural mixed continuation

Status: implemented and independently reviewed; the complete repository gate
passed on 2026-10-20. No production qualification or Phase 9 exit is claimed.
[ADR-0099](../decisions/ADR-0099-structural-mixed-continuation.md) records the
accepted native boundary.

## Frame and falsifiers

Extend ADR-0090's fixed-native consumer to structural changes that retain the
same stable authored native voice program. Retain the actual compiled/live
minters, renderer registry, holds, source handles/frontiers and future input.
Match logical notes and parameter groups by authored addresses, and physical
voice storage through the existing native voice proof. Changed voice meaning
selects explicit reset; allocation, budget, binding and storage failures must
surface while the previous plan keeps sounding.

The implementation fails acceptance on a held note redirected by numeric
reindexing, a scoped restore applied to a different instance span, partial
mutation before refusal, a reconstructed minter/frontier, inherited state after
delete/recreate, orphan or foreign-slot counters after an admitted transition,
callback heap activity or final destruction, or a receipt identifying audio from
another plan. Missing future-owner coverage blocks acceptance. Optional detail
does not.

## Independent design consultation and repair frame

An independent read-only Claude consultation identified six concrete holes in
the initial frame. The revised implementation must close them as follows:

1. Classify every field of `MixedOneShotAudio`, its nested renderer/minters,
   publication arbiter and ingress stores. Map every prospective note/parameter
   slot or prove its container empty at the transition boundary. Parked Panic
   commands are identity/scoped commands, not assumed empty; invalid commands
   are retained historical custody on a faulted owner and cannot authorize a
   transition. The publication arbiter's prior quantum events must not become
   uninspected prospective work. Restoration groups map bijectively with equal
   spans; adding/removing a group cannot be silently skipped. Tests inspect
   successor foreign-slot/orphan counters, not merely output similarity.
2. Prepare and retain complete cold recovery metadata before publishing
   a continuation. Charge its actual capacities to the same transition grant.
   Abandoned-packet recovery promotes already owned successor metadata after
   quiescence, without allocating or reconstructing authorities. Thus allocator
   failure during recovery cannot strand control on old metadata while audio
   uses the successor. Cancellation and normal collection release unused copies
   cold, and actual-plan/binding checks still precede promotion.
3. The application may select reset for a proven unsupported plan/program,
   incompatible producer partition or identity lineage known to differ before
   preparation. A lineage revoked during preparation refuses the stale snapshot.
   Busy, terminal faults, map corruption,
   allocation, preparation and budget failures surface as declined edits. Tests
   exercise a real refused compatible edit, retained audible metadata/custody
   and an admitted retry.
4. The reused structural proof currently refuses Controller/NoteSource nodes,
   producer programs, all sends, latency compensation, modulation/feedback and
   relocated global inputs into voices. These select explicit reset unless
   independently extended; none is described as a proved structural consumer.
   Mixed scoped restores are a separate reachable consumer and require their
   own sound/span controls; the isolated owner is not their precedent.
5. Replace the fixed `trims + 1` callback record accounting. Bound all actual
   prospective owner traversals, registry/minter extents, events/capsule/loop,
   ingress storage and migration pairs before their checked application. The
   record allowance is a bound on declared traversal work, not a calibrated
   CPU deadline. Too-small allowances refuse without mutation.
6. Structural application admission requires a current authoritative lineage
   snapshot. A missing lineage may still use the existing fixed-native law,
   but cannot authorize the newly expanded structural state inheritance. The
   low-level IR consumer retains its existing stable authored-ID contract;
   application tests include the no-source configuration and delete/recreate.

## Engine implementation

### Application admission frame

The application selects a typed permission before preparing an edit:
fixed-only when no identity source is attached, structural when both the captured
and current authoritative lineage match the active owner's lineage, and reset
when an attached source already differs. A change of permission during cold
preparation refuses the stale snapshot before publication. Missing authority
cannot inherit structural state. Resource or binding refusal cannot silently
authorize reset. The engine's reset classifier is the single policy inventory.
Saved-project controls must distinguish a preserved held note from a whole-owner
reset, and must exercise no-source and delete/recreate configurations. The
existing failed-compile controls are extended to the actual mixed recorder and
observer owner with bit-identical reference audio and unchanged rendered metadata.

The experimental `synth_engine_v2` API gains one explicit entry point.
`MixedTransferControl::prepare_continuation` and its bridge wrapper remain the
fixed law only: they call `prepare_exact_continuation` and never fall through to
the structural proof, so a structural edit refuses with a reset-selecting
`Proof(Plan)`. `prepare_structural_continuation` on the transfer and bridge
controls tries the fixed law first and then the structural law. Its contract is
that the caller holds the authoritative lineage of obligation 6; the engine can
check stable authored IDs but cannot check an application lineage. Both laws use
one packet, offer, withdrawal, cancellation, collection and recovery path.

Every prospective owner is generic over one `ProspectiveBindings` trait. The
fixed law implements it as an index retag of an identical row table. The
structural law implements it with the proof's authored `NoteBindings` and a new
`ParameterBindings` group map. Both structural maps carry their inverse, and the
hot lookup proves the round trip before it answers. A removed group, or one whose
row meaning changed, has no binding, so a prospective owner still naming it is
refused rather than redirected.

### Obligation 1: classification and bijective restoration

The audio preflight destructures `MixedOneShotAudio` and `MixedStreamAudio`
without `..`, and the minter, registry, ingress-store, capsule, loop-template and
arbiter checks destructure their own types the same way. A new field therefore
fails to compile until it is classified. The classes are:

| Class | Owners |
|---|---|
| Prospective, relabelled after a complete acceptance pass | live and compiled minter slots; registry note targets; ingress entries, deferred starts and delayed expressions; the live destination; the list in force; capsule events and plan label; loop-template events; the partition; test-only live and in-flight events |
| Historical, already redeemed | `compiled_ended` and `stop_ended`, with `release_due` and `stop_due` required false; the consumed publication window, retired at installation |
| Plan-free | occurrence table and compiled tokens (identities and scopes); parked Panic, command and result packets (origins, handles, samples); cursors, counters, holds, frontiers, seals and custody |
| Refusing | a fault, halt, invalid command or command fault refuses `Faulted`; a pending offer, activation custody or closed seal refuses `Busy` |

Renderer state keeps the existing exhaustive geometry exchange: voice nodes,
history and voice rows move by the proof's pairs, global state by authored
migration, and the registry keeps its identities while note targets relabel.

The partition must keep both producers and spans. Every compiled, live and
shared-sum node and row must reach the same class through the proof's injective
voice pairs, with equal class sizes. Every restoration group must map through the
authored group binding to a successor group with the same compiled span. Each
scoped-restore event must name an outgoing group with its exact span and reach
the successor's group with that span. The compiled slot set and the live
destination are checked both cold and at the boundary.

### Obligation 2: cold recovery metadata

The successor's plan, compiled stream, compiled slots, live destination and
partition move into `MixedTransferControl` at preparation, charged at actual
capacities in the packet's byte grant. Control is their only owner, so no
duplicate copy is charged. Collection exchanges them with control's metadata and
returns the displaced or unused metadata in the retired packet for cold release;
cancellation does the same. Recovery checks binding, quiescence, the actual
renderer plan and partition allocations and the live destination, then exchanges
owners. It allocates and frees nothing. The displaced metadata and the expired
custody token stay in control until the next preparation releases them cold.

### Obligation 3: reset selection

`MixedContinuationPrepareError::selects_reset` is true only for `Proof(Plan)`,
`Proof(Timeline)` and `Partition`. Busy, faults, binding and storage failures,
allocation, byte and record limits, renderer preparation and a refused boundary
return false. A failed partition bind on the prepared renderer is now
`Proof(Storage)` rather than `Partition`.

### Obligation 4: scope

The structural proof is unchanged. It still refuses Controller and NoteSource
nodes, producer programs, authored sources, scripts, samples, every send, latency
compensation, modulation and feedback routing and relocated global inputs into
voices. Those edits remain reset-selecting `Proof(Plan)` refusals. Mixed scoped
restores have their own span checks and sound controls below.

### Obligation 5: record accounting

Preparation charges proof pairs, migration records, both partitions, both
compiled slot lists, the note and parameter maps and the registry and minters at
their plan-fixed extents. The audio preflight then sums the actual traversal of
every prospective owner, including ingress storage and the three event lists,
against the same admitted allowance before reading any of them. It refuses
`Records` without mutation. Records count visited entries. They are not a CPU
deadline, and the logarithmic factor of the partition lookups is not counted.

### Obligation 6: lineage

The application implements the typed permission in the frame above and uses
the engine reset classifier. Saved-project controls send actual master reorder commands through the same
EngineHandle publisher as the GUI, then compare the returned effect order before
lowering. Repeated neutral reorders preserve a live held note, epoch, raw session
and current master tap. A wet reorder first distinguishes the two effect orders,
then requires agreement with a separately prepared reordered reference after the
fixture's global-history transient. Real master additions/removals, no-source and
coalesced clear/recreate cases select a whole-owner reset that cuts the held note. Late actual lineage revocation after
structural preparation refuses without publication, reset or changed reference
audio. The compile-refusal control keeps bit-identical reference sound, the
confirmed plan, raw take and monitor while passive polling never retries.

## Evidence

The final exit audit also checks latest-wins publication. A newer edit must not
inherit an older attempt's decline latch, whether it waits behind that edit or a
transport operation. Without a newer request, a declined edit must still wait
for an explicit retry event. Two real switch controls first reproduced stuck
old plans after a late reset refusal and after a compile decline followed by
Play. They require the newest digest to become audible without another edit or
transport request. The repair reuses the existing superseded-publication flag
and clears the old decline latch when a new edit is deferred.

The mixed library tests in
`stream::mixed::transfer::continuation::tests::structural_tests` and the bridge
tests in `stream::mixed::transfer::bridge::tests::continuation` drive the real
transfer and two-source bridge owners. They compare output with an unedited
reference rig, observe callback allocation and deallocation and inspect
foreign-slot and orphan counters:

- Four sample rates and irregular callbacks: held and staged future live notes
  survive four relocations there and back, with relocated voice nodes, voice
  rows, restoration groups and the voice note slot asserted. Minted counts,
  ingress counters and outstanding holds match the reference, and every
  original handle releases.
- Restores in force and in a running loop template follow authored groups with
  unchanged spans across later wraps, with zero foreign or orphan events.
- Changed voice meaning selects reset; byte and record refusals do not. The
  smallest cold-admissible record allowance refuses `Records` at the boundary,
  and an admitted retry installs.
- Cancellation and no-callback withdrawal release cold; a following continuation
  and activation install.
- Abandoned packets, unpublished and installed, recover with zero allocator
  events and then continue and activate. Both bridge host paths are covered.
- A test-only numeric retag is refused by the preflight. Forced past it, its
  output diverges from the reference.
- Redirected note or group bindings refuse `Storage` without mutation.
- A retained global Delay keeps its tail; a deleted and recreated one starts
  fresh and diverges.
- The two-source bridge keeps sustain and a running loop through three
  structural edits, then advances both source frontiers and releases through the
  original handles.

Codex prework's renderer guard refuses a current-table note identity carrying a
foreign-plan target. Its `note_identity` control passes valid twins and counts
the foreign target.

## Verification

Fresh Codex reviewed the Claude engine delivery without actionable defects.
Fresh read-only Claude reviewed Codex's application integration and original
renderer/map prework. Its findings about an unreachable master-addition fixture,
the ADR index and historical amendment notices were repaired. A focused reread
accepted the real-publisher controls and whole-row parameter comparison. A
separate focused Claude read accepted the final latest-wins repair without
blocking findings. Readers did not author the changes they reviewed or delegate.

The complete repository gate in AGENTS.md passed, including workspace build,
tests, Clippy and docs, all configuration variants, mixed integration/library/
documentation tests, the release-only legacy probe and Rust 1.98. All 26 commands
in the final run exited zero without warnings: the required gate plus the
17-control software-qualification collector suite and GUI-enabled mixed Clippy.
The mixed engine library passed 1,154 controls with two ignored; the application
lowering selection passed 352 with three ignored. Ignored controls are not
claimed as passing. The documentation checker passed all 42 controls and its
evidence simulator. This is correctness/ownership verification, not a new
production benchmark of structural transitions.

## Remaining limitations

- Unedited references prove the neutral engine/app fixtures only. The wet app
  reference checks the settled reordered output, not the complete transition
  transient or arbitrary global state migration.
- Historical ended-note records keep outgoing plan labels in teardown reports.
- Recovery leaves one displaced metadata copy resident until the next
  preparation.
