//! The application core behind an open Studio document.
pub(crate) mod packages;
mod recovery;
pub(crate) mod render;
use pert_ui::{ApplicationError, RuntimeError};
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
        revision::OpenInstanceCount,
    },
};

/// The most operations one edit may hold. Saving a canvas layout for the first
/// time takes one for each module of an instrument. The same application-wide
/// budget bounds multi-note and multi-clip edits in a single undo step.
pub(crate) const OPERATIONS: usize = 1024;
const RETAINED_HISTORY: usize = 32;

pub(crate) type Error = Box<dyn std::error::Error + Send + Sync>;

pub(crate) fn app_error(error: Error) -> RuntimeError {
    ApplicationError::from(error).into()
}

fn snapshot_budget() -> Result<HistoryByteCount, Error> {
    let format = synth_project_v2::format::FormatReadLimits::DEFAULT;
    Ok(HistoryByteCount::new(
        format.total_decoded_bytes.get() + 8 * u64::try_from(format.json.bytes.get())?,
    ))
}

pub(crate) fn application_limits() -> Result<ApplicationLimits, Error> {
    let format = synth_project_v2::format::FormatReadLimits::DEFAULT;
    let envelope_bytes = u64::try_from(format.json.bytes.get())?;
    let snapshot_budget = snapshot_budget()?.as_u64();
    Ok(ApplicationLimits {
        operations: OperationCount::new(OPERATIONS),
        document_bytes: DocumentByteCount::new(format.json.bytes.get()),
        history_units: HistoryUnitCount::new(RETAINED_HISTORY + 1),
        history_bytes: HistoryByteCount::new(6 * snapshot_budget),
        restoration_bytes: HistoryByteCount::new(snapshot_budget),
        retained_asset_bytes: RetainedAssetByteCount::new(format.total_decoded_bytes.get()),
        preparation_bytes: PreparationByteCount::new(4 * envelope_bytes),
        copy_entities: CopyEntityCount::new(0),
        copy_choices: CopyChoiceCount::new(0),
    })
}
use std::{cell::RefCell, path::Path, rc::Rc};
use synth_native_files::native_project::{
    InitialProjectIntent, NativeDocumentId, NativeFileLimits, NativeProjectFiles,
    NativeRecoveryRoot,
};
use synth_project_v2::{
    archive::ArchiveLimits,
    authoring::{
        revision::{ExpectedRevision, ProjectSnapshot},
        save::*,
    },
    snapshot_storage::SnapshotStorageBytes,
};

