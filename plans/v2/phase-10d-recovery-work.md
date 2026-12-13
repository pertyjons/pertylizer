# Phase 10D durable recovery work

Status: Resumed at the maintainer's request after the 2026-11-13 pause. The December implementation enables the guarded
adapter for Studio on Linux x86_64. The Studio restart control opens the
original before recovering its unsaved edit. Process-death controls read back
the manual and recovery archives at the writer cuts. Windows and macOS
execution is deferred by maintainer decision. The initial rejected design
below remains historical; the separately
[approved publication proposal](phase-10d-recovery-publication-proposal.md)
supersedes it.

## Continuation after the 2026-11-13 pause

The maintainer explicitly resumed work. The previously prepared collection
capability patch is now applied. The actual metadata variants now use empty
struct variants: valid tag-only JSON is unchanged, while unknown fields must
fail through the bounded file reader. New controls cover missing, unknown and
duplicate fields in heads, live and retired bodies, both association kinds and
cache metadata, plus identity rejection, version dispatch and the size limit.

The model seam adds `RecoveryMutation::CleanupPending`, distinct from uncertain
durability. Autosave retains the returned head and reports a named cleanup
failure; retirement retains the returned head, clears capture presence, and
keeps cleanup custody for retry. Tests exercise both paths. The falsifiers are
lost exact retry authority, treating an uncertain cut as durable, deleting before
a durable closure, or accepting unknown persisted fields. Any such defect blocks
acceptance. The [independent read](reviews/phase-10d-recovery-storage-continuation-review.txt)
found lost cleanup custody on close, a discarded superseded receipt on incomplete
autosave, and an initialization race. Repairs retain pending cleanup through
close, attach superseded IDs to incomplete autosave errors, and publish fully
initialized locked coordination metadata without replacing another initializer.
The [focused reread](reviews/phase-10d-recovery-storage-continuation-rereview.txt)
finds no blocking defect. A crash-orphaned initialization temporary remains a
reported discovery diagnostic, never implicit deletion authority; native
integration must preserve and explain it. Current targeted controls pass: 60
model save tests and 22 native storage tests. Workspace all-target Clippy is
clean on Rust 1.100.0. The complete repository gate is still running.

Rust 1.100.0 reports unused inherited workspace package metadata as warnings.
The application now inherits the existing repository URL; the unused workspace
description is removed while each package keeps its own description. No dependency
or persisted meaning changes. Two new Clippy boolean diagnostics also required
cfg-aware equivalent rewrites in the bounded Script parser/compiler allocation
guards, accepted by the focused reader. The initial resumed test command stopped on these
warnings; it is not a passing test receipt. The complete gate must be rerun.
Native recovery remains test-only and the application backend remains Disabled.

## Pause checkpoint — 2026-11-13

The maintainer requested a pause at a suitable point after resuming 10D. No
staging, commit, merge, push, release or phase acceptance occurred. The ordinary
GUI still uses V1 files. Native recovery remains Disabled in NativeFileBackend;
the Linux store is still test-only. Resume only after a subsequent instruction.

Applied work and independent review are described in the resumed-work section
below. The line/head seam now includes admission-time identity reservation,
explicit claim and failed-allocation abandonment, close receipts for abandoned
failed seeds, distinct discovery outcomes, incremental storage discovery,
selected-head-only uncertain inspection, the corrected ARM64 flag, and a
mandatory reserved-root namespace policy even for Disabled recovery. Original
inspection checks the actual opened Linux handle before decoding original bytes.
ARM64 runtime and general Windows filesystem qualification are not established.

Two storage fixes remain before native backend integration. The
[collection capability patch](reviews/phase-10d-recovery-collection-capability.patch)
is prepared but **not applied**. Its
[read](reviews/phase-10d-recovery-collection-review.txt) finds no blocker; apply,
format and test it before relying on the new result type. The report's final
same-family sentence is incorrect: the
[actual CLI metadata](reviews/phase-10d-recovery-collection-reader.json) records
a fresh Claude-family reader for the Codex author. The patch preserves the newly
confirmed head when later file cleanup fails; the future backend must carry it
through a distinct incomplete-cleanup outcome rather than discard the capability.

