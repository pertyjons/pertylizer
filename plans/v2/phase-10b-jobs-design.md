# Phase 10B revision-pinned jobs: decision proposal

Status: historical working proposal used to accept
[ADR-0028](decisions/ADR-0028-long-running-job-contract.md). The current
[JOB specification](specs/spec-long-running-jobs.md) is authoritative, including
explicit custody disposition and close. This note preserves the supporting
caller audit and preliminary observations; it is not implementation qualification.

## Required acceptance evidence

Phase 10A now supplies the previously missing canonical capture:
`authoring::revision::ProjectSnapshot` owns an immutable `ProjectDocument`, a
referenced `CanonicalAssets` snapshot and its instance-qualified
`ProjectRevision`. Holding the snapshot keeps those exact bytes and assets alive.
A canonical job captures this value once at admission and never asks a mutable
Application owner for replacement input halfway through its work. Legacy jobs
use a separately identified immutable legacy capture as defined below; they
never fabricate a canonical ProjectRevision.

A preliminary observation exists for the installed Claude Code 2.1.311
configuration described below. Its normal-before-control order disqualifies it
as acceptance evidence; retention or another review cannot cure that order.
The replacement [control-first evidence](evidence/phase-10b/EVD-0028-external-mcp-client.md)
now supplies a reviewed observation from committed source. The
preliminary material describes only that named client, local stdio transport and
those explicit settings. Other clients, transport-loss modes, timeout settings
and longer calls remain unmeasured. The existing source alone cannot establish
whether an application client times out, retries, sends cancellation or retains
a late result. Do not infer that a retry means the first invocation stopped.
An rmcp client harness can qualify rmcp behavior but cannot stand in for an
unmeasured application client.

The experiment is transport evidence, not a new Pertylizer job surface. Record
its falsifier before running it: the claim that a named client keeps an invocation
alive is false if it sends cancellation, disconnects, times out or retries before
the delayed response; the claim that it cancels computation is false unless the
server observes cancellation and its worker actually stops. Report unavailable
client credentials or untested settings as missing evidence, never as success.

## Current caller audit

The Phase 4 inventory in ADR-0028 still describes the main callers. Current
source confirms the following, without claiming a native V2 consumer exists.

| Caller | Current source and behavior | Shared job requirement |
|---|---|---|
| GUI export | `audio/export.rs::start_export` spawns a worker; `ExportProgress` has frame count, total, completed, cancel-requested and one error string; `gui/export_dialog.rs::begin_export` supplies an owned `ProjectFile` plus a shared sample library | Capture canonical document and immutable assets together, label their revision, retain diagnostics and distinguish terminal success/failure/cancellation |
| GUI note analysis | `gui/analyze.rs::spawn_render` stores one thread; `poll_pending` compares only the target instrument before accepting a result | Label results by captured revision; cancellation cannot replace stale-result labelling |
| CLI render | `render/command.rs::run_render_command` loads a file, runs `render_window_to_wav` and emits `RenderReceipt` protocol v1 | A blocking adapter may await one shared job; retain input/output digests, loader/mix warnings and finalization failures |
| MCP render and section/spectrum analysis | `mcp_bridge/analysis_impl.rs` and `synth_mcp/src/server/tools/analysis.rs` call live/session-oriented render helpers synchronously | Start/poll/result/cancel semantics over one pinned capture; bounded short transport calls must not claim document mutations |
| MCP note and sample analyses | Existing bounded note/sample workers return individual tool payloads | Pin domain or asset inputs and retain typed diagnostic-carrying results; progress may be indeterminate or omitted for short work |
| MCP range/velocity sweeps | One render per step in `analyze_instrument_range_impl` and `analyze_velocity_response_impl` | Admit the aggregate step/work budget, not only each child render; cancellation points between and within renders |
| MCP bus/chain/masking analyses | `analyze_mix_bus_impl`, `analyze_master_chain_impl`, `analyze_return_busses_impl` and `analyze_masking_matrix_impl` render per track, effect prefix or bus | Every child reads the same capture; expose aggregate progress and one bounded aggregate result |
| Symbolic analysis/composition | Existing pure helpers under `analysis/` are called by bridge adapters | Consume canonical domain snapshots below wire DTOs; return domain results or proposed operations rather than mutating a newer revision |
| Conversion | Product V1-to-V2 conversion belongs to Phase 10D under ADR-0102 | Pin the captured source and conversion options; report replacements/omissions; completion returns a proposal/output rather than silently replacing the live project |
| Corpus/evidence controls | Direct fixture-sized render functions | Keep pure bounded controls as controls; they do not require becoming jobs |

