//! Real converter/root/managed-lifetime composition. Native input is a virtual
//! validated payload; this does not qualify archive I/O or platform durability.
use super::replacement::{self, FileBackend};
use super::*;
use crate::conversion_limits;
use std::sync::Arc;
#[path = "root_composition_source.rs"]
mod source_fixture;
use synth_project_v2::{
    authoring::save::*, format::FormatReadLimits, json::CanonicalJsonDepth,
    snapshot_storage::SnapshotStorageBytes,
};
use synth_v1_import::{
    conversion::{catalogue::Catalogue, source::*},
    import_root::*,
};
fn application_limits() -> ApplicationLimits {
    ApplicationLimits {
        operations: OperationCount::new(16),
        document_bytes: DocumentByteCount::new(4_000_000),
        history_units: HistoryUnitCount::new(32),
        history_bytes: HistoryByteCount::new(1 << 30),
        restoration_bytes: HistoryByteCount::new(1 << 30),
        retained_asset_bytes: RetainedAssetByteCount::new(4_000_000),
        preparation_bytes: PreparationByteCount::new(16_000_000),
        copy_entities: synth_project_v2::authoring::copy::CopyEntityCount::new(4096),
        copy_choices: synth_project_v2::authoring::copy::CopyChoiceCount::new(4096),
    }
}
fn recording_limits() -> RecordingLimits {
    RecordingLimits {
        rows: CaptureRowCount::new(2),
        total_bytes: RecordingBytes::new(18_000_000),
        projection_notes: RecordedNoteCount::new(64),
        projection_bytes: RecordingBytes::new(16384),
        receipt_bytes: RecordingBytes::new(32768),
        pinned_bytes: RecordingBytes::new(1_000_000),
        preparation_bytes: RecordingBytes::new(4_000_000),
    }
}
fn setup() -> (
    ProjectFileRoot<FileBackend>,
    SaveSessionId,
    RecordingOwner<ManagedNativeProgram, NativeBackend>,
    RuntimeStorage,
) {
    setup_with_control(NativeFailureControl::Disabled)
}
fn setup_with_control(
    control: NativeFailureControl,
) -> (
    ProjectFileRoot<FileBackend>,
    SaveSessionId,
    RecordingOwner<ManagedNativeProgram, NativeBackend>,
    RuntimeStorage,
) {
    setup_with_receipt(control, SnapshotStorageBytes::new(1_000_000))
}
fn setup_with_receipt(
    control: NativeFailureControl,
    receipt_storage: SnapshotStorageBytes,
) -> (
    ProjectFileRoot<FileBackend>,
    SaveSessionId,
    RecordingOwner<ManagedNativeProgram, NativeBackend>,
    RuntimeStorage,
) {
    let (mut candidate, assets) = fixture();
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(960));
    let synth_project_v2::timeline::Placement::Pattern(placed) = &mut candidate.placements[0]
    else {
        panic!("pattern fixture")
    };
    placed.loop_mode = synth_project_v2::timeline::LoopMode::Clip;
    let path = SavePath::try_from(
        std::env::current_dir()
            .unwrap()
            .join("__managed_open_fixture/native.ptz.zip"),
    )
    .unwrap();
    let other = SavePath::try_from(
        std::env::current_dir()
            .unwrap()
            .join("__managed_open_fixture/other.ptz.zip"),
    )
    .unwrap();
    let backend = FileBackend::with_native(path, candidate, assets).with_copy(other);
    let mut root = ProjectFileRoot::new(
        backend,
        SaveLimits {
            sessions: SaveSessionCount::new(2),
            queued_per_session: SaveQueueCount::new(2),
            recovery_slots: RecoverySlotCount::new(2),
            recovery_inspections: RecoverySlotCount::new(2),
            storage: SnapshotStorageBytes::new(64_000_000),
            capture_storage: SnapshotStorageBytes::new(16_000_000),
            receipt_storage,
        },
        FileOpenLimits {
            instances: OpenInstanceCount::new(16),
            pending: PendingProjectOpenCount::new(2),
            captured_namespaces: CapturedNamespaceCount::new(2),
        },
    )
    .unwrap();
    let path = SavePath::try_from(
        std::env::current_dir()
            .unwrap()
            .join("__managed_open_fixture/native.ptz.zip"),
    )
    .unwrap();
    let (session, application) = root.open_native(path, application_limits()).unwrap();
    let storage = ledger(500_000_000);
    let mut backend =
        NativeBackend::new(storage.clone(), configuration(MixPolicy::FloatHeadroom)).unwrap();
    backend.failure_control = control;
    let mut owner = owner_from_backend(application, backend);
    assert!(matches!(
        owner.compile_runtime().unwrap(),
        Some(CompilationCompletion::Prepared)
    ));
    assert!(owner.prepare_runtime_activation().unwrap());
    let mut output = [0.0; 512];
    owner
        .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap())
        .unwrap();
    assert!(output.iter().any(|sample| *sample != 0.0));
    assert!(matches!(
        owner.collect_runtime().unwrap().activation,
        RuntimeCollectionStatus::Applied(RuntimeQualification::Qualified)
    ));
    (root, session, owner, storage)
}
fn source() -> Arc<SourceCapture> {
    let (mut source, _) = source_fixture::focus_case("1.1", 0);
    // Valid authored amplifier data intentionally outside this dev compiler.
    source["instruments"][0]["patch"]["modules"][1]["parameters"]["level"] = serde_json::json!(0.5);
    Arc::new(
        SourceCapture::plain(
            source.to_string().as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(100_000),
                pointers: JsonPointerBytes::new(5_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn stage(
    root: &mut ProjectFileRoot<FileBackend>,
    session: &SaveSessionId,
    incumbent: &RecordingOwner<ManagedNativeProgram, NativeBackend>,
    source: Arc<SourceCapture>,
) -> StagedImportApplication<ManagedNativeProgram> {
    let job = root
        .begin_import(
            session,
            incumbent.application(),
            replacement::intent(incumbent),
            source,
            &[],
        )
        .unwrap();
    let converted = job
        .convert(
            Arc::new(Catalogue::builtin().unwrap()),
            conversion_limits::limits(),
        )
        .unwrap();
    root.stage_import(converted, incumbent.application(), application_limits())
        .unwrap()
}
fn prepare(
    root: &mut ProjectFileRoot<FileBackend>,
    session: &SaveSessionId,
    incumbent: &RecordingOwner<ManagedNativeProgram, NativeBackend>,
    source: Arc<SourceCapture>,
) -> (
    PreparedImportRecording<ManagedNativeProgram, NativeBackend>,
    RuntimeStorage,
) {
    let staged = stage(root, session, incumbent, source);
    let storage = ledger(600_000_000);
    let backend =
        NativeBackend::new(storage.clone(), configuration(MixPolicy::FloatHeadroom)).unwrap();
    let mut prepared = root
        .prepare_import_recording(
            staged,
            incumbent,
            backend,
            recording_limits(),
            ProjectOverlapBytes::new(1_134_000_000),
        )
        .unwrap();
    assert!(matches!(
        prepared.compile_runtime().unwrap(),
        Some(CompilationCompletion::Failed)
    ));
    prepared
        .inspection()
        .report()
        .verify_candidate(prepared.read().snapshot().document())
        .unwrap();
    (prepared, storage)
}
fn release(
    mut owner: RecordingOwner<ManagedNativeProgram, NativeBackend>,
) -> (ApplicationService<ManagedNativeProgram>, NativeBackend) {
    if !owner.read().runtime().is_ended() && !owner.runtime_backend_status().ending {
        owner.request_runtime_end().unwrap();
    }
    for _ in 0..16 {
        if owner.read().runtime().is_ended() {
            break;
        }
        let progress = owner.collect_runtime().unwrap();
        assert!(!matches!(progress.end, RuntimeEndProgress::Refused(_)));
        assert!(matches!(
            progress.activation,
            RuntimeCollectionStatus::Pending
                | RuntimeCollectionStatus::Refused
                | RuntimeCollectionStatus::Applied(RuntimeQualification::Qualified)
        ));
        if owner.read().runtime().is_ended() {
            break;
        }
        let mut output = [0.0; 512];
        let receipt = owner
            .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap());
        assert!(receipt.is_ok() || matches!(receipt, Err(NativeRenderError::Inactive)));
    }
    match owner.close() {
        RecordingClose::Closed {
            application,
            backend,
        } => (application, backend),
        RecordingClose::Retained(_) => panic!("actual close must finish"),
    }
}
fn close(
    owner: RecordingOwner<ManagedNativeProgram, NativeBackend>,
) -> ApplicationService<ManagedNativeProgram> {
    release(owner).0
}

#[test]
fn managed_import_converts_private_job_retires_old_audio_and_commits_session_evidence_without_allocation()
 {
    let (mut root, old_session, incumbent, old_storage) = setup();
    let previous = incumbent.read().snapshot().revision().instance();
    let captured = source();
    let (prepared, new_storage) =
        prepare(&mut root, &old_session, &incumbent, Arc::clone(&captured));
    let namespace = prepared.namespace();
    let sibling = root
        .begin_import(
            &old_session,
            incumbent.application(),
            replacement::intent(&incumbent),
            Arc::clone(&captured),
            &[],
        )
        .unwrap();
    assert_eq!(root.registered_instance_count().get(), 2);
    let mut inspections =
        ImportInspectionRegistry::with_capacity(SaveSessionCount::new(4)).unwrap();
    let guard = root
        .prepare_import_replacement(&mut inspections, incumbent, prepared)
        .unwrap();
    let ImportReplacementProgress::Pending { mut prepared, .. } = guard.try_finish() else {
        panic!("retirement cannot be skipped")
    };
    prepared.request_runtime_end().unwrap();
    for _ in 0..16 {
        let progress = prepared.collect_runtime().unwrap();
        assert!(!matches!(progress.end, RuntimeEndProgress::Refused(_)));
        assert!(matches!(
            progress.activation,
            RuntimeCollectionStatus::Pending
                | RuntimeCollectionStatus::Refused
                | RuntimeCollectionStatus::Applied(RuntimeQualification::Qualified)
        ));
        if prepared.read().runtime().is_ended() {
            break;
        }
        let mut output = [0.0; 512];
        prepared
            .render_incumbent(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap())
            .unwrap();
    }
    let ImportReplacementProgress::Ready(ready) = prepared.try_finish() else {
        panic!("actual old closure required")
    };
    assert!(old_storage.snapshot().programs_released());
    let mut result = None;
    let measured = allocation_counter::measure(|| result = Some(ready.commit()));
    assert_eq!(measured.count_total, 0);
    let mut result = result.unwrap();
    assert_eq!(
        result
            .replacement
            .current
            .read()
            .snapshot()
            .document()
            .data()
            .allocation
            .namespace(),
        namespace
    );
    assert_eq!(result.previous, previous);
    assert_ne!(result.opened, previous);
    assert_eq!(
        result.opened,
        result
            .replacement
            .current
            .read()
            .snapshot()
            .revision()
            .instance()
    );
    assert_eq!(
        result
            .replacement
            .current
            .read()
            .snapshot()
            .revision()
            .ordinal()
            .as_u64(),
        0
    );
    assert!(
        result
            .replacement
            .current
            .application()
            .history()
            .is_empty()
    );
    let session = &result.replacement.session;
    assert!(root.files().active_path(session).unwrap().is_none());
    assert_eq!(
        root.files()
            .observe(session, result.replacement.current.application())
            .unwrap()
            .dirty,
        DirtyState::Unsaved
    );
    assert!(matches!(
        root.files()
            .observe(&old_session, &result.replacement.retired_application),
        Err(SaveError::ExpiredSession)
    ));
    assert!(matches!(
        root.check_import(&sibling, result.replacement.current.application()),
        Err(FileOpenError::ExpiredRequest)
    ));
    let inspection = inspections.get(&root, session).unwrap().unwrap();
    assert!(Arc::ptr_eq(inspection.source(), &captured));
    assert!(Arc::ptr_eq(result.inspection.source(), &captured));
    inspection
        .report()
        .verify_candidate(result.replacement.current.read().snapshot().document())
        .unwrap();
    assert!(matches!(
        root.begin_import_with(
            session,
            result.replacement.current.application(),
            replacement::intent(&result.replacement.current),
            Arc::clone(&captured),
            &[],
            |bytes| {
                bytes.copy_from_slice(namespace.as_bytes());
                Ok(())
            }
        ),
        Err(FileOpenError::Namespace(
            synth_project_v2::authoring::NamespaceGenerationError::CollisionLimit
        ))
    ));
    assert!(
        result
            .replacement
            .current
            .read()
            .runtime()
            .last_failure()
            .is_some()
    );
    let mut silence = [1.0; 512];
    assert!(matches!(
        result
            .replacement
            .current
            .render_runtime(AudioBlockMut::new(&mut silence, 256, ChannelLayout::Stereo).unwrap()),
        Err(NativeRenderError::Inactive)
    ));
    assert!(silence.iter().all(|sample| *sample == 0.0));
    let application = close(result.replacement.current);
    let _closed = root
        .close(session, &application, CloseDisposition::Discard)
        .unwrap();
    assert!(new_storage.snapshot().programs_released());
    assert!(matches!(
        inspections.get(&root, session),
        Err(FileOpenError::File(SaveError::ExpiredSession))
    ));
}
#[test]
fn managed_import_abort_and_cancelled_request_keep_real_incumbent_and_staged_owner_custody() {
    let (mut root, session, incumbent, _) = setup();
    let old_audible = incumbent.read().runtime().audible();
    let (prepared, new_storage) = prepare(&mut root, &session, &incumbent, source());
    let mut inspections =
        ImportInspectionRegistry::with_capacity(SaveSessionCount::new(4)).unwrap();
    let aborted = root
        .prepare_import_replacement(&mut inspections, incumbent, prepared)
        .unwrap()
        .abort();
    assert_eq!(
        aborted.owners.incumbent.read().runtime().audible(),
        old_audible
    );
    assert!(!aborted.owners.incumbent.runtime_backend_status().ending);
    assert_eq!(
        root.files()
            .observe(&session, aborted.owners.incumbent.application())
            .unwrap()
            .dirty,
        DirtyState::Clean
    );
    assert!(inspections.get(&root, &session).unwrap().is_none());
    root.check_import(&aborted.job, aborted.owners.incumbent.application())
        .unwrap();
    root.cancel_import(&aborted.job).unwrap();
    replacement::close_owner(aborted.owners.successor);
    assert!(new_storage.snapshot().programs_released());
    let incumbent = aborted.owners.incumbent;
    let staged = stage(&mut root, &session, &incumbent, source());
    root.cancel_pending_open(staged.reservation()).unwrap();
    let backend =
        NativeBackend::new(ledger(600_000_000), configuration(MixPolicy::FloatHeadroom)).unwrap();
    let refusal = root
        .prepare_import_recording(
            staged,
            &incumbent,
            backend,
            recording_limits(),
            ProjectOverlapBytes::new(1_134_000_000),
        )
        .err()
        .unwrap();
    let ImportRecordingRefusal::Request {
        backend, reason, ..
    } = *refusal
    else {
        panic!("cancelled request must refuse before construction")
    };
    assert!(matches!(reason, FileOpenError::ExpiredRequest));
    assert!(backend.status.binding.is_none());
    assert_eq!(incumbent.read().runtime().audible(), old_audible);
    assert!(!incumbent.runtime_backend_status().ending);
    let application = close(incumbent);
    let _closed = root
        .close(&session, &application, CloseDisposition::Clean)
        .unwrap();
}

#[test]
fn managed_import_handoff_refuses_a_reconstructed_incumbent_with_the_same_document_and_ledger() {
    let (mut root, session, incumbent, old_storage) = setup();
    let original = incumbent.read().snapshot().revision();
    let (prepared, new_storage) = prepare(&mut root, &session, &incumbent, source());
    let (application, backend) = release(incumbent);
    assert_eq!(application.read().snapshot().revision(), original);
    assert!(old_storage.snapshot().programs_released());
    let reconstructed = owner_from_backend(application, backend);
    root.check_pending_open(prepared.reservation(), reconstructed.application())
        .unwrap();
    let mut inspections =
        ImportInspectionRegistry::with_capacity(SaveSessionCount::new(4)).unwrap();
    let refused = root
        .prepare_import_replacement(&mut inspections, reconstructed, prepared)
        .err()
        .unwrap();
    let ImportReplacementRefusal::Request {
        incumbent,
        successor,
        reason,
    } = *refused
    else {
        panic!("incumbent proof must refuse before managed retirement")
    };
    assert!(matches!(
        reason,
        ImportReplacementError::Recording(RecordingError::Intent(
            "incumbent changed after project overlap admission"
        ))
    ));
    assert_eq!(incumbent.read().snapshot().revision(), original);
    let aborted = successor.abort();
    root.cancel_import(&aborted.job).unwrap();
    replacement::close_owner(aborted.owner);
    assert!(new_storage.snapshot().programs_released());
    let application = close(incumbent);
    let _closed = root
        .close(&session, &application, CloseDisposition::Clean)
        .unwrap();
}

#[test]
fn managed_import_handoff_rejects_either_ledger_swapped_after_admission_without_ending_old_audio() {
    for old_swapped in [false, true] {
        let mode = if old_swapped {
            NativeFailureControl::ProjectLedgerSwapOnRecompile
        } else {
            NativeFailureControl::Disabled
        };
        let (mut root, session, mut incumbent, old_storage) = setup_with_control(mode);
        let old_audible = incumbent.read().runtime().audible();
        let staged = stage(&mut root, &session, &incumbent, source());
        let new_storage = ledger(600_000_000);
        let mut backend =
            NativeBackend::new(new_storage.clone(), configuration(MixPolicy::FloatHeadroom))
                .unwrap();
        if !old_swapped {
            backend.failure_control = NativeFailureControl::ProjectLedgerSwapOnCompile;
        }
        let mut prepared = root
            .prepare_import_recording(
                staged,
                &incumbent,
                backend,
                recording_limits(),
                ProjectOverlapBytes::new(1_134_000_000),
            )
            .unwrap();
        assert!(matches!(
            prepared.compile_runtime().unwrap(),
            Some(CompilationCompletion::Failed)
        ));
        if old_swapped {
            incumbent.request_runtime_plan().unwrap();
            assert!(matches!(
                incumbent.compile_runtime().unwrap(),
                Some(CompilationCompletion::Prepared)
            ));
        }
        root.check_pending_open(prepared.reservation(), incumbent.application())
            .unwrap();
        let mut inspections =
            ImportInspectionRegistry::with_capacity(SaveSessionCount::new(4)).unwrap();
        let refused = root
            .prepare_import_replacement(&mut inspections, incumbent, prepared)
            .err()
            .unwrap();
        let ImportReplacementRefusal::Request {
            mut incumbent,
            successor,
            reason,
        } = *refused
        else {
            panic!("ledger identity must refuse before managed retirement")
        };
        let expected = if old_swapped {
            "incumbent changed its admitted runtime ledger"
        } else {
            "successor changed its admitted runtime ledger"
        };
        assert!(
            matches!(reason, ImportReplacementError::Recording(RecordingError::Intent(actual)) if actual == expected)
        );
        assert_eq!(incumbent.read().runtime().audible(), old_audible);
        assert!(!incumbent.runtime_backend_status().ending);
        let mut output = [0.0; 512];
        incumbent
            .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap())
            .unwrap();
        assert!(output.iter().any(|sample| *sample != 0.0));
        let aborted = successor.abort();
        root.cancel_import(&aborted.job).unwrap();
        replacement::close_owner(aborted.owner);
        assert!(new_storage.snapshot().programs_released());
        let application = close(incumbent);
        assert!(old_storage.snapshot().programs_released());
        let _closed = root
            .close(&session, &application, CloseDisposition::Clean)
            .unwrap();
    }
}

type NativeGuard<'a> = PreparedNativeReplacement<
    'a,
    FileBackend,
    ManagedNativeProgram,
    NativeBackend,
    ManagedNativeProgram,
    NativeBackend,
>;
type NativeReady<'a> = ReadyNativeReplacement<
    'a,
    FileBackend,
    ManagedNativeProgram,
    NativeBackend,
    ManagedNativeProgram,
    NativeBackend,
>;
fn native_path(name: &str) -> SavePath {
    SavePath::try_from(
        std::env::current_dir()
            .unwrap()
            .join("__managed_open_fixture")
            .join(name),
    )
    .unwrap()
}
fn native_request(
    session: &SaveSessionId,
    incumbent: &RecordingOwner<ManagedNativeProgram, NativeBackend>,
) -> NativeOpenIntent {
    NativeOpenIntent {
        session: session.clone(),
        path: native_path("native.ptz.zip"),
        replacement: replacement::intent(incumbent),
    }
}
fn replacement_limits() -> ProjectReplacementLimits {
    ProjectReplacementLimits {
        application: application_limits(),
        recording: recording_limits(),
        overlap: ProjectOverlapBytes::new(1_134_000_000),
    }
}
fn retire_native(guard: NativeGuard<'_>) -> NativeReady<'_> {
    let NativeReplacementProgress::Pending { mut prepared, .. } = guard.try_finish() else {
        panic!("old runtime must actually close first")
    };
    prepared.request_runtime_end().unwrap();
    for _ in 0..16 {
        let progress = prepared.collect_runtime().unwrap();
        assert!(!matches!(progress.end, RuntimeEndProgress::Refused(_)));
        assert!(matches!(
            progress.activation,
            RuntimeCollectionStatus::Pending
                | RuntimeCollectionStatus::Refused
                | RuntimeCollectionStatus::Applied(RuntimeQualification::Qualified)
        ));
        if prepared.read().runtime().is_ended() {
            break;
        }
        let mut output = [0.0; 512];
        let receipt = prepared
            .render_incumbent(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap());
        assert!(receipt.is_ok() || matches!(receipt, Err(NativeRenderError::Inactive)));
    }
    match prepared.try_finish() {
        NativeReplacementProgress::Ready(ready) => ready,
        NativeReplacementProgress::Pending { .. } => panic!("actual native closure must complete"),
    }
}
#[test]
fn native_replacement_reverts_own_path_with_fresh_clean_history_and_first_new_activation() {
    let (mut root, session, mut incumbent, old_storage) = setup();
    let original = incumbent.read().snapshot().document().clone();
    let original_revision = incumbent.read().snapshot().revision();
    let pattern = original.data().patterns[0].id;
    let note = original.data().patterns[0].note_order[0];
    let edited = incumbent
        .edit(
            original_revision.expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern,
                note,
                pitch: synth_core_v2::MidiNote::new(72).unwrap(),
            }),
        )
        .unwrap();
    assert_eq!(edited.operation().effect(), OperationEffect::Complete);
    assert_eq!(
        root.files()
            .observe(&session, incumbent.application())
            .unwrap()
            .dirty,
        DirtyState::Dirty
    );
    let sibling = root
        .begin_import(
            &session,
            incumbent.application(),
            replacement::intent(&incumbent),
            source(),
            &[],
        )
        .unwrap();
    let request = native_request(&session, &incumbent);
    let new_storage = ledger(600_000_000);
    let backend =
        NativeBackend::new(new_storage.clone(), configuration(MixPolicy::FloatHeadroom)).unwrap();
    let guard = root
        .prepare_native_replacement(incumbent, backend, request, replacement_limits())
        .unwrap();
    assert_eq!(guard.successor_read().snapshot().document(), &original);
    assert!(guard.successor_read().runtime().installing().is_some());
    assert!(guard.successor_read().runtime().audible().is_none());
    let ready = retire_native(guard);
    assert!(old_storage.snapshot().programs_released());
    let mut result = None;
    let measured = allocation_counter::measure(|| result = Some(ready.commit()));
    assert_eq!(measured.count_total, 0);
    let mut result = result.unwrap();
    assert_eq!(result.previous, original_revision.instance());
    assert_ne!(result.previous, result.opened);
    assert_eq!(
        result
            .replacement
            .current
            .read()
            .snapshot()
            .revision()
            .ordinal()
            .as_u64(),
        0
    );
    assert!(
        result
            .replacement
            .current
            .application()
            .history()
            .is_empty()
    );
    assert_eq!(
        root.files()
            .observe(
                &result.replacement.session,
                result.replacement.current.application()
            )
            .unwrap()
            .dirty,
        DirtyState::Clean
    );
    assert_eq!(
        root.files()
            .active_path(&result.replacement.session)
            .unwrap()
            .unwrap()
            .as_path(),
        native_path("native.ptz.zip").as_path()
    );
    let inspections = ImportInspectionRegistry::with_capacity(SaveSessionCount::new(4)).unwrap();
    assert!(
        inspections
            .get(&root, &result.replacement.session)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        root.check_import(&sibling, result.replacement.current.application()),
        Err(FileOpenError::ExpiredRequest)
    ));
    assert_eq!(root.registered_instance_count().get(), 2);
    let mut output = [0.0; 512];
    result
        .replacement
        .current
        .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap())
        .unwrap();
    assert!(output.iter().any(|sample| *sample != 0.0));
    assert!(matches!(
        result
            .replacement
            .current
            .collect_runtime()
            .unwrap()
            .activation,
        RuntimeCollectionStatus::Applied(RuntimeQualification::Qualified)
    ));
    assert_eq!(
        result.replacement.current.read().runtime().audible(),
        Some(result.replacement.current.read().snapshot().revision())
    );
    let application = close(result.replacement.current);
    let _closed = root
        .close(
            &result.replacement.session,
            &application,
            CloseDisposition::Clean,
        )
        .unwrap();
    assert!(new_storage.snapshot().programs_released());
}
#[test]
fn native_replacement_refusals_keep_old_audio_file_authority_and_instance_capacity() {
    for case in 0..5 {
        let (mut root, session, mut incumbent, _) = setup();
        let old_audible = incumbent.read().runtime().audible();
        let mut request = native_request(&session, &incumbent);
        let mut limits = replacement_limits();
        let mut queued = None;
        if case <= 1 {
            let snapshot = incumbent.read().snapshot().clone();
            let pattern = &snapshot.document().data().patterns[0];
            let changed = incumbent
                .edit(
                    snapshot.revision().expected(),
                    AtomicEdit::single(ProjectOperation::SetNotePitch {
                        pattern: pattern.id,
                        note: pattern.note_order[0],
                        pitch: synth_core_v2::MidiNote::new(72).unwrap(),
                    }),
                )
                .unwrap();
            assert_eq!(changed.operation().effect(), OperationEffect::Complete);
            if case == 0 {
                request.replacement = replacement::intent(&incumbent);
                request.replacement.close = CloseDisposition::Clean;
            }
        } else if case == 2 {
            queued = Some(
                root.request(
                    &session,
                    incumbent.application(),
                    incumbent.read().snapshot().revision().expected(),
                    SaveIntent::Save,
                )
                .unwrap(),
            );
        } else if case == 3 {
            limits.overlap = ProjectOverlapBytes::new(limits.overlap.as_u64() - 1);
        } else {
            request.path = native_path("missing.ptz.zip");
        }
        let backend =
            NativeBackend::new(ledger(600_000_000), configuration(MixPolicy::FloatHeadroom))
                .unwrap();
        let refused = root
            .prepare_native_replacement(incumbent, backend, request, limits)
            .err()
            .unwrap();
        let NativeReplacementRefusal::Before {
            incumbent,
            backend,
            reason,
        } = *refused
        else {
            panic!("ordinary refusal must precede successor binding")
        };
        assert!(matches!(
            (case, reason),
            (0, NativeOpenError::File(SaveError::UnsavedChanges))
                | (1, NativeOpenError::File(SaveError::ReplacementChanged))
                | (2, NativeOpenError::File(SaveError::PendingWrites))
                | (
                    3,
                    NativeOpenError::Recording(RecordingError::Capacity(
                        "project runtime overlap byte grant",
                    )),
                )
                | (4, NativeOpenError::File(SaveError::Backend(_)))
        ));
        assert!(backend.status.binding.is_none());
        assert_eq!(incumbent.read().runtime().audible(), old_audible);
        assert!(!incumbent.runtime_backend_status().ending);
        assert_eq!(root.registered_instance_count().get(), 1);
        assert_eq!(
            root.files()
                .active_path(&session)
                .unwrap()
                .unwrap()
                .as_path(),
            native_path("native.ptz.zip").as_path()
        );
        if let Some(queued) = queued {
            assert_eq!(root.cancel(&queued).unwrap(), queued);
        }
        let application = close(incumbent);
        let _closed = root
            .close(&session, &application, CloseDisposition::Discard)
            .unwrap();
    }
}
#[test]
fn native_replacement_refuses_another_sessions_path_and_abort_preserves_old_binding() {
    let (mut root, session, incumbent, _) = setup();
    let (other, other_app) = root
        .open_native::<ManagedNativeProgram>(native_path("other.ptz.zip"), application_limits())
        .unwrap();
    let mut request = native_request(&session, &incumbent);
    request.path = native_path("other.ptz.zip");
    let backend =
        NativeBackend::new(ledger(600_000_000), configuration(MixPolicy::FloatHeadroom)).unwrap();
    let refused = root
        .prepare_native_replacement(incumbent, backend, request, replacement_limits())
        .err()
        .unwrap();
    let NativeReplacementRefusal::Before {
        incumbent,
        backend,
        reason,
    } = *refused
    else {
        panic!("destination ownership refuses before native binding")
    };
    assert!(matches!(
        reason,
        NativeOpenError::File(SaveError::DestinationOwned)
    ));
    assert!(backend.status.binding.is_none());
    assert_eq!(root.registered_instance_count().get(), 2);
    let request = native_request(&session, &incumbent);
    let guard = root
        .prepare_native_replacement(incumbent, backend, request, replacement_limits())
        .unwrap();
    let old_audible = guard.read().runtime().audible();
    let owners = guard.abort();
    assert_eq!(owners.incumbent.read().runtime().audible(), old_audible);
    assert!(!owners.incumbent.runtime_backend_status().ending);
    assert_eq!(
        root.files()
            .observe(&session, owners.incumbent.application())
            .unwrap()
            .dirty,
        DirtyState::Clean
    );
    assert_eq!(
        root.files().observe(&other, &other_app).unwrap().dirty,
        DirtyState::Clean
    );
    replacement::close_owner(owners.successor);
    let application = close(owners.incumbent);
    let _closed = root
        .close(&session, &application, CloseDisposition::Clean)
        .unwrap();
    let _closed = root
        .close(&other, &other_app, CloseDisposition::Clean)
        .unwrap();
}
#[test]
fn native_replacement_keeps_valid_unsupported_native_file_clean_editable_and_silent() {
    let (mut candidate, assets) = fixture();
    let node = candidate.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|node| {
            matches!(
                node.definition,
                synth_project_v2::graph::NodeDefinition::Amplifier(_)
            )
        })
        .unwrap();
    let synth_project_v2::graph::NodeDefinition::Amplifier(amplifier) = &mut node.definition else {
        panic!("amplifier fixture")
    };
    amplifier.level = serde_json::from_str("0.5").unwrap();
    let backend = FileBackend::with_native(native_path("native.ptz.zip"), candidate, assets);
    let mut root = ProjectFileRoot::new(
        backend,
        SaveLimits {
            sessions: SaveSessionCount::new(2),
            queued_per_session: SaveQueueCount::new(2),
            recovery_slots: RecoverySlotCount::new(2),
            recovery_inspections: RecoverySlotCount::new(2),
            storage: SnapshotStorageBytes::new(64_000_000),
            capture_storage: SnapshotStorageBytes::new(16_000_000),
            receipt_storage: SnapshotStorageBytes::new(1_000_000),
        },
        FileOpenLimits {
            instances: OpenInstanceCount::new(8),
            pending: PendingProjectOpenCount::new(1),
            captured_namespaces: CapturedNamespaceCount::new(2),
        },
    )
    .unwrap();
    let (session, application) = root
        .create_initial::<ManagedNativeProgram>(application_limits())
        .unwrap();
    let incumbent = owner(application, ledger(500_000_000), MixPolicy::FloatHeadroom);
    let request = native_request(&session, &incumbent);
    let backend =
        NativeBackend::new(ledger(600_000_000), configuration(MixPolicy::FloatHeadroom)).unwrap();
    let guard = root
        .prepare_native_replacement(incumbent, backend, request, replacement_limits())
        .unwrap();
    assert!(guard.successor_read().runtime().last_failure().is_some());
    let mut result = retire_native(guard).commit();
    assert_eq!(
        root.files()
            .observe(
                &result.replacement.session,
                result.replacement.current.application()
            )
            .unwrap()
            .dirty,
        DirtyState::Clean
    );
    let mut output = [1.0; 512];
    assert!(matches!(
        result
            .replacement
            .current
            .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap()),
        Err(NativeRenderError::Inactive)
    ));
    assert!(output.iter().all(|sample| *sample == 0.0));
    assert_editing_only_edit(
        &mut root,
        &result.replacement.session,
        &mut result.replacement.current,
    );
    let application = close(result.replacement.current);
    let _closed = root
        .close(
            &result.replacement.session,
            &application,
            CloseDisposition::Discard,
        )
        .unwrap();
}

