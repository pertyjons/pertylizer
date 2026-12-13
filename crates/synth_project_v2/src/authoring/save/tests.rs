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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TestHead(u64);
#[derive(Default)]
struct MemoryBackend {
    recovery_policy: RecoveryPolicy,
    heads: BTreeMap<PathBuf, TestHead>,
    last_head: u64,
    allocated_seeds: Vec<RecoveryLineSeed>,
    recovery_calls: usize,
    files: BTreeMap<PathBuf, Vec<u8>>,
    assets: BTreeMap<PathBuf, CanonicalAssets>,
    publications: BTreeMap<PathBuf, crate::format::PublicationId>,
    recovery_originals: BTreeMap<PathBuf, Option<PathBuf>>,
    aliases: BTreeMap<PathBuf, PathBuf>,
    fail_write: bool,
    fail_durability: bool,
    fail_cleanup: bool,
    uncertain_write: bool,
    uncertain_cleanup: bool,
    pending_cleanup: bool,
    pending_write_cleanup: bool,
    fail_probe: bool,
    normalize: bool,
    offered: Option<PathBuf>,
    offered_kind: Option<RecoveryOfferKind>,
    writes: Vec<(PathBuf, ProjectRevision, HistoryStateId)>,
    retired: Vec<PathBuf>,
}
impl MemoryBackend {
    fn historical_line(&mut self, original: Option<&SavePath>) -> Result<RecoverySlot, TestError> {
        self.recovery_calls += 1;
        assert_eq!(self.recovery_policy, RecoveryPolicy::Enabled);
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
    fn key(&self, path: &std::path::Path) -> PathBuf {
        self.aliases
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.to_path_buf())
    }
    fn seed(&mut self, path: &SavePath, application: &ApplicationService<()>) {
        self.assets.insert(
            path.as_path().into(),
            application.read().snapshot().assets().clone(),
        );
        self.last_head += 1;
        self.heads
            .insert(path.as_path().into(), TestHead(self.last_head));
        self.files.insert(
            path.as_path().to_path_buf(),
            serde_json::to_vec(application.read().snapshot().document()).unwrap(),
        );
    }
    fn decode(&self, path: &std::path::Path) -> Result<LoadedProject, TestError> {
        let candidate: ProjectCandidate =
            serde_json::from_slice(self.files.get(path).ok_or(TestError::Payload)?)
                .map_err(|_| TestError::Payload)?;
        let loaded = LoadedProject::new(
            candidate,
            self.assets.get(path).cloned().unwrap_or_default(),
        )
        .map_err(|_| TestError::Payload)?;
        Ok(match self.publications.get(path) {
            Some(publication) => loaded.with_publication(*publication),
            None => loaded,
        })
    }
}
impl SaveBackend for MemoryBackend {
    fn recovery_policy(&self) -> RecoveryPolicy {
        self.recovery_policy
    }
    type Error = TestError;
    type RecoveryLine = RecoverySlot;
    type RecoveryHead = TestHead;
    fn admit_project_path(&mut self, destination: &SavePath) -> Result<(), TestError> {
        if destination
            .as_path()
            .starts_with(path("recovery").as_path())
        {
            Err(TestError::Payload)
        } else {
            Ok(())
        }
    }
    fn offered_recovery(
        &mut self,
    ) -> Result<Option<BackendRecoveryOffer<RecoverySlot, TestHead>>, TestError> {
        self.recovery_calls += 1;
        assert_eq!(self.recovery_policy, RecoveryPolicy::Enabled);
        let Some(path) = self.offered.take() else {
            return Ok(None);
        };
        if !self.files.contains_key(&path) {
            return Err(TestError::Payload);
        }
        // This virtual backend seeds prior-process files directly in tests;
        // issuing its first observation is not native durable-format evidence.
        let head = if let Some(head) = self.heads.get(&path) {
            *head
        } else {
            self.last_head += 1;
            let head = TestHead(self.last_head);
            self.heads.insert(path.clone(), head);
            head
        };
        Ok(Some(BackendRecoveryOffer {
            line: RecoverySlot::new(SavePath::try_from(path).map_err(|_| TestError::Payload)?),
            head,
            kind: self
                .offered_kind
                .take()
                .unwrap_or(RecoveryOfferKind::Ordinary),
        }))
    }
    fn load_project(&mut self, path: &SavePath) -> Result<LoadedProject, TestError> {
        self.decode(path.as_path())
    }
    fn load_recovery(
        &mut self,
        slot: &RecoverySlot,
        head: &TestHead,
        mode: RecoveryOpenMode,
    ) -> Result<RecoveryRead<TestError>, TestError> {
        self.recovery_calls += 1;
        assert_eq!(self.recovery_policy, RecoveryPolicy::Enabled);
        if self.heads.get(slot.as_path()) != Some(head) {
            return Ok(RecoveryRead::Inspection(TestError::Payload));
        }
        let connection = if mode == RecoveryOpenMode::Reconnect {
            match self
                .recovery_originals
                .get(slot.as_path())
                .and_then(Option::as_ref)
            {
                Some(original) => match self.publications.get(original) {
                    Some(publication) => RecoveryConnection::Manual {
                        path: SavePath::try_from(original.clone())
                            .map_err(|_| TestError::Payload)?,
                        publication: *publication,
                    },
                    None => return Ok(RecoveryRead::Inspection(TestError::Payload)),
                },
                None => RecoveryConnection::Untitled,
            }
        } else {
            RecoveryConnection::Untitled
        };
        Ok(RecoveryRead::Ready {
            project: Box::new(self.decode(slot.as_path())?),
            connection,
        })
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
        _witness: DestinationWitness,
    ) -> Result<ProjectWriteOutcome<TestError>, TestError> {
        if self.fail_write {
            return Err(TestError::Injected);
        }
        self.assets
            .insert(path.as_path().into(), capture.snapshot().assets().clone());
        self.files.insert(
            path.as_path().to_path_buf(),
            serde_json::to_vec(capture.snapshot().document()).unwrap(),
        );
        self.writes.push((
            path.as_path().to_path_buf(),
            capture.snapshot().revision(),
            capture.history_state(),
        ));
        Ok(if self.fail_durability {
            ProjectWriteOutcome::ReplacedWithoutDurability {
                publication: None,
                source: TestError::Injected,
            }
        } else {
            ProjectWriteOutcome::Durable { publication: None }
        })
    }
    fn new_recovery_line(&mut self, seed: RecoveryLineSeed) -> Result<RecoverySlot, TestError> {
        self.recovery_calls += 1;
        assert_eq!(self.recovery_policy, RecoveryPolicy::Enabled);
        self.allocated_seeds.push(seed);
        if self.fail_probe {
            return Err(TestError::Injected);
        }
        Ok(RecoverySlot::new(path(&format!("recovery/line-{}", seed))))
    }
    fn write_recovery(
        &mut self,
        slot: &RecoverySlot,
        head: Option<&TestHead>,
        original: Option<&SavePath>,
        _base: Option<crate::format::PublicationId>,
        capture: &CanonicalCapture,
    ) -> Result<RecoveryMutation<TestHead, TestError>, TestError> {
        self.recovery_calls += 1;
        assert_eq!(self.recovery_policy, RecoveryPolicy::Enabled);
        if self.heads.get(slot.as_path()) != head {
            return Err(TestError::Payload);
        }
        if self.fail_write {
            return Err(TestError::Injected);
        }
        self.recovery_originals.insert(
            slot.as_path().to_path_buf(),
            original.map(|p| p.as_path().to_path_buf()),
        );
        self.assets
            .insert(slot.as_path().into(), capture.snapshot().assets().clone());
        self.files.insert(
            slot.as_path().to_path_buf(),
            serde_json::to_vec(capture.snapshot().document()).unwrap(),
        );
        self.writes.push((
            slot.as_path().to_path_buf(),
            capture.snapshot().revision(),
            capture.history_state(),
        ));
        self.last_head += 1;
        let next = TestHead(self.last_head);
        self.heads.insert(slot.as_path().into(), next);
        Ok(if self.uncertain_write {
            RecoveryMutation::Uncertain {
                head: next,
                error: TestError::Injected,
            }
        } else if self.pending_write_cleanup {
            RecoveryMutation::CleanupPending {
                head: next,
                error: TestError::Injected,
            }
        } else {
            RecoveryMutation::Durable(next)
        })
    }
    fn retire_recovery(
        &mut self,
        slot: &RecoverySlot,
        head: &TestHead,
    ) -> Result<RecoveryMutation<TestHead, TestError>, TestError> {
        self.recovery_calls += 1;
        assert_eq!(self.recovery_policy, RecoveryPolicy::Enabled);
        if self.heads.get(slot.as_path()) != Some(head) {
            return Err(TestError::Payload);
        }
        self.retired.push(slot.as_path().to_path_buf());
        if self.fail_cleanup {
            return Err(TestError::Injected);
        }
        self.last_head += 1;
        let retired = TestHead(self.last_head);
        self.heads.insert(slot.as_path().into(), retired);
        if self.uncertain_cleanup {
            return Ok(RecoveryMutation::Uncertain {
                head: retired,
                error: TestError::Injected,
            });
        }
        self.files.remove(slot.as_path());
        self.assets.remove(slot.as_path());
        if self.pending_cleanup {
            return Ok(RecoveryMutation::CleanupPending {
                head: retired,
                error: TestError::Injected,
            });
        }
        Ok(RecoveryMutation::Durable(retired))
    }
}
fn session_line(host: &SaveHost<MemoryBackend>, id: &SaveSessionId) -> RecoverySlot {
    let row = host
        .recovery
        .iter()
        .flatten()
        .find(|row| row.owner == Some(id.ordinal))
        .unwrap();
    RecoverySlot::new(SavePath::try_from(row.line.as_path().to_path_buf()).unwrap())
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
        recovery_inspections: RecoverySlotCount::new(8),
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
                pitch: synth_core_v2::MidiNote::new(value).unwrap(),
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
fn replaced_without_durability_reports_new_bytes_without_advancing_markers_or_cleanup() {
    for kind in [SavePublicationKind::Manual, SavePublicationKind::ExportCopy] {
        for save_as in [false, true] {
            let mut host = host();
            let mut application = application();
            let session = host.register_new(&application).unwrap();
            initial_save(&mut host, &session, &application, "old");
            let saved = host.observe(&session, &application).unwrap();
            pitch(&mut application, 62);
            let _autosave = request(&mut host, &session, &application, SaveIntent::Autosave);
            let _published = publish(&mut host, &session);
            let recovery = host.backend.files.clone();
            let retired = host.backend.retired.clone();
            let target = match (kind, save_as) {
                (SavePublicationKind::ExportCopy, _) => path("copy"),
                (_, true) => path("new"),
                (_, false) => path("old"),
            };
            let before = host.backend.files[path("old").as_path()].clone();
            let _previous = host
                .backend
                .files
                .insert(target.as_path().to_path_buf(), before.clone());
            let intent = match (kind, save_as) {
                (SavePublicationKind::ExportCopy, _) => {
                    SaveIntent::ExportCopy(target.try_clone().unwrap())
                }
                (_, true) => SaveIntent::SaveAs(target.try_clone().unwrap()),
                (_, false) => SaveIntent::Save,
            };
            host.backend.fail_durability = true;
            let id = request(&mut host, &session, &application, intent);
            let failure = host.publish_next(&session).unwrap_err();
            assert_eq!(failure.request, Some(id));
            assert!(
                matches!(failure.cause, SaveError::ReplacedWithoutDurability { destination, source: TestError::Injected } if destination.as_path() == target.as_path())
            );
            let observation = host.observe(&session, &application).unwrap();
            assert_eq!(observation.saved_state, saved.saved_state);
            assert_eq!(observation.saved_revision, saved.saved_revision);
            assert_eq!(observation.dirty, DirtyState::Dirty);
            assert_eq!(
                host.active_path(&session).unwrap().unwrap().as_path(),
                path("old").as_path()
            );
            assert_ne!(host.backend.files[target.as_path()], before);
            let loaded = host.backend.decode(target.as_path()).unwrap();
            assert_eq!(loaded.document(), application.read().snapshot().document());
            assert_eq!(host.backend.retired, retired);
            for (file, bytes) in recovery {
                if file != target.as_path() {
                    assert_eq!(host.backend.files[&file], bytes);
                }
            }
            assert!(host.publish_next(&session).unwrap().is_none());
            travel(&mut application, HistoryDirection::Undo);
            let observation = host.observe(&session, &application).unwrap();
            if kind == SavePublicationKind::Manual && !save_as {
                assert_eq!(observation.dirty, DirtyState::Dirty);
                assert_eq!(
                    observation.saved_marker_validity,
                    SavedMarkerValidity::Invalidated
                );
            } else {
                assert_eq!(observation.dirty, DirtyState::Clean);
                assert_eq!(
                    observation.saved_marker_validity,
                    SavedMarkerValidity::Current
                );
            }
            travel(&mut application, HistoryDirection::Redo);
            host.backend.fail_durability = false;
            let _retry = request(&mut host, &session, &application, SaveIntent::Save);
            let _published = publish(&mut host, &session);
            assert_eq!(
                host.observe(&session, &application).unwrap().dirty,
                DirtyState::Clean
            );
        }
    }
}

#[test]
fn replaced_active_file_cannot_become_clean_by_undo_or_clean_close() {
    for destination in [None, Some("old"), Some("alias")] {
        let mut host = host();
        let mut application = application();
        let session = host.register_new(&application).unwrap();
        initial_save(&mut host, &session, &application, "old");
        let saved = host.observe(&session, &application).unwrap();
        host.backend.aliases.insert(
            path("alias").as_path().to_path_buf(),
            path("old").as_path().to_path_buf(),
        );
        pitch(&mut application, 62);
        let intent = destination.map_or(SaveIntent::Save, |name| SaveIntent::SaveAs(path(name)));
        host.backend.fail_durability = true;
        let _id = request(&mut host, &session, &application, intent);
        let failure = host.publish_next(&session).unwrap_err();
        assert!(matches!(
            failure.cause,
            SaveError::ReplacedWithoutDurability { .. }
        ));
        travel(&mut application, HistoryDirection::Undo);
        let observation = host.observe(&session, &application).unwrap();
        assert_eq!(observation.observed_state, saved.saved_state.unwrap());
        assert_eq!(observation.saved_state, saved.saved_state);
        assert_eq!(
            observation.saved_marker_validity,
            SavedMarkerValidity::Invalidated
        );
        assert_eq!(observation.dirty, DirtyState::Dirty);
        assert!(matches!(
            host.close(&session, &application, CloseDisposition::Clean),
            Err(SaveError::UnsavedChanges)
        ));
        host.backend.fail_durability = false;
        let _id = request(
            &mut host,
            &session,
            &application,
            SaveIntent::ExportCopy(path("copy")),
        );
        let _publication = publish(&mut host, &session);
        assert_eq!(
            host.observe(&session, &application)
                .unwrap()
                .saved_marker_validity,
            SavedMarkerValidity::Invalidated
        );
        assert_eq!(
            host.observe(&session, &application).unwrap().dirty,
            DirtyState::Dirty
        );
        let _id = request(&mut host, &session, &application, SaveIntent::Save);
        let _publication = publish(&mut host, &session);
        let observation = host.observe(&session, &application).unwrap();
        assert_eq!(
            observation.saved_marker_validity,
            SavedMarkerValidity::Current
        );
        assert_eq!(observation.dirty, DirtyState::Clean);
        let _closed = host
            .close(&session, &application, CloseDisposition::Clean)
            .unwrap();
    }
}

#[test]
fn export_copy_refuses_every_live_active_alias_and_changes_no_marker() {
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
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
    let (second, b) = host
        .open_saved::<()>(path("b"), &mut instances, application_limits())
        .unwrap();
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
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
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
        host.open_saved::<()>(path("doc"), &mut instances, application_limits()),
        Err(SaveError::DestinationOwned)
    ));
    assert_eq!(host.cancel(&queued).unwrap(), queued);
    let _closed = host
        .close(&id, &application, CloseDisposition::Clean)
        .unwrap();
    let (reopened, fresh) = host
        .open_saved::<()>(path("doc"), &mut instances, application_limits())
        .unwrap();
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
    let slot = session_line(&host, &id);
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
        host.retry_cleanup(&cleanup).unwrap(),
        RecoveryCleanup::Removed(_)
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
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
    let mut host = host();
    let data = application();
    let slot = host.backend.historical_line(None).unwrap();
    host.backend.files.insert(
        slot.as_path().to_path_buf(),
        serde_json::to_vec(data.read().snapshot().document()).unwrap(),
    );
    host.backend.offered = Some(slot.as_path().to_path_buf());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _auto = request(&mut host, &id, &a, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&id).unwrap_err().cause,
        SaveError::RecoveryOfferPending
    ));
    let _save = request(&mut host, &id, &a, SaveIntent::SaveAs(path("named")));
    let publication = publish(&mut host, &id);
    assert!(publication.cleanup.is_empty());
    assert!(host.backend.files.contains_key(slot.as_path()));
    let SaveRecoveryOpen {
        session: recovered,
        application: b,
        cleanup,
    } = host
        .open_recovered::<()>(&offer, &mut instances, application_limits())
        .unwrap();
    assert!(cleanup.is_none());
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
    let slot = session_line(&host, &id);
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
            SourceSampleRate::try_from(synth_core_v2::DeviceSampleRate::CD_QUALITY).unwrap(),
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
fn unclaimed_prior_lines_are_untouched_by_save_as_and_discard() {
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
    let mut host = host();
    let seed = application();
    host.backend.seed(&path("old"), &seed);
    let old_slot = host.backend.historical_line(Some(&path("old"))).unwrap();
    let new_slot = host.backend.historical_line(Some(&path("new"))).unwrap();
    let bytes = serde_json::to_vec(seed.read().snapshot().document()).unwrap();
    host.backend
        .files
        .insert(old_slot.as_path().to_path_buf(), bytes.clone());
    host.backend
        .files
        .insert(new_slot.as_path().to_path_buf(), bytes.clone());
    let (id, a) = host
        .open_saved::<()>(path("old"), &mut instances, application_limits())
        .unwrap();
    let _save = request(&mut host, &id, &a, SaveIntent::SaveAs(path("new")));
    let result = publish(&mut host, &id);
    assert!(result.cleanup.is_empty());
    assert!(host.backend.files.contains_key(old_slot.as_path()));
    assert!(host.backend.files.contains_key(new_slot.as_path()));
    let _closed = host.close(&id, &a, CloseDisposition::Clean).unwrap();
    host.backend
        .files
        .insert(new_slot.as_path().to_path_buf(), bytes);
    let (id, a) = host
        .open_saved::<()>(path("new"), &mut instances, application_limits())
        .unwrap();
    let closed = host.close(&id, &a, CloseDisposition::Discard).unwrap();
    assert!(closed.cleanup.is_empty());
    assert!(host.backend.files.contains_key(new_slot.as_path()));
}

