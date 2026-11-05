# EVD-0029: Transaction history retention

| Field | Value |
|---|---|
| ID | EVD-0029 |
| Status | Complete |
| Phase | 10C |
| Created | 2026-11-05 |
| Last reviewed | 2026-11-05 |
| Supersedes | — |
| Superseded by | — |
| Source revision | `9dc5cb01bfa0a8c0c25d22ad08522b245b2205a7` |
| Retention | Permanent |
| Related | ADR-0015, APP |
| Artifacts | Rust harness, collector, committed and exploratory logs/receipts/summaries, Git provenance check and independent reviews linked below |

The qualified admission candidate is committed at the source revision above.
The separate committed-source rerun completed successfully with unchanged source.
Independent semantic review of the committed result and storage decision has
passed, with the factual attribution repairs recorded below. The earlier exploratory artifacts remain
non-acceptance observations and are not substituted for the committed run.

## Question and falsifier

What requested retained-byte cost must a history admission policy account for,
beyond the existing history-unit, encoded-document and owner-asset limits? How
do retained backing and instrumented allocation peaks vary with authored note
count, transaction count and shared PCM size?

The initial ApplicationLimits combined finite history-unit and per-document
encoded-length limits. The qualified candidate additionally admits conservative
retained history backing and a separate current/restoration capture. The
experiment does not claim that initial retention was unbounded. It measures
actual requested backing alongside those controls, including typed containers
and encoded captures. This experiment measures the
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
after independent semantic review. The earlier observations remain exploratory. The committed rerun uses the same
indicator after seeing those results; it qualifies repeatability on the admitted
implementation, not a confirmatory rejection of existing limits. No inverse,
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
the complete matrix is explicitly selected. For the committed rerun:

```bash
python3 -B plans/v2/evidence/phase-10c/collect_history_retention.py --committed
python3 -B plans/v2/evidence/phase-10c/history_retention_summary.py \
  plans/v2/evidence/phase-10c/history-retention-committed.txt \
  plans/v2/evidence/phase-10c/history-retention-committed-source.json \
  > plans/v2/evidence/phase-10c/history-retention-committed-summary.json
```

The collector requires all enumerated measured sources to match one unchanged
Git revision before and after collection. The inventory covers the three measured
crates, harness, fixture, root manifests/lock/config and Python method sources.
It does not hash the unused dev-dependency manifests that also participate in
Cargo resolution; no feature-unification effect on the measured code was found
in review. This inventory is not a claim to hash every resolved test dependency. It retains hashes and writes separate
committed artifacts, with no automatic acceptance. The normalizer validates
complete repeated observations, controls, receipt consistency and log digest.
Its committed-observation label alone is not proof of provenance; acceptance
review must check the source hashes against the named commit.

## Results

The committed matrix contains 27 cases, each repeated three times, plus both
asset drop orders repeated three times. All complete observation fields match
across repeats. Every lifecycle returns to zero requested bytes and allocations.
The raw [observations](history-retention-committed.txt),
[source receipt](history-retention-committed-source.json) and
[normalized summary](history-retention-committed-summary.json) name the exact
qualified admission revision. The collector reports exit 0 and unchanged source. The retained
[Git provenance check](history-retention-committed-provenance.json) compares all
330 recorded source hashes against that commit and checks the inventory.

Environment: Linux x86_64, Rust 1.99.1, Cargo test profile with workspace
`opt-level = 1`. The receipt records build environment overrides and hashes.

For 32 scalar edits without PCM, requested retained bytes are:

| Authored notes | Open owner | Additional after 32 edits | Additional per edit |
|---|---:|---:|---:|
| 1 | 12,932 B | 135,296 B | 4,228 B |
| 256 | 87,975 B | 2,536,672 B | 79,271 B |
| 2048 | 618,728 B | 19,520,768 B | 610,024 B |

