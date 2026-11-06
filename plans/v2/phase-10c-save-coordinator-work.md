# Phase 10C ordered canonical save coordinator

Status: Qualified experimental save coordinator and development consumers; no phase exit.

## Boundary and falsifiers

Implement the remaining Application save/dirty/recovery authority using the
qualified history identities and canonical capture capability. PID-INV-002 uses
the maintainer-approved persisted-file scope; no ID log,
checkpoint on discard or saved-baseline payload pin is introduced. Native codecs
remain 10D; the maintainer approved the later product handoff on 2026-11-06,
with final adoption recorded in [REV-P10C](reviews/phase-10c-exit-review.md). This design adds no shipping dependency or native/wire field.

Falsifiers: a marker advances before successful atomic replacement; later edits
become clean after an older capture is saved; a queue reorders accepted requests;
a failed save changes file/path/marker; another live document can overwrite an
active file; close/reopen races a queued publication; recovery loses required
pins, uses a different canonical capture, retires the wrong slot or overwrites an
unanswered offer; an unbounded owner is retained under a claimed bounded grant.

## Root authority and document binding

A SaveHost owns the backend, a bounded registry of live save sessions and their
bounded queues. All publication, bind, rebind, cancellation and close methods
require the same exclusive mutable host borrow. Workers may retain explicitly
budgeted immutable captures/encoded work while Application edits continue. The
entire backend atomic write remains synchronous under the root authority; audio
uses independent immutable runtime owners and never acquires that authority.

Each session has a host-issued opaque ID and private open-lifetime provenance,
independent of namespace, vector position, display name or path. Foreign-host and
expired IDs refuse. Registration checks the actual ApplicationService read and
history identity; the same private lifetime cannot be registered twice. A trusted
saved-file loader may initialize a marker; unsaved/recovered initialization has
no saved marker, with an optional original active path for recovery. Loaded and
recovered binding are lifecycle authority, never exposed as ordinary frontend
mutation or a replacement for an actual save. Native decode/validation stays 10D.

Saved/recovered open reserves the destination against active and pending owners
before the backend reads it. The loader read, validation, Application creation,
binding and initial marker assignment occur under one uninterrupted root authority
(or one retained exclusive open reservation covering every step). No public bind
accepts a snapshot read before that protection began. A failed load releases only
its provisional reservation and creates no clean marker. Publications also refuse
pending-open destinations. Closing and then reopening performs a fresh protected
read; no earlier prepared file bytes can be rebound after an intervening write.

An active destination has exactly one live session owner. Bind and every
publication compare against all active destinations, using the backend's fresh
filesystem alias comparison inside the root authority. Save As refuses another
owner's destination. Export Copy refuses any live active destination, including
its own. Mere serialized overwrites by another lifetime are forbidden. Comparison
must handle existing aliases/hard links and prospective paths with a resolved
parent; external filesystem mutation outside this host is not fenced. Alias comparison is conservative and does not retarget the output. The backend
retains V1's actual atomic-rename path semantics, including replacement of a
symlink at the destination by the new regular file.

The selected codec resolves any extension normalization before destination
ownership checks and writing. A successful manual Save can therefore rebind the
normalized path as V1 does; generic model code chooses no native extension.
Successful Save As or normalized Save changes path/marker together and only then
releases the old active-path reservation. A failed Save As changes neither. Closing refuses
pending work until it is published or explicitly cancelled with per-request
outcomes. The host retains the path reservation through those operations; only
then can a replacement generation bind/open it. The product host also obeys APP's
runtime retirement preconditions before replacing the Application lifetime.

## Capture, ordering, dirty state and storage

Request admission reads Application's expected revision and captures its current
canonical snapshot/history identity. It retains no frontend mirror. All manual
Save, Save As, Export Copy and autosave requests share one checked monotonic
sequence per session across every destination. Every accepted request has an
explicit outcome. A full queue refuses; autosave cannot silently displace manual
work. Only the front request publishes. No external completion callback can
supply a replacement capture, marker or path.