#[test]
fn clean_close_after_undo_keeps_unsaved_floor_metadata_out_of_the_persisted_file() {
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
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
    let (new_id, reloaded) = host
        .open_saved::<()>(path("floor"), &mut instances, application_limits())
        .unwrap();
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
fn clean_close_retires_only_its_line_after_edit_then_undo() {
    let mut host = host();
    for round in 0..12 {
        let mut application = application();
        let id = host.register_new(&application).unwrap();
        initial_save(&mut host, &id, &application, &format!("closed-{round}"));
        pitch(&mut application, 65);
        let _auto = request(&mut host, &id, &application, SaveIntent::Autosave);
        let _written = publish(&mut host, &id);
        travel(&mut application, HistoryDirection::Undo);
        let closed = host
            .close(&id, &application, CloseDisposition::Clean)
            .unwrap();
        assert!(closed.warning.is_none());
        assert!(matches!(
            closed.cleanup.as_slice(),
            [RecoveryCleanup::Removed(_)]
        ));
        assert!(host.recovery.iter().all(Option::is_none));
    }
    assert_eq!(
        host.backend.files.len(),
        12,
        "only the twelve manual files remain"
    );
}

#[test]
fn independent_untitled_sessions_never_share_a_recovery_line() {
    let mut host = host();
    let first = application();
    let second = application();
    let a = host.register_new(&first).unwrap();
    let b = host.register_new(&second).unwrap();
    for (id, application) in [(&a, &first), (&b, &second)] {
        let _request = request(&mut host, id, application, SaveIntent::Autosave);
        let _published = publish(&mut host, id);
    }
    let a_line = session_line(&host, &a);
    let b_line = session_line(&host, &b);
    assert_ne!(a_line, b_line);
    let _closed = host.close(&a, &first, CloseDisposition::Discard).unwrap();
    assert!(!host.backend.files.contains_key(a_line.as_path()));
    assert!(host.backend.files.contains_key(b_line.as_path()));
}

#[test]
fn unavailable_cache_does_not_enter_manual_save_or_unrelated_close() {
    let mut host = host();
    let application = application();
    let id = host.register_new(&application).unwrap();
    host.backend.fail_probe = true;
    let before = host.backend.recovery_calls;
    initial_save(&mut host, &id, &application, "cache-unavailable");
    let closed = host
        .close(&id, &application, CloseDisposition::Clean)
        .unwrap();
    assert!(closed.warning.is_none());
    assert!(closed.cleanup.is_empty());
    assert_eq!(host.backend.recovery_calls, before);
}

#[test]
fn unrelated_recovery_files_do_not_consume_manual_path_storage() {
    let mut host = host();
    let application = application();
    let id = host.register_new(&application).unwrap();
    let old = host.backend.historical_line(None).unwrap();
    host.backend.seed(
        &SavePath::try_from(old.as_path().to_path_buf()).unwrap(),
        &application,
    );
    let before = host.retained_storage_bytes().unwrap();
    let destination = path("independent-manual");
    // Manual publication reserves one destination witness before the write,
    // even when a durable result will let the host discard that reservation.
    let exact = before
        .add(destination.storage().unwrap())
        .unwrap()
        .add(bytes::<(SavePath, Option<crate::format::PublicationId>)>(1).unwrap())
        .unwrap();
    let _request = request(
        &mut host,
        &id,
        &application,
        SaveIntent::SaveAs(destination),
    );
    host.limits.storage = exact;
    let published = publish(&mut host, &id);
    assert!(published.cleanup.is_empty());
    assert!(host.backend.files.contains_key(old.as_path()));
    assert!(host.retained_storage_bytes().unwrap() <= exact);
}

#[test]
fn backend_head_capability_refuses_a_newer_head_without_deleting_it() {
    let mut host = host();
    let application = application();
    let id = host.register_new(&application).unwrap();
    let _auto = request(&mut host, &id, &application, SaveIntent::Autosave);
    let _written = publish(&mut host, &id);
    let row = host.recovery.iter_mut().flatten().next().unwrap();
    row.retiring = true;
    let incarnation = row.incarnation;
    let location = row.line.as_path().to_path_buf();
    let bytes = host.backend.files[&location].clone();
    host.backend.heads.insert(location.clone(), TestHead(999));
    let token = host.recovery_id(incarnation);
    let calls = host.backend.retired.len();
    assert!(matches!(
        host.retry_cleanup(&token).unwrap(),
        RecoveryCleanup::Failed {
            error: TestError::Payload,
            ..
        }
    ));
    assert_eq!(host.backend.retired.len(), calls);
    assert_eq!(host.backend.files[&location], bytes);
    assert_eq!(host.backend.heads[&location], TestHead(999));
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
    let slot = host.backend.historical_line(None).unwrap();
    host.backend.seed(
        &SavePath::try_from(slot.as_path().to_path_buf()).unwrap(),
        &seed,
    );
    host.backend.offered = Some(slot.as_path().into());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    let a = application();
    let id = host.register_new(&a).unwrap();
    let _save = request(
        &mut host,
        &id,
        &a,
        SaveIntent::SaveAs(path("discard-offer")),
    );
    let saved = publish(&mut host, &id);
    assert!(saved.cleanup.is_empty());
    host.backend.fail_cleanup = true;
    assert!(matches!(
        host.discard_offer(&offer).unwrap(),
        RecoveryCleanup::Failed {
            error: TestError::Injected,
            ..
        }
    ));
    assert!(!host.observe(&id, &a).unwrap().recovery_blocked_by_offer);
    assert_eq!(
        host.recovery_inspections().collect::<Vec<_>>(),
        vec![offer.clone()]
    );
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

#[test]
fn native_and_recovery_loads_share_retained_instance_capacity_without_reusing_closed_tokens() {
    use crate::authoring::revision::{InstanceMintError, RevisionError};
    let mut host = host();
    let source = application();
    host.backend.seed(&path("shared-mint"), &source);
    let slot = host.backend.historical_line(None).unwrap();
    host.backend.files.insert(
        slot.as_path().to_path_buf(),
        serde_json::to_vec(source.read().snapshot().document()).unwrap(),
    );
    host.backend.offered = Some(slot.as_path().to_path_buf());
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
    let (first, native) = host
        .open_saved::<()>(path("shared-mint"), &mut instances, application_limits())
        .unwrap();
    let first_revision = native.read().snapshot().revision();
    assert_eq!(instances.registered_count().get(), 1);
    let _closed = host
        .close(&first, &native, CloseDisposition::Clean)
        .unwrap();
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    let recovered = host
        .open_recovered::<()>(&offer, &mut instances, application_limits())
        .unwrap();
    assert_ne!(
        first_revision,
        recovered.application.read().snapshot().revision()
    );
    assert_eq!(
        native.read().snapshot().document(),
        recovered.application.read().snapshot().document()
    );
    assert_eq!(
        recovered
            .application
            .read()
            .snapshot()
            .revision()
            .ordinal()
            .as_u64(),
        0
    );
    assert!(recovered.application.history().is_empty());
    assert_eq!(instances.registered_count().get(), 2);
    let _closed = host
        .close(
            &recovered.session,
            &recovered.application,
            CloseDisposition::Discard,
        )
        .unwrap();
    assert!(matches!(
        host.open_saved::<()>(path("shared-mint"), &mut instances, application_limits()),
        Err(SaveError::Open(RevisionError::Mint(
            InstanceMintError::Capacity
        )))
    ));
    assert_eq!(instances.registered_count().get(), 2);
    assert!(host.sessions.iter().all(|slot| slot.state.is_none()));
}

#[test]
fn failed_decode_consumes_no_instance_and_failed_application_admission_retains_minted_token() {
    use crate::authoring::operations::{DocumentByteCount, OperationAdmissionError};
    let mut host = host();
    let source = application();
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
    assert!(matches!(
        host.open_saved::<()>(path("invalid"), &mut instances, application_limits()),
        Err(SaveError::Backend(TestError::Payload))
    ));
    assert_eq!(instances.registered_count().get(), 0);
    let mut invalid: ProjectCandidate =
        serde_json::from_slice(&serde_json::to_vec(source.read().snapshot().document()).unwrap())
            .unwrap();
    invalid.default_tuning = crate::identity::TuningId::try_from(999_999).unwrap();
    assert!(LoadedProject::new(invalid.clone(), CanonicalAssets::default()).is_err());
    for payload in [b"{".to_vec(), serde_json::to_vec(&invalid).unwrap()] {
        host.backend
            .files
            .insert(path("invalid").as_path().to_path_buf(), payload);
        assert!(matches!(
            host.open_saved::<()>(path("invalid"), &mut instances, application_limits()),
            Err(SaveError::Backend(TestError::Payload))
        ));
        assert_eq!(instances.registered_count().get(), 0);
        assert!(host.sessions.iter().all(|slot| slot.state.is_none()));
    }
    host.backend.seed(&path("valid"), &source);
    let mut small = application_limits();
    small.document_bytes = DocumentByteCount::new(0);
    assert!(matches!(
        host.open_saved::<()>(path("valid"), &mut instances, small),
        Err(SaveError::Application(
            OperationAdmissionError::InitialDocumentLimit
        ))
    ));
    assert_eq!(instances.registered_count().get(), 1);
    assert!(host.sessions.iter().all(|slot| slot.state.is_none()));
    let (session, opened) = host
        .open_saved::<()>(path("valid"), &mut instances, application_limits())
        .unwrap();
    assert_eq!(instances.registered_count().get(), 2);
    assert_eq!(
        host.observe(&session, &opened).unwrap().dirty,
        DirtyState::Clean
    );
}

#[cfg(test)]
mod file_root;

#[test]
fn recovered_counter_exhaustion_preserves_offer_and_refuses_before_instance_mint() {
    let mut host = host();
    let data = application();
    let slot = host.backend.historical_line(None).unwrap();
    let bytes = serde_json::to_vec(data.read().snapshot().document()).unwrap();
    host.backend
        .files
        .insert(slot.as_path().to_path_buf(), bytes.clone());
    host.backend.offered = Some(slot.as_path().to_path_buf());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    host.last_recovery = RecoveryIncarnation(u64::MAX);
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    for _ in 0..8 {
        assert!(matches!(
            host.open_recovered::<()>(&offer, &mut instances, application_limits()),
            Err(SaveError::CounterExhausted)
        ));
    }
    assert_eq!(instances.registered_count().get(), 0);
    assert!(host.sessions.iter().all(|slot| slot.state.is_none()));
    assert_eq!(host.offer, Some(offer.incarnation));
    assert_eq!(host.backend.files[slot.as_path()], bytes);
}

#[test]
fn disabled_recovery_preserves_manual_files_and_never_calls_recovery_backend() {
    let mut grants = limits();
    grants.recovery_slots = RecoverySlotCount::new(0);
    let backend = MemoryBackend {
        recovery_policy: RecoveryPolicy::Disabled,
        ..MemoryBackend::default()
    };
    let mut host = SaveHost::new(backend, grants).unwrap();
    let application = application();
    let session = host.register_new(&application).unwrap();
    assert!(matches!(
        host.offer_recovery().unwrap(),
        RecoveryDiscovery::Exhausted
    ));
    assert!(matches!(
        host.request(
            &session,
            &application,
            application.read().snapshot().revision().expected(),
            SaveIntent::Autosave
        ),
        Err(SaveError::RecoveryUnavailable)
    ));
    assert!(host.publish_next(&session).unwrap().is_none());
    for intent in [
        SaveIntent::SaveAs(path("native.ptz.zip")),
        SaveIntent::Save,
        SaveIntent::ExportCopy(path("copy.ptz.zip")),
    ] {
        let request = host
            .request(
                &session,
                &application,
                application.read().snapshot().revision().expected(),
                intent,
            )
            .unwrap();
        let publication = host.publish_next(&session).unwrap().unwrap();
        assert_eq!(publication.request, request);
        assert!(publication.cleanup.is_empty());
        assert_eq!(
            host.observe(&session, &application).unwrap().dirty,
            DirtyState::Clean
        );
    }
    let closed = host
        .close(&session, &application, CloseDisposition::Discard)
        .unwrap();
    assert_eq!(host.backend.recovery_calls, 0);
    assert_eq!(host.backend.writes.len(), 3);
    assert!(closed.cleanup.is_empty());
    assert!(closed.warning.is_none());
}

#[test]
fn disabled_recovery_policy_is_fixed_at_construction_and_allows_distinct_untitled_documents() {
    let backend = MemoryBackend {
        recovery_policy: RecoveryPolicy::Disabled,
        ..MemoryBackend::default()
    };
    let mut host = SaveHost::new(backend, limits()).unwrap();
    let first = application();
    let second = application();
    let first_session = host.register_new(&first).unwrap();
    let second_session = host.register_new(&second).unwrap();
    host.backend.recovery_policy = RecoveryPolicy::Enabled;
    assert!(matches!(
        host.offer_recovery().unwrap(),
        RecoveryDiscovery::Exhausted
    ));
    for (session, application) in [(&first_session, &first), (&second_session, &second)] {
        assert!(matches!(
            host.request(
                session,
                application,
                application.read().snapshot().revision().expected(),
                SaveIntent::Autosave
            ),
            Err(SaveError::RecoveryUnavailable)
        ));
        let closed = host
            .close(session, application, CloseDisposition::Discard)
            .unwrap();
        assert!(closed.cleanup.is_empty());
        assert!(closed.warning.is_none());
    }
    assert_eq!(host.backend.recovery_calls, 0);
}

#[test]
fn recovered_capture_publication_never_becomes_manual_saved_authority() {
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
    let mut host = host();
    let seed = application();
    let slot = host.backend.historical_line(None).unwrap();
    host.backend.seed(
        &SavePath::try_from(slot.as_path().to_path_buf()).unwrap(),
        &seed,
    );
    let capture = crate::format::PublicationId::from([9; 32]);
    host.backend
        .publications
        .insert(slot.as_path().into(), capture);
    assert_eq!(
        host.backend.decode(slot.as_path()).unwrap().publication(),
        Some(capture)
    );
    host.backend.offered = Some(slot.as_path().into());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    let recovered = host
        .open_recovered::<()>(&offer, &mut instances, application_limits())
        .unwrap();
    let observed = host
        .observe(&recovered.session, &recovered.application)
        .unwrap();
    assert_eq!(observed.saved_publication, None);
    assert_eq!(observed.recovery_base_publication, None);
    assert_eq!(
        observed.saved_marker_validity,
        SavedMarkerValidity::NoMarker
    );
    assert_eq!(observed.dirty, DirtyState::Unsaved);
}

#[test]
fn uncertain_manual_replacement_retains_only_the_recovery_base_witness() {
    use crate::format::PublicationId;
    for intent in [
        SaveIntent::Save,
        SaveIntent::SaveAs(path("other")),
        SaveIntent::ExportCopy(path("copy")),
    ] {
        let mut host = host();
        host.recovery_policy = RecoveryPolicy::Disabled;
        let seed = application();
        let source = path("native");
        let original = PublicationId::from([13; 32]);
        host.backend.seed(&source, &seed);
        host.backend
            .publications
            .insert(source.as_path().into(), original);
        let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
        let (session, application) = host
            .open_saved::<()>(source, &mut instances, application_limits())
            .unwrap();
        let loaded = host.observe(&session, &application).unwrap();
        assert_eq!(loaded.saved_publication, Some(original));
        assert_eq!(loaded.recovery_base_publication, Some(original));
        let replaces_active = matches!(intent, SaveIntent::Save);
        host.backend.fail_durability = true;
        let _request = request(&mut host, &session, &application, intent);
        assert!(matches!(
            host.publish_next(&session).unwrap_err().cause,
            SaveError::ReplacedWithoutDurability { .. }
        ));
        let uncertain = host.observe(&session, &application).unwrap();
        assert_eq!(uncertain.recovery_base_publication, Some(original));
        assert_eq!(
            uncertain.saved_publication,
            if replaces_active {
                None
            } else {
                Some(original)
            }
        );
        assert_eq!(
            uncertain.saved_marker_validity,
            if replaces_active {
                SavedMarkerValidity::Invalidated
            } else {
                SavedMarkerValidity::Current
            }
        );
        // An unrelated export never substitutes its publication for the base.
        host.backend.fail_durability = false;
        let _request = request(
            &mut host,
            &session,
            &application,
            SaveIntent::ExportCopy(path("export")),
        );
        let _receipt = publish(&mut host, &session);
        assert_eq!(
            host.observe(&session, &application)
                .unwrap()
                .recovery_base_publication,
            Some(original)
        );
        // A successful write from this unversioned development backend explicitly
        // replaces the old witness with its actual absence, never a fabricated ID.
        let _request = request(&mut host, &session, &application, SaveIntent::Save);
        let _receipt = publish(&mut host, &session);
        let saved = host.observe(&session, &application).unwrap();
        assert_eq!(saved.recovery_base_publication, None);
        assert_eq!(saved.saved_marker_validity, SavedMarkerValidity::Current);
    }
}

#[test]
fn failed_line_allocation_requires_explicit_retry_and_never_blocks_manual_save() {
    let mut host = host();
    let application = application();
    let id = host.register_new(&application).unwrap();
    let seed = host
        .state(host.session_index(&id).unwrap())
        .unwrap()
        .recovery_seed
        .unwrap();
    assert!(host.backend.allocated_seeds.is_empty());
    host.backend.fail_probe = true;
    let _request = request(&mut host, &id, &application, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&id).unwrap_err().cause,
        SaveError::Backend(TestError::Injected)
    ));
    let calls = host.backend.recovery_calls;
    assert!(
        host.observe(&id, &application)
            .unwrap()
            .recovery_allocation_failed
    );
    let _request = request(&mut host, &id, &application, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&id).unwrap_err().cause,
        SaveError::RecoveryUnavailable
    ));
    assert_eq!(host.backend.recovery_calls, calls);
    initial_save(&mut host, &id, &application, "save-with-failed-allocation");
    assert_eq!(host.backend.recovery_calls, calls);
    host.backend.fail_probe = false;
    host.retry_recovery_allocation(&id).unwrap();
    let _request = request(&mut host, &id, &application, SaveIntent::Autosave);
    let _publication = publish(&mut host, &id);
    assert_eq!(host.backend.allocated_seeds, vec![seed, seed]);
    assert!(
        !host
            .observe(&id, &application)
            .unwrap()
            .recovery_allocation_failed
    );
}

