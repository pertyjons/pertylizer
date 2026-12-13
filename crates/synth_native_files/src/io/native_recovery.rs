//! Native recovery storage. All operations are cold and use nonblocking locks.
//! The cache is private to cooperating processes; external namespace mutation
//! during an operation is outside its exclusion contract.
mod adapter;
mod types;
use super::atomic::{self, DurableWriteOutcome};
use super::native_recovery_root::{NativeRecoveryRoot, RecoveryRootError};
pub(crate) use adapter::{ClaimedLine, HeadCapability, RecoveryAccess};
use serde::{Deserialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    assets::CanonicalAssets,
    authoring::save::RecoveryLineSeed,
    document::ProjectDocument,
    format::{PublicationError, PublicationId},
};
use types::*;
pub(crate) use types::{Association, Eligibility, ObservedHead, RecoveryLineId};
pub use types::{Detachment, UncertainHead};

#[derive(Debug, thiserror::Error)]
pub enum RecoveryError {
    #[error(transparent)]
    Root(#[from] RecoveryRootError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Entropy(#[from] PublicationError),
    #[error(transparent)]
    Archive(#[from] archive::ArchiveError),
    #[error(transparent)]
    Atomic(#[from] atomic::AtomicWriteError),
    #[error(transparent)]
    Durability(#[from] atomic::DirectorySyncError),
    #[error("recovery head replacement has uncertain durability: {source}")]
    UncertainHead {
        uncertainty: Box<UncertainHead>,
        #[source]
        source: atomic::DirectorySyncError,
    },
    #[error("recovery coordination is held by another operation or live session")]
    Busy,
    #[error("recovery capability belongs to a replaced cache, line or head")]
    StaleCapability,
    #[error("recovery path is not a regular file or private directory: {0}")]
    NonRegular(PathBuf),
    #[error("recovery metadata exceeds its admitted size")]
    MetadataLimit,
    #[error("unsupported recovery head format or version")]
    UnsupportedHead,
    #[error("recovery association must name an absolute file path")]
    InvalidAssociation,
    #[error("a live recovery head must have a positive order")]
    InvalidHeadOrder,
    #[error("recovery head order is exhausted")]
    OrderExhausted,
    #[error("recovery archive bytes or capture identity differ from the selected head")]
    Integrity,
    #[error("recovery line has no selected live capture")]
    NoCapture,
}

/// Collection failures preserve whether a replacement head is already durable.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CollectionFailure {
    #[error(transparent)]
    Unconfirmed(#[from] RecoveryError),
    #[error("recovery head is durable but obsolete archive cleanup failed: {source}")]
    Cleanup {
        confirmed: Box<ObservedHead>,
        #[source]
        source: RecoveryError,
    },
}

/// One independent lifetime lock. Dropping it releases the kernel claim.
/// The coordination file is never unlinked by this implementation.
pub(crate) struct LineClaim {
    cache: CacheGeneration,
    line: RecoveryLineId,
    lock: KernelClaim,
}
impl LineClaim {
    #[cfg(test)]
    pub(crate) fn id(&self) -> RecoveryLineId {
        self.line
    }
}
struct CaptureWrite<'a> {
    order: HeadOrder,
    document: &'a ProjectDocument,
    assets: &'a CanonicalAssets,
    association: Association,
}
pub(crate) struct RecoveryStore {
    root: PathBuf,
    generation: CacheGeneration,
    coordination: File,
    limits: ArchiveLimits,
    #[cfg(test)]
    sync_directory: fn(RecoveryWrite, &File) -> io::Result<()>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecoveryWrite {
    Archive,
    Head,
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) const NONBLOCK_NOFOLLOW: i32 = (1 << 11) | (1 << 17);
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(super) const NONBLOCK_NOFOLLOW: i32 = (1 << 11) | (1 << 15);

fn regular(path: &Path) -> Result<File, RecoveryError> {
    open_regular(path, true)
}
fn open_regular(path: &Path, writable: bool) -> Result<File, RecoveryError> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(RecoveryError::NonRegular(path.into()));
    }
    open_regular_handle(path, writable)
}
fn open_regular_handle(path: &Path, writable: bool) -> Result<File, RecoveryError> {
    let mut options = OpenOptions::new();
    options.read(true).write(writable);
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Linux UAPI asm-generic/fcntl.h; arm64 overrides O_NOFOLLOW in
        // arch/arm64/include/uapi/asm/fcntl.h (bit 15, not generic bit 17).
        // O_NONBLOCK prevents a FIFO swap from blocking before handle validation;
        // O_NOFOLLOW rejects a final-component symlink even after the precheck.
        options.custom_flags(NONBLOCK_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(RecoveryError::NonRegular(path.into()));
    }
    Ok(file)
}
fn inspect_original_handle(
    file: &File,
    reserved: &NativeRecoveryRoot,
) -> Result<Option<Detachment>, RecoveryError> {
    use std::os::{fd::AsRawFd, unix::fs::MetadataExt};
    if file.metadata()?.nlink() != 1 {
        return Ok(Some(Detachment::AliasedOriginal));
    }
    let opened = fs::canonicalize(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
    match reserved.admit(&opened) {
        Ok(()) => Ok(None),
        Err(RecoveryRootError::Reserved(_)) => Ok(Some(Detachment::ReservedPath)),
        Err(error) => Err(error.into()),
    }
}
struct KernelClaim(File);
impl Drop for KernelClaim {
    fn drop(&mut self) {
        // Explicit unlock prevents a concurrent process spawn's transient
        // inherited descriptor from extending this operation's claim. If unlock
        // fails, closing our descriptor is the conservative fallback: a surviving
        // duplicate may keep exclusion longer, but cannot grant unsafe access.
        if self.0.unlock().is_err() {
            // File's destructor still closes our descriptor after this method.
        }
    }
}
fn lock(file: File) -> Result<KernelClaim, RecoveryError> {
    file.try_lock().map_err(|error| match error {
        std::fs::TryLockError::WouldBlock => RecoveryError::Busy,
        std::fs::TryLockError::Error(error) => RecoveryError::Io(error),
    })?;
    Ok(KernelClaim(file))
}
fn same_file(left: &File, right: &File) -> Result<bool, RecoveryError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let a = left.metadata()?;
        let b = right.metadata()?;
        Ok((a.dev(), a.ino()) == (b.dev(), b.ino()))
    }
    #[cfg(windows)]
    {
        Ok(same_file::Handle::from_file(left.try_clone()?)?
            == same_file::Handle::from_file(right.try_clone()?)?)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _handles = (left, right);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "recovery file identity is unsupported",
        )
        .into())
    }
}
fn directory(path: &Path) -> Result<(), RecoveryError> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(RecoveryError::NonRegular(path.into()));
    }
    Ok(())
}
fn create_directory(path: &Path) -> Result<(), RecoveryError> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    Ok(())
}
fn read_json<T: DeserializeOwned>(file: &mut File, expected: &str) -> Result<T, RecoveryError> {
    const METADATA_LIMIT: u64 = 64 * 1024;
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    file.take(METADATA_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > METADATA_LIMIT {
        return Err(RecoveryError::MetadataLimit);
    }
    // This probe deliberately ignores the body; the selected version's closed
    // schema below rejects all unknown, duplicate and missing required fields.
    #[derive(Deserialize)]
    struct Header {
        format: String,
        version: u32,
    }
    let header: Header = serde_json::from_slice(&bytes)?;
    if header.format != expected || header.version != 1 {
        return Err(RecoveryError::UnsupportedHead);
    }
    Ok(serde_json::from_slice(&bytes)?)
}
fn durable<T>(outcome: DurableWriteOutcome<T>) -> Result<T, RecoveryError> {
    match outcome {
        DurableWriteOutcome::Durable(value) => Ok(value),
        DurableWriteOutcome::ReplacedWithoutDurability { error, .. } => Err(error.into()),
    }
}
fn digest(file: &mut File) -> Result<ArchiveDigest, RecoveryError> {
    file.seek(SeekFrom::Start(0))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(ArchiveDigest::from(<[u8; 32]>::from(hasher.finalize())))
}

/// Publish only fully initialized coordination metadata, with its lock already
/// held. A competing opener can see either no name or a complete locked file.
fn initialize_coordination(root: &Path) -> Result<KernelClaim, RecoveryError> {
    let path = root.join("coordination.lock");
    match regular(&path) {
        Ok(file) => return lock(file),
        Err(RecoveryError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut temporary = tempfile::NamedTempFile::with_prefix_in(".initialization-", root)?;
    let claim = lock(temporary.as_file().try_clone()?)?;
    let generation = CacheGeneration::generate()?;
    serde_json::to_writer(temporary.as_file_mut(), &CacheMetadata::new(generation))?;
    temporary.as_file().sync_all()?;
    match temporary.persist_noclobber(&path) {
        Ok(file) => {
            drop(file);
            File::open(root)?.sync_all()?;
            Ok(claim)
        }
        Err(error) => {
            let tempfile::PersistError { error, file } = error;
            file.close()?;
            drop(claim);
            if error.kind() == io::ErrorKind::AlreadyExists {
                lock(regular(&path)?)
            } else {
                Err(error.into())
            }
        }
    }
}

impl RecoveryStore {
    /// The caller supplies an existing private cache directory. A missing or
    /// malformed generation is not repaired or overwritten by an opener.
    pub(crate) fn open(root: PathBuf, limits: ArchiveLimits) -> Result<Self, RecoveryError> {
        if !cfg!(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "native recovery filesystem adapter is not qualified on this platform",
            )
            .into());
        }
        directory(&root)?;
        let mut initialization = initialize_coordination(&root)?;
        let coordination = &mut initialization.0;
        let generation =
            read_json::<CacheMetadata>(coordination, "pertylizer-recovery-cache")?.validate()?;
        // Keep an unlocked identity anchor. The operation lock is acquired on a
        // separate open description, so its drop cannot unlock another operation.
        let coordination = coordination.try_clone()?;
        drop(initialization);
        Ok(Self {
            root,
            generation,
            coordination,
            limits,
            #[cfg(test)]
            sync_directory: |_, file| file.sync_all(),
        })
    }
    fn operation(&self) -> Result<KernelClaim, RecoveryError> {
        directory(&self.root)?;
        let file = regular(&self.root.join("coordination.lock"))?;
        let mut claim = lock(file)?;
        let file = &mut claim.0;
        if !same_file(file, &self.coordination)?
            || read_json::<CacheMetadata>(file, "pertylizer-recovery-cache")?.validate()?
                != self.generation
        {
            return Err(RecoveryError::StaleCapability);
        }
        Ok(claim)
    }
    fn line_path(&self, line: RecoveryLineId) -> PathBuf {
        self.root.join(line.filename())
    }
    fn validate_claim(&self, claim: &LineClaim) -> Result<PathBuf, RecoveryError> {
        if claim.cache != self.generation {
            return Err(RecoveryError::StaleCapability);
        }
        let path = self.line_path(claim.line);
        directory(&path)?;
        let current = regular(&path.join("line.lock"))?;
        if !same_file(&claim.lock.0, &current)? {
            return Err(RecoveryError::StaleCapability);
        }
        Ok(path)
    }
    pub(crate) fn new_line(&self, seed: RecoveryLineSeed) -> Result<LineClaim, RecoveryError> {
        let _operation = self.operation()?;
        let line = RecoveryLineId::parse(&seed.to_string())?;
        let path = self.line_path(line);
        create_directory(&path)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path.join("line.lock"))?;
        let file = lock(file)?;
        file.0.sync_all()?;
        File::open(&path)?.sync_all()?;
        File::open(&self.root)?.sync_all()?;
        let claim = LineClaim {
            cache: self.generation,
            line,
            lock: file,
        };
        let initial = Head {
            format: "pertylizer-recovery-head".into(),
            version: 1,
            cache: self.generation,
            line,
            order: HeadOrder::INITIAL,
            body: HeadState::Retired {},
        };
        self.write_head(&path, None, &initial)?;
        Ok(claim)
    }
    fn read_head(&self, path: &Path, claim: &LineClaim) -> Result<Head, RecoveryError> {
        let head: Head = read_json(
            &mut open_regular(&path.join("head.json"), false)?,
            "pertylizer-recovery-head",
        )?;
        head.validate(self.generation, claim.line)?;
        Ok(head)
    }
    fn write<T>(
        &self,
        path: &Path,
        stage: RecoveryWrite,
        payload: impl FnOnce(&mut File) -> Result<T, RecoveryError>,
    ) -> Result<DurableWriteOutcome<T>, RecoveryError> {
        #[cfg(test)]
        {
            atomic::write_with_directory_sync(path, payload, |file| {
                (self.sync_directory)(stage, file)
            })
        }
        #[cfg(not(test))]
        {
            let _stage = stage;
            atomic::write_durable_with(path, payload)
        }
    }
    fn write_head(
        &self,
        path: &Path,
        previous: Option<&Head>,
        head: &Head,
    ) -> Result<(), RecoveryError> {
        match self.write(&path.join("head.json"), RecoveryWrite::Head, |file| {
            serde_json::to_writer(file, head).map_err(RecoveryError::from)
        })? {
            DurableWriteOutcome::Durable(()) => Ok(()),
            DurableWriteOutcome::ReplacedWithoutDurability { error, .. } => {
                Err(RecoveryError::UncertainHead {
                    uncertainty: Box::new(UncertainHead {
                        previous: previous.cloned().map(ObservedHead),
                        attempted: ObservedHead(head.clone()),
                    }),
                    source: error,
                })
            }
        }
    }
    pub(crate) fn observe(&self, claim: &LineClaim) -> Result<ObservedHead, RecoveryError> {
        let _operation = self.operation()?;
        let path = self.validate_claim(claim)?;
        Ok(ObservedHead(self.read_head(&path, claim)?))
    }
    fn check_head(
        &self,
        claim: &LineClaim,
        observed: &ObservedHead,
    ) -> Result<PathBuf, RecoveryError> {
        let path = self.validate_claim(claim)?;
        if self.read_head(&path, claim)? != observed.0 {
            return Err(RecoveryError::StaleCapability);
        }
        Ok(path)
    }
    fn archive_path(path: &Path, location: ArchiveLocation) -> PathBuf {
        path.join(format!("{}.ptz.zip", location.filename()))
    }
    fn write_archive(
        &self,
        path: &Path,
        location: ArchiveLocation,
        document: &ProjectDocument,
        assets: &CanonicalAssets,
        capture: PublicationId,
    ) -> Result<ArchiveDigest, RecoveryError> {
        let destination = Self::archive_path(path, location);
        // Random immutable names are never deliberately reused. Existing names
        // refuse before atomic replacement, under the private cache operation lock.
        if destination.try_exists()? {
            return Err(RecoveryError::StaleCapability);
        }
        durable(self.write(&destination, RecoveryWrite::Archive, |file| {
            archive::encode(file, document, assets, capture, self.limits)?;
            digest(file)
        })?)
    }
    pub(crate) fn publish(
        &self,
        claim: &LineClaim,
        observed: &ObservedHead,
        document: &ProjectDocument,
        assets: &CanonicalAssets,
        association: Association,
    ) -> Result<ObservedHead, RecoveryError> {
        let _operation = self.operation()?;
        let path = self.check_head(claim, observed)?;
        self.publish_selected(
            claim,
            &path,
            &observed.0,
            CaptureWrite {
                order: observed.0.order.next()?,
                document,
                assets,
                association,
            },
        )
    }
    fn publish_selected(
        &self,
        claim: &LineClaim,
        path: &Path,
        previous: &Head,
        input: CaptureWrite<'_>,
    ) -> Result<ObservedHead, RecoveryError> {
        if matches!(previous.body, HeadState::Live { .. }) {
            let _validated = self.decode_head(path, previous)?;
        }
        let capture = PublicationId::generate()?;
        let location = ArchiveLocation::generate()?;
        let mut head = Head {
            format: "pertylizer-recovery-head".into(),
            version: 1,
            cache: self.generation,
            line: claim.line,
            order: input.order,
            body: HeadState::Live {
                capture,
                location,
                digest: ArchiveDigest::from([0; 32]),
                association: input.association,
            },
        };
        head.validate(self.generation, claim.line)?;
        let digest = self.write_archive(path, location, input.document, input.assets, capture)?;
        if let HeadState::Live { digest: target, .. } = &mut head.body {
            *target = digest;
        }
        self.write_head(path, Some(previous), &head)?;
        Ok(ObservedHead(head))
    }
    pub(crate) fn publish_uncertain(
        &self,
        claim: &LineClaim,
        uncertainty: &UncertainHead,
        document: &ProjectDocument,
        assets: &CanonicalAssets,
        association: Association,
    ) -> Result<ObservedHead, RecoveryError> {
        let _operation = self.operation()?;
        let (path, current, highest) = self.check_uncertainty(claim, uncertainty)?;
        self.publish_selected(
            claim,
            &path,
            &current,
            CaptureWrite {
                order: highest.next()?,
                document,
                assets,
                association,
            },
        )
    }
    fn decode_head(&self, path: &Path, head: &Head) -> Result<DecodedArchive, RecoveryError> {
        let HeadState::Live {
            capture,
            location,
            digest: expected,
            ..
        } = head.body
        else {
            return Err(RecoveryError::NoCapture);
        };
        let mut file = open_regular(&Self::archive_path(path, location), false)?;
        let decoded = archive::decode(&mut file, self.limits)?;
        if digest(&mut file)? != expected
            || !matches!(&decoded, DecodedArchive::Native { publication, .. } if *publication == capture)
        {
            return Err(RecoveryError::Integrity);
        }
        Ok(decoded)
    }
    pub(crate) fn load(
        &self,
        claim: &LineClaim,
        observed: &ObservedHead,
    ) -> Result<DecodedArchive, RecoveryError> {
        let _operation = self.operation()?;
        let path = self.check_head(claim, observed)?;
        self.decode_head(&path, &observed.0)
    }
    /// Inspect only the currently selected member of an uncertain replacement.
    /// A selected retirement has no capture: an older retained archive is not
    /// authority to resurrect the discarded document. This read neither proves
    /// durability nor replaces the caller's uncertainty capability.
    pub(crate) fn load_uncertain(
        &self,
        claim: &LineClaim,
        uncertainty: &UncertainHead,
    ) -> Result<DecodedArchive, RecoveryError> {
        let _operation = self.operation()?;
        let (path, selected, _) = self.check_uncertainty(claim, uncertainty)?;
        self.decode_head(&path, &selected)
    }
    /// Exact conditional retirement is durably published before any collection.
    pub(crate) fn retire(
        &self,
        claim: &LineClaim,
        observed: &ObservedHead,
    ) -> Result<ObservedHead, RecoveryError> {
        let _operation = self.operation()?;
        let path = self.check_head(claim, observed)?;
        // Corrupt or incomplete live captures cannot authorize destructive cleanup.
        if matches!(observed.0.body, HeadState::Live { .. }) {
            let _validated = self.decode_head(&path, &observed.0)?;
        }
        let mut retired = observed.0.clone();
        retired.order = retired.order.next()?;
        retired.body = HeadState::Retired {};
        self.write_head(&path, Some(&observed.0), &retired)?;
        Ok(ObservedHead(retired))
    }
}

