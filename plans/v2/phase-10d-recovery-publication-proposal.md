# Phase 10D recovery publication proposal

Status: Approved by the maintainer on 2026-11-11 for implementation and
qualification. The maintainer explicitly approved all three dependency/format
requests, including native version 3, its publication metadata determinism
exception, and explicit rejection of native version 2 without a V2-to-V3
converter. Current native version 2 retains its existing meaning until the
approved versioned implementation is delivered.
The [first publication review](reviews/phase-10d-recovery-publication-review.txt)
accepts the targeted A/B/A distinction but found four blockers. After the focused
repairs, the [final clarification read](reviews/phase-10d-recovery-publication-clarification-review.txt)
reports no blocking defect. Its remaining implementation wording questions and
retention costs must be resolved in the codec and qualification; this design
verdict does not approve a format change or qualify an implementation.

## Problem and approval boundary

The [initial recovery consultation](reviews/phase-10d-recovery-design-review.txt)
rejects compulsory pre-Save staging: it can overwrite someone else's recovery
head, and a broken/full cache would prevent an otherwise valid manual Save.
Save As also leaves a target association's old head unordered after a crash.

There is a concrete ambiguity in an unchanged, deterministic manual envelope.
Start with manual A and recovery B. Compare a crash before a later Save A with a
crash after that Save is durable but before failed recovery cleanup. The manual
bytes and old recovery sidecar can be identical in both executions. The first
must retain B; the second must not offer B as newer than the successful Save.
Neither a digest nor a timestamp distinguishes these executions. An independent
manual publication witness inside the atomically replaced manual file would.

The proposed remedy changes the native envelope and therefore requires specific
maintainer approval under AGENTS.md's persisted-contract exception. Approval to
implement Phase 10D or clean Rust API breaks does not authorize this break.
The separate archive dependency proposal was approved in the same decision.

## Exact proposed native contract delta

Use format `pertylizer-project`, integer version **3**, with exactly the required
root fields `format`, `version`, `publication`, `document`, `assets`. The added
`publication` is exactly 64 lowercase hexadecimal digits encoding 256 bits of
OS-random publication identity. It is neither an authored entity ID, a wall
clock, an ordering counter, a capability nor an allocation high-water mark.
Generate a fresh value for each actual explicit manual Save, Save As or Export
Copy publication, even when authored content repeats. Fail before replacement
if entropy acquisition fails. Temporary-file retries for the same attempted
publication retain its chosen identity; a separately started write gets a new
identity. The nonce has no audio or authored-document meaning.
Entropy failure is consequently a new explicit manual-Save/Export-Copy refusal before any
replacement, even if the recovery cache is unavailable.

Recovery archives use the same version 3 schema and carry their own capture
publication identity. Their association sidecars separately bind the observed
manual publication, never treating a recovery capture's nonce as a saved-file
witness. New unsaved documents have no manual publication witness until an
actual successful manual publication. Trusted readers retain native publication
metadata alongside validated document/assets, outside Application authored data.

Keep asset manifests, native document/identity/numeric meanings, ZIP structural
entry rules and extension unchanged. Version 3 explicitly amends
FORMAT-INV-001's determinism boundary: identical authored document and canonical
assets have identical semantic content excluding publication metadata; repeated
publications may differ in that metadata. Serialization of a supplied envelope,
including a fixed chosen token, remains deterministic with canonical ordering.
The version 2 determinism rule is not silently changed. This metadata exception
is part of the requested format approval. Semantic project digest excludes `publication` and
continues to describe authored content plus canonical asset identity. A separate
exact archive digest binds recovery storage integrity. Required-field,
unknown-field, duplicate-field, malformed-token and unsupported-version tests
cover this delta. A version 2 file is explicitly refused by the new native
decoder as an unsupported version; no version 2 token is fabricated from a hash.
Any V2-to-V3 import/conversion requires an explicit separately specified policy;
none is silently added by this proposal. V1 best-effort import remains the
already approved separate converter into a fresh unsaved native document.

## Recovery association and eligibility

Recovery is keyed by a persistent independently generated **line**, never by
original path or one shared untitled slot. Every ordinary native open/new
admission obtains a fresh line identity. Recovering an offered offline line
claims that existing line instead. Multiple lines may name the same original
path; their heads coexist. An unanswered, detached or corrupt old line cannot
be overwritten by an ordinary open or its subsequent autosaves. The Rust seam
must replace `recovery_slot(original)` with an opaque backend-issued line
capability carried by its registered session. A cache/disk allocation failure
can disable that session's autosave without preventing manual Save.