#[test]
fn inspection_capacity_and_discard_never_take_another_offers_gate_or_session_line() {
    let mut configured = limits();
    configured.recovery_slots = RecoverySlotCount::new(1);
    configured.recovery_inspections = RecoverySlotCount::new(2);
    let mut host = SaveHost::new(MemoryBackend::default(), configured).unwrap();
    let application = application();
    let first = path("recovery/inspection");
    host.backend.seed(&first, &application);
    host.backend.offered = Some(first.as_path().into());
    host.backend.offered_kind = Some(RecoveryOfferKind::Inspection);
    assert!(matches!(
        host.offer_recovery().unwrap(),
        RecoveryDiscovery::Inspection(_)
    ));
    let inspection = host.recovery_inspections().next().unwrap();
    let session = host.register_new(&application).unwrap();
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    let second = path("recovery/ordinary-offer");
    host.backend.seed(&second, &application);
    host.backend.offered = Some(second.as_path().into());
    let ordinary = ordinary_offer(host.offer_recovery().unwrap());
    let _discarded = host.discard_offer(&inspection).unwrap();
    assert!(
        host.observe(&session, &application)
            .unwrap()
            .recovery_blocked_by_offer
    );
    assert!(host.backend.files.contains_key(second.as_path()));
    let _discarded = host.discard_offer(&ordinary).unwrap();
    assert!(
        !host
            .observe(&session, &application)
            .unwrap()
            .recovery_blocked_by_offer
    );
}