#[test]
fn native_replacement_keeps_actual_admission_refusal_editable_and_clean_without_old_audio() {
    let (mut root, session, incumbent, old_storage) = setup();
    let request = native_request(&session, &incumbent);
    let storage = ledger(600_000_000);
    let mut backend =
        NativeBackend::new(storage.clone(), configuration(MixPolicy::FloatHeadroom)).unwrap();
    backend.failure_control = NativeFailureControl::ProjectAdmissionRefused;
    let guard = root
        .prepare_native_replacement(incumbent, backend, request, replacement_limits())
        .unwrap();
    let read = guard.successor_read();
    assert!(
        read.runtime()
            .last_failure()
            .unwrap()
            .diagnostics()
            .iter()
            .any(|row| row.code == RuntimeDiagnosticCode::AdmissionRefused)
    );
    assert!(
        [
            read.runtime().compiling(),
            read.runtime().prepared(),
            read.runtime().installing(),
            read.runtime().audible()
        ]
        .iter()
        .all(Option::is_none)
    );
    let mut result = retire_native(guard).commit();
    assert!(old_storage.snapshot().programs_released());
    assert_eq!(
        root.files()
            .observe(
                &result.replacement.session,
                result.replacement.current.application()
            )
            .unwrap()
            .dirty,
        DirtyState::Clean
    );
    let mut output = [1.0; 512];
    assert!(matches!(
        result
            .replacement
            .current
            .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap()),
        Err(NativeRenderError::Inactive)
    ));
    assert!(output.iter().all(|sample| *sample == 0.0));
    assert_editing_only_edit(
        &mut root,
        &result.replacement.session,
        &mut result.replacement.current,
    );
    let application = close(result.replacement.current);
    let _closed = root
        .close(
            &result.replacement.session,
            &application,
            CloseDisposition::Discard,
        )
        .unwrap();
    assert!(storage.snapshot().programs_released());
}

