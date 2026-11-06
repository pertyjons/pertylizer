use super::*;

struct ClosePreparation<E: std::error::Error + 'static> {
    cleanup: Vec<RecoveryCleanup<E>>,
    inherited: Option<RecoveryIncarnation>,
    warning: Option<SaveError<E>>,
}

/// Preflighted file-session close. Hold exclusive root authority while the host
/// retires actual audio; then confirm retirement on the incumbent coordinator.
#[must_use]
pub struct PreparedSaveClose<'a, B: SaveBackend> {
    host: &'a mut SaveHost<B>,
    index: usize,
    disposition: CloseDisposition,
    preparation: ClosePreparation<B::Error>,
    source_revision: ProjectRevision,
    source_state: HistoryStateId,
}
impl<B: SaveBackend> PreparedSaveClose<'_, B> {
    pub fn commit<P>(
        self,
        incumbent: &ApplicationService<P>,
    ) -> HostResult<SaveSessionClosure<B::Error>, B> {
        self.host.check_preflight_source(
            self.index,
            incumbent,
            self.source_revision,
            self.source_state,
        )?;
        let closed = self
            .host
            .sessions
            .get_mut(self.index)
            .and_then(|s| s.state.take())
            .ok_or(SaveError::ExpiredSession)?;
        Ok(SaveHost::<B>::finish_close(
            &mut self.host.backend,
            &self.host.root,
            self.host.offer.is_some(),
            &mut self.host.recovery,
            closed,
            self.disposition,
            self.preparation,
        ))
    }
}

/// Holds exclusive file authority after every fallible replacement preflight.
/// The product host retires actual audio while holding this guard, then confirms
/// that retirement on its ApplicationService before committing. It must perform
/// no canonical edit or runtime restart between preparation and commit.
#[must_use]
pub struct PreparedSaveReplacement<'a, B: SaveBackend, Q> {
    host: &'a mut SaveHost<B>,
    index: usize,
    disposition: CloseDisposition,
    preparation: ClosePreparation<B::Error>,
    state: SessionState,
    application: ApplicationService<Q>,
    source_revision: ProjectRevision,
    source_state: HistoryStateId,
}
impl<B: SaveBackend, Q> PreparedSaveReplacement<'_, B, Q> {
    /// No session/recovery changes occur on drop. Runtime retirement itself is
    /// the host's responsibility and is never implied by dropping this guard.
    pub fn commit<P>(
        self,
        incumbent: &ApplicationService<P>,
    ) -> HostResult<SaveReplacement<Q, B::Error>, B> {
        self.host.check_preflight_source(
            self.index,
            incumbent,
            self.source_revision,
            self.source_state,
        )?;
        let slot = self
            .host
            .sessions
            .get_mut(self.index)
            .ok_or(SaveError::ExpiredSession)?;
        let closed = slot.state.take().ok_or(SaveError::ExpiredSession)?;
        let closed = SaveHost::<B>::finish_close(
            &mut self.host.backend,
            &self.host.root,
            self.host.offer.is_some(),
            &mut self.host.recovery,
            closed,
            self.disposition,
            self.preparation,
        );
        let id = self.state.id.clone();
        self.host.last_session = self.state.id.ordinal;
        slot.state = Some(self.state);
        Ok(SaveReplacement {
            session: id,
            application: self.application,
            closed,
        })
    }
}