#[test]
fn abandoning_inspection_frees_capacity_without_touching_files_or_another_offer() {
    let mut configured = limits();
    configured.recovery_inspections = RecoverySlotCount::new(2);
    let mut host = SaveHost::new(MemoryBackend::default(), configured).unwrap();
    let application = application();
    let first = path("recovery/abandoned-inspection");
    host.backend.seed(&first, &application);
    host.backend.offered = Some(first.as_path().into());
    host.backend.offered_kind = Some(RecoveryOfferKind::Inspection);
    assert!(matches!(
        host.offer_recovery().unwrap(),
        RecoveryDiscovery::Inspection(_)
    ));
    let inspection = host.recovery_inspections().next().unwrap();
    let second = path("recovery/unanswered");
    host.backend.seed(&second, &application);
    host.backend.offered = Some(second.as_path().into());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    let calls = host.backend.recovery_calls;
    let receipt = host.abandon_recovery(&inspection).unwrap();
    assert_eq!(receipt.recovery, inspection);
    assert!(receipt.session.is_none());
    assert_eq!(host.backend.recovery_calls, calls);
    assert!(host.backend.files.contains_key(first.as_path()));
    assert_eq!(host.offer, Some(offer.incarnation));
    assert!(matches!(
        host.retry_cleanup(&inspection),
        Err(SaveError::ExpiredRecovery)
    ));
    let _abandoned = host.abandon_recovery(&offer).unwrap();
    host.backend.offered = Some(second.as_path().into());
    assert!(matches!(
        host.offer_recovery().unwrap(),
        RecoveryDiscovery::Offer(_)
    ));
}

