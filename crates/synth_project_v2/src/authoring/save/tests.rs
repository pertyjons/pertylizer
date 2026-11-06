use super::*;
use crate::{
    assets::CanonicalAssets,
    authoring::{
        operations::{
            ApplicationCore, AtomicEdit, HistoryDirection, HistoryUnitCount, OperationEffect,
            ProjectOperation,
        },
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    document::ProjectCandidate,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Debug, thiserror::Error)]
enum TestError {
    #[error("injected I/O failure")]
    Injected,
    #[error("invalid or missing test payload")]
    Payload,
}
#[derive(Default)]
struct MemoryBackend {
    files: BTreeMap<PathBuf, Vec<u8>>,
    recovery_originals: BTreeMap<PathBuf, Option<PathBuf>>,
    aliases: BTreeMap<PathBuf, PathBuf>,
    fail_write: bool,
    fail_cleanup: bool,
    fail_probe: bool,
    normalize: bool,
    offered: Option<PathBuf>,
    writes: Vec<(PathBuf, ProjectRevision, HistoryStateId)>,
    retired: Vec<PathBuf>,
}
impl MemoryBackend {
    fn key(&self, path: &std::path::Path) -> PathBuf {
        self.aliases
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.to_path_buf())
    }
    fn seed(&mut self, path: &SavePath, application: &ApplicationService<()>) {
        self.files.insert(
            path.as_path().to_path_buf(),
            serde_json::to_vec(application.read().snapshot().document()).unwrap(),
        );
    }
    fn decode(&self, path: &std::path::Path) -> Result<ApplicationCore, TestError> {
        let candidate: ProjectCandidate =
            serde_json::from_slice(self.files.get(path).ok_or(TestError::Payload)?)
                .map_err(|_| TestError::Payload)?;
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(candidate, CanonicalAssets::default())
            .map_err(|_| TestError::Payload)?;
        let limits = application_limits();
        ApplicationCore::new(owner, limits).map_err(|_| TestError::Payload)
    }
}
impl SaveBackend for MemoryBackend {
    type Error = TestError;
    fn offered_recovery(&mut self) -> Result<Option<RecoverySlot>, TestError> {
        self.offered
            .clone()
            .map(|p| {
                SavePath::try_from(p)
                    .map(RecoverySlot::new)
                    .map_err(|_| TestError::Payload)
            })
            .transpose()
    }
    fn load_project(&mut self, path: &SavePath) -> Result<ApplicationCore, TestError> {
        self.decode(path.as_path())
    }
    fn load_recovery(
        &mut self,
        slot: &RecoverySlot,
    ) -> Result<(ApplicationCore, Option<SavePath>), TestError> {
        let original = self
            .recovery_originals
            .get(slot.as_path())
            .cloned()
            .flatten()
            .map(SavePath::try_from)
            .transpose()
            .map_err(|_| TestError::Payload)?;
        Ok((self.decode(slot.as_path())?, original))
    }
    fn normalize_destination(
        &mut self,
        _: &CanonicalCapture,
        requested: &SavePath,
    ) -> Result<SavePath, TestError> {
        let mut path = requested.as_path().to_path_buf();
        if self.normalize {
            path.set_extension("test-project");
        }
        SavePath::try_from(path).map_err(|_| TestError::Payload)
    }
    fn same_destination(&mut self, a: &SavePath, b: &SavePath) -> Result<bool, TestError> {
        Ok(self.key(a.as_path()) == self.key(b.as_path()))
    }
    fn write_project(
        &mut self,
        path: &SavePath,
        capture: &CanonicalCapture,
    ) -> Result<(), TestError> {
        if self.fail_write {
            return Err(TestError::Injected);
        }
        self.files.insert(
            path.as_path().to_path_buf(),
            serde_json::to_vec(capture.snapshot().document()).unwrap(),
        );
        self.writes.push((
            path.as_path().to_path_buf(),
            capture.snapshot().revision(),
            capture.history_state(),
        ));
        Ok(())
    }
    fn recovery_slot(&mut self, original: Option<&SavePath>) -> Result<RecoverySlot, TestError> {
        let name = original.map_or_else(
            || "untitled".to_owned(),
            |p| {
                Sha256::digest(p.as_path().as_os_str().as_encoded_bytes())
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect()
            },
        );
        Ok(RecoverySlot::new(path(&format!("recovery/{name}"))))
    }
    fn recovery_exists(&mut self, slot: &RecoverySlot) -> Result<bool, TestError> {
        if self.fail_probe {
            return Err(TestError::Injected);
        }
        Ok(self.files.contains_key(slot.as_path()))
    }
    fn write_recovery(
        &mut self,
        slot: &RecoverySlot,
        original: Option<&SavePath>,
        capture: &CanonicalCapture,
    ) -> Result<(), TestError> {
        if self.fail_write {
            return Err(TestError::Injected);
        }
        self.recovery_originals.insert(
            slot.as_path().to_path_buf(),
            original.map(|p| p.as_path().to_path_buf()),
        );
        self.files.insert(
            slot.as_path().to_path_buf(),
            serde_json::to_vec(capture.snapshot().document()).unwrap(),
        );
        self.writes.push((
            slot.as_path().to_path_buf(),
            capture.snapshot().revision(),
            capture.history_state(),
        ));
        Ok(())
    }
    fn retire_recovery(&mut self, slot: &RecoverySlot) -> Result<(), TestError> {
        self.retired.push(slot.as_path().to_path_buf());
        if self.fail_cleanup {
            return Err(TestError::Injected);
        }
        self.files.remove(slot.as_path());
        Ok(())
    }
}
fn path(name: &str) -> SavePath {
    SavePath::try_from(
        std::env::current_dir()
            .unwrap()
            .join("__save_test")
            .join(name),
    )
    .unwrap()
}
fn limits() -> SaveLimits {
    SaveLimits {
        sessions: SaveSessionCount::new(4),
        queued_per_session: SaveQueueCount::new(8),
        recovery_slots: RecoverySlotCount::new(8),
        storage: SnapshotStorageBytes::new(512 * 1024 * 1024),
        capture_storage: SnapshotStorageBytes::new(256 * 1024 * 1024),
        receipt_storage: SnapshotStorageBytes::new(1_000_000),
    }
}
fn application_limits() -> crate::authoring::operations::ApplicationLimits {
    use crate::authoring::{
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
    };
    ApplicationLimits {
        operations: OperationCount::new(8),
        document_bytes: DocumentByteCount::new(1_000_000),
        history_units: HistoryUnitCount::new(8),
        history_bytes: HistoryByteCount::new(1 << 30),
        restoration_bytes: HistoryByteCount::new(1 << 30),
        retained_asset_bytes: RetainedAssetByteCount::new(32 * 1024 * 1024),
        preparation_bytes: PreparationByteCount::new(128 * 1024 * 1024),
        copy_entities: CopyEntityCount::new(4096),
        copy_choices: CopyChoiceCount::new(4096),
    }
}
fn application() -> ApplicationService<()> {
    ApplicationService::new(crate::authoring::operations::tests::core())
}
fn host() -> SaveHost<MemoryBackend> {
    SaveHost::new(MemoryBackend::default(), limits()).unwrap()
}
fn pitch(application: &mut ApplicationService<()>, value: u8) {
    let snapshot = application.read().snapshot().clone();
    let p = &snapshot.document().data().patterns[0];
    let result = application
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern: p.id,
                note: p.note_order[0],
                pitch: synth_core::MidiNote::from(value),
            }),
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
}
fn travel(application: &mut ApplicationService<()>, direction: HistoryDirection) {
    let prepared = application
        .prepare_history(
            application.read().snapshot().revision().expected(),
            direction,
        )
        .unwrap();
    let super::super::application::ApplicationReservation::Ready(reserved) =
        application.reserve(prepared)
    else {
        panic!("history ready")
    };
    assert_eq!(
        reserved.publish().schedule().operation().effect(),
        OperationEffect::Complete
    );
}
fn request(
    host: &mut SaveHost<MemoryBackend>,
    session: &SaveSessionId,
    application: &ApplicationService<()>,
    intent: SaveIntent,
) -> SaveRequestId {
    host.request(
        session,
        application,
        application.read().snapshot().revision().expected(),
        intent,
    )
    .unwrap()
}
fn publish(
    host: &mut SaveHost<MemoryBackend>,
    session: &SaveSessionId,
) -> SavePublication<TestError> {
    host.publish_next(session).unwrap().unwrap()
}
fn initial_save(
    host: &mut SaveHost<MemoryBackend>,
    session: &SaveSessionId,
    application: &ApplicationService<()>,
    target: &str,
) {
    let _id = request(host, session, application, SaveIntent::SaveAs(path(target)));
    let result = publish(host, session);
    assert_eq!(result.kind, SavePublicationKind::Manual);
    assert_eq!(
        host.observe(session, application).unwrap().dirty,
        DirtyState::Clean
    );
}