Current `synth_mcp::server::run_blocking_typed` uses `tokio::task::block_in_place`
so the executor can service SSE keep-alives. That is not application job
cancellation or revision pinning. The locked rmcp 3.1.2 client implementation
contains request timeout and cancellation-notification machinery, but existing
bridge rendering does not receive a shared cancellation handle. A cancelled
transport request therefore must not be assumed to stop its render worker.

`ExportProgress` is insufficient as the eventual terminal model: its cancel bit
means requested, not completed cancellation; success warnings share its error
slot; it identifies no revision or retained result. It remains the sole existing
progress mechanism until ADR-0028 is accepted. The bounded output-safety repair
below changes no lifecycle abstraction or public wire contract.

## Proposed ADR-0028 decisions

1. **Application-owned identity and registry.** One application-lifetime registry
   owns checked monotone `JobOrdinal` values and bounded retained records. A
   `JobId` is a registry-lifetime identity plus ordinal, independent of document
   identity. Its input identity is the closed Canonical(ProjectRevision) or
   Legacy(LegacyCaptureId) alternative. No vector position or output path is
   identity. Exhaustion refuses; admitted IDs are never reused. A job is a
   separate runtime class, not a canonical mutation or history entry. Validate caller authority and capture preconditions before admission.
2. **Pin once.** Admission captures one `ProjectSnapshot` and all typed job
   options. A stale/foreign expected revision refuses canonical admission before
   starting work. Every status and terminal result names its exact captured
   input identity, with a revision only for canonical captures. Later edits neither
   alter the capture nor relabel output. A completed result may be shown as stale
   against the current revision, but is never silently discarded or applied.
3. **Closed lifecycle.** Queued and Running are nonterminal; Succeeded, Failed
   and Cancelled are terminal. Cancellation-requested is a separate observation,
   not a claim that work stopped. One serialized terminal publication wins.
   A worker failure, spawn failure or output-finalization error must reach a
   retrievable terminal diagnostic. Completed work does not mutate the document.
4. **Cooperative cancellation and publication.** Check cancellation between
   bounded work units and before output publication. A queued job can cancel
   before a worker starts. A running cancellation request is acknowledged as
   requested until observed. Before the irreversible output-publication boundary,
   cancellation discards only job-owned temporary outputs. After that boundary,
   cancellation is too late; report the actual published output and terminal
   outcome rather than relabelling success as cancelled. The exact serialized
   cancel-versus-publication reservation needs independent design consultation.
5. **One progress mechanism.** Progress is bounded lossy runtime telemetry under
   ADR-0027, not persisted truth. Use typed completed/total work and an explicit
   stage; permit indeterminate preparation. Known totals must never report
   completed above total. Aggregate jobs charge steps/tracks/buses and their
   total render work before starting. Do not infer terminal success from 100%.
   Migrate or adapt the existing GUI ExportProgress under the accepted mechanism
   rather than leaving two independent progress/cancellation implementations.
6. **Result family without reinterpreting v1.** Use a new in-memory typed job
   envelope carrying JobId, exact canonical-or-legacy input identity, terminal
   state, ordered diagnostics and typed payload. Only an actual legacy CLI file
   invocation may carry its unchanged
   `RenderReceipt` v1, including the actual input file digest and argv. Native,
   GUI and MCP renders instead return an in-memory typed render result naming
   the captured input identity, exact typed options, renderer identity, output
   digest/shape, effective mix and diagnostics. They invent neither an input
   file nor argv. Their initial output is a WAV plus the retrievable in-memory
   result; no new serialized companion receipt is offered. A future companion
   schema requires a separate versioned design and specific approval before
   implementation. Analysis and conversion have their own domain payloads. Do
   not change serialized RenderReceipt v1 meanings.
   If public serialization is introduced, specify a distinct versioned, closed
   schema; do not treat a Rust enum as approval to change the existing protocol.
7. **Retention and disconnection.** Transport loss neither silently cancels a
   job nor discards its result. The selected initial policy is UntilForgotten:
   no automatic expiry or eviction. Forgetting is refused for nonterminal jobs
   and for unresolved publication/cleanup outcomes. An exact terminal result
   acknowledgement permits forgetting; an authorized owner can list retained
   jobs even if a start response was lost. Admit queue, worker, capture/asset and
   result budgets before starting; full retention refuses new admission. This
   may require explicit owner cleanup after a disconnected client; it is a named
   bounded-retention policy, not an unlimited result promise. Shutdown stops admission, requests cooperative cancellation and
   joins/disposes workers off audio; no unbounded hard-cancellation guarantee is
   claimed for blocking OS I/O.
