use super::*;

impl<B: SaveBackend> SaveHost<B> {
    pub(super) fn receipt<T>(&self) -> HostResult<Vec<RecoveryCleanup<B::Error>>, B> {
        let mut receipts = Vec::new();
        receipts.try_reserve_exact(self.recovery.len())?;
        if bytes::<T>(1)?.add(bytes::<RecoveryCleanup<B::Error>>(receipts.capacity())?)?
            > self.limits.receipt_storage
        {
            return Err(SaveError::Capacity);
        }
        Ok(receipts)
    }
    /// Resolve exactly the front request. Every failure returns its admitted ID
    /// and removes that failed request; no silent retry or replacement capture.
    pub fn publish_next(
        &mut self,
        id: &SaveSessionId,
    ) -> Result<Option<SavePublication<B::Error>>, SaveFailure<B::Error>> {
        let index = self.session_index(id).map_err(|cause| SaveFailure {
            request: None,
            cause,
        })?;
        let pending = self
            .sessions
            .get_mut(index)
            .and_then(|s| s.queue.pop_front());
        let Some(pending) = pending else {
            return Ok(None);
        };
        let request = pending.id.clone();
        self.publish_request(index, pending)
            .map(Some)
            .map_err(|cause| SaveFailure {
                request: Some(request),
                cause,
            })
    }
    fn publish_request(
        &mut self,
        index: usize,
        pending: PendingSave,
    ) -> HostResult<SavePublication<B::Error>, B> {
        if matches!(pending.intent, SaveIntent::Autosave) {
            return self.publish_autosave(index, pending);
        }
        let _metadata = self.prune_recovery_metadata();
        let mut cleanup = self.receipt::<SavePublication<B::Error>>()?;
        let requested = match &pending.intent {
            SaveIntent::Save => self
                .sessions
                .get(index)
                .and_then(|s| s.state.as_ref())
                .and_then(|s| s.active.as_ref())
                .ok_or(SaveError::MissingDestination)?,
            SaveIntent::SaveAs(path) | SaveIntent::ExportCopy(path) => path,
            SaveIntent::Autosave => return Err(SaveError::MissingDestination),
        };
        let target = self
            .backend
            .normalize_destination(&pending.capture, requested)
            .map_err(SaveError::Backend)?;
        let export = matches!(pending.intent, SaveIntent::ExportCopy(_));
        self.check_destination(&target, Some(index), export)?;
        if bytes::<SavePublication<B::Error>>(1)?
            .add(bytes::<RecoveryCleanup<B::Error>>(cleanup.capacity())?)?
            .add(target.storage()?)?
            > self.limits.receipt_storage
        {
            return Err(SaveError::Capacity);
        }
        let replacement = if export {
            None
        } else {
            Some(target.try_clone()?)
        };
        // Reserve/discover destination cleanup before the actual file cut. This
        // also finds old unoffered heads in the new destination's legacy slot.
        let (old_slot, new_slot) = if export {
            (None, None)
        } else {
            let original = self
                .sessions
                .get(index)
                .and_then(|s| s.state.as_ref())
                .and_then(|s| s.active.as_ref());
            let old_key = self
                .backend
                .recovery_slot(original)
                .map_err(SaveError::Backend)?;
            let old_slot = self.discover_recovery(old_key)?;
            let new_key = self
                .backend
                .recovery_slot(Some(&target))
                .map_err(SaveError::Backend)?;
            let new_slot = self.discover_recovery(new_key)?;
            for row in [old_slot, new_slot].into_iter().flatten() {
                let owner = self.row(row)?.owner;
                if owner.is_some_and(|owner| owner != pending.id.session.ordinal)
                    && !self.row(row)?.retiring
                {
                    return Err(SaveError::RecoverySlotOwned);
                }
            }
            (old_slot, new_slot)
        };
        self.check_destination(&target, Some(index), export)?;
        // Include every newly discovered recovery row in the prospective total.
        if let Some(path) = &replacement {
            self.check_extra(path.storage()?)?;
        }
        let state = self
            .sessions
            .get_mut(index)
            .and_then(|s| s.state.as_mut())
            .ok_or(SaveError::ExpiredSession)?;
        self.backend
            .write_project(&target, &pending.capture)
            .map_err(SaveError::Backend)?;
        let revision = pending.capture.snapshot().revision();
        let state_id = pending.capture.history_state();
        if !export {
            state.active = replacement;
            state.saved = Some((state_id, revision));
            let owner = pending.id.session.ordinal;
            for (row_index, entry) in self.recovery.iter_mut().enumerate() {
                if let Some(row) = entry
                    && (row.owner == Some(owner)
                        || Some(row_index) == new_slot
                        || Some(row_index) == old_slot)
                {
                    row.retiring = true;
                    row.frontier = Some((owner, pending.id.sequence));
                }
            }
            for row_index in 0..self.recovery.len() {
                let selected = self
                    .recovery
                    .get(row_index)
                    .and_then(Option::as_ref)
                    .filter(|row| {
                        row.retiring
                            && (row.owner == Some(owner)
                                || (Some(row_index) == new_slot || Some(row_index) == old_slot))
                    })
                    .map(|row| row.incarnation);
                if let Some(incarnation) = selected {
                    let cleanup_id = self.recovery_id(incarnation);
                    // Validated root-owned rows, no external completion window.
                    if self
                        .recovery
                        .get(row_index)
                        .and_then(Option::as_ref)
                        .is_some_and(|row| !row.retirement_current())
                    {
                        if let Some(row) = self.recovery.get_mut(row_index).and_then(Option::as_mut)
                        {
                            row.cancel_retirement();
                        }
                        cleanup.push(RecoveryCleanup::Superseded(cleanup_id));
                    } else if self.offer.is_some() {
                        cleanup.push(RecoveryCleanup::Deferred(cleanup_id));
                    } else if let Some(row) = self.recovery.get(row_index).and_then(Option::as_ref)
                    {
                        match self.backend.retire_recovery(&row.slot) {
                            Ok(()) => {
                                let _retired =
                                    self.recovery.get_mut(row_index).and_then(Option::take);
                                cleanup.push(RecoveryCleanup::Removed(cleanup_id));
                            }
                            Err(error) => cleanup.push(RecoveryCleanup::Failed {
                                id: cleanup_id,
                                error,
                            }),
                        }
                    }
                }
            }
        }
        Ok(SavePublication {
            request: pending.id,
            revision,
            history_state: state_id,
            kind: if export {
                SavePublicationKind::ExportCopy
            } else {
                SavePublicationKind::Manual
            },
            destination: Some(target),
            cleanup,
        })
    }
    fn publish_autosave(
        &mut self,
        index: usize,
        pending: PendingSave,
    ) -> HostResult<SavePublication<B::Error>, B> {
        if self.offer.is_some() {
            return Err(SaveError::RecoveryOfferPending);
        }
        let _metadata = self.prune_recovery_metadata();
        let mut cleanup = self.receipt::<SavePublication<B::Error>>()?;
        let original = self
            .sessions
            .get(index)
            .and_then(|s| s.state.as_ref())
            .and_then(|s| s.active.as_ref());
        let slot = self
            .backend
            .recovery_slot(original)
            .map_err(SaveError::Backend)?;
        let row_index = self.ensure_recovery(slot)?;
        let row = self.row(row_index)?;
        if row
            .owner
            .is_some_and(|owner| owner != pending.id.session.ordinal)
            && !row.retiring
        {
            return Err(SaveError::RecoverySlotOwned);
        }
        let superseded = if row.retiring {
            Some(self.recovery_id(row.incarnation))
        } else {
            None
        };
        let incarnation = self.next_recovery()?;
        self.check_extra(pending.capture.storage_bytes())?;
        let original = self
            .sessions
            .get(index)
            .and_then(|s| s.state.as_ref())
            .and_then(|s| s.active.as_ref());
        let row = self
            .recovery
            .get_mut(row_index)
            .and_then(Option::as_mut)
            .ok_or(SaveError::ExpiredRecovery)?;
        self.backend
            .write_recovery(&row.slot, original, &pending.capture)
            .map_err(SaveError::Backend)?;
        let revision = pending.capture.snapshot().revision();
        let history_state = pending.capture.history_state();
        self.last_recovery = incarnation;
        row.incarnation = incarnation;
        row.owner = Some(pending.id.session.ordinal);
        row.capture = Some(pending.capture);
        row.retiring = false;
        row.present = true;
        row.producer = Some(pending.id.session.ordinal);
        row.sequence = Some(pending.id.sequence);
        row.frontier = None;
        if let Some(id) = superseded {
            cleanup.push(RecoveryCleanup::Superseded(id));
        }
        Ok(SavePublication {
            request: pending.id,
            revision,
            history_state,
            kind: SavePublicationKind::Autosave,
            destination: None,
            cleanup,
        })
    }
}