impl<B: SaveBackend> SaveHost<B> {
    fn check_preflight_source<P>(
        &self,
        index: usize,
        incumbent: &ApplicationService<P>,
        revision: ProjectRevision,
        state: HistoryStateId,
    ) -> HostResult<(), B> {
        self.check_application(index, incumbent)?;
        if incumbent.read().snapshot().revision() != revision || incumbent.history_state()? != state
        {
            return Err(SaveError::ReplacementChanged);
        }
        if incumbent.read().runtime().has_runtime_claims() {
            return Err(SaveError::RuntimeStillActive);
        }
        Ok(())
    }
    pub(super) fn check_destination(
        &mut self,
        path: &SavePath,
        own: Option<usize>,
        export: bool,
    ) -> HostResult<(), B> {
        for (index, slot) in self.sessions.iter().enumerate() {
            if let Some(active) = slot.state.as_ref().and_then(|state| state.active.as_ref())
                && self
                    .backend
                    .same_destination(active, path)
                    .map_err(SaveError::Backend)?
            {
                if export {
                    return Err(SaveError::ActiveExportDestination);
                }
                if own != Some(index) {
                    return Err(SaveError::DestinationOwned);
                }
            }
        }
        for row in self.recovery.iter().flatten() {
            if self
                .backend
                .same_destination(path, row.slot.project_path())
                .map_err(SaveError::Backend)?
            {
                return Err(SaveError::RecoveryDestination);
            }
        }
        Ok(())
    }
    pub(super) fn prepare_registration<P>(
        &mut self,
        application: &ApplicationService<P>,
        active: Option<SavePath>,
        saved: bool,
        replace: Option<usize>,
    ) -> HostResult<(usize, SessionState), B> {
        let read = application.read();
        for (index, slot) in self.sessions.iter().enumerate() {
            if let Some(state) = &slot.state {
                if state.lifetime.matches(read.snapshot()) {
                    return Err(SaveError::AlreadyRegistered);
                }
                if active.is_none() && state.active.is_none() && Some(index) != replace {
                    return Err(SaveError::UntitledSessionOwned);
                }
            }
        }
        if let Some(path) = &active {
            self.check_destination(path, replace, false)?;
        }
        let index = replace
            .or_else(|| self.sessions.iter().position(|s| s.state.is_none()))
            .ok_or(SaveError::Capacity)?;
        let ordinal = SessionOrdinal(
            self.last_session
                .0
                .checked_add(1)
                .ok_or(SaveError::CounterExhausted)?,
        );
        let mut extra = arc_body::<()>()?.add(arc_body::<()>()?)?;
        if let Some(path) = &active {
            extra = extra.add(path.storage()?)?;
        }
        self.check_extra(extra)?;
        let state = SessionState {
            id: SaveSessionId {
                root: Arc::clone(&self.root),
                ordinal,
            },
            lifetime: read.snapshot().lifetime(),
            active,
            saved: if saved {
                Some((application.history_state()?, read.snapshot().revision()))
            } else {
                None
            },
            last_sequence: SaveSequence::ZERO,
        };
        Ok((index, state))
    }
    pub(super) fn install_registration(
        &mut self,
        index: usize,
        state: SessionState,
    ) -> HostResult<SaveSessionId, B> {
        let slot = self
            .sessions
            .get_mut(index)
            .ok_or(SaveError::ExpiredSession)?;
        let id = state.id.clone();
        self.last_session = state.id.ordinal;
        slot.state = Some(state);
        Ok(id)
    }
    /// Attach an existing Application as unsaved; this does not perform a load.
    pub fn register_new<P>(
        &mut self,
        application: &ApplicationService<P>,
    ) -> HostResult<SaveSessionId, B> {
        let (index, state) = self.prepare_registration(application, None, false, None)?;
        self.install_registration(index, state)
    }
    /// The trusted loader MUST read/validate this path synchronously. Holding the
    /// root borrow fences all other host reads, writes and binds through completion.
    pub fn open_saved<P>(
        &mut self,
        path: SavePath,
    ) -> HostResult<(SaveSessionId, ApplicationService<P>), B> {
        self.check_destination(&path, None, false)?;
        if !self.sessions.iter().any(|s| s.state.is_none()) {
            return Err(SaveError::Capacity);
        }
        self.check_extra(
            path.storage()?
                .add(arc_body::<()>()?)?
                .add(arc_body::<()>()?)?,
        )?;
        let core = self
            .backend
            .load_project(&path)
            .map_err(SaveError::Backend)?;
        let application = Self::loaded_application(core)?;
        let (index, state) = self.prepare_registration(&application, Some(path), true, None)?;
        let id = self.install_registration(index, state)?;
        Ok((id, application))
    }
    pub(super) fn loaded_application<P>(
        core: super::super::operations::ApplicationCore,
    ) -> HostResult<ApplicationService<P>, B> {
        if core.snapshot().revision().ordinal().as_u64() != 0 || !core.history().is_empty() {
            return Err(SaveError::NotFreshLoad);
        }
        Ok(ApplicationService::new(core))
    }
    fn check_close<P>(
        &self,
        index: usize,
        application: &ApplicationService<P>,
        disposition: CloseDisposition,
    ) -> HostResult<(), B> {
        self.check_application(index, application)?;
        if self.sessions.get(index).is_none_or(|s| !s.queue.is_empty()) {
            return Err(SaveError::PendingWrites);
        }
        if disposition == CloseDisposition::Clean
            && self.observe(&self.state(index)?.id, application)?.dirty != DirtyState::Clean
        {
            return Err(SaveError::UnsavedChanges);
        }
        Ok(())
    }
    fn prepare_close_cleanup(
        &mut self,
        index: usize,
        disposition: CloseDisposition,
    ) -> HostResult<ClosePreparation<B::Error>, B> {
        let cleanup = self.receipt::<SaveSessionClosure<B::Error>>()?;
        let mut warning = None;
        let inherited = if disposition == CloseDisposition::Discard {
            let discovered = (|| {
                let original = self
                    .sessions
                    .get(index)
                    .and_then(|s| s.state.as_ref())
                    .and_then(|s| s.active.as_ref());
                let key = self
                    .backend
                    .recovery_slot(original)
                    .map_err(SaveError::Backend)?;
                if let Some(row_index) = self.discover_recovery(key)? {
                    let row = self.row(row_index)?;
                    let owner = self.state(index)?.id.ordinal;
                    if row.owner.is_some_and(|current| current != owner) && !row.retiring {
                        return Err(SaveError::RecoverySlotOwned);
                    }
                    Ok(Some(row.incarnation))
                } else {
                    Ok(None)
                }
            })();
            match discovered {
                Ok(id) => id,
                Err(error) => {
                    warning = Some(error);
                    None
                }
            }
        } else {
            None
        };
        Ok(ClosePreparation {
            cleanup,
            inherited,
            warning,
        })
    }