#[test]
fn abandoning_closed_cleanup_releases_the_slot_and_preserves_its_capture() {
    let mut configured = limits();
    configured.recovery_slots = RecoverySlotCount::new(1);
    let mut host = SaveHost::new(MemoryBackend::default(), configured).unwrap();
    let application = application();
    let session = host.register_new(&application).unwrap();
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    host.backend.fail_cleanup = true;
    let closed = host
        .close(&session, &application, CloseDisposition::Discard)
        .unwrap();
    assert!(matches!(closed.cleanup[0], RecoveryCleanup::Failed { .. }));
    let cleanup = host.pending_cleanup().next().unwrap();
    let retained = host.backend.files.len();
    let receipt = host.abandon_recovery(&cleanup).unwrap();
    assert!(receipt.session.is_none());
    assert_eq!(host.backend.files.len(), retained);
    assert!(host.pending_cleanup().next().is_none());
    let next = host.register_new(&application).unwrap();
    let _request = request(&mut host, &next, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &next);
    assert_eq!(host.backend.files.len(), retained + 1);
}

#[test]
fn abandoning_a_live_line_requires_explicit_retry_and_preserves_manual_saves() {
    let mut host = host();
    let application = application();
    let session = host.register_new(&application).unwrap();
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    let old = host.session_recovery(&session).unwrap().unwrap();
    let receipt = host.abandon_recovery(&old).unwrap();
    assert_eq!(receipt.session.as_ref(), Some(&session));
    let calls = host.backend.recovery_calls;
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::RecoveryUnavailable
    ));
    initial_save(&mut host, &session, &application, "save-after-abandonment");
    assert_eq!(host.backend.recovery_calls, calls);
    assert!(host.session_recovery(&session).unwrap().is_none());
    let retained = host.backend.files.len();
    host.retry_recovery_allocation(&session).unwrap();
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    assert_ne!(host.session_recovery(&session).unwrap().unwrap(), old);
    assert_eq!(host.backend.files.len(), retained + 1);
    assert_eq!(host.backend.allocated_seeds.len(), 2);
    assert_ne!(
        host.backend.allocated_seeds[0],
        host.backend.allocated_seeds[1]
    );
    assert!(matches!(
        host.abandon_recovery(&old),
        Err(SaveError::ExpiredRecovery)
    ));
}

