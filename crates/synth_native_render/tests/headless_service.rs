//! Conformance tests for the canonical windowless V2 service facade and single-client
//! local delivery host (`ADR-0109`, `plans/v2/specs/spec-mcp-delivery.md`, `MCP-INV-001..004`).

use synth_core_v2::{DeviceSampleRate, MidiNote};
use synth_native_render::service::{
    CancelOutcome, EffectGrants, HeadlessCustodyMode, HostDeliveryLimits, LocalServiceHost,
    MAX_BATCH_OPERATIONS, MAX_FIFO_SLOTS, MAX_REPLY_BYTES, MAX_REQUEST_BYTES, MAX_STALL_EXPIRY_MS,
    MIN_REPLY_BYTES, MonotonicInstant, PageSize, PatternVizView, RenderFrameLimit, ReplyByteBudget,
    RequestByteBudget, RequestId, RouteGrants, ServiceError, ServiceGrants, ServiceRequest,
    ServiceResponse, SlotCapacity, StallTimeout, SubmitOutcome,
};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::{
        application::ApplicationService,
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::{
            ApplicationCore, ApplicationLimits, AtomicEdit, DeleteEntity, DocumentByteCount,
            HistoryByteCount, HistoryUnitCount, MusicalEdit, NoteDraft, OperationCount,
            OperationEffect, OperationOrigin, PatternDraft, PatternTarget, PreparationByteCount,
            ProjectOperation, RetainedAssetByteCount,
        },
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    identity::{InstrumentId, NoteId, PatternId, SampleId},
    notes::{ClipTick, NoteVelocity, TickSpan},
    patterns::ClipLength,
    sampling::UnitValue,
};

fn open_reference_service() -> (ApplicationService<()>, PatternId, InstrumentId) {
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut std::io::Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("native project");
    };
    let candidate = document.into_candidate();
    let pattern_id = candidate.patterns[0].id;
    let instrument_id = candidate.instruments[0].id;
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    let service = ApplicationService::new(
        ApplicationCore::new(
            owner,
            ApplicationLimits {
                operations: OperationCount::new(64),
                document_bytes: DocumentByteCount::new(10_000_000),
                history_units: HistoryUnitCount::new(64),
                history_bytes: HistoryByteCount::new(1 << 28),
                restoration_bytes: HistoryByteCount::new(1 << 28),
                retained_asset_bytes: RetainedAssetByteCount::new(10_000_000),
                preparation_bytes: PreparationByteCount::new(10_000_000),
                copy_entities: CopyEntityCount::new(4096),
                copy_choices: CopyChoiceCount::new(4096),
            },
        )
        .unwrap(),
    );
    (service, pattern_id, instrument_id)
}

fn note_op(pattern: PatternId, start: u64, pitch: u8) -> ProjectOperation {
    ProjectOperation::AddNote {
        pattern: PatternTarget::Existing(pattern),
        draft: NoteDraft {
            start: ClipTick::new(start),
            duration: Some(TickSpan::new(120)),
            pitch: MidiNote::new(pitch).unwrap(),
            velocity: NoteVelocity::new(UnitValue::try_from(0.8).unwrap()),
            legato: false,
            glide: None,
            expression: None,
            ornament: None,
            note_graph: None,
        },
    }
}

fn full_test_grants() -> ServiceGrants {
    ServiceGrants {
        routes: RouteGrants {
            discover: true,
            read: true,
            analyze: true,
            direct_edit: true,
            batch_edit: true,
            render_offline: true,
            visualize: true,
            jobs: true,
        },
        effects: EffectGrants {
            edit_notes: true,
            edit_patterns: true,
            edit_grids: true,
            edit_arrangement: true,
            edit_instruments: true,
            edit_tracks: true,
            edit_editor: true,
            undo_redo: true,
            measure_audio: true,
            render_svg: true,
            read_job_results: true,
            manage_jobs: true,
            export_wav: true,
        },
    }
}

fn deliver_next<P>(
    host: &mut LocalServiceHost<P>,
    session: synth_native_render::service::SessionHandle,
    now_ms: u64,
) -> synth_native_render::service::DeliveredReply {
    let front_id = host
        .peek_next_reply(session)
        .unwrap()
        .expect("expected pending reply")
        .request_id;
    host.ack_reply_delivered(session, front_id, MonotonicInstant::from_millis(now_ms))
        .unwrap()
}

