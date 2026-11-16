//! Cold native archive adapter. The caller serializes file namespace changes
//! during admission/read/replacement; these path operations do not lock other processes.
use super::atomic::{self, DurableWriteOutcome};
use super::native_recovery_root::{NativeRecoveryRoot, RecoveryRootError};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::{operations::CanonicalCapture, save::*},
    format::{PublicationError, PublicationId},
};

#[derive(Debug, thiserror::Error)]
pub enum NativeFileError {
    #[error(transparent)]
    RecoveryRoot(#[from] RecoveryRootError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Publication(#[from] PublicationError),
    #[error(transparent)]
    Archive(#[from] archive::ArchiveError),
    #[error(transparent)]
    Atomic(#[from] atomic::AtomicWriteError),
    #[error(transparent)]
    Durability(#[from] atomic::DirectorySyncError),
    #[error(transparent)]
    Path(#[from] InvalidSavePath),
    #[error(transparent)]
    Document(#[from] synth_project_v2::authoring::revision::RevisionError),
    #[error("project input must be a regular file: {0}")]
    NonRegular(PathBuf),
    #[error("legacy project requires explicit conversion before native admission")]
    ImportRequired,
    #[error("native recovery is not enabled")]
    RecoveryUnavailable,
    #[error("cannot establish whether file paths identify distinct destinations")]
    AliasIdentityUnavailable,
}

pub(crate) struct NativeFileBackend {
    limits: ArchiveLimits,
    recovery_root: NativeRecoveryRoot,
    #[cfg(test)]
    pub(crate) generate_publication: fn() -> Result<PublicationId, PublicationError>,
    #[cfg(test)]
    pub(crate) sync_directory: fn(&File) -> io::Result<()>,
}
impl NativeFileBackend {
    pub(crate) const fn new(limits: ArchiveLimits, recovery_root: NativeRecoveryRoot) -> Self {
        Self {
            limits,
            recovery_root,
            #[cfg(test)]
            sync_directory: File::sync_all,
            #[cfg(test)]
            generate_publication: PublicationId::generate,
        }
    }
}
fn metadata(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::metadata(path) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
fn resolved(path: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(path) {
        Ok(value) => Ok(value),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = path
                .parent()
                .ok_or_else(|| io::Error::other("destination has no parent"))?;
            let name = path
                .file_name()
                .ok_or_else(|| io::Error::other("destination has no name"))?;
            Ok(fs::canonicalize(parent)?.join(name))
        }
        Err(error) => Err(error),
    }
}
impl SaveBackend for NativeFileBackend {
    type Error = NativeFileError;
    type RecoveryLine = std::convert::Infallible;
    type RecoveryHead = std::convert::Infallible;
    fn admit_project_path(&mut self, path: &SavePath) -> Result<(), Self::Error> {
        self.recovery_root.admit(path.as_path())?;
        Ok(())
    }
    fn recovery_policy(&self) -> RecoveryPolicy {
        RecoveryPolicy::Disabled
    }
    fn load_project(&mut self, path: &SavePath) -> Result<LoadedProject, Self::Error> {
        self.admit_project_path(path)?;
        if !fs::symlink_metadata(path.as_path())?.is_file() {
            return Err(NativeFileError::NonRegular(path.as_path().into()));
        }
        let mut file = File::open(path.as_path())?;
        if !file.metadata()?.is_file() {
            return Err(NativeFileError::NonRegular(path.as_path().into()));
        }
        match archive::decode(&mut file, self.limits)? {
            DecodedArchive::Native {
                document,
                assets,
                publication,
            } => Ok(LoadedProject::new((*document).into_candidate(), assets)?
                .with_publication(publication)),
            DecodedArchive::Legacy { .. } => Err(NativeFileError::ImportRequired),
        }
    }
    fn normalize_destination(
        &mut self,
        _: &CanonicalCapture,
        path: &SavePath,
    ) -> Result<SavePath, Self::Error> {
        // Save must retain the exact admitted active path. Explicit Save As and
        // Export Copy naming is handled before the service queues either intent.
        Ok(SavePath::try_from(path.as_path().to_path_buf())?)
    }
    fn same_destination(&mut self, left: &SavePath, right: &SavePath) -> Result<bool, Self::Error> {
        if resolved(left.as_path())? == resolved(right.as_path())? {
            return Ok(true);
        }
        let (a, b) = match (metadata(left.as_path())?, metadata(right.as_path())?) {
            (Some(a), Some(b)) => (a, b),
            (None, None) => {
                // Missing names cannot prove distinctness on case-insensitive
                // filesystems. Retain both owners until a path is restored or
                // the caller explicitly closes the missing-file document.
                return Err(NativeFileError::AliasIdentityUnavailable);
            }
            _ => return Ok(false),
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Ok((a.dev(), a.ino()) == (b.dev(), b.ino()))
        }
        #[cfg(windows)]
        {
            let _existing = (a, b);
            Ok(same_file::is_same_file(left.as_path(), right.as_path())?)
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _existing = (a, b);
            Err(NativeFileError::AliasIdentityUnavailable)
        }
    }
    fn write_project(
        &mut self,
        path: &SavePath,
        capture: &CanonicalCapture,
    ) -> Result<ProjectWriteOutcome<Self::Error>, Self::Error> {
        self.admit_project_path(path)?;
        #[cfg(not(test))]
        let publication = PublicationId::generate()?;
        #[cfg(test)]
        let publication = (self.generate_publication)()?;
        let snapshot = capture.snapshot();
        let write_contents = |file: &mut File| {
            archive::encode(
                file,
                snapshot.document(),
                snapshot.assets(),
                publication,
                self.limits,
            )
            .map_err(NativeFileError::from)
        };
        #[cfg(not(test))]
        let outcome = atomic::write_durable_with(path.as_path(), write_contents)?;
        #[cfg(test)]
        let outcome =
            atomic::write_with_directory_sync(path.as_path(), write_contents, self.sync_directory)?;
        Ok(match outcome {
            DurableWriteOutcome::Durable(()) => ProjectWriteOutcome::Durable {
                publication: Some(publication),
            },
            DurableWriteOutcome::ReplacedWithoutDurability { error, .. } => {
                ProjectWriteOutcome::ReplacedWithoutDurability(error.into())
            }
        })
    }
    fn offered_recovery(&mut self) -> BackendRecoveryDiscovery<Self> {
        recovery_unavailable()
    }
    fn load_recovery(
        &mut self,
        _: &Self::RecoveryLine,
        _: &Self::RecoveryHead,
        _: RecoveryOpenMode,
    ) -> Result<RecoveryRead<Self::Error>, Self::Error> {
        recovery_unavailable()
    }
    fn new_recovery_line(
        &mut self,
        _: synth_project_v2::authoring::save::RecoveryLineSeed,
    ) -> Result<Self::RecoveryLine, Self::Error> {
        recovery_unavailable()
    }
    fn write_recovery(
        &mut self,
        _: &Self::RecoveryLine,
        _: Option<&Self::RecoveryHead>,
        _: Option<&SavePath>,
        _: Option<PublicationId>,
        _: &CanonicalCapture,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, Self::Error>, Self::Error> {
        recovery_unavailable()
    }
    fn retire_recovery(
        &mut self,
        _: &Self::RecoveryLine,
        _: &Self::RecoveryHead,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, Self::Error>, Self::Error> {
        recovery_unavailable()
    }
}

fn recovery_unavailable<T>() -> Result<T, NativeFileError> {
    #[cfg(test)]
    panic!("disabled native backend must never receive recovery calls");
    #[cfg(not(test))]
    Err(NativeFileError::RecoveryUnavailable)
}