#[test]
fn uncertain_autosave_retains_the_returned_capability_for_the_next_mutation() {
    let mut host = host();
    let application = application();
    let session = host.register_new(&application).unwrap();
    host.backend.uncertain_write = true;
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::RecoveryUncertain {
            source: TestError::Injected,
            ..
        }
    ));
    let uncertain = host.session_recovery(&session).unwrap().unwrap();
    let row = host
        .recovery
        .iter()
        .flatten()
        .find(|row| row.incarnation == uncertain.incarnation)
        .unwrap();
    assert_eq!(
        row.head.as_ref(),
        host.backend.heads.get(row.line.as_path())
    );
    assert!(row.present);
    host.backend.uncertain_write = false;
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    assert_ne!(host.session_recovery(&session).unwrap().unwrap(), uncertain);
}

#[test]
fn uncertain_discard_releases_its_gate_but_retains_custody_and_exact_retry_capability() {
    let mut host = host();
    let application = application();
    let original = path("recovery/uncertain-discard");
    host.backend.seed(&original, &application);
    host.backend.offered = Some(original.as_path().into());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    host.backend.uncertain_cleanup = true;
    assert!(matches!(
        host.discard_offer(&offer).unwrap(),
        RecoveryCleanup::Failed {
            error: TestError::Injected,
            ..
        }
    ));
    assert!(host.offer.is_none());
    assert_eq!(
        host.recovery_inspections().collect::<Vec<_>>(),
        vec![offer.clone()]
    );
    assert_eq!(
        host.pending_cleanup().collect::<Vec<_>>(),
        vec![offer.clone()]
    );
    assert!(host.backend.files.contains_key(original.as_path()));
    let second = path("recovery/second-unanswered");
    host.backend.seed(&second, &application);
    host.backend.offered = Some(second.as_path().into());
    let unanswered = ordinary_offer(host.offer_recovery().unwrap());
    host.backend.uncertain_cleanup = false;
    assert!(matches!(
        host.retry_cleanup(&offer).unwrap(),
        RecoveryCleanup::Removed(_)
    ));
    assert_eq!(host.offer, Some(unanswered.incarnation));
    assert!(!host.backend.files.contains_key(original.as_path()));
    assert!(host.backend.files.contains_key(second.as_path()));
}

