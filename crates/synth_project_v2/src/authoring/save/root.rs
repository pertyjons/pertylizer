//! Serial ownership of file authority, retained instance mint and open requests.
//! Runtime replacement still uses the managed guard; cold staging never retires it.
mod native;
pub use native::*;
mod import;
pub use import::*;

use super::*;
use crate::{
    authoring::{NamespaceGenerationError, NamespaceGenerator, revision::OpenInstanceCount},
    conversion::project::{FreshProjectRootError, prepare_fresh_project_root},
    identity::ProjectNamespace,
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
count!(PendingProjectOpenCount);
count!(CapturedNamespaceCount);

/// Separate bounded metadata ownership above SaveHost's path/capture grant.
/// Source captures and conversion backing retain their own admitted limits.
#[derive(Debug, Clone, Copy)]
pub struct FileOpenLimits {
    pub instances: OpenInstanceCount,
    pub pending: PendingProjectOpenCount,
    pub captured_namespaces: CapturedNamespaceCount,
}

#[derive(Debug, thiserror::Error)]
pub enum FileOpenError<E: std::error::Error + 'static> {
    #[error(transparent)]
    File(#[from] SaveError<E>),
    #[error(transparent)]
    Namespace(#[from] NamespaceGenerationError),
    #[error(transparent)]
    Initial(#[from] FreshProjectRootError),
    #[error("open request belongs to another root or is no longer pending")]
    ExpiredRequest,
    #[error("the incumbent changed after this open request was captured")]
    ChangedIncumbent,
    #[error("open request metadata capacity is exhausted")]
    Capacity,
}
type OpenResult<T, B> = Result<T, FileOpenError<<B as SaveBackend>::Error>>;

struct AdmittedNamespace {
    session: SaveSessionId,
    namespace: ProjectNamespace,
    inspection: Option<Arc<ImportInspection>>,
}
struct PendingNamespace {
    session: SaveSessionId,
    identity: Arc<()>,
    namespace: ProjectNamespace,
}

/// Keep one root for the application lifetime. Its mint is private and never
/// releases issued tokens. No mutable SaveHost or registry escape is provided.
/// Cold opens create separate lifetimes; replacing a live recorder additionally
/// needs the protected managed transition and its actual retirement witness.
#[must_use]
pub struct ProjectFileRoot<B: SaveBackend> {
    host: SaveHost<B>,
    instances: OpenInstanceRegistry,
    identity: Arc<()>,
    limits: FileOpenLimits,
    admitted: Vec<Option<AdmittedNamespace>>,
    pending: Vec<Option<PendingNamespace>>,
}
impl<B: SaveBackend> ProjectFileRoot<B> {
    pub fn new(
        backend: B,
        saves: SaveLimits,
        limits: FileOpenLimits,
    ) -> Result<Self, SaveBuildError<B>> {
        let metadata = (|| {
            let mut admitted = Vec::new();
            admitted.try_reserve_exact(saves.sessions.get())?;
            admitted.resize_with(saves.sessions.get(), || None);
            let mut pending = Vec::new();
            pending.try_reserve_exact(limits.pending.get())?;
            pending.resize_with(limits.pending.get(), || None);
            Ok::<_, std::collections::TryReserveError>((admitted, pending))
        })();
        let (admitted, pending) = match metadata {
            Ok(value) => value,
            Err(error) => {
                return Err(SaveBuildError {
                    backend,
                    cause: SaveError::Allocation(error),
                });
            }
        };
        Ok(Self {
            host: SaveHost::new(backend, saves)?,
            instances: OpenInstanceRegistry::new(limits.instances),
            identity: Arc::new(()),
            limits,
            admitted,
            pending,
        })
    }

    pub fn registered_instance_count(&self) -> OpenInstanceCount {
        self.instances.registered_count()
    }
    /// Read-only file state. All mutation stays serialized through this root.
    pub fn files(&self) -> &SaveHost<B> {
        &self.host
    }

    /// Session-bound import evidence, retained outside native project persistence.
    pub fn import_inspection(
        &self,
        session: &SaveSessionId,
    ) -> OpenResult<Option<&ImportInspection>, B> {
        self.host.session_index(session)?;
        let row = self
            .admitted
            .iter()
            .flatten()
            .find(|row| &row.session == session)
            .ok_or(SaveError::ExpiredSession)?;
        Ok(row.inspection.as_deref())
    }
    fn vacant_admission(&mut self) -> OpenResult<&mut Option<AdmittedNamespace>, B> {
        self.admitted
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or_else(|| SaveError::Capacity.into())
    }
    fn namespace_with(
        &self,
        source: &[ProjectNamespace],
        fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> OpenResult<ProjectNamespace, B> {
        if source.len() > self.limits.captured_namespaces.get() {
            return Err(FileOpenError::Capacity);
        }
        let capacity = self
            .admitted
            .len()
            .checked_add(self.pending.len())
            .and_then(|count| count.checked_add(source.len()))
            .ok_or(FileOpenError::Capacity)?;
        let mut excluded = Vec::new();
        excluded
            .try_reserve_exact(capacity)
            .map_err(SaveError::from)?;
        excluded.extend(self.admitted.iter().flatten().map(|row| row.namespace));
        excluded.extend(self.pending.iter().flatten().map(|row| row.namespace));
        excluded.extend_from_slice(source);
        Ok(NamespaceGenerator::generate_with(&excluded, fill)?)
    }

    /// New untitled document with a root-selected namespace and no saved marker.
    pub fn create_initial<P>(
        &mut self,
        application_limits: ApplicationLimits,
    ) -> OpenResult<(SaveSessionId, ApplicationService<P>), B> {
        let _registration = self.host.preflight_registration(None, None)?;
        self.vacant_admission()?;
        let namespace = self.namespace_with(&[], getrandom::fill)?;
        let root = prepare_fresh_project_root(namespace)?;
        let loaded = LoadedProject::new(root.candidate, crate::assets::CanonicalAssets::default())
            .map_err(SaveError::from)?;
        let row = self
            .admitted
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or(SaveError::Capacity)?;
        let application =
            SaveHost::<B>::open_loaded(loaded, &mut self.instances, application_limits)?;
        let session = self.host.register_new(&application)?;
        *row = Some(AdmittedNamespace {
            session: session.clone(),
            namespace,
            inspection: None,
        });
        Ok((session, application))
    }

    /// Trusted synchronous read under file authority into a distinct lifetime.
    /// Equal persisted namespaces across native files are deliberately allowed.
    pub fn open_native<P>(
        &mut self,
        path: SavePath,
        application_limits: ApplicationLimits,
    ) -> OpenResult<(SaveSessionId, ApplicationService<P>), B> {
        let _registration = self.host.preflight_registration(Some(&path), None)?;
        let row = self
            .admitted
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or(SaveError::Capacity)?;
        let (session, application) =
            self.host
                .open_saved(path, &mut self.instances, application_limits)?;
        let namespace = application
            .read()
            .snapshot()
            .document()
            .data()
            .allocation
            .namespace();
        *row = Some(AdmittedNamespace {
            session: session.clone(),
            namespace,
            inspection: None,
        });
        Ok((session, application))
    }

    pub fn offer_recovery(&mut self) -> OpenResult<RecoveryDiscovery, B> {
        Ok(self.host.offer_recovery()?)
    }
    pub fn open_recovered<P>(
        &mut self,
        offer: &RecoveryId,
        application_limits: ApplicationLimits,
    ) -> OpenResult<SaveRecoveryOpen<P, B::Error>, B> {
        self.open_recovery_as(offer, application_limits, RecoveryOpenMode::Reconnect)
    }
    pub fn open_recovery_unsaved<P>(
        &mut self,
        offer: &RecoveryId,
        application_limits: ApplicationLimits,
    ) -> OpenResult<SaveRecoveryOpen<P, B::Error>, B> {
        self.open_recovery_as(offer, application_limits, RecoveryOpenMode::Unsaved)
    }
    fn open_recovery_as<P>(
        &mut self,
        offer: &RecoveryId,
        application_limits: ApplicationLimits,
        mode: RecoveryOpenMode,
    ) -> OpenResult<SaveRecoveryOpen<P, B::Error>, B> {
        let _recovery = self.host.preflight_recovery_open::<P>(offer)?;
        let row = self
            .admitted
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or(SaveError::Capacity)?;
        let opened = match mode {
            RecoveryOpenMode::Reconnect => {
                self.host
                    .open_recovered(offer, &mut self.instances, application_limits)?
            }
            RecoveryOpenMode::Unsaved => {
                self.host
                    .open_recovery_unsaved(offer, &mut self.instances, application_limits)?
            }
        };
        let namespace = opened
            .application
            .read()
            .snapshot()
            .document()
            .data()
            .allocation
            .namespace();
        *row = Some(AdmittedNamespace {
            session: opened.session.clone(),
            namespace,
            inspection: None,
        });
        Ok(opened)
    }
    pub fn request<P>(
        &mut self,
        session: &SaveSessionId,
        application: &ApplicationService<P>,
        expected: ExpectedRevision,
        intent: SaveIntent,
    ) -> OpenResult<SaveRequestId, B> {
        Ok(self.host.request(session, application, expected, intent)?)
    }
    pub fn cancel(&mut self, request: &SaveRequestId) -> OpenResult<SaveRequestId, B> {
        Ok(self.host.cancel(request)?)
    }
    pub fn publish_next(
        &mut self,
        session: &SaveSessionId,
    ) -> Result<Option<SavePublication<B::Error>>, SaveFailure<B::Error>> {
        self.host.publish_next(session)
    }
    pub fn retry_cleanup(
        &mut self,
        recovery: &RecoveryId,
    ) -> OpenResult<RecoveryCleanup<B::Error>, B> {
        Ok(self.host.retry_cleanup(recovery)?)
    }
    pub fn discard_offer(
        &mut self,
        recovery: &RecoveryId,
    ) -> OpenResult<RecoveryCleanup<B::Error>, B> {
        Ok(self.host.discard_offer(recovery)?)
    }
    pub fn abandon_recovery(
        &mut self,
        recovery: &RecoveryId,
    ) -> OpenResult<RecoveryAbandonment, B> {
        Ok(self.host.abandon_recovery(recovery)?)
    }
    pub fn retry_recovery_allocation(&mut self, session: &SaveSessionId) -> OpenResult<(), B> {
        Ok(self.host.retry_recovery_allocation(session)?)
    }
    pub fn abandon_recovery_allocation(
        &mut self,
        session: &SaveSessionId,
    ) -> OpenResult<RecoveryAllocationAbandonment, B> {
        Ok(self.host.abandon_recovery_allocation(session)?)
    }
    /// Trusted cold close; a live recorder must first obtain its real Closed witness.
    pub fn close<P>(
        &mut self,
        session: &SaveSessionId,
        application: &ApplicationService<P>,
        disposition: CloseDisposition,
    ) -> OpenResult<SaveSessionClosure<B::Error>, B> {
        self.host.session_index(session)?;
        let row = self
            .admitted
            .iter_mut()
            .find(|row| row.as_ref().is_some_and(|row| &row.session == session))
            .ok_or(SaveError::ExpiredSession)?;
        let receipt = self.host.close(session, application, disposition)?;
        let _closed = row.take();
        for pending in &mut self.pending {
            if pending.as_ref().is_some_and(|row| &row.session == session) {
                let _cancelled = pending.take();
            }
        }
        Ok(receipt)
    }
}