Save resolves the active path at its publication turn, after earlier Save As
outcomes. Autosave similarly resolves its original-path/slot association at its
turn. Explicit Save As/Export Copy destinations are immutable admitted absolute
paths, with alias comparison repeated at publication. Same-lifetime edits after
capture remain possible and do not alter queued content. An older named capture
may succeed; its marker identifies exactly that capture, leaving later edits dirty.

Dirty observation reads the actual ApplicationService under a shared borrow,
validates the registered private lifetime and returns both observed revision and
saved identity/revision. It compares stable history identities, never revision
ordinal or fingerprints. Undo to saved is clean despite raised allocation/Script
floors; redo away and branch replacement are dirty. A saved marker survives trim
without retaining the old baseline payload. Rollback is an ordinary operation;
it changes neither path nor marker merely by restoring captured content.

Storage grants cover actual reserved registry/queue capacities, retained path
capacities and conservative per-capture quotes with no sharing credit. Reserve
fallibly, check actual capacities and precheck all arithmetic/receipt preparation
before a write. Source/result/worker clones have separate explicit host budgets.
Bounds are retained backing, not RSS, allocator slack or transient peaks. Backend
buffers and variable error text need their own bounded contract. Metadata/result
failures cannot turn a completed replacement into an "untouched file" error.

## Backend and recovery lifecycle

A trusted backend accepts only the sealed canonical capture and destination. Its
write contract is the existing atomic replacement contract: Err before successful
replacement preserves the previous destination. The complete temp/write/sync/
rename call occurs inside publication authority; encoding alone may happen on a
worker. Test conformance uses pertylizer's real existing atomic writer and its
best-effort permission behavior, with an explicitly non-native test codec.
No new production dependency edge is needed for that conformance.

A successful manual save retires recovery captures requested before it, including
unequal identities and old literal-path slots made obsolete by Save As. Export
Copy does not retire them. Later autosaves remain eligible. Backend cleanup
failure/deferred cleanup is reported separately from actual successful file,
marker and path publication. Reserve bounded cleanup tracking before writing;
if it cannot be retained, refuse before changing the file. Retry tracked cleanup
without redoing the successful save.

Every recovery slot has a host-owned lease and an in-memory incarnation for
its actual head capture, including named literal-path slots. Each pending
retirement records the exact incarnation and sequence frontier it may delete.
The final lease/head check and physical deletion run synchronously under root
authority. A newer successful autosave replaces the head and resolves older
retirements as superseded; their retries perform no deletion. This protects later
autosaves of the same session as well as different-session reuse. A previous-session
capture explicitly accepted during recovery is an imported head preceding the new
session's requests. Other previous-session leftovers that V1 does not offer are
also historical heads, eligible for ordinary slot overwrite/retirement. Manual
save retires both its new destination's slot and obsolete prior-path slots, as V1
does, subject to the incarnation and unanswered-offer protections. An unanswered
offer remains protected.

Closing resolves/cancels queued writes, but failed/deferred cleanup does not block
close. Already reserved, bounded root retirement records retain the obsolete head's
pins and deletion token after the live session disappears. The root, not the closed
Application, owns retry and reports failures. A slot is released only after removal
or successful replacement; stale deletion tokens never authorize deleting a new
head. Allocation/grant failure is handled before the preceding save publication or
lifecycle transition, preserving the old owner if tracking cannot be retained.

Preserve V1's one-live-untitled-project premise: a second live untitled binding
refuses without changing any session, offer or runtime. New-document replacement
checks this before invoking its factory or retiring the incumbent runtime.
Recovery decode must first establish the original path before its untitled
binding can be checked; a refused decoded Application is never installed. The
current session being replaced in the same controlled transition is
excluded from that live-owner count; File > New from an untitled document remains
possible. A logically retired obsolete slot from a successful save/discard is not
a second live project and does not block File > New. Its lease can transfer to the
new session under root authority while the old head/cleanup token remains tracked.
A successful new autosave supersedes that old cleanup; until then a retry may only
remove the exact obsolete head. Failed new writes leave its tracking unchanged.
This retains V1's ability to create a new document after a logged cleanup failure,
without allowing a delayed delete to remove the new backup. No per-lifetime
on-disk slot layout is introduced.

