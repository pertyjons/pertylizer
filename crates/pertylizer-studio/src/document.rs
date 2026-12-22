//! The application core behind an open Studio document.
mod close;
mod history;
mod limits;
mod workspace;
pub(crate) use close::CloseDocument;
use history::reclaim;
pub(crate) use limits::application_limits;
use limits::snapshot_budget;
pub(crate) use workspace::Workspace;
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

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod recovery_tests;

#[cfg(test)]
mod tests;
