# EVD-0029: Transaction history retention

| Field | Value |
|---|---|
| ID | EVD-0029 |
| Status | Active |
| Phase | 10C |
| Created | 2026-11-05 |
| Last reviewed | 2026-11-05 |
| Supersedes | — |
| Superseded by | — |
| Source revision | Pending |
| Retention | Until phase exit |
| Related | ADR-0015, APP |
| Artifacts | Rust harness, collector, exploratory log/source receipt/summary linked below |

No observation here is retained acceptance evidence. The worktree contains
pre-existing uncommitted 10B/10C source. Before Complete status, ADR acceptance
or a gate consequence, follow [ADR-0015's ordered prerequisites](../../decisions/ADR-0015-history-representation.md#specification-update-and-acceptance-prerequisites):
qualify admission, commit the complete candidate, then rerun at that exact
committed admission revision.

## Question and falsifier

What requested retained-byte cost must a history admission policy account for,
beyond the existing history-unit, encoded-document and owner-asset limits? How
do retained backing and instrumented allocation peaks vary with authored note
count, transaction count and shared PCM size?

Current ApplicationLimits already combines finite history-unit and per-document
encoded-length limits. The experiment does not claim that current retention is
unbounded. Its gap is direct accounting/admission of requested retained backing,
including typed containers and encoded captures. This experiment measures the
combined owner backing, not the typed-to-encoded ratio or a worst-case bound
from encoded length.

The representation indicator is that, for 2048 notes and 32 edits without PCM,
additional retained bytes per edit are at least 80% of the open owner's backing.
An observation below that threshold would refute this full-snapshot-cost
indicator for that fixture. The indicator is neither a product memory threshold
nor by itself a proof of proportional growth. Report the per-edit changes
across all three note counts; infer no universal scaling law.

The numerical indicator was specified after a structural smoke run. The initial
count-only framing also omitted the encoded-document limit; this was corrected
after independent semantic review. The observations remain exploratory, not a
confirmatory rejection of existing limits or accepted evidence. No inverse,
fragment or persistent-tree implementation is measured, and no speed or
superiority claim over those alternatives is permitted.

Controls must show that lifecycle accounting balances to zero, that escaped
snapshots remain alive across owner drop, that shared PCM is not copied per edit,
and that retained bytes stay unchanged through the 1st, 4th and 16th extra
undo/redo cycle. This bounded check cannot rule out growth at still longer
histories or cycle counts.
The normalized report names the maximum-peak phase and also retains every
phase's peak plus a separate maximum over Application edit/restoration phases.
Do not attribute the construction peak to the Application edit path.
A failed control makes the observation Inconclusive, regardless of the preferred
storage conclusion.

## Inputs and controls

Use the real ApplicationCore and the existing canonical note-rack fixture.
Build all fixture data within the measured lifetime and mint added notes through
AllocationAuthority. Deterministic open entropy avoids an OS entropy path.

The matrix is 1, 256 and 2048 authored notes; 0, 8 and 32 scalar pitch-edit
transactions; and absent, 1 MiB and 8 MiB PCM sample payloads (plus the canonical
PCM header). Alternate MIDI pitches 61 and 62 so every requested edit commits.
All dimensions use the same implementation and operation path. Run each case
three times in fixed order and require identical complete observations,
including retained bytes, instrumented peaks, allocation volume and counts.

Measure open, append, undo-all, redo-all, extra undo/redo cycles at checkpoints 1, 4 and 16, snapshot pin,
undo-all plus branch replacement, pin drop and owner drop separately. With zero
history the undo/redo phases must allocate zero bytes/blocks and retain the
same bytes as append. These are instrument null controls: they execute zero
Application operations, not empty undo/redo requests. No claim about the
allocation behavior of an actual empty-history request follows from them. Additionally import a sample,
pin the imported snapshot, undo the import and replace its branch, then drop
the owner before the pin in one control, and the pin before the owner in a
second. In the second order, check that both current and all retained history
captures have no asset references after the pin drops. This isolates
owner-lifetime admitted assets from current/history references and external
snapshot custody. Pin creation must allocate no new backing, and the first
drop in each order must free less than 1 MiB, well below the 8 MiB payload.
Across the matrix, the 7 MiB retained difference must stay constant through all
live phases and all non-construction phases must allocate exactly the same
bytes for either PCM size. This also detects transient payload copies.
The two-order control repairs an attribution ambiguity in
the first exploratory trace; that earlier trace is superseded, not accepted.

## Method

Use allocation-counter 0.8.1, already a dev dependency, on the current thread.
Sum signed net allocation deltas across contiguous measured transitions. For
each phase, absolute requested-byte peak equals retained bytes on entry plus
the phase's maximum positive delta. Report requested allocation sizes, not RSS,
allocator usable size, size-class overhead, stack usage or runtime/job memory.
The counting allocator implements reallocation as allocate/copy/free instead
of System's possibly in-place reallocation. Peaks therefore describe this
instrumented allocation path, not production allocator peaks. Allocation
volumes and counts likewise describe that instrumented path, because each
reallocation counts the complete new allocation, rather than a possible
in-place resize. "Absolute" here
means relative to the measured owner's lifetime, never the entire process.
Open/import peaks include fixture construction, JSON construction, note clones
and the temporary f32 PCM buffer. Attribute these peaks to the complete fixture
and open/import window, not Application code alone.

An enclosing lifecycle measurement must finish at zero bytes and allocations.
Its total allocated bytes must equal the sum of measured transitions. Store
observations in stack values and serialize/print only outside measurement.
Do not use the enclosing counter's nested peak: its aggregation adds child
peaks, which is not an absolute peak across the lifecycle.

Require exact repeatability of every observation field on this build. Report environment,
toolchain, target, profile and source hashes. Cross-build byte equality is not
claimed. An unexpected result or failed control blocks a storage conclusion.

## Reproduction

```bash
python3 -B plans/v2/evidence/phase-10c/collect_history_retention.py
python3 -B plans/v2/evidence/phase-10c/history_retention_summary.py \
  plans/v2/evidence/phase-10c/history-retention-exploratory.txt \
  plans/v2/evidence/phase-10c/history-retention-exploratory-source.json \
  > plans/v2/evidence/phase-10c/history-retention-exploratory-summary.json
python3 -B -m unittest discover -s plans/v2/evidence/phase-10c -p 'test_*.py'
```

The [harness](../../../../crates/synth_project_v2/tests/history_retention.rs) and
[fixture](../../../../crates/synth_project_v2/tests/support/history_retention_fixture.rs)
execute the controls. The ordinary test gate runs the small lifecycle control;
the complete matrix is explicitly selected by the command above. The collector records source hashes and raw output; its receipt always remains
exploratory/Pending and does not automatically assert a committed-source
acceptance result. It invokes the ignored matrix with `--nocapture`. A preceding smoke
run tested the counter/fixture mechanics and is not retained evidence.

## Results

The exploratory matrix contains 27 cases, each repeated three times, plus both
asset drop orders repeated three times. All complete observation fields match
across repeats. Every lifecycle returns to zero requested bytes and allocations.
The raw [observations](history-retention-exploratory.txt),
[source receipt](history-retention-exploratory-source.json) and
[normalized summary](history-retention-exploratory-summary.json) remain
exploratory and cannot qualify ADR acceptance.

Environment: Linux x86_64, Rust 1.99.1, Cargo test profile with workspace
`opt-level = 1`. The receipt records build environment overrides and source
hashes; these hashes are diagnostic provenance, not a substitute for the
required committed source revision.

For 32 scalar edits without PCM, requested retained bytes are:

| Authored notes | Open owner | Additional after 32 edits | Additional per edit |
|---|---:|---:|---:|
| 1 | 4,228 B | 139,648 B | 4,364 B |
| 256 | 79,271 B | 2,541,024 B | 79,407 B |
| 2048 | 610,024 B | 19,525,120 B | 610,160 B |

The last ratio is approximately 100.02%, meeting the exploratory 80% indicator.
Across the three note counts, per-edit retention closely follows open-owner
backing in this fixture. The owner total includes more than just document
storage, so this is not an exact decomposition or a universal scaling law.

Changing PCM from 1 MiB to 8 MiB adds exactly 7,340,032 B throughout all live
matrix phases, at every note/history coordinate. Editing/restoration allocation
volume is identical for the two PCM sizes. Metadata and asset references still
consume per-snapshot backing; shared payloads do not make snapshots free.

In the 32-edit cases without PCM, the first undo-all adds a separate reconciled
current snapshot: at 2048 notes, retention rises from 20,135,144 B after append to 20,745,152 B, adding 610,008 B.
The analogous increases are 79,255 B at 256 notes and 4,212 B at one note.
In these note-edit cases, restoration creates a fresh current document rather
than sharing the historical capture's body. This extra retained copy must be part of the restoration
allowance, separately from transient preparation.

Against that post-restoration baseline, retained bytes stay unchanged after
the 1st, 4th and 16th extra complete undo/redo cycles. At 2048 notes and 32 edits without PCM, branch replacement
reduces retention to 1,838,760 B while the old snapshot remains pinned, then
1,228,752 B after that pin drops. The history Vec retains capacity after
truncation; no allocator shrink or general reclamation policy is claimed.

The pin-first asset trace retains 8,397,760 B after dropping the imported
snapshot, despite no current/history asset references. Dropping the Application
owner then releases everything. In the opposite order, the external snapshot
retains 8,394,254 B after owner drop and stays readable; dropping that pin
releases everything. Pin creation allocates zero bytes. The first drop frees
5,518 B or 9,024 B respectively, well below one PCM payload.

Instrumented peaks remain phase-specific. For one note, zero edits and 8 MiB
PCM, fixture/open peaks at 16,778,496 B; append is a null phase at 8,393,646 B,
and branch peaks at 8,402,468 B. The summary retains every phase peak and names
the phase producing its overall maximum. These are counting-allocator window
measurements, not production allocator or process peaks.

The [initial method read](../../reviews/phase-10c-retention-method-review.txt)
and [focused method reread](../../reviews/phase-10c-retention-method-rereview.txt)
record the repaired controls and attribution limits. The completed artifact
has a [final semantic read](../../reviews/phase-10c-retention-final-review.txt)
and [focused reread](../../reviews/phase-10c-retention-final-rereview.txt).
The final reread found no blocking defect; its three minor wording corrections
receive author self-audit and the documentation gate. The normalized report binds
its raw log and source receipt with SHA-256 digests; its reproduction command
writes the linked summary file. The normalizer's malformed-run controls cover
missing/duplicate/nonidentical records, invalid fields/counts, failed tests,
cycle growth and lost/unequal asset custody traces.

## Limitations

This is a single-threaded software allocation experiment over a bounded fixture
matrix. It does not establish process memory limits, real projects' typical
size, final history defaults, optimal storage, asset garbage collection or
production readiness. The current owner retains all admitted assets even when
visible references and redo are removed.

## Conclusion

Exploratory outcome: the indicator is met and the bounded controls pass. This
quantifies the snapshot cost a direct retained-byte policy would charge,
alongside the existing encoded-length and history-unit limits. It does not show
that those existing limits are unbounded or that a product budget is exceeded. It does not establish that any unbuilt alternative is
better, nor select a product memory limit.

[ADR-0015](../../decisions/ADR-0015-history-representation.md) proposes keeping
the qualified snapshot semantics with separate retained-byte admission as the
next slice. Its status remains Proposed. This record remains Active/Pending,
with no accepted gate consequence, until admission is qualified, the complete
candidate committed and evidence rerun against that exact admission revision,
as the named acceptance prerequisites require.

The [quality receipt](../../reviews/phase-10c-retention-quality-results.json)
records the risk-selected gates, collection result and author digest checks.