#[test]
fn saved_marker_tracks_captured_identity_through_edits_undo_redo_branch_and_trim() {
    let mut host = host();
    let mut application = application();
    let session = host.register_new(&application).unwrap();
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Unsaved
    );
    let original = application.read().snapshot().clone();
    let id = request(
        &mut host,
        &session,
        &application,
        SaveIntent::SaveAs(path("first")),
    );
    pitch(&mut application, 62);
    assert_eq!(
        host.queued_capture(&id).unwrap().snapshot().document(),
        original.document()
    );
    let result = publish(&mut host, &session);
    assert_eq!(result.revision, original.revision());
    assert_eq!(
        host.backend.files[&path("first").as_path().to_path_buf()],
        serde_json::to_vec(original.document()).unwrap()
    );
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Dirty
    );
    travel(&mut application, HistoryDirection::Undo);
    assert_ne!(
        application.read().snapshot().revision(),
        original.revision()
    );
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Clean
    );
    travel(&mut application, HistoryDirection::Redo);
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Dirty
    );
    let _id = request(&mut host, &session, &application, SaveIntent::Save);
    let _publication = publish(&mut host, &session);
    let saved = host.observe(&session, &application).unwrap().saved_state;
    travel(&mut application, HistoryDirection::Undo);
    pitch(&mut application, 64);
    assert_ne!(Some(application.history_state().unwrap()), saved);
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Dirty
    );
    let _trim = application.trim_history(HistoryUnitCount::new(1)).unwrap();
    assert_eq!(
        host.observe(&session, &application).unwrap().saved_state,
        saved
    );
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Dirty
    );
}

#[test]
fn save_as_then_save_resolves_the_new_path_and_failed_saves_keep_path_marker_and_file() {
    let mut host = host();
    let mut application = application();
    let session = host.register_new(&application).unwrap();
    initial_save(&mut host, &session, &application, "old");
    let old_bytes = host.backend.files[&path("old").as_path().to_path_buf()].clone();
    let first = request(
        &mut host,
        &session,
        &application,
        SaveIntent::SaveAs(path("new")),
    );
    pitch(&mut application, 62);
    let second = request(&mut host, &session, &application, SaveIntent::Save);
    assert_eq!(publish(&mut host, &session).request, first);
    assert_eq!(
        host.observe(&session, &application).unwrap().dirty,
        DirtyState::Dirty
    );
    assert_eq!(publish(&mut host, &session).request, second);
    assert_eq!(
        host.active_path(&session).unwrap().unwrap().as_path(),
        path("new").as_path()
    );
    assert_eq!(
        host.backend.files[&path("old").as_path().to_path_buf()],
        old_bytes
    );
    let saved = host.observe(&session, &application).unwrap().saved_state;
    let new_bytes = host.backend.files[&path("new").as_path().to_path_buf()].clone();
    pitch(&mut application, 63);
    host.backend.fail_write = true;
    let failed = request(
        &mut host,
        &session,
        &application,
        SaveIntent::SaveAs(path("failed")),
    );
    let failure = host.publish_next(&session).unwrap_err();
    assert_eq!(failure.request, Some(failed));
    assert!(matches!(
        failure.cause,
        SaveError::Backend(TestError::Injected)
    ));
    assert_eq!(
        host.observe(&session, &application).unwrap().saved_state,
        saved
    );
    assert_eq!(
        host.active_path(&session).unwrap().unwrap().as_path(),
        path("new").as_path()
    );
    assert_eq!(
        host.backend.files[&path("new").as_path().to_path_buf()],
        new_bytes
    );
    assert!(!host.backend.files.contains_key(path("failed").as_path()));
    assert!(host.publish_next(&session).unwrap().is_none());
}

