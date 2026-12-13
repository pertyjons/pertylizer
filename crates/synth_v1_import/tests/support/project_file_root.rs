//! Cold root/import staging controls. This backend intentionally performs no I/O.
use super::*;
use synth_project_v2::{
    authoring::{
        application::ApplicationService,
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
        revision::OpenInstanceCount,
        save::*,
    },
    snapshot_storage::SnapshotStorageBytes,
};
use synth_v1_import::import_root::*;
#[derive(Debug, thiserror::Error)]
#[error("file I/O is outside this cold staging control")]
struct NoIo;
struct Backend;
impl SaveBackend for Backend {
    type Error = NoIo;
    type RecoveryLine = std::convert::Infallible;
    type RecoveryHead = std::convert::Infallible;
    fn recovery_policy(&self) -> RecoveryPolicy {
        RecoveryPolicy::Disabled
    }
    fn admit_project_path(&mut self, _: &SavePath) -> Result<(), NoIo> {
        Ok(())
    }
    fn offered_recovery(&mut self) -> BackendRecoveryDiscovery<Self> {
        Err(NoIo)
    }
    fn load_project(&mut self, _: &SavePath) -> Result<LoadedProject, NoIo> {
        Err(NoIo)
    }
    fn load_recovery(
        &mut self,
        _: &Self::RecoveryLine,
        _: &Self::RecoveryHead,
        _: RecoveryOpenMode,
    ) -> Result<RecoveryRead<NoIo>, NoIo> {
        Err(NoIo)
    }
    fn normalize_destination(
        &mut self,
        _: &CanonicalCapture,
        _: &SavePath,
    ) -> Result<SavePath, NoIo> {
        Err(NoIo)
    }
    fn same_destination(&mut self, _: &SavePath, _: &SavePath) -> Result<bool, NoIo> {
        Err(NoIo)
    }
    fn write_project(
        &mut self,
        _: &SavePath,
        _: &CanonicalCapture,
        _witness: synth_project_v2::authoring::save::DestinationWitness,
    ) -> Result<ProjectWriteOutcome<NoIo>, NoIo> {
        Err(NoIo)
    }
    fn new_recovery_line(
        &mut self,
        _: synth_project_v2::authoring::save::RecoveryLineSeed,
    ) -> Result<Self::RecoveryLine, NoIo> {
        Err(NoIo)
    }
    fn write_recovery(
        &mut self,
        _: &Self::RecoveryLine,
        _: Option<&Self::RecoveryHead>,
        _: Option<&SavePath>,
        _: Option<synth_project_v2::format::PublicationId>,
        _: &CanonicalCapture,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, NoIo>, NoIo> {
        Err(NoIo)
    }
    fn retire_recovery(
        &mut self,
        _: &Self::RecoveryLine,
        _: &Self::RecoveryHead,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, NoIo>, NoIo> {
        Err(NoIo)
    }
}

fn root() -> ProjectFileRoot<Backend> {
    ProjectFileRoot::new(
        Backend,
        SaveLimits {
            sessions: SaveSessionCount::new(2),
            queued_per_session: SaveQueueCount::new(2),
            recovery_slots: RecoverySlotCount::new(2),
            recovery_inspections: RecoverySlotCount::new(2),
            storage: SnapshotStorageBytes::new(1 << 20),
            capture_storage: SnapshotStorageBytes::new(1 << 20),
            receipt_storage: SnapshotStorageBytes::new(1 << 20),
        },
        FileOpenLimits {
            instances: OpenInstanceCount::new(8),
            pending: PendingProjectOpenCount::new(1),
            captured_namespaces: CapturedNamespaceCount::new(2),
        },
    )
    .unwrap()
}
fn application_limits() -> ApplicationLimits {
    ApplicationLimits {
        operations: OperationCount::new(16),
        document_bytes: DocumentByteCount::new(16 << 20),
        history_units: HistoryUnitCount::new(8),
        history_bytes: HistoryByteCount::new(64 << 20),
        restoration_bytes: HistoryByteCount::new(64 << 20),
        retained_asset_bytes: RetainedAssetByteCount::new(32 << 20),
        preparation_bytes: PreparationByteCount::new(128 << 20),
        copy_entities: CopyEntityCount::new(4096),
        copy_choices: CopyChoiceCount::new(4096),
    }
}
fn intent(app: &ApplicationService<()>) -> ManagedReplacementIntent {
    ManagedReplacementIntent {
        expected: app.read().snapshot().revision().expected(),
        history: app.history_state().unwrap(),
        close: CloseDisposition::Discard,
    }
}
#[test]
fn root_job_converts_its_exact_source_and_namespace_then_stages_without_registering_the_successor()
{
    let mut root = root();
    let (session, incumbent) = root.create_initial::<()>(application_limits()).unwrap();
    let original = incumbent.read().snapshot().revision();
    let source = capture(source_fixture::project());
    let job = root
        .begin_import(
            &session,
            &incumbent,
            intent(&incumbent),
            Arc::clone(&source),
            &[],
        )
        .unwrap();
    let namespace = job.namespace();
    let converted = job
        .convert(Arc::new(Catalogue::builtin().unwrap()), limits())
        .unwrap();
    assert_eq!(root.registered_instance_count().get(), 1);
    assert!(Arc::ptr_eq(converted.job().source(), &source));
    let staged = root
        .stage_import::<_, ()>(converted, &incumbent, application_limits())
        .unwrap();
    assert!(Arc::ptr_eq(staged.source(), &source));
    let read = staged.application().read();
    assert_eq!(
        read.snapshot().document().data().allocation.namespace(),
        namespace
    );
    assert_ne!(read.snapshot().revision().instance(), original.instance());
    assert_eq!(read.snapshot().revision().ordinal().as_u64(), 0);
    assert!(staged.application().history().is_empty());
    staged
        .report()
        .verify_candidate(read.snapshot().document())
        .unwrap();
    assert_eq!(incumbent.read().snapshot().revision(), original);
    assert!(matches!(
        root.files().observe(&session, staged.application()),
        Err(SaveError::ForeignApplication)
    ));
    assert!(root.files().active_path(&session).unwrap().is_none());
    assert_eq!(
        root.files().observe(&session, &incumbent).unwrap().dirty,
        DirtyState::Unsaved
    );
    assert_eq!(root.registered_instance_count().get(), 2);
    root.check_pending_open(staged.reservation(), &incumbent)
        .unwrap();
    root.cancel_pending_open(staged.reservation()).unwrap();
}
#[test]
fn foreign_and_cancelled_converted_jobs_refuse_before_instance_mint_and_return_the_job() {
    let mut first = root();
    let mut foreign = root();
    let (session, incumbent) = first.create_initial::<()>(application_limits()).unwrap();
    let job = first
        .begin_import(
            &session,
            &incumbent,
            intent(&incumbent),
            capture(source_fixture::project()),
            &[],
        )
        .unwrap();
    let converted = job
        .convert(Arc::new(Catalogue::builtin().unwrap()), limits())
        .unwrap();
    let refusal = foreign
        .stage_import::<_, ()>(converted, &incumbent, application_limits())
        .err()
        .unwrap();
    assert!(matches!(refusal.reason, FileOpenError::ExpiredRequest));
    assert_eq!(foreign.registered_instance_count().get(), 0);
    first
        .check_import(refusal.converted.job(), &incumbent)
        .unwrap();
    first.cancel_import(refusal.converted.job()).unwrap();
    let refusal = first
        .stage_import::<_, ()>(refusal.converted, &incumbent, application_limits())
        .err()
        .unwrap();
    assert!(matches!(refusal.reason, FileOpenError::ExpiredRequest));
    assert_eq!(first.registered_instance_count().get(), 1);
}
#[test]
fn conversion_failure_retains_source_and_reservation_until_explicit_cancel() {
    let mut root = root();
    let (session, incumbent) = root.create_initial::<()>(application_limits()).unwrap();
    let source = capture(source_fixture::project());
    let job = root
        .begin_import(
            &session,
            &incumbent,
            intent(&incumbent),
            Arc::clone(&source),
            &[],
        )
        .unwrap();
    let mut small = limits();
    small.census.total = ProjectOwnerCount::new(0);
    let refusal = job
        .convert(Arc::new(Catalogue::builtin().unwrap()), small)
        .err()
        .unwrap();
    assert_eq!(refusal.reason.stage(), ProjectConversionStage::Owners);
    assert!(matches!(
        std::error::Error::source(&refusal.reason)
            .unwrap()
            .downcast_ref::<ProjectCensusError>(),
        Some(ProjectCensusError::Limit(ProjectOwnerKind::Instrument))
    ));
    assert!(Arc::ptr_eq(refusal.job.source(), &source));
    root.check_import(&refusal.job, &incumbent).unwrap();
    assert_eq!(root.registered_instance_count().get(), 1);
    assert!(matches!(
        root.begin_import(
            &session,
            &incumbent,
            intent(&incumbent),
            Arc::clone(&source),
            &[]
        ),
        Err(FileOpenError::Capacity)
    ));
    root.cancel_import(&refusal.job).unwrap();
    let replacement = root
        .begin_import(&session, &incumbent, intent(&incumbent), source, &[])
        .unwrap();
    root.check_import(&replacement, &incumbent).unwrap();
    root.cancel_import(&replacement).unwrap();
}

#[test]
fn post_mint_staging_refusal_keeps_job_reservation_and_never_registers_the_successor() {
    let mut root = root();
    let (session, incumbent) = root.create_initial::<()>(application_limits()).unwrap();
    let job = root
        .begin_import(
            &session,
            &incumbent,
            intent(&incumbent),
            capture(source_fixture::project()),
            &[],
        )
        .unwrap();
    let converted = job
        .convert(Arc::new(Catalogue::builtin().unwrap()), limits())
        .unwrap();
    let mut small = application_limits();
    small.document_bytes = DocumentByteCount::new(0);
    let refusal = root
        .stage_import::<_, ()>(converted, &incumbent, small)
        .err()
        .unwrap();
    assert!(matches!(
        refusal.reason,
        FileOpenError::File(SaveError::Application(
            OperationAdmissionError::InitialDocumentLimit
        ))
    ));
    assert_eq!(root.registered_instance_count().get(), 2);
    root.check_import(refusal.converted.job(), &incumbent)
        .unwrap();
    assert_eq!(
        root.files().observe(&session, &incumbent).unwrap().dirty,
        DirtyState::Unsaved
    );
    let staged = root
        .stage_import::<_, ()>(refusal.converted, &incumbent, application_limits())
        .unwrap();
    assert_eq!(root.registered_instance_count().get(), 3);
    assert!(matches!(
        root.files().observe(&session, staged.application()),
        Err(SaveError::ForeignApplication)
    ));
    root.check_pending_open(staged.reservation(), &incumbent)
        .unwrap();
    root.cancel_pending_open(staged.reservation()).unwrap();
}
