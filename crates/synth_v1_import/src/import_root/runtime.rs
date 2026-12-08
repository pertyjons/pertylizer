//! Private import provenance meets actual managed custody and file registration,
//! backed by `ProjectFileRoot`'s native pending-replacement API plus session-keyed
//! `ImportInspectionRegistry`.
use super::*;
use synth_project_v2::authoring::{
    application::ApplicationRead,
    recording::{
        CaptureBackend, CaptureRuntimeBackend, ProjectOverlapBytes, ProjectRecordingRefusal,
        RecordingError, RecordingLimits, RecordingOwner, RuntimeCollectionReply,
    },
    revision::OpenInstanceId,
    save::{
        CommittedPendingReplacement, ManagedReplacement, ManagedReplacementError,
        ManagedReplacementOwners, PendingRecordingAbort, PendingRecordingRefusal,
        PendingReplacementAbort, PendingReplacementError, PendingReplacementProgress,
        PendingReplacementRefusal, PreparedPendingRecording, PreparedPendingReplacement,
        ReadyPendingReplacement,
    },
};

/// Immutable session evidence. It never becomes part of native persisted data.
#[must_use]
pub struct ImportInspection {
    source: Arc<SourceCapture>,
    report: ConversionReport,
}
impl ImportInspection {
    pub fn source(&self) -> &Arc<SourceCapture> {
        &self.source
    }
    pub fn report(&self) -> &ConversionReport {
        &self.report
    }
}

/// Returned when `ImportInspectionRegistry` has no free or replaceable slot
/// even after pruning retired sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("import inspection registry has no available slot")]
pub struct InspectionRegistryFull;

struct ReservedInspectionSlot<'a> {
    entry: &'a mut Option<(SaveSessionId, Arc<ImportInspection>)>,
}

/// Session-keyed store of `ImportInspection` evidence retained outside
/// `ProjectFileRoot` and outside native project persistence (ADR-0104 clause 5).
/// Pre-allocated by session capacity and reserved before retirement so
/// `ReadyImportReplacement::commit` performs zero heap allocations on the
/// infallible commit cut and cannot overwrite another live session.
#[must_use]
pub struct ImportInspectionRegistry {
    slots: Vec<Option<(SaveSessionId, Arc<ImportInspection>)>>,
}
impl ImportInspectionRegistry {
    pub fn with_capacity(
        sessions: synth_project_v2::authoring::save::SaveSessionCount,
    ) -> Result<Self, std::collections::TryReserveError> {
        let mut slots = Vec::new();
        slots.try_reserve_exact(sessions.get())?;
        slots.resize_with(sessions.get(), || None);
        Ok(Self { slots })
    }

    fn reserve_slot_for(
        &mut self,
        replacing: &SaveSessionId,
    ) -> Result<ReservedInspectionSlot<'_>, InspectionRegistryFull> {
        let index = self
            .slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|(id, _)| id == replacing))
            .or_else(|| self.slots.iter().position(Option::is_none))
            .ok_or(InspectionRegistryFull)?;
        let entry = self.slots.get_mut(index).ok_or(InspectionRegistryFull)?;
        Ok(ReservedInspectionSlot { entry })
    }

    /// Observe session-bound import evidence validated against `root`.
    /// Returns `Err(SaveError::ExpiredSession)` once `session` is retired or closed,
    /// and `Ok(None)` for active sessions opened from native/initial documents.
    pub fn get<B: SaveBackend>(
        &self,
        root: &ProjectFileRoot<B>,
        session: &SaveSessionId,
    ) -> OpenResult<Option<&ImportInspection>, B> {
        root.check_session(session)?;
        Ok(self
            .slots
            .iter()
            .flatten()
            .find(|(id, _)| id == session)
            .map(|(_, inspection)| inspection.as_ref()))
    }

    /// Explicitly remove stored inspection evidence for `session` (for example,
    /// after closing or replacing a session via native open).
    pub fn remove(&mut self, session: &SaveSessionId) -> Option<Arc<ImportInspection>> {
        self.slots
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|(id, _)| id == session))
            .and_then(Option::take)
            .map(|(_, inspection)| inspection)
    }

    /// Drop entries whose sessions are no longer admitted on `root`.
    pub fn prune<B: SaveBackend>(&mut self, root: &ProjectFileRoot<B>) {
        for slot in &mut self.slots {
            if slot
                .as_ref()
                .is_some_and(|(session, _)| root.check_session(session).is_err())
            {
                let _ = slot.take();
            }
        }
    }
}