#[test]
fn export_copy_refuses_every_live_active_alias_and_changes_no_marker() {
    let mut host = host();
    let a = application();
    let session = host.register_new(&a).unwrap();
    initial_save(&mut host, &session, &a, "a");
    host.backend.aliases.insert(
        path("alias").as_path().to_path_buf(),
        path("a").as_path().to_path_buf(),
    );
    let _id = request(
        &mut host,
        &session,
        &a,
        SaveIntent::ExportCopy(path("alias")),
    );
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::ActiveExportDestination
    ));
    let seed = application();
    host.backend.seed(&path("b"), &seed);
    let (second, b) = host.open_saved::<()>(path("b")).unwrap();
    let _id = request(&mut host, &session, &a, SaveIntent::ExportCopy(path("b")));
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::ActiveExportDestination
    ));
    let _id = request(&mut host, &session, &a, SaveIntent::SaveAs(path("b")));
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::DestinationOwned
    ));
    let before = host.observe(&session, &a).unwrap().saved_state;
    let _id = request(
        &mut host,
        &session,
        &a,
        SaveIntent::ExportCopy(path("copy")),
    );
    assert_eq!(
        publish(&mut host, &session).kind,
        SavePublicationKind::ExportCopy
    );
    assert_eq!(host.observe(&session, &a).unwrap().saved_state, before);
    assert_eq!(host.observe(&second, &b).unwrap().dirty, DirtyState::Clean);
}

#[test]
fn queued_work_and_private_lifetimes_fence_close_reopen_cancel_and_foreign_handles() {
    let mut host = host();
    let application = application();
    let id = host.register_new(&application).unwrap();
    initial_save(&mut host, &id, &application, "doc");
    let queued = request(&mut host, &id, &application, SaveIntent::Save);
    assert!(matches!(
        host.close(&id, &application, CloseDisposition::Clean),
        Err(SaveError::PendingWrites)
    ));
    assert!(matches!(
        host.open_saved::<()>(path("doc")),
        Err(SaveError::DestinationOwned)
    ));
    assert_eq!(host.cancel(&queued).unwrap(), queued);
    let _closed = host
        .close(&id, &application, CloseDisposition::Clean)
        .unwrap();
    let (reopened, fresh) = host.open_saved::<()>(path("doc")).unwrap();
    assert!(matches!(
        host.observe(&id, &application),
        Err(SaveError::ExpiredSession)
    ));
    assert!(matches!(
        host.observe(&reopened, &application),
        Err(SaveError::ForeignApplication)
    ));
    assert_eq!(
        host.observe(&reopened, &fresh).unwrap().dirty,
        DirtyState::Clean
    );
    let other_host = self::host();
    assert!(matches!(
        other_host.observe(&reopened, &fresh),
        Err(SaveError::ForeignHost)
    ));
}

#[test]
fn newer_autosave_supersedes_failed_cleanup_without_late_deletion() {
    let mut host = host();
    let mut application = application();
    let id = host.register_new(&application).unwrap();
    initial_save(&mut host, &id, &application, "doc");
    pitch(&mut application, 62);
    let _auto = request(&mut host, &id, &application, SaveIntent::Autosave);
    let _publication = publish(&mut host, &id);
    host.backend.fail_cleanup = true;
    let _save = request(&mut host, &id, &application, SaveIntent::Save);
    let publication = publish(&mut host, &id);
    let RecoveryCleanup::Failed { id: cleanup, .. } =
        publication.cleanup.into_iter().next().unwrap()
    else {
        panic!("cleanup failed")
    };
    assert_eq!(
        host.observe(&id, &application).unwrap().dirty,
        DirtyState::Clean
    );
    pitch(&mut application, 63);
    let _auto = request(&mut host, &id, &application, SaveIntent::Autosave);
    let _publication = publish(&mut host, &id);
    let slot = host.backend.recovery_slot(Some(&path("doc"))).unwrap();
    let latest = host.backend.files[slot.as_path()].clone();
    let calls = host.backend.retired.len();
    host.backend.fail_cleanup = false;
    assert!(matches!(
        host.retry_cleanup(&cleanup),
        Err(SaveError::ExpiredRecovery)
    ));
    assert_eq!(host.backend.retired.len(), calls);
    assert_eq!(host.backend.files[slot.as_path()], latest);
}

