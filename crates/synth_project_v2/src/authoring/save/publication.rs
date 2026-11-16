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
        self.check_destination(&target, Some(index), export)?;
        // Include every newly discovered recovery row in the prospective total.
        if let Some(path) = &replacement {
            self.check_extra(path.storage()?)?;
        }
        // Resolve active aliases before the filesystem cut: replacement may
        // change inode identity, and no fallible probe may follow that cut.
        let replaces_active = if let Some(active) = self
            .sessions
            .get(index)
            .and_then(|slot| slot.state.as_ref())
            .and_then(|state| state.active.as_ref())
        {
            self.backend
                .same_destination(&target, active)
                .map_err(SaveError::Backend)?
        } else {
            false
        };
        let state = self
            .sessions
            .get_mut(index)
            .and_then(|s| s.state.as_mut())
            .ok_or(SaveError::ExpiredSession)?;
        let outcome = self
            .backend
            .write_project(&target, &pending.capture)
            .map_err(SaveError::Backend)?;
        let publication = match outcome {
            ProjectWriteOutcome::Durable { publication } => publication,
            ProjectWriteOutcome::ReplacedWithoutDurability(source) => {
                if replaces_active && state.saved.is_some() {
                    state.saved_marker_validity = SavedMarkerValidity::Invalidated;
                    state.saved_publication = None;
                }
                return Err(SaveError::ReplacedWithoutDurability {
                    destination: target,
                    source,
                });
            }
        };
        let revision = pending.capture.snapshot().revision();
        let state_id = pending.capture.history_state();
        if !export {
            state.active = replacement;
            state.saved = Some((state_id, revision));
            state.saved_marker_validity = SavedMarkerValidity::Current;
            state.saved_publication = publication;
            state.recovery_base_publication = publication;
            let owner = pending.id.session.ordinal;
            for row in self.recovery.iter_mut().flatten() {
                if row.owner == Some(owner) && row.present {
                    row.retiring = true;
                }
            }
            for row in self.recovery.iter_mut().flatten() {
                if row.owner == Some(owner) && row.retiring {
                    let id = RecoveryId {
                        root: Arc::clone(&self.root),
                        incarnation: row.incarnation,
                    };
                    cleanup.push(Self::retire_row(&mut self.backend, row, id));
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
            publication,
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
        let mut cleanup = self.receipt::<SavePublication<B::Error>>()?;
        let owner = pending.id.session.ordinal;
        let row_index = self.ensure_session_recovery(owner)?;
        let incarnation = self.next_recovery()?;
        let state = self
            .sessions
            .get(index)
            .and_then(|s| s.state.as_ref())
            .ok_or(SaveError::ExpiredSession)?;
        let row = self
            .recovery
            .get_mut(row_index)
            .and_then(Option::as_mut)
            .ok_or(SaveError::ExpiredRecovery)?;
        if row.inspection {
            return Err(SaveError::RecoveryUnavailable);
        }
        let result = self
            .backend
            .write_recovery(
                &row.line,
                row.head.as_ref(),
                state.active.as_ref(),
                state.recovery_base_publication,
                &pending.capture,
            )
            .map_err(SaveError::Backend)?;
        let superseded = row.retiring.then(|| RecoveryId {
            root: Arc::clone(&self.root),
            incarnation: row.incarnation,
        });
        let incomplete = match result {
            RecoveryMutation::Durable(head) => {
                row.head = Some(head);
                None
            }
            RecoveryMutation::Uncertain { head, error } => {
                row.head = Some(head);
                Some(SaveError::RecoveryUncertain {
                    source: error,
                    superseded: superseded.clone(),
                })
            }
            RecoveryMutation::CleanupPending { head, error } => {
                row.head = Some(head);
                Some(SaveError::RecoveryCleanupPending {
                    source: error,
                    superseded: superseded.clone(),
                })
            }
        };
        if row.retiring {
            cleanup.push(RecoveryCleanup::Superseded(RecoveryId {
                root: Arc::clone(&self.root),
                incarnation: row.incarnation,
            }));
        }
        row.incarnation = incarnation;
        row.retiring = false;
        row.present = true;
        self.last_recovery = incarnation;
        if let Some(error) = incomplete {
            return Err(error);
        }
        Ok(SavePublication {
            request: pending.id,
            revision: pending.capture.snapshot().revision(),
            history_state: pending.capture.history_state(),
            kind: SavePublicationKind::Autosave,
            destination: None,
            publication: None,
            cleanup,
        })
    }
}
