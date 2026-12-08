//! V1 import coordination and session-keyed `ImportInspection` built on top of
//! `synth_project_v2::authoring::save::ProjectFileRoot`'s native pending-open API.
mod runtime;
pub use runtime::*;

use std::sync::Arc;
use synth_project_v2::{
    authoring::{
        application::ApplicationService,
        operations::ApplicationLimits,
        save::{
            FileOpenError, LoadedProject, ManagedReplacementIntent, PendingOpenReservation,
            PendingProjectOpenCount, ProjectFileRoot, SaveBackend, SaveError, SaveSessionId,
        },
    },
    identity::ProjectNamespace,
};

use crate::conversion::{
    catalogue::Catalogue,
    project::{
        ProjectConversionError, ProjectConversionLimits, ValidatedProjectConversion,
        prepare_project_conversion,
    },
    report::ConversionReport,
    source::SourceCapture,
};

type OpenResult<T, B> = Result<T, FileOpenError<<B as SaveBackend>::Error>>;

/// Opaque, non-cloneable request. Dropping it does not pretend to cancel the
/// root reservation: explicit cancellation is required to free pending capacity.
#[must_use]
pub struct ImportOpenJob {
    reservation: PendingOpenReservation,
    source: Arc<SourceCapture>,
}
impl ImportOpenJob {
    pub const fn namespace(&self) -> ProjectNamespace {
        self.reservation.namespace()
    }
    pub fn source(&self) -> &Arc<SourceCapture> {
        &self.source
    }
    pub const fn reservation(&self) -> &PendingOpenReservation {
        &self.reservation
    }
    /// The converter sees exactly this job's captured source and reserved namespace.
    pub fn convert(
        self,
        catalogue: Arc<Catalogue>,
        limits: ProjectConversionLimits,
    ) -> Result<ConvertedImportOpen, Box<ImportConversionRefusal>> {
        let converted = prepare_project_conversion(
            Arc::clone(&self.source),
            self.reservation.namespace(),
            catalogue,
            limits,
        )
        .and_then(|prepared| prepared.validate());
        match converted {
            Ok(conversion) => Ok(ConvertedImportOpen {
                job: self,
                conversion,
            }),
            Err(reason) => Err(Box::new(ImportConversionRefusal { job: self, reason })),
        }
    }
}

#[must_use]
pub struct ImportConversionRefusal {
    pub job: ImportOpenJob,
    pub reason: ProjectConversionError,
}
impl std::fmt::Debug for ImportConversionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportConversionRefusal")
            .field("reason", &self.reason)
            .finish_non_exhaustive()
    }
}

#[must_use]
pub struct ConvertedImportOpen {
    job: ImportOpenJob,
    conversion: ValidatedProjectConversion,
}
impl ConvertedImportOpen {
    pub fn job(&self) -> &ImportOpenJob {
        &self.job
    }
    pub fn report(&self) -> &ConversionReport {
        self.conversion.report()
    }
}

#[must_use]
pub struct StagedImportApplication<P> {
    source: Arc<SourceCapture>,
    report: ConversionReport,
    staged: synth_project_v2::authoring::save::StagedPendingApplication<P>,
}
impl<P> StagedImportApplication<P> {
    pub const fn reservation(&self) -> &PendingOpenReservation {
        self.staged.reservation()
    }
    pub const fn namespace(&self) -> ProjectNamespace {
        self.staged.reservation().namespace()
    }
    pub fn source(&self) -> &Arc<SourceCapture> {
        &self.source
    }
    pub fn report(&self) -> &ConversionReport {
        &self.report
    }
    pub fn application(&self) -> &ApplicationService<P> {
        self.staged.application()
    }
}

#[must_use]
pub struct ImportStagingRefusal<E: std::error::Error + 'static> {
    pub converted: ConvertedImportOpen,
    pub reason: FileOpenError<E>,
}
impl<E: std::error::Error + 'static> std::fmt::Debug for ImportStagingRefusal<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportStagingRefusal")
            .field("reason", &self.reason)
            .finish_non_exhaustive()
    }
}

/// Extension trait driving V1 import reservations and staging through
/// `ProjectFileRoot`'s native pending-open API.
pub trait ImportRootExt<B: SaveBackend> {
    fn begin_import<P>(
        &mut self,
        session: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        intent: ManagedReplacementIntent,
        source: Arc<SourceCapture>,
        source_namespaces: &[ProjectNamespace],
    ) -> OpenResult<ImportOpenJob, B>;