#[test]
fn failed_untitled_retirement_survives_close_and_new_document_replacement() {
    let mut host = host();
    let a = application();
    let first = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &first, &a, SaveIntent::Autosave);
    let _publication = publish(&mut host, &first);
    host.backend.fail_cleanup = true;
    let _save = request(&mut host, &first, &a, SaveIntent::SaveAs(path("named")));
    let publication = publish(&mut host, &first);
    let cleanup = publication
        .cleanup
        .into_iter()
        .find_map(|c| match c {
            RecoveryCleanup::Failed { id, .. } => Some(id),
            _ => None,
        })
        .unwrap();
    let closed = host.close(&first, &a, CloseDisposition::Clean).unwrap();
    assert!(
        closed
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Failed { .. }))
    );
    assert_eq!(host.pending_cleanup().count(), 1);
    let b = application();
    let second = host.register_new(&b).unwrap();
    let _auto = request(&mut host, &second, &b, SaveIntent::Autosave);
    let _publication = publish(&mut host, &second);
    host.backend.fail_cleanup = false;
    assert!(matches!(
        host.retry_cleanup(&cleanup),
        Err(SaveError::ExpiredRecovery)
    ));
    let replacement = host
        .replace_new::<_, ()>(&second, &b, CloseDisposition::Discard, || {
            Ok(crate::authoring::operations::tests::core())
        })
        .unwrap();
    assert_eq!(
        host.observe(&replacement.session, &replacement.application)
            .unwrap()
            .dirty,
        DirtyState::Unsaved
    );
    assert!(
        replacement
            .closed
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Removed(_)))
    );
    assert!(matches!(
        host.observe(&second, &b),
        Err(SaveError::ExpiredSession)
    ));
}

#[test]
fn unanswered_offer_blocks_overwrite_and_retirement_then_recovery_starts_dirty() {
    let mut host = host();
    let data = application();
    let slot = host.backend.recovery_slot(None).unwrap();
    host.backend.files.insert(
        slot.as_path().to_path_buf(),
        serde_json::to_vec(data.read().snapshot().document()).unwrap(),
    );
    host.backend.offered = Some(slot.as_path().to_path_buf());
    let offer = host.offer_recovery().unwrap().unwrap();
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&id).unwrap_err().cause,
        SaveError::RecoveryOfferPending
    ));
    let _save = request(&mut host, &id, &a, SaveIntent::SaveAs(path("named")));
    let publication = publish(&mut host, &id);
    assert!(
        publication
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Deferred(_)))
    );
    let SaveRecoveryOpen {
        session: recovered,
        application: b,
        cleanup,
    } = host.open_recovered::<()>(&offer).unwrap();
    assert!(matches!(cleanup, Some(RecoveryCleanup::Superseded(ref id)) if id == &offer));
    assert!(matches!(
        host.retry_cleanup(&offer),
        Err(SaveError::ExpiredRecovery)
    ));
    assert_eq!(
        host.observe(&recovered, &b).unwrap().dirty,
        DirtyState::Unsaved
    );
    assert!(
        !host
            .observe(&recovered, &b)
            .unwrap()
            .recovery_blocked_by_offer
    );
    let _save = request(
        &mut host,
        &recovered,
        &b,
        SaveIntent::SaveAs(path("recovered")),
    );
    host.backend.fail_cleanup = true;
    let result = publish(&mut host, &recovered);
    let new = result
        .cleanup
        .iter()
        .find_map(|c| match c {
            RecoveryCleanup::Failed { id, .. } => Some(id.clone()),
            _ => None,
        })
        .unwrap();
    assert_ne!(new, offer);
    host.backend.fail_cleanup = false;
    let calls = host.backend.retired.len();
    assert!(matches!(
        host.retry_cleanup(&offer),
        Err(SaveError::ExpiredRecovery)
    ));
    assert_eq!(host.backend.retired.len(), calls);
    assert!(matches!(
        host.retry_cleanup(&new).unwrap(),
        RecoveryCleanup::Removed(_)
    ));
}

#[test]
fn storage_queue_and_counter_admission_refuse_without_displacing_existing_requests() {
    let mut host = host();
    let a = application();
    let id = host.register_new(&a).unwrap();
    let queue_limit = host.limits.queued_per_session.get();
    let mut requests = Vec::new();
    for _ in 0..queue_limit {
        requests.push(request(
            &mut host,
            &id,
            &a,
            SaveIntent::ExportCopy(path("copy")),
        ));
    }
    assert!(matches!(
        host.request(
            &id,
            &a,
            a.read().snapshot().revision().expected(),
            SaveIntent::Save
        ),
        Err(SaveError::Capacity)
    ));
    for expected in requests {
        assert_eq!(publish(&mut host, &id).request, expected);
    }
    let used = host.retained_storage_bytes().unwrap();
    let capture = a
        .capture(
            a.read().snapshot().revision().expected(),
            SnapshotStorageBytes::new(u64::MAX),
        )
        .unwrap();
    let exact = used
        .add(capture.storage_bytes())
        .unwrap()
        .add(arc_body::<()>().unwrap())
        .unwrap();
    host.limits.storage = SnapshotStorageBytes::new(exact.as_u64() - 1);
    assert!(matches!(
        host.request(
            &id,
            &a,
            a.read().snapshot().revision().expected(),
            SaveIntent::Save
        ),
        Err(SaveError::Capacity)
    ));
    host.limits.storage = exact;
    let admitted = request(&mut host, &id, &a, SaveIntent::Save);
    assert_eq!(host.retained_storage_bytes().unwrap(), exact);
    assert_eq!(host.cancel(&admitted).unwrap(), admitted);
    host.state_mut(host.session_index(&id).unwrap())
        .unwrap()
        .last_sequence = SaveSequence(u64::MAX);
    assert!(matches!(
        host.request(
            &id,
            &a,
            a.read().snapshot().revision().expected(),
            SaveIntent::Save
        ),
        Err(SaveError::CounterExhausted)
    ));
}

#[test]
fn normalization_and_discard_cleanup_report_actual_effects_without_changing_old_paths_on_failure() {
    let mut host = host();
    host.backend.normalize = true;
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _request = request(&mut host, &id, &a, SaveIntent::SaveAs(path("name")));
    let saved = publish(&mut host, &id);
    assert_eq!(
        saved.destination.unwrap().as_path(),
        path("name.test-project").as_path()
    );
    assert_eq!(
        host.active_path(&id).unwrap().unwrap().as_path(),
        path("name.test-project").as_path()
    );
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    let _published = publish(&mut host, &id);
    let slot = host
        .backend
        .recovery_slot(Some(&path("name.test-project")))
        .unwrap();
    assert!(host.backend.files.contains_key(slot.as_path()));
    let closed = host.close(&id, &a, CloseDisposition::Discard).unwrap();
    assert!(
        closed
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Removed(_)))
    );
    assert!(!host.backend.files.contains_key(slot.as_path()));
}