fn assert_editing_only_edit(
    root: &mut ProjectFileRoot<FileBackend>,
    session: &SaveSessionId,
    current: &mut RecordingOwner<ManagedNativeProgram, NativeBackend>,
) {
    let snapshot = current.read().snapshot().clone();
    let pattern = &snapshot.document().data().patterns[0];
    let changed = current
        .edit(
            snapshot.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern: pattern.id,
                note: pattern.note_order[0],
                pitch: synth_core_v2::MidiNote::new(72).unwrap(),
            }),
        )
        .unwrap();
    assert_eq!(changed.operation().effect(), OperationEffect::Complete);
    assert_ne!(current.read().snapshot().revision(), snapshot.revision());
    assert_eq!(
        root.files()
            .observe(session, current.application())
            .unwrap()
            .dirty,
        DirtyState::Dirty
    );
    assert!(current.read().runtime().audible().is_none());
}

#[test]
fn native_replacement_runtime_quote_refusals_open_clean_editable_and_silent() {
    for activation in [false, true] {
        let (mut root, session, incumbent, old_storage) = setup();
        let old_audible = incumbent.read().runtime().audible().unwrap();
        let request = native_request(&session, &incumbent);
        let mut configuration = configuration(MixPolicy::FloatHeadroom);
        let budget = if activation {
            // Actual native queue backing is quoted before it can allocate.
            // Compilation does not use this activation-only queue ceiling.
            configuration.transfers.session.commands =
                SessionCommandCapacity::new(16_000_000).unwrap();
            600_000_000
        } else {
            // Mandatory diagnostic backing fits exactly; compiler backing does
            // not. This is a runtime admission failure, not a diagnostic error.
            RuntimeDiagnosticBuffer::storage_bytes(configuration.text)
                .unwrap()
                .as_u64()
                + u64::try_from(size_of::<RuntimeDiagnosticReservation>()).unwrap()
        };
        let storage = ledger(budget);
        let backend = NativeBackend::new(storage.clone(), configuration).unwrap();
        let mut guard = root
            .prepare_native_replacement(incumbent, backend, request, replacement_limits())
            .unwrap();
        assert_eq!(guard.read().runtime().audible(), Some(old_audible));
        let mut old_output = [0.0; 512];
        guard
            .render_incumbent(
                AudioBlockMut::new(&mut old_output, 256, ChannelLayout::Stereo).unwrap(),
            )
            .unwrap();
        assert!(old_output.iter().any(|sample| *sample != 0.0));
        let read = guard.successor_read();
        let failure = read.runtime().last_failure().unwrap();
        assert_eq!(failure.revision(), read.snapshot().revision());
        assert_eq!(failure.session(), read.runtime().session());
        assert!(failure.diagnostics().iter().any(|row| {
            row.code == RuntimeDiagnosticCode::AdmissionRefused
                && row.message.contains("exceeds available")
        }));
        assert!(
            [
                read.runtime().compiling(),
                read.runtime().prepared(),
                read.runtime().installing(),
                read.runtime().audible(),
            ]
            .iter()
            .all(Option::is_none)
        );
        assert!(storage.snapshot().programs_released());
        assert!(storage.snapshot().diagnostic_loans.get() > 0);
        drop(read);
        let mut result = retire_native(guard).commit();
        assert!(old_storage.snapshot().programs_released());
        assert_eq!(
            root.files()
                .observe(
                    &result.replacement.session,
                    result.replacement.current.application(),
                )
                .unwrap()
                .dirty,
            DirtyState::Clean
        );
        let mut output = [1.0; 512];
        assert!(matches!(
            result.replacement.current.render_runtime(
                AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap()
            ),
            Err(NativeRenderError::Inactive)
        ));
        assert!(output.iter().all(|sample| *sample == 0.0));
        assert_editing_only_edit(
            &mut root,
            &result.replacement.session,
            &mut result.replacement.current,
        );
        let application = close(result.replacement.current);
        let _closed = root
            .close(
                &result.replacement.session,
                &application,
                CloseDisposition::Discard,
            )
            .unwrap();
        drop(application);
        assert!(storage.snapshot().is_empty());
    }
}