8. **Prepared streams remain real streams.** Each offline prepared render uses
   the existing engine stream-epoch authority under ADR-0032 clauses 11-14.
   Engine SampleTime starts at zero in that epoch; requested musical/plan range
   remains a separate typed offset. A job ID or document revision is not an epoch.
   Aggregate child renders use independently admitted prepared stream identities
   while retaining the same project capture. No job registry work runs on audio.
9. **Frontend policy remains separated.** GUI polls the shared handle; a CLI may
   block while polling/cancelling that same service; MCP needs short
   start/status/result/cancel calls. Internal adapter conformance can precede
   Phase 10E's public facade/remote-authorization decisions. New public wire
   schemas or shipping dependency edges still require their specific approvals.
   Existing V1 synchronous surfaces are migration consumers, not evidence that
   the canonical service can read live state.

## Consultation questions and falsifiers

The design is not accepted until an independent reader checks these safety
choices against the final concrete artifact:

- Cancel versus successful output replacement must have one observable ordering.
  A terminal Cancelled result with a newly published destination, or Succeeded
  without a completely finalized output, falsifies the contract.
- A WAV can finalize successfully and still fail to replace, sync, digest or
  publish its companion receipt. Record each actual surviving artifact and
  diagnostic. Claiming nothing was written after successful replacement is false.
- Job retention must include immutable assets and resource ownership, not only a
  document revision number. A later edit, asset-bank drop, project close or
  disconnected requester must not invalidate the job's capture or hide failure.
- A full registry/result budget or failed worker spawn must not leak an in-flight
  ID/record or silently run work whose result cannot be retained. Show healthy
  retry, no revision change and exact retained-record counts.
- Audio/analysis/conversion aggregate work must have a whole-job bound. Passing
  every per-render limit while allowing unlimited sweep steps falsifies it.
- A cancelled transport request is not proof of stopped rendering. External
  client evidence must identify the exact observed client and behavior.

Required executable witnesses include a real render pinned while a later edit
changes audible content; a second queued job supersession-independent capture;
queued/running cancellation and cancellation/completion races; output write,
finalization and publication failures preserving earlier output; worker-spawn,
queue and result-budget failures with retry; disconnected-client retrieval;
aggregate progress/work bounds; source-asset lifetime; no document/history
mutation on completion; and consistent results through internal frontend adapters.
A forged or stale job ID must not authorize cancellation or retrieval across its
registry/lifetime. Keep domain analysis independent of MCP/GUI/engine-state DTOs.

## Proposed implementation ownership

Keep the provisional service under `synth_project_v2::authoring` while final
crate boundaries remain undecided. Suggested files are `jobs.rs` (identity,
registry, captured requests and terminal result), `job_progress.rs` (the accepted
shared cold telemetry/cancel handle) and `job_worker.rs` (bounded worker execution
and shutdown). They must not acquire normal Sound Core or frontend dependencies.
Real render/export/analysis/conversion workers belong in host adapters, which
receive the captured domain inputs and return typed results. Native Sound Core
rendering witnesses can use existing development dependency seams, without
claiming a new shipping edge. A new production dependency in `pertylizer` or
`synth_mcp`, a new crate/manifest or an existing wire/persisted semantic change
requires specific maintainer approval before application.

## Bounded existing export safety repair

At the pre-repair baseline `1c4c8557`, GUI `render_to_wav` directly created and
truncated its destination, while `start_export` deleted that destination on
cancellation and discarded the removal result. Cancellation also left the
progress error empty, so the GUI could announce successful export. This differed
from the separate `write_interleaved_wav` helper, which already used atomic
replacement.

The bounded repair now streams the existing GUI worker into the existing atomic
temporary-file writer, propagates explicit WAV finalization/publication failures,
explicitly removes only its own temporary output on cancellation, and retains
the cancellation diagnostic before publishing completed. If removal fails, it
reports both the primary error and removal failure with the temporary path;
that outcome is failure, not clean cancellation. No new progress/job
abstraction, dependency, manifest or wire shape is introduced. A pre-existing
output changed or removed by cancellation/finalization failure, an unreported
temporary output, a false success message, or hidden finalize failure falsifies
this bounded repair.