#[test]
fn recovery_queue_and_closed_failed_cleanup_keep_large_pcm_pinned_until_actual_retirement() {
    use crate::{
        assets::{
            CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate,
        },
        authoring::operations::{
            AssetCollectionEntryCount, AssetCollectionLimits, AssetCollectionOutcome,
            AssetCollectionStatus, DeleteEntity, PcmSampleImport, SampleImportMetadata,
        },
        sampling::{SampleDefaults, SampleOrigin, SampleSource},
    };
    let template = crate::authoring::operations::tests::core().snapshot();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(template.document().candidate(), template.assets().clone())
        .unwrap();
    let mut a =
        ApplicationService::<()>::new(ApplicationCore::new(owner, application_limits()).unwrap());
    let pcm = CanonicalAsset::from_pcm(
        PcmShape::new(
            SourceSampleRate::try_from(synth_core::audio::DeviceSampleRate::CD_QUALITY).unwrap(),
            SourceChannelCount::try_from(1).unwrap(),
            SourceFrameCount::try_from(262_144).unwrap(),
        ),
        &vec![0.25; 262_144],
    )
    .unwrap();
    let imported = a
        .execute(
            a.read().snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::ImportPcmSample(
                PcmSampleImport::new(
                    pcm,
                    None,
                    SampleImportMetadata {
                        name: "Queued PCM".into(),
                        description: String::new(),
                        defaults: SampleDefaults::new(None, None, None).unwrap(),
                        source: SampleSource::new(SampleOrigin::Imported { path_hint: None }, None),
                    },
                    None,
                )
                .unwrap(),
            )),
        )
        .unwrap();
    assert_eq!(imported.operation().effect(), OperationEffect::Complete);
    let mut host = host();
    let session = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &session, &a, SaveIntent::Autosave);
    let copy = request(
        &mut host,
        &session,
        &a,
        SaveIntent::ExportCopy(path("pcm-copy")),
    );
    let sample = a.read().snapshot().document().data().sampling.samples()[0].id();
    assert_eq!(
        a.execute(
            a.read().snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Sample(sample)))
        )
        .unwrap()
        .operation()
        .effect(),
        OperationEffect::Complete
    );
    let _trimmed = a.trim_history(HistoryUnitCount::new(2)).unwrap();
    let collection = AssetCollectionLimits {
        entries: AssetCollectionEntryCount::new(8),
        storage: SnapshotStorageBytes::new(4096),
    };
    let check_pin = |a: &ApplicationService<()>| {
        a.prepare_asset_collection(a.read().snapshot().revision().expected(), collection)
            .unwrap()
    };
    assert_eq!(
        check_pin(&a).entries()[0].status(),
        AssetCollectionStatus::PinnedOrphan
    );
    let _published = publish(&mut host, &session);
    assert_eq!(host.cancel(&copy).unwrap(), copy);
    assert_eq!(
        check_pin(&a).entries()[0].status(),
        AssetCollectionStatus::PinnedOrphan
    );
    host.backend.fail_cleanup = true;
    let closed = host.close(&session, &a, CloseDisposition::Discard).unwrap();
    let RecoveryCleanup::Failed { id: cleanup, .. } = closed.cleanup.into_iter().next().unwrap()
    else {
        panic!("failed cleanup retained")
    };
    assert_eq!(
        check_pin(&a).entries()[0].status(),
        AssetCollectionStatus::PinnedOrphan
    );
    host.backend.fail_cleanup = false;
    assert!(matches!(
        host.retry_cleanup(&cleanup).unwrap(),
        RecoveryCleanup::Removed(_)
    ));
    let plan = check_pin(&a);
    assert_eq!(plan.entries()[0].status(), AssetCollectionStatus::Candidate);
    let AssetCollectionOutcome::Collected(report) = a.collect_assets(plan) else {
        panic!("exclusive release")
    };
    assert_eq!(report.released_bytes().as_u64(), 1_048_600);
}

#[test]
fn old_unoffered_slots_are_retired_on_save_as_and_discard_without_an_in_process_autosave() {
    let mut host = host();
    let seed = application();
    host.backend.seed(&path("old"), &seed);
    let old_slot = host.backend.recovery_slot(Some(&path("old"))).unwrap();
    let new_slot = host.backend.recovery_slot(Some(&path("new"))).unwrap();
    let bytes = serde_json::to_vec(seed.read().snapshot().document()).unwrap();
    host.backend
        .files
        .insert(old_slot.as_path().to_path_buf(), bytes.clone());
    host.backend
        .files
        .insert(new_slot.as_path().to_path_buf(), bytes.clone());
    let (id, a) = host.open_saved::<()>(path("old")).unwrap();
    let _save = request(&mut host, &id, &a, SaveIntent::SaveAs(path("new")));
    let result = publish(&mut host, &id);
    assert_eq!(result.cleanup.len(), 2);
    assert!(!host.backend.files.contains_key(old_slot.as_path()));
    assert!(!host.backend.files.contains_key(new_slot.as_path()));
    let _closed = host.close(&id, &a, CloseDisposition::Clean).unwrap();
    host.backend
        .files
        .insert(new_slot.as_path().to_path_buf(), bytes);
    let (id, a) = host.open_saved::<()>(path("new")).unwrap();
    let closed = host.close(&id, &a, CloseDisposition::Discard).unwrap();
    assert!(
        closed
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Removed(_)))
    );
    assert!(!host.backend.files.contains_key(new_slot.as_path()));
}