#[test]
fn native_replacement_discards_prior_import_inspection_only_after_actual_native_commit() {
    let (mut root, old_session, incumbent, _) = setup();
    let captured = source();
    let (prepared, _) = prepare(&mut root, &old_session, &incumbent, Arc::clone(&captured));
    let mut inspections =
        ImportInspectionRegistry::with_capacity(SaveSessionCount::new(1)).unwrap();
    let mut guard = root
        .prepare_import_replacement(&mut inspections, incumbent, prepared)
        .unwrap();
    guard.request_runtime_end().unwrap();
    for _ in 0..16 {
        let progress = guard.collect_runtime().unwrap();
        assert!(!matches!(progress.end, RuntimeEndProgress::Refused(_)));
        assert!(matches!(
            progress.activation,
            RuntimeCollectionStatus::Pending
                | RuntimeCollectionStatus::Refused
                | RuntimeCollectionStatus::Applied(RuntimeQualification::Qualified)
        ));
        if guard.read().runtime().is_ended() {
            break;
        }
        let mut output = [0.0; 512];
        let receipt = guard
            .render_incumbent(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap());
        assert!(receipt.is_ok() || matches!(receipt, Err(NativeRenderError::Inactive)));
    }
    let ImportReplacementProgress::Ready(ready) = guard.try_finish() else {
        panic!("old native family must close")
    };
    let imported = ready.commit();
    let imported_id = imported.replacement.session;
    assert!(inspections.get(&root, &imported_id).unwrap().is_some());
    let previous = imported.opened;
    let request = native_request(&imported_id, &imported.replacement.current);
    let backend =
        NativeBackend::new(ledger(500_000_000), configuration(MixPolicy::FloatHeadroom)).unwrap();
    let mut limits = replacement_limits();
    limits.recording.total_bytes = RecordingBytes::new(16_000_000);
    let guard = root
        .prepare_native_replacement(imported.replacement.current, backend, request, limits)
        .unwrap();
    let ready = retire_native(guard);
    let mut committed = None;
    let measured = allocation_counter::measure(|| committed = Some(ready.commit()));
    assert_eq!(measured.count_total, 0);
    let native = committed.unwrap();
    assert_eq!(native.previous, previous);
    assert!(
        inspections
            .get(&root, &native.replacement.session)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        inspections.get(&root, &imported_id),
        Err(FileOpenError::File(SaveError::ExpiredSession))
    ));
    assert!(Arc::ptr_eq(imported.inspection.source(), &captured));
    assert_eq!(root.registered_instance_count().get(), 3);
    let application = close(native.replacement.current);
    let _closed = root
        .close(
            &native.replacement.session,
            &application,
            CloseDisposition::Clean,
        )
        .unwrap();
}