#[test]
fn mcp_inv_001_single_client_refuses_second_attachment_allows_local_edits_and_rejects_foreign_handles()
 {
    assert!(matches!(
        RequestId::try_new(0),
        Err(ServiceError::InvalidRequest(_))
    ));
    let (service, pattern_id, _) = open_reference_service();
    let mut host = LocalServiceHost::try_new(service, HostDeliveryLimits::default()).unwrap();

    let session = host.attach(ServiceGrants::READ_ONLY_INSPECTION).unwrap();
    // Second attachment refused during normal operation without disturbing incumbent.
    assert_eq!(
        host.attach(ServiceGrants::READ_ONLY_INSPECTION),
        Err(ServiceError::ClientAlreadyAttached)
    );
    assert!(host.is_attached());

    // Local/GUI operator can edit the shared document owner during normal attachment.
    let local_rev0 = host.owner().read().snapshot().revision().expected();
    assert_eq!(
        host.owner_mut()
            .execute(local_rev0, AtomicEdit::single(note_op(pattern_id, 0, 60)))
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );

    // Stall the incumbent writer: second attachment STILL refused, while local/GUI operator
    // can STILL edit freely (`ADR-0109`).
    host.set_output_stalled(true, MonotonicInstant::from_millis(1_000))
        .unwrap();
    assert_eq!(
        host.attach(ServiceGrants::READ_ONLY_INSPECTION),
        Err(ServiceError::ClientAlreadyAttached)
    );
    let local_rev1 = host.owner().read().snapshot().revision().expected();
    assert_eq!(
        host.owner_mut()
            .execute(local_rev1, AtomicEdit::single(note_op(pattern_id, 120, 62)))
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );

    // Foreign handle from a separate host instance is rejected.
    let (other_service, _, _) = open_reference_service();
    let mut other_host =
        LocalServiceHost::try_new(other_service, HostDeliveryLimits::default()).unwrap();
    let foreign_session = other_host
        .attach(ServiceGrants::READ_ONLY_INSPECTION)
        .unwrap();
    assert_eq!(
        host.submit(foreign_session, ServiceRequest::ProjectOverview),
        Err(ServiceError::SessionInvalid)
    );

    // Disconnect permanently ends this host's single session lifetime; no reattachment allowed.
    host.disconnect(session).unwrap();
    assert!(!host.is_attached());
    assert_eq!(
        host.attach(ServiceGrants::READ_ONLY_INSPECTION),
        Err(ServiceError::SessionLifetimeEnded)
    );
    assert_eq!(
        host.submit(session, ServiceRequest::ProjectOverview),
        Err(ServiceError::SessionInvalid)
    );
}