#[test]
fn clean_close_after_undo_keeps_unsaved_floor_metadata_out_of_the_persisted_file() {
    use crate::{
        authoring::operations::CreateTrack,
        document::{TrackMetadata, TrackPerformanceMix},
        sampling::UnitValue,
        values::{Pan, ProjectColor},
    };
    let mut host = host();
    let mut a = application();
    let session = host.register_new(&a).unwrap();
    initial_save(&mut host, &session, &a, "floor");
    let persisted = host.backend.files[path("floor").as_path()].clone();
    let old_mark = a
        .read()
        .snapshot()
        .document()
        .data()
        .allocation
        .high_water();
    let created = a
        .execute(
            a.read().snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::CreateTrack(CreateTrack::Instrument {
                metadata: TrackMetadata {
                    name: "Unsaved allocation".into(),
                    description: String::new(),
                    color: ProjectColor::new([0; 4]),
                },
                instrument: None,
                mix: TrackPerformanceMix {
                    volume: UnitValue::try_from(1.0).unwrap(),
                    pan: Pan::try_from(0.0).unwrap(),
                    mute: false,
                },
                sends: vec![],
            })),
        )
        .unwrap();
    assert_eq!(created.operation().effect(), OperationEffect::Complete);
    travel(&mut a, HistoryDirection::Undo);
    assert!(
        a.read()
            .snapshot()
            .document()
            .data()
            .allocation
            .high_water()
            > old_mark
    );
    assert_eq!(host.observe(&session, &a).unwrap().dirty, DirtyState::Clean);
    let writes = host.backend.writes.len();
    let _closed = host.close(&session, &a, CloseDisposition::Clean).unwrap();
    assert_eq!(
        host.backend.writes.len(),
        writes,
        "no hidden close checkpoint"
    );
    assert_eq!(host.backend.files[path("floor").as_path()], persisted);
    let (new_id, reloaded) = host.open_saved::<()>(path("floor")).unwrap();
    assert_eq!(
        reloaded
            .read()
            .snapshot()
            .document()
            .data()
            .allocation
            .high_water(),
        old_mark
    );
    assert_eq!(
        host.observe(&new_id, &reloaded).unwrap().dirty,
        DirtyState::Clean
    );
    assert!(matches!(
        host.observe(&new_id, &a),
        Err(SaveError::ForeignApplication)
    ));
}

#[test]
fn old_cleanup_token_cannot_retire_a_new_head_even_when_that_new_head_later_needs_cleanup() {
    let mut host = host();
    let mut a = application();
    let session = host.register_new(&a).unwrap();
    initial_save(&mut host, &session, &a, "versioned");
    let _auto = request(&mut host, &session, &a, SaveIntent::Autosave);
    let _written = publish(&mut host, &session);
    host.backend.fail_cleanup = true;
    let _save = request(&mut host, &session, &a, SaveIntent::Save);
    let first = publish(&mut host, &session);
    let RecoveryCleanup::Failed { id: old, .. } = first.cleanup.into_iter().next().unwrap() else {
        panic!("old cleanup")
    };
    pitch(&mut a, 62);
    let _auto = request(&mut host, &session, &a, SaveIntent::Autosave);
    let written = publish(&mut host, &session);
    assert!(
        written
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Superseded(id) if id == &old))
    );
    let _save = request(&mut host, &session, &a, SaveIntent::Save);
    let second = publish(&mut host, &session);
    let RecoveryCleanup::Failed { id: new, .. } = second.cleanup.into_iter().next().unwrap() else {
        panic!("new cleanup")
    };
    assert_ne!(old, new);
    host.backend.fail_cleanup = false;
    let calls = host.backend.retired.len();
    assert!(matches!(
        host.retry_cleanup(&old),
        Err(SaveError::ExpiredRecovery)
    ));
    assert_eq!(host.backend.retired.len(), calls);
    assert!(matches!(
        host.retry_cleanup(&new).unwrap(),
        RecoveryCleanup::Removed(_)
    ));
}

#[test]
fn constructor_and_receipt_storage_grants_are_checked_before_file_publication() {
    let initial = host();
    let exact = initial.retained_storage_bytes().unwrap();
    let mut configured = limits();
    configured.storage = exact;
    let _exact = SaveHost::new(MemoryBackend::default(), configured).unwrap();
    configured.storage = SnapshotStorageBytes::new(exact.as_u64() - 1);
    assert!(matches!(
        SaveHost::new(MemoryBackend::default(), configured)
            .err()
            .unwrap()
            .cause,
        SaveError::Capacity
    ));
    configured = limits();
    configured.sessions = SaveSessionCount::new(usize::MAX);
    assert!(matches!(
        SaveHost::new(MemoryBackend::default(), configured)
            .err()
            .unwrap()
            .cause,
        SaveError::Storage(_)
    ));
    let mut host = host();
    let a = application();
    let id = host.register_new(&a).unwrap();
    host.limits.receipt_storage = SnapshotStorageBytes::NONE;
    let _request = request(&mut host, &id, &a, SaveIntent::SaveAs(path("no-receipt")));
    assert!(matches!(
        host.publish_next(&id).unwrap_err().cause,
        SaveError::Capacity
    ));
    assert!(host.backend.writes.is_empty());
    assert!(host.active_path(&id).unwrap().is_none());
    assert_eq!(host.observe(&id, &a).unwrap().dirty, DirtyState::Unsaved);
}