#[test]
fn native_replacement_bound_refusals_retain_actual_owner_custody_and_old_saved_authority() {
    for case in 0..4 {
        let receipt = if case == 2 {
            SnapshotStorageBytes::NONE
        } else {
            SnapshotStorageBytes::new(1_000_000)
        };
        let (mut root, session, incumbent, old_storage) =
            setup_with_receipt(NativeFailureControl::Disabled, receipt);
        let old_audible = incumbent.read().runtime().audible();
        let request = native_request(&session, &incumbent);
        let next_storage = ledger(600_000_000);
        let mut backend = NativeBackend::new(
            next_storage.clone(),
            configuration(MixPolicy::FloatHeadroom),
        )
        .unwrap();
        if case == 0 {
            backend.failure_control = NativeFailureControl::ProjectSuccessorProofRefused;
        } else if case == 1 {
            backend.failure_control = NativeFailureControl::ProjectLedgerSwapOnCompile;
        } else if case == 3 {
            backend.limits.pcm_profile =
                synth_project_v2::assets::PcmPreparationProfile::linear_clamped_v1(
                    synth_core_v2::DeviceSampleRate::new(48_000).unwrap(),
                )
                .unwrap();
            assert_ne!(
                backend.limits.pcm_profile,
                sampler_core_bridge::preparation_profile(backend.host).unwrap()
            );
        }
        let refused = root
            .prepare_native_replacement(incumbent, backend, request, replacement_limits())
            .err()
            .unwrap();
        let (mut incumbent, successor) = match (case, *refused) {
            (0, NativeReplacementRefusal::Recorder { incumbent, refusal }) => {
                let ProjectRecordingRefusal::Bound { owner, reason } = *refusal else {
                    panic!("proof refusal retains bound owner")
                };
                assert!(matches!(
                    reason,
                    RecordingError::Backend(BackendError::State(
                        "native successor qualification deliberately refused"
                    ))
                ));
                (incumbent, owner)
            }
            (
                1,
                NativeReplacementRefusal::Prepared {
                    incumbent,
                    successor,
                    reason,
                    superseded,
                },
            ) => {
                assert!(matches!(
                    reason,
                    NativeOpenError::Recording(RecordingError::Intent(
                        "successor changed its admitted runtime ledger"
                    ))
                ));
                assert!(superseded.is_none());
                (incumbent, successor.abort())
            }
            (2, NativeReplacementRefusal::Managed { owners, reason }) => {
                assert!(matches!(
                    reason,
                    ManagedReplacementError::File(SaveError::Capacity)
                ));
                (owners.incumbent, owners.successor)
            }
            (
                3,
                NativeReplacementRefusal::Prepared {
                    incumbent,
                    successor,
                    reason,
                    superseded,
                },
            ) => {
                assert!(matches!(
                    reason,
                    NativeOpenError::Recording(RecordingError::Backend(BackendError::State(
                        "native compiler backing quote refused before compilation"
                    )))
                ));
                assert!(superseded.is_none());
                assert!(successor.read().runtime().queued().is_some());
                assert!(successor.read().runtime().last_failure().is_none());
                (incumbent, successor.abort())
            }
            _ => panic!("wrong native preparation refusal phase"),
        };
        assert_eq!(root.registered_instance_count().get(), 2);
        assert_eq!(incumbent.read().runtime().audible(), old_audible);
        assert!(!incumbent.runtime_backend_status().ending);
        assert_eq!(
            root.files()
                .observe(&session, incumbent.application())
                .unwrap()
                .dirty,
            DirtyState::Clean
        );
        assert_eq!(
            root.files()
                .active_path(&session)
                .unwrap()
                .unwrap()
                .as_path(),
            native_path("native.ptz.zip").as_path()
        );
        let mut output = [0.0; 512];
        incumbent
            .render_runtime(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap())
            .unwrap();
        assert!(output.iter().any(|sample| *sample != 0.0));
        replacement::close_owner(successor);
        assert!(next_storage.snapshot().programs_released());
        let application = close(incumbent);
        assert!(old_storage.snapshot().programs_released());
        if case == 2 {
            assert!(matches!(
                root.close(&session, &application, CloseDisposition::Clean),
                Err(FileOpenError::File(SaveError::Capacity))
            ));
        } else {
            let _closed = root
                .close(&session, &application, CloseDisposition::Clean)
                .unwrap();
        }
    }
}