#[test]
fn failed_partial_allocation_can_be_explicitly_abandoned_without_cache_io() {
    let mut host = host();
    let application = application();
    let session = host.register_new(&application).unwrap();
    assert!(matches!(
        host.abandon_recovery_allocation(&session),
        Err(SaveError::NoFailedRecoveryAllocation)
    ));
    host.backend.fail_probe = true;
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    assert!(host.publish_next(&session).is_err());
    let calls = host.backend.recovery_calls;
    host.retry_recovery_allocation(&session).unwrap();
    let receipt = host.abandon_recovery_allocation(&session).unwrap();
    assert_eq!(receipt.session, session);
    assert_eq!(receipt.seed, host.backend.allocated_seeds[0]);
    assert_eq!(host.backend.recovery_calls, calls);
    assert!(
        host.observe(&session, &application)
            .unwrap()
            .recovery_allocation_failed
    );
    assert!(matches!(
        host.abandon_recovery_allocation(&session),
        Err(SaveError::NoFailedRecoveryAllocation)
    ));
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::RecoveryUnavailable
    ));
    assert_eq!(host.backend.recovery_calls, calls);
    host.backend.fail_probe = false;
    host.retry_recovery_allocation(&session).unwrap();
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    assert_ne!(host.backend.allocated_seeds[1], receipt.seed);
    assert!(matches!(
        host.abandon_recovery_allocation(&session),
        Err(SaveError::NoFailedRecoveryAllocation)
    ));
}