#[test]
fn clean_close_releases_snapshot_ram_and_reconstructible_metadata_without_deleting_backup() {
    let mut host = host();
    for round in 0..12 {
        let mut a = application();
        let id = host.register_new(&a).unwrap();
        initial_save(&mut host, &id, &a, &format!("closed-{round}"));
        pitch(&mut a, 65);
        let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
        let _written = publish(&mut host, &id);
        travel(&mut a, HistoryDirection::Undo);
        let closed = host.close(&id, &a, CloseDisposition::Clean).unwrap();
        assert!(closed.warning.is_none());
        assert!(closed.cleanup.is_empty());
        assert!(
            host.recovery
                .iter()
                .flatten()
                .all(|row| row.capture.is_none())
        );
        let count = host.prune_recovery_metadata();
        assert_eq!(count.get(), 1);
        assert!(host.recovery.iter().all(Option::is_none));
    }
    assert_eq!(
        host.backend.files.len(),
        24,
        "twelve files and twelve durable backups"
    );
}

#[test]
fn alias_recovery_keys_cannot_create_duplicate_incarnations() {
    let mut host = host();
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    let _written = publish(&mut host, &id);
    let slot = host.backend.recovery_slot(None).unwrap();
    let alias = path("recovery/alias");
    host.backend
        .aliases
        .insert(alias.as_path().into(), slot.as_path().into());
    host.backend.offered = Some(alias.as_path().into());
    assert!(matches!(
        host.offer_recovery(),
        Err(SaveError::RecoveryAlias)
    ));
    assert_eq!(host.recovery.iter().flatten().count(), 1);
    assert!(host.backend.retired.is_empty());
}

#[test]
fn discard_cleanup_probe_failure_does_not_block_close_and_replace_checks_before_factory() {
    let mut host = host();
    let a = application();
    let titled = host.register_new(&a).unwrap();
    initial_save(&mut host, &titled, &a, "titled");
    let b = application();
    let untitled = host.register_new(&b).unwrap();
    let called = std::cell::Cell::new(false);
    let refused = host.replace_new::<_, ()>(&titled, &a, CloseDisposition::Discard, || {
        called.set(true);
        Ok(crate::authoring::operations::tests::core())
    });
    assert!(matches!(refused, Err(SaveError::UntitledSessionOwned)));
    assert!(!called.get());
    host.backend.fail_probe = true;
    let closed = host
        .close(&untitled, &b, CloseDisposition::Discard)
        .unwrap();
    assert!(matches!(
        closed.warning,
        Some(SaveError::Backend(TestError::Injected))
    ));
    assert!(matches!(
        host.observe(&untitled, &b),
        Err(SaveError::ExpiredSession)
    ));
}

#[test]
fn manual_publication_checks_the_combined_recovery_and_replacement_path_grant() {
    for short in [false, true] {
        let mut host = host();
        let a = application();
        let id = host.register_new(&a).unwrap();
        let target = path("cumulative");
        let old = host.backend.recovery_slot(None).unwrap();
        let new = host.backend.recovery_slot(Some(&target)).unwrap();
        let payload = serde_json::to_vec(a.read().snapshot().document()).unwrap();
        host.backend
            .files
            .insert(old.as_path().into(), payload.clone());
        host.backend.files.insert(new.as_path().into(), payload);
        let exact = host
            .retained_storage_bytes()
            .unwrap()
            .add(old.storage().unwrap())
            .unwrap()
            .add(new.storage().unwrap())
            .unwrap()
            .add(target.try_clone().unwrap().storage().unwrap())
            .unwrap();
        let _save = request(&mut host, &id, &a, SaveIntent::SaveAs(target));
        host.limits.storage = SnapshotStorageBytes::new(exact.as_u64() - u64::from(short));
        if short {
            assert!(matches!(
                host.publish_next(&id).unwrap_err().cause,
                SaveError::Capacity
            ));
            assert!(host.backend.writes.is_empty());
            assert!(host.active_path(&id).unwrap().is_none());
        } else {
            let _written = publish(&mut host, &id);
            assert!(host.retained_storage_bytes().unwrap() <= exact);
        }
    }
}

#[test]
fn fifo_frontier_guard_refuses_a_fault_injected_future_head_without_deleting_it() {
    let mut host = host();
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    let _written = publish(&mut host, &id);
    let row = host.recovery.iter_mut().flatten().next().unwrap();
    row.retiring = true;
    row.frontier = Some((id.ordinal, SaveSequence(0)));
    row.owner = None;
    let token = host.recovery_id(host.recovery.iter().flatten().next().unwrap().incarnation);
    let calls = host.backend.retired.len();
    assert!(matches!(
        host.retry_cleanup(&token).unwrap(),
        RecoveryCleanup::Superseded(_)
    ));
    assert_eq!(host.backend.retired.len(), calls);
    assert_eq!(host.prune_recovery_metadata().get(), 1);
}

#[test]
fn stale_capture_request_preserves_the_accepted_queue_marker_and_sequence() {
    let mut host = host();
    let mut a = application();
    let id = host.register_new(&a).unwrap();
    let stale = a.read().snapshot().revision().expected();
    let first = request(&mut host, &id, &a, SaveIntent::SaveAs(path("before-edit")));
    pitch(&mut a, 64);
    let before = host.observe(&id, &a).unwrap();
    assert!(matches!(
        host.request(&id, &a, stale, SaveIntent::Autosave),
        Err(SaveError::Capture(_))
    ));
    assert_eq!(
        host.observe(&id, &a).unwrap().saved_state,
        before.saved_state
    );
    assert_eq!(
        host.queued_capture(&first)
            .unwrap()
            .snapshot()
            .revision()
            .expected(),
        stale
    );
    let published = publish(&mut host, &id);
    assert_eq!(published.request, first);
    assert_eq!(host.observe(&id, &a).unwrap().dirty, DirtyState::Dirty);
    let second = request(&mut host, &id, &a, SaveIntent::Autosave);
    assert_eq!(
        second.sequence().as_u64(),
        2,
        "refusal cannot spend a sequence"
    );
}

fn activate(application: &mut ApplicationService<()>) {
    let ticket = application.begin_compilation().unwrap().unwrap();
    let _finished = application.finish_compilation(ticket, Ok(())).unwrap();
    let (_, token) = application.take_activation().unwrap().unwrap().into_parts();
    application.confirm_activation(token).unwrap();
}