Targeted verification passed `cargo check -p pertylizer --lib` and
`cargo test -p pertylizer --lib audio::export::tests::` (nine tests: five new
controls and four existing export tests). The controls use the real pre-cancelled
render path; cancellation during and after streaming with existing and absent
destinations; a real Hound `UnfinishedSample` error produced only at finalize;
an atomic replacement error after successful WAV finalize; and successful
replacement with a readable WAV. Required persistence-boundary review and the
complete root gate remain pending. An early package-Clippy attempt encountered
the root's in-progress `compilation` module declaration before its file existed;
that failed attempt is not passing evidence.

After the explicit-cleanup repair, both
`cargo test -p pertylizer --lib audio::export::tests::` (nine tests) and
`cargo test -p pertylizer --lib io::atomic::tests::` (nine tests) passed.
The latter includes injected removal failure with a real retained temporary
file after cancellation, actual WAV-finalization failure and actual replacement
failure. Each preserves the previous destination and reports both errors and
the temporary path. These targeted results do not replace the pending root gate.

## Concrete cancel/publication ordering proposed for consultation

The job owner serializes cancellation and output-publication reservation through
one cold record lock. No callback acquires it. A worker may prepare/finalize job-owned temporary output before reserving
publication. At admission it acquires the complete output reservation set as
specified below. Before replacing user-visible output, it locks the record,
verifies Running and the same worker generation, and checks cancel-requested.
If cancellation won, it enters nonterminal Discarding, performs explicit cleanup
outside the lock, and publishes Cancelled only after successful cleanup, or
Failed with the surviving temporary artifact/failed-or-unknown-cleanup diagnostic.
Otherwise it records Publishing/reserved. It then
unlocks before file I/O. A cancellation serialized after that reservation returns
TooLate with the current nonterminal/terminal observation; it cannot promise
stopped work or relabel a later publication as Cancelled. The reservation itself
is not terminal success and does not imply that any output was written.

Publication/finalization errors carry explicit stage and surviving artifacts.
The sink must report whether replacement occurred; registry code must never
infer that from path existence or a generic I/O string. A WAV replacement may
succeed before directory sync or companion-receipt publication fails. In that
case terminal Failed retains the actual WAV artifact/digest and the durability
or receipt diagnostic. Individual files use atomic replacement; no cross-file
atomicity is claimed. A previous companion receipt is never relabelled as the
new result or silently erased. Only actual legacy CLI file renders publish the existing serialized
RenderReceipt v1 companion with its unchanged meaning. Other render adapters
retain their typed in-memory result and offer no serialized companion in this
initial scope; they never fabricate the CLI receipt's input file or argv.

The decisive race witness pauses the actual worker immediately before its
reservation: cancellation first must preserve previous output and yield
Cancelled. A second witness pauses after reservation: cancellation must return
TooLate, then successful replacement yields Succeeded or a later real failure
yields Failed with the exact surviving artifact. No interleaving may produce
Cancelled with newly published output or Succeeded with an unfinished file.
Worker completion and failure publish exactly one terminal record under that
same cold owner; terminal writes never replace an already terminal state.

## External Claude MCP workflow observation — 2026-10-27

Status: unqualified preliminary observations, excluded from acceptance evidence
because normal preceded the real control. ADR-0028 was Deferred during this
preliminary experiment; it created or accepted no shared job/render/progress API. The preliminary method and falsifiers
were written before collection in `/tmp/pertylizer-10b-mcp-client-probe/method.md`,
but that does not repair its collection order. The repository
[method v2](evidence/phase-10b/mcp-client-probe/method.md), `server.py` and
`runner.py` supersede that harness. The separate
[EVD-0028](evidence/phase-10b/EVD-0028-external-mcp-client.md) owns the completed
control-first collection and independent evidence review; the preliminary table
below cannot substitute for it.

The installed client reported Claude Code `2.1.311` with selected model
`claude-opus-5-5` and MCP protocol `2025-11-25`. Each invocation used its own
working directory under `/tmp/pertylizer-10b-mcp-client-probe/`, a sole strict
stdio MCP server (`python3 server.py --events <case>/server-events.jsonl`) and
exactly one available tool, `mcp__wait_probe__wait_125_seconds`. The manifests
retain the complete argv/configuration. Explicit flags were `--tools ""`,
`--allowedTools mcp__wait_probe__wait_125_seconds`, `--strict-mcp-config`,
`--mcp-config <case>/mcp.json`, `--disable-slash-commands`,
`--no-session-persistence`, `--output-format stream-json`, `--verbose`,
`--permission-mode dontAsk` and `--setting-sources ""`. No model override was
supplied. The recorded timeout-related environment variables were absent.
No synth endpoint, repository tool, project or application state was accessed.