    /// Trusted entropy injection for collision controls. Production callers must
    /// supply OS randomness; ordinary callers use `begin_import`.
    fn begin_import_with<P>(
        &mut self,
        session: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        intent: ManagedReplacementIntent,
        source: Arc<SourceCapture>,
        source_namespaces: &[ProjectNamespace],
        fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> OpenResult<ImportOpenJob, B>;

    fn check_import<P>(
        &self,
        job: &ImportOpenJob,
        incumbent: &ApplicationService<P>,
    ) -> OpenResult<(), B>;

    fn cancel_import(&mut self, job: &ImportOpenJob) -> OpenResult<(), B>;

    fn cancel_imports(&mut self, session: &SaveSessionId)
    -> OpenResult<PendingProjectOpenCount, B>;

    fn stage_import<P, Q>(
        &mut self,
        converted: ConvertedImportOpen,
        incumbent: &ApplicationService<P>,
        limits: ApplicationLimits,
    ) -> Result<StagedImportApplication<Q>, Box<ImportStagingRefusal<B::Error>>>;
}

impl<B: SaveBackend> ImportRootExt<B> for ProjectFileRoot<B> {
    fn begin_import<P>(
        &mut self,
        session: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        intent: ManagedReplacementIntent,
        source: Arc<SourceCapture>,
        source_namespaces: &[ProjectNamespace],
    ) -> OpenResult<ImportOpenJob, B> {
        self.begin_import_with(
            session,
            incumbent,
            intent,
            source,
            source_namespaces,
            getrandom::fill,
        )
    }

    fn begin_import_with<P>(
        &mut self,
        session: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        intent: ManagedReplacementIntent,
        source: Arc<SourceCapture>,
        source_namespaces: &[ProjectNamespace],
        fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> OpenResult<ImportOpenJob, B> {
        let reservation =
            self.reserve_pending_open_with(session, incumbent, intent, source_namespaces, fill)?;
        Ok(ImportOpenJob {
            reservation,
            source,
        })
    }

    fn check_import<P>(
        &self,
        job: &ImportOpenJob,
        incumbent: &ApplicationService<P>,
    ) -> OpenResult<(), B> {
        self.check_pending_open(&job.reservation, incumbent)
    }

    fn cancel_import(&mut self, job: &ImportOpenJob) -> OpenResult<(), B> {
        self.cancel_pending_open(&job.reservation)
    }

    fn cancel_imports(
        &mut self,
        session: &SaveSessionId,
    ) -> OpenResult<PendingProjectOpenCount, B> {
        self.cancel_pending_opens(session)
    }

    fn stage_import<P, Q>(
        &mut self,
        converted: ConvertedImportOpen,
        incumbent: &ApplicationService<P>,
        limits: ApplicationLimits,
    ) -> Result<StagedImportApplication<Q>, Box<ImportStagingRefusal<B::Error>>> {
        if let Err(reason) = self.check_pending_open(&converted.job.reservation, incumbent) {
            return Err(Box::new(ImportStagingRefusal { converted, reason }));
        }
        let loaded = match LoadedProject::new(
            converted.conversion.document().data().clone(),
            converted.conversion.assets().clone(),
        )
        .map_err(SaveError::from)
        {
            Ok(loaded) => loaded,
            Err(error) => {
                return Err(Box::new(ImportStagingRefusal {
                    converted,
                    reason: error.into(),
                }));
            }
        };
        let ConvertedImportOpen { job, conversion } = converted;
        let ImportOpenJob {
            reservation,
            source,
        } = job;
        match self.stage_pending_open(reservation, loaded, incumbent, limits) {
            Ok(staged) => {
                let (_, _, report) = conversion.into_parts();
                Ok(StagedImportApplication {
                    source,
                    report,
                    staged,
                })
            }
            Err(refusal) => {
                let reason = refusal.reason;
                let reservation = refusal.reservation;
                Err(Box::new(ImportStagingRefusal {
                    converted: ConvertedImportOpen {
                        job: ImportOpenJob {
                            reservation,
                            source,
                        },
                        conversion,
                    },
                    reason,
                }))
            }
        }
    }
}