Unanswered previous-session offers prevent autosave overwrite and defer all
retirement. A new document can still register, with explicit recovery-blocked
status; no successful backup is claimed. Resolve the offer explicitly, then retry
bounded pending cleanup. Discard/load/reset retire current-session recovery under
the same rules. Clean close after undo preserves V1's existing possibility of
leaving an older dirty recovery offer; no silent lifecycle policy change is added.

Recovery reopen validates the native document/assets, creates a fresh Application
lifetime and starts dirty. Same-open rollback uses only Application-issued
captures and ordinary transaction publication. Durable crash supersession cannot
be inferred from V1 timestamps; its new metadata prerequisite is part of the
approved P10C-R003 mandatory 10D prerequisite, not a format change delivered here.

## Required qualification and stopping rule

Use mixed local/external edits, undo/redo/branch/trim saved markers, failed/stale/
foreign requests, Save As followed by Save, Export Copy aliases, concurrent live
destinations, close/reopen fencing, recovery offers and deferred cleanup, exact/
one-under storage and queue overflow. Retain large PCM across each actual queue,
recovery and rollback consumer. Exercise compile failure and a real runtime render
concurrent with the real atomic writer. For the same named revision, inspect the
actual capture supplied by every consumer and compare semantic content/assets.
Run the complete gate and independent uncommitted review before delivery. The
original full product exit requires its own evidence or an explicitly approved
phase handoff; this coordinator alone cannot close it. A false clean state,
unfillable contract hole or lost required owner blocks acceptance.


## Consultation record

The [initial read](reviews/phase-10c-save-coordinator-design-initial-review.txt)
found PID wording/summaries inconsistent with the approved scope and unsafe
open/bind and recovery-cleanup ownership gaps. The
[focused reread](reviews/phase-10c-save-coordinator-design-focused-review.txt)
found no blockers after the protected-load and incarnation/retirement repairs.
Its remaining V1 wording points receive author clarification above and must be
exercised by the actual consumer tests. The bounded cleanup grant can refuse a
manual save before writing when exhausted, whereas V1 only logs cleanup failure;
this explicit admission consequence is deliberate, with no product budget chosen.
Export Copy retires nothing and remains subject to its own queue/capture grants.

Readers were fresh Claude Code sessions restricted to Read/Grep/Glob, with MCP
and slash commands disabled and no delegation. They did not author this frame.
That consultation permitted implementation of the in-process method; it did not
authorize a native metadata codec, shipping dependency or product handoff. The
later maintainer-approved handoff and final adoption are recorded in REV-P10C.
The implementation gate and independent uncommitted read required by this
consultation are discharged in the delivery record below.

## Implementation and review repairs

The cold `authoring::save::SaveHost` is implemented in `synth_project_v2`;
its host-wide exclusive borrow covers backend reads and complete atomic writes.
Private lifetime capabilities fence sessions; canonical captures and history-state
markers drive every queued consumer. Recovery offers come from the trusted backend,
slot aliases refuse, and exact incarnations fence cleanup retries. Per-session FIFO
ensures sequence order; the frontier check is a defensive consistency guard, not
an additional independently exercised concurrency fence.

The [initial implementation read](reviews/phase-10c-save-coordinator-initial-review.txt)
reported eleven defects. Repairs release clean-close snapshot RAM after durable
backend ownership, query offers through the backend, refuse aliased slot keys,
check publication grants cumulatively and report discard cleanup-discovery warnings
without blocking close. Replacement checks the untitled premise before its fresh
Core factory; newer autosaves report superseded retirement IDs explicitly.

Unit controls cover those repairs, exact/one-under publication storage, clean-close
metadata pruning and the frontier's fault-injected future-head refusal. The real
file fixture in `canonical_save.rs` uses the existing `io::atomic::write_with` and
a self-contained, strictly test-only archive. It compares exact PCM payload bytes,
encoding, IDs, semantic document, revision and history identity at the backend for
Save, Save As, Export Copy and autosave. PCM survives queued consumers, actual
rollback export and later protected saved/recovery reopen with original path.
Corrupt claimed asset bytes refuse. Real Unix alias and symlink-replacement
controls retain the existing atomic path semantics.

