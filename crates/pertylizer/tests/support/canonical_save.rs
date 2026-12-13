//! Test-only codec: real atomic writes of canonical DTOs, not a native V2 format.
use super::*;
use pertylizer::io::{AtomicWriteError, atomic};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use synth_project_v2::{
    authoring::{
        operations::{CanonicalCapture, HistoryStateId},
        save::*,
    },
    snapshot_storage::SnapshotStorageBytes,
};

#[derive(Debug, thiserror::Error)]
enum WriteError {
    #[error(transparent)]
    Atomic(#[from] AtomicWriteError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Asset(#[from] synth_project_v2::assets::AssetError),
    #[error(transparent)]
    Publication(#[from] synth_project_v2::format::PublicationError),
    #[error(
        "the development fixture has no manual publication witness; recover explicitly as unsaved"
    )]
    NoPublication,
    #[error("injected payload failure")]
    Injected,
    #[error("test writer synchronization failed")]
    Synchronization,
    #[error("reserved recovery destination or full test receipt storage")]
    Capacity,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct FixtureGeneration(synth_project_v2::format::PublicationId);
#[derive(Debug, Clone, PartialEq, Eq)]
struct FixtureHead {
    generation: FixtureGeneration,
    bytes: Option<Vec<u8>>,
}
struct FileBackend {
    heads: std::collections::BTreeMap<PathBuf, FixtureHead>,
    cache: PathBuf,
    fail_payload: Arc<AtomicBool>,
    pause: Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>,
    received: Arc<Mutex<Vec<Trace>>>,
}
// Self-contained fixture archive. This is deliberately not a native V2 codec.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AssetPayload {
    id: synth_project_v2::assets::AssetId,
    encoding: synth_project_v2::assets::AssetEncoding,
    bytes: Vec<u8>,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    fixture_format: String,
    document: serde_json::Value,
    assets: Vec<AssetPayload>,
    original: Option<PathBuf>,
}
impl Archive {
    fn capture(capture: &CanonicalCapture, original: Option<&SavePath>) -> Self {
        Self {
            fixture_format: "canonical-save-test-only-1".into(),
            document: serde_json::to_value(capture.snapshot().document()).unwrap(),
            assets: capture
                .snapshot()
                .assets()
                .iter()
                .map(|a| AssetPayload {
                    id: a.id(),
                    encoding: a.encoding(),
                    bytes: a.bytes().into(),
                })
                .collect(),
            original: original.map(|p| p.as_path().into()),
        }
    }
    fn loaded(&self) -> Result<LoadedProject, WriteError> {
        if self.fixture_format != "canonical-save-test-only-1" {
            return Err(WriteError::Capacity);
        }
        let candidate: ProjectCandidate = serde_json::from_value(self.document.clone())?;
        let assets = self
            .assets
            .iter()
            .map(|a| {
                synth_project_v2::assets::CanonicalAsset::from_claimed_bytes(
                    a.id,
                    a.encoding,
                    a.bytes.clone().into_boxed_slice(),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let assets = CanonicalAssets::default()
            .admit_batch(assets)
            .map_err(|_| WriteError::Capacity)?;
        LoadedProject::new(candidate, assets).map_err(|_| WriteError::Capacity)
    }
}
#[derive(Debug)]
struct Trace {
    revision: synth_project_v2::authoring::revision::ProjectRevision,
    state: HistoryStateId,
    archive: Archive,
}
fn archive(path: &Path) -> Archive {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
#[cfg(unix)]
fn metadata(path: &Path) -> Result<Option<fs::Metadata>, std::io::Error> {
    match fs::metadata(path) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
fn resolved(path: &Path) -> Result<PathBuf, std::io::Error> {
    match path.canonicalize() {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path
                .parent()
                .ok_or_else(|| std::io::Error::other("no parent"))?
                .canonicalize()?;
            let name = path
                .file_name()
                .ok_or_else(|| std::io::Error::other("no file name"))?;
            Ok(parent.join(name))
        }
        Err(error) => Err(error),
    }
}
impl FileBackend {
    fn validate_slot(&self, slot: &RecoverySlot) -> Result<(), WriteError> {
        if slot.as_path().parent() != Some(self.cache.as_path()) {
            return Err(WriteError::Capacity);
        }
        Ok(())
    }
    fn write(
        &mut self,
        destination: &Path,
        capture: &CanonicalCapture,
        original: Option<&SavePath>,
    ) -> Result<(), WriteError> {
        let mut received = self
            .received
            .lock()
            .map_err(|_| WriteError::Synchronization)?;
        if received.len() >= received.capacity() {
            return Err(WriteError::Capacity);
        }
        let value = Archive::capture(capture, original);
        let pause = self.pause.take();
        let fail = self.fail_payload.load(Ordering::Acquire);
        atomic::write_with(destination, |file| -> Result<(), WriteError> {
            if fail {
                file.write_all(b"partial failure")?;
                return Err(WriteError::Injected);
            }
            serde_json::to_writer(file, &value)?;
            if let Some((started, finish)) = pause {
                started.send(()).map_err(|_| WriteError::Synchronization)?;
                finish
                    .recv_timeout(Duration::from_secs(15))
                    .map_err(|_| WriteError::Synchronization)?;
            }
            Ok(())
        })?;
        received.push(Trace {
            revision: capture.snapshot().revision(),
            state: capture.history_state(),
            archive: value,
        });
        Ok(())
    }
}
impl SaveBackend for FileBackend {
    type Error = WriteError;
    type RecoveryLine = RecoverySlot;
    type RecoveryHead = FixtureHead;
    fn admit_project_path(&mut self, path: &SavePath) -> Result<(), WriteError> {
        if resolved(path.as_path())?.starts_with(&self.cache) {
            Err(WriteError::Capacity)
        } else {
            Ok(())
        }
    }
    fn offered_recovery(
        &mut self,
    ) -> Result<Option<BackendRecoveryOffer<RecoverySlot, FixtureHead>>, WriteError> {
        let mut entries = fs::read_dir(&self.cache)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort();
        let Some(path) = entries
            .into_iter()
            .find(|path| !self.heads.contains_key(path))
        else {
            return Ok(None);
        };
        let head = self.fixture_head(&path)?;
        let line = RecoverySlot::new(SavePath::try_from(path).map_err(|_| WriteError::Capacity)?);
        Ok(Some(BackendRecoveryOffer {
            line,
            head,
            kind: RecoveryOfferKind::Ordinary,
        }))
    }
    fn load_project(&mut self, path: &SavePath) -> Result<LoadedProject, WriteError> {
        let value: Archive = serde_json::from_slice(&fs::read(path.as_path())?)?;
        value.loaded()
    }
    fn load_recovery(
        &mut self,
        slot: &RecoverySlot,
        head: &FixtureHead,
        mode: RecoveryOpenMode,
    ) -> Result<RecoveryRead<WriteError>, WriteError> {
        self.validate_slot(slot)?;
        self.check_fixture_head(slot, Some(head))?;
        let value: Archive = serde_json::from_slice(&fs::read(slot.as_path())?)?;
        if mode == RecoveryOpenMode::Reconnect && value.original.is_some() {
            return Ok(RecoveryRead::Inspection(WriteError::NoPublication));
        }
        Ok(RecoveryRead::Ready {
            project: Box::new(value.loaded()?),
            connection: RecoveryConnection::Untitled,
        })
    }
    fn normalize_destination(
        &mut self,
        _: &CanonicalCapture,
        path: &SavePath,
    ) -> Result<SavePath, WriteError> {
        if path.as_path().starts_with(&self.cache) {
            return Err(WriteError::Capacity);
        }
        SavePath::try_from(path.as_path().to_path_buf()).map_err(|_| WriteError::Capacity)
    }
    fn same_destination(&mut self, left: &SavePath, right: &SavePath) -> Result<bool, WriteError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let (Some(a), Some(b)) = (metadata(left.as_path())?, metadata(right.as_path())?)
                && (a.dev(), a.ino()) == (b.dev(), b.ino())
            {
                return Ok(true);
            }
        }
        Ok(resolved(left.as_path())? == resolved(right.as_path())?)
    }
    fn write_project(
        &mut self,
        destination: &SavePath,
        capture: &CanonicalCapture,
        _witness: synth_project_v2::authoring::save::DestinationWitness,
    ) -> Result<ProjectWriteOutcome<WriteError>, WriteError> {
        self.write(destination.as_path(), capture, None)?;
        #[cfg(unix)]
        {
            let result = destination
                .as_path()
                .parent()
                .ok_or_else(|| std::io::Error::other("save destination has no parent"))
                .and_then(fs::File::open)
                .and_then(|directory| directory.sync_all());
            if let Err(error) = result {
                return Ok(ProjectWriteOutcome::ReplacedWithoutDurability {
                    publication: None,
                    source: error.into(),
                });
            }
        }
        // This remains a development fixture, not non-Unix crash qualification.
        Ok(ProjectWriteOutcome::Durable { publication: None })
    }
    fn new_recovery_line(
        &mut self,
        identity: RecoveryLineSeed,
    ) -> Result<RecoverySlot, WriteError> {
        Ok(RecoverySlot::new(
            SavePath::try_from(self.cache.join(identity.to_string()))
                .map_err(|_| WriteError::Capacity)?,
        ))
    }
    fn write_recovery(
        &mut self,
        slot: &RecoverySlot,
        head: Option<&FixtureHead>,
        original: Option<&SavePath>,
        _: Option<synth_project_v2::format::PublicationId>,
        capture: &CanonicalCapture,
    ) -> Result<RecoveryMutation<FixtureHead, WriteError>, WriteError> {
        self.validate_slot(slot)?;
        self.check_fixture_head(slot, head)?;
        self.write(slot.as_path(), capture, original)?;
        Ok(RecoveryMutation::Durable(
            self.fixture_head(slot.as_path())?,
        ))
    }
    fn retire_recovery(
        &mut self,
        slot: &RecoverySlot,
        head: &FixtureHead,
    ) -> Result<RecoveryMutation<FixtureHead, WriteError>, WriteError> {
        self.validate_slot(slot)?;
        self.check_fixture_head(slot, Some(head))?;
        if head.bytes.is_some() {
            fs::remove_file(slot.as_path())?;
        }
        Ok(RecoveryMutation::Durable(
            self.fixture_head(slot.as_path())?,
        ))
    }
}
impl FileBackend {
    fn fixture_head(&mut self, path: &Path) -> Result<FixtureHead, WriteError> {
        let bytes = match fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let head = FixtureHead {
            generation: FixtureGeneration(synth_project_v2::format::PublicationId::generate()?),
            bytes,
        };
        self.heads.insert(path.into(), head.clone());
        Ok(head)
    }
    fn check_fixture_head(
        &self,
        slot: &RecoverySlot,
        expected: Option<&FixtureHead>,
    ) -> Result<(), WriteError> {
        if self.heads.get(slot.as_path()) != expected {
            return Err(WriteError::Capacity);
        }
        let actual = match fs::read(slot.as_path()) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if actual.as_ref() != expected.and_then(|head| head.bytes.as_ref()) {
            return Err(WriteError::Capacity);
        }
        Ok(())
    }
}
fn recovery_file(root: &Path) -> PathBuf {
    let entries = fs::read_dir(root.join("recovery"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    entries[0].clone()
}

fn limits() -> ApplicationLimits {
    ApplicationLimits {
        operations: OperationCount::new(8),
        document_bytes: DocumentByteCount::new(1_000_000),
        history_units: HistoryUnitCount::new(8),
        history_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
        restoration_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
        retained_asset_bytes: RetainedAssetByteCount::new(16 << 20),
        preparation_bytes: PreparationByteCount::new(4_000_000),
        copy_entities: synth_project_v2::authoring::copy::CopyEntityCount::new(4096),
        copy_choices: synth_project_v2::authoring::copy::CopyChoiceCount::new(4096),
    }
}
fn save_limits() -> SaveLimits {
    SaveLimits {
        sessions: SaveSessionCount::new(4),
        queued_per_session: SaveQueueCount::new(8),
        recovery_slots: RecoverySlotCount::new(8),
        recovery_inspections: RecoverySlotCount::new(8),
        storage: SnapshotStorageBytes::new(32 << 20),
        capture_storage: SnapshotStorageBytes::new(16 << 20),
        receipt_storage: SnapshotStorageBytes::new(1 << 20),
    }
}
fn path(path: PathBuf) -> SavePath {
    SavePath::try_from(path).unwrap()
}
fn backend(root: &Path) -> FileBackend {
    let cache = root.join("recovery");
    fs::create_dir_all(&cache).unwrap();
    FileBackend {
        heads: std::collections::BTreeMap::new(),
        cache,
        fail_payload: Arc::new(AtomicBool::new(false)),
        pause: None,
        received: Arc::new(Mutex::new(Vec::with_capacity(32))),
    }
}
fn write_request<P>(
    host: &mut SaveHost<FileBackend>,
    id: &SaveSessionId,
    service: &ApplicationService<P>,
    intent: SaveIntent,
) {
    let _request = host
        .request(
            id,
            service,
            service.read().snapshot().revision().expected(),
            intent,
        )
        .unwrap();
}

struct StopRender(Arc<AtomicBool>);
impl Drop for StopRender {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[test]
fn canonical_save_remains_pinned_while_edits_and_real_audio_render_during_atomic_write() {
    let directory = tempfile::tempdir().unwrap();
    let mut service =
        ApplicationService::<PreparedRuntime>::new(ApplicationCore::new(open(), limits()).unwrap());
    let original = service.read().snapshot().clone();
    let rollback = service
        .capture(
            original.revision().expected(),
            SnapshotStorageBytes::new(16 << 20),
        )
        .unwrap();
    let ticket = service.begin_compilation().unwrap().unwrap();
    let runtime = prepare(ticket.snapshot().clone()).unwrap();
    let _complete = service.finish_compilation(ticket, Ok(runtime)).unwrap();
    let (mut runtime, token) = service.take_activation().unwrap().unwrap().into_parts();
    service.confirm_activation(token).unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let mut backend = backend(directory.path());
    backend.pause = Some((started_tx, finish_rx));
    let traces = Arc::clone(&backend.received);
    let mut host = SaveHost::new(backend, save_limits()).unwrap();
    let session = host.register_new(&service).unwrap();
    let target = directory.path().join("canonical.test");
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::SaveAs(path(target.clone())),
    );
    let publishing = session.clone();
    let writer = std::thread::spawn(move || {
        let publication = host.publish_next(&publishing).unwrap().unwrap();
        (host, publication)
    });
    started_rx.recv_timeout(Duration::from_secs(15)).unwrap();
    let graph = &original.document().data().instruments[0].patch.graph;
    let node = graph
        .nodes
        .iter()
        .find(|node| matches!(node.definition, NodeDefinition::Amplifier(_)))
        .unwrap()
        .id;
    let result = service
        .execute(
            original.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetParameterBase {
                graph: graph.id,
                node,
                value: ParameterBaseValue::AmplifierLevel(
                    synth_project_v2::values::LinearGain::try_from(
                        synth_core_v2::Gain::new(0.125).unwrap(),
                    )
                    .unwrap(),
                ),
            }),
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
    // Actual V1 development-projection renderer, continuously processing until
    // the complete atomic writer returns. This is not a native V2 DSP witness.
    let instrument = runtime.nodes.values().next().unwrap().instrument;
    runtime
        .handle
        .send_blocking(EngineCommand::NoteOn {
            note: synth_core::MidiNote::A4,
            velocity: synth_core::Velocity::MAX,
            channel: synth_engine::MidiChannelSelection::CH1,
            instrument_id: Some(instrument),
        })
        .unwrap();
    let running = Arc::new(AtomicBool::new(true));
    let stop = StopRender(Arc::clone(&running));
    let audio_running = Arc::clone(&running);
    let (audio_tx, audio_rx) = mpsc::channel();
    let audio = std::thread::spawn(move || {
        let mut block = [0.0; 128];
        let context = callback();
        let mut audible = false;
        let mut sent = false;
        while audio_running.load(Ordering::Acquire) {
            runtime.engine.process(&mut block, &context);
            assert!(block.iter().all(|v| v.is_finite()));
            audible |= block.iter().any(|v| v.abs() > 0.01);
            if audible && !sent {
                audio_tx.send(()).unwrap();
                sent = true;
            }
        }
        assert!(audible);
    });
    audio_rx.recv_timeout(Duration::from_secs(15)).unwrap();
    let ticket = service.begin_compilation().unwrap().unwrap();
    let _failed = service
        .finish_compilation(
            ticket,
            Err(
                synth_project_v2::authoring::compilation::RuntimeDiagnostics::new(
                    vec![synth_project_v2::authoring::compilation::RuntimeDiagnostic {
        code: synth_project_v2::authoring::compilation::RuntimeDiagnosticCode::CompilationFailed,
        message: "save conformance compile failure".into(),
    }],
                )
                .unwrap(),
            ),
        )
        .unwrap();
    assert!(!target.exists());
    assert!(!audio.is_finished());
    finish_tx.send(()).unwrap();
    let (mut host, published) = writer.join().unwrap();
    assert!(
        !audio.is_finished(),
        "render loop remains live through full writer completion"
    );
    drop(stop);
    audio.join().unwrap();
    assert_eq!(published.revision, original.revision());
    assert_eq!(
        host.observe(&session, &service).unwrap().dirty,
        DirtyState::Dirty
    );
    assert_eq!(
        archive(&target).document,
        serde_json::to_value(original.document()).unwrap()
    );
    assert_eq!(
        service.read().runtime().audible(),
        Some(original.revision())
    );
    // Every following consumer receives the same new named canonical revision.
    let current = service.read().snapshot().clone();
    write_request(&mut host, &session, &service, SaveIntent::Save);
    let saved = host.publish_next(&session).unwrap().unwrap();
    assert_eq!(saved.revision, current.revision());
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::ExportCopy(path(directory.path().join("export.test"))),
    );
    let exported = host.publish_next(&session).unwrap().unwrap();
    assert_eq!(exported.revision, current.revision());
    write_request(&mut host, &session, &service, SaveIntent::Autosave);
    let recovered = host.publish_next(&session).unwrap().unwrap();
    assert_eq!(recovered.revision, current.revision());
    assert_eq!(
        host.observe(&session, &service).unwrap().dirty,
        DirtyState::Clean
    );
    let expected = serde_json::to_value(current.document()).unwrap();
    for output in [
        &target,
        &directory.path().join("export.test"),
        &recovery_file(directory.path()),
    ] {
        assert_eq!(archive(output).document, expected);
    }
    {
        let trace = traces.lock().unwrap();
        assert_eq!(trace.len(), 4);
        assert_eq!(trace[0].revision, original.revision());
        for item in &trace[1..] {
            assert_eq!(item.revision, current.revision());
            assert_eq!(item.state, saved.history_state);
            assert_eq!(item.archive.document, expected);
            assert!(item.archive.assets.is_empty());
        }
    }
    let prepared = service
        .prepare_rollback(current.revision().expected(), &rollback)
        .unwrap();
    let synth_project_v2::authoring::application::ApplicationReservation::Ready(reserved) =
        service.reserve(prepared)
    else {
        panic!("rollback ready")
    };
    assert_eq!(
        reserved.publish().schedule().operation().effect(),
        OperationEffect::Complete
    );
    let rolled_back = service.read().snapshot().clone();
    assert_eq!(rolled_back.document(), original.document());
    assert_eq!(
        host.observe(&session, &service).unwrap().dirty,
        DirtyState::Dirty
    );
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::ExportCopy(path(directory.path().join("rollback.test"))),
    );
    let published = host.publish_next(&session).unwrap().unwrap();
    assert_eq!(published.revision, rolled_back.revision());
    assert_eq!(
        archive(&directory.path().join("rollback.test")).document,
        serde_json::to_value(original.document()).unwrap()
    );
}

#[test]
fn real_atomic_failure_and_file_modes_preserve_the_last_successful_saved_marker() {
    let directory = tempfile::tempdir().unwrap();
    let service = ApplicationService::<()>::new(ApplicationCore::new(open(), limits()).unwrap());
    let target = directory.path().join("document.test");
    fs::write(&target, b"previous valid destination").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let faulty = backend(directory.path());
    faulty.fail_payload.store(true, Ordering::Release);
    let failure = Arc::clone(&faulty.fail_payload);
    let mut host = SaveHost::new(faulty, save_limits()).unwrap();
    let session = host.register_new(&service).unwrap();
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::SaveAs(path(target.clone())),
    );
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::Backend(WriteError::Injected)
    ));
    assert_eq!(fs::read(&target).unwrap(), b"previous valid destination");
    assert!(host.active_path(&session).unwrap().is_none());
    assert_eq!(
        host.observe(&session, &service).unwrap().dirty,
        DirtyState::Unsaved
    );
    failure.store(false, Ordering::Release);
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::SaveAs(path(target.clone())),
    );
    let _saved = host.publish_next(&session).unwrap().unwrap();
    assert_eq!(
        host.observe(&session, &service).unwrap().dirty,
        DirtyState::Clean
    );
    let saved_bytes = fs::read(&target).unwrap();
    failure.store(true, Ordering::Release);
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::SaveAs(path(directory.path().join("failed-rebind.test"))),
    );
    assert!(matches!(
        host.publish_next(&session).unwrap_err().cause,
        SaveError::Backend(WriteError::Injected)
    ));
    assert_eq!(
        host.observe(&session, &service).unwrap().dirty,
        DirtyState::Clean
    );
    assert_eq!(
        host.active_path(&session).unwrap().unwrap().as_path(),
        target
    );
    assert_eq!(fs::read(&target).unwrap(), saved_bytes);
    assert!(!directory.path().join("failed-rebind.test").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}

