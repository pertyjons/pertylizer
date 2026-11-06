# Phase 10C conditional exit proposal

Status: Maintainer approved the reviewed proposal on 2026-11-06. This document
preserves the proposal and its pre-approval review history. Adoption and final
acceptance are recorded in [REV-P10C](phase-10c-exit-review.md); this proposal
alone never activates 10D/10E/11. The earlier PID clarification was a separate
decision. The approved source candidate is `85cf7aad`, including save delivery
`350217bb`.

## Evidence and retained scope

The [original ten-work/five-exit census](../phase-10c-exit-census.md) maps every
original clause. Accepted ADR-0015/EVD-0029, gesture/trim, orphan collection,
ADR-0019/origin and capture/rollback deliveries retain their existing evidence.
The [save record](../phase-10c-save-coordinator-work.md#delivery-record) qualifies
25 unit controls and six actual atomic-file/V1-engine witnesses. The
[owner/compound qualification](../phase-10c-exit-census.md#owner-and-compound-qualification)
adds five actual typed-document undo/redo cases, native default/mixed runtime
collection and actual running/joined job collection through exact release.

The [save receipt](phase-10c-save-coordinator-quality-results.json) retains its
unchanged-source complete gate. The
[owner/compound receipt](phase-10c-owner-compound-quality-results.json) retains
32 complete checks plus all ten affected checks after test-only strengthening,
including the whole workspace, mixed bridge, headless configurations and MSRV.
Independent component and census reads are linked from those records. This exit
review must reuse accepted choices and measurements, inspecting only actual
contradictions or missing required outcomes rather than reopening those choices.

This is experimental, nonshipping Application/development-host qualification.
GUI/MCP integration, native packaging and durable recovery order are not
implemented and must not be presented as delivered. The original product exit
therefore remains open until the maintainer explicitly accepts the amended
scope below. No persisted/wire meaning, shipping dependency, external supported
contract or unsafe-code break is authorized by that decision.

## Why deferred consumers fail closed today

This proposal explicitly relies on the **experimental-boundary argument**, not
on a type-level certification guard in SaveBackend. The public trait is a trusted
extension point; arbitrary new Rust implementations cannot be prevented from
inventing an unqualified codec. They are not existing supported native recovery
implementations and must not be presented as qualified by this exit.

The implemented/supported boundary is concrete:

- No shipping pertylizer dependency on synth_project_v2 exists under any feature
  or target. The executed crate_boundary test
  application_saved_value_project_consumer_is_dev_only_under_every_feature_and_target
  checks that edge and the exact test-only consumer/include inventory. GUI/MCP
  remain on their existing V1 contracts, without claiming native Application
  persistence or silently accepting an unsupported native migration.
- ApplicationCore consumes its DocumentRevisionOwner and returns no mutable
  owner accessor. Privileged raw-owner builders operate before that ownership
  boundary; they cannot mutate the wrapped Application behind its history.
  Their existing model/negative-test callers are not supported frontend facades.
- The real file fixture qualified for save/export and controlled single-slot
  reopen is private test code; its recovery-offer selection is not qualified.
  Its strict Archive
  requires the explicit canonical-save-test-only-1 discriminator, rejects other
  inputs and validates asset IDs/bytes before protected binding. It is not a
  native format. No native recovery codec, product parser/entry point or
  supported crash-ordering backend is implemented/registered. Recovery ordering
  qualification stops at the tested in-memory host; no durable native head-order
  success is reported by existing supported code.
- SaveBackend's durable-asset contract keeps successfully persisted backup bytes
  alive after RAM pins are released. That is not qualification of durable native
  head/order metadata. New native codec development belongs to 10D and cannot
  claim supported native recovery until R003's concrete qualification passes.
  10D must deliver that qualification to exit; 10E/11 must not activate it early.

Thus unsupported native/product behaviour is absent from the shipped boundary,
not accepted and silently ignored. Existing V1 safety/data/protocol behaviour
continues unchanged. This argument does not claim that the public experimental
trait prevents an author from writing new unqualified test code. A native codec
or new shipping/facade consumer invalidates the no-consumer premise and inherits
its residual before claiming or activating support. This is PROCESS.md's
fail-closed condition at the declared experimental boundary.

## Exact proposed replacement for the master-plan 10C section

Apply this replacement only after the scope decision and a qualifying independent
exit read. Check the five boxes only when accepting the reviewed gate with its
complete verification; they remain unchecked in this proposal.

```markdown
### Phase 10C: History, dirty state, save, and recovery

Scope: experimental Project/Application Core and concrete development consumers.
Product migration and native durable recovery remain the named first-consumer
obligations P10C-R001 through P10C-R003 below. This phase does not claim those
paths migrated or weaken their existing safety/data/protocol guarantees.

#### Work

- Use ADR-0015's accepted measured hybrid: bounded whole-document history
  snapshots with shared immutable asset blobs, conservative retained backing
  admission and explicit trim. No automatic eviction or product history depth
  is promised.
- Preserve gesture coalescing at Application transaction boundaries, including
  immutable local/external origin and one history entry per completed gesture.
- Restore compound edits as one whole transaction: create/place, reference
  cleanup/deletion, fork/rebind and song reset/factories must never restore a
  partial document. Product converter/import/copy paths retain P10C-R001/R002;
  current privileged raw-owner preparations are not Application history edits.
- Derive saved/dirty state from stable history identity relative to successful
  manual publication, independent of revision ordinal or subsystem fingerprints.
  Product fingerprint/untracked-mutation removal is P10C-R001/R002 and remains
  conditional on every persisted mutation entering the operation boundary.
- Save immutable canonical captures at named revisions, never engine mirrors,
  GUI overlays or asynchronously reconstructed state. Preserve ordered atomic
  publication, path ownership, permission behavior and failure semantics.
- Feed manual save, Save As, Export Copy, autosave, recovery and same-lifetime
  rollback the common canonical capture. Qualify in-process recovery ownership
  and ordering; native crash/reopen supersession requires P10C-R003.
- Keep large immutable assets memory-bounded through shared blobs, measured
  history backing and explicit retention grants. Trim must not invalidate the
  current document or its references.
- Keep current/history/capture/save/recovery/compile/runtime/job owners alive.
  Orphan collection is an explicit off-thread operation with a dry-run/reference
  report and credits only actual release. Deleting a project reference cannot
  race an active plan or make undo unrecoverable. Exercise actual native runtime
  and job consumers, not generic pins substituted for those owners.
- Use ADR-0019's coherent local/external history with immutable attribution.
  Origin is not authorization; external adapter/auth migration remains 10E.
- Preserve existing atomic replacement, destination permissions and recovery
  lifecycle guarantees in the qualified hosts. Product consumers remain
  P10C-R001/R002, and native durable recovery metadata remains P10C-R003.

#### Exit gate

- [ ] Every persisted operation within the qualified Application-owned lifetime
      is undoable, or its non-undoable lifecycle/reclamation intent is explicit
      before execution. Frontend/raw-owner bypass removal remains P10C-R001/R002.
- [ ] Undo to the saved history identity reports clean without engine, GUI,
      sample-library or mixer fingerprints, including raised allocation floors,
      branch replacement, redo and trimmed markers.
- [ ] The actual development-host save/export/autosave/recovery consumers use
      semantically equivalent canonical document/assets for the same named
      revision. Same-lifetime rollback uses that capture and restores content
      at a fresh revision. GUI/MCP equivalence remains P10C-R001/R002; native
      recovery encoding/order remains P10C-R003.
- [ ] Save proceeds while real audio renders because its immutable source is
      canonical data, not synchronized runtime reconstruction. The actual V1
      development-projection witness establishes this owner independence;
      it does not certify native V2 DSP, rename-instruction overlap or deadlines.
- [ ] Undo/redo, dirty state and in-process recovery remain correct under failed
      compilation, stale expected revisions and large immutable assets. Actual
      native runtime/job pins survive reference removal, history trim and
      collection until cold retirement or exact terminal release.

#### Named first-consumer obligations

| ID | Owner | Required before use |
|---|---|---|
| P10C-R001 | 10E external/service/facade migration | MCP/CLI/importer saves and rollback use common captures/markers and coherent history; no supported external persisted mutation may use raw-owner or engine/session/SharedSong bypasses. This covers the whole public raw-owner preparation/publication class, including every plan_legacy_* path, prepare/commit, prepare_copy and prepare_pattern_note_rack. Wrap eligible in-document transformations in Application transactions, use an explicitly non-undoable fresh-lifetime open where policy requires it, or remove the unsupported surface before exposure. Bare new-lifetime constructors, including OpenInstanceRegistry::open/open_with, open_legacy_project* and copy_independent*, are not product open handlers: their adapters must declare non-undoable open intent and obey APP-INV-005/protected lifetime replacement before publication. |
| P10C-R002 | Phase 11 GUI/workflow migration | GUI undo/gestures, saved/dirty state, save/export/autosave/recovery and import/converter/copy/note-rack workflows use the same Application authority. Remove view-owned persistence, fingerprints and untracked mutation escape hatches only after every persisted mutation across GUI and external frontends, including P10C-R001, passes that boundary. No view is queried to complete a capture. |
| P10C-R003 | Mandatory 10D delivery before its exit | Implement and qualify a concrete versioned native recovery codec with durable capture/head/order metadata and asset ownership; 10D cannot exit with this obligation merely named or still open. No native recovery consumer, including an earlier 10E consumer, may claim or activate support before that qualification. Crash/reopen, failed cleanup and repeated semantic states cannot make stale cleanup delete or an old head supersede a newer eligible capture. Do not infer order from timestamps or serialize ephemeral in-memory capabilities as durable authority. Preserve existing atomic/permission/recovery policy and PID-INV-002's persisted-file scope; no extra ID log or hidden close/discard checkpoint is introduced. |

The class-wide bypass obligation does not authorize an in-document V1 project
merge. ADR-0102 still requires a fresh untitled, unsaved document for every
supported V1 project import. Strict standalone patch/group-template policy stays
unchanged until separately approved. Native-format and supported protocol breaks
retain their separate approval/versioning requirements. Every later expansion
inherits these obligations before its first consumer, even if a phase label
would otherwise put the work later. APP-INV-005 still governs product open and
runtime retirement. A bare owner constructor is not a substitute for an explicit
non-undoable lifecycle intent and protected Application replacement.
```

## Required downstream edits if adopted

These are part of accepting the handoff, not optional follow-up notes:

- In 10D's work and exit, require delivery and executed qualification of
  P10C-R003's concrete versioned native recovery codec, durable capture/head/order
  metadata and asset ownership. 10D cannot exit with R003 still open or merely
  reassigned to consumers. Its native codec work may be built for qualification,
  but no native recovery reader/writer may claim supported status before it
  passes. Include crash/reopen, failed-cleanup and repeated-state controls.
  Keep ADR-0102's fresh untitled/unsaved product import and APP-INV-005's explicit
  non-undoable open/lifetime-retirement requirements. Low-level OpenInstanceRegistry::open/open_with,
  open_legacy_project* and copy_independent* constructors do not themselves satisfy
  that host contract.
  No native recovery support is inferred from the in-memory host/test archive.
- In 10E's work and exit, name P10C-R001 and its whole raw-owner class, canonical
  save/rollback capture equivalence and immutable external origin. Explicitly
  inherit P10C-R003 before enabling any native recovery consumer. Preserve
  ADR-0039's existing successor-decision gate before 10E implementation.
- In Phase 11's work and exit, name P10C-R002, the all-mutations precondition for
  fingerprint/bypass removal across every GUI and external mutation (including
  P10C-R001), common canonical captures and prior P10C-R003
  qualification before native autosave/recovery. No UI overlay may complete save.
- Record P10C-R001/R002/R003 and their pull-forward rules in the accepted exit
  record and active status. Reconcile ROADMAP/NOW/work indexes without claiming
  the product paths delivered. 10D/10E remain not started until activated.

## Acceptance conditions and stopping rule

A qualifying independent exit read must find all original work accounted for
as executed qualification or an explicit proposed residual, and the five amended
outcomes supported by actual evidence. PROCESS's fail-closed requirement must
hold at the declared supported boundary as argued above; unsupported cases
cannot be accepted and silently ignored. Maintainer approval must cover the
handoff, not merely PID scope. After adoption, the actual master/downstream gates
and accepted exit record must match this reviewed proposal; required verification
must pass before acceptance is committed.

Block on false clean state, partial restoration, lost required ownership,
unreported failure, an unowned first consumer, a product claim still implemented
by V1 bypasses, or weakened safety/persisted-data/protocol guarantees. A new format,
protocol or product authorization design is not delivered by this proposal.
Optional implementation detail does not block this bounded exit decision.

## Independent review record

The [initial exit-proposal read](phase-10c-exit-proposal-initial-review.txt)
required an explicit fail-closed boundary argument, a mandatory 10D delivery for
R003, retention of dry-run and the global all-mutations condition. Those repairs
are stated above. Its new-lifetime-constructor note is also carried explicitly
through APP-INV-005 and the downstream 10D/10E host obligations. No current master
or phase gate is changed by this still-pending proposal.

The [focused exit-proposal reread](phase-10c-exit-proposal-focused-review.txt)
finds no blocking defects and confirms all five repairs. Its two non-blocking
precision notes receive author clarification: the constructor examples include
open/open_with, and file-fixture qualification is limited to save/export and
controlled single-slot reopen, never recovery-offer ordering. These clarify the
already-reviewed class/scope without changing a contract or conclusion.
Readers were fresh Claude Code sessions with Read/Grep/Glob only, MCP and slash
commands disabled and no delegation. They did not author this proposal. The fast
documentation gate and all 52 checker tests pass; no Rust changes follow source
85cf7aad or its complete/affected verification. Proposal review is conditional on
the explicit maintainer scope decision and actual downstream gate reconciliation.
It is not an accepted REV-P10C and cannot be used to activate the next phase.
