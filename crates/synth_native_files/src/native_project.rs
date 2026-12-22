//! Experimental application file service for separately owned, editing-only native documents.
//!
//! This service owns cold native sessions, explicit V1 imports and optional filesystem recovery.
//! It cannot replace a running GUI project. Its callers serialize filesystem
//! namespace changes during I/O, as required by the durable file adapter.
pub use synth_v1_import::conversion::limits::project_import_limits;
mod import_source;
mod packages;
mod recording;
use crate::io::native_project::NativeFileBackend;
pub use crate::io::native_project::{NativeFileError, open_regular};
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub use crate::io::native_recovery::{Detachment, RecoveryError};
pub use crate::io::native_recovery_root::{NativeRecoveryRoot, RecoveryRootError};
pub use import_source::{ImportFileError, ImportFileLimits, capture_v1_project};
pub use packages::{PackageFileError, PackageSelection};
use recording::Mounted;
pub use recording::{LoopPublication, RetainedLoop};
use std::{collections::TryReserveError, convert::Infallible, sync::Arc};
use synth_project_v2::{
    archive::ArchiveLimits,
    authoring::{
        application::{ApplicationReservation, ApplicationService},
        operations::{ApplicationLimits, AtomicEdit, OperationAdmissionError, OperationResult},
        revision::{ExpectedRevision, ProjectSnapshot},
        save::*,
    },
};
use synth_v1_import::conversion::{
    catalogue::Catalogue,
    project::{ProjectConversionError, ProjectConversionLimits, prepare_project_conversion},
    report::ConversionReport,
};

#[derive(Debug, Clone, Copy)]
pub struct NativeFileLimits {
    pub archive: ArchiveLimits,
    pub application: ApplicationLimits,
    pub saves: SaveLimits,
    pub opens: FileOpenLimits,
}

/// Non-undoable first-document intent. A workspace already holding an
/// incumbent must use a replacement transaction with its revision and history.
pub enum InitialProjectIntent {
    New,
    Detached(Box<LoadedProject>),
    Native(SavePath),
    ImportV1 {
        source: SavePath,
        file_limits: ImportFileLimits,
        catalogue: Arc<Catalogue>,
        conversion: Box<ProjectConversionLimits>,
    },
}

/// Opaque root-minted identity. Closing expires every copy of this handle.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct NativeDocumentId(SaveSessionId);