impl RecoveryStore {
    /// Discovery is incremental: callers admit each result against their own
    /// catalogue grant without allocating a vector proportional to cache size.
    /// The operation lock is released between entries, so callers can claim a
    /// line before advancing. Each step revalidates the retained cache identity.
    pub(crate) fn lines(&self) -> Result<RecoveryLines, RecoveryError> {
        let _operation = self.operation()?;
        Ok(RecoveryLines {
            store: Self {
                root: self.root.clone(),
                generation: self.generation,
                coordination: self.coordination.try_clone()?,
                limits: self.limits,
                #[cfg(test)]
                sync_directory: self.sync_directory,
            },
            entries: fs::read_dir(&self.root)?,
            stopped: false,
        })
    }

    #[cfg(test)]
    pub(crate) fn claim(
        &self,
        line: RecoveryLineId,
    ) -> Result<(LineClaim, ObservedHead), RecoveryError> {
        let (claim, head) = self.claim_for_inspection(line)?;
        Ok((claim, head?))
    }

    #[cfg(test)]
    fn claim_for_inspection(&self, line: RecoveryLineId) -> Result<InspectedLine, RecoveryError> {
        self.claim_available(line)?.ok_or(RecoveryError::Busy)
    }

    fn claim_available(
        &self,
        line: RecoveryLineId,
    ) -> Result<Option<InspectedLine>, RecoveryError> {
        let _operation = self.operation()?;
        let path = self.line_path(line);
        directory(&path)?;
        let file = regular(&path.join("line.lock"))?;
        let file = match lock(file) {
            Ok(claim) => claim,
            Err(RecoveryError::Busy) => return Ok(None),
            Err(error) => return Err(error),
        };
        let claim = LineClaim {
            cache: self.generation,
            line,
            lock: file,
        };
        let head = (|| {
            let head = self.read_head(&path, &claim)?;
            if matches!(head.body, HeadState::Live { .. }) {
                let _validated = self.decode_head(&path, &head)?;
            }
            Ok(ObservedHead(head))
        })();
        Ok(Some((claim, head)))
    }
    /// Resolve an explicitly requested retirement after an uncertain head cut.
    /// Even a visible retired attempt is freshly written and synchronized.
    pub(crate) fn retire_uncertain(
        &self,
        claim: &LineClaim,
        uncertainty: &UncertainHead,
    ) -> Result<ObservedHead, RecoveryError> {
        let _operation = self.operation()?;
        let (path, current, highest) = self.check_uncertainty(claim, uncertainty)?;
        if matches!(current.body, HeadState::Live { .. }) {
            let _validated = self.decode_head(&path, &current)?;
        }
        let mut retired = current.clone();
        retired.order = highest.next()?;
        retired.body = HeadState::Retired {};
        self.write_head(&path, Some(&current), &retired)?;
        Ok(ObservedHead(retired))
    }
    fn check_uncertainty(
        &self,
        claim: &LineClaim,
        uncertainty: &UncertainHead,
    ) -> Result<(PathBuf, Head, HeadOrder), RecoveryError> {
        let path = self.validate_claim(claim)?;
        uncertainty
            .attempted
            .0
            .validate(self.generation, claim.line)?;
        if let Some(previous) = &uncertainty.previous {
            previous.0.validate(self.generation, claim.line)?;
        }
        let current = self.read_head(&path, claim)?;
        if current != uncertainty.attempted.0
            && !uncertainty
                .previous
                .as_ref()
                .is_some_and(|previous| previous.0 == current)
        {
            return Err(RecoveryError::StaleCapability);
        }
        let highest = uncertainty
            .previous
            .as_ref()
            .map_or(uncertainty.attempted.0.order, |previous| {
                previous.0.order.max(uncertainty.attempted.0.order)
            });
        Ok((path, current, highest))
    }
    /// Every collection, including after a process restart, first republishes
    /// the complete selected closure and its sidecar. Rereading is insufficient.
    /// Unknown names, missing sidecars and corrupt closures never authorize deletion.
    pub(crate) fn collect(
        &self,
        claim: &LineClaim,
        observed: &ObservedHead,
    ) -> Result<ObservedHead, CollectionFailure> {
        let _operation = self.operation()?;
        let path = self.check_head(claim, observed)?;
        let confirmed = self.confirm_collection(&path, observed)?;
        match self.remove_obsolete_archives(&path, &confirmed) {
            Ok(()) => Ok(confirmed),
            Err(source) => Err(CollectionFailure::Cleanup {
                confirmed: Box::new(confirmed),
                source,
            }),
        }
    }
    fn confirm_collection(
        &self,
        path: &Path,
        observed: &ObservedHead,
    ) -> Result<ObservedHead, RecoveryError> {
        let mut confirmed = observed.0.clone();
        if let HeadState::Live {
            capture,
            digest: expected,
            location,
            ..
        } = &mut confirmed.body
        {
            let decoded = self.decode_head(path, &observed.0)?;
            let DecodedArchive::Native {
                document, assets, ..
            } = decoded
            else {
                return Err(RecoveryError::Integrity);
            };
            let next = ArchiveLocation::generate()?;
            let actual = self.write_archive(path, next, &document, &assets, *capture)?;
            if actual != *expected {
                return Err(RecoveryError::Integrity);
            }
            *location = next;
        }
        self.write_head(path, Some(&observed.0), &confirmed)?;
        Ok(ObservedHead(confirmed))
    }
    fn remove_obsolete_archives(
        &self,
        path: &Path,
        confirmed: &ObservedHead,
    ) -> Result<(), RecoveryError> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(token) = name.strip_suffix(".ptz.zip") else {
                continue;
            };
            let Ok(location) = ArchiveLocation::parse(token) else {
                continue;
            };
            if matches!(confirmed.0.body, HeadState::Live { location: selected, .. } if location == selected)
            {
                continue;
            }
            // Never traverse or delete an unexpected symlink/directory.
            if !entry.file_type()?.is_file() {
                return Err(RecoveryError::NonRegular(entry.path()));
            }
            fs::remove_file(entry.path())?;
        }
        File::open(path)?.sync_all()?;
        Ok(())
    }
}