#[test]
fn native_replacement_transfers_only_the_committed_successors_file_witness() {
    use synth_project_v2::format::PublicationId;
    for commit in [false, true] {
        let (mut root, session, incumbent, _) = setup();
        let previous = PublicationId::from([7; 32]);
        assert_eq!(
            root.files()
                .observe(&session, incumbent.application())
                .unwrap()
                .saved_publication,
            Some(previous)
        );
        let mut request = native_request(&session, &incumbent);
        request.path = native_path("other.ptz.zip");
        let backend =
            NativeBackend::new(ledger(600_000_000), configuration(MixPolicy::FloatHeadroom))
                .unwrap();
        let guard = root
            .prepare_native_replacement(incumbent, backend, request, replacement_limits())
            .unwrap();
        if commit {
            let result = retire_native(guard).commit();
            assert_eq!(
                root.files()
                    .observe(
                        &result.replacement.session,
                        result.replacement.current.application()
                    )
                    .unwrap()
                    .saved_publication,
                Some(PublicationId::from([8; 32]))
            );
            let application = close(result.replacement.current);
            let _closed = root
                .close(
                    &result.replacement.session,
                    &application,
                    CloseDisposition::Clean,
                )
                .unwrap();
        } else {
            let owners = guard.abort();
            assert_eq!(
                root.files()
                    .observe(&session, owners.incumbent.application())
                    .unwrap()
                    .saved_publication,
                Some(previous)
            );
            replacement::close_owner(owners.successor);
            let application = close(owners.incumbent);
            let _closed = root
                .close(&session, &application, CloseDisposition::Clean)
                .unwrap();
        }
    }
}

