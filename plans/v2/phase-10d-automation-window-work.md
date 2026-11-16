# Phase 10D shared occurrence-window repair

Status: Reviewed component promoted; its 19-command main core gate passes. Phase exit remains open.

The [bounded automation read](reviews/phase-10d-automation-source-law-review.txt)
found an inconsistency for V1-invalid arrangement clocks. Pattern conversion
repairs a missing or invalid start to zero and an invalid length override to
absence. The later extracted-automation join instead omitted these occurrences.
The [complete-project counterexample](reviews/phase-10d-automation-windows-before.txt)
actually fails: a missing start retains the pattern placement but produces only
two total placements instead of the pattern plus three extracted occurrences.

## Frame and falsifiers

For every pattern occurrence retained after an explicit best-effort clock
repair, extracted relative and fixed automation must use the same repaired
start, length override and loop mode. A retained occurrence cannot simultaneously
receive a whole-record omission. The source itself is rejected by strict V1;
this repair establishes consistent best-effort editing data, not V1 execution
parity or acceptance of the source by V1. Existing execution qualifications stay.

Use one typed clock decoder for arrangement and extracted automation. Preserve
the distinction between decoded values and native defaults so each rejected
source value retains its explicit invalid-value loss in complete-project reports
and each generated value
has its named repair policy. Keep valid source clocks, source ordering, owner
resolution, overflow refusal, retained point data, valid-source ID allocation and
native format meaning unchanged. Retained repaired occurrences receive fresh
IDs in source order and count against the existing placement limits; malformed
sources can therefore reach an explicit limit refusal earlier than before. Do not weaken report coverage or invent a source transfer.

Compare the complete native document to the corresponding explicitly repaired
source for both versions, with duplicate host-relative lanes and a fixed Global
lane. Verify every extracted occurrence against the retained pattern window
and reject a whole-record omission. Cover missing/invalid start, invalid length,
valid zero/explicit absence, valid wider windows and overflow refusal. Update
existing standalone join controls to the consistent repair policy. This replaces
the earlier strict join-only invalid-clock omission policy for these repaired
clock values; it does not relax any native persisted validation.

A wrong clock, identity/default claim, unexplained loss, changed valid-source
result or uncontrolled accepted case blocks acceptance. Optional implementation
detail does not. The isolated repair requires affected tests, independent
semantic review and the risk-selected main gate before acceptance. The running
main compound/cable gate excludes this new repair entirely. The three pending
production dependency/native-format decisions and full Phase 10D remain open.


The [independent repair read](reviews/phase-10d-automation-windows-review.txt)
finds the production change correct and identifies a loose standalone assertion:
object-form missing start belongs to `/song/arrangement/3/start`, not its parent.
The full Model run passed 1969 tests across 106 suites (five ignored), including
that loose assertion; it could match an unrelated generated-default row. The
assertion now requires the exact source coordinate, repair policy and native
automation destination for each repaired clock. Production code is unchanged.
This test-only repair uses author self-audit and affected tests under the review
protocol; no new production conclusion or contract is introduced. Original
Model/Clippy/corpus checkpoints precede this final assertion strengthening.


The [final component receipt](reviews/phase-10d-automation-windows-tests.txt)
records 1969 Model passes across 106 suites, five ignored, both Clippy modes,
formatting and all six corpus controls. All28 native sampler/resource inventory
values remain equal to the preceding checkpoint. The
[current expanded counterexample](reviews/phase-10d-automation-windows-current-before.txt)
fails against the old production code while its valid-window control passes.
After exact restoration, both controls pass again. The six reviewed source
hashes outside the test-only assertion repair are unchanged. The candidate is
frozen in the isolated tree; it is not covered by the running main core gate.
Remaining source-law audits must be reconciled before the next promotion.


The [seven-path promotion](reviews/phase-10d-automation-windows-promotion.txt)
verifies the final delta and hashes, preserves backups and confirms that all Rust
production/manifest inputs match the tested isolated snapshot. The only
remaining Rust difference is the older isolated Core boundary inventory, which
was not copied. The separate
[value/resource family read](reviews/phase-10d-remaining-value-resource-review.txt)
finds no blocking defect and explicitly lists uninspected scope. Its frozen
catalogue precondition is satisfied by the passing actual-source oracle in the
preceding main core gate and a direct current source/build-hash comparison.
The Bool sampler classification question does not change this clock repair.
The existing report contract defines Exact as a declared authored-value/identity
mapping rather than JSON equality; Bool route and selected ID remain explicit
resource evidence. No report version, numeric flag meaning or native format is
changed. Full source-law and production delivery remain unproven.


The [current main core gate](reviews/phase-10d-automation-windows-core-result.txt)
now passes all 19 commands without warnings or errors. All seven promoted
source hashes still match after the terminal run. It includes this repair and
the earlier promoted work; it does not qualify the unimplemented production
App/native recovery routes or replace the final complete-repository gate.
The three specific dependency/native-format approval requests remain pending.
