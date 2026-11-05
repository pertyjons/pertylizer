# Phase 10C retained history admission

## Scope and falsifiers

Qualify retained backing admission for the existing complete-document history. This is an
intermediate 10C delivery, not storage acceptance or phase exit. No persisted format, protocol,
shipping dependency or unsafe code changes.

Falsifiers: a published history exceeds its byte grant; a refusal alters the canonical document,
allocation floors, cursor or redo suffix; restoration is incorrect at an exact sufficient grant;
capacity grows outside admission; or shared asset payloads are copied during history operations.

## Charge and ownership

`ApplicationLimits.history_bytes` admits the entire reserved entry array,
including unused capacity, plus each retained entry's affected-reference
capacity and both before/after `ProjectSnapshot::retained_storage_bytes` quotes.
The array is reserved at construction and cannot grow during normal preparation.
Every quote includes typed backing and encoded bytes under snapshot_storage's
supported-build Arc model. Inline snapshot handles are deliberately overcharged
alongside their containing entry. There is no sharing credit: adjacent captures,
owner tokens and shared immutable PCM are charged per pin, conservatively.
This is requested backing, not unique retained memory, allocator overhead or RSS.
Asset payloads remain shared. At this delivery the independent admitted-asset
budget retained payloads for the owner lifetime. Later explicit orphan collection
has its own [bounded work and qualification](phase-10c-asset-reclamation-work.md);
only exclusive final release can credit that budget.

`restoration_bytes` separately admits the current snapshot. Forward preparation
and undo/redo both check it, including reconciled allocation and Script-name
floors. A configured limit may refuse a larger historical restoration; no
restoration is promised for an insufficient grant. Existing logical document,
preparation and asset limits remain independent. Temporarily held preparations,
results, saved captures and runtime/compiler/job owners retain their separate
host budgets; this grant does not claim whole-process or preparation-peak coverage.

A forward candidate charges the retained prefix and candidate entry; the redo suffix stays alive
until successful publication. This is a post-publication retained grant, not a transient peak grant.
Undo/redo charges all retained entries plus its separate current capture. Reservation rechecks the
grant before borrowing the exclusive publication capability. No automatic eviction or garbage
collection is introduced.

## Required qualification

Exact-boundary, one-byte-under, refusal/redo preservation, initial capacity, reservation recheck and
full-history restoration controls accompany the existing identity, Script-floor, shared-asset and
allocation-free-publication tests. The core repository gate and independent uncommitted review must
pass before committing the admission candidate. EVD-0029 must then run at that committed revision
before ADR-0015 acceptance. Later 10C work remains active.

The collector's `--committed` mode writes separate `history-retention-committed` artifacts. It
verifies every enumerated source against the captured Git revision before and after collection,
requires unchanged HEAD and source hashes, and never grants acceptance automatically. Source
mismatches fail collection; old exploratory artifacts remain intact. The normalizer retains
committed provenance only when the revision, HEAD and observation status agree.

The normalizer checks receipt consistency and log digests; its observation label is not independent
proof of provenance. Acceptance review must verify recorded source hashes against the named commit.
A failure after collection may leave a new log beside an older receipt; digest mismatch rejects that
pair. Such a pair is not evidence of a successful run.

## Review record

The independent Claude Code reader used only Read/Grep/Glob, with MCP and slash commands disabled
and no delegation. The [initial review](reviews/phase-10c-admission-initial-review.txt) found a
capacity-growth/branch-refusal defect, missing qualification tests, quote error classification and a
missing navigation link. The implementation now reserves its fixed array at construction, checks the
applied prefix at final reservation and reports quote failures separately from insufficient grants.

The [focused reread](reviews/phase-10c-admission-focused-review.txt) found no blocking production
defect, and requested nonempty-prefix/redo boundary and committed-collection controls. Those
controls and the removal of the obsolete production reservation test hook received a [final focused
read](reviews/phase-10c-admission-final-review.txt), which found no blocking defect. Its remaining
test-ordering gap is repaired: the mocked collection asserts exactly one source check has occurred,
and failed post-collection checks must leave the newly collected log. An additional Script-floor
restoration control checks the actual reconciled capture at its exact grant and one byte under,
without assuming equal capacities between historical and restored snapshots. These test-only changes
receive author self-audit and affected test/Clippy/format gates under the review protocol.

The [quality receipt](reviews/phase-10c-admission-quality-results.json) retains the complete
repository gate and affected repair rechecks. This delivery does not accept ADR-0015 or close 10C;
its committed-source measurement and evidence review remain prerequisites for storage acceptance.