#[must_use]
pub struct PreparedImportRecording<P, D: CaptureBackend> {
    inspection: Arc<ImportInspection>,
    prepared: PreparedPendingRecording<P, D>,
}
impl<P, D: CaptureBackend> PreparedImportRecording<P, D> {
    pub const fn reservation(&self) -> &PendingOpenReservation {
        self.prepared.reservation()
    }
    pub const fn namespace(&self) -> ProjectNamespace {
        self.prepared.reservation().namespace()
    }
    pub fn inspection(&self) -> &ImportInspection {
        &self.inspection
    }
    pub fn read(&self) -> ApplicationRead {
        self.prepared.read()
    }
    /// Abort is explicit custody recovery. Cancel the root's request and close
    /// the returned recorder through its actual lifecycle; no forced disposal.
    pub fn abort(self) -> ImportRecordingAbort<P, D> {
        let PendingRecordingAbort { reservation, owner } = self.prepared.abort();
        let source = Arc::clone(self.inspection.source());
        ImportRecordingAbort {
            job: ImportOpenJob {
                reservation,
                source,
            },
            inspection: self.inspection,
            owner,
        }
    }
}
impl<P, D: CaptureRuntimeBackend<P>> PreparedImportRecording<P, D> {
    pub fn compile_runtime(
        &mut self,
    ) -> Result<
        Option<synth_project_v2::authoring::compilation::CompilationCompletion<P>>,
        RecordingError,
    > {
        self.prepared.compile_runtime()
    }
    pub fn prepare_runtime_activation(&mut self) -> Result<bool, RecordingError> {
        self.prepared.prepare_runtime_activation()
    }
    pub fn runtime_backend_status(&self) -> &D::RuntimeStatus {
        self.prepared.runtime_backend_status()
    }
}

#[must_use]
pub struct ImportRecordingAbort<P, D: CaptureBackend> {
    pub job: ImportOpenJob,
    pub inspection: Arc<ImportInspection>,
    pub owner: RecordingOwner<P, D>,
}

#[must_use]
pub enum ImportRecordingRefusal<E: std::error::Error + 'static, P, D: CaptureBackend> {
    Request {
        staged: Box<StagedImportApplication<P>>,
        backend: D,
        reason: FileOpenError<E>,
    },
    Recorder {
        job: ImportOpenJob,
        report: ConversionReport,
        refusal: Box<ProjectRecordingRefusal<P, D>>,
    },
}
pub type ImportRecordingPreparation<E, P, D> =
    Result<PreparedImportRecording<P, D>, Box<ImportRecordingRefusal<E, P, D>>>;
impl<E: std::error::Error + 'static, P, D: CaptureBackend> std::fmt::Debug
    for ImportRecordingRefusal<E, P, D>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Request { reason, .. } => f
                .debug_struct("Request")
                .field("reason", reason)
                .finish_non_exhaustive(),
            Self::Recorder { refusal, .. } => f
                .debug_struct("Recorder")
                .field("refusal", refusal)
                .finish_non_exhaustive(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImportReplacementError<E: std::error::Error + 'static> {
    #[error(transparent)]
    Request(#[from] FileOpenError<E>),
    #[error(transparent)]
    Recording(#[from] RecordingError),
    #[error(transparent)]
    InspectionCapacity(#[from] InspectionRegistryFull),
}
impl<E: std::error::Error + 'static> From<PendingReplacementError<E>>
    for ImportReplacementError<E>
{
    fn from(error: PendingReplacementError<E>) -> Self {
        match error {
            PendingReplacementError::Request(error) => Self::Request(error),
            PendingReplacementError::Recording(error) => Self::Recording(error),
        }
    }
}

#[must_use]
pub enum ImportReplacementRefusal<
    E: std::error::Error + 'static,
    P,
    C: CaptureBackend,
    Q,
    D: CaptureBackend,
> {
    Request {
        incumbent: RecordingOwner<P, C>,
        successor: PreparedImportRecording<Q, D>,
        reason: ImportReplacementError<E>,
    },
    Managed {
        owners: ManagedReplacementOwners<P, C, Q, D>,
        job: ImportOpenJob,
        inspection: Arc<ImportInspection>,
        reason: ManagedReplacementError<E>,
    },
}
impl<E: std::error::Error + 'static, P, C: CaptureBackend, Q, D: CaptureBackend> std::fmt::Debug
    for ImportReplacementRefusal<E, P, C, Q, D>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Request { reason, .. } => f
                .debug_struct("Request")
                .field("reason", reason)
                .finish_non_exhaustive(),
            Self::Managed { reason, .. } => f
                .debug_struct("Managed")
                .field("reason", reason)
                .finish_non_exhaustive(),
        }
    }
}

#[must_use]
pub struct PreparedImportReplacement<
    'a,
    'b,
    B: SaveBackend,
    P,
    C: CaptureRuntimeBackend<P>,
    Q,
    D: CaptureRuntimeBackend<Q>,
