//! Retained V1 import reports and their explicit export.
use super::*;

impl NativeProjectFiles {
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
}