| Case | Preliminary server/client observation | Preliminary interpretation; excluded from acceptance |
|---|---|---|
| Normal call | One tools/call began at 19:07:44.079601 UTC and completed at 19:09:49.079780 UTC; monotonic wait was 125.000176077 seconds. The response was sent and appeared as the client's tool_result. The client emitted a successful final result and exited 0; whole process elapsed was 129.860724381 seconds. No retry, timeout or MCP cancellation notification occurred in this invocation | This named client/configuration kept one 125-second stdio invocation pending without progress notifications and consumed its actual completed result |
| Controlled termination | A separate call actually began at 19:09:54.531942 UTC. At 19:09:57.598042 UTC the harness sent SIGTERM only to the client process. Its local server recorded SIGINT 0.003081622 seconds later. The client recorded tool error `Connection closed` and exited 143. No call completion or `notifications/cancelled` reached the server. The server PID was absent in all 50 subsequent 0.1-second checks; an independent process observer recorded sleeping state followed by absence, with no zombie state. The harness needed no explicit server cleanup | This controlled local-client termination also ended its local stdio child. It did not establish cooperative MCP cancellation, a remote worker stop, a terminal application-job result or retained result retrieval |

The server deliberately sent no progress notifications. Its declared EOF policy
was to continue an already running wait; its explicit MCP-cancel policy was
cooperative stop. Neither policy was exercised by the termination case because
the child received a process signal before any EOF/cancellation event was logged.
The normal client also signalled its child during shutdown after the response
had already been delivered. Client child-process shutdown is distinct from the
application job registry's cancellation/retention contract.

Do not generalize these two runs to Codex, remote HTTP/SSE transports, user UI
cancel actions, other Claude versions/settings, a universal timeout, or arbitrary
multi-minute render lengths. The experiment's 300-second outer deadline was
never reached and was not a client timeout setting. No model-generated prose is
used as proof of server completion: the server trace and delivered tool-result
payload agree. The normal case validates continuity for exactly one call; the
termination case validates its observed process/transport sequence only.

All artifacts are under `/tmp/pertylizer-10b-mcp-client-probe/`. `results.json`
contains the complete manifests, selected-model/tool metadata, normalized
observations and limits. `SHA256SUMS.txt` names every harness/log/result artifact;
preserve these artifacts as preliminary material. They cannot become durable
phase-exit evidence. A new control-first pair collected from the reviewed,
committed v2 source must supply a separate exact-source evidence record.

| Artifact relative to that directory | SHA-256 |
|---|---|
| `method.md` | `3de0a9260a00e32b963923b8689c8a22226eeed14041887ae3045a2f16fb1ef0` |
| `server.py` | `120b4c8b32d0867315ad53f3d121bf8cda4e7c53f72f32bd2ff05ee1e4c858fb` |
| `run.py` | `2af5cd945f4c321ae79819ab8581cd6240cb352e10b063a245c00fe9da16c8dc` |
| `results.json` | `f691233e38e481c711d6f650c00906c07cf5e8a71a7652dcb22df64e712023a2` |
| `normal/manifest.json` | `1ce9edfec38f22d69cf30597664d787e37c3c9deee9b81b1a9cd9f33424ccdad` |
| `normal/server-events.jsonl` | `f93eaf29d2417b5397b51e337280026b0dbce929da4612b5f4fcb279e4a71f3f` |
| `normal/client.stdout.jsonl` | `307fd7c4e29ffb047c0b8f317d1f08eb3d4e19e772257300b498b143b82ae72d` |
| `disconnect/manifest.json` | `ca913040fdc1f0a568cc06ad62b0b29f5f2a0d58860c8e43fe1973348714a1ea` |
| `disconnect/server-events.jsonl` | `e64e9a7aceadbb8d374f3edcbf1e75f8ba9fac158ce0ea8252f2d1c35a261645` |
| `disconnect/client.stdout.jsonl` | `6890c2a0d9e44c2fda368a5e20f03db550814e742afbf730d887e033a3ca6e56` |
| `disconnect-process-observation.jsonl` | `fbb4aab020a5c11e67ee1f1317939714408365b6bcbeaccef034991ebae5b79b` |
| `SHA256SUMS.txt` | `9915fda3e083ec5ef6f22c41fdcd5676b53f27b57bbcec2eaf4c30cf35b6c92c` |

