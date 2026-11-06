use crate::{
    authoring::{
        operations::{CanonicalCapture, CaptureError, HistoryControlError, HistoryStateId},
        revision::ProjectRevision,
    },
    snapshot_storage::{SnapshotStorageBytes, SnapshotStorageError, bytes},
};
use std::{
    collections::TryReserveError,
    path::{Path, PathBuf},
    sync::Arc,
};

macro_rules! count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[must_use]
        pub struct $name(usize);
        impl $name {
            pub const fn new(value: usize) -> Self {
                Self(value)
            }
            pub const fn get(self) -> usize {
                self.0
            }
        }
    };
}
count!(SaveSessionCount);
count!(SaveQueueCount);
count!(RecoverySlotCount);

/// An admitted absolute output path; alias checks never retarget this path.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub struct SavePath(PathBuf);
impl TryFrom<PathBuf> for SavePath {
    type Error = InvalidSavePath;
    fn try_from(path: PathBuf) -> Result<Self, Self::Error> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(InvalidSavePath);
        }
        Ok(Self(path))
    }
}
impl SavePath {
    pub fn as_path(&self) -> &Path {
        &self.0
    }
    pub(super) fn storage(&self) -> Result<SnapshotStorageBytes, SnapshotStorageError> {
        bytes::<u8>(self.0.capacity())
    }
    pub(super) fn try_clone(&self) -> Result<Self, TryReserveError> {
        let mut path = PathBuf::new();
        path.try_reserve_exact(self.0.as_os_str().len())?;
        path.push(&self.0);
        Ok(Self(path))
    }
}
#[derive(Debug, thiserror::Error)]
#[error("save destinations must be absolute paths naming a file")]
pub struct InvalidSavePath;

/// A path supplied by a trusted backend. SaveHost obtains it only through
/// backend methods, never through ordinary frontend path input.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub struct RecoverySlot(SavePath);
impl RecoverySlot {
    pub fn new(path: SavePath) -> Self {
        Self(path)
    }
    pub fn as_path(&self) -> &Path {
        self.0.as_path()
    }
    pub(super) fn project_path(&self) -> &SavePath {
        &self.0
    }
    pub(super) fn storage(&self) -> Result<SnapshotStorageBytes, SnapshotStorageError> {
        self.0.storage()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(super) struct SessionOrdinal(pub(super) u64);
/// Ordered only within the same SaveSessionId; it is not a host-wide clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SaveSequence(pub(super) u64);
impl SaveSequence {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
    pub(super) fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
    pub(super) const ZERO: Self = Self(0);
}
#[derive(Debug, Clone)]
#[must_use]
pub struct SaveSessionId {
    pub(super) root: Arc<()>,
    pub(super) ordinal: SessionOrdinal,
}
impl PartialEq for SaveSessionId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.root, &other.root) && self.ordinal == other.ordinal
    }
}
impl Eq for SaveSessionId {}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct SaveRequestId {
    pub(super) session: SaveSessionId,
    pub(super) sequence: SaveSequence,
}
impl SaveRequestId {
    pub fn session(&self) -> &SaveSessionId {
        &self.session
    }
    pub const fn sequence(&self) -> SaveSequence {
        self.sequence
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(super) struct RecoveryIncarnation(pub(super) u64);
#[derive(Debug, Clone)]
#[must_use]
pub struct RecoveryId {
    pub(super) root: Arc<()>,
    pub(super) incarnation: RecoveryIncarnation,
}
impl PartialEq for RecoveryId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.root, &other.root) && self.incarnation == other.incarnation
    }
}
impl Eq for RecoveryId {}