Each closed versioned sidecar records that persistent random line identity
(also called its line generation), checked line-local monotonic head order, immutable capture identity/digest,
cache-owned capture location, optional original association and the exact
manual publication observed when that line of edits was opened or last saved.
It does not persist process-local SaveSessionId, RecoveryId or SaveSequence.
An untitled line has no manual witness and its own persistent association
generation; this is the same line generation named above, not a second identity.
A new untitled line cannot reuse an unanswered prior line's head.
Discard close retires only its session's claimed line. It never discovers and
retires an unseen inherited head by original path. Explicit discard of a prior
offer retires only its separately claimed exact offline line/head. This differs
from the current development seam's path-wide inherited-head cleanup and is a
declared ownership-policy delta in this proposal. Detached/corrupt lines belong
to a separate inspection catalogue, not the single ordinary `offered_recovery`
prompt. They do not block new-line autosaves. A genuinely unanswered ordinary
offer retains the host's existing pending-offer gate until resolved.

Discovery validates the original manual file's envelope before granting a normal
offer associated with that file. If its publication matches the sidecar's base,
the head belongs to edits after that saved publication. If it differs, including
after Save As to that target, the old head cannot silently supersede the current
manual file. Classify it as a conflicting detached recovery capture available
only through explicit recovery inspection into a new unsaved document. Do not
delete its assets or assume temporal order from token inequality. A missing or
unreadable original is likewise explicit diagnostic/recovery state, not a clean
saved-file authority. Equal bytes or equal semantic digest never resolve a token
mismatch. The writer guarantee covers cooperating native publications that mint
fresh tokens. Restoring an exact old file, including its old token, can make an
old base match again and is observationally indistinguishable from that original
publication. This proposal cannot detect that restoration or promise temporal
ordering for arbitrary external byte copies. The normal offer describes a base
match and asks for explicit recovery; it does not automatically replace a file.
Observable token mismatches are detached conflicts, not inferred predecessors.
This external-copy limit is an explicit part of the proposed contract.

Manual Save does not depend on cache reads or writes. It atomically publishes
the fresh token with the complete native project. Only confirmed durable manual
publication advances saved-file authority; post-replacement sync failure retains
the existing explicit replaced-without-durability outcome. Cache retirement is
best effort only after confirmed durable replacement and reports failure. An
uncertain manual replacement never authorizes retirement. A crash before cleanup leaves a
head whose base no longer matches, so it is not a normal newer-than-manual offer.
Export Copy to a distinct path does not alter the active file's token or retire
its head. Save As uses the new target token to fence the target's old head;
the source association remains valid for its unchanged source file until exact
conditional cleanup succeeds. Unanswered prior heads are never overwritten just
to make a manual Save succeed. Source cleanup failure can leave a duplicate
recoverable line and must be reported; it must not claim the target was unsaved.
Save As preserves the active line identity, retargeting its next capture's
association only after the confirmed file publication. Exact old-head cleanup
may fail; the next autosave advances this same exclusively owned line to the
new target/base. A crash before that next capture can leave a duplicate normal
offer at the unchanged source, including an anonymous untitled offer. Discovery
labels such an offer as a prior line of edits, without claiming that no copy was
saved elsewhere. It never overwrites the Save As target through that source
association. After an uncertain manual replacement, autosave records the last
confirmed manual token as its base and retains the explicit uncertainty
diagnostic; neither visible replacement bytes nor rereading advances saved-file
authority. A mismatching surviving file selects detached inspection.

Persisted association paths are untrusted metadata: recovery never obtains
overwrite authority solely from a sidecar. A detached/conflicting or untitled
recovery opens unsaved and requires explicit Save As. Reconnecting a matching
normal offer to its original must validate the exact current publication and
ordinary destination ownership under file authority before assigning that path.
Cache path validation and original-path authority are separate checks.

## Exclusion, conditional cleanup and durability

Use one stable kernel-locked file inside the native recovery cache for all
association/capture publication, observed-head validation and collection.
Use the standard library's file locking API; no new shipping library edge is
needed. Hold the exclusive lock for the whole operation. Never unlink or replace
the coordination file while the cache is in use, never steal a lock by PID or
elapsed time, and refuse an unavailable lock. Kernel release after process exit
handles crashes. Explicit cache removal/recreation changes a persisted cache
generation; stale capabilities include cache generation, line generation and
head order/digest and fail rather than naming the new store. Qualification must
prove supported filesystem lock semantics; unsupported stores refuse native
recovery while manual Save remains available.