The isolated strict-schema probe
[reproduces acceptance](reviews/phase-10d-recovery-unit-schema-before.txt) of
extra fields in tagged unit variants. Empty struct variants
[reject the same fields](reviews/phase-10d-recovery-unit-schema-after.txt) while
emitting identical valid tag-only JSON. The actual `Retired` and `Untitled`
variants are **not repaired yet**. Add actual reader controls for those variants,
live/saved metadata, cache metadata, missing/unknown/duplicate fields and version
dispatch; then repair the empty variants without changing valid persisted meaning.
Do not infer a qualified closed recovery schema from the earlier tests.

The initial core run stopped after four successful commands for review repairs.
The next run stopped at this pause after six successful commands, while
`cargo test --workspace` was still evaluating the JSON feature matrix. No failure
was observed, but the incomplete workspace command and unrun suffix are not
accepted checks. Later residual repairs also invalidate affected earlier results.
The [pause checks](reviews/phase-10d-recovery-pause-2026-11-13-checks.json) pass
formatting and model all-target Clippy. Application headless all-target Clippy
then failed to load `librustc_driver-62d0ff9ea62999cc.so`, before the remaining
targeted tests ran. The maintainer confirmed installing Rust 1.100.0 concurrently.
A later version check succeeds for Rust/Clippy 1.100.0 and finds the library;
no toolchain repair was attempted. Rerun the affected checks after resuming.
The final residual/Unicode changes therefore have review but not a complete
fresh test receipt. Documentation checking and all 52 checker tests pass.
This is not a passing core or complete repository gate. Detailed logs and prepared probes remain under
`/tmp/pertylizer-10d-completion/`.

After the storage repairs, connect native line/head custody and inspection to the
retained ProjectFileRoot; qualify crash cuts, cleanup, cache/line recreation and
platform behavior. Actual GUI owner/retirement integration, the remaining phase
audit and examples/schema work, final independent review and complete repository
gate still remain. The cold file service is not a V1 runtime-retirement witness.

## Resumed work — 2026-11-13

The maintainer resumed full 10D work. The first
[implementation read](reviews/phase-10d-recovery-resume-review.txt) accepts the
previous uncertain-discard/gate resolution but finds two blockers: ARM64's
`O_NOFOLLOW` override and unreleaseable quarantined custody. The draft now uses
the architecture-specific Linux flag and explicitly abandons an exact claim
with a must-use receipt, without touching its files. A live owner stops autosave
until explicit retry. Inspection and closed-cleanup slots can be released without
clearing another ordinary offer's gate. Root authority exposes these actions and
explicit unsaved recovery. New tests exercise uncertain host mutations as well
as the selected-retired-head read refusal.

Session admission now reserves a random `RecoveryLineSeed` without cache I/O;
disk materialization remains lazy. Failed allocation retains that seed rather
than minting another on every attempt. An existing directory is never adopted
as a new allocation. Explicit session-level abandonment of a failed allocation
returns its seed in a receipt, preserves any partial files, and allows a later
explicit retry to reserve a fresh seed. This also covers failures before a
`RecoveryId` could be installed. A later same-family read identified that last
case; the later independent reads below inspected its repair.

Native discovery is incremental instead of allocating a cache-sized vector.
Each step revalidates cache identity and takes only a nonblocking operation lock,
released before the caller claims a line. This does not yet deliver the product
inspection catalogue or its UI budgets.