> {
    transition: PreparedPendingReplacement<'a, B, P, C, Q, D>,
    slot: ReservedInspectionSlot<'b>,
    inspection: Arc<ImportInspection>,
}

#[must_use]
pub struct ReadyImportReplacement<
    'a,
    'b,
    B: SaveBackend,
    P,
    C: CaptureRuntimeBackend<P>,
    Q,
    D: CaptureRuntimeBackend<Q>,
> {
    transition: ReadyPendingReplacement<'a, B, P, C, Q, D>,
    slot: ReservedInspectionSlot<'b>,
    inspection: Arc<ImportInspection>,
}

#[must_use]
pub enum ImportReplacementProgress<
    'a,
    'b,
    B: SaveBackend,
    P,
    C: CaptureRuntimeBackend<P>,
    Q,
    D: CaptureRuntimeBackend<Q>,
> {
    Pending {
        prepared: PreparedImportReplacement<'a, 'b, B, P, C, Q, D>,
        reason: RecordingError,
    },
    Ready(ReadyImportReplacement<'a, 'b, B, P, C, Q, D>),
}

#[must_use]
pub struct ImportReplacementAbort<P, C: CaptureBackend, Q, D: CaptureBackend> {
    pub owners: ManagedReplacementOwners<P, C, Q, D>,
    pub job: ImportOpenJob,
    pub inspection: Arc<ImportInspection>,
}

#[must_use]
pub struct ImportedProjectReplacement<
    P,
    C: CaptureBackend,
    Q,
    D: CaptureBackend,
    E: std::error::Error + 'static,
> {
    pub previous: OpenInstanceId,
    pub opened: OpenInstanceId,
    pub replacement: ManagedReplacement<P, C, Q, D, E>,
    pub inspection: Arc<ImportInspection>,
}

pub type ImportReplacementPreparation<'a, 'b, B, P, C, Q, D> = Result<
    PreparedImportReplacement<'a, 'b, B, P, C, Q, D>,
    Box<ImportReplacementRefusal<<B as SaveBackend>::Error, P, C, Q, D>>,
>;

pub trait ImportRuntimeRootExt<B: SaveBackend> {
    fn prepare_import_recording<P, C: CaptureBackend, Q, D: CaptureBackend>(
        &mut self,
        staged: StagedImportApplication<Q>,
        incumbent: &RecordingOwner<P, C>,
        backend: D,
        limits: RecordingLimits,
        budget: ProjectOverlapBytes,
    ) -> ImportRecordingPreparation<B::Error, Q, D>;

    fn prepare_import_replacement<
        'a,
        'b,
        P,
        C: CaptureRuntimeBackend<P>,
        Q,
        D: CaptureRuntimeBackend<Q>,
    >(
        &'a mut self,
        inspections: &'b mut ImportInspectionRegistry,
        incumbent: RecordingOwner<P, C>,
        successor: PreparedImportRecording<Q, D>,
    ) -> ImportReplacementPreparation<'a, 'b, B, P, C, Q, D>;
}

impl<B: SaveBackend> ImportRuntimeRootExt<B> for ProjectFileRoot<B> {
    fn prepare_import_recording<P, C: CaptureBackend, Q, D: CaptureBackend>(
        &mut self,
        staged: StagedImportApplication<Q>,
        incumbent: &RecordingOwner<P, C>,
        backend: D,
        limits: RecordingLimits,
        budget: ProjectOverlapBytes,
    ) -> ImportRecordingPreparation<B::Error, Q, D> {
        let StagedImportApplication {
            source,
            report,
            staged,
        } = staged;
        match self.prepare_pending_recording(staged, incumbent, backend, limits, budget) {
            Ok(prepared) => {
                let inspection = Arc::new(ImportInspection { source, report });
                Ok(PreparedImportRecording {
                    inspection,
                    prepared,
                })
            }
            Err(refusal) => match *refusal {
                PendingRecordingRefusal::Request {
                    staged,
                    backend,
                    reason,
                } => Err(Box::new(ImportRecordingRefusal::Request {
                    staged: Box::new(StagedImportApplication {
                        source,
                        report,
                        staged: *staged,
                    }),
                    backend,
                    reason,
                })),
                PendingRecordingRefusal::Recorder {
                    reservation,
                    refusal,
                } => Err(Box::new(ImportRecordingRefusal::Recorder {
                    job: ImportOpenJob {
                        reservation,
                        source,
                    },
                    report,
                    refusal,
                })),
            },
        }
    }