#[test]
fn inspection_registry_refuses_when_full_before_retirement_and_prunes_or_removes_retired_sessions()
{
    let (mut root, session, incumbent, _) = setup();
    let (prepared, new_storage) = prepare(&mut root, &session, &incumbent, source());
    let mut zero = ImportInspectionRegistry::with_capacity(SaveSessionCount::new(0)).unwrap();
    let refused = root
        .prepare_import_replacement(&mut zero, incumbent, prepared)
        .err()
        .unwrap();
    let ImportReplacementRefusal::Request {
        incumbent,
        successor,
        reason,
    } = *refused
    else {
        panic!("full inspection registry must refuse before managed retirement")
    };
    assert!(matches!(
        reason,
        ImportReplacementError::InspectionCapacity(InspectionRegistryFull)
    ));
    assert!(!incumbent.runtime_backend_status().ending);
    let mut one = ImportInspectionRegistry::with_capacity(SaveSessionCount::new(1)).unwrap();
    let mut guard = root
        .prepare_import_replacement(&mut one, incumbent, successor)
        .unwrap();
    guard.request_runtime_end().unwrap();
    for _ in 0..16 {
        let _ = guard.collect_runtime().unwrap();
        if guard.read().runtime().is_ended() {
            break;
        }
        let mut output = [0.0; 512];
        let _ = guard
            .render_incumbent(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap());
    }
    let ImportReplacementProgress::Ready(ready) = guard.try_finish() else {
        panic!("incumbent must close")
    };
    let committed = ready.commit();
    let imported_session = committed.replacement.session;
    assert!(one.get(&root, &imported_session).unwrap().is_some());
    let application = close(committed.replacement.current);
    let _closed = root
        .close(&imported_session, &application, CloseDisposition::Discard)
        .unwrap();
    assert!(matches!(
        one.get(&root, &imported_session),
        Err(FileOpenError::File(SaveError::ExpiredSession))
    ));
    one.prune(&root);
    assert!(one.remove(&imported_session).is_none());
    assert!(new_storage.snapshot().programs_released());

    // Explicit remove drops stored evidence while the session remains live.
    let (mut root2, session2, incumbent2, _) = setup();
    let (prepared2, new_storage2) = prepare(&mut root2, &session2, &incumbent2, source());
    let mut guard2 = root2
        .prepare_import_replacement(&mut one, incumbent2, prepared2)
        .unwrap();
    guard2.request_runtime_end().unwrap();
    for _ in 0..16 {
        let _ = guard2.collect_runtime().unwrap();
        if guard2.read().runtime().is_ended() {
            break;
        }
        let mut output = [0.0; 512];
        let _ = guard2
            .render_incumbent(AudioBlockMut::new(&mut output, 256, ChannelLayout::Stereo).unwrap());
    }
    let ImportReplacementProgress::Ready(ready2) = guard2.try_finish() else {
        panic!("second incumbent must close")
    };
    let committed2 = ready2.commit();
    let live_session = committed2.replacement.session;
    assert!(one.get(&root2, &live_session).unwrap().is_some());
    assert!(one.remove(&live_session).is_some());
    assert!(one.remove(&live_session).is_none());
    assert!(one.get(&root2, &live_session).unwrap().is_none());
    let application2 = close(committed2.replacement.current);
    let _closed2 = root2
        .close(&live_session, &application2, CloseDisposition::Discard)
        .unwrap();
    assert!(new_storage2.snapshot().programs_released());
}