#[derive(Debug, thiserror::Error)]
pub enum NativeServiceError {
    #[error(transparent)]
    Recording(#[from] synth_project_v2::authoring::recording::RecordingError),
    #[error("loop arming failed ({arm}) and the recording owner could not close ({close})")]
    LoopArmRollback {
        #[source]
        arm: Box<synth_project_v2::authoring::recording::RecordingError>,
        close: Box<synth_project_v2::authoring::recording::RecordingError>,
    },
    #[error("project edit requires complete admission: {0:?}")]
    IncompleteEdit(Vec<synth_project_v2::authoring::operations::OperationDiagnostic>),
    #[error(transparent)]
    Package(#[from] PackageFileError),
    #[error(transparent)]
    ImportSource(#[from] ImportFileError),
    #[error(transparent)]
    Conversion(#[from] ProjectConversionError),
    #[error(transparent)]
    Revision(#[from] synth_project_v2::authoring::revision::RevisionError),
    #[error(transparent)]
    Authority(#[from] FileOpenError<NativeFileError>),
    #[error(transparent)]
    Save(#[from] SaveError<NativeFileError>),
    #[error(transparent)]
    Publication(#[from] Box<SaveFailure<NativeFileError>>),
    #[error(transparent)]
    Edit(#[from] OperationAdmissionError),
    #[error(transparent)]
    Allocation(#[from] TryReserveError),
    #[error(transparent)]
    Path(#[from] InvalidSavePath),
    #[error("initial open requires an empty workspace; an incumbent needs protected replacement")]
    IncumbentPresent,
    #[error("this document has no V1 import report")]
    MissingImportReport,
    #[error("native document is not open in this file service")]
    ClosedDocument,
    #[error("the destination is protected by a live V1 import: {0}")]
    ProtectedImportSource(std::path::PathBuf),
    #[error("a retained WAV job owns the requested output")]
    JobOutputOwned,
    #[error("native document capacity is exhausted")]
    Capacity,
    #[error("accepted synchronous save has no publication receipt")]
    MissingPublication,
    #[error("Save As and Export Copy require a confirmed destination ending in .ptz.zip")]
    NativeExtensionRequired,
}

struct ColdDocument {
    imported: Option<(Arc<ConversionReport>, import_source::ImportSourceFile)>,
    id: NativeDocumentId,
    application: Mounted,
}

/// Keep one instance for the application lifetime. All file authority and
/// document mutation stay here. Callers may inspect the application by shared reference.
pub struct NativeProjectFiles {
    job_output: std::sync::Weak<SavePath>,
    require_new_exports: bool,
    root: ProjectFileRoot<NativeFileBackend>,
    reserved_root: NativeRecoveryRoot,
    archive_limits: ArchiveLimits,
    capture_storage: synth_project_v2::snapshot_storage::SnapshotStorageBytes,
    documents: Vec<Option<ColdDocument>>,
    application_limits: ApplicationLimits,
}
impl NativeProjectFiles {
    pub fn new(
        limits: NativeFileLimits,
        recovery_root: NativeRecoveryRoot,
    ) -> Result<Self, NativeServiceError> {
        Self::from_backend(
            limits,
            NativeFileBackend::new(limits.archive, recovery_root),
        )
    }
    /// New destinations must be absent. Replacing an active document requires
    /// its last observed publication at that exact name.
    pub fn guarded(
        limits: NativeFileLimits,
        recovery_root: NativeRecoveryRoot,
    ) -> Result<Self, NativeServiceError> {
        let mut backend = NativeFileBackend::new(limits.archive, recovery_root);
        backend.require_witness = true;
        Self::from_backend(limits, backend)
    }
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub fn guarded_with_recovery(
        limits: NativeFileLimits,
        recovery_root: NativeRecoveryRoot,
    ) -> Result<Self, NativeServiceError> {
        let mut backend = NativeFileBackend::new(limits.archive, recovery_root);
        backend.require_witness = true;
        backend.enable_recovery();
        Self::from_backend(limits, backend)
    }
    /// Opt in to Linux filesystem recovery under a private configured root.
    /// Store access is lazy so cache failure cannot block a manual publication.
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub fn with_recovery(
        limits: NativeFileLimits,
        recovery_root: NativeRecoveryRoot,
    ) -> Result<Self, NativeServiceError> {
        let mut backend = NativeFileBackend::new(limits.archive, recovery_root);
        backend.enable_recovery();
        Self::from_backend(limits, backend)
    }

    pub fn recovery_policy(&self) -> RecoveryPolicy {
        self.root.files().recovery_policy()
    }
    pub fn preview_recovery(
        &mut self,
        id: &RecoveryId,
    ) -> Result<LoadedProject, NativeServiceError> {
        Ok(self.root.preview_recovery(id)?)
    }
    pub fn session_recovery(
        &self,
        id: &NativeDocumentId,
    ) -> Result<Option<RecoveryId>, NativeServiceError> {
        Ok(self.root.files().session_recovery(&id.0)?)
    }
    pub fn pending_cleanup(&self) -> impl Iterator<Item = RecoveryId> + '_ {
        self.root.files().pending_cleanup()
    }
    pub fn discover_recovery(&mut self) -> Result<RecoveryDiscovery, NativeServiceError> {
        Ok(self.root.offer_recovery()?)
    }

    pub fn stage_cold_open(
        &mut self,
        incumbent: &NativeDocumentId,
        intent: ColdOpenIntent,
    ) -> Result<(NativeDocumentId, Option<RecoveryCleanup<NativeFileError>>), NativeServiceError>
    {
        let index = self.vacant()?;
        let previous = self.index(incumbent)?;
        let owner = self.documents[previous]
            .as_ref()
            .ok_or(NativeServiceError::ClosedDocument)?;
        owner.application.check_close()?;
        let opened = self.root.stage_cold_open(
            &incumbent.0,
            &owner.application,
            intent,
            self.application_limits,
        )?;
        let id = NativeDocumentId(opened.session);
        self.documents[index] = Some(ColdDocument {
            id: id.clone(),
            application: opened.application.into(),
            imported: None,
        });
        Ok((id, opened.cleanup))
    }

    pub fn open_recovery(
        &mut self,
        offer: &RecoveryId,
        mode: RecoveryOpenMode,
    ) -> Result<(NativeDocumentId, Option<RecoveryCleanup<NativeFileError>>), NativeServiceError>
    {
        let index = self.vacant()?;
        let opened = match mode {
            RecoveryOpenMode::Reconnect => {
                self.root.open_recovered(offer, self.application_limits)?
            }
            RecoveryOpenMode::Unsaved => self
                .root
                .open_recovery_unsaved(offer, self.application_limits)?,
        };
        let id = NativeDocumentId(opened.session);
        self.documents[index] = Some(ColdDocument {
            id: id.clone(),
            application: opened.application.into(),
            imported: None,
        });
        Ok((id, opened.cleanup))
    }

    pub fn discard_recovery(
        &mut self,
        offer: &RecoveryId,
    ) -> Result<RecoveryCleanup<NativeFileError>, NativeServiceError> {
        Ok(self.root.discard_offer(offer)?)
    }

    pub fn retry_recovery_cleanup(
        &mut self,
        recovery: &RecoveryId,
    ) -> Result<RecoveryCleanup<NativeFileError>, NativeServiceError> {
        Ok(self.root.retry_cleanup(recovery)?)
    }

    pub fn abandon_recovery(
        &mut self,
        recovery: &RecoveryId,
    ) -> Result<RecoveryAbandonment, NativeServiceError> {
        Ok(self.root.abandon_recovery(recovery)?)
    }

    pub fn retry_recovery_allocation(
        &mut self,
        document: &NativeDocumentId,
    ) -> Result<(), NativeServiceError> {
        Ok(self.root.retry_recovery_allocation(&document.0)?)
    }

    pub fn abandon_recovery_allocation(
        &mut self,
        document: &NativeDocumentId,
    ) -> Result<RecoveryAllocationAbandonment, NativeServiceError> {
        Ok(self.root.abandon_recovery_allocation(&document.0)?)
    }

    fn from_backend(
        limits: NativeFileLimits,
        backend: NativeFileBackend,
    ) -> Result<Self, NativeServiceError> {
        let mut documents = Vec::new();
        documents.try_reserve_exact(limits.saves.sessions.get())?;
        documents.resize_with(limits.saves.sessions.get(), || None);
        let require_new_exports = backend.require_witness;
        let reserved_root = backend.reserved_root().clone();
        let root = ProjectFileRoot::new(backend, limits.saves, limits.opens)
            .map_err(|error| NativeServiceError::Save(error.cause))?;
        Ok(Self {
            job_output: Default::default(),
            require_new_exports,
            root,
            reserved_root,
            archive_limits: limits.archive,
            capture_storage: limits.saves.capture_storage,
            documents,
            application_limits: limits.application,
        })
    }
    fn vacant(&self) -> Result<usize, NativeServiceError> {
        self.documents
            .iter()
            .position(Option::is_none)
            .ok_or(NativeServiceError::Capacity)
    }
    fn index(&self, id: &NativeDocumentId) -> Result<usize, NativeServiceError> {
        self.documents
            .iter()
            .position(|row| row.as_ref().is_some_and(|row| &row.id == id))
            .ok_or(NativeServiceError::ClosedDocument)
    }
    fn document(&self, id: &NativeDocumentId) -> Result<&ColdDocument, NativeServiceError> {
        self.documents
            .get(self.index(id)?)
            .and_then(Option::as_ref)
            .ok_or(NativeServiceError::ClosedDocument)
    }
    pub fn open_initial(
        &mut self,
        intent: InitialProjectIntent,
    ) -> Result<NativeDocumentId, NativeServiceError> {
        if self.documents.iter().any(Option::is_some) {
            return Err(NativeServiceError::IncumbentPresent);
        }
        match intent {
            InitialProjectIntent::New => self.create(),
            InitialProjectIntent::Detached(project) => self.open_detached(*project),
            InitialProjectIntent::Native(path) => self.open(path),
            InitialProjectIntent::ImportV1 {
                source,
                file_limits,
                catalogue,
                conversion,
            } => self.import_v1(&source, file_limits, catalogue, *conversion),
        }
    }

    /// Create a distinct untitled lifetime without changing any open document.
    pub fn create(&mut self) -> Result<NativeDocumentId, NativeServiceError> {
        let index = self.vacant()?;
        let (session, application) = self.root.create_initial(self.application_limits)?;
        let id = NativeDocumentId(session);
        self.documents[index] = Some(ColdDocument {
            imported: None,
            id: id.clone(),
            application: application.into(),
        });
        Ok(id)
    }
    /// Admit a bundled example as a separate untitled editing lifetime.
    pub fn open_detached(
        &mut self,
        loaded: LoadedProject,
    ) -> Result<NativeDocumentId, NativeServiceError> {
        let index = self.vacant()?;
        let (session, application) = self.root.open_detached(loaded, self.application_limits)?;
        let id = NativeDocumentId(session);
        self.documents[index] = Some(ColdDocument {
            id: id.clone(),
            application: application.into(),
            imported: None,
        });
        Ok(id)
    }

    /// Open validated native content under private file authority. Legacy input
    /// is explicitly refused for conversion; no incumbent is replaced.
    pub fn open(&mut self, path: SavePath) -> Result<NativeDocumentId, NativeServiceError> {
        let index = self.vacant()?;
        let (session, application) = self.root.open_native(path, self.application_limits)?;
        let id = NativeDocumentId(session);
        self.documents[index] = Some(ColdDocument {
            imported: None,
            id: id.clone(),
            application: application.into(),
        });
        Ok(id)
    }
    /// Publish an explicit V1 conversion as one fresh untitled, unsaved session.
    /// The retained immutable report owns its source capture and stays with the
    /// imported session through edits, saves and opening other documents.
    pub fn import_v1(
        &mut self,
        path: &SavePath,
        file_limits: ImportFileLimits,
        catalogue: Arc<Catalogue>,
        limits: ProjectConversionLimits,
    ) -> Result<NativeDocumentId, NativeServiceError> {
        let index = self.vacant()?;
        let (capture, protected_source) =
            import_source::capture_file(path, &self.reserved_root, file_limits)?;
        let source = Arc::new(capture);
        let (session, application, report) =
            self.root
                .create_unsaved_with(self.application_limits, |namespace| {
                    let converted =
                        prepare_project_conversion(source, namespace, catalogue, limits)?
                            .validate()?;
                    let (document, assets, report) = converted.into_parts();
                    let loaded = LoadedProject::new(document.into_candidate(), assets)?;
                    Ok::<_, NativeServiceError>((loaded, report))
                })?;
        let id = NativeDocumentId(session);
        self.documents[index] = Some(ColdDocument {
            id: id.clone(),
            application: application.into(),
            imported: Some((Arc::new(report), protected_source)),
        });
        Ok(id)
    }

    pub fn import_report(
        &self,
        id: &NativeDocumentId,
    ) -> Result<Option<&ConversionReport>, NativeServiceError> {
        Ok(self
            .document(id)?
            .imported
            .as_ref()
            .map(|(report, _)| report.as_ref()))
    }

    /// Share the immutable report with a mounted viewer. The captured source
    /// handle and all publication rights remain with the live session.
    pub fn retained_report(
        &self,
        id: &NativeDocumentId,
    ) -> Result<Option<Arc<ConversionReport>>, NativeServiceError> {
        Ok(self
            .document(id)?
            .imported
            .as_ref()
            .map(|(report, _)| Arc::clone(report)))
    }

    pub fn application(
        &self,
        id: &NativeDocumentId,
    ) -> Result<&ApplicationService<Infallible>, NativeServiceError> {
        Ok(&self.document(id)?.application)
    }

    /// Apply project, source and recovery-root ownership checks before a worker
    /// registers an output. The worker must publish with no-clobber semantics.
    pub fn reserve_job_export(
        &mut self,
        id: &NativeDocumentId,
        path: SavePath,
    ) -> Result<Arc<SavePath>, NativeServiceError> {
        if self.job_output.strong_count() != 0 {
            return Err(NativeServiceError::JobOutputOwned);
        }
        self.check_import_destination(&path)?;
        self.root
            .publish_export(&id.0, &path, |_| Ok::<_, NativeServiceError>(()))?;
        let lease = Arc::new(path);
        self.job_output = Arc::downgrade(&lease);
        Ok(lease)
    }

    /// Publish the historical conversion report only on an explicit export.
    /// The report can contain private source values. It is never attached to
    /// a portable project or recovery publication.
    pub fn export_import_report(
        &mut self,
        id: &NativeDocumentId,
        path: &SavePath,
    ) -> Result<(), NativeServiceError> {
        use crate::io::atomic::{self, DurableWriteOutcome};
        use std::io::Write;
        self.check_import_destination(path)?;
        let index = self.index(id)?;
        let (report, _) = self.documents[index]
            .as_ref()
            .and_then(|row| row.imported.as_ref())
            .ok_or(NativeServiceError::MissingImportReport)?;
        self.root.publish_export(&id.0, path, |target| {
            let outcome = atomic::write_new_durable_with(target.as_path(), |writer| {
                writer
                    .write_all(report.export_json().as_bytes())
                    .map_err(NativeFileError::from)
            })
            .map_err(SaveError::Backend)?;
            match outcome {
                DurableWriteOutcome::Durable(()) => Ok(()),
                DurableWriteOutcome::ReplacedWithoutDurability { error, .. } => {
                    Err(SaveError::Backend(NativeFileError::Durability(error)).into())
                }
            }
        })
    }

    pub fn snapshot(&self, id: &NativeDocumentId) -> Result<ProjectSnapshot, NativeServiceError> {
        Ok(self.document(id)?.application.read().snapshot().clone())
    }
    pub fn observe(&self, id: &NativeDocumentId) -> Result<SaveObservation, NativeServiceError> {
        let document = self.document(id)?;
        Ok(self.root.files().observe(&id.0, &document.application)?)
    }
    pub fn active_path(
        &self,
        id: &NativeDocumentId,
    ) -> Result<Option<&SavePath>, NativeServiceError> {
        self.document(id)?;
        Ok(self.root.files().active_path(&id.0)?)
    }
    /// Publish an atomic authored edit. Runtime scheduling is deliberately
    /// deferred: this cold owner cannot construct or activate any program.
    pub fn edit(
        &mut self,
        id: &NativeDocumentId,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<OperationResult, NativeServiceError> {
        let application = self.application_mut(id)?;
        Self::publish_edit(application.reserve_edit(expected, edit)?, false)
    }

    /// Refuse a partial proposal before publication when the frontend promises an atomic gesture.
    pub fn edit_complete(
        &mut self,
        id: &NativeDocumentId,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<OperationResult, NativeServiceError> {
        let application = self.application_mut(id)?;
        Self::publish_edit(application.reserve_edit(expected, edit)?, true)
    }

    pub fn trim_history(
        &mut self,
        id: &NativeDocumentId,
        count: synth_project_v2::authoring::operations::HistoryUnitCount,
    ) -> Result<synth_project_v2::authoring::operations::HistoryTrimReport, NativeServiceError>
    {
        Ok(self
            .application_mut(id)?
            .trim_history(count)
            .map_err(SaveError::from)?)
    }

    pub fn change_history(
        &mut self,
        id: &NativeDocumentId,
        expected: ExpectedRevision,
        direction: synth_project_v2::authoring::operations::HistoryDirection,
    ) -> Result<OperationResult, NativeServiceError> {
        let application = self.application_mut(id)?;
        Self::publish_edit(application.reserve_history(expected, direction)?, false)
    }

    fn application_mut(
        &mut self,
        id: &NativeDocumentId,
    ) -> Result<&mut Mounted, NativeServiceError> {
        let index = self.index(id)?;
        Ok(&mut self.documents[index]
            .as_mut()
            .ok_or(NativeServiceError::ClosedDocument)?
            .application)
    }

    fn publish_edit(
        reservation: ApplicationReservation<'_, Infallible>,
        require_complete: bool,
    ) -> Result<OperationResult, NativeServiceError> {
        Ok(match reservation {
            ApplicationReservation::Ready(reserved) => {
                let proposal = reserved.proposed_result();
                if require_complete
                    && (!proposal.diagnostics().is_empty()
                        || proposal.effect()
                            == synth_project_v2::authoring::operations::OperationEffect::Partial)
                {
                    return Err(NativeServiceError::IncompleteEdit(
                        proposal.diagnostics().to_vec(),
                    ));
                }
                let (operation, scheduling) = reserved.publish().into_parts();
                // Preserve authored impact while deferring work; no runtime exists.
                let _deferred_scheduling = scheduling;
                operation
            }
            ApplicationReservation::Refused(result) => result.into_parts().0,
            ApplicationReservation::Foreign(_) => return Err(NativeServiceError::ClosedDocument),
        })
    }
    fn check_import_destination(&self, path: &SavePath) -> Result<(), NativeServiceError> {
        if let Some(leased) = self.job_output.upgrade()
            && crate::io::native_project::same_job_destination(&leased, path)
                .map_err(SaveError::Backend)?
        {
            return Err(NativeServiceError::JobOutputOwned);
        }
        for (_, source) in self
            .documents
            .iter()
            .flatten()
            .filter_map(|row| row.imported.as_ref())
        {
            if source
                .protects(path.as_path())
                .map_err(NativeFileError::from)
                .map_err(SaveError::Backend)?
            {
                return Err(NativeServiceError::ProtectedImportSource(
                    path.as_path().into(),
                ));
            }
        }
        Ok(())
    }

    /// Publish to the exact destination. Before Save As/Export Copy, use
    /// `native_destination` and confirm that resulting path with the caller.
    pub fn save(
        &mut self,
        id: &NativeDocumentId,
        expected: ExpectedRevision,
        intent: SaveIntent,
    ) -> Result<SavePublication<NativeFileError>, NativeServiceError> {
        let index = self.index(id)?;
        let document = self.documents[index]
            .as_ref()
            .ok_or(NativeServiceError::ClosedDocument)?;
        if let SaveIntent::SaveAs(path)
        | SaveIntent::ExportCopy(path)
        | SaveIntent::ExportPortable(path, _) = &intent
            && !has_native_suffix(path.as_path())
        {
            return Err(NativeServiceError::NativeExtensionRequired);
        }
        let target = match &intent {
            SaveIntent::Save => self.root.files().active_path(&id.0)?,
            SaveIntent::SaveAs(path)
            | SaveIntent::ExportCopy(path)
            | SaveIntent::ExportPortable(path, _) => Some(path),
            SaveIntent::Autosave => None,
        };
        if let Some(target) = target {
            self.check_import_destination(target)?;
        }
        let request = self
            .root
            .request(&id.0, &document.application, expected, intent)?;
        let publication = self
            .root
            .publish_next(&id.0)
            .map_err(Box::new)?
            .ok_or(NativeServiceError::MissingPublication)?;
        // No other writer can enter this synchronous, exclusive service call.
        debug_assert_eq!(publication.request, request);
        Ok(publication)
    }
    /// Failure retains the document and handle. No queued/active runtime can be
    /// hidden behind these cold handles; live GUI owners need managed retirement.
    pub fn close(
        &mut self,
        id: &NativeDocumentId,
        disposition: CloseDisposition,
    ) -> Result<SaveSessionClosure<NativeFileError>, NativeServiceError> {
        let index = self.index(id)?;
        let document = self.documents[index]
            .as_ref()
            .ok_or(NativeServiceError::ClosedDocument)?;
        document.application.check_close()?;
        let closed = self.root.close(&id.0, &document.application, disposition)?;
        let _closed_document = self.documents[index].take();
        Ok(closed)
    }
}
/// Prepare an explicit native destination before overwrite confirmation.
/// Saving never appends this suffix implicitly. Existing suffix case is preserved.
pub fn native_destination(path: SavePath) -> Result<SavePath, InvalidSavePath> {
    let mut result = path.as_path().to_path_buf();
    let name = result.file_name().ok_or(InvalidSavePath)?;
    if !has_native_suffix(&result) {
        let mut name = name.to_os_string();
        name.push(".ptz.zip");
        result.set_file_name(name);
    }
    SavePath::try_from(result)
}
fn has_native_suffix(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|name| {
        let bytes = name.as_encoded_bytes();
        bytes
            .get(bytes.len().saturating_sub(b".ptz.zip".len())..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(b".ptz.zip"))
    })
}
#[cfg(test)]
mod tests;