#[derive(Clone)]
pub(crate) struct Workspace {
    files: Rc<RefCell<NativeProjectFiles>>,
    offer: Rc<RefCell<Option<RecoveryId>>>,
    render_output: Rc<RefCell<Option<std::sync::Arc<SavePath>>>>,
    feedback: Rc<RefCell<Option<crate::console::Status>>>,
    renders: Rc<RefCell<Option<synth_native_render::owned_patch::jobs::NativeJobs>>>,
}
impl Workspace {
    pub fn new() -> Result<Self, Error> {
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::home_dir().map(|p| p.join(".cache")))
            .ok_or("Could not locate Studio recovery directory")?;
        let root = NativeRecoveryRoot::new(cache.join("pertylizer-studio-recovery"))?;
        #[cfg(not(test))]
        return Self::for_cache(root);
        #[cfg(test)]
        // Unit tests sharing the process must never discover the user's files.
        Ok(Self::from_files(NativeProjectFiles::guarded(
            Self::limits()?,
            root,
        )?))
    }

    #[cfg(any(not(test), all(target_os = "linux", target_arch = "x86_64")))]
    fn for_cache(root: NativeRecoveryRoot) -> Result<Self, Error> {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        let service = NativeProjectFiles::guarded_with_recovery(Self::limits()?, root)?;
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        let service = NativeProjectFiles::guarded(Self::limits()?, root)?;
        Ok(Self::from_files(service))
    }

    fn from_files(files: NativeProjectFiles) -> Self {
        Self {
            files: Rc::new(RefCell::new(files)),
            offer: Rc::default(),
            render_output: Rc::default(),
            feedback: Rc::default(),
            renders: Rc::default(),
        }
    }

    fn limits() -> Result<NativeFileLimits, Error> {
        let storage = SnapshotStorageBytes::new(512 << 20);
        Ok(NativeFileLimits {
            archive: ArchiveLimits::DEFAULT,
            application: application_limits()?,
            saves: SaveLimits {
                sessions: SaveSessionCount::new(4),
                queued_per_session: SaveQueueCount::new(1),
                recovery_slots: RecoverySlotCount::new(16),
                recovery_inspections: RecoverySlotCount::new(4),
                storage,
                capture_storage: storage,
                receipt_storage: SnapshotStorageBytes::new(8 << 20),
            },
            opens: FileOpenLimits {
                instances: OpenInstanceCount::new(65_536),
                pending: PendingProjectOpenCount::new(1),
                captured_namespaces: CapturedNamespaceCount::new(4),
            },
        })
    }

    pub fn with_candidate<T>(
        &self,
        id: &NativeDocumentId,
        recovered: bool,
        action: impl FnOnce() -> Result<T, Error>,
    ) -> Result<T, Error> {
        match action() {
            Ok(value) => Ok(value),
            Err(error) => {
                let cleanup = (|| -> Result<_, Error> {
                    let mut files = self.files.borrow_mut();
                    if recovered && let Some(line) = files.session_recovery(id)? {
                        let _preserved = files.abandon_recovery(&line)?;
                    }
                    Ok(files.close(id, CloseDisposition::Discard)?)
                })();
                match cleanup {
                    Ok(receipt)
                        if receipt.cleanup.is_empty()
                            && receipt.warning.is_none()
                            && receipt.abandoned_allocation.is_none() =>
                    {
                        Err(error)
                    }
                    Ok(receipt) => Err(format!(
                        "{error}. Candidate cleanup: {:?}, warning: {:?}, allocation: {:?}",
                        receipt.cleanup, receipt.warning, receipt.abandoned_allocation
                    )
                    .into()),
                    Err(cleanup) => {
                        Err(format!("{error}. Candidate cleanup failed: {cleanup}").into())
                    }
                }
            }
        }
    }

    fn document(&self, id: NativeDocumentId) -> Result<Document, Error> {
        let snapshot = self.files.borrow().snapshot(&id)?;
        Ok(Document {
            #[cfg(test)]
            last_operation: None,
            workspace: self.clone(),
            id,
            snapshot,
            status: None,
            projection: None,
        })
    }

    pub fn detached(&self, project: LoadedProject) -> Result<Document, Error> {
        let id = self
            .files
            .borrow_mut()
            .open_initial(InitialProjectIntent::Detached(Box::new(project)))?;
        self.document(id)
    }

    pub fn open(&self, path: &Path) -> Result<Document, Error> {
        let id = self
            .files
            .borrow_mut()
            .open_initial(InitialProjectIntent::Native(SavePath::try_from(
                std::path::absolute(path)?,
            )?))?;
        self.document(id)
    }

    pub fn initial_import(&self, path: &Path) -> Result<Document, Error> {
        use synth_v1_import::conversion::{
            catalogue::Catalogue, file::ImportFileLimits, limits::project_import_limits,
        };
        let id = self
            .files
            .borrow_mut()
            .open_initial(InitialProjectIntent::ImportV1 {
                source: SavePath::try_from(std::path::absolute(path)?)?,
                file_limits: ImportFileLimits::default(),
                catalogue: std::sync::Arc::new(Catalogue::builtin()?),
                conversion: Box::new(project_import_limits()),
            })?;
        self.document(id)
    }

    pub fn import(&self, path: &Path) -> Result<Document, Error> {
        use synth_v1_import::conversion::{
            catalogue::Catalogue, file::ImportFileLimits, limits::project_import_limits,
        };
        let id = self.files.borrow_mut().import_v1(
            &SavePath::try_from(std::path::absolute(path)?)?,
            ImportFileLimits::default(),
            std::sync::Arc::new(Catalogue::builtin()?),
            project_import_limits(),
        )?;
        self.document(id)
    }
}

pub(crate) type SnapshotObserver = Box<dyn Fn(&ProjectSnapshot) -> Result<(), RuntimeError>>;

