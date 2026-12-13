//! Cold explicit V1 input. Capture the complete inventory before conversion.
use super::{NativeRecoveryRoot, RecoveryRootError};
use std::fs::{self, File};
use std::io;
use std::path::PathBuf;
use synth_project_v2::authoring::save::SavePath;
pub use synth_v1_import::conversion::file::ImportFileLimits;
use synth_v1_import::conversion::{
    file::{SourceReadError, read_capture},
    source::SourceCapture,
};

#[derive(Debug, thiserror::Error)]
pub enum ImportFileError {
    #[error(transparent)]
    RecoveryRoot(#[from] RecoveryRootError),
    #[error("V1 import requires a regular file: {0}")]
    NonRegular(PathBuf),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Source(#[from] SourceReadError),
}

/// The caller serializes namespace changes during admission and file I/O, as
/// for native open. No source path or file ownership is granted to the result.
pub fn capture_v1_project(
    path: &SavePath,
    reserved: &NativeRecoveryRoot,
    limits: ImportFileLimits,
) -> Result<SourceCapture, ImportFileError> {
    capture_file(path, reserved, limits).map(|(capture, _source)| capture)
}

pub(super) struct ImportSourceFile {
    original: PathBuf,
    #[cfg(unix)]
    file: File,
    #[cfg(windows)]
    file: same_file::Handle,
}
impl ImportSourceFile {
    pub(super) fn protects(&self, path: &std::path::Path) -> io::Result<bool> {
        if path == self.original {
            return Ok(true);
        }
        let target = match fs::canonicalize(path) {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let parent = path
                    .parent()
                    .ok_or_else(|| io::Error::other("missing parent"))?;
                let name = path
                    .file_name()
                    .ok_or_else(|| io::Error::other("missing filename"))?;
                return Ok(fs::canonicalize(parent)?.join(name) == self.original);
            }
            Err(error) => return Err(error),
        };
        if target == self.original {
            return Ok(true);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let source = self.file.metadata()?;
            let other = fs::metadata(target)?;
            Ok((source.dev(), source.ino()) == (other.dev(), other.ino()))
        }
        #[cfg(windows)]
        {
            Ok(self.file == same_file::Handle::from_path(target)?)
        }
        #[cfg(not(any(unix, windows)))]
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unqualified source identity",
        ))
    }
}

pub(super) fn capture_file(
    path: &SavePath,
    reserved: &NativeRecoveryRoot,
    limits: ImportFileLimits,
) -> Result<(SourceCapture, ImportSourceFile), ImportFileError> {
    let path = path.as_path();
    reserved.admit(path)?;
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(ImportFileError::NonRegular(path.into()));
    }
    let mut file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(ImportFileError::NonRegular(path.into()));
    }
    let original = fs::canonicalize(path)?;
    let capture = read_capture(&mut file, limits)?;
    let source = ImportSourceFile {
        original,
        #[cfg(unix)]
        file,
        #[cfg(windows)]
        file: same_file::Handle::from_file(file)?,
    };
    Ok((capture, source))
}
