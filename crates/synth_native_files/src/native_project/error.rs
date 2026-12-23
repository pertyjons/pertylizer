//! Failures from the native file service.
use super::*;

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