type InspectedLine = (LineClaim, Result<ObservedHead, RecoveryError>);
pub(crate) struct RecoveryLines {
    store: RecoveryStore,
    entries: fs::ReadDir,
    stopped: bool,
}
impl Iterator for RecoveryLines {
    type Item = Result<RecoveryLineId, RecoveryError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.stopped {
            return None;
        }
        let _operation = match self.store.operation() {
            Ok(operation) => operation,
            Err(error) => {
                self.stopped = true;
                return Some(Err(error));
            }
        };
        loop {
            let entry = match self.entries.next() {
                Some(Ok(entry)) => entry,
                Some(Err(error)) => return Some(Err(error.into())),
                None => {
                    self.stopped = true;
                    return None;
                }
            };
            if entry.file_name() == "coordination.lock" {
                continue;
            }
            let parsed = entry
                .file_name()
                .to_str()
                .and_then(|name| RecoveryLineId::parse(name).ok());
            return Some((|| match parsed {
                Some(line) if entry.file_type()?.is_dir() => Ok(line),
                _ => Err(RecoveryError::NonRegular(entry.path())),
            })());
        }
    }
}
#[cfg(test)]
mod tests;

impl RecoveryStore {
    /// Classification is not destination authority. A consumer must repeat this
    /// at acceptance, then apply ordinary active-path ownership admission.
    pub(crate) fn inspect_original(
        &self,
        claim: &LineClaim,
        observed: &ObservedHead,
    ) -> Result<Eligibility, RecoveryError> {
        let _operation = self.operation()?;
        let path = self.check_head(claim, observed)?;
        let _capture = self.decode_head(&path, &observed.0)?;
        let HeadState::Live { association, .. } = &observed.0.body else {
            return Err(RecoveryError::NoCapture);
        };
        let Association::Saved { original, base } = association else {
            return Ok(Eligibility::Untitled);
        };
        let classify = || -> Result<Eligibility, RecoveryError> {
            // Resolve policy before opening any original archive bytes. The operation
            // lock also validates this cache's retained generation and identity.
            let reserved = NativeRecoveryRoot::new(self.root.clone())?;
            match reserved.admit(original) {
                Ok(()) => {}
                Err(RecoveryRootError::Reserved(_)) => {
                    return Ok(Eligibility::Detached(Detachment::ReservedPath));
                }
                Err(error) => return Err(error.into()),
            }
            let mut file = open_regular(original, false)?;
            // The pre-open name check is insufficient if a parent changed.
            // Linux exposes the opened handle's actual name; refusal to resolve
            // it is a detached diagnostic, never a manual-file witness. Multiple
            // hard links cannot identify one qualified original namespace.
            if let Some(reason) = inspect_original_handle(&file, &reserved)? {
                return Ok(Eligibility::Detached(reason));
            }
            Ok(match archive::decode(&mut file, self.limits)? {
                DecodedArchive::Native { publication, .. } if publication == *base => {
                    Eligibility::MatchingManual {
                        original: original.clone(),
                        publication,
                    }
                }
                DecodedArchive::Native { .. } => {
                    Eligibility::Detached(Detachment::DifferentPublication)
                }
                DecodedArchive::Legacy { .. } => Eligibility::Detached(Detachment::NotNative),
            })
        };
        Ok(match classify() {
            Ok(result) => result,
            Err(error) => Eligibility::Detached(Detachment::Unreadable(error)),
        })
    }
}