/// A mounted document holds an immutable observation of its current revision.
/// The workspace retains the sole mutable application and file authority.
pub(crate) struct Document {
    #[cfg(test)]
    pub(crate) last_operation: Option<OperationResult>,
    pub projection: Option<SnapshotObserver>,
    pub workspace: Workspace,
    pub(crate) id: NativeDocumentId,
    snapshot: ProjectSnapshot,
    pub status: Option<crate::console::Status>,
}
pub(crate) struct CloseDocument {
    workspace: Workspace,
    pub(crate) id: NativeDocumentId,
    expected: synth_project_v2::authoring::revision::ProjectRevision,
    history: HistoryStateId,
    disposition: CloseDisposition,
}
impl CloseDocument {
    pub fn finish(self) -> Result<Option<String>, Error> {
        let mut service = self.workspace.files.borrow_mut();
        let now = service.observe(&self.id)?;
        if now.observed_revision != self.expected || now.observed_state != self.history {
            return Err("The document changed before replacement".into());
        }
        let receipt = service.close(&self.id, self.disposition)?;
        if receipt.cleanup.is_empty()
            && receipt.warning.is_none()
            && receipt.abandoned_allocation.is_none()
        {
            Ok(None)
        } else {
            Ok(Some(format!(
                "Recovery cleanup: {:?}; warning: {:?}; abandoned allocation: {:?}",
                receipt.cleanup, receipt.warning, receipt.abandoned_allocation
            )))
        }
    }
}
impl Document {
    pub fn stage_open(&self, path: &Path) -> Result<Self, Error> {
        let path = SavePath::try_from(std::path::absolute(path)?)?;
        let (id, cleanup) = self
            .workspace
            .files
            .borrow_mut()
            .stage_cold_open(&self.id, ColdOpenIntent::Native(path))?;
        let successor = self
            .workspace
            .with_candidate(&id, false, || self.workspace.document(id.clone()))?;
        if let Some(cleanup) = cleanup {
            successor.report_status(format!("Open cleanup: {cleanup:?}"));
        }
        Ok(successor)
    }
    pub fn close_intent(&self) -> Result<CloseDocument, Error> {
        let observation = self.observed()?;
        Ok(CloseDocument {
            workspace: self.workspace.clone(),
            id: self.id.clone(),
            expected: observation.observed_revision,
            history: observation.observed_state,
            disposition: if observation.dirty == DirtyState::Clean {
                CloseDisposition::Clean
            } else {
                CloseDisposition::Discard
            },
        })
    }
    pub fn snapshot(&self) -> ProjectSnapshot {
        self.snapshot.clone()
    }
    pub fn report(
        &self,
    ) -> Result<Option<std::sync::Arc<synth_v1_import::conversion::report::ConversionReport>>, Error>
    {
        Ok(self.workspace.files.borrow().retained_report(&self.id)?)
    }
    pub fn observed(&self) -> Result<SaveObservation, Error> {
        Ok(self.workspace.files.borrow().observe(&self.id)?)
    }
    pub fn save(
        &self,
        expected: ExpectedRevision,
        intent: SaveIntent,
    ) -> Result<
        SavePublication<synth_native_files::native_project::NativeFileError>,
        Box<synth_native_files::native_project::NativeServiceError>,
    > {
        self.workspace
            .files
            .borrow_mut()
            .save(&self.id, expected, intent)
            .map_err(Box::new)
    }
    pub fn active_path(&self) -> Result<Option<std::path::PathBuf>, Error> {
        Ok(self
            .workspace
            .files
            .borrow()
            .active_path(&self.id)?
            .map(|p| p.as_path().into()))
    }
    pub fn export_report(&self, path: &Path) -> Result<(), Error> {
        let destination = SavePath::try_from(std::path::absolute(path)?)?;
        Ok(self
            .workspace
            .files
            .borrow_mut()
            .export_import_report(&self.id, &destination)?)
    }
    pub fn preview_connection(
        &self,
        expected: ExpectedRevision,
        connection: GraphConnection,
    ) -> Result<ConnectionPreview, Error> {
        Ok(self
            .workspace
            .files
            .borrow()
            .application(&self.id)?
            .preview_connection(expected, connection)
            .map_err(|error| format!("Connection preview: {error:?}"))?)
    }
    pub fn history_position(&self) -> Result<HistoryPosition, Error> {
        Ok(self
            .workspace
            .files
            .borrow()
            .application(&self.id)?
            .history_position())
    }
    pub fn next_redo(&self) -> Result<Option<OperationId>, Error> {
        let files = self.workspace.files.borrow();
        let app = files.application(&self.id)?;
        Ok(app
            .history()
            .get(app.history_position().get())
            .map(|change| change.operation()))
    }
    #[cfg(test)]
    pub fn history_len(&self) -> Result<usize, Error> {
        Ok(self
            .workspace
            .files
            .borrow()
            .application(&self.id)?
            .history()
            .len())
    }
    pub fn change_history(
        &mut self,
        expected: ExpectedRevision,
        direction: HistoryDirection,
    ) -> Result<(), Error> {
        let result = self
            .workspace
            .files
            .borrow_mut()
            .change_history(&self.id, expected, direction)?;
        self.update(result)
    }
    pub fn report_status(&self, message: String) {
        if let Some(status) = &self.status {
            if let Err(error) = status.set(message.clone()) {
                eprintln!("Studio document: {message}. Status update failed: {error}");
            }
        } else {
            eprintln!("Studio document: {message}");
        }
    }
    fn update(&mut self, result: OperationResult) -> Result<(), Error> {
        let before = self.snapshot.revision();
        self.snapshot = self.workspace.files.borrow().snapshot(&self.id)?;
        let mut refresh_failed = false;
        if before != self.snapshot.revision()
            && let Some(refresh) = &self.projection
            && let Err(error) = refresh(&self.snapshot)
        {
            refresh_failed = true;
            // The edit is already committed. Keep its outcome independent of UI feedback.
            self.report_status(format!("Could not refresh project selections. {error}"));
        }
        #[cfg(test)]
        let result = self.last_operation.insert(result);
        if !result.diagnostics().is_empty() {
            return Err(format!("Project edit: {:?}", result.diagnostics()).into());
        }
        if !refresh_failed && result.effect() == OperationEffect::Complete && self.status.is_some()
        {
            let message = match self.observed() {
                Ok(observed) if observed.dirty == DirtyState::Clean => {
                    "At saved revision".to_owned()
                }
                Ok(_) => "Unsaved changes".to_owned(),
                Err(error) => format!("Edit applied. Could not read save status: {error}"),
            };
            self.report_status(message);
        }
        Ok(())
    }
}
pub(crate) fn open_core(
    candidate: synth_project_v2::document::ProjectCandidate,
    assets: CanonicalAssets,
) -> Result<Document, Error> {
    Workspace::new()?.detached(LoadedProject::new(candidate, assets)?)
}
pub(crate) fn apply_all(song: &mut crate::song::Song, edit: AtomicEdit) -> Result<(), Error> {
    let core = &mut song.core;
    let target = snapshot_budget()?;
    let before = core.snapshot.revision();
    let result = core.workspace.files.borrow_mut().edit_complete(
        &core.id,
        core.snapshot.revision().expected(),
        edit,
    )?;
    core.update(result)?;
    // Only successful changes retire history. Leave headroom for the next
    // transaction's before and after snapshots and affected references.
    if core.snapshot().revision() != before
        && let Err(error) = reclaim(core, target)
    {
        let warning = format!("Edit applied. Could not reclaim undo history: {error}");
        if let Some(status) = &song.history_warning {
            if let Err(display) = status.set(warning.clone()) {
                eprintln!("{warning}. Cannot update Studio status: {display}");
            }
        } else {
            eprintln!("{warning}");
        }
    }
    Ok(())
}

