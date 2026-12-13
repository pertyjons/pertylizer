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

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use super::native_recovery::{ClaimedLine, HeadCapability, RecoveryAccess, RecoveryError};
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
type ClaimedLine = std::convert::Infallible;
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
type HeadCapability = std::convert::Infallible;
#[derive(Debug, thiserror::Error)]
pub enum NativeFileError {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    #[error(transparent)]
    Recovery(#[from] RecoveryError),
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    #[error("unable to validate selected recovery capture: {0}")]
    InvalidRecovery(#[source] std::sync::Arc<RecoveryError>),
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    #[error("recovery capture needs detached inspection: {0}")]
    DetachedRecovery(#[source] Box<super::native_recovery::Detachment>),
    #[error("recovery head durability has not been confirmed")]
    UnconfirmedRecovery,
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
    #[error("the destination no longer contains the expected native publication")]
    ChangedPublication,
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
    pub(crate) require_witness: bool,
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    recovery: Option<RecoveryAccess>,
    #[cfg(test)]
    pub(crate) generate_publication: fn() -> Result<PublicationId, PublicationError>,
    #[cfg(test)]
    pub(crate) sync_directory: fn(&File) -> io::Result<()>,
}
fn unavailable_recovery() -> NativeFileError {
    #[cfg(test)]
    panic!("disabled native backend must never receive recovery calls");
    #[cfg(not(test))]
    NativeFileError::RecoveryUnavailable
}

impl NativeFileBackend {
    fn write_image(
        &mut self,
        path: &SavePath,
        document: &synth_project_v2::document::ProjectDocument,
        assets: &synth_project_v2::assets::CanonicalAssets,
        witness: DestinationWitness,
    ) -> Result<ProjectWriteOutcome<NativeFileError>, NativeFileError> {
        self.admit_project_path(path)?;
        #[cfg(not(test))]
        let publication = PublicationId::generate()?;
        #[cfg(test)]
        let publication = (self.generate_publication)()?;
        let write_contents = |file: &mut File| {
            archive::encode(file, document, assets, publication, self.limits)
                .map_err(NativeFileError::from)
        };
        let sync = {
            #[cfg(test)]
            {
                self.sync_directory
            }
            #[cfg(not(test))]
            {
                File::sync_all
            }
        };
        let outcome = match (self.require_witness, witness) {
            (false, _) => atomic::write_with_directory_sync(path.as_path(), write_contents, sync)?,
            (true, DestinationWitness::Other) => {
                atomic::write_new_with_directory_sync(path.as_path(), write_contents, sync)?
            }
            (true, DestinationWitness::Active(expected)) => {
                let expected = expected.ok_or(NativeFileError::ChangedPublication)?;
                match open_regular(path.as_path()) {
                    Ok(mut lock) => {
                        lock.try_lock().map_err(io::Error::from)?;
                        verify_locked_file(&lock, path.as_path())?;
                        let current = archive::decode(&mut lock, self.limits)?;
                        if !matches!(current, DecodedArchive::Native { publication, .. } if publication == expected)
                        {
                            return Err(NativeFileError::ChangedPublication);
                        }
                        atomic::write_with_directory_sync(
                            path.as_path(),
                            |writer| {
                                write_contents(writer)?;
                                verify_locked_file(&lock, path.as_path())
                            },
                            sync,
                        )?
                    }
                    Err(NativeFileError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                        atomic::write_new_with_directory_sync(path.as_path(), write_contents, sync)?
                    }
                    Err(error) => return Err(error),
                }
            }
        };
        Ok(match outcome {
            DurableWriteOutcome::Durable(()) => ProjectWriteOutcome::Durable {
                publication: Some(publication),
            },
            DurableWriteOutcome::ReplacedWithoutDurability { error, .. } => {
                ProjectWriteOutcome::ReplacedWithoutDurability {
                    publication: Some(publication),
                    source: error.into(),
                }
            }
        })
    }
    pub(crate) fn reserved_root(&self) -> &NativeRecoveryRoot {
        &self.recovery_root
    }

    pub(crate) const fn new(limits: ArchiveLimits, recovery_root: NativeRecoveryRoot) -> Self {
        Self {
            limits,
            require_witness: false,
            recovery_root,
            #[cfg(all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ))]
            recovery: None,
            #[cfg(test)]
            sync_directory: File::sync_all,
            #[cfg(test)]
            generate_publication: PublicationId::generate,
        }
    }
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub(crate) fn enable_recovery(&mut self) {
        self.recovery = Some(RecoveryAccess::new());
    }

    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    fn store(
        &mut self,
    ) -> Result<std::sync::Arc<super::native_recovery::RecoveryStore>, NativeFileError> {
        self.recovery
            .as_mut()
            .ok_or_else(unavailable_recovery)?
            .store(&self.recovery_root, self.limits)
    }
}
/// Open an existing regular file while the caller serializes namespace changes.
pub fn open_regular(path: &Path) -> Result<File, NativeFileError> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(NativeFileError::NonRegular(path.into()));
    }
    let mut options = File::options();
    options.read(true);
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(super::native_recovery::NONBLOCK_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(NativeFileError::NonRegular(path.into()));
    }
    Ok(file)
}

/// Cooperating writers lock the inode they decode. Check its link again after
/// encoding the successor to detect a rename during staging.
fn verify_locked_file(file: &File, path: &Path) -> Result<(), NativeFileError> {
    let named = open_regular(path)?;
    #[cfg(unix)]
    let same = {
        use std::os::unix::fs::MetadataExt;
        let held = file.metadata()?;
        let current = named.metadata()?;
        (held.dev(), held.ino()) == (current.dev(), current.ino())
    };
    #[cfg(windows)]
    let same =
        same_file::Handle::from_file(file.try_clone()?)? == same_file::Handle::from_file(named)?;
    #[cfg(not(any(unix, windows)))]
    let same = {
        drop(named);
        let _held = file;
        false
    };
    if same {
        Ok(())
    } else {
        Err(NativeFileError::ChangedPublication)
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
/// A leased, not-yet-created WAV has no inode. Distinct existing parent
/// directories or distinct ASCII leaf names on Unix establish disjoint names.
pub(crate) fn same_job_destination(
    leased: &SavePath,
    other: &SavePath,
) -> Result<bool, NativeFileError> {
    match same_destination(leased, other) {
        Err(NativeFileError::AliasIdentityUnavailable) => {
            let a = resolved(leased.as_path())?;
            let b = resolved(other.as_path())?;
            if let (Some(left), Some(right)) = (a.parent(), b.parent())
                && !super::native_recovery_root::same_existing_identity(left, right)?
            {
                return Ok(false);
            }
            #[cfg(unix)]
            if let (Some(left), Some(right)) = (a.file_name(), b.file_name()) {
                let left = left.as_encoded_bytes();
                let right = right.as_encoded_bytes();
                if left.is_ascii() && right.is_ascii() && !left.eq_ignore_ascii_case(right) {
                    return Ok(false);
                }
            }
            Err(NativeFileError::AliasIdentityUnavailable)
        }
        other => other,
    }
}

pub(crate) fn same_destination(left: &SavePath, right: &SavePath) -> Result<bool, NativeFileError> {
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

impl SaveBackend for NativeFileBackend {
    type Error = NativeFileError;
    type RecoveryLine = ClaimedLine;
    type RecoveryHead = HeadCapability;
    fn admit_project_path(&mut self, path: &SavePath) -> Result<(), Self::Error> {
        self.recovery_root.admit(path.as_path())?;
        Ok(())
    }
    fn recovery_policy(&self) -> RecoveryPolicy {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        if self.recovery.is_some() {
            return RecoveryPolicy::Enabled;
        }
        RecoveryPolicy::Disabled
    }
    fn load_project(&mut self, path: &SavePath) -> Result<LoadedProject, Self::Error> {
        self.admit_project_path(path)?;
        let mut file = open_regular(path.as_path())?;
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
        same_destination(left, right)
    }
    fn write_project(
        &mut self,
        path: &SavePath,
        capture: &CanonicalCapture,
        witness: DestinationWitness,
    ) -> Result<ProjectWriteOutcome<Self::Error>, Self::Error> {
        let snapshot = capture.snapshot();
        self.write_image(path, snapshot.document(), snapshot.assets(), witness)
    }
    fn write_portable(
        &mut self,
        path: &SavePath,
        image: &synth_project_v2::sampling::PreparedPortableProject,
    ) -> Result<Option<ProjectWriteOutcome<Self::Error>>, Self::Error> {
        self.write_image(
            path,
            image.document(),
            image.assets(),
            DestinationWitness::Other,
        )
        .map(Some)
    }
    fn offered_recovery(&mut self) -> BackendRecoveryDiscovery<Self> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            self.recovery
                .as_mut()
                .ok_or_else(unavailable_recovery)?
                .discover(&self.recovery_root, self.limits)
        }
        #[cfg(not(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        {
            Err(unavailable_recovery())
        }
    }
    fn load_recovery(
        &mut self,
        line: &Self::RecoveryLine,
        head: &Self::RecoveryHead,
        mode: RecoveryOpenMode,
    ) -> Result<RecoveryRead<Self::Error>, Self::Error> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            self.store()?.read_capture(line, head, mode)
        }
        #[cfg(not(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        {
            let _ = (head, mode);
            match *line {}
        }
    }
    fn new_recovery_line(
        &mut self,
        seed: RecoveryLineSeed,
    ) -> Result<Self::RecoveryLine, Self::Error> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            self.store()?.allocate(seed)
        }
        #[cfg(not(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        {
            let _ = seed;
            Err(unavailable_recovery())
        }
    }
    fn write_recovery(
        &mut self,
        line: &Self::RecoveryLine,
        head: Option<&Self::RecoveryHead>,
        path: Option<&SavePath>,
        base: Option<PublicationId>,
        capture: &CanonicalCapture,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, Self::Error>, Self::Error> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            self.store()?.write_capture(line, head, path, base, capture)
        }
        #[cfg(not(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        {
            let _ = (head, path, base, capture);
            match *line {}
        }
    }
    fn retire_recovery(
        &mut self,
        line: &Self::RecoveryLine,
        head: &Self::RecoveryHead,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, Self::Error>, Self::Error> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        {
            self.store()?.retire_capture(line, head)
        }
        #[cfg(not(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        {
            let _ = head;
            match *line {}
        }
    }
}
