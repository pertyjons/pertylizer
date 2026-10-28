# Phase 10B shared compiled lifecycle storage

Status: checked shared lifecycle component under fresh-reader waiver, 2026-10-29.
No phase exit.

Keyed stamping and exact admission/preparation still use one lifecycle authority.
Both stamping passes now use fixed fallible book arrays through a generic
insertion policy inside the original open/record bodies. Existing growing-book
callers keep their behavior. Unused keyed-only open/record wrappers were removed;
no remaining caller used them. Pairing, victim selection, purge, tail commitment,
address matching, mint/release timing and the hot renderer are unchanged.

For N inputs, validation reserves N open records and, with stealing, N stolen
records. A refused validation onset is still recorded. Commit reserves at most
min(N, producer capacity) open/outstanding records, N deferred releases, 3N stamped
events and, with stealing, N stolen records, 3N stable-sort scratch events and
3N share-check positions. Without stealing the stolen/sort/share arrays are empty.
Every count/Layout/byte sum is checked, all commit arrays are reserved before
minting and granted capacity is inspected before filling. Checked inserts cannot
grow. Typed ScheduleStorageError remains separate from semantic scheduling and
identity-copy failures; its rebasing has no invented event index.

ScheduleStorageQuote uses a finite ScheduleEventCount and PreparedBytes. It is
readonly and allocation-free, publishing validation, commit-only, complete
stamping-peak and retained output/outstanding backing bounds. Validation storage
is explicitly destroyed before commit storage is allocated, so stamping's bound
is the maximum of the two phases. Borrowed input, plan/minter/identity-copy owners,
caller placement arrays and remaining exact-source owners are separate charges.
Allocator overhead and inline headers are excluded. These backing bounds are
not the full native compiler/runtime grant or a CPU/latency result.

Steal output is ordered with preallocated bottom-up stable merge scratch. Left
entries win equal-time comparisons, preserving complete stamped tie order,
including reset before onset. The same share check follows. The temporary
open.entries() vector is eliminated by filling the fixed outstanding array
directly from unreleased entries. Drop counters, complete TimedEvent payloads,
first semantic errors and resulting minter state match the parent. The public
in-place stamp_into retains its existing semantic-error mutation contract;
allocation/layout/grant refusal occurs before minting. Control/activation callers
retain their existing commit-or-discard working-copy boundaries.

The first independent public byte measurement falsified the initial bound on an
actual steal: admit_linear copied positions into an unlisted frame vector. That
owner is removed by reading the borrowed typed positions through a pure accessor
in the existing window scan. The loop's existing u64 extension uses identity;
there is still one scan and one error constructor. Exact arithmetic, earliest
window selection, saturation and error fields are preserved. Loop extension/
sorting/storage are unchanged and outside this component. The final measurement
passes with the original bound and assertions intact.

Six new library tests compare full keyed/exact walk results and minter state
against frozen f91982b5 bodies over 1200 mixed generated lists and 1200 paired
lists plus explicit stealing, retrigger, tail, density and clock extremes. Three
thousand operations per policy compare legacy growing-book state and behavior.
Every positive validation/commit reservation position is faulted; the existing
safe allocation-event guard verifies cleanup and unchanged minters. Stable merge
matches the old stable sort over 136 adversarial lengths with repeated time keys,
without allocation. Actual layout, allocator, over-grant, nonempty/full and sort
precondition faults are checked. Two thousand generated position lists plus
explicit boundaries/extremes compare every linear verdict/error field against
the frozen original with zero allocation. Loop verdicts also match the frozen
unchanged wrapper. No unsafe allocator implementation was changed.

Two new integration tests use the existing allocation-counter dependency to
measure actual public stamp_into peak and retained arrays over finite lists,
held notes and actual steals, alongside allocation-free quotation, overflow and
semantic-failure cleanup. Inherited owners are constructed outside measurement.
The frozen book, both stamping passes, scan/check/linear and loop wrapper bodies
match their parent exactly after canonical rustfmt with declared import/type/
caller/visibility adapters. Frozen commit calls the original frozen linear
checker, so the new scan is not its own oracle. No dependency, feature, unsafe,
persisted or wire contract change is introduced.

The [quality receipt](phase-10b-schedule-storage-quality-results.json) retains all
19 successful final core commands, eight Rust hashes, log hashes, qualified
library/integration results, oracle audit and review provenance. The default
synth_engine_v2 library run has 1150 passing tests and one pre-existing ignored
test; both new integration tests pass. The gate has no warnings/errors and
includes deterministic simulator evidence. The
[document gate](phase-10b-schedule-storage-document-gate.json) checks the final
three Markdown documents. No feature, dependency, build configuration or phase
exit change requires the additional complete-gate matrix.

The [initial design consultation](phase-10b-schedule-storage-design-review.txt)
found no blocking defect and noted the eliminated entries() intermediate. The
[focused scan consultation](phase-10b-schedule-storage-scan-design-review.txt)
accepted the measured hidden-owner repair. The
[code review](phase-10b-schedule-storage-code-review.txt) found no concrete defects.
No post-code-review Rust repair was needed. Readers used configured gpt-6.1-terra
with fresh context, without edits, tests, delegation or synth MCP; no independently
attested provider metadata is claimed. Completed tool FINAL_ANSWERs have no
numeric CLI status. These are same-family waiver reads under AGENTS.md, not
different-family independent reviews. The
[restricted Claude attempt](phase-10b-schedule-storage-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The
user selected Terra fallback and prohibited Gemini/agy. No merge or release.

Remaining exact-reference/projected-note/source owners, the rest of native
compiler/preparation storage and full runtime grant, actual native combined-host/
private PCM qualification, recording replace/recovery, job consumers, adapters
and all 10C–10E obligations remain required under the full Phase 10 objective.