fn ordinary_offer(discovery: RecoveryDiscovery) -> RecoveryId {
    let RecoveryDiscovery::Offer(id) = discovery else {
        panic!("ordinary offer expected: {discovery:?}");
    };
    id
}

#[test]
fn closing_or_replacing_reports_a_failed_allocation_even_after_retry_is_requested() {
    for replace in [false, true] {
        let mut host = host();
        let application = application();
        let session = host.register_new(&application).unwrap();
        host.backend.fail_probe = true;
        let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
        assert!(host.publish_next(&session).is_err());
        let seed = host.backend.allocated_seeds[0];
        host.retry_recovery_allocation(&session).unwrap();
        let calls = host.backend.recovery_calls;
        let closed = if replace {
            host.replace_new::<_, ()>(&session, &application, CloseDisposition::Discard, || {
                Ok(crate::authoring::operations::tests::core())
            })
            .unwrap()
            .closed
        } else {
            host.close(&session, &application, CloseDisposition::Discard)
                .unwrap()
        };
        let abandoned = closed.abandoned_allocation.unwrap();
        assert_eq!(abandoned.seed, seed);
        assert_eq!(abandoned.session, session);
        assert_eq!(host.backend.recovery_calls, calls);
    }
}

#[test]
fn discovery_distinguishes_inspection_from_exhaustion_before_a_later_offer() {
    let mut host = host();
    let application = application();
    let first = path("recovery/discovery-inspection");
    host.backend.seed(&first, &application);
    host.backend.offered = Some(first.as_path().into());
    host.backend.offered_kind = Some(RecoveryOfferKind::Inspection);
    let RecoveryDiscovery::Inspection(inspection) = host.offer_recovery().unwrap() else {
        panic!("inspection must not look exhausted");
    };
    let second = path("recovery/discovery-offer");
    host.backend.seed(&second, &application);
    host.backend.offered = Some(second.as_path().into());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    let _discarded = host.discard_offer(&offer).unwrap();
    assert!(matches!(
        host.offer_recovery().unwrap(),
        RecoveryDiscovery::Exhausted
    ));
    assert_eq!(
        host.recovery_inspections().collect::<Vec<_>>(),
        vec![inspection]
    );
}

#[test]
fn durable_autosave_with_cleanup_failure_retains_capability_and_names_maintenance_failure() {
    let mut host = host();
    let application = application();
    let session = host.register_new(&application).unwrap();
    host.backend.pending_write_cleanup = true;
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::RecoveryCleanupPending {
            source: TestError::Injected,
            ..
        }
    ));
    let id = host.session_recovery(&session).unwrap().unwrap();
    let row = host
        .recovery
        .iter()
        .flatten()
        .find(|row| row.incarnation == id.incarnation)
        .unwrap();
    assert!(row.present);
    assert_eq!(
        row.head.as_ref(),
        host.backend.heads.get(row.line.as_path())
    );
    host.backend.pending_write_cleanup = false;
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
}

#[test]
fn durable_retirement_with_pending_cleanup_retains_exact_retry_without_a_live_capture() {
    let mut host = host();
    let application = application();
    let original = path("recovery/pending-cleanup");
    host.backend.seed(&original, &application);
    host.backend.offered = Some(original.as_path().into());
    let offer = ordinary_offer(host.offer_recovery().unwrap());
    host.backend.pending_cleanup = true;
    assert!(matches!(
        host.discard_offer(&offer).unwrap(),
        RecoveryCleanup::Failed { .. }
    ));
    assert!(host.offer.is_none());
    let row = host
        .recovery
        .iter()
        .flatten()
        .find(|row| row.incarnation == offer.incarnation)
        .unwrap();
    assert!(!row.present);
    assert_eq!(
        row.head.as_ref(),
        host.backend.heads.get(original.as_path())
    );
    assert_eq!(
        host.pending_cleanup().collect::<Vec<_>>(),
        vec![offer.clone()]
    );
    host.backend.pending_cleanup = false;
    assert!(matches!(
        host.retry_cleanup(&offer).unwrap(),
        RecoveryCleanup::Removed(_)
    ));
}

#[test]
fn close_retains_durably_retired_pending_cleanup_and_its_receipt() {
    let mut host = host();
    let application = application();
    let session = host.register_new(&application).unwrap();
    let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
    let _published = publish(&mut host, &session);
    host.backend.pending_cleanup = true;
    let _request = request(
        &mut host,
        &session,
        &application,
        SaveIntent::SaveAs(path("pending-close")),
    );
    let published = publish(&mut host, &session);
    let RecoveryCleanup::Failed { id, .. } = published.cleanup.into_iter().next().unwrap() else {
        panic!("pending cleanup");
    };
    let closed = host
        .close(&session, &application, CloseDisposition::Clean)
        .unwrap();
    assert!(
        matches!(closed.cleanup.as_slice(), [RecoveryCleanup::Failed { id: retained, .. }] if retained == &id)
    );
    assert_eq!(host.pending_cleanup().collect::<Vec<_>>(), vec![id.clone()]);
    host.backend.pending_cleanup = false;
    assert!(matches!(
        host.retry_cleanup(&id).unwrap(),
        RecoveryCleanup::Removed(_)
    ));
}

#[test]
fn incomplete_autosave_reports_the_superseded_cleanup_identity() {
    for uncertain in [false, true] {
        let mut host = host();
        let application = application();
        let session = host.register_new(&application).unwrap();
        let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
        let _published = publish(&mut host, &session);
        host.backend.pending_cleanup = true;
        let _request = request(
            &mut host,
            &session,
            &application,
            SaveIntent::SaveAs(path("superseded")),
        );
        let published = publish(&mut host, &session);
        let RecoveryCleanup::Failed { id, .. } = published.cleanup.into_iter().next().unwrap()
        else {
            panic!("pending cleanup");
        };
        host.backend.uncertain_write = uncertain;
        host.backend.pending_write_cleanup = !uncertain;
        let _request = request(&mut host, &session, &application, SaveIntent::Autosave);
        let cause = host.publish_next(&session).unwrap_err().cause;
        let superseded = match cause {
            SaveError::RecoveryUncertain { superseded, .. } if uncertain => superseded,
            SaveError::RecoveryCleanupPending { superseded, .. } if !uncertain => superseded,
            other => panic!("unexpected failure: {other:?}"),
        };
        assert_eq!(superseded, Some(id));
        assert_eq!(host.pending_cleanup().count(), 0);
    }
}