The last ratio is approximately 98.59%, meeting the 80% indicator. Across the
three note counts, per-edit retention follows full-document backing in this
fixture. This is not an exact decomposition or a universal scaling law. The
fixed entry array is now allocated at open; comparisons with the earlier
exploratory open/append allocations are not unchanged-code measurements.

Changing PCM from 1 MiB to 8 MiB adds exactly 7,340,032 B throughout all live
matrix phases, at every note/history coordinate. Editing/restoration allocation
volume is identical for the two PCM sizes. Metadata and references still consume
per-snapshot backing; shared payloads do not make snapshots free.

In the 32-edit cases without PCM, first undo-all adds a separate reconciled
current snapshot. At 2048 notes, retention rises from 20,139,496 B after append
to 20,749,504 B, adding 610,008 B. The increases are 79,255 B at 256 notes and
4,212 B at one note. The code review and unit tests separately qualify a current/restoration grant
for the actual reconciled capture, independently of retained history and logical
preparation; this allocation run does not observe that grant.

Retained bytes stay unchanged after the 1st, 4th and 16th extra undo/redo cycles.
At 2048 notes and 32 edits without PCM, branch replacement reduces retention to
1,838,760 B while the old snapshot remains pinned, then 1,228,752 B after its
drop. The fixed history Vec retains capacity; no automatic eviction or general
reclamation policy follows from this measurement.

The pin-first asset trace retains 8,405,920 B after dropping the imported
snapshot, despite no current/history asset references. Owner drop releases the
rest. In the opposite order, the external snapshot retains 8,394,254 B after
owner drop and stays readable; pin drop releases it. Pin creation allocates
zero bytes. The first drop frees 5,518 B or 17,184 B respectively, below one
PCM payload. This isolates registry ownership from external snapshot custody.

Instrumented peaks remain phase-specific. The normalized summary retains every
phase and a separate application-phase maximum. At 2048 notes, 32 edits and no
PCM, the overall/application maximum is 22,638,071 B during branch replacement.
These are counting-allocator window measurements, not production process peaks.

The earlier [exploratory observations](history-retention-exploratory.txt),
[source receipt](history-retention-exploratory-source.json) and
[summary](history-retention-exploratory-summary.json) remain retained as
non-acceptance history. Their method and semantic reads are retained in the
[earlier final reread](../../reviews/phase-10c-retention-final-rereview.txt).
The admitted code and committed-collection controls have their own
[qualification record](../../phase-10c-retained-admission.md#review-record).

## Limitations

This is a single-threaded software allocation experiment over a bounded fixture
matrix. It does not establish RSS limits, typical project sizes, product memory
defaults, optimal storage, asset garbage collection or production readiness.
The tested owner retains admitted assets after visible and redo references
vanish. The implemented charge deliberately overcounts shared pins and PCM; it
must not be described as the unique bytes measured by this experiment.
No inverse, fragment or persistent-tree alternative is built or measured here.

## Conclusion

The full-snapshot-cost indicator is met and all bounded controls pass on the
committed admission candidate. This supports the stated descriptive conclusion
about actual requested backing for complete-document snapshots with shared PCM
in the tested matrix. The experiment never records the conservative charge and
uses permissive 1 GiB grants; it does not qualify a product budget or supported
history depth under that charge. Admission correctness rests on the separate
code review and exact-boundary unit tests, not these allocation observations.
ADR-0015 must explicitly accept the overcharge and refusal consequences when
selecting this measured representation. No alternative is shown worse, no
product default is chosen and the rest of 10C remains open. The independent
[initial semantic read](../../reviews/phase-10c-storage-initial-review.txt) found
an overstatement of the relationship between charge and observed backing. The
[focused reread](../../reviews/phase-10c-storage-focused-review.txt) confirmed its
repair and found no blocking issue for option 4. Its four minor attribution and
provenance precisions received author self-audit and the documentation gate.
The earlier exploratory run alone grants no consequence.

The [storage quality receipt](../../reviews/phase-10c-storage-quality-results.json)
retains the evidence/documentation gate and method-control results, along with
hashes of the committed-run artifacts.