## Consultation repairs: concrete capture, output and retention choices

These choices resolve J1-J5 from the first independent consultation; they are
proposed until the focused reread accepts them.

### J1: closed input identity, including existing V1 callers

The application host owns a closed input enum: canonical ProjectSnapshot, or an
owned legacy ProjectFile plus an immutable referenced-sample capture. A generic
cold registry can retain that host-defined enum without giving Project Core a
normal V1 dependency. Its runtime input identity is Canonical(ProjectRevision)
or Legacy(LegacyCaptureId). A checked application-registry lifetime and ordinal
mint legacy capture IDs; neither V1 dirty counters nor fixture revisions are
reinterpreted as canonical authority. A legacy capture identifies the exact
material collected, not an unproved coherent V2 revision.

The legacy adapter must copy/lease each referenced sample's immutable metadata,
shape and PCM while holding its existing library read custody, validate the full
closure and charge its retained/preparation bytes before releasing that custody.
It must never pass SharedSampleLibrary into a job as mutable future input. A
missing sample or changed capture precondition refuses before admission. Tests
must mutate/drop the original live library after admission and prove the worker
still reads the original capture. V1 conversion uses this legacy input kind and
returns a proposed/output document; it never invents a source ProjectRevision.
This lets the same registry/progress mechanism serve V1 and canonical callers
without falsifying their different input identities or changing RenderReceipt v1.

### J2: output reservations survive until explicit result release

Admission reserves the entire declared output set before starting a worker:
destination WAV, its legacy CLI companion receipt when applicable, and every
declared aggregate output. Native/GUI/MCP render jobs initially have no serialized
companion and retain their typed result in the registry. The
initial safe host key is the canonical parent-directory identity. Reserving a
whole directory conservatively covers filename case aliases and symlinked
parent spellings without claiming a portable basename-equality oracle. Distinct
canonical directories may publish concurrently. Conflicting reservation sets
refuse admission; no worker writes while waiting for a missing reservation.
This is an explicit conservative publication budget, not a claim of parallel
same-directory writers. A finer per-entry key needs its own platform proof.

A record holds these leases through all worker I/O and terminal retention until
its exact result is acknowledged and forgotten. Thus another application job
cannot overwrite its WAV/receipt while the caller still owns a retrievable
result. Abrupt external modifications are outside this registry's writer
serialization; artifact receipts identify bytes at publication and must never
promise that arbitrary external writers cannot change a path. Aggregate lease
admission is atomic and checked before any worker starts.

### J3-J4: cleanup and unknown publication are explicit outcomes

Known cancellation enters Discarding, not terminal Cancelled. Explicit cleanup
reports each remaining temporary output. Cancelled means no destination was
published and cleanup completed. Failed may carry CleanupFailed or
CleanupOutcomeUnknown with the retained temporary path/custody. Destructors are
not evidence of successful cleanup. A late cancellation during Publishing is
TooLate; it cannot select Cancelled even if output later fails.

Hash finalized temporary output before reserving publication. Publish WAV before
its legacy CLI companion receipt when applicable. Each successful replacement
and durability/receipt step
is recorded in the owner's publication journal. A supervised worker panic is
caught/joined off audio; it publishes Failed with PublicationOutcomeUnknown for
any reserved stage whose result was not observed. It lists known artifacts and
possibly published destinations separately and retains the output leases.
No file existence, old receipt or generic I/O message is used to infer success.
The owner must explicitly resolve/acknowledge that uncertainty before forgetting
or reusing its destination reservation. Whole-process abort/crash loses the
in-memory registry; durable job recovery is not promised by this runtime service.
Individual file atomicity still applies, and no cross-file atomicity is claimed.

### J5: one selected retention policy

UntilForgotten is the initial closed policy. Only a terminal exact-result
acknowledgement may authorize forgetting; nonterminal, unknown-publication and
failed-or-unknown-cleanup records refuse it until explicit cleanup resolution
is recorded and acknowledged. Knowing that removal failed does not release
temporary-file custody or authorize orphaning that file. Repeated acknowledgement/forget for the same
job/result is idempotently identified as already acknowledged/expired, never
applied to a new row generation. Ordinals do not reuse expired identities.
A full registry refuses new jobs with a diagnostic. Disconnecting neither frees
records nor weakens output leases. The owning host can enumerate its retained
records and explicitly resolve/forget them, including after a lost start reply.
This declared finite-capacity tradeoff is visible to all adapters. No automatic
expiry, detached untracked worker or implicit eviction is permitted.
