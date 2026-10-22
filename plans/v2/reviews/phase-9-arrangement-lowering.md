# Arrangement lowering

Status: implemented and integrated. Fresh independent Codex review found no
actionable defects, and all 26 integrated repository commands passed cleanly.
Independent documentation review required one test-coverage repair; its added
placement-order control and all affected checks now pass. This is not Phase 9 exit or production qualification.

## Requirement and observed V1 law

Lift the remaining Phase 9 same-key and placement-length refusals using the
actual V1 semantics. The initial brief assumed that a release belonged only to
one authored note. V1's polyphonic allocator instead releases every active
voice on that pitch, including notes from another placement or repeat pass.
The sequencer also joins a same-key onset to a held note ending at that tick.
The implementation follows those inspected laws; it does not invent independent
authored-occurrence releases that the cold compiled payload cannot express.

Acceptance fails on extra/missing onsets, a tie retriggered or a key-wide release
mispaired, incorrect Clip/Repeat windows, unstable within-tick ordering,
arithmetic overflow, unbounded expansion, silent note-set changes, a missing
instrument silently skipped, partial refused playback or a false fidelity claim.
Optional implementation detail does not block acceptance.

## Implementation and scope

`note_onsets` expands Clip/Repeat placements within their effective window.
`v1_voices` applies ties and pitch-wide release to the ordered onsets. Event
lowering and peak calculation share that normalized note set. Song end clips
held voices, and notes may ring beyond their placement before that boundary.

The cold cumulative `MAX_NOTE_ONSETS = 2^18` per-instrument bound is checked
before each note's repeated passes are expanded. It bounds preparation work,
not production rendering or the application's separately bounded event list.
More than V1's 128 onsets at one tick in one placement refuses by name; no
silent expansion trimming is reproduced. Tick products/sums are checked.

Unmodelled legato changes the note set and now refuses explicitly. Glide alone
keeps its sound-difference mark. Project-level validation refuses an audible
missing-instrument reference before any plan exists, including compiled and
mixed application admission. Inert track/placement cases and an instrument-free
project remain exempt. This is conservatively stricter than V1 if its fallback
instrument would itself be silent. A separate onset-walk refusal may make the
missing-reference diagnostic less precise; it cannot produce partial playback.

The existing multi-note island marker remains `UnsupportedScope`: V1's release
tails consume voices differently. Durationless notes, Note Grid/racks,
ornaments and expressions remain refused. Tempo ramps keep their ADR-0049
comparison category. There is no new schema, public enum variant, dependency,
unsafe code, canonical revision or raw-take interpretation.

## Controls and verification

The [arrangement module](../../../crates/pertylizer/src/lowering/tests/arrangement.rs)
contains the 22 independently reviewed tests plus one test-only review repair. Its oracle runs the actual V1
`SequencerEngine` and `VoiceAllocator`; the lowered events must have the same
gate edges and velocities, pair successfully and smoke-render through V2.
The comparison maps both sides' ticks through V2's tempo map. It does not
measure V1's sample-level tick timing or compare zero-length envelope output.

Controls cover overlaps, both placement modes and window lengths, ties across
passes/placements, cross-track releases and storage order within a placement,
tempo changes, song-end release,
determinism, expansion bounds, voice limits, unsupported expression/legato,
glide-only diagnostics, overflow and removed stale refusals. Project and actual
application tests add missing-reference rejection and inert-case controls.
The independent documentation reader found that no control discriminated
placement order at one tick. Codex added
`placement_order_within_a_tick_decides_a_zero_length_tie`: fixed tracks and
patterns, reversing only placement insertion, compare both outcomes against V1.
One order ties into a long gate; the other releases both gates immediately.
The reader explicitly permitted author self-audit and affected tests for this
test-only repair, without a focused reread.

Sixteen of the initial seventeen controls failed before the implementation.
All twelve intended mutations were caught. The first absent-reference mutation
failed to compile, so it was rerun as a compiling early return and was caught
by three tests; that compile failure is not counted as behavioral evidence.

The author's twelve final package/configuration commands exited zero with raw
logs, including Clippy, ordinary application tests, mixed headless lowering,
GUI flow and retirement selections. A frozen seven-file snapshot received a
fresh read-only Codex uncommitted review without actionable defects. Every
final author file matched that snapshot by SHA-256 before integration; all
seven integrated files matched it again on the newer `0a4110db` base.
The subsequent Codex repair adds only the placement-order test; the six other
reviewed files and every production expression remain byte-identical. The earlier wrong-directory review of
the clean main worktree was discarded and supplies no review evidence.

The complete integrated repository gate passed all 26 commands without warnings,
including the evidence simulator, 42 documentation-checker controls, 17 collector
controls, mixed engine tests (1,154 passed, two ignored), mixed headless lowering
(380 passed, three ignored), both GUI selections and Rust 1.98. Ignored controls
do not count as passing evidence. Raw commands, exit codes and logs are retained
in `/tmp/phase9-arrangement-integrated-gate/results.json`. This gate predates
only the placement-order test and final documentation/status edits.

The independent semantic review accepted the implementation/evidence scope
subject to the coverage repair above. After the test-only repair, both default
and mixed headless selections pass all 23 arrangement controls, and formatting plus both corresponding all-target
Clippy checks pass cleanly. Their exact commands and exit codes are retained in
`/tmp/phase9-arrangement-order-followup-final/results.json`. The six unchanged
reviewed files were hash-checked again; the seventh differs only by the added
test. No full Phase 9 acceptance is inferred.