#[test]
fn replacement_preflight_precedes_retirement_and_dropped_or_active_commits_keep_the_incumbent() {
    let mut host = host();
    let mut a = application();
    activate(&mut a);
    let id = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    let _written = publish(&mut host, &id);
    let slots = host.backend.files.len();
    let created = std::cell::Cell::new(false);
    assert!(matches!(
        host.replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || {
            created.set(true);
            Ok(crate::authoring::operations::tests::core())
        }),
        Err(SaveError::RuntimeStillActive)
    ));
    assert!(!created.get());
    let reservation = host
        .prepare_replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || {
            Ok(crate::authoring::operations::tests::core())
        })
        .unwrap();
    drop(reservation);
    assert_eq!(host.backend.files.len(), slots);
    assert!(host.observe(&id, &a).is_ok());
    let reservation = host
        .prepare_replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || {
            Ok(crate::authoring::operations::tests::core())
        })
        .unwrap();
    assert!(matches!(
        reservation.commit(&a),
        Err(SaveError::RuntimeStillActive)
    ));
    assert!(a.read().runtime().audible().is_some());
    assert_eq!(host.backend.files.len(), slots);
    let reservation = host
        .prepare_replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || {
            Ok(crate::authoring::operations::tests::core())
        })
        .unwrap();
    // Simulated backend retirement; the real-engine witness runs in pertylizer.
    a.observe_session_ended().unwrap();
    let replacement = reservation.commit(&a).unwrap();
    assert!(matches!(
        host.observe(&id, &a),
        Err(SaveError::ExpiredSession)
    ));
    assert_eq!(host.backend.files.len(), 0);
    assert_eq!(
        host.observe(&replacement.session, &replacement.application)
            .unwrap()
            .dirty,
        DirtyState::Unsaved
    );
}

#[test]
fn replacement_factory_and_queue_refusals_are_known_before_retirement() {
    let mut host = host();
    let mut a = application();
    activate(&mut a);
    let id = host.register_new(&a).unwrap();
    let _queued = request(&mut host, &id, &a, SaveIntent::Autosave);
    let called = std::cell::Cell::new(false);
    assert!(matches!(
        host.prepare_replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || {
            called.set(true);
            Ok(crate::authoring::operations::tests::core())
        }),
        Err(SaveError::PendingWrites)
    ));
    assert!(!called.get());
    let _written = publish(&mut host, &id);
    assert!(matches!(
        host.prepare_replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || Err(
            TestError::Injected
        )),
        Err(SaveError::Backend(TestError::Injected))
    ));
    assert!(a.read().runtime().audible().is_some());
    assert!(host.observe(&id, &a).is_ok());
}

#[test]
fn close_preflight_refuses_active_commit_and_preserves_recovery_until_retirement() {
    let mut host = host();
    let mut a = application();
    activate(&mut a);
    let id = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    let _written = publish(&mut host, &id);
    assert!(matches!(
        host.close(&id, &a, CloseDisposition::Discard),
        Err(SaveError::RuntimeStillActive)
    ));
    let reservation = host
        .prepare_close(&id, &a, CloseDisposition::Discard)
        .unwrap();
    assert!(matches!(
        reservation.commit(&a),
        Err(SaveError::RuntimeStillActive)
    ));
    assert!(host.observe(&id, &a).is_ok());
    assert_eq!(host.backend.files.len(), 1);
    let reservation = host
        .prepare_close(&id, &a, CloseDisposition::Discard)
        .unwrap();
    a.observe_session_ended().unwrap();
    let _closed = reservation.commit(&a).unwrap();
    assert!(host.backend.files.is_empty());
    assert!(matches!(
        host.observe(&id, &a),
        Err(SaveError::ExpiredSession)
    ));
}

#[test]
fn canonical_edit_during_lifecycle_preflight_invalidates_commit_without_closing_the_file() {
    let mut host = host();
    let mut a = application();
    let id = host.register_new(&a).unwrap();
    let reservation = host
        .prepare_replace_new::<_, ()>(&id, &a, CloseDisposition::Discard, || {
            Ok(crate::authoring::operations::tests::core())
        })
        .unwrap();
    pitch(&mut a, 65);
    assert!(matches!(
        reservation.commit(&a),
        Err(SaveError::ReplacementChanged)
    ));
    assert!(host.observe(&id, &a).is_ok());
}

#[test]
fn discard_offer_reports_exact_removal_and_failed_discard_keeps_protection() {
    let mut host = host();
    let seed = application();
    let slot = host.backend.recovery_slot(None).unwrap();
    host.backend.seed(slot.project_path(), &seed);
    host.backend.offered = Some(slot.as_path().into());
    let offer = host.offer_recovery().unwrap().unwrap();
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _save = request(
        &mut host,
        &id,
        &a,
        SaveIntent::SaveAs(path("discard-offer")),
    );
    let saved = publish(&mut host, &id);
    assert!(
        saved
            .cleanup
            .iter()
            .any(|c| matches!(c, RecoveryCleanup::Deferred(id) if id == &offer))
    );
    host.backend.fail_cleanup = true;
    assert!(matches!(
        host.discard_offer(&offer),
        Err(SaveError::Backend(TestError::Injected))
    ));
    assert!(host.observe(&id, &a).unwrap().recovery_blocked_by_offer);
    assert!(host.backend.files.contains_key(slot.as_path()));
    host.backend.fail_cleanup = false;
    assert!(
        matches!(host.discard_offer(&offer).unwrap(), RecoveryCleanup::Removed(id) if id == offer)
    );
    assert!(!host.backend.files.contains_key(slot.as_path()));
    assert!(!host.observe(&id, &a).unwrap().recovery_blocked_by_offer);
    assert!(matches!(
        host.retry_cleanup(&offer),
        Err(SaveError::ExpiredRecovery)
    ));
}
