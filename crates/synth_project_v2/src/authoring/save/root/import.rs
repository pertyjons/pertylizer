//! Private root/request provenance survives cold conversion and staging.
use super::*;
mod runtime;
use crate::conversion::{
    catalogue::Catalogue,
    project::{
        ProjectConversionError, ProjectConversionLimits, ValidatedProjectConversion,
        prepare_project_conversion,
    },
    report::ConversionReport,
    source::SourceCapture,
};
pub use runtime::*;

/// Opaque, non-cloneable request. Dropping it does not pretend to cancel the
/// root reservation: explicit cancellation is required to free pending capacity.
#[must_use]
pub struct ImportOpenJob {
    root: Arc<()>,
    identity: Arc<()>,
    session: SaveSessionId,
    intent: ManagedReplacementIntent,
    namespace: ProjectNamespace,
    source: Arc<SourceCapture>,
}
impl ImportOpenJob {
    pub const fn namespace(&self) -> ProjectNamespace {
        self.namespace
    }
    pub fn source(&self) -> &Arc<SourceCapture> {
        &self.source
    }
    /// The converter sees exactly this job's captured source and reserved namespace.
    pub fn convert(
        self,
        catalogue: Arc<Catalogue>,
        limits: ProjectConversionLimits,
    ) -> Result<ConvertedImportOpen, Box<ImportConversionRefusal>> {
        let converted =
            prepare_project_conversion(Arc::clone(&self.source), self.namespace, catalogue, limits)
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
    job: ImportOpenJob,
    report: ConversionReport,
    application: ApplicationService<P>,
}
impl<P> StagedImportApplication<P> {
    pub fn job(&self) -> &ImportOpenJob {
        &self.job
    }
    pub fn report(&self) -> &ConversionReport {
        &self.report
    }
    pub fn application(&self) -> &ApplicationService<P> {
        &self.application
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

impl<B: SaveBackend> ProjectFileRoot<B> {
    pub fn begin_import<P>(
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
    /// Trusted entropy injection for collision controls. Production callers must
    /// supply OS randomness; ordinary callers use begin_import.
    pub fn begin_import_with<P>(
        &mut self,
        session: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        intent: ManagedReplacementIntent,
        source: Arc<SourceCapture>,
        source_namespaces: &[ProjectNamespace],
        fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> OpenResult<ImportOpenJob, B> {
        let index = self.host.session_index(session)?;
        self.host.check_close(index, incumbent, intent.close)?;
        Self::check_intent(incumbent, intent)?;
        if !self.pending.iter().any(Option::is_none) {
            return Err(FileOpenError::Capacity);
        }
        let namespace = self.namespace_with(source_namespaces, fill)?;
        let identity = Arc::new(());
        let row = self
            .pending
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or(FileOpenError::Capacity)?;
        *row = Some(PendingNamespace {
            session: session.clone(),
            identity: Arc::clone(&identity),
            namespace,
        });
        Ok(ImportOpenJob {
            root: Arc::clone(&self.identity),
            identity,
            session: session.clone(),
            intent,
            namespace,
            source,
        })
    }
    fn check_intent<P>(
        application: &ApplicationService<P>,
        intent: ManagedReplacementIntent,
    ) -> OpenResult<(), B> {
        if application.read().snapshot().revision().expected() != intent.expected
            || application.history_state().map_err(SaveError::from)? != intent.history
        {
            return Err(FileOpenError::ChangedIncumbent);
        }
        Ok(())
    }
    fn pending_job(&self, job: &ImportOpenJob) -> OpenResult<usize, B> {
        if !Arc::ptr_eq(&self.identity, &job.root) {
            return Err(FileOpenError::ExpiredRequest);
        }
        self.pending
            .iter()
            .position(|row| {
                row.as_ref().is_some_and(|row| {
                    Arc::ptr_eq(&row.identity, &job.identity) && row.namespace == job.namespace
                })
            })
            .ok_or(FileOpenError::ExpiredRequest)
    }
    pub fn check_import<P>(
        &self,
        job: &ImportOpenJob,
        incumbent: &ApplicationService<P>,
    ) -> OpenResult<(), B> {
        self.pending_job(job)?;
        let index = self.host.session_index(&job.session)?;
        self.host.check_close(index, incumbent, job.intent.close)?;
        Self::check_intent(incumbent, job.intent)
    }
    pub fn cancel_import(&mut self, job: &ImportOpenJob) -> OpenResult<(), B> {
        let index = self.pending_job(job)?;
        let row = self
            .pending
            .get_mut(index)
            .ok_or(FileOpenError::ExpiredRequest)?;
        let _cancelled = row.take();
        Ok(())
    }
    /// Cancel all pending requests for a live session, including requests whose
    /// external worker/job handle was dropped. Captured owners remain with their
    /// holders; cancellation grants no runtime disposal acknowledgement.
    pub fn cancel_imports(
        &mut self,
        session: &SaveSessionId,
    ) -> OpenResult<PendingProjectOpenCount, B> {
        self.host.session_index(session)?;
        let mut cancelled = 0;
        for pending in &mut self.pending {
            if pending.as_ref().is_some_and(|row| &row.session == session) {
                let _cancelled = pending.take();
                cancelled += 1;
            }
        }
        Ok(PendingProjectOpenCount::new(cancelled))
    }
    /// Prepare an unpublished application with this root's shared instance mint.
    /// The reservation remains pending: no file registration, runtime retirement,
    /// saved marker or document replacement occurs here.
    pub fn stage_import<P, Q>(
        &mut self,
        converted: ConvertedImportOpen,
        incumbent: &ApplicationService<P>,
        limits: ApplicationLimits,
    ) -> Result<StagedImportApplication<Q>, Box<ImportStagingRefusal<B::Error>>> {
        let prepared = (|| {
            self.check_import(&converted.job, incumbent)?;
            let loaded = LoadedProject::new(
                converted.conversion.document().data().clone(),
                converted.conversion.assets().clone(),
            )
            .map_err(SaveError::from)?;
            Ok::<_, FileOpenError<B::Error>>(SaveHost::<B>::open_loaded(
                loaded,
                &mut self.instances,
                limits,
            )?)
        })();
        match prepared {
            Ok(application) => {
                let (_, _, report) = converted.conversion.into_parts();
                Ok(StagedImportApplication {
                    job: converted.job,
                    report,
                    application,
                })
            }
            Err(reason) => Err(Box::new(ImportStagingRefusal { converted, reason })),
        }
    }
}