#[test]
fn mcp_inv_002_route_effect_separation_nested_classification_asset_refusal_revocation_and_batches()
{
    let (service, pattern_id, instrument_id) = open_reference_service();
    // Default headless host is ReadOnly: even full grants cannot mutate without qualified custody.
    let mut readonly_host =
        LocalServiceHost::try_new(service, HostDeliveryLimits::default()).unwrap();
    let ro_session = readonly_host.attach(full_test_grants()).unwrap();
    let rev0 = readonly_host
        .owner()
        .read()
        .snapshot()
        .revision()
        .expected();
    let SubmitOutcome::Admitted { request_id } = readonly_host
        .submit(
            ro_session,
            ServiceRequest::ExecuteEdit {
                expected: rev0,
                operation: note_op(pattern_id, 0, 60),
            },
        )
        .unwrap()
    else {
        panic!("expected admitted");
    };
    assert_eq!(readonly_host.dispatch_next().unwrap(), Some(request_id));
    let reply = deliver_next(&mut readonly_host, ro_session, 0);
    assert_eq!(reply.outcome, Err(ServiceError::HeadlessMutationsDisabled));
    assert!(readonly_host.owner().history().is_empty());

    // Qualified mutable host: batch_edit WITHOUT direct_edit must be DENIED (`MCP-INV-002`).
    let (service, pattern_id, _) = open_reference_service();
    let mut no_direct_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let batch_only_grants = ServiceGrants {
        routes: RouteGrants {
            batch_edit: true,
            ..RouteGrants::NONE
        },
        effects: EffectGrants {
            edit_notes: true,
            ..EffectGrants::NONE
        },
    };
    let s_batch_only = no_direct_host.attach(batch_only_grants).unwrap();
    let rev = no_direct_host
        .owner()
        .read()
        .snapshot()
        .revision()
        .expected();
    let _ = no_direct_host
        .submit(
            s_batch_only,
            ServiceRequest::ExecuteBatch {
                expected: rev,
                operations: vec![note_op(pattern_id, 0, 60)],
            },
        )
        .unwrap();
    no_direct_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut no_direct_host, s_batch_only, 0).outcome,
        Err(ServiceError::Denied(_))
    ));
    assert!(no_direct_host.owner().history().is_empty());

    // Nested compound classification:
    // - edit_arrangement alone CANNOT DeleteEntity::Instrument
    // - edit_instruments alone CANNOT MusicalEdit::ReplaceNote
    // - full grants CANNOT ImportPcmSample (asset transfer disabled under MCP-INV-003)
    let (service, pattern_id, _) = open_reference_service();
    let existing_note_id = service.read().snapshot().document().data().patterns[0].notes[0].id;
    let mut nested_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let arr_and_inst_grants = ServiceGrants {
        routes: RouteGrants {
            direct_edit: true,
            ..RouteGrants::NONE
        },
        effects: EffectGrants {
            edit_arrangement: true,
            ..EffectGrants::NONE
        },
    };
    let s_nested = nested_host.attach(arr_and_inst_grants).unwrap();
    let rev = nested_host.owner().read().snapshot().revision().expected();
    let _ = nested_host
        .submit(
            s_nested,
            ServiceRequest::ExecuteEdit {
                expected: rev,
                operation: ProjectOperation::Delete(DeleteEntity::Instrument(instrument_id)),
            },
        )
        .unwrap();
    nested_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut nested_host, s_nested, 0).outcome,
        Err(ServiceError::Denied(_))
    ));

    let (service, _, _) = open_reference_service();
    let mut inst_only_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let s_inst = inst_only_host
        .attach(ServiceGrants {
            routes: RouteGrants {
                direct_edit: true,
                ..RouteGrants::NONE
            },
            effects: EffectGrants {
                edit_instruments: true,
                ..EffectGrants::NONE
            },
        })
        .unwrap();
    let rev = inst_only_host
        .owner()
        .read()
        .snapshot()
        .revision()
        .expected();
    let _ = inst_only_host
        .submit(
            s_inst,
            ServiceRequest::ExecuteEdit {
                expected: rev,
                operation: ProjectOperation::Musical(MusicalEdit::ReplaceNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    note: existing_note_id,
                    draft: NoteDraft {
                        start: ClipTick::new(0),
                        duration: Some(TickSpan::new(120)),
                        pitch: MidiNote::new(65).unwrap(),
                        velocity: NoteVelocity::new(UnitValue::try_from(0.8).unwrap()),
                        legato: false,
                        glide: None,
                        expression: None,
                        ornament: None,
                        note_graph: None,
                    },
                }),
            },
        )
        .unwrap();
    inst_only_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut inst_only_host, s_inst, 0).outcome,
        Err(ServiceError::Denied(_))
    ));

    // Asset transfer / sample asset mutation refused even with full grants!
    let (service, _, _) = open_reference_service();
    let mut asset_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let s_asset = asset_host.attach(full_test_grants()).unwrap();
    let rev = asset_host.owner().read().snapshot().revision().expected();
    let _ = asset_host
        .submit(
            s_asset,
            ServiceRequest::ExecuteEdit {
                expected: rev,
                operation: ProjectOperation::Delete(DeleteEntity::Sample(
                    SampleId::try_from(1u64).unwrap(),
                )),
            },
        )
        .unwrap();
    asset_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut asset_host, s_asset, 0).outcome,
        Err(ServiceError::UnsupportedOperation(_))
    ));

    // Grant revocation AFTER admission blocks execution before owner commit!
    let (service, pattern_id, _) = open_reference_service();
    let mut rev_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let s_rev = rev_host.attach(full_test_grants()).unwrap();
    let rev = rev_host.owner().read().snapshot().revision().expected();
    let SubmitOutcome::Admitted { request_id: r_edit } = rev_host
        .submit(
            s_rev,
            ServiceRequest::ExecuteEdit {
                expected: rev,
                operation: note_op(pattern_id, 0, 64),
            },
        )
        .unwrap()
    else {
        panic!("expected admitted");
    };
    rev_host
        .revoke_grants(ServiceGrants::READ_ONLY_INSPECTION)
        .unwrap();
    assert_eq!(rev_host.dispatch_next().unwrap(), Some(r_edit));
    let reply = deliver_next(&mut rev_host, s_rev, 0);
    assert!(matches!(reply.outcome, Err(ServiceError::Denied(_))));
    assert!(!reply.committed);
    assert!(rev_host.owner().history().is_empty());

    // Atomic batch: forbidden member, invalid member (missing note ID), stale revision,
    // and >32 members all reject atomically with ZERO history change; valid batch + Undo/Redo work.
    let (service, pattern_id, _) = open_reference_service();
    let mut batch_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let batch_grants = ServiceGrants {
        routes: RouteGrants {
            batch_edit: true,
            direct_edit: true,
            ..RouteGrants::READ_ONLY
        },
        effects: EffectGrants {
            edit_notes: true,
            undo_redo: true,
            ..EffectGrants::NONE
        },
    };
    let b_session = batch_host.attach(batch_grants).unwrap();
    let rev = batch_host.owner().read().snapshot().revision().expected();

    // Forbidden member (CreatePattern without edit_patterns).
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::ExecuteBatch {
                expected: rev,
                operations: vec![
                    note_op(pattern_id, 0, 60),
                    ProjectOperation::CreatePattern(PatternDraft {
                        name: "Unpermitted".into(),
                        description: String::new(),
                        length: ClipLength::try_from(480).unwrap(),
                        notes: Vec::new(),
                        note_graph: None,
                    }),
                ],
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut batch_host, b_session, 0).outcome,
        Err(ServiceError::Denied(_))
    ));
    assert!(batch_host.owner().history().is_empty());

    // Invalid member (unknown NoteId) rejects entire batch atomically with zero history change!
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::ExecuteBatch {
                expected: rev,
                operations: vec![
                    note_op(pattern_id, 0, 60),
                    ProjectOperation::SetNotePitch {
                        pattern: pattern_id,
                        note: NoteId::try_from(999_999u64).unwrap(),
                        pitch: MidiNote::new(64).unwrap(),
                    },
                ],
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut batch_host, b_session, 0).outcome,
        Err(ServiceError::Execution(_))
    ));
    assert!(batch_host.owner().history().is_empty());

    // >32 members refused.
    let too_many: Vec<_> = (0u64..=u64::try_from(MAX_BATCH_OPERATIONS).unwrap())
        .map(|i| note_op(pattern_id, i * 10, 60))
        .collect();
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::ExecuteBatch {
                expected: rev,
                operations: too_many,
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut batch_host, b_session, 0).outcome,
        Err(ServiceError::InvalidRequest(_))
    ));

    // Valid 2-member batch commits atomically with OperationOrigin::External, and a queued
    // stale edit at the old revision fails StaleRevision without mutating history.
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::ExecuteBatch {
                expected: rev,
                operations: vec![note_op(pattern_id, 0, 60), note_op(pattern_id, 120, 64)],
            },
        )
        .unwrap();
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::ExecuteBatch {
                expected: rev, // will be stale once first batch commits!
                operations: vec![note_op(pattern_id, 240, 67)],
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    let ok_reply = deliver_next(&mut batch_host, b_session, 0);
    assert!(ok_reply.committed);
    let ServiceResponse::Edited(receipt) = ok_reply.outcome.unwrap() else {
        panic!("expected Edited receipt");
    };
    assert_eq!(receipt.operations_applied.get(), 2);
    assert_eq!(
        batch_host.owner().history()[0].origin(),
        OperationOrigin::External
    );

    batch_host.dispatch_next().unwrap();
    let stale_reply = deliver_next(&mut batch_host, b_session, 0);
    assert!(!stale_reply.committed);
    assert!(matches!(
        stale_reply.outcome,
        Err(ServiceError::StaleRevision { .. })
    ));
    assert_eq!(batch_host.owner().history().len(), 1);

    // Undo then Redo at exact revisions.
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::Undo {
                expected: receipt.after.expected(),
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    let ServiceResponse::Edited(undo_receipt) =
        deliver_next(&mut batch_host, b_session, 0).outcome.unwrap()
    else {
        panic!("expected Edited receipt");
    };
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::Redo {
                expected: undo_receipt.after.expected(),
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    assert!(deliver_next(&mut batch_host, b_session, 0).outcome.is_ok());
    // Undo refuses reverting a local GUI operator edit (`MCP-INV-002`)!
    let local_rev = batch_host.owner().read().snapshot().revision().expected();
    let _ = batch_host
        .owner_mut()
        .execute(local_rev, AtomicEdit::single(note_op(pattern_id, 360, 72)))
        .unwrap();
    let after_local = batch_host.owner().read().snapshot().revision().expected();
    let _ = batch_host
        .submit(
            b_session,
            ServiceRequest::Undo {
                expected: after_local,
            },
        )
        .unwrap();
    batch_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut batch_host, b_session, 0).outcome,
        Err(ServiceError::Denied(_))
    ));

    // Compound CreatePattern with notes requires BOTH edit_patterns AND edit_notes!
    let (service, _, _) = open_reference_service();
    let mut pat_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let s_pat = pat_host
        .attach(ServiceGrants {
            routes: RouteGrants {
                direct_edit: true,
                ..RouteGrants::NONE
            },
            effects: EffectGrants {
                edit_patterns: true,
                ..EffectGrants::NONE
            },
        })
        .unwrap();
    let rev = pat_host.owner().read().snapshot().revision().expected();
    let _ = pat_host
        .submit(
            s_pat,
            ServiceRequest::ExecuteEdit {
                expected: rev,
                operation: ProjectOperation::CreatePattern(PatternDraft {
                    name: "WithNotes".into(),
                    description: String::new(),
                    length: ClipLength::try_from(480).unwrap(),
                    notes: vec![NoteDraft {
                        start: ClipTick::new(0),
                        duration: Some(TickSpan::new(120)),
                        pitch: MidiNote::new(60).unwrap(),
                        velocity: NoteVelocity::new(UnitValue::try_from(0.8).unwrap()),
                        legato: false,
                        glide: None,
                        expression: None,
                        ornament: None,
                        note_graph: None,
                    }],
                    note_graph: None,
                }),
            },
        )
        .unwrap();
    pat_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut pat_host, s_pat, 0).outcome,
        Err(ServiceError::Denied(_))
    ));
}

