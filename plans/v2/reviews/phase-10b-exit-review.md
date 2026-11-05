# REV-P10B: Phase 10B Exit Review

| Field | Value |
|---|---|
| ID | REV-P10B |
| Status | Accepted |
| Phase | 10B |
| Created | 2026-11-05 |
| Last reviewed | 2026-11-05 |
| Reviewed source revision | Uncommitted source under the final receipt hashes; independent exit audit accepted all 14 work items and eight exits |
| Roadmap outcome | [Application operations and transactions](../master-plan.md#phase-10b-application-operations-and-transactions) |

## Review scope

All work and all eight exits of the [10B master plan](../master-plan.md#phase-10b-application-operations-and-transactions),
under the [completion frame](../phase-10b-completion-frame.md), APP, TAKE, PCM
and JOB contracts. The [independent exit audit](phase-10b-exit-independent-review.txt) verified
all 14 work items and eight exits against current source and executed tests.

This remains an experimental, nonshipping Project/Application Core. Internal
adapters use real MCP argument types and real legacy project input. This is
conformance before the external facade migration in 10E, as JOB-INV-021 requires.
The Native backend, project-to-Core assembly and all concrete native job
workers live in `synth_project_v2/tests/support`, behind the dev-only
`mixed-source-rehearsal` feature. The `pertylizer::application_v2` placement
proposal was neither approved nor applied. No product runtime or job API is
claimed.

The scope does not include 10C undo/redo, save/recovery, 10D product packaging
or project-file conversion, 10E public protocols, GUI migration, hardware
qualification or production V2 cutover. No existing persisted or wire meaning,
manifest, shipping dependency or unsafe code is changed.

## Required decisions

| Decision | Actual status | Application |
|---|---|---|
| ADR-0035 | Accepted | Atomic domain operations and explicit result/revision boundaries |
| ADR-0024 | Accepted | Recording results and canonical commits are separate owned paths |
| ADR-0028 | Accepted | Shared immutable job capture, supervision, cancellation and retained results |
| ADR-0103 | Accepted | Recording custody, commit retries, acknowledgement and disposal |
| ADR-0026 | Accepted | Native sampler ownership, the qualified direct-NoteSampler/Reverse amendment ([witnesses](../../../crates/synth_engine_v2/src/tests/sampler/note_sampler.rs)), and explicit refusal of cross-rate playback |
| ADR-0102 | Accepted | Best-effort legacy conversion does not redefine native authored semantics |

ADR-0019 remains proposed for the 10C remote-history policy. Within an `ApplicationCore`-owned lifetime, current internal adapter commits
all enter the same provisional committed-change history. The model layer still
exposes privileged `DocumentRevisionOwner::prepare/commit` primitives, used by
10A model consumers and negative fixtures outside the facade. Hosts must never
give that privileged owner to frontends. `ApplicationCore` consumes the owner
and provides no accessor that returns it. This review does not choose
10C undo filtering, origin presentation or a new 10E remote protocol.

## Work coverage

| Required work | Implementation and executable evidence |
|---|---|
| One canonical mutation owner, domain-intent vocabulary, truthful results and atomic publication | [Application service](../../../crates/synth_project_v2/src/authoring/application.rs), [operations](../../../crates/synth_project_v2/src/authoring/operations.rs) and [editing intents](../../../crates/synth_project_v2/src/authoring/operations/edits.rs); [operations tests](../../../crates/synth_project_v2/tests/operations.rs), including compound edits, stale/foreign bases, rollback, identity exhaustion and net-zero edits |
| Graph, parameter, placement, automation, routing, asset and fork intents | Typed operation/factory/edit modules; [sample operations](../../../crates/synth_project_v2/tests/operation_samples.rs), [recorded-audio operations](../../../crates/synth_project_v2/tests/operation_recorded_audio.rs) and [editing cases](../../../crates/synth_project_v2/tests/support/operation_edit_cases.rs) |
| Compile coalescing and independent authoring/audible revisions | [Coordinator tests](../../../crates/synth_project_v2/tests/compilation_coordinator.rs), plus actual owning-session PCM tests in [Native runtime](../../../crates/synth_project_v2/tests/support/owned_patch_runtime_tests.rs) |
| Immutable reads and adapter equivalence | `ApplicationRead` carries snapshot and separately identified runtime observation; [real DTO/import adapters](../../../crates/pertylizer/tests/support/application_operation_adapters.rs) compare normalized operations, documents, diagnostics, IDs and stale results |
| Narrow V1 coexistence below the application API | [V1 adapter](../../../crates/pertylizer/tests/support/application_v2_coexistence.rs) applies committed canonical gain/pan to actual V1 audio and saved state; unsupported intent and setter clamping refuse without replacing incumbent audio |
| Ordinary note/audio recording transactions | [Recording tests](../../../crates/synth_project_v2/tests/recording.rs), [exact note recorder](../../../crates/synth_project_v2/tests/recording_exact.rs), and [actual Native PCM capture](../../../crates/synth_project_v2/tests/support/owned_patch_runtime_capture_tests.rs); source mapping, replace/overdub, stale targets, replay, quality acknowledgement and disposal use the same application owner |
| Revision-pinned concrete jobs | [Shared registry](../../../crates/synth_project_v2/src/authoring/jobs.rs), [supervised worker](../../../crates/synth_project_v2/src/authoring/jobs/worker.rs), [real Native consumers](../../../crates/synth_project_v2/tests/support/owned_patch_jobs.rs), [WAV publication](../../../crates/synth_project_v2/tests/support/owned_patch_wav.rs) and [asset conversion](../../../crates/synth_project_v2/tests/support/owned_patch_wave_conversion.rs) |
| Symbolic analysis/composition below frontends | [Domain implementation](../../../crates/synth_project_v2/src/authoring/symbolic.rs) and [symbolic tests](../../../crates/synth_project_v2/tests/symbolic.rs); authored-note analysis and revision-bound transpose proposals use canonical values and operations |

The operation surface is atomic. It does not offer an unreported partial bulk
mode. An authoring commit can have complete effect while its separately reported
compilation fails. Unsupported DSP input remains stored and inspectable; a
failed compiler is not permission to discard it or claim a new audible revision.

`SetNodeConfiguration` replaces the complete typed native node configuration;
the three convenience parameter setters are not the entire parameter-edit
surface. Editor and musical edits, script source/values, creation factories,
sample import/map binding and independent forks also use the same atomic owner.

## Inventory closure

| Scope | 10B closure | Later boundary |
|---|---|---|
| IDN-0033 and IDN-0041 | Instance-qualified revisions, checked operation/job ordinals, immutable historical results and explicit recording retry capabilities | 10E external token/facade migration; 10C dirty/history representation |
| Canonical mutations and CAP frontend routes | Typed operation implementations plus real adapter conformance; all admitted canonical commits use one owner and history handoff | 10E protocol migration and 11 GUI workflow migration |
| CAP-0084 existing instrument patch replacement | `ReplaceInstrumentPatch` preserves instrument/patch/graph/channel identities, mints fresh children, and refuses dangling references unless explicit companion edits repair them | 10A example content, 10C history behavior, 10E wire adapter and 11 GUI workflow |
| CAP-0251 song replacement | `ResetSong` followed by factories/placements in one atomic edit replaces name, transport and arrangement, clears returns/master chains, preserves project instruments/assets, and refuses an invalid final candidate without effects | 10E `set_song` facade adapter; no new project-open lifetime or 10D codec |
| CAP-1216/1217/1218 background jobs | Actual Native rendered analysis, WAV export and independently admitted offline render under one retained registry; asset conversion uses that same registry | 10D product export/packaging and 11 frontend worker adapters |
| Recording take/source custody | Exact notes and actual owning-renderer PCM feed ordinary atomic commits, with bounded replay and explicit acknowledgement/disposal | Physical input/ADC qualification remains a host phase obligation |

## Eight exit gates

| Gate | Evidence | Current result |
|---|---|---|
| GUI-independent representative edits use only application operations and expose the resulting revision | `three_real_edits_commit_one_revision_and_history_unit_with_fresh_ids`, routing/automation/factory cases and immutable application reads | Pass |
| Direct, MCP, CLI/import and test adapters produce the same document and diagnostics | `real_mcp_dtos_and_project_file_normalize_to_the_same_direct_service_transaction`, unknown-field/refusal and address/alias controls in the real adapter module | Pass |
| Failed compile leaves the committed authoring revision inspectable and the previous valid render revision audible | `managed_owner_uses_real_native_ack_and_failed_compile_keeps_previous_pcm_and_diagnostics` compares the same owning session's actual samples to its independently running reference | Pass |
| Complete effect never hides a dropped object, field or asset | Atomic final-candidate validation, prepared effect audit, explicit adapter refusal, operation/sample/recording controls; unsupported compile is a separate observation | Pass |
| Public application operations expose no V1/V2 engine command types | Domain-only `ProjectOperation` and result schemas; normal Project manifest has no Sound Core/V1 engine edge; exact crate-boundary tests | Pass |
| Note/audio recording uses the same transaction, history, diagnostics and concurrency rules as hand edits | Exact overlapping-note recorder and ordinary recording tests; actual whole-project PCM commit/recompile/audibility and first recording in an empty project | Pass |
| Long-running jobs remain pinned while edits continue, cancel, and never relabel output with a newer revision | `actual_running_render_keeps_its_capture_while_editing_and_cancels_without_pcm`, actual render/analysis/WAV pinning, shared conversion/render registry and generic supervision/custody tests | Pass |
| Symbolic domain imports no MCP, GUI or audio-engine state types | Symbolic implementation imports canonical snapshots, domain values and application operations; analysis/transpose/stale/foreign/no-op tests | Pass |

## Quality and independent review

The [final command receipt](phase-10b-exit-quality-results.json) records all
32 complete-gate commands plus `git diff --check` passing, with 249 unchanged
source/document hashes through the run. This includes explicit mixed
Project/engine, headless application, release probe, documentation, standalone
consumer and MSRV coverage. Default workspace tests alone do not run the Native
recording/job witnesses.

The [Native job/WAV/rate read](phase-10b-native-jobs-code-review.txt) found one
redundant borrow; the one-line repair passed affected Clippy and tests. The
[conversion/running-render read](phase-10b-native-jobs-conversion-review.txt)
found no concrete defect. Both fresh Claude readers performed the read themselves
with Read/Grep/Glob, slash commands disabled and strict empty MCP configuration;
neither authored the implementation or constraints, modified files or delegated.
The separate [phase exit read](phase-10b-exit-independent-review.txt)
then verified the complete work and eight gates. It found no functional blocker;
its A–C wording corrections and the recommended D–E evidence mapping are
incorporated here without changing the original phase criteria. The
[consistency reread](phase-10b-exit-consistency-review.txt) then identified the
two existing replacement inventory assignments. Their domain implementations
and final evidence received a separate
[independent replacement review](phase-10b-replacement-inventory-review.txt).
The final complete gate includes those implementations.

`patch_replacement_preserves_owner_identities_and_refuses_dangling_references_atomically`,
`song_replacement_publishes_new_arrangement_and_clears_old_bus_chains_as_one_revision`
and `song_replacement_invalid_final_placement_rolls_back_reset_factories_and_identity_allocation`
in [editing cases](../../../crates/synth_project_v2/tests/support/operation_edit_cases.rs)
prove the replacement boundaries. The real compiler/owning-session test
`patch_and_song_replacement_use_real_running_session_retirement_and_successor_pcm`
in [application runtime evidence](../../../crates/synth_project_v2/tests/support/owned_patch_application.rs)
collects the actual old runtime before confirming the new audible revision.
The song case checks the installed session's successor PCM; the patch case
checks the installed receipt/epoch and a fresh offline replay of the compiled
replacement graph against the old graph's PCM and explicit amplifier pan law.
It does not claim a patch-specific installed-session PCM comparison.
Editing and audible revisions remain separately named;
a same-instance compile failure does not falsely claim replacement audio.

The replacement reader accepted the scope and reported four non-blocking
observations. Their historical dispositions are below. The diagnostic item was
subsequently corrected by the commit-time integration addendum at the end of
this record; its optional-follow-up wording is not the current disposition.

| Observation | Disposition |
|---|---|
| Patch PCM replay uses a fresh stream rather than `host.audio` after installation | Evidence is named precisely above; the song case supplies the installed-session PCM witness. Additional patch-session PCM comparison is optional, not an exit claim. |
| Earlier creation discarded by patch replacement, or repeated replacements in one atomic edit, yields `InternalFailure` at the creation census | Known diagnostic limitation: these combinations refuse the whole edit without document, allocation or history effects. Supported replacement does not discard children created earlier in that transaction. A more specific `InvalidOperation` diagnostic is optional follow-up. |
| Audit comment still called transport uneditable | Mechanical comment corrected to name the independently audited song header. |
| Legacy `metadata.song_author` survives song replacement | Deliberate metadata scope: this song operation replaces the supplied name and transport, and preserves project credit fields, including the legacy song-author field. It does not claim replacement of all project metadata. |

The final complete receipt below supplies the core and complete gate that the
reader correctly could not infer from the earlier targeted logs. No additional
behavior change was required by this accepted read.

## APP conformance obligation mapping

The specification names obligations; the executed tests use these concrete names.

| Obligation | Executed evidence |
|---|---|
| APP-INV-001 `reload_and_concurrent_open_reject_stale_revision` | `a_reopened_identical_document_has_foreign_preconditions_and_separate_operation_ids` and coordinator lifetime/foreign-snapshot controls |
| APP-INV-002 `stale_invalid_last_item_and_exhaustion_publish_nothing` | `invalid_last_item_rolls_back_content_history_and_ids_and_retry_reuses_only_uncommitted_ids`, stale/foreign and logical-limit tests |
| APP-INV-003 `effect_severity_and_noop_result_consistency` | `empty_equal_and_net_zero_edits_need_no_history_capacity_or_compile_work`, effect-audit and compile-impact tests |
| APP-INV-004 `adapter_operation_and_connection_validation_equivalence` | Real DTO/import equivalence plus `connection_preview_and_real_admission_share_structural_ownership_and_revision_rules` |
| APP-INV-005 `same_instance_compile_failure_and_editable_open_without_old_audio` | Actual owning-session compile-failure PCM witness, application construction and coordinator owner/session controls |

APP-INV-006 remains a 10C/10D save obligation. APP-INV-007 applies before any
first non-atomic bulk consumer; the current operation surface is atomic.

## Unconsumed JOB witnesses

The exit audit interprets JOB's actual host adapters as the qualified host worker
families, as the [jobs design](../phase-10b-jobs-design.md) states. Accepted
ADR-0028 does not migrate existing callers. These existing later-owned
obligations remain unclaimed and block their first real consumer:

| Witness not claimed | Existing owner and first-consumer gate |
|---|---|
| Legacy V1 closure capture, including live sample-bank mutation/drop after admission | ADR-0028/JOB-INV-004 and P04-R004, before the first legacy-input job host |
| Genuine CLI RenderReceipt v1 and companion publication/failure | 10D product export and 10E CLI adapter under ADR-0028; only an actual legacy CLI invocation may supply the existing v1 companion |
| GUI/CLI/MCP job adapters and authority checks | 10E/11 under JOB-INV-021 and CAP-1216/1217/1218, before those callers enter this service |
| GUI `ExportProgress` adaptation | 11 GUI worker adapter under JOB-INV-011 and CAP-1216/1217 |
| Optional explicit whole-process abandonment action | First host offering that optional action under ADR-0028; the current default close retains unresolved workers/custody |

These are dispositions already assigned by the accepted records, not newly
deferred 10B work. Generic `admit_legacy` alone does not qualify a legacy host.

## Qualification limits

Budget claims are logical payload reservations plus declared backend bounds,
not allocator/RSS or operating-system OOM certification. Native audio jobs use
the actual bounded public compiler and owning renderer. They make no complete
V1 performance-parity claim; compiler qualifications remain in their results.
Rates are validated before profile construction, and incompatible sampler
source rates refuse before registration under ADR-0026.

Conversion here means real WAV-asset decoding to canonical PCM, with original
encoded bytes, encoding, shape and revision retained. It shares the same registry
with render/export/analysis and never publishes an application edit. It is not
a new V1 product project converter or a serialized conversion receipt.

The note witness is an exact software source and the PCM witness a finite
software input under the actual owning renderer. Neither claims physical MIDI,
ADC continuity or hardware recording qualification. The provisional common
history handoff does not select 10C undo/redo or recovery representation.

## Outcome

Outcome: Accepted. The independent audit, replacement inventory review and
complete gate verify all 14 master-plan work items, eight exits and both
CAP-0251/CAP-0084 replacement assignments. Phase 10B is complete within the
experimental development boundaries stated above. Stop before 10C–10E; none
is activated.


## Commit-time integration addendum (2026-11-05)

The composed 10B/initial-10C uncommitted read identified a contradiction between
the historical diagnostic disposition above and APP's InternalFailure contract.
Patch replacement now refuses any node/edge minted earlier in the same atomic
edit as InvalidOperation before mutating the graph or reaching the declaration
census. AddNode/replacement, repeated replacement and Connect/replacement tests
verify unchanged document, persistent allocation, history and position, plus a
successful fresh-ID retry. Genuine declaration mismatches remain internal.

The original 249-hash receipt is a historical gate snapshot, not a claim that
all later source still matches it. Its proof notes already record the later
Rust audit-comment correction. The [commit-time receipt](phase-10c-commit-quality-results.json)
records the complete repository gate passing on the composed source, including
the diagnostic repair and initial 10C history. The [focused integration read](phase-10c-commit-integration-rereview.txt)
found no remaining defects. No Phase 10C exit or final storage acceptance is claimed.