    fn prepare_import_replacement<
        'a,
        'b,
        P,
        C: CaptureRuntimeBackend<P>,
        Q,
        D: CaptureRuntimeBackend<Q>,
    >(
        &'a mut self,
        inspections: &'b mut ImportInspectionRegistry,
        incumbent: RecordingOwner<P, C>,
        successor: PreparedImportRecording<Q, D>,
    ) -> ImportReplacementPreparation<'a, 'b, B, P, C, Q, D> {
        if let Err(reason) =
            self.check_pending_open(successor.reservation(), incumbent.application())
        {
            return Err(Box::new(ImportReplacementRefusal::Request {
                incumbent,
                successor,
                reason: ImportReplacementError::Request(reason),
            }));
        }
        inspections.prune(self);
        let slot = match inspections.reserve_slot_for(successor.reservation().session()) {
            Ok(slot) => slot,
            Err(full) => {
                return Err(Box::new(ImportReplacementRefusal::Request {
                    incumbent,
                    successor,
                    reason: ImportReplacementError::InspectionCapacity(full),
                }));
            }
        };
        let PreparedImportRecording {
            inspection,
            prepared,
        } = successor;
        match self.prepare_pending_replacement(incumbent, prepared) {
            Ok(transition) => Ok(PreparedImportReplacement {
                transition,
                slot,
                inspection,
            }),
            Err(refusal) => match *refusal {
                PendingReplacementRefusal::Request {
                    incumbent,
                    successor,
                    reason,
                } => Err(Box::new(ImportReplacementRefusal::Request {
                    incumbent,
                    successor: PreparedImportRecording {
                        inspection,
                        prepared: successor,
                    },
                    reason: reason.into(),
                })),
                PendingReplacementRefusal::Managed {
                    owners,
                    reservation,
                    reason,
                } => {
                    let source = Arc::clone(inspection.source());
                    Err(Box::new(ImportReplacementRefusal::Managed {
                        owners,
                        job: ImportOpenJob {
                            reservation,
                            source,
                        },
                        inspection,
                        reason,
                    }))
                }
            },
        }
    }
}

impl<'a, 'b, B: SaveBackend, P, C: CaptureRuntimeBackend<P>, Q, D: CaptureRuntimeBackend<Q>>
    PreparedImportReplacement<'a, 'b, B, P, C, Q, D>
{
    pub fn read(&self) -> ApplicationRead {
        self.transition.read()
    }
    pub fn successor_read(&self) -> ApplicationRead {
        self.transition.successor_read()
    }
    pub fn runtime_backend_status(&self) -> &C::RuntimeStatus {
        self.transition.runtime_backend_status()
    }
    pub fn request_runtime_end(&mut self) -> Result<(), RecordingError> {
        self.transition.request_runtime_end()
    }
    pub fn collect_runtime(&mut self) -> Result<RuntimeCollectionReply, RecordingError> {
        self.transition.collect_runtime()
    }
    pub fn render_incumbent(&mut self, input: C::RenderInput<'_>) -> C::RenderReceipt {
        self.transition.render_incumbent(input)
    }
    pub fn abort(self) -> ImportReplacementAbort<P, C, Q, D> {
        let PendingReplacementAbort {
            owners,
            reservation,
        } = self.transition.abort();
        let source = Arc::clone(self.inspection.source());
        ImportReplacementAbort {
            owners,
            job: ImportOpenJob {
                reservation,
                source,
            },
            inspection: self.inspection,
        }
    }
    pub fn try_finish(self) -> ImportReplacementProgress<'a, 'b, B, P, C, Q, D> {
        let Self {
            transition,
            slot,
            inspection,
        } = self;
        match transition.try_finish() {
            PendingReplacementProgress::Pending { prepared, reason } => {
                ImportReplacementProgress::Pending {
                    prepared: Self {
                        transition: prepared,
                        slot,
                        inspection,
                    },
                    reason,
                }
            }
            PendingReplacementProgress::Ready(transition) => {
                ImportReplacementProgress::Ready(ReadyImportReplacement {
                    transition,
                    slot,
                    inspection,
                })
            }
        }
    }
}

impl<B: SaveBackend, P, C: CaptureRuntimeBackend<P>, Q, D: CaptureRuntimeBackend<Q>>
    ReadyImportReplacement<'_, '_, B, P, C, Q, D>
{
    /// Metadata-only infallible cut, recording session-keyed inspection into the
    /// pre-bound slot reserved before retirement without heap allocation.
    pub fn commit(self) -> ImportedProjectReplacement<P, C, Q, D, B::Error> {
        let CommittedPendingReplacement {
            previous,
            opened,
            replacement,
        } = self.transition.commit();
        *self.slot.entry = Some((replacement.session.clone(), Arc::clone(&self.inspection)));
        ImportedProjectReplacement {
            previous,
            opened,
            replacement,
            inspection: self.inspection,
        }
    }
}