The render witness uses the actual V1 engine through the limited development
projection adapter. Its continuous render loop runs until the entire atomic writer
returns; a canonical edit and failed compilation occur while the payload closure
is parked. It proves owner independence and callback progress with a real writer,
not native V2 DSP coverage, instruction-level overlap at rename or a real-time
deadline/power-loss guarantee. The writer's existing permission behavior remains.

The [focused implementation reread](reviews/phase-10c-save-coordinator-focused-review.txt)
confirmed ten original repairs but found a blocking runtime-retirement ordering
hole and four minor findings. Public `prepare_close` and `prepare_replace_new`
now finish all ordinary refusals before retirement, retain exclusive root authority
in an opaque guard and refuse commit if canonical state changed or runtime claims
remain. One-call close/replace refuses active runtime claims. The host retires
actual audio, confirms that retirement on ApplicationService and commits while
holding the guard. Dropping a guard preserves file-session/recovery custody; it
never implies retirement or restart. An actual V1-engine witness renders after
preflight, drops the engine cold, confirms retirement and only then replaces the
file session. Native/product host retirement remains its separate integration gate.

The render test now asserts that its audio loop remains live through full writer
completion; it makes no instruction-level overlap claim. Defensive supersession
of a closed head releases its RAM pin. Recovery reopen explicitly reports cancelled
retirement and advances its incarnation, so the old cleanup capability cannot
revive at a later manual save. Corrupt PCM is loaded through the protected host
path: digest refusal leaves it unbound, then repairing the bytes allows a clean
open at the same path. Unit controls cover dropped/active/stale lifecycle guards,
factory/queue refusal before retirement, cleanup supersession on reopen and
fault-injected closed-head reclamation.

No native codec, product frontend or shipping edge is delivered here. The final
focused reread below covers these boundary repairs, specification reconciliation
and the explicit dev-only consumer inventory.

The [final focused read](reviews/phase-10c-save-coordinator-final-review.txt)
found no blockers and confirmed all five boundary repairs, the experimental
specification and the dev-only inventory. Three minor notes receive explicit
cleanup: discard of an offered head returns Removed for that exact capability,
the redundant callback counter/assertion is removed, and the untitled wording
distinguishes fresh replacement from recovery decode. New private ID wrappers
also receive the repository-required must-use annotation. The discard-outcome
repair receives a focused semantic reread; other cleanup uses author self-audit.

## Delivery record

The SaveHost implementation is qualified at its experimental cold Application
boundary. All 25 save unit tests and six real file/audio tests pass, including
exact/one-under grants, canonical-source/PCM equivalence, protected reopens,
failed/stale/private-lifetime refusals, saved markers, offers, cleanup custody,
alias/permission/path behavior and preflighted actual runtime retirement.
The self-contained archive is test-only and carries no native format promise.
The audio witness is the actual V1 engine through the development projection,
with the explicit coverage limits above.

All 32 complete repository gate commands pass without compiler warnings or errors
on unchanged final Rust source. The [quality receipt](reviews/phase-10c-save-coordinator-quality-results.json)
retains commands, statuses, output hashes and reviewed source hashes. Final status
reconciliation receives the fast documentation gate and all 52 checker tests.
Initial and focused findings are repaired; the final focused read finds no
blockers, and the [outcome reread](reviews/phase-10c-save-coordinator-outcome-review.txt)
finds no defects after its three minor-note repairs. Readers were fresh Claude
Code sessions restricted to Read/Grep/Glob, with slash commands and MCP disabled,
without delegation. They did not author the changes.

This qualifies APP-INV-006's experimental save authority and its actual development
consumers. It does not migrate GUI/MCP, define a native recovery envelope or close
Phase 10C by itself. The later approved handoff and final adoption are recorded
in [REV-P10C](reviews/phase-10c-exit-review.md) and
[the completion frame](phase-10c-completion-frame.md).
