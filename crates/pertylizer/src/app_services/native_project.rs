//! Experimental application file service for separately owned, editing-only native documents.
//!
//! This service has no renderer, activation API, V1 projection or recovery writer.
//! It cannot replace a running GUI project. Its callers serialize filesystem
//! namespace changes during I/O, as required by the durable file adapter.
use crate::io::native_project::NativeFileBackend;
pub use crate::io::native_project::NativeFileError;
pub use crate::io::native_recovery_root::{NativeRecoveryRoot, RecoveryRootError};
use std::{collections::TryReserveError, convert::Infallible};
use synth_project_v2::{
    archive::ArchiveLimits,
    authoring::{
        application::{ApplicationReservation, ApplicationService},
        operations::{ApplicationLimits, AtomicEdit, OperationAdmissionError, OperationResult},
        revision::{ExpectedRevision, ProjectSnapshot},
        save::*,
    },
};

#[derive(Debug, Clone, Copy)]
pub struct NativeFileLimits {
    pub archive: ArchiveLimits,
    pub application: ApplicationLimits,
    pub saves: SaveLimits,
    pub opens: FileOpenLimits,
}

/// Opaque root-minted identity. Closing expires every copy of this handle.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct NativeDocumentId(SaveSessionId);

#[derive(Debug, thiserror::Error)]
pub enum NativeServiceError {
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
    #[error("native document is not open in this file service")]
    ClosedDocument,
    #[error("native document capacity is exhausted")]
    Capacity,
    #[error("accepted synchronous save has no publication receipt")]
    MissingPublication,
    #[error("Save As and Export Copy require a confirmed destination ending in .ptz.zip")]
    NativeExtensionRequired,
}

struct ColdDocument {
    id: NativeDocumentId,
    application: ApplicationService<Infallible>,
}

/// Keep one instance for the application lifetime. All file authority and
/// document mutation stay here; handles expose neither backend nor application.
pub struct NativeProjectFiles {
    root: ProjectFileRoot<NativeFileBackend>,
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
    fn from_backend(
        limits: NativeFileLimits,
        backend: NativeFileBackend,
    ) -> Result<Self, NativeServiceError> {
        let mut documents = Vec::new();
        documents.try_reserve_exact(limits.saves.sessions.get())?;
        documents.resize_with(limits.saves.sessions.get(), || None);
        let root = ProjectFileRoot::new(backend, limits.saves, limits.opens)
            .map_err(|error| NativeServiceError::Save(error.cause))?;
        Ok(Self {
            root,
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
    /// Create a distinct untitled lifetime without changing any open document.
    pub fn create(&mut self) -> Result<NativeDocumentId, NativeServiceError> {
        let index = self.vacant()?;
        let (session, application) = self.root.create_initial(self.application_limits)?;
        let id = NativeDocumentId(session);
        self.documents[index] = Some(ColdDocument {
            id: id.clone(),
            application,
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
            id: id.clone(),
            application,
        });
        Ok(id)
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
        let index = self.index(id)?;
        let document = self.documents[index]
            .as_mut()
            .ok_or(NativeServiceError::ClosedDocument)?;
        let prepared = document.application.prepare(expected, edit)?;
        Ok(match document.application.reserve(prepared) {
            ApplicationReservation::Ready(reserved) => {
                let (operation, scheduling) = reserved.publish().into_parts();
                // Preserve authored impact while deferring work; no runtime exists.
                let _deferred_scheduling = scheduling;
                operation
            }
            ApplicationReservation::Refused(result) => result.into_parts().0,
            ApplicationReservation::Foreign(_) => return Err(NativeServiceError::ClosedDocument),
        })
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
        if let SaveIntent::SaveAs(path) | SaveIntent::ExportCopy(path) = &intent
            && !has_native_suffix(path.as_path())
        {
            return Err(NativeServiceError::NativeExtensionRequired);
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