fn import_pcm(service: &mut ApplicationService<()>) {
    use synth_project_v2::{
        assets::{
            CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate,
        },
        authoring::operations::{PcmSampleImport, SampleImportMetadata},
        sampling::{SampleDefaults, SampleOrigin, SampleSource},
    };
    let pcm = CanonicalAsset::from_pcm(
        PcmShape::new(
            SourceSampleRate::try_from(synth_core_v2::DeviceSampleRate::CD_QUALITY).unwrap(),
            SourceChannelCount::try_from(1).unwrap(),
            SourceFrameCount::try_from(262_144).unwrap(),
        ),
        &vec![0.25; 262_144],
    )
    .unwrap();
    let result = service
        .execute(
            service.read().snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::ImportPcmSample(
                PcmSampleImport::new(
                    pcm,
                    None,
                    SampleImportMetadata {
                        name: "Canonical PCM".into(),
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
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
}

#[test]
fn every_real_file_consumer_preserves_pcm_and_protected_reopens_validate_it() {
    let mut instances = OpenInstanceRegistry::new(OpenInstanceCount::new(32));
    use synth_project_v2::authoring::{
        application::ApplicationReservation,
        operations::{DeleteEntity, HistoryUnitCount},
    };
    let directory = tempfile::tempdir().unwrap();
    let mut service =
        ApplicationService::<()>::new(ApplicationCore::new(open(), limits()).unwrap());
    import_pcm(&mut service);
    let capture = service
        .capture(
            service.read().snapshot().revision().expected(),
            save_limits().capture_storage,
        )
        .unwrap();
    let expected = Archive::capture(&capture, None);
    assert_eq!(expected.assets.len(), 1);
    assert_eq!(expected.assets[0].bytes.len(), 1_048_600);
    let adapter = backend(directory.path());
    let traces = Arc::clone(&adapter.received);
    let mut host = SaveHost::new(adapter, save_limits()).unwrap();
    let session = host.register_new(&service).unwrap();
    let target = directory.path().join("pcm.test");
    let copy = directory.path().join("pcm-copy.test");
    // Each actual consumer receives this same named revision, despite later edits.
    for intent in [
        SaveIntent::SaveAs(path(target.clone())),
        SaveIntent::Save,
        SaveIntent::ExportCopy(path(copy.clone())),
        SaveIntent::Autosave,
    ] {
        write_request(&mut host, &session, &service, intent);
    }
    let sample = service
        .read()
        .snapshot()
        .document()
        .data()
        .sampling
        .samples()[0]
        .id();
    let removed = service
        .execute(
            service.read().snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Sample(sample))),
        )
        .unwrap();
    assert_eq!(removed.operation().effect(), OperationEffect::Complete);
    let _trimmed = service.trim_history(HistoryUnitCount::new(2)).unwrap();
    for _ in 0..4 {
        let publication = host.publish_next(&session).unwrap().unwrap();
        assert_eq!(publication.revision, capture.snapshot().revision());
        assert_eq!(publication.history_state, capture.history_state());
    }
    let recovery_path = recovery_file(directory.path());
    for output in [&target, &copy, &recovery_path] {
        let actual = archive(output);
        assert_eq!(actual.document, expected.document);
        assert_eq!(actual.assets, expected.assets);
    }
    assert_eq!(archive(&recovery_path).original, Some(target.clone()));
    {
        let trace = traces.lock().unwrap();
        assert_eq!(trace.len(), 4);
        for item in trace.iter() {
            assert_eq!(item.revision, capture.snapshot().revision());
            assert_eq!(item.state, capture.history_state());
            assert_eq!(item.archive.document, expected.document);
            assert_eq!(item.archive.assets, expected.assets);
        }
    }
    let prepared = service
        .prepare_rollback(service.read().snapshot().revision().expected(), &capture)
        .unwrap();
    let ApplicationReservation::Ready(reserved) = service.reserve(prepared) else {
        panic!("rollback admitted")
    };
    assert_eq!(
        reserved.publish().schedule().operation().effect(),
        OperationEffect::Complete
    );
    let restored = service.read().snapshot().revision();
    assert_ne!(restored, capture.snapshot().revision());
    let rollback_path = directory.path().join("pcm-rollback.test");
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::ExportCopy(path(rollback_path.clone())),
    );
    let published = host.publish_next(&session).unwrap().unwrap();
    assert_eq!(published.revision, restored);
    assert_eq!(archive(&rollback_path).assets, expected.assets);
    let trace = traces.lock().unwrap();
    assert_eq!(trace[4].revision, restored);
    assert_eq!(trace[4].archive.document, expected.document);
    assert_eq!(trace[4].archive.assets, expected.assets);
    drop(trace);
    // Simulate a later process: the bytes alone reconstruct the asset owner.
    drop(host);
    drop(service);
    drop(capture);
    let mut host = SaveHost::new(backend(directory.path()), save_limits()).unwrap();
    let (saved, loaded) = host
        .open_saved::<()>(path(target.clone()), &mut instances, limits())
        .unwrap();
    assert_eq!(
        host.observe(&saved, &loaded).unwrap().dirty,
        DirtyState::Clean
    );
    assert_eq!(
        loaded
            .read()
            .snapshot()
            .assets()
            .iter()
            .next()
            .unwrap()
            .bytes(),
        expected.assets[0].bytes
    );
    assert!(matches!(
        host.open_saved::<()>(path(target.clone()), &mut instances, limits()),
        Err(SaveError::DestinationOwned)
    ));
    let _closed = host
        .close(&saved, &loaded, CloseDisposition::Clean)
        .unwrap();
    let RecoveryDiscovery::Offer(offer) = host.offer_recovery().unwrap() else {
        panic!("ordinary offer expected");
    };
    let SaveRecoveryOpen {
        session: recovered,
        application: recovered_service,
        cleanup,
    } = host
        .open_recovery_unsaved::<()>(&offer, &mut instances, limits())
        .unwrap();
    assert!(cleanup.is_none());
    assert_eq!(
        host.observe(&recovered, &recovered_service).unwrap().dirty,
        DirtyState::Unsaved
    );
    assert!(host.active_path(&recovered).unwrap().is_none());
    assert_eq!(
        recovered_service
            .read()
            .snapshot()
            .assets()
            .iter()
            .next()
            .unwrap()
            .bytes(),
        expected.assets[0].bytes
    );
    // Digest validation rejects corrupt asset bytes before binding a clean marker.
    let mut corrupt = expected;
    corrupt.assets[0].bytes[24] ^= 1;
    let corrupt_path = directory.path().join("corrupt.test");
    fs::write(&corrupt_path, serde_json::to_vec(&corrupt).unwrap()).unwrap();
    assert!(matches!(
        host.open_saved::<()>(path(corrupt_path.clone()), &mut instances, limits()),
        Err(SaveError::Backend(WriteError::Asset(
            synth_project_v2::assets::AssetError::DigestMismatch(_)
        )))
    ));
    corrupt.assets[0].bytes[24] ^= 1;
    fs::write(&corrupt_path, serde_json::to_vec(&corrupt).unwrap()).unwrap();
    let (valid, valid_service) = host
        .open_saved::<()>(path(corrupt_path), &mut instances, limits())
        .unwrap();
    assert_eq!(
        host.observe(&valid, &valid_service).unwrap().dirty,
        DirtyState::Clean
    );
}

#[cfg(unix)]
#[test]
fn real_symlinks_and_hard_links_cannot_overwrite_a_live_document() {
    use std::os::unix::fs::symlink;
    let directory = tempfile::tempdir().unwrap();
    let service = ApplicationService::<()>::new(ApplicationCore::new(open(), limits()).unwrap());
    let mut host = SaveHost::new(backend(directory.path()), save_limits()).unwrap();
    let session = host.register_new(&service).unwrap();
    let target = directory.path().join("live.test");
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::SaveAs(path(target.clone())),
    );
    let _published = host.publish_next(&session).unwrap().unwrap();
    let bytes = fs::read(&target).unwrap();
    let symbolic = directory.path().join("symbolic.test");
    let hard = directory.path().join("hard.test");
    symlink(&target, &symbolic).unwrap();
    fs::hard_link(&target, &hard).unwrap();
    for alias in [symbolic, hard] {
        write_request(
            &mut host,
            &session,
            &service,
            SaveIntent::ExportCopy(path(alias)),
        );
        assert!(matches!(
            host.publish_next(&session).unwrap_err().cause,
            SaveError::ActiveExportDestination
        ));
    }
    assert_eq!(fs::read(&target).unwrap(), bytes);
}