#[derive(Debug)]
#[must_use]
pub enum SaveIntent {
    Save,
    SaveAs(SavePath),
    ExportCopy(SavePath),
    Autosave,
}
impl SaveIntent {
    pub(super) fn storage(&self) -> Result<SnapshotStorageBytes, SnapshotStorageError> {
        match self {
            Self::SaveAs(p) | Self::ExportCopy(p) => p.storage(),
            Self::Save | Self::Autosave => Ok(SnapshotStorageBytes::NONE),
        }
    }
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct SaveLimits {
    pub sessions: SaveSessionCount,
    pub queued_per_session: SaveQueueCount,
    pub recovery_slots: RecoverySlotCount,
    /// Retained host registry, path and capture backing; no sharing credit.
    pub storage: SnapshotStorageBytes,
    pub capture_storage: SnapshotStorageBytes,
    /// Returned receipts have their own grant; callers bound concurrently held receipts.
    pub receipt_storage: SnapshotStorageBytes,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtyState {
    Unsaved,
    Clean,
    Dirty,
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct SaveObservation {
    pub observed_revision: ProjectRevision,
    pub observed_state: HistoryStateId,
    pub saved_revision: Option<ProjectRevision>,
    pub saved_state: Option<HistoryStateId>,
    pub dirty: DirtyState,
    pub recovery_blocked_by_offer: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDisposition {
    Clean,
    Discard,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavePublicationKind {
    Manual,
    ExportCopy,
    Autosave,
}
#[derive(Debug)]
#[must_use]
pub enum RecoveryCleanup<E> {
    Removed(RecoveryId),
    Deferred(RecoveryId),
    Superseded(RecoveryId),
    Failed { id: RecoveryId, error: E },
}
#[derive(Debug)]
#[must_use]
pub struct SavePublication<E> {
    pub request: SaveRequestId,
    pub revision: ProjectRevision,
    pub history_state: HistoryStateId,
    pub kind: SavePublicationKind,
    pub destination: Option<SavePath>,
    pub cleanup: Vec<RecoveryCleanup<E>>,
}
#[derive(Debug)]
#[must_use]
pub struct SaveSessionClosure<E: std::error::Error + 'static> {
    pub session: SaveSessionId,
    pub cleanup: Vec<RecoveryCleanup<E>>,
    /// Failure to discover/inherit old untracked cleanup never reverses close.
    pub warning: Option<SaveError<E>>,
}
#[must_use]
pub struct SaveReplacement<P, E: std::error::Error + 'static> {
    pub session: SaveSessionId,
    pub application: crate::authoring::application::ApplicationService<P>,
    pub closed: SaveSessionClosure<E>,
}

#[must_use]
pub struct SaveRecoveryOpen<P, E> {
    pub session: SaveSessionId,
    pub application: crate::authoring::application::ApplicationService<P>,
    pub cleanup: Option<RecoveryCleanup<E>>,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError<E: std::error::Error + 'static> {
    #[error("save backend failed: {0}")]
    Backend(E),
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    History(#[from] HistoryControlError),
    #[error(transparent)]
    Storage(#[from] SnapshotStorageError),
    #[error(transparent)]
    Allocation(#[from] TryReserveError),
    #[error("save host retained storage or registry capacity is exhausted")]
    Capacity,
    #[error("save identity counter is exhausted")]
    CounterExhausted,
    #[error("save capability belongs to a different host")]
    ForeignHost,
    #[error("save session has expired")]
    ExpiredSession,
    #[error("Application belongs to a different open lifetime")]
    ForeignApplication,
    #[error("Application lifetime is already registered")]
    AlreadyRegistered,
    #[error("the destination is owned by another live document")]
    DestinationOwned,
    #[error("Export Copy cannot replace any active project destination")]
    ActiveExportDestination,
    #[error("the document has no active save destination")]
    MissingDestination,
    #[error("queued writes must finish or be explicitly cancelled before closing")]
    PendingWrites,
    #[error("clean close requires the actual saved history state")]
    UnsavedChanges,
    #[error("only one live untitled recovery session is admitted")]
    UntitledSessionOwned,
    #[error("the recovery slot belongs to another live document")]
    RecoverySlotOwned,
    #[error("project files and recovery slots must use separate destinations")]
    RecoveryDestination,
    #[error("the recovery cache supplied two paths for one physical slot")]
    RecoveryAlias,
    #[error("an unanswered previous-session recovery offer blocks this write")]
    RecoveryOfferPending,
    #[error("recovery incarnation is absent or superseded")]
    ExpiredRecovery,
    #[error("loaded Core must start at a fresh open revision without undo history")]
    NotFreshLoad,
    #[error("replacement requires completed runtime retirement")]
    RuntimeStillActive,
    #[error("canonical state changed after replacement preflight")]
    ReplacementChanged,
}
#[derive(Debug, thiserror::Error)]
#[error("save request failed: {cause}")]
pub struct SaveFailure<E: std::error::Error + 'static> {
    pub request: Option<SaveRequestId>,
    pub cause: SaveError<E>,
}

/// Cold trusted codec/filesystem adapter. Errors from writes MUST mean the
/// previous destination is untouched; no work may continue after returning.
/// The adapter owns bounded encoding buffers, error text and durable asset leases
/// for ALL persisted recovery data, outside the host's retained-backing grant.
/// Successful recovery persistence transfers durable asset ownership to that
/// backend; a cleanly closed session need not retain an in-memory snapshot.
/// Every recovery method validates that its slot belongs to this backend cache;
/// no method may load, overwrite or delete an arbitrary project path.
pub trait SaveBackend {
    type Error: std::error::Error + 'static;
    /// Select only a validated, backend-owned prior recovery offer. Never accept
    /// a frontend-supplied arbitrary path as a recovery deletion capability.
    fn offered_recovery(&mut self) -> Result<Option<RecoverySlot>, Self::Error>;
    /// Read and decode the exact path synchronously into a fresh validated Core.
    /// The host alone invokes this behind its file authority; callers cannot
    /// supply a pre-read Application as a supposedly loaded clean document.
    fn load_project(
        &mut self,
        path: &SavePath,
    ) -> Result<crate::authoring::operations::ApplicationCore, Self::Error>;
    fn load_recovery(
        &mut self,
        slot: &RecoverySlot,
    ) -> Result<
        (
            crate::authoring::operations::ApplicationCore,
            Option<SavePath>,
        ),
        Self::Error,
    >;
    fn normalize_destination(
        &mut self,
        capture: &CanonicalCapture,
        requested: &SavePath,
    ) -> Result<SavePath, Self::Error>;
    /// Fresh alias comparison, including hard links and prospective resolved parents.
    fn same_destination(&mut self, left: &SavePath, right: &SavePath) -> Result<bool, Self::Error>;
    fn write_project(
        &mut self,
        destination: &SavePath,
        capture: &CanonicalCapture,
    ) -> Result<(), Self::Error>;
    fn recovery_slot(&mut self, original: Option<&SavePath>) -> Result<RecoverySlot, Self::Error>;
    fn recovery_exists(&mut self, slot: &RecoverySlot) -> Result<bool, Self::Error>;
    fn write_recovery(
        &mut self,
        slot: &RecoverySlot,
        original: Option<&SavePath>,
        capture: &CanonicalCapture,
    ) -> Result<(), Self::Error>;
    /// Removal is idempotent; an already absent slot is success.
    fn retire_recovery(&mut self, slot: &RecoverySlot) -> Result<(), Self::Error>;
}