Integration preparation exposed two remaining storage gaps. Collection currently
loses its newly confirmed live-head capability if later obsolete-file cleanup
fails; a concrete repair is prepared separately while the baseline gate runs.
An isolated probe against the actual dependency build also shows that serde's
internally tagged unit variants ignore extra fields despite
`deny_unknown_fields`. The prototype uses that shape for `Retired` and
`Untitled`. These variants must become closed empty struct variants, with
actual metadata-reader rejection controls, before the codec can be qualified.
The probe confirms that empty struct variants reject the extra fields and emit
the same valid tag-only JSON. This is a pending strict-schema repair, not a
format-version or serialized-meaning change.

The cold native file service now requires a configured `NativeRecoveryRoot`.
Its namespace is excluded from ordinary open and publication even while recovery
is Disabled; policy does not read recovery heads or archive payloads, create the
cache, or take cache locks. The Linux recovery prototype additionally checks the
actual opened original's namespace before decoding it. Multiply-linked or
unlinked originals become detached inspection, rather than obtaining manual
authority from a sidecar; an explicit ordinary user open outside the reserved
namespace retains its existing hard-link ownership rules.

Two focused Claude invocations failed authentication with HTTP 403 from
Cloudflare. Their failure is not review acceptance. A fresh Codex reader was
used under the repository's same-family review exception, not described as an
independent different-family review. The subsequent
[combined Claude read](reviews/phase-10d-recovery-combined-review.txt) succeeded.
It found no blocker but identified four defects, now repaired: close returns
failed allocation seeds in its receipt even after retry was requested; discovery
distinguishes exhausted, ordinary offer and inspection; reserved-root admission
also protects missing ancestor destinations; and the original-read comment is
corrected. The [focused read](reviews/phase-10d-recovery-closure-focused-review.txt)
accepts those repairs and identified two availability residuals. Explicit
allocation abandonment now also works after retry is requested. Missing
ancestor names receive conservative case-variant checks; the
[residual read](reviews/phase-10d-recovery-residual-review.txt) exposed an
over-refusal for existing non-ASCII directories. The narrowed rule compares
existing canonical names exactly and applies lenient comparison only when both
candidate prefixes are missing. The
[Unicode reread](reviews/phase-10d-recovery-unicode-review.txt) finds no concrete
defect. Non-ASCII comparisons between two missing ancestor names remain a named
conservative refusal, not a claim of filesystem-specific Unicode case knowledge.
The core gate is still pending. No current acceptance relies on the earlier
same-family exception.
The [116-test targeted receipt](reviews/phase-10d-recovery-resume-checks.json)
qualifies its recorded snapshot before these last repairs, not the current tree.
An initial core run was stopped after four passing commands to incorporate the
review repairs; it is not a passing core gate. Earlier checkpoint receipts
exclude these changes.
The native recovery backend is still Disabled, the store remains test-only,
and no GUI file-handler activation, commit or phase acceptance has occurred.

