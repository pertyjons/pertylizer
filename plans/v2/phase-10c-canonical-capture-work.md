# Phase 10C canonical capture and rollback

Status: Qualified Application capture/rollback delivery; no save/recovery or phase exit claimed.

## Frame

Provide the opaque Application-issued canonical capture needed by all later save,
autosave/recovery and rollback paths. It contains one immutable ProjectSnapshot
and stable HistoryStateId, including the private open-lifetime provenance and
visible asset pins. Capture checks an expected revision and an explicit requested
storage grant. It neither mints an operation nor changes state. The host bounds
concurrent captures and separately retained snapshot clones; per-capture admission
is not a whole-process or peak-memory grant. No native codec or file is added.

Same-lifetime rollback is an ordinary undoable restoration, not an open or a
saved-marker update. It admits its own OperationId/origin, uses the shared history
restoration validation and storage checks, preserves current allocation/Script
floors, and appends one transaction. It does not adopt the source history identity.
A rollback to the current history identity is a no-op after provenance and expected
revision validation. Identical reconciled content with a different history identity
is also a no-op; rollback never uses undo/redo's position-change exemption. A prepared rollback is fenced by ordinary revision and
preparation-epoch checks. Captures themselves remain useful after history trim.

Falsifiers: mutable or reconstructed capture content; capture changing canonical
revision/history/counters; a foreign capture authorizing restoration; rollback
reusing a revision or lowering a floor; partial restoration or bypassed runtime
publication; reclamation releasing a captured asset; or a failed/stale rollback
changing history/redo. Exact/one-under storage grants, branch replacement, trim,
foreign equal public headers, compile failure and asset pins must be exercised.

Saved-marker transitions, actual save publication, durable identity floors,
recovery lifecycle and product adapters remain required. This prerequisite must
not be used to claim those paths already share the capture API.

## Review repairs under verification

The initial independent read found that different history identities with equal
reconciled content could incorrectly append a transaction and truncate redo.
Rollback now uses an unforced retained-source preparation and ordinary encoded/
typed effect agreement. Nonempty undo/redo alone keeps the forced fresh revision.
A changed rollback also checks full-history admission during preparation, using
the ordinary append diagnostic. Tests exercise equal-content and Script-floor-only
no-ops, full history, and stale/storage/dropped/epoch failures with a real redo
suffix. The focused reread confirmed those code repairs. Its diagnostic-strength test
findings and prose wrapping are repaired by author self-audit and final verification.


## Delivery record

CanonicalCapture is implemented on ApplicationCore and ApplicationService with
expected-revision and conservative per-capture storage admission. Rollback shares
the actual restoration validation and budget code with undo/redo, preserving
entity and Script-name floors, while only a nonempty history movement forces a
revision for identical content. Capture grants do not claim aggregate host or
RSS bounds. No native file or saved-marker authority is introduced.

All 79 operation tests pass, including 11 capture/rollback tests and the actual
large-PCM capture/collection/rollback ownership control. They exercise exact and
one-under capture grants, foreign equal public headers, history trim, ordinary
undo/redo and redo replacement, compile failure with the old audible revision,
full-history admission, floor-only/identical-content no-ops and refusal/dropped
work with a real redo suffix. No-op controls require empty diagnostics, unchanged
revision and history, empty effects and no compile impact; refusal cannot pass as
a successful no-op.

The [initial independent read](reviews/phase-10c-capture-initial-review.txt)
found the identical-content append defect, late full-history refusal and missing
redo controls. The [focused reread](reviews/phase-10c-capture-focused-review.txt)
confirmed the code repairs and found missing no-op diagnostic assertions plus a
prose-width error. Those test/mechanical repairs received author self-audit and
final gates, including the added full-history/different-state no-op control.
Readers were fresh Claude Code sessions restricted to Read/Grep/Glob, with MCP
and slash commands disabled and no delegation; neither authored this change.

All 32 complete repository gate commands pass on unchanged final Rust source,
without compiler warnings or errors. The [quality receipt](reviews/phase-10c-capture-quality-results.json)
retains results, output hashes and reviewed source hashes checked across the
final run. Final status documentation also receives the fast documentation gate
and all 52 checker tests. No later consumer is claimed to use this capture until
its actual integration is implemented and tested.