#[test]
fn mcp_inv_003_hard_ceilings_heap_budget_two_phase_reply_custody_staging_denial_and_stall_expiry() {
    // Hard normative ceilings AND minimum representable reply floor are enforced!
    assert!(RequestByteBudget::new(MAX_REQUEST_BYTES + 1).is_err());
    assert!(ReplyByteBudget::new(MAX_REPLY_BYTES + 1).is_err());
    assert!(ReplyByteBudget::new(MIN_REPLY_BYTES - 1).is_err());
    assert!(StallTimeout::from_millis(MAX_STALL_EXPIRY_MS + 1).is_err());

    let (service, pattern_id, _) = open_reference_service();
    let mut host = LocalServiceHost::try_new(service, HostDeliveryLimits::default()).unwrap();
    let session = host.attach(ServiceGrants::READ_ONLY_INSPECTION).unwrap();

    // Owned heap payload exceeding 64 KiB is rejected BEFORE staging or admission!
    let huge_order: Vec<NoteId> = (1u64..=10_000)
        .map(|i| NoteId::try_from(i).unwrap())
        .collect();
    let rev = host.owner().read().snapshot().revision().expected();
    assert!(matches!(
        host.submit(
            session,
            ServiceRequest::ExecuteEdit {
                expected: rev,
                operation: ProjectOperation::Musical(MusicalEdit::SetNoteOrder {
                    pattern: PatternTarget::Existing(pattern_id),
                    order: huge_order,
                }),
            },
        ),
        Err(ServiceError::RequestTooLarge { .. })
    ));

    // Pipeline 32 requests -> all 32 admitted, 33rd rests in single staging buffer,
    // 34th returns AdmissionPaused without disconnecting.
    let mut ids = Vec::new();
    for _ in 0..MAX_FIFO_SLOTS {
        match host
            .submit(session, ServiceRequest::ProjectOverview)
            .unwrap()
        {
            SubmitOutcome::Admitted { request_id } => ids.push(request_id),
            SubmitOutcome::Staged { .. } => panic!("first 32 must be admitted"),
        }
    }
    assert_eq!(host.occupied_slots(), MAX_FIFO_SLOTS);
    let staged_id = match host
        .submit(session, ServiceRequest::ProjectOverview)
        .unwrap()
    {
        SubmitOutcome::Staged { request_id } => request_id,
        SubmitOutcome::Admitted { .. } => panic!("33rd must stage"),
    };
    assert!(host.has_staged_request());
    assert_eq!(
        host.submit(session, ServiceRequest::ProjectOverview),
        Err(ServiceError::AdmissionPaused)
    );

    // Cancel request #2 while queue is full -> confirmed only when owner reaches it!
    assert_eq!(
        host.cancel(session, ids[1]).unwrap(),
        CancelOutcome::CancelRequested
    );
    assert_eq!(host.counters().cancelled, 0);

    // Dispatch request #1 and PEEK only: slot stays occupied and 33rd stays staged until ACK!
    assert_eq!(host.dispatch_next().unwrap(), Some(ids[0]));
    let peeked = host.peek_next_reply(session).unwrap().unwrap();
    assert_eq!(peeked.request_id, ids[0]);
    assert!(host.has_staged_request());
    assert_eq!(host.occupied_slots(), MAX_FIFO_SLOTS);

    // Now ACK reply #1 -> releases slot and promotes staged 33rd request!
    let r1 = host
        .ack_reply_delivered(session, ids[0], MonotonicInstant::from_millis(10))
        .unwrap();
    assert_eq!(r1.request_id, ids[0]);
    assert!(r1.outcome.is_ok());
    assert!(!host.has_staged_request());
    assert_eq!(host.occupied_slots(), MAX_FIFO_SLOTS);

    // Dispatch request #2 -> owner confirms Cancelled in exact FIFO order before #3!
    assert_eq!(host.dispatch_next().unwrap(), Some(ids[1]));
    let r2 = deliver_next(&mut host, session, 20);
    assert_eq!(r2.request_id, ids[1]);
    assert_eq!(r2.outcome, Err(ServiceError::Cancelled));
    assert_eq!(host.counters().cancelled, 1);

    // Drain remaining 30 + promoted 33rd request and verify strict FIFO ordering!
    let mut delivered = Vec::new();
    while host.dispatch_next().unwrap().is_some() {
        while host.peek_next_reply(session).unwrap().is_some() {
            delivered.push(deliver_next(&mut host, session, 30).request_id);
        }
    }
    assert_eq!(delivered.len(), 31);
    assert_eq!(*delivered.last().unwrap(), staged_id);

    // Denial after staged resumption: stall output, stage a request, revoke grants while
    // staged, clear stall -> staged request promotes and receives Denied!
    host.set_output_stalled(true, MonotonicInstant::from_millis(100))
        .unwrap();
    let SubmitOutcome::Staged {
        request_id: denied_staged,
    } = host
        .submit(session, ServiceRequest::ProjectOverview)
        .unwrap()
    else {
        panic!("expected staged while output stalled");
    };
    host.revoke_grants(ServiceGrants::NONE).unwrap();
    host.set_output_stalled(false, MonotonicInstant::from_millis(200))
        .unwrap();
    assert!(!host.has_staged_request());
    assert_eq!(host.dispatch_next().unwrap(), Some(denied_staged));
    assert!(matches!(
        deliver_next(&mut host, session, 210).outcome,
        Err(ServiceError::Denied(_))
    ));

    // Fixed stall expiry: trickle progress does NOT reset deadline, AND a late recovery
    // `set_output_stalled(false, 6000)` AFTER expiry STILL disconnects!
    host.set_output_stalled(true, MonotonicInstant::from_millis(1_000))
        .unwrap();
    host.set_output_stalled(true, MonotonicInstant::from_millis(3_500))
        .unwrap();
    host.check_stall_expiry(MonotonicInstant::from_millis(5_999))
        .unwrap();
    assert!(host.is_attached());
    assert_eq!(
        host.set_output_stalled(false, MonotonicInstant::from_millis(6_000)),
        Err(ServiceError::StallTimeoutDisconnected)
    );
    assert!(!host.is_attached());

    // Independent peer hangup under saturation abandons staging and cancels queued work.
    let (service, _, _) = open_reference_service();
    let mut hangup_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            slots: SlotCapacity::new(2).unwrap(),
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let h_session = hangup_host
        .attach(ServiceGrants::READ_ONLY_INSPECTION)
        .unwrap();
    let _ = hangup_host
        .submit(h_session, ServiceRequest::ProjectOverview)
        .unwrap();
    let _ = hangup_host
        .submit(h_session, ServiceRequest::ProjectOverview)
        .unwrap();
    let _ = hangup_host
        .submit(h_session, ServiceRequest::ProjectOverview)
        .unwrap(); // staged!
    assert!(hangup_host.has_staged_request());
    hangup_host.observe_peer_hangup();
    assert!(!hangup_host.is_attached());
    let counters = hangup_host.counters();
    assert_eq!(counters.abandoned_staging, 1);
    assert_eq!(counters.cancelled, 2);

    // Stale pagination cursor refuses without pinning an old snapshot (`MCP-INV-003`).
    let (service, _, _) = open_reference_service();
    let mut page_host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    for idx in 1..=3 {
        let rev = page_host.owner().read().snapshot().revision().expected();
        let _ = page_host
            .owner_mut()
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::CreatePattern(PatternDraft {
                    name: format!("Pat {idx}"),
                    description: String::new(),
                    length: ClipLength::try_from(480).unwrap(),
                    notes: Vec::new(),
                    note_graph: None,
                })),
            )
            .unwrap();
    }
    let p_session = page_host
        .attach(ServiceGrants::READ_ONLY_INSPECTION)
        .unwrap();
    let rev_a = page_host.owner().read().snapshot().revision().expected();
    let _ = page_host
        .submit(
            p_session,
            ServiceRequest::ListPatterns {
                expected: rev_a,
                cursor: None,
                page_size: PageSize::new(2).unwrap(),
            },
        )
        .unwrap();
    page_host.dispatch_next().unwrap();
    let ServiceResponse::Patterns(page1) =
        deliver_next(&mut page_host, p_session, 0).outcome.unwrap()
    else {
        panic!("expected Patterns page");
    };
    assert_eq!(page1.total.get(), 4);
    assert_eq!(page1.items.len(), 2);
    let cursor = page1.next.expect("must have next cursor");

    // Local edit advances revision -> using old cursor MUST fail StaleRevision!
    let _ = page_host
        .owner_mut()
        .execute(rev_a, AtomicEdit::single(note_op(pattern_id, 0, 60)))
        .unwrap();
    let rev_b = page_host.owner().read().snapshot().revision().expected();
    let _ = page_host
        .submit(
            p_session,
            ServiceRequest::ListPatterns {
                expected: rev_b,
                cursor: Some(cursor),
                page_size: PageSize::new(2).unwrap(),
            },
        )
        .unwrap();
    page_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut page_host, p_session, 0).outcome,
        Err(ServiceError::StaleRevision { .. })
    ));
}

