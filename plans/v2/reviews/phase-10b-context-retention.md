# Phase 10B shared recording context retention

Status: verified shared retention component, 2026-10-28. This is shared retention
admission and owned-draft preparation, not an audio context, native source proof,
complete compiler/runtime quota or phase exit.

The sealed RecordingContext now requires explicit arm, prospective first-draft
and actual draft retention quotes. The serial owner checks arm plus first draft
before backend arm preparation, arm plus the actual initial draft before fixing
that input, and arm plus old/new draft before installing a successor. Arithmetic
is checked and every failure preserves existing row custody. The immutable
pinned_bytes entitlement now explicitly covers owned metadata backing as well
as independent canonical snapshot pins. Inline context/draft headers already
live in the charged fixed row; snapshots never receive sharing credit.

The note context explicitly quotes its snapshots with no extra metadata, keeping
its existing per-context retention law. Exhaustive field patterns require a
retention decision when a note context/draft field is added. There are no default
zero-metadata hooks
that a future audio context could inherit. The actual audio context still must
quote all retained String/tag/Author capacities and establish the separately
charged installed-program snapshot through its real trusted backend.

Initial preparation moves the supplied draft into the row instead of cloning
it. All validation, edit construction and expected-revision selection then use
that same fixed row value. Equal replays preserve that owner. Draft needs
PartialEq, with no Clone bound. Successor installation already moves its supplied
value; it now checks complete old/new retention before dropping old custody.
Minimum-refusal preparation and the final source reservation/publication order
are unchanged. This component does not make caller-owned input allocation or
arbitrary backend memory into a recording credit.

Registry construction additionally charges the private Arc<()> owner header and
refuses an unexpected granted slot capacity before filling. The allocation
witness compares the fixed charge against measured successful constructor heap
payload, after subtracting pre-existing inline owner/backend headers.

Eight synthetic adversaries exercise exact arm/first-draft admission and a
one-byte-short pre-backend refusal, allocation-free quotations, overflow,
oversized actual initial metadata,
non-Clone move identity through preparation/replay and an observation-failure
retry before any preparation/result, exact arm/old/new successor
admission and one-byte-short preservation of the old result/acknowledgement, overflow of the
old-draft addition after an exactly representable arm/new sum, and
the fixed registry allocation charge. They use real canonical note operations
inside a private metadata context and a synthetic source backend. They do not
qualify PCM, physical capture or arbitrary backend implementations. The
[construction falsifiers](../phase-10b-audio-custody-frame.md#shared-context-retention-construction-and-falsifiers)
remain binding.

No manifest, shipping dependency, persisted/wire meaning or unsafe code changes.
The actual audio context, mapped transaction, pre-edit projection/material and
candidate/receipt grants, mixed registry, native host and all remaining 10B and
10C–10E work remain required under the
[completion frame](../phase-10b-completion-frame.md).

The [independent Claude read](phase-10b-context-retention-claude-review.txt) found
no blocking defect in production code or the resource/custody contract. It
identified two test gaps: old-draft addition overflow and a fixed-input retry
after an observation failure before any preparation/result. The author added
both adversaries and checked the actual ObservationUnavailable diagnostic and
retained fixed metadata/result/acknowledgement state. The only Rust source file
changed after the read was the cfg(test) file; documentation was also updated.
Production code and admission behavior remained unchanged.

All 32 complete repository gate commands pass without warnings/errors and cover
five unchanged production source hashes. The complete run overlapped other
author Cargo invocations, including targeted tests/Clippy and the seven-check
test-only repair run, in the same worktree and normal Cargo target directory. The full
run's six start hashes are only its start snapshot, not a claim that every
command saw that one test-file state. Per-command unit-test source hashes were
not recorded for that run. Its workspace test run executed the earlier six
adversaries among 79 library tests.

The seven affected formatting, workspace/mixed Clippy, workspace test,
configuration and MSRV commands ran on the final six source hashes and all pass.
Their workspace run contains 81 library tests, including the final eight
retention adversaries. This separate final-file coverage qualifies the test
repairs while the complete run qualifies the five unchanged production paths.
Cargo serialized conflicting target use; cache reuse between author invocations
is expected,
and no performance conclusion is drawn from durations. The
[author-annotated receipt](phase-10b-context-retention-quality-results.json)
records both runs, the explicit coverage basis and local reader/model metadata.
Final documentation has its own fast gate. The independent reader was restricted to
Read/Grep/Glob, with slash commands disabled and strict empty MCP configuration;
it wrote nothing, executed no tests/shell commands and delegated nothing.
Per-message local metadata identifies claude-opus-5-5; the author is OpenAI Codex
GPT-6, so no review waiver is used.

The [artifact read](phase-10b-context-retention-artifact-review.txt) confirmed
coverage and both test-gap repairs but found that the overlap and source-state
basis were not explicit. It also corrected "only file changed" to "only Rust
source file changed". The author disclosed both runs' overlap, limited the
complete-run hash claim to the five unchanged production paths, and identified
the seven final-file checks as the final unit-test evidence. No per-command
whole-tree hash or timing-performance claim is made.

The [focused artifact read](phase-10b-context-retention-artifact-rereview.txt)
confirmed the coverage basis and requested a fast gate after the last document
edit plus disclosure of the targeted author Cargo invocations. The author added
that disclosure and bound the final fast-gate record to the documentation hashes
captured before and checked after its commands. The receipt cannot label an
older document gate as final for a different document hash set. These are
record/documentation repairs; production code and tested behavior are unchanged.
Both artifact readers inspected recorded evidence without executing tests or
recomputing SHA-256; the local generator checks hashes and terminal outcomes.
