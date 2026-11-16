//! Private import provenance meets actual managed custody and file registration.
use super::*;
use crate::authoring::{
    application::ApplicationRead,
    recording::{
        CaptureBackend, CaptureRuntimeBackend, PreparedProjectRecording, ProjectOverlapBytes,
        ProjectRecordingRefusal, RecordingError, RecordingLimits, RecordingOwner,
        RuntimeCollectionReply,
    },
    revision::OpenInstanceId,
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
#[must_use]
pub struct PreparedImportRecording<P, D: CaptureBackend> {
    job: ImportOpenJob,
    inspection: Arc<ImportInspection>,
    prepared: PreparedProjectRecording<P, D>,
}
impl<P, D: CaptureBackend> PreparedImportRecording<P, D> {
    pub fn job(&self) -> &ImportOpenJob {
        &self.job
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
        ImportRecordingAbort {
            job: self.job,
            inspection: self.inspection,
            owner: self.prepared.abort(),
        }
    }
}
impl<P, D: CaptureRuntimeBackend<P>> PreparedImportRecording<P, D> {
    pub fn compile_runtime(
        &mut self,
    ) -> Result<Option<crate::authoring::compilation::CompilationCompletion<P>>, RecordingError>
    {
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

impl<B: SaveBackend> ProjectFileRoot<B> {
    /// Validate the still-pending request under root authority, then build the
    /// exact successor with combined overlap admission before native binding.
    pub fn prepare_import_recording<P, C: CaptureBackend, Q, D: CaptureBackend>(
        &mut self,
        staged: StagedImportApplication<Q>,
        incumbent: &RecordingOwner<P, C>,
        backend: D,
        limits: RecordingLimits,
        budget: ProjectOverlapBytes,
    ) -> ImportRecordingPreparation<B::Error, Q, D> {
        if let Err(reason) = self.check_import(&staged.job, incumbent.application()) {
            return Err(Box::new(ImportRecordingRefusal::Request {
                staged: Box::new(staged),
                backend,
                reason,
            }));
        }
        let StagedImportApplication {
            job,
            report,
            application,
        } = staged;
        match incumbent.build_project_successor(application, backend, limits, budget) {
            Ok(prepared) => {
                let inspection = Arc::new(ImportInspection {
                    source: Arc::clone(&job.source),
                    report,
                });
                Ok(PreparedImportRecording {
                    job,
                    inspection,
                    prepared,
                })
            }
            Err(refusal) => Err(Box::new(ImportRecordingRefusal::Recorder {
                job,
                report,
                refusal,
            })),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImportReplacementError<E: std::error::Error + 'static> {
    #[error(transparent)]
    Request(#[from] FileOpenError<E>),
    #[error(transparent)]
    Recording(#[from] RecordingError),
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
struct ImportCommitMetadata {
    job: ImportOpenJob,
    inspection: Arc<ImportInspection>,
    opened: OpenInstanceId,
}
#[must_use]
pub struct PreparedImportReplacement<
    'a,
    B: SaveBackend,
    P,
    C: CaptureRuntimeBackend<P>,
    Q,
    D: CaptureRuntimeBackend<Q>,
> {
    transition: PreparedManagedReplacement<'a, B, P, C, Q, D>,
    admission: &'a mut Option<AdmittedNamespace>,
    pending: &'a mut [Option<PendingNamespace>],
    metadata: ImportCommitMetadata,
}
#[must_use]
pub struct ReadyImportReplacement<
    'a,
    B: SaveBackend,
    P,
    C: CaptureRuntimeBackend<P>,
    Q,
    D: CaptureRuntimeBackend<Q>,
> {
    transition: ReadyManagedReplacement<'a, B, P, C, Q, D>,
    admission: &'a mut Option<AdmittedNamespace>,
    pending: &'a mut [Option<PendingNamespace>],
    metadata: ImportCommitMetadata,
}
#[must_use]
pub enum ImportReplacementProgress<
    'a,
    B: SaveBackend,
    P,
    C: CaptureRuntimeBackend<P>,
    Q,
    D: CaptureRuntimeBackend<Q>,
> {
    Pending {
        prepared: PreparedImportReplacement<'a, B, P, C, Q, D>,
        reason: RecordingError,
    },
    Ready(ReadyImportReplacement<'a, B, P, C, Q, D>),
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
pub type ImportReplacementPreparation<'a, B, P, C, Q, D> = Result<
    PreparedImportReplacement<'a, B, P, C, Q, D>,
    Box<ImportReplacementRefusal<<B as SaveBackend>::Error, P, C, Q, D>>,
>;

impl<B: SaveBackend> ProjectFileRoot<B> {
    /// Recheck request and actual overlap under whole-owner custody before the
    /// managed guard may begin retirement. Every refusal retains both owners.
    pub fn prepare_import_replacement<
        P,
        C: CaptureRuntimeBackend<P>,
        Q,
        D: CaptureRuntimeBackend<Q>,
    >(
        &mut self,
        incumbent: RecordingOwner<P, C>,
        successor: PreparedImportRecording<Q, D>,
    ) -> ImportReplacementPreparation<'_, B, P, C, Q, D> {
        let checked = (|| {
            self.check_import(&successor.job, incumbent.application())?;
            Ok::<_, ImportReplacementError<B::Error>>(
                successor.prepared.check_incumbent(&incumbent)?,
            )
        })();
        if let Err(reason) = checked {
            return Err(Box::new(ImportReplacementRefusal::Request {
                incumbent,
                successor,
                reason,
            }));
        }
        let Some(admission) = self.admitted.iter_mut().find(|row| {
            row.as_ref()
                .is_some_and(|row| row.session == successor.job.session)
        }) else {
            return Err(Box::new(ImportReplacementRefusal::Request {
                incumbent,
                successor,
                reason: FileOpenError::File(SaveError::ExpiredSession).into(),
            }));
        };
        let opened = successor.read().snapshot().revision().instance();
        let PreparedImportRecording {
            job,
            inspection,
            prepared,
        } = successor;
        match self.host.prepare_managed_replacement(
            &job.session,
            incumbent,
            prepared.into_managed_owner(),
            job.intent,
        ) {
            Ok(transition) => Ok(PreparedImportReplacement {
                transition,
                admission,
                pending: &mut self.pending,
                metadata: ImportCommitMetadata {
                    job,
                    inspection,
                    opened,
                },
            }),
            Err(refusal) => {
                let ManagedReplacementRefusal { owners, reason } = *refusal;
                Err(Box::new(ImportReplacementRefusal::Managed {
                    owners,
                    job,
                    inspection,
                    reason,
                }))
            }
        }
    }
}
impl<'a, B: SaveBackend, P, C: CaptureRuntimeBackend<P>, Q, D: CaptureRuntimeBackend<Q>>
    PreparedImportReplacement<'a, B, P, C, Q, D>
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
        ImportReplacementAbort {
            owners: self.transition.abort(),
            job: self.metadata.job,
            inspection: self.metadata.inspection,
        }
    }
    pub fn try_finish(self) -> ImportReplacementProgress<'a, B, P, C, Q, D> {
        let Self {
            transition,
            admission,
            pending,
            metadata,
        } = self;
        match transition.try_finish() {
            ManagedReplacementProgress::Pending { prepared, reason } => {
                ImportReplacementProgress::Pending {
                    prepared: Self {
                        transition: prepared,
                        admission,
                        pending,
                        metadata,
                    },
                    reason,
                }
            }
            ManagedReplacementProgress::Ready(transition) => {
                ImportReplacementProgress::Ready(ReadyImportReplacement {
                    transition,
                    admission,
                    pending,
                    metadata,
                })
            }
        }
    }
}
impl<B: SaveBackend, P, C: CaptureRuntimeBackend<P>, Q, D: CaptureRuntimeBackend<Q>>
    ReadyImportReplacement<'_, B, P, C, Q, D>
{
    /// Metadata-only infallible cut. The source/report and admission storage were
    /// prepared before retirement. Backend cleanup remains explicit afterwards.
    pub fn commit(self) -> ImportedProjectReplacement<P, C, Q, D, B::Error> {
        let replacement = self.transition.commit();
        *self.admission = Some(AdmittedNamespace {
            session: replacement.session.clone(),
            namespace: self.metadata.job.namespace,
            inspection: Some(Arc::clone(&self.metadata.inspection)),
        });
        for pending in self.pending {
            if pending
                .as_ref()
                .is_some_and(|row| row.session == self.metadata.job.session)
            {
                let _cancelled = pending.take();
            }
        }
        ImportedProjectReplacement {
            previous: self.metadata.job.intent.expected.instance(),
            opened: self.metadata.opened,
            replacement,
            inspection: self.metadata.inspection,
        }
    }
}
