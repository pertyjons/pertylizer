# Phase 10B completion frame

Status: complete. Accepted [REV-P10B](reviews/phase-10b-exit-review.md)
verifies all 14 master-plan work items, eight gates and the CAP-0251/CAP-0084
replacement inventory. The original stop before 10C was superseded by the
maintainer's 2026-11-05 activation recorded in [the 10C work record](phase-10c-work.md).
10D and 10E remain not started.

## Objective and authorities

Complete every work item and all eight exits in the
[Phase 10B master plan](master-plan.md#phase-10b-application-operations-and-transactions).
The accepted 10B-1 transaction core is the starting point, not the finish line.
Current APP, TAKE, PCM, PID and STATE specifications remain binding. The later
10C history representation, 10D product file codec and 10E external protocol
migration are not silently claimed by this phase.

## Work and falsifiers

| Stream | Required result | Observable failure that blocks it |
|---|---|---|
| Operations | Domain-intent edits for graph connections, parameters, timeline, automation, routing, assets and independent forks; shared atomic validation and truthful results | Dropped input, stale overwrite, reused committed identity, mismatching preview/admission, dangling reference or partial atomic publication |
| Compilation | One coordinator distinguishes editing, queued, compiling, prepared, installing, rejected and actually audible revisions within a named runtime session | Enqueue called audible; stale compile installed; compile/admission failure silences the same instance's previous valid plan; old session changes new session state |
| Read/adapters | Immutable canonical reads plus separately named runtime telemetry; direct/MCP/CLI/import/test paths reach the same operation service | Different document or diagnostic for the same admitted intent; a read hides which authored and audible revisions it names |
| Coexistence | Narrow V1 projection below the application API | Engine command escapes the application operation vocabulary or projection loses supported authored intent without diagnostics |
| Recording | Real arm snapshot/target/epoch, custody and mapping; atomic note/audio commit with replace/overdub, retained quality diagnostics and bounded recording-specific retry identity | Retargeted or unmapped take committed; duplicate commit after lost acknowledgement; refused attempt consumes project IDs or clears required quality/custody evidence |
| Jobs | Accepted ADR-0028 first; revision/asset-pinned render/export/analysis/conversion with progress, cancellation and retrievable truthful terminal results | An edit changes a running job's input, cancellation destroys previous output, result is relabeled as a newer revision, or a disconnected caller's result is silently lost |
| Symbolic domain | Analysis/composition consume canonical domain inputs and produce domain results/proposed operations | MCP DTO, GUI state or audio-engine state imported into the domain implementation |
| Acceptance | Full gate and independent review inspect the final scope and evidence | A work item or exit is missing, weakly evidenced or falsely checked |

A false claim, contradiction or contract hole blocks acceptance; optional
implementation detail does not. A narrow component verification does not close
an unrelated stream or phase checkbox.

## Replacement inventory closure

CAP-0084 uses `ReplaceInstrumentPatch` for an existing instrument and the
existing `CreateInstrument` factory for a new one. Replacement preserves the
instrument, patch, graph, channel and performance identities; fresh child
nodes/edges are minted. Dangling musical, automation or editor references refuse
the entire edit unless explicit companion operations repair them. No example
name registry, GUI workflow or MCP wire adapter is introduced here.

CAP-0251 uses `ResetSong` as the first operation of one `AtomicEdit`, followed
by pattern, track and placement factories. It resets name, authored transport,
arrangement, automation, return buses and master effects; instrument definitions,
channels, sampling, tuning and reusable Note/Mod Grids remain project-owned.
Reset semantics explicitly remove editor references owned by removed song
content. Preserved content with unresolved references refuses final validation.
Project credit fields, including the legacy `metadata.song_author`, remain
unchanged; this operation does not replace all project metadata. This is
replacement of a song within its project, not ADR-0035 opening of a new project
lifetime or a 10D file codec.

Falsifiers: an invalid final placement changes the old song, refusal consumes
allocation state or history, committed replacement reuses removed child IDs,
old bus effects survive the new canonical song, or runtime telemetry calls the
new revision audible before actual owning-session installation and collection.
The existing same-instance compilation contract remains: editing may advance
while the previous valid revision is audible; compile failures remain explicit.
Replacement does not invent a synchronous authored/audio commit. The final
witness must render the owning-session replacement and collect the old runtime
before confirming its activation token. The song case checks installed-session
successor PCM; patch graph PCM is independently replayed and compared under the
explicit amplifier pan law.

## Safety and authorization boundaries

No new manifest/shipping dependency edge, existing persisted meaning, supported
wire contract or unsafe code is changed under the standing Rust API approval.
Concrete dependency/protocol proposals must be made reviewable before requesting
specific approval. Useful implementation continues on existing experimental and
development seams while those choices are prepared.

[ADR-0028](decisions/ADR-0028-long-running-job-contract.md) is accepted with
[EVD-0028](evidence/phase-10b/EVD-0028-external-mcp-client.md) and the current JOB
contract. [ADR-0103](decisions/ADR-0103-recording-commit-custody-and-retries.md)
selects the recording custody/retry contract. Their independent consultations
and focused repairs permit dependent implementation; they do not qualify it.
The readers authored no constraints and delegated no review.

The coordinator's pure control-side revision tracking follows APP-INV-005. A
compiler result is preparation, not audible acknowledgement. Only an actual
host acknowledgement may advance its audible revision. Host integration must
exercise the existing real plan transfer/retirement machinery and rendered audio;
pure tracker tests alone cannot prove the audible exit.

## Verification

Run the complete repository gate for final features/integration, with explicit
new operation, compilation, recording and job witnesses. Retain exact source
hashes, terminal command results and review findings/dispositions. Boundary
repairs receive focused independent rereads and affected checks. Only a final
requirement-by-requirement exit audit can accept the whole phase.
