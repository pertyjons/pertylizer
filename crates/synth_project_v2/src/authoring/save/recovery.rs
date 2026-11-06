use super::*;

impl<B: SaveBackend> SaveHost<B> {
    pub(super) fn recovery_id(&self, incarnation: RecoveryIncarnation) -> RecoveryId {
        RecoveryId {
            root: Arc::clone(&self.root),
            incarnation,
        }
    }
    fn recovery_index(&self, id: &RecoveryId) -> HostResult<usize, B> {
        if !Arc::ptr_eq(&self.root, &id.root) {
            return Err(SaveError::ForeignHost);
        }
        self.recovery
            .iter()
            .position(|r| r.as_ref().is_some_and(|r| r.incarnation == id.incarnation))
            .ok_or(SaveError::ExpiredRecovery)
    }
    pub(super) fn next_recovery(&self) -> HostResult<RecoveryIncarnation, B> {
        self.last_recovery
            .0
            .checked_add(1)
            .map(RecoveryIncarnation)
            .ok_or(SaveError::CounterExhausted)
    }
    fn slot_index(&mut self, slot: &RecoverySlot) -> HostResult<Option<usize>, B> {
        for (index, row) in self.recovery.iter().enumerate() {
            if let Some(row) = row {
                if row.slot == *slot {
                    return Ok(Some(index));
                }
                if self
                    .backend
                    .same_destination(row.slot.project_path(), slot.project_path())
                    .map_err(SaveError::Backend)?
                {
                    // Refuse rather than retargeting atomic rename through an
                    // alias or creating a second incarnation for the same file.
                    return Err(SaveError::RecoveryAlias);
                }
            }
        }
        Ok(None)
    }
    /// Discover a previous-process head, or reserve metadata for a prospective
    /// write. Historical metadata with no in-memory pin or retirement can be
    /// forgotten/reprobed without deleting its file or durable backend leases.
    pub(super) fn ensure_recovery(&mut self, slot: RecoverySlot) -> HostResult<usize, B> {
        for active in self
            .sessions
            .iter()
            .filter_map(|s| s.state.as_ref().and_then(|s| s.active.as_ref()))
        {
            if self
                .backend
                .same_destination(active, slot.project_path())
                .map_err(SaveError::Backend)?
            {
                return Err(SaveError::RecoveryDestination);
            }
        }
        if let Some(index) = self.slot_index(&slot)? {
            return Ok(index);
        }
        let index = self
            .recovery
            .iter()
            .position(Option::is_none)
            .ok_or(SaveError::Capacity)?;
        self.check_extra(slot.storage()?)?;
        let incarnation = self.next_recovery()?;
        // Presence is checked even for old unoffered heads; their cleanup has the
        // same idempotent slot semantics as a missing prospective file.
        let present = self
            .backend
            .recovery_exists(&slot)
            .map_err(SaveError::Backend)?;
        self.last_recovery = incarnation;
        let target = self
            .recovery
            .get_mut(index)
            .ok_or(SaveError::ExpiredRecovery)?;
        *target = Some(RecoveryRow {
            slot,
            incarnation,
            owner: None,
            capture: None,
            retiring: false,
            present,
            producer: None,
            sequence: None,
            frontier: None,
        });
        Ok(index)
    }
    pub(super) fn discover_recovery(&mut self, slot: RecoverySlot) -> HostResult<Option<usize>, B> {
        if let Some(index) = self.slot_index(&slot)? {
            return Ok(if self.row(index)?.present {
                Some(index)
            } else {
                None
            });
        }
        if !self
            .backend
            .recovery_exists(&slot)
            .map_err(SaveError::Backend)?
        {
            return Ok(None);
        }
        self.ensure_recovery(slot).map(Some)
    }
    /// Drop only reconstructible cache metadata, never a file, capture pin,
    /// unanswered offer or pending retirement. IDs are not reused.
    pub fn prune_recovery_metadata(&mut self) -> RecoverySlotCount {
        let mut count = 0;
        for entry in &mut self.recovery {
            if entry.as_ref().is_some_and(|r| {
                r.owner.is_none()
                    && r.capture.is_none()
                    && !r.retiring
                    && self.offer != Some(r.incarnation)
            }) {
                let _metadata = entry.take();
                count += 1;
            }
        }
        RecoverySlotCount::new(count)
    }
    pub(super) fn row(&self, index: usize) -> HostResult<&RecoveryRow, B> {
        self.recovery
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(SaveError::ExpiredRecovery)
    }
    pub(super) fn row_mut(&mut self, index: usize) -> HostResult<&mut RecoveryRow, B> {
        self.recovery
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(SaveError::ExpiredRecovery)
    }
    /// Protect the actual offered previous-session slot before presenting it.
    pub fn offer_recovery(&mut self) -> HostResult<Option<RecoveryId>, B> {
        if self.offer.is_some() {
            return Err(SaveError::RecoveryOfferPending);
        }
        let Some(slot) = self
            .backend
            .offered_recovery()
            .map_err(SaveError::Backend)?
        else {
            return Ok(None);
        };
        let index = self.ensure_recovery(slot)?;
        let row = self.row(index)?;
        if !row.present {
            return Err(SaveError::ExpiredRecovery);
        }
        if row.owner.is_some() || row.capture.is_some() {
            return Err(SaveError::RecoverySlotOwned);
        }
        let incarnation = row.incarnation;
        self.offer = Some(incarnation);
        Ok(Some(self.recovery_id(incarnation)))
    }
    /// Explicit user discard of the exact offered head; failure keeps the offer.
    pub fn discard_offer(&mut self, id: &RecoveryId) -> HostResult<RecoveryCleanup<B::Error>, B> {
        let index = self.recovery_index(id)?;
        if self.offer != Some(id.incarnation) {
            return Err(SaveError::ExpiredRecovery);
        }
        let row = self
            .recovery
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(SaveError::ExpiredRecovery)?;
        self.backend
            .retire_recovery(&row.slot)
            .map_err(SaveError::Backend)?;
        let _retired = self
            .recovery
            .get_mut(index)
            .ok_or(SaveError::ExpiredRecovery)?
            .take();
        self.offer = None;
        Ok(RecoveryCleanup::Removed(id.clone()))
    }
    /// The trusted callback decodes this exact offered slot under root authority,
    /// validates assets and returns a fresh, idle Application plus original path.
    pub fn open_recovered<P>(
        &mut self,
        offer: &RecoveryId,
    ) -> HostResult<SaveRecoveryOpen<P, B::Error>, B> {
        if bytes::<SaveRecoveryOpen<P, B::Error>>(1)? > self.limits.receipt_storage {
            return Err(SaveError::Capacity);
        }
        let recovery_index = self.recovery_index(offer)?;
        if self.offer != Some(offer.incarnation) {
            return Err(SaveError::ExpiredRecovery);
        }
        if !self.sessions.iter().any(|s| s.state.is_none()) {
            return Err(SaveError::Capacity);
        }
        let row = self
            .recovery
            .get(recovery_index)
            .and_then(Option::as_ref)
            .ok_or(SaveError::ExpiredRecovery)?;
        let (core, path) = self
            .backend
            .load_recovery(&row.slot)
            .map_err(SaveError::Backend)?;
        let application = Self::loaded_application(core)?;
        let capture = application.capture(
            application.read().snapshot().revision().expected(),
            self.limits.capture_storage,
        )?;
        let (index, state) = self.prepare_registration(&application, path, false, None)?;
        let mut extra = capture
            .storage_bytes()
            .add(arc_body::<()>()?)?
            .add(arc_body::<()>()?)?;
        if let Some(path) = &state.active {
            extra = extra.add(path.storage()?)?;
        }
        self.check_extra(extra)?;
        // No fallible work remains after registration and offer resolution.
        let cleanup = self
            .row(recovery_index)?
            .retiring
            .then(|| RecoveryCleanup::Superseded(offer.clone()));
        let incarnation = self.next_recovery()?;
        let ordinal = state.id.ordinal;
        let id = self.install_registration(index, state)?;
        self.last_recovery = incarnation;
        let row = self.row_mut(recovery_index)?;
        row.incarnation = incarnation;
        row.producer = None;
        row.sequence = None;
        row.owner = Some(ordinal);
        row.capture = Some(capture);
        row.cancel_retirement();
        self.offer = None;
        Ok(SaveRecoveryOpen {
            session: id,
            application,
            cleanup,
        })
    }
    /// Exact incarnation token: a superseded cleanup refuses without I/O.
    pub fn retry_cleanup(&mut self, id: &RecoveryId) -> HostResult<RecoveryCleanup<B::Error>, B> {
        let index = self.recovery_index(id)?;
        if !self.row(index)?.retiring {
            return Err(SaveError::ExpiredRecovery);
        }
        if !self.row(index)?.retirement_current() {
            let row = self.row_mut(index)?;
            row.cancel_retirement();
            return Ok(RecoveryCleanup::Superseded(id.clone()));
        }
        if self.offer.is_some() {
            return Ok(RecoveryCleanup::Deferred(id.clone()));
        }
        let row = self
            .recovery
            .get(index)
            .and_then(Option::as_ref)
            .ok_or(SaveError::ExpiredRecovery)?;
        match self.backend.retire_recovery(&row.slot) {
            Ok(()) => {
                self.recovery
                    .get_mut(index)
                    .ok_or(SaveError::ExpiredRecovery)?
                    .take();
                Ok(RecoveryCleanup::Removed(id.clone()))
            }
            Err(error) => Ok(RecoveryCleanup::Failed {
                id: id.clone(),
                error,
            }),
        }
    }
    pub fn pending_cleanup(&self) -> impl Iterator<Item = RecoveryId> + '_ {
        self.recovery
            .iter()
            .flatten()
            .filter(|row| row.retiring)
            .map(|row| self.recovery_id(row.incarnation))
    }
}
