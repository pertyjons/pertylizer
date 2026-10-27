# Phase 10A crossing-note gate restoration

Status: verified under the standing branch-only review waiver. This does not complete exact-source
activation, S007/P07, ownership/value coverage or phase acceptance.

## Failure and selected behavior

An ordinary activation previously replaced an omitted crossing note's release
with a broadcast gate write. With two voice instances, A starting before the
seek destination and releasing after C starts could therefore silence C. The
transport regression records A at [0, 6Q), C at [4Q, 10Q), and destination 3Q.
C must remain audible throughout its own interval after ordinary output latency.
The regression failed before the repair.

The release still lowers each declared main gate and unique trigger destination.
For a group with independent voice instances, it lowers only rows not held by a
future note that the candidate actually starts. A shared scalar gate retains its
shared write. Unheld rows are still lowered, including rows raised by automation.
Original crossing notes are cut at activation rather than resumed. Input history
and suffix selection retain the existing authored-position rule; physical masks
follow the final stamped note order and actual identity allocation.

The off-thread finalizer follows generation-qualified note identities. A matching
release removes an entry; a displaced voice remains protected through its actual
fade interval. Removing it at fade start would truncate an unrelated audible
fade. The new fade control compares complete audio with an otherwise identical
stream containing no crossing note.

## One runtime and checked scopes

A private preparation marker passes through the existing commit walk. Ordinary
activation expands every marker into checked, zero-only parameter spans and
admits the final expanded event list before registering a candidate. No logical
marker executes in the renderer. Working-copy minters preserve failure atomicity.
The existing scheduler, offer, adoption, collection and publication arbiter remain
the lifecycle authority. Live ingress ownership remains excluded by the existing
store guard, including queued notes whose open count has already returned to zero.

The existing opaque scoped-restore payload distinguishes mixed restoration,
exclusive zero-only gates, and preparation markers. The renderer refuses markers,
foreign plans, interior group headers, invalid spans and exclusive spans under a
mixed owner. Existing public mixed constructors retain their semantics.
Measured EventPayload and TimedEvent sizes remain 64 and 80 bytes; the opaque
ScopedParameterRestore changes from 40 to 48 bytes. Storage uses actual sizes.
This change introduces no serialized contract, manifest change or unsafe code.
The two activation error variants fall within the standing experimental Core Rust
API approval.

## Loop identity and capacity

A loop cannot replay a fixed physical mask: its allocator can retire generations
and choose different indices on later passes. Internal loop normalization instead
keeps a logical marker with its note slot and a checked emission bound. With N
independent instances and K held suffix notes reaching the group, at most
min(N-K, K+1) contiguous unprotected spans can be emitted. Scalar groups charge
one write. Entry, repeating and junction admission charge these bounds.

At each actual marker position, the loop uses preallocated scratch and its compact
held-token prefix to map current reminted identities to physical rows. It emits
checked spans through ordinary compiled publication. Traversal is bounded by
admitted instances, held tokens and declared note magnitudes. Scratch and enlarged
held tokens are included in retained-storage admission. Existing loop stealing
refusal remains. The renderer adds no ownership scan or allocation.

## Falsifiers and review

Premature silence of C or a fading voice, a lost gate or trigger destination,
unheld automation remaining raised, stale-generation ownership, cached loop
indices, undercharged event or storage bounds, accepted mixed/foreign scopes,
callback allocation, or authoritative mutation on failed preparation blocks
acceptance. Optional future detail does not.

Design consultation identified the original loop-normalization omission before
implementation. The revised design retained logical markers until actual loop
emission; its focused reread found no blocking defects. The implementation read
also found no actionable defects. These are fresh, read-only same-family reads
under the standing branch-only waiver because Claude quota and Gemini
authentication are unavailable. They cannot qualify a merge to main or a release.

Targeted verification has 1,093 passing engine unit tests, one existing ignored
test, and 65 passing transport tests. Loop witnesses include independent audio
expectations across callback partitions, actual generation retirement with multiple
physical indices, and zero callback allocations. The [verification record](reviews/phase-10a-crossing-gate-quality-results.json)
retains all 42 clean complete repository/conformance commands, including feature,
MSRV, consumer, evidence and real-time source checks. The first run caught the
missing transitive source-check coverage; bounded gate traversal moved into a
scanned hot file, pure Copy helpers received individual justifications, and the
focused reread found no defects. The complete gate then ran again from the start.
