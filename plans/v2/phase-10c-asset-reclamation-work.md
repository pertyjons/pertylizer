# Phase 10C orphan asset collection work

Status: Qualified Application ownership slice. This component record does not
itself close the phase. The later approved handoff and final adoption are recorded
in [REV-P10C](reviews/phase-10c-exit-review.md).

## Boundary

Provide an explicit cold dry-run and collection API for admitted canonical asset registry ownership.
It neither deletes asset files nor changes a persisted format. Current and retained-history
references are reported separately from orphan entries pinned by external captures, preparations,
saves/recovery, compiler/runtime plans or jobs. Collection must not destroy required bytes or credit
their admitted payload budget while another strong handle retains them.

A registry orphan is eligible only when its Arc is exclusively registry-owned. No Weak asset
capabilities are exposed; a concurrent clone needs an existing strong owner, which excludes
exclusive ownership. The final removal site uses Arc::get_mut and conservatively defers even an
unexpected weak handle. Pins that appear after dry-run must defer release, reported distinctly as
DeferredCandidate rather than a PinnedOrphan already excluded during dry-run. Pins that drop after a
report do not silently expand its explicitly authorized candidate set; request a fresh dry-run
instead.

## Plan and final publication

A bounded report/plan retains opaque SnapshotLifetime provenance, expected revision, preparation
epoch and sorted asset IDs/statuses, not snapshot content or asset handles that would perturb
exclusivity. Reject an oversized report by prechecking entry count and minimum requested backing
before allocation; reserve fallibly and verify actual capacity before returning a report. This is a
retained-backing grant, not an allocator/RSS or transient-peak guarantee. Hosts also bound
concurrently held plans/reports. Every asset in the admitted registry is accounted for; no truncated
report is success.

Consume the sealed plan under the serialized owner. Check private ownership before revision and
epoch; a foreign plan is returned unchanged. Stale plans must not release assets. Recheck actual
candidate exclusivity immediately before mutation; newly pinned candidates are reported deferred.
Report the exact IDs and payload bytes actually released. All fallible result allocation, checked
byte arithmetic and checked next epoch happen before registry mutation.

An actual release advances the same preparation epoch as explicit history trim. Old preparations
cannot restore their earlier admitted registry after collection. If no registry entry is released,
preserve the epoch and outstanding work. No canonical revision, current history-state identity,
cursor or redo changes. CanonicalAssets must retain its own exclusive-owner check at the removal
site.

## Falsifiers and tests

- Dry-run pins candidate bytes or changes document/history/registry/epoch.
- A current/history asset or externally pinned orphan is released or receives
  asset-budget credit.
- Newly pinned candidates are released, or an unauthorized newly eligible asset
  is collected from an older plan.
- A foreign/stale plan mutates the receiving registry or loses its capability.
- An old prepared edit republishes collected admitted entries.
- Epoch/byte overflow or report allocation failure changes any state.
- A no-op collection invalidates unrelated work or reports bytes never released.

Use imported PCM, reference removal, explicit history trim, both external-pin lifetime orders and an
actual Application compilation ticket across collection. Exercise source/save/recovery/job captures
when those consumers exist, before full 10C exit. The complete repository gate and independent
code/contract review are required before delivery. Strong-owner accounting is conservative; this is
not an RSS limit or a new automatic-eviction policy.


Fully reclaimed entries leave the admitted registry and its collision evidence;
a later import is fresh admission. All retained entries still require exact
bytes/encoding checks, and collection never changes digest meaning or a native
file. The tested release budget is payload bytes only; retained registry/report
metadata and allocator overhead must not be described as freed payload.

## Delivery record

The explicit dry-run and collection APIs are implemented on ApplicationCore and
ApplicationService. Their plans preserve private lifetime provenance and fence
revision/epoch changes without retaining asset payloads. Reports distinguish
originally pinned orphans from candidates deferred during final recheck. Actual
exclusive release alone credits the admitted payload budget, including zero-byte
entries, and fences older preparations without changing canonical revision or
history position.

Fifteen focused collection tests cover current/history ownership, snapshot and
lease drop orders, a real compilation ticket, newly pinned candidates, foreign
plans with matching public headers, stale plans, exact/insufficient report grants,
allocation and capacity failures, epoch exhaustion, partial collection and budget
reuse. Five asset-store tests cover final strong/weak exclusivity and retained
collision/encoding checks through both insert and retain_admitted. Reimporting a
fully collected payload preserves its asset digest and receives fresh sample
identity. Save/recovery and delayed-job consumer controls remain required when
those consumers are implemented; these tests do not qualify nonexistent paths.

The [initial independent review](reviews/phase-10c-asset-initial-review.txt)
required clearer budget/deferred reporting, actual-capacity failure controls,
reimport/collision controls and a payload-specific byte type. The
[focused review](reviews/phase-10c-asset-focused-review.txt) required direct
retain_admitted controls and one shared payload-length definition for admission
and release. Both repairs are implemented. The
[final review](reviews/phase-10c-asset-final-review.txt) found no defects. Each
reader was a fresh Claude Code session restricted to Read/Grep/Glob, with MCP and
slash commands disabled and no delegation. The remaining shared-Arc test-strength
note does not change the tested collision contract and needs no repair.

All 32 complete repository gate commands passed on the final Rust candidate,
including the simulator, workspace and feature-specific checks, MSRV and standalone
consumer fixtures. No gate log contains a compiler warning or error. The
[quality receipt](reviews/phase-10c-asset-quality-results.json) records command
results, output digests, reviewed source hashes and focused-test evidence. The
separately reviewed ADR-0019 policy is accepted with this delivery; its origin
implementation remains outstanding. No native/wire contract, shipping dependency
or phase exit changes.
