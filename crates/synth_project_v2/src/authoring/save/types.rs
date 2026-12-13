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

/// Identity reserved at session admission, before any recovery filesystem work.
/// It grants neither a line lock nor authority over an existing persistent head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RecoveryLineSeed(crate::format::PublicationId);
impl RecoveryLineSeed {
    pub fn generate() -> Result<Self, crate::format::PublicationError> {
        crate::format::PublicationId::generate().map(Self)
    }
}
impl std::fmt::Display for RecoveryLineSeed {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(output)
    }
}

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
#[derive(Debug)]
#[must_use]
pub enum RecoveryDiscovery {
    Exhausted,
    Offer(RecoveryId),
    Inspection(RecoveryId),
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
    ExportPortable(SavePath, crate::sampling::SourceProvenancePolicy),
    Autosave,
}
impl SaveIntent {
    pub(super) fn storage(&self) -> Result<SnapshotStorageBytes, SnapshotStorageError> {
        match self {
            Self::SaveAs(p) | Self::ExportCopy(p) | Self::ExportPortable(p, _) => p.storage(),
            Self::Save | Self::Autosave => Ok(SnapshotStorageBytes::NONE),
        }
    }
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct SaveLimits {
    pub sessions: SaveSessionCount,
    pub queued_per_session: SaveQueueCount,
    /// Session-owned lines and pending cleanup; inspection cannot consume these slots.
    pub recovery_slots: RecoverySlotCount,
    pub recovery_inspections: RecoverySlotCount,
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
/// Whether the historical marker still describes the active file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMarkerValidity {
    NoMarker,
    Current,
    /// The active destination was replaced without confirmed durability.
    /// Undo cannot make this historical marker authoritative again.
    Invalidated,
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct SaveObservation {
    pub observed_revision: ProjectRevision,
    pub observed_state: HistoryStateId,
    pub saved_revision: Option<ProjectRevision>,
    pub saved_state: Option<HistoryStateId>,
    pub saved_marker_validity: SavedMarkerValidity,
    /// Current manual-file witness, absent for unversioned development backends.
    pub saved_publication: Option<crate::format::PublicationId>,
    /// Last confirmed manual publication observed by this session. Retained after
    /// uncertain replacement solely to classify recovery; it grants no clean marker.
    pub recovery_base_publication: Option<crate::format::PublicationId>,
    pub dirty: DirtyState,
    pub recovery_blocked_by_offer: bool,
    /// Automatic line allocation stopped after a reported failure; explicit retry is required.
    pub recovery_allocation_failed: bool,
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
    Portable(crate::sampling::SourceProvenancePolicy),
    Autosave,
}
/// The manual publication known at the exact requested name. A distinct name
/// carries no authority to replace another writer's publication.
#[derive(Clone, Copy, Debug)]
pub enum DestinationWitness {
    Other,
    Active(Option<crate::format::PublicationId>),
}

/// The filesystem cut and its durability are separate observable facts.
#[derive(Debug)]
#[must_use]
pub enum ProjectWriteOutcome<E> {
    /// The backend's required replacement and durability steps completed.
    /// Concrete codec/platform qualification remains the backend's obligation.
    Durable {
        publication: Option<crate::format::PublicationId>,
    },
    /// Replacement completed. The destination contains the captured bytes,
    /// but a later durability step failed; the saved marker must not advance.
    ReplacedWithoutDurability {
        publication: Option<crate::format::PublicationId>,
        source: E,
    },
}
#[derive(Debug)]
#[must_use]
pub enum RecoveryCleanup<E> {
    Removed(RecoveryId),
    Deferred(RecoveryId),
    Superseded(RecoveryId),
    Failed { id: RecoveryId, error: E },
}
/// Explicit release of in-process custody, not successful on-disk deletion.
/// The caller must surface that the retained capture may appear on a later scan.
#[derive(Debug)]
#[must_use]
pub struct RecoveryAbandonment {
    pub recovery: RecoveryId,
    /// A live session remains manually writable; autosave needs explicit retry.
    pub session: Option<SaveSessionId>,
}
/// A failed disk allocation may have left files at this reserved identity.
/// Releasing the reservation does not delete or adopt those files.
#[derive(Debug)]
#[must_use]
pub struct RecoveryAllocationAbandonment {
    pub session: SaveSessionId,
    pub seed: RecoveryLineSeed,
}
#[derive(Debug)]
#[must_use]
pub struct SavePublication<E> {
    pub request: SaveRequestId,
    pub revision: ProjectRevision,
    pub history_state: HistoryStateId,
    pub kind: SavePublicationKind,
    pub redactions: Vec<crate::sampling::ProvenanceRedaction>,
    pub destination: Option<SavePath>,
    /// Manual/export witness; autosave never grants manual-file authority.
    pub publication: Option<crate::format::PublicationId>,
    pub cleanup: Vec<RecoveryCleanup<E>>,
}
#[derive(Debug)]
#[must_use]
pub struct SaveSessionClosure<E: std::error::Error + 'static> {
    pub session: SaveSessionId,
    pub cleanup: Vec<RecoveryCleanup<E>>,
    /// Failed allocation may have left a directory without a claimed head.
    /// Close releases that reservation explicitly through this receipt.
    pub abandoned_allocation: Option<RecoveryAllocationAbandonment>,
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
pub enum ColdOpenIntent {
    Native(SavePath),
    Recovery(RecoveryId, RecoveryOpenMode),
}

#[must_use]
pub struct SaveRecoveryOpen<P, E> {
    pub session: SaveSessionId,
    pub application: crate::authoring::application::ApplicationService<P>,
    pub cleanup: Option<RecoveryCleanup<E>>,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError<E: std::error::Error + 'static> {
    #[error("cannot reserve recovery line identity: {0}")]
    RecoveryIdentity(#[from] crate::format::PublicationError),
    #[error("portable project export is unavailable for this file host")]
    PortableUnavailable,
    #[error("portable project preparation: {0}")]
    Portable(#[source] Box<crate::sampling::PortableProjectError>),
    #[error("save backend failed: {0}")]
    Backend(E),
    #[error("project replaced at {destination:?}, but durability failed: {source}")]
    ReplacedWithoutDurability {
        destination: SavePath,
        #[source]
        source: E,
    },
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    History(#[from] HistoryControlError),
    #[error(transparent)]
    Storage(#[from] SnapshotStorageError),
    #[error(transparent)]
    Allocation(#[from] TryReserveError),
    #[error(transparent)]
    Open(#[from] crate::authoring::revision::RevisionError),
    #[error(transparent)]
    Application(#[from] crate::authoring::operations::OperationAdmissionError),
    #[error("save host retained storage or registry capacity is exhausted")]
    Capacity,
    #[error("native recovery is unavailable for this file host")]
    RecoveryUnavailable,
    #[error("the session has no failed, unclaimed recovery allocation to abandon")]
    NoFailedRecoveryAllocation,
    #[error("save identity counter is exhausted")]
    CounterExhausted,
    #[error("a live session must confirm this file's replacement before it can be opened")]
    UnconfirmedDestination,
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
    #[error("recovery capture requires explicit inspection: {source}")]
    RecoveryInspection {
        id: RecoveryId,
        #[source]
        source: E,
    },
    #[error("recovery head replacement has uncertain durability: {source}")]
    RecoveryUncertain {
        #[source]
        source: E,
        superseded: Option<RecoveryId>,
    },
    #[error("recovery head is durable but cleanup remains incomplete: {source}")]
    RecoveryCleanupPending {
        #[source]
        source: E,
        superseded: Option<RecoveryId>,
    },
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

/// Validated document and retained assets decoded under file authority. This
/// contains no application, open-instance token, history or runtime ownership.
#[derive(Debug)]
#[must_use]
pub struct LoadedProject(
    pub(super) crate::authoring::revision::InitialDocument,
    Option<crate::format::PublicationId>,
);
impl LoadedProject {
    /// Metadata supplied by the trusted decoder, outside authored state.
    #[must_use = "the returned value carries the publication metadata"]
    pub fn with_publication(mut self, publication: crate::format::PublicationId) -> Self {
        self.1 = Some(publication);
        self
    }
    pub const fn publication(&self) -> Option<crate::format::PublicationId> {
        self.1
    }

    pub fn document(&self) -> &crate::document::ProjectDocument {
        self.0.document()
    }
    pub fn assets(&self) -> &crate::assets::CanonicalAssets {
        self.0.assets()
    }
    pub fn new(
        candidate: crate::document::ProjectCandidate,
        assets: crate::assets::CanonicalAssets,
    ) -> Result<Self, crate::authoring::revision::RevisionError> {
        crate::authoring::revision::InitialDocument::prepare(candidate, assets)
            .map(|document| Self(document, None))
    }
}

/// Fixed recovery capability captured when a file host is constructed.
/// Disabled hosts never access recovery storage and reject autosave admission.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPolicy {
    Disabled,
    #[default]
    Enabled,
}

/// A backend-issued line and its exact observed head. Neither may be derived
/// from a frontend's original project path. The backend owns durable assets and
/// lifetime exclusion inside these capabilities, outside the manual capture grant.
#[must_use]
pub struct BackendRecoveryOffer<L, H> {
    pub line: L,
    pub head: H,
    pub kind: RecoveryOfferKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryOfferKind {
    Ordinary,
    Inspection,
}

#[must_use]
pub enum RecoveryMutation<H, E> {
    Durable(H),
    /// The new head is durable, but obsolete-file cleanup remains incomplete.
    /// Keep this exact capability for retry; a fresh observation grants nothing.
    CleanupPending {
        head: H,
        error: E,
    },
    /// The capability binds every possible selected head of this attempted cut.
    /// A retry must validate that exact set and freshly publish before collection.
    Uncertain {
        head: H,
        error: E,
    },
}

#[must_use]
pub enum RecoveryConnection {
    Untitled,
    /// Granted only after acceptance-time original publication and destination
    /// policy checks. A recovery capture's own publication is never used here.
    Manual {
        path: SavePath,
        publication: crate::format::PublicationId,
    },
}
#[must_use]
pub enum RecoveryRead<E> {
    Ready {
        project: Box<LoadedProject>,
        connection: RecoveryConnection,
    },
    /// Move this capability out of the ordinary offer gate. Preserve the line
    /// for explicit inspection; do not infer discard or overwrite authority.
    Inspection(E),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryOpenMode {
    Reconnect,
    Unsaved,
}

pub type BackendRecoveryDiscovery<B> = Result<
    Option<
        BackendRecoveryOffer<<B as SaveBackend>::RecoveryLine, <B as SaveBackend>::RecoveryHead>,
    >,
    <B as SaveBackend>::Error,
>;

/// Cold trusted filesystem authority. Manual Err means no replacement; a
/// post-replacement failure returns ProjectWriteOutcome instead. Recovery has
/// its own explicit uncertain outcome and does not inherit that assertion.
/// Recovery capabilities own their backend storage and lifetime locks. All
/// mutations validate the exact observed head or uncertainty set under those
/// locks. The model never discovers or retires a line by original path.
pub trait SaveBackend: Sized {
    type Error: std::error::Error + 'static;
    type RecoveryLine;
    type RecoveryHead;
    fn recovery_policy(&self) -> RecoveryPolicy {
        RecoveryPolicy::Enabled
    }
    /// This policy applies even when recovery operations are disabled. It must
    /// reject reserved cache destinations without reading heads or taking locks.
    fn admit_project_path(&mut self, path: &SavePath) -> Result<(), Self::Error>;
    fn offered_recovery(&mut self) -> BackendRecoveryDiscovery<Self>;
    fn load_project(&mut self, path: &SavePath) -> Result<LoadedProject, Self::Error>;
    fn load_recovery(
        &mut self,
        line: &Self::RecoveryLine,
        head: &Self::RecoveryHead,
        mode: RecoveryOpenMode,
    ) -> Result<RecoveryRead<Self::Error>, Self::Error>;
    fn normalize_destination(
        &mut self,
        capture: &CanonicalCapture,
        requested: &SavePath,
    ) -> Result<SavePath, Self::Error>;
    fn same_destination(&mut self, left: &SavePath, right: &SavePath) -> Result<bool, Self::Error>;
    fn write_project(
        &mut self,
        destination: &SavePath,
        capture: &CanonicalCapture,
        _witness: DestinationWitness,
    ) -> Result<ProjectWriteOutcome<Self::Error>, Self::Error>;
    /// Publish only the validated projected bytes. An unsupported adapter
    /// refuses before writing; it cannot substitute the original capture.
    fn write_portable(
        &mut self,
        _destination: &SavePath,
        _image: &crate::sampling::PreparedPortableProject,
    ) -> Result<Option<ProjectWriteOutcome<Self::Error>>, Self::Error> {
        Ok(None)
    }
    /// Allocates a fresh independent line, never an inherited path-wide slot.
    /// Partial allocation failures must not create a new line on every timer tick.
    /// Only a refusal known to have created no persistent entry may retry automatically.
    fn recovery_allocation_retryable(&self, _error: &Self::Error) -> bool {
        false
    }
    /// Materialize the session's pre-minted identity. An existing directory is
    /// never adopted as a successful new allocation, including after failure.
    fn new_recovery_line(
        &mut self,
        seed: RecoveryLineSeed,
    ) -> Result<Self::RecoveryLine, Self::Error>;
    fn write_recovery(
        &mut self,
        line: &Self::RecoveryLine,
        head: Option<&Self::RecoveryHead>,
        original: Option<&SavePath>,
        base: Option<crate::format::PublicationId>,
        capture: &CanonicalCapture,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, Self::Error>, Self::Error>;
    fn retire_recovery(
        &mut self,
        line: &Self::RecoveryLine,
        head: &Self::RecoveryHead,
    ) -> Result<RecoveryMutation<Self::RecoveryHead, Self::Error>, Self::Error>;
}