#[test]
fn mcp_inv_004_short_write_disconnect_after_peek_preserves_commit_and_reconciliation_state() {
    let (service, pattern_id, _) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let session = host.attach(full_test_grants()).unwrap();
    let rev0 = host.owner().read().snapshot().revision().expected();
    let notes_before = host.owner().read().snapshot().document().data().patterns[0]
        .notes
        .len();

    let SubmitOutcome::Admitted { request_id: r1 } = host
        .submit(
            session,
            ServiceRequest::ExecuteEdit {
                expected: rev0,
                operation: note_op(pattern_id, 0, 67),
            },
        )
        .unwrap()
    else {
        panic!("expected admitted");
    };
    let _ = host
        .submit(
            session,
            ServiceRequest::ExecuteEdit {
                expected: rev0,
                operation: note_op(pattern_id, 120, 69),
            },
        )
        .unwrap();

    // Commit edit #1; simultaneous cancel AFTER commit returns AlreadyCompletedOrUnknown.
    host.dispatch_next().unwrap();
    assert_eq!(
        host.cancel(session, r1).unwrap(),
        CancelOutcome::AlreadyCompletedOrUnknown
    );
    // Writer peeks reply #1 and encounters a pipe failure BEFORE ack_reply_delivered!
    assert_eq!(
        host.peek_next_reply(session).unwrap().unwrap().request_id,
        r1
    );
    host.observe_peer_hangup();

    // Owner's live document retains committed edit #1, and teardown STILL counts the
    // unacknowledged peeked reply as undelivered + uncertain!
    let notes_after = host.owner().read().snapshot().document().data().patterns[0]
        .notes
        .len();
    assert_eq!(notes_after, notes_before + 1);
    let recon = host.reconcile_live_state();
    assert_eq!(recon.counters.committed, 1);
    assert_eq!(recon.counters.undelivered_outcomes, 1);
    assert_eq!(recon.counters.cancelled, 1);
    assert_eq!(recon.uncertain_commits, 1);
}