The ARM64 correction is checked against Linux's
[architecture header](https://raw.githubusercontent.com/torvalds/linux/master/arch/arm64/include/uapi/asm/fcntl.h);
the flag control also compares the current target's rustix constants. Actual
execution here is Linux x86_64, not ARM64 qualification.

## Pause checkpoint — 2026-11-12

The maintainer requested completion of all 10D, then requested a pause at a
suitable checkpoint. Resume only after a subsequent instruction. No staging,
commit, merge, release or phase acceptance occurred.

The draft replaces SaveBackend's original-path recovery slots with associated
backend line/head capabilities and explicit uncertain mutation outcomes. Manual
publication no longer discovers or retires inherited path-wide heads. Session
lines survive successful saves, clean close retires the session's own capture
after edit/undo, and failed cleanup retains its exact capability. Inspection
slots are separate from session/cleanup slots. An answered failed discard moves
to inspection without clearing another ordinary offer's gate. Permanent line
allocation failure requires explicit retry and leaves manual writes available.
The last confirmed manual publication is retained separately from an invalidated
saved marker for future recovery association. Repository-local backend fixtures
and their changed policy controls are migrated; they are not durable native
ordering evidence.

At the November checkpoint the [storage prototype](../../crates/synth_native_files/src/io/native_recovery.rs) was
compiled only in Linux x86_64/aarch64 unit tests. The December extraction builds it in the shared file library on both Linux architectures; activation and runtime qualification are separate. It uses actual native V3 ZIP/PCM
archives, closed version-1 cache/head metadata, independent persistent lines,
nonblocking kernel locks, exact observed/uncertain head checks and fresh closure
republication before collection. Its nonblocking regular-file open uses the
verified Linux UAPI flags through std, without a new shipping dependency or
unsafe code. No production consumer reaches this prototype. NativeFileBackend
still reports recovery Disabled; its new path-admission callback has no native
recovery-root implementation yet. GUI ownership/retirement integration remains
unimplemented. Earlier complete-gate receipts do not qualify this new draft.

The independent seam consultations are retained as the
[first read](reviews/phase-10d-recovery-seam-design-review.txt),
[repair read](reviews/phase-10d-recovery-seam-design-repair-review.txt),
[follow-up read](reviews/phase-10d-recovery-seam-design-final-review.txt), and
[last read](reviews/phase-10d-recovery-seam-design-closure-review.txt), with the
author's corresponding frames beside them. The last consultation still reports
a blocking ambiguity between uncertain-discard and quarantine/offer outcomes.
Subsequent code separates inspection from the ordinary offer gate and preserves
exact uncertainty sets, but it has not received an independent implementation
review or the required focused reread. Do not infer review acceptance from the
unit tests.

Before resuming integration, review the draft's complete state transitions,
including a selected retired head after uncertain discard, stale/corrupt
inspection, session/inspection capacity, and custody after cleanup failure.
Resolve pre-minted identity versus lazy allocation explicitly against the
approved proposal. Then connect a configured reserved-root policy to every
active-path admission even when recovery is Disabled; connect native line/head
custody and acceptance-time nonblocking original validation; expose inspection
and diagnostics through the retained ProjectFileRoot. No path or capture nonce
may become manual authority through an unchecked recovery sidecar. Qualify the
remaining crash cuts, cache/line recreation, alias rules and platform behavior
before enabling a consumer. Full phase work, independent review and complete
repository gates remain outstanding.

The [checkpoint checks](reviews/phase-10d-recovery-pause-checks.json) record clean
formatting and both package Clippy runs (application headless), plus 102 targeted
Rust controls: 47 SaveHost, 13 actual recovery storage, 16 native file service,
six canonical filesystem, seven mixed runtime replacement and thirteen mixed
import/native-open controls. The first sampler filters selected zero tests
without their feature and are not accepted as coverage; the corrected
mixed-source-rehearsal runs are recorded. These scoped checks are not the core or
complete repository gate. The fast documentation checker and its 52 Python
controls also pass after the checkpoint documentation update.

Detailed command logs, incremental before-images and the draft review frames
are retained under `/tmp/pertylizer-10d-completion/`. This is a resumable development
checkpoint, not a phase-exit receipt.

## Obligations and stopping rule

[P10C-R003](master-plan.md#phase-10c-history-dirty-state-save-and-recovery)
requires a concrete versioned codec, durable capture/head/order and asset
ownership, crash/reopen and failed-cleanup controls. The
[native format contract](specs/spec-project-format-envelope.md) requires an
ordinary native project archive plus an association sidecar outside that archive.
Existing V1 recovery files and native project version 2 retain their meanings.
No project member, timestamp, ephemeral host capability or separate ID log is
added to supply ordering. No close/discard checkpoint is introduced.

Acceptance stops on a counterexample that loses the latest eligible capture,
retires a different/newer head, infers order from equal document bytes or a clock,
publishes a head before its complete asset closure is durable, or permits recovery
input to name an arbitrary deletion target. An optional implementation detail
does not block the design. This frame must receive independent consultation
before implementation because publication spans different files.

## Inspected mechanisms and gap

`SaveHost` already serializes captures and file operations, fences unanswered
offers and uses process-local request/incarnation capabilities. Those capabilities
must not be serialized. `SaveBackend` currently returns only a cache-owned path
for recovery operations; that path alone cannot identify an observed durable
head when a new process or writer replaces it. The concrete adapter therefore
needs a backend-issued observed-head capability and conditional retirement,
with a clean repository-local seam change if necessary.

The V1 adapter uses modification time to compare a recovery snapshot with its
manual file. Native ordering cannot reuse that test. A digest-only substitute is
also insufficient: manual A, autosave B, then explicit manual Save A can leave
the same manual bytes as the first A after a crash before recovery cleanup.
The old B must not regain authority merely because the manual file repeats A.

## Candidate protocol for consultation

One serial cold adapter holds exclusive cache/destination coordination through
each operation. The eventual platform qualification must establish the actual
cross-process exclusion and alias rules, rather than assuming a Rust mutable
borrow coordinates other processes. Non-cooperating external replacements are
conflicts requiring explicit user resolution; no timestamp or digest comparison
turns them into a known ordering relation.

Each cache-owned slot has one closed, versioned association sidecar. Its durable
order is a checked monotonically increasing slot-local integer; exhaustion
refuses. The sidecar binds the slot, optional original path, exact immutable
capture archive digest, capture location and eligible/retired state. A retired
record preserves the last order until a separately qualified retention policy
can remove the whole slot. It is the same association record, not an extra ID
log. Cache paths are derived and checked by the adapter; serialized paths cannot
grant arbitrary filesystem deletion authority. Metadata lengths and sidecar
read sizes have trusted limits before allocation. Unknown/missing/duplicate
fields, discriminator/version mismatch and invalid references refuse.

A capture archive owns all its canonical assets. Write it to an immutable
cache-owned capture location, synchronize it and its directory, then atomically
replace and synchronize the sidecar to publish that capture as the next head.
Never select an orphan archive by timestamp, highest filename or directory
position. A crash before head publication leaves the old head eligible; a crash
after durable publication leaves the new head and its complete assets eligible.
Cleanup must first conditionally publish a retired sidecar for the exact observed
head while holding coordination. Only then may it collect unreferenced archives.
An old cleanup token cannot retire a later order, even if capture bytes repeat.
An uncertain post-replacement sidecar sync outcome is explicit and requires
revalidation; it cannot be returned as an untouched-state failure.

To close the manual-save asymmetry, an explicit Save first durably publishes
the *requested Save capture* as the next recovery head, then writes the manual
project, then conditionally retires that exact head after confirmed manual
durability. This is work caused by explicit Save, not a hidden close/discard
checkpoint. A failed manual write may consequently leave a newer eligible
recovery capture; its outcome must report that fact. Failure to secure the
recovery head prevents the manual replacement. Export Copy does not advance
or retire the active recovery head. Autosave publishes the same capture/head
protocol without writing the manual file.

For A, B, A, the Save of A publishes a later A recovery head before the manual
replacement. A crash or failed cleanup can therefore offer at worst the latest
A, never resurrect B. Equality with a validated manual file may identify a
redundant offered capture, but is not the source of the order relation. The
initial implementation should retain an honest redundant offer rather than
silently discard a head on digest equality.

Save As must prepare the same current capture under the incumbent recovery
association before touching its selected destination. Its sidecar additionally
records the intended manual destination as operation metadata, separate from
the original recovery association. Preparation coordinates both destinations
and refuses an unanswered or differently owned target recovery head. On failure
or crash before confirmed publication, recovery remains attached to the original
association and contains the requested capture. Confirmed Save As retires the
exact incumbent head and establishes the new active path. Failure of this
retirement remains visible; an offered capture may still have its original
association, and must not claim that the intended destination was durably saved.
Save As between two previously persisted associations must also fence stale
target cleanup and target offers; no unqualified two-slot atomicity is assumed.

Explicit discard conditionally retires the observed head without making a new
capture. Clean close does not synthesize a recovery capture. Retention cannot
erase a tombstone while any accepted stale capability could address that slot;
slot recreation must either obtain a distinct persistent identity within its
association record or refuse until coordination proves old capabilities dead.

## Required controls before acceptance

- Strict sidecar dispatch and closed fields, bounded reads, exact archive digest,
  canonical asset closure and cache-owned path validation.
- Inject a process stop before/after every archive, directory and sidecar
  publication step; restart a fresh adapter and inspect the selected head and
  owned assets. A test double alone is not native codec qualification.
- Manual A, autosave B, explicit Save A, including manual replacement failure,
  post-replacement durability failure and recovery retirement failure. Also test
  repeated identical autosaves with distinct durable orders.
- Retain an observed head capability, publish a newer head, then attempt stale
  cleanup; repeat across a fresh process and retired-slot recreation.
- Save As from untitled and saved documents, aliases, an occupied target slot,
  failed target publication and failed incumbent/target cleanup. A claim of
  general Save As support requires these cases, not only same-path Save.
- Real assets survive current/history/runtime/job release while referenced by
  the durable head. Orphan collection never releases the selected capture.
- Offer/load/discard validate the exact observed head and refuse replacement or
  external mutation rather than silently retargeting a path capability.

No production dependency edge is authorized by this proposal. Archive promotion
and any later application-to-model edge retain their separate approval gates.


## Stop before native-format app integration — 2026-11-13

Historical checkpoint. The maintainer selected Pertylizer Studio for native-format integration on 2026-12-12.

The maintainer requires stopping before native-format integration in the app and
is unsure whether that integration should proceed. A separate explicit decision
is required before wiring native open/save into the GUI or enabling shipping
recovery. The ordinary application remains V1; NativeFileBackend remains
recovery-disabled, and the Linux storage component remains test-only.

The main continuation repairs and catalogue/source-inventory refresh remain in
the existing uncommitted worktree. A further twelve-path isolated change is saved
as an [applicable patch](reviews/phase-10d-pre-app-integration-checkpoint.patch)
with a [source/check receipt](reviews/phase-10d-pre-app-integration-checkpoint.json).
It is not applied: metadata source dispositions, shared captured Sampler
diagnostics, owned incremental discovery, retained failed inspection and the
storage-to-RecoveryMutation adapter are preserved there. The adapter covers exact
initial/uncertain write custody, confirmed cleanup failure and uncertainty at
both retirement and collection; it is not SaveBackend, SaveHost or GUI integration.

Scoped verification passes 134 conversion tests, 30 native recovery tests,
model/application Clippy and formatting. A large confirmed-head enum variant was
boxed after Clippy rejected its initial layout; the final storage tests and
Clippy pass. The documentation checker and all 52 checker controls pass before
these final mechanical checkpoint updates; they are rerun for the checkpoint.

Earlier Claude reviews cover the metadata repairs and owned discovery. Claude's
usage quota then stopped further reads, and Gemini rejected its installed client.
Fresh isolated Codex readers performed the repository-approved same-family review
waiver for the captured empty-container clarification, shared captured warnings,
failed-inspection custody and mutation adapter. These waivers must be named in
any later commit containing those scopes; they cannot satisfy merge-to-main or
release review requirements. There is no complete independent phase review.

The [repaired complete-gate receipt](reviews/phase-10d-continuation-interrupted-gate-results.json)
contains six successful commands. The long JSON feature-union workspace test was
[intentionally interrupted](reviews/phase-10d-continuation-interrupted-gate-status.json)
at this stop checkpoint. Commands 7 onward have no completed pass in this run.
No gate is left running, and no change has been staged, committed, merged or pushed.
Phase exit is not achieved. Resume only within the maintainer's integration stop
boundary unless they explicitly decide to proceed with native-format app integration.