In addition, each line has a stable kernel lock held for the entire registered
session lifetime, including while idle. An offered offline line must be claimed
with a successful nonblocking exclusive line lock before it can be offered,
loaded or discarded. Keep that claim until the offer is resolved; recovery open
transfers it into the new session. A live or hung process's line is unavailable
to other processes, never inferred dead from a timestamp or PID. A normal open
of the same original uses its own fresh line rather than stealing this claim.
All head mutation and collection require both that line claim and the cache
operation lock. Discovery may hold the operation lock while trying a line lock
only nonblockingly. An unavailable operation lock likewise refuses without
waiting, so neither acquisition can form a wait cycle. Deferred cleanup must
reacquire the exact line claim or remain deferred.
Do not remove line coordination files during ordinary retention. Before each
publication, revalidate cache generation and coordination-file identity; a
detected replaced/deleted store refuses. Coordination assumes cooperating
access to the private cache; arbitrary external deletion during an operation
is outside the supported exclusion contract and must not be described as safe.

Backend-issued observed-head capabilities are required in the Rust seam, not
optional. Conditional retirement revalidates the exact persistent identity under
the cache lock, then publishes a retired association before deleting archives.
Absent/recreated/superseded heads are distinct stale outcomes, not idempotent
success for any path. A normal retired line may retain its order; a newly
created line always gets a fresh generation. Cache-wide discovery compares associated
originals under qualified destination/alias rules, rather than comparing only
already-loaded cache paths. Symlink resolution and atomic replacement must be
tested. A hard-link replacement splits files: the unchanged other link retains
its old publication and is not falsely treated as the newly replaced file.

Every capture archive resides in a cache-owned directory whose name identifies
exactly one persistent line, independently of the selected sidecar. This applies
to staging files and apparent orphans too. Every collection path, including
retention and orphan collection, requires that line's exclusive session or offline claim
and the operation lock, plus fresh durable republication of its selected
association as specified below. A file that cannot be unambiguously attributed
to a line is never automatically collected. A missing, corrupt or unsupported
association does not permit deleting its apparent orphan archives. Absence
observed in page cache cannot distinguish a never-published association from a
missing or newer-layout record. Such lines remain quarantined for explicit
inspection; automatic retention never manufactures a retirement from absence.
A sidecar naming any archive outside its own identified line directory is
corrupt, and cannot authorize load, collection or retirement. No cross-line
archive sharing is admitted by this codec; each capture owns its full assets.

Archive publication requires successful payload and directory synchronization
before any sidecar can name that archive. A failed archive sync never permits
head publication. Sidecar replacement includes synchronization of its freshly
written temporary file and the containing directory after rename. A failed
post-rename sync protects *both* the previous and attempted head's archive
closures. No cache reread or retry of fsync alone proves durability. Until a new
complete write to a fresh temporary sidecar, rename and directory sync confirms
a selected head, collection refuses for that uncertain association. The same
rule applies after every process restart: a cache read is never evidence of a
durable sidecar. Before *any* collection for a claimed offline line, validate
the selected sidecar and complete archive closure. The only protocol evidence
for an already named archive is that a
cooperating writer successfully synchronized it and its directory before naming
it; cache rereads do not establish durability. Whenever an offline line is
claimed for collection, freshly rewrite and synchronize its full validated
selected archive at a new immutable location with unchanged capture identity
and archive digest. Then freshly write the selected association with that new
location to a temporary file, synchronize it, rename it and synchronize its
directory. Failure of either fresh write keeps all potentially referenced
archives. Only successful fresh publication permits collection of other heads.
Do this even when no in-memory uncertainty flag survived. A retired sidecar is
also freshly confirmed before its former archives can be collected. This is
republication of existing recovery metadata/content, not a capture of current
Application state, ID log or close/discard checkpoint. Corruption is explicit,
and cannot authorize destructive cleanup.
Failed cleanup cannot free assets that either possible head still owns.

## Acceptance controls and open limits

The stopping rule is a stale head offered as current over a different manual
publication; deletion of a newer/foreign head; loss of a capture that either
uncertain head may reference; cache failure blocking manual Save; or saved-path
authority obtained from unchecked sidecar text. Any such counterexample blocks
acceptance. Optional layout/performance detail does not.

Required controls include A/B/A with every crash cut; repeated identical
captures; manual cache failure, corrupt/newer sidecar and absent cache; unanswered
and unoffered prior heads; untitled and named Save As; target/source cleanup
failure; two concurrently live processes; hung lock owner; stale cleanup after
line/cache recreation; symlink/hard-link/rename cases; injected archive, sidecar
and directory sync failures; uncertain publication followed by process-only
restart, collection and later power loss; lifetime line claims and explicit
offline offer claims; source/target lines sharing one original; unparseable old
lines alongside working new-line autosave; non-regular original paths such as
FIFOs refusing without a blocking open; and actual asset retention under both
possible heads.
Codec controls must exercise the actual native archive implementation, not merely
an in-memory model. Existing full repository and independent review gates apply.

This proposal does not yet qualify any platform, choose a wire schema for every
sidecar field or authorize changing current native files. The qualifying design
read is complete. Specific format-change approval was supplied on 2026-11-11;
implementation and qualification remain due.
