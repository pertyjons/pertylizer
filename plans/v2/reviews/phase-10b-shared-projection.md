# Phase 10B shared finite frame projection

Status: verified component refactor, 2026-10-28. PCM source production and
mapped audio insertion remain unimplemented; no phase acceptance is claimed.

The existing note table now lives in `recording::projection`, with explicit
tempo, interval endpoints and anchor inputs. Linear and loop note consumers
use that same table. Exhaustive forward-law certification, earlier-tick ties,
earliest-tick plateaus and the signed anchor round trip retain their existing
laws. `TickProjection` moves to the shared public module under the standing
experimental API approval. Note errors keep their existing contextual shapes.
The module certifies mathematics, not source/session/project provenance.

The [initial independent read](phase-10b-shared-projection-review.txt) found a
missing signed-address layout limit and two error-reporting regressions. The
repair restores `isize::MAX` rejection before allocation, adds its regression
test and translates shared errors into the original note vocabulary. The
[focused reread](phase-10b-shared-projection-rereview.txt) confirms all three
repairs and finds no remaining blocker. Its stale specification path is
corrected. Its optional extra error-conversion and acceptance-side tests are
not claimed as implemented witnesses.

The Codex/GPT author and fresh Claude-family readers are different families.
The author records both reader invocations and their zero exits in the receipt:
Read/Grep/Glob only, disabled slash commands and strict empty MCP configuration.
The readers authored no constraints, delegated nothing and changed no files.

All 19 commands in the core Rust gate passed without compiler warnings. The
[receipt](phase-10b-shared-projection-quality-results.json) is an author-annotated
copy of the runner's output, recording exact commands, terminal outcomes, log
hashes and matching gate-start/after-run Rust hashes.
It includes the deterministic EVD-0016 simulator, workspace tests, explicit
feature tests and release probe. All documentation edits receive the separately
recorded fast documentation gate. The
[receipt read](phase-10b-shared-projection-receipt-review.txt) confirmed the
scope and claims but found missing audit records. Recorded documentation
commands, after-run hashes and labelled author invocation metadata repair those
recording gaps without changing the qualified component or its conclusion.
This component change does not claim
the complete repository gate or physical input qualification.

The [PCM producer frame](../phase-10b-pcm-producer-frame.md) still owns the next
source, owning-renderer and Application provenance implementation. The full
[10B completion frame](../phase-10b-completion-frame.md), including all eight
exits, and every 10C–10E work item remain required.