#[test]
fn headless_v2_service_executes_symbolic_analysis_offline_audio_and_svg_within_16kib_default() {
    let (service, pattern_id, instrument_id) = open_reference_service();
    // Uses DEFAULT 16 KiB `MCP-INV-003` reply ceiling — every built-in SVG view must fit!
    let mut host = LocalServiceHost::try_new(service, HostDeliveryLimits::default()).unwrap();
    let session = host.attach(full_test_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision().expected();
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let frames = RenderFrameLimit::new(8_192).unwrap();

    // 1. Symbolic + canonical Note Grid analysis.
    let _ = host
        .submit(
            session,
            ServiceRequest::AnalyzePattern {
                expected: rev,
                pattern: pattern_id,
            },
        )
        .unwrap();
    host.dispatch_next().unwrap();
    let ServiceResponse::PatternAnalysis(analysis) =
        deliver_next(&mut host, session, 0).outcome.unwrap()
    else {
        panic!("expected PatternAnalysis");
    };
    assert_eq!(analysis.pattern, pattern_id);
    assert!(analysis.realized_interval_count.get() > 0);

    // 2. Offline pattern audio measurement (Level + Stereo + Spectrum + Tuner + SHA-256 digest).
    let _ = host
        .submit(
            session,
            ServiceRequest::AnalyzePatternAudio {
                expected: rev,
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: rate,
                frames,
            },
        )
        .unwrap();
    host.dispatch_next().unwrap();
    let ServiceResponse::PatternAudioMeasurement(audio) =
        deliver_next(&mut host, session, 0).outcome.unwrap()
    else {
        panic!("expected PatternAudioMeasurement");
    };
    assert_eq!(audio.rendered_frames.as_u64(), 8_192);
    assert!(audio.level.peak_db[0] > -60.0 || audio.level.peak_db[1] > -60.0);

    // 3. Deterministic 2D SVG rendering across ALL 5 built-in views inside the default 16 KiB cap!
    for view in [
        PatternVizView::WaveformOverview,
        PatternVizView::Spectrum,
        PatternVizView::LevelMeter,
        PatternVizView::Vectorscope,
        PatternVizView::Tuner,
    ] {
        let _ = host
            .submit(
                session,
                ServiceRequest::RenderPatternSvg {
                    expected: rev,
                    pattern: pattern_id,
                    instrument: instrument_id,
                    sample_rate: rate,
                    frames,
                    view,
                },
            )
            .unwrap();
        host.dispatch_next().unwrap();
        let ServiceResponse::PatternSvg(svg_a) =
            deliver_next(&mut host, session, 0).outcome.unwrap()
        else {
            panic!("expected PatternSvg for {view:?}");
        };
        assert!(svg_a.svg.starts_with("<svg"));
        assert!(svg_a.svg.trim_end().ends_with("</svg>"));
        assert!(
            svg_a.svg.len() < MAX_REPLY_BYTES,
            "{view:?} SVG {} bytes must fit within 16 KiB",
            svg_a.svg.len()
        );
        assert_eq!(svg_a.pcm_digest, audio.pcm_digest);
    }

    // 4. Oversized SVG reply is cleanly refused with ReplyTooLarge rather than truncated.
    let (service2, pattern_id2, instrument_id2) = open_reference_service();
    let mut tight_host = LocalServiceHost::try_new(
        service2,
        HostDeliveryLimits {
            max_reply_bytes: ReplyByteBudget::new(MIN_REPLY_BYTES + 64).unwrap(),
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let tight_session = tight_host.attach(full_test_grants()).unwrap();
    let rev2 = tight_host.owner().read().snapshot().revision().expected();
    let _ = tight_host
        .submit(
            tight_session,
            ServiceRequest::RenderPatternSvg {
                expected: rev2,
                pattern: pattern_id2,
                instrument: instrument_id2,
                sample_rate: rate,
                frames,
                view: PatternVizView::WaveformOverview,
            },
        )
        .unwrap();
    tight_host.dispatch_next().unwrap();
    assert!(matches!(
        deliver_next(&mut tight_host, tight_session, 0).outcome,
        Err(ServiceError::ReplyTooLarge { .. })
    ));
}