fn reclaim(core: &Document, target: HistoryByteCount) -> Result<(), Error> {
    let mut files = core.workspace.files.borrow_mut();
    loop {
        let app = files.application(&core.id)?;
        let applied = app.history_position().get();
        if applied <= 1
            || (applied <= RETAINED_HISTORY
                && app
                    .retained_history_bytes()
                    .ok_or("Unknown history storage charge")?
                    .as_u64()
                    <= target.as_u64())
        {
            break;
        }
        let _report = files.trim_history(&core.id, HistoryUnitCount::new(1))?;
    }
    Ok(())
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod recovery_tests {
    use super::*;
    use crate::song::Song;

    #[test]
    fn studio_recovers_its_own_edited_document_after_loss_of_the_workspace() -> Result<(), Error> {
        let dir = tempfile::tempdir()?;
        let cache = dir.path().join("recovery");
        let manual = dir.path().join("original.ptz.zip");
        let saved = Song::connection_lab()?;
        assert!(matches!(
            saved.save_native(&manual)?,
            crate::song::SaveOutcome::Durable
        ));
        let workspace = || -> Result<Workspace, Error> {
            Workspace::for_cache(NativeRecoveryRoot::new(cache.clone())?)
        };
        let expected = {
            let first = workspace()?;
            let mut song = Song::open_in(&manual, &first)?;
            let (_, node, _) = song
                .parameter_nodes()?
                .into_iter()
                .find(|(_, _, variant)| variant == "envelope")
                .ok_or("Missing envelope")?;
            song.write_field_json(
                song.core.snapshot().revision().expected(),
                node,
                "/attack",
                "12.5",
            )?;
            let snapshot = song.core.snapshot();
            let receipt = song
                .core
                .save(snapshot.revision().expected(), SaveIntent::Autosave)?;
            assert_eq!(receipt.kind, SavePublicationKind::Autosave);
            assert!(song.has_unsaved_changes()?);
            snapshot
        };
        let next = workspace()?;
        let reopened = Song::open_in(&manual, &next)?;
        assert!(next.find_recovery()?.contains("Selected recovery"));
        let (document, warning) = next.recover(&reopened.core.id, RecoveryOpenMode::Reconnect)?;
        assert!(warning.is_none());
        assert!(
            document
                .save(document.snapshot().revision().expected(), SaveIntent::Save)
                .is_err()
        );
        let _retired = reopened.core.close_intent()?.finish()?;
        assert_ne!(
            document.snapshot().revision().instance(),
            expected.revision().instance()
        );
        assert_eq!(document.snapshot().document(), expected.document());
        assert_eq!(document.active_path()?.as_deref(), Some(manual.as_path()));
        assert_ne!(document.observed()?.dirty, DirtyState::Clean);
        let receipt = document.save(document.snapshot().revision().expected(), SaveIntent::Save)?;
        assert!(receipt.publication.is_some());
        assert_eq!(document.observed()?.dirty, DirtyState::Clean);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::Song;

    #[test]
    fn history_reclaims_applied_entries_under_byte_pressure() -> Result<(), Error> {
        let mut song = Song::connection_lab()?;
        let (_, node, _) = song
            .parameter_nodes()?
            .into_iter()
            .find(|(_, _, kind)| kind == "envelope")
            .ok_or("envelope")?;
        let charge = song.core.snapshot().retained_storage_bytes()?.as_u64();
        let base = song
            .core
            .workspace
            .files
            .borrow()
            .application(&song.core.id)?
            .retained_history_bytes()
            .ok_or("history charge")?
            .as_u64();
        let target = HistoryByteCount::new(base + 3 * charge);
        for attack in ["1.25", "2.25", "3.25"] {
            song.write_field_json(
                song.core.snapshot().revision().expected(),
                node,
                "/attack",
                attack,
            )?;
            reclaim(&song.core, target)?;
            assert_eq!(song.core.history_len()?, 1);
        }
        let expected = song.core.snapshot().revision().expected();
        song.core.change_history(expected, HistoryDirection::Undo)?;
        assert_eq!(song.read_field(node, "/attack")?["native_value"], 2.25);
        assert!(song.can_redo()?);
        Ok(())
    }
    #[test]
    fn history_refusal_keeps_the_applied_prefix() -> Result<(), Error> {
        let mut song = Song::connection_lab()?;
        let (_, node, _) = song
            .parameter_nodes()?
            .into_iter()
            .find(|(_, _, kind)| kind == "envelope")
            .ok_or("envelope")?;
        let charge = song.core.snapshot().retained_storage_bytes()?.as_u64();
        let base = song
            .core
            .workspace
            .files
            .borrow()
            .application(&song.core.id)?
            .retained_history_bytes()
            .ok_or("history charge")?
            .as_u64();
        let mut limits = Workspace::limits()?;
        limits.application.history_bytes = HistoryByteCount::new(base + 3 * charge);
        let temp = tempfile::tempdir()?;
        let root = NativeRecoveryRoot::new(temp.path().join("test-cache"))?;
        let workspace = Workspace::from_files(NativeProjectFiles::guarded(limits, root)?);
        song.core = workspace.detached(LoadedProject::new(
            serde_json::from_value(Song::fixture()?)?,
            Default::default(),
        )?)?;
        song.write_field_json(
            song.core.snapshot().revision().expected(),
            node,
            "/attack",
            "1.25",
        )?;
        let before = song.core.snapshot().revision();
        assert!(
            song.write_field_json(before.expected(), node, "/attack", "2.25")
                .is_err()
        );
        assert_eq!(song.core.snapshot().revision(), before);
        assert_eq!(song.core.history_position()?.get(), 1);
        Ok(())
    }
}

#[cfg(test)]
mod loop_take;