#[cfg(unix)]
#[test]
fn atomic_export_replaces_an_unowned_symlink_without_retargeting_its_referent() {
    use std::os::unix::fs::symlink;
    let directory = tempfile::tempdir().unwrap();
    let service = ApplicationService::<()>::new(ApplicationCore::new(open(), limits()).unwrap());
    let mut host = SaveHost::new(backend(directory.path()), save_limits()).unwrap();
    let session = host.register_new(&service).unwrap();
    let referent = directory.path().join("unowned.test");
    let symbolic = directory.path().join("symbolic.test");
    fs::write(&referent, b"unowned previous content").unwrap();
    symlink(&referent, &symbolic).unwrap();
    write_request(
        &mut host,
        &session,
        &service,
        SaveIntent::ExportCopy(path(symbolic.clone())),
    );
    let _published = host.publish_next(&session).unwrap().unwrap();
    assert!(
        !fs::symlink_metadata(&symbolic)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&referent).unwrap(), b"unowned previous content");
    assert_eq!(
        archive(&symbolic).document,
        serde_json::to_value(service.read().snapshot().document()).unwrap()
    );
}

#[test]
fn replacement_preflight_holds_file_authority_until_actual_runtime_retirement() {
    let directory = tempfile::tempdir().unwrap();
    let mut service =
        ApplicationService::<PreparedRuntime>::new(ApplicationCore::new(open(), limits()).unwrap());
    let ticket = service.begin_compilation().unwrap().unwrap();
    let runtime = prepare(ticket.snapshot().clone()).unwrap();
    let _finished = service.finish_compilation(ticket, Ok(runtime)).unwrap();
    let (mut runtime, token) = service.take_activation().unwrap().unwrap().into_parts();
    service.confirm_activation(token).unwrap();
    let mut host = SaveHost::new(backend(directory.path()), save_limits()).unwrap();
    let session = host.register_new(&service).unwrap();
    write_request(&mut host, &session, &service, SaveIntent::Autosave);
    let _backup = host.publish_next(&session).unwrap().unwrap();
    let backup = recovery_file(directory.path());
    let reservation = host
        .prepare_replace_new::<_, PreparedRuntime>(
            &session,
            &service,
            CloseDisposition::Discard,
            || ApplicationCore::new(open(), limits()).map_err(|_| WriteError::Capacity),
        )
        .unwrap();
    assert!(
        backup.exists(),
        "preflight preserves recovery before retirement"
    );
    assert!(runtime.sound().iter().any(|v| v.abs() > 0.01));
    drop(runtime); // Actual V1 engine and its dependent owners retire cold here.
    service.observe_session_ended().unwrap();
    let replacement = reservation.commit(&service).unwrap();
    assert!(!backup.exists());
    assert!(matches!(
        host.observe(&session, &service),
        Err(SaveError::ExpiredSession)
    ));
    assert_eq!(
        host.observe(&replacement.session, &replacement.application)
            .unwrap()
            .dirty,
        DirtyState::Unsaved
    );
    assert!(replacement.application.read().runtime().audible().is_none());
}