    fn finish_close(
        backend: &mut B,
        root: &Arc<()>,
        offer_pending: bool,
        recovery: &mut [Option<RecoveryRow>],
        closed: SessionState,
        disposition: CloseDisposition,
        preparation: ClosePreparation<B::Error>,
    ) -> SaveSessionClosure<B::Error> {
        let mut cleanup = preparation.cleanup;
        for entry in recovery {
            if let Some(row) = entry {
                if row.owner != Some(closed.id.ordinal)
                    && Some(row.incarnation) != preparation.inherited
                {
                    continue;
                }
                row.owner = None;
                if disposition == CloseDisposition::Discard {
                    row.retiring = true;
                    row.frontier = None;
                }
                if !row.retiring {
                    // Persistence already transferred durable asset ownership
                    // to the backend; the inactive cache must not pin RAM.
                    let _durable = row.capture.take();
                    row.producer = None;
                    row.sequence = None;
                    continue;
                }
                let id = RecoveryId {
                    root: Arc::clone(root),
                    incarnation: row.incarnation,
                };
                if !row.retirement_current() {
                    row.cancel_retirement();
                    cleanup.push(RecoveryCleanup::Superseded(id));
                } else if offer_pending {
                    cleanup.push(RecoveryCleanup::Deferred(id));
                } else {
                    match backend.retire_recovery(&row.slot) {
                        Ok(()) => {
                            let _retired = entry.take();
                            cleanup.push(RecoveryCleanup::Removed(id));
                        }
                        Err(error) => cleanup.push(RecoveryCleanup::Failed { id, error }),
                    }
                }
            }
        }
        SaveSessionClosure {
            session: closed.id,
            cleanup,
            warning: preparation.warning,
        }
    }
    /// One-call close for an idle incumbent. Live runtimes first use
    /// prepare_close, then retire audio and commit the held reservation.
    pub fn close<P>(
        &mut self,
        id: &SaveSessionId,
        application: &ApplicationService<P>,
        disposition: CloseDisposition,
    ) -> HostResult<SaveSessionClosure<B::Error>, B> {
        if application.read().runtime().has_runtime_claims() {
            return Err(SaveError::RuntimeStillActive);
        }
        self.prepare_close(id, application, disposition)?
            .commit(application)
    }
    /// Every ordinary refusal precedes audio retirement. Dropping this guard
    /// preserves the session and recovery head; it does not restart retired audio.
    pub fn prepare_close<P>(
        &mut self,
        id: &SaveSessionId,
        application: &ApplicationService<P>,
        disposition: CloseDisposition,
    ) -> HostResult<PreparedSaveClose<'_, B>, B> {
        let index = self.session_index(id)?;
        self.check_close(index, application, disposition)?;
        let preparation = self.prepare_close_cleanup(index, disposition)?;
        let source_revision = application.read().snapshot().revision();
        let source_state = application.history_state()?;
        Ok(PreparedSaveClose {
            host: self,
            index,
            disposition,
            preparation,
            source_revision,
            source_state,
        })
    }
    /// One-call convenience for an incumbent with no runtime claims. A product
    /// with live audio uses prepare_replace_new before starting retirement.
    pub fn replace_new<P, Q>(
        &mut self,
        id: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        disposition: CloseDisposition,
        create: impl FnOnce() -> Result<super::super::operations::ApplicationCore, B::Error>,
    ) -> HostResult<SaveReplacement<Q, B::Error>, B> {
        if incumbent.read().runtime().has_runtime_claims() {
            return Err(SaveError::RuntimeStillActive);
        }
        self.prepare_replace_new(id, incumbent, disposition, create)?
            .commit(incumbent)
    }
    /// Complete queue/dirty/untitled, factory, storage and cleanup preflight
    /// before the caller retires audio. The guard holds exclusive root authority
    /// throughout retirement; its commit checks unchanged canonical provenance
    /// and the actual coordinator's completed-retirement observation.
    pub fn prepare_replace_new<P, Q>(
        &mut self,
        id: &SaveSessionId,
        incumbent: &ApplicationService<P>,
        disposition: CloseDisposition,
        create: impl FnOnce() -> Result<super::super::operations::ApplicationCore, B::Error>,
    ) -> HostResult<PreparedSaveReplacement<'_, B, Q>, B> {
        let index = self.session_index(id)?;
        self.check_close(index, incumbent, disposition)?;
        if self.sessions.iter().enumerate().any(|(other, slot)| {
            other != index && slot.state.as_ref().is_some_and(|s| s.active.is_none())
        }) {
            return Err(SaveError::UntitledSessionOwned);
        }
        let preparation = self.prepare_close_cleanup(index, disposition)?;
        let core = create().map_err(SaveError::Backend)?;
        let application = Self::loaded_application(core)?;
        let (new_index, state) =
            self.prepare_registration(&application, None, false, Some(index))?;
        let source_revision = incumbent.read().snapshot().revision();
        let source_state = incumbent.history_state()?;
        Ok(PreparedSaveReplacement {
            host: self,
            index: new_index,
            disposition,
            preparation,
            state,
            application,
            source_revision,
            source_state,
        })
    }
}
