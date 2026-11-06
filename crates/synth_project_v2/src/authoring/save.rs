//! Cold host-wide file authority. No native codec or shipping adapter is defined.
mod types;
pub use types::*;
mod lifecycle;
pub use lifecycle::{PreparedSaveClose, PreparedSaveReplacement};
mod publication;
mod recovery;

use super::{
    application::ApplicationService,
    operations::{CanonicalCapture, HistoryStateId},
    revision::{ExpectedRevision, ProjectRevision, SnapshotLifetime},
};
use crate::snapshot_storage::{SnapshotStorageBytes, SnapshotStorageError, arc_body, bytes};
use std::{collections::VecDeque, sync::Arc};
use types::{RecoveryIncarnation, SessionOrdinal};

type HostResult<T, B> = Result<T, SaveError<<B as SaveBackend>::Error>>;
struct PendingSave {
    id: SaveRequestId,
    capture: CanonicalCapture,
    intent: SaveIntent,
}
struct SessionState {
    id: SaveSessionId,
    lifetime: SnapshotLifetime,
    active: Option<SavePath>,
    saved: Option<(HistoryStateId, ProjectRevision)>,
    last_sequence: SaveSequence,
}
struct SessionSlot {
    state: Option<SessionState>,
    queue: VecDeque<PendingSave>,
}
struct RecoveryRow {
    slot: RecoverySlot,
    incarnation: RecoveryIncarnation,
    owner: Option<SessionOrdinal>,
    capture: Option<CanonicalCapture>,
    /// True only for a head known obsolete by explicit retirement intent.
    retiring: bool,
    present: bool,
    producer: Option<SessionOrdinal>,
    sequence: Option<SaveSequence>,
    frontier: Option<(SessionOrdinal, SaveSequence)>,
}
impl RecoveryRow {
    fn cancel_retirement(&mut self) {
        self.retiring = false;
        self.frontier = None;
        if self.owner.is_none() {
            let _durable = self.capture.take();
            self.producer = None;
            self.sequence = None;
        }
    }
    // FIFO makes the frontier condition hold in ordinary execution. This is
    // a defensive consistency guard; exact incarnation lookup fences stale IDs.
    fn retirement_current(&self) -> bool {
        self.retiring
            && match (self.frontier, self.producer, self.sequence) {
                (Some((owner, through)), Some(producer), Some(sequence)) if owner == producer => {
                    sequence <= through
                }
                _ => true,
            }
    }
}

#[must_use]
pub struct SaveHost<B: SaveBackend> {
    backend: B,
    root: Arc<()>,
    limits: SaveLimits,
    sessions: Vec<SessionSlot>,
    recovery: Vec<Option<RecoveryRow>>,
    last_session: SessionOrdinal,
    last_recovery: RecoveryIncarnation,
    offer: Option<RecoveryIncarnation>,
}
#[derive(thiserror::Error)]
#[error("save host construction refused: {cause}")]
pub struct SaveBuildError<B: SaveBackend> {
    pub backend: B,
    pub cause: SaveError<B::Error>,
}
impl<B: SaveBackend> std::fmt::Debug for SaveBuildError<B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SaveBuildError")
            .field("cause", &self.cause)
            .finish_non_exhaustive()
    }
}
impl<B: SaveBackend> SaveHost<B> {
    pub fn new(backend: B, limits: SaveLimits) -> Result<Self, SaveBuildError<B>> {
        let storage = (|| {
            let minimum = bytes::<Self>(1)?
                .add(arc_body::<()>()?)?
                .add(bytes::<SessionSlot>(limits.sessions.get())?)?
                .add(bytes::<PendingSave>(
                    limits
                        .queued_per_session
                        .get()
                        .checked_mul(limits.sessions.get())
                        .ok_or(SnapshotStorageError)?,
                )?)?
                .add(bytes::<Option<RecoveryRow>>(limits.recovery_slots.get())?)?;
            if minimum > limits.storage {
                return Err(SaveError::Capacity);
            }
            let mut sessions = Vec::new();
            sessions.try_reserve_exact(limits.sessions.get())?;
            for _ in 0..limits.sessions.get() {
                let mut queue = VecDeque::new();
                queue.try_reserve_exact(limits.queued_per_session.get())?;
                sessions.push(SessionSlot { state: None, queue });
            }
            let mut recovery = Vec::new();
            recovery.try_reserve_exact(limits.recovery_slots.get())?;
            recovery.resize_with(limits.recovery_slots.get(), || None);
            Ok((sessions, recovery))
        })();
        let (sessions, recovery) = match storage {
            Ok(storage) => storage,
            Err(cause) => return Err(SaveBuildError { backend, cause }),
        };
        let host = Self {
            backend,
            root: Arc::new(()),
            limits,
            sessions,
            recovery,
            last_session: SessionOrdinal(0),
            last_recovery: RecoveryIncarnation(0),
            offer: None,
        };
        if let Err(cause) = host.check_extra(SnapshotStorageBytes::NONE) {
            return Err(SaveBuildError {
                backend: host.backend,
                cause,
            });
        }
        Ok(host)
    }

    pub fn retained_storage_bytes(&self) -> Result<SnapshotStorageBytes, SnapshotStorageError> {
        let mut total = bytes::<Self>(1)?
            .add(arc_body::<()>()?)?
            .add(bytes::<SessionSlot>(self.sessions.capacity())?)?
            .add(bytes::<Option<RecoveryRow>>(self.recovery.capacity())?)?;
        for slot in &self.sessions {
            total = total.add(bytes::<PendingSave>(slot.queue.capacity())?)?;
            if let Some(state) = &slot.state {
                total = total.add(arc_body::<()>()?)?.add(arc_body::<()>()?)?;
                if let Some(path) = &state.active {
                    total = total.add(path.storage()?)?;
                }
            }
            for pending in &slot.queue {
                total = total
                    .add(arc_body::<()>()?)?
                    .add(pending.capture.storage_bytes())?
                    .add(pending.intent.storage()?)?;
            }
        }
        for row in self.recovery.iter().flatten() {
            total = total.add(row.slot.storage()?)?;
            if let Some(capture) = &row.capture {
                total = total.add(capture.storage_bytes())?;
            }
        }
        Ok(total)
    }
    fn check_extra(&self, extra: SnapshotStorageBytes) -> HostResult<(), B> {
        if self.retained_storage_bytes()?.add(extra)? > self.limits.storage {
            return Err(SaveError::Capacity);
        }
        Ok(())
    }
    fn session_index(&self, id: &SaveSessionId) -> HostResult<usize, B> {
        if !Arc::ptr_eq(&self.root, &id.root) {
            return Err(SaveError::ForeignHost);
        }
        self.sessions
            .iter()
            .position(|slot| {
                slot.state
                    .as_ref()
                    .is_some_and(|s| s.id.ordinal == id.ordinal)
            })
            .ok_or(SaveError::ExpiredSession)
    }
    fn state(&self, index: usize) -> HostResult<&SessionState, B> {
        self.sessions
            .get(index)
            .and_then(|s| s.state.as_ref())
            .ok_or(SaveError::ExpiredSession)
    }
    fn state_mut(&mut self, index: usize) -> HostResult<&mut SessionState, B> {
        self.sessions
            .get_mut(index)
            .and_then(|s| s.state.as_mut())
            .ok_or(SaveError::ExpiredSession)
    }
    fn check_application<P>(
        &self,
        index: usize,
        application: &ApplicationService<P>,
    ) -> HostResult<(), B> {
        if !self
            .state(index)?
            .lifetime
            .matches(application.read().snapshot())
        {
            return Err(SaveError::ForeignApplication);
        }
        Ok(())
    }
    pub fn observe<P>(
        &self,
        id: &SaveSessionId,
        application: &ApplicationService<P>,
    ) -> HostResult<SaveObservation, B> {
        let index = self.session_index(id)?;
        self.check_application(index, application)?;
        let current = application.history_state()?;
        let state = self.state(index)?;
        let dirty = match state.saved {
            None => DirtyState::Unsaved,
            Some((saved, _)) if saved == current => DirtyState::Clean,
            Some(_) => DirtyState::Dirty,
        };
        Ok(SaveObservation {
            observed_revision: application.read().snapshot().revision(),
            observed_state: current,
            saved_state: state.saved.map(|s| s.0),
            saved_revision: state.saved.map(|s| s.1),
            dirty,
            recovery_blocked_by_offer: self.offer.is_some(),
        })
    }
    pub fn active_path(&self, id: &SaveSessionId) -> HostResult<Option<&SavePath>, B> {
        Ok(self.state(self.session_index(id)?)?.active.as_ref())
    }
    pub fn request<P>(
        &mut self,
        id: &SaveSessionId,
        application: &ApplicationService<P>,
        expected: ExpectedRevision,
        intent: SaveIntent,
    ) -> HostResult<SaveRequestId, B> {
        let index = self.session_index(id)?;
        self.check_application(index, application)?;
        let slot = self.sessions.get(index).ok_or(SaveError::ExpiredSession)?;
        if slot.queue.len() >= self.limits.queued_per_session.get() {
            return Err(SaveError::Capacity);
        }
        let sequence = self
            .state(index)?
            .last_sequence
            .next()
            .ok_or(SaveError::CounterExhausted)?;
        let capture = application.capture(expected, self.limits.capture_storage)?;
        self.check_extra(
            capture
                .storage_bytes()
                .add(intent.storage()?)?
                .add(arc_body::<()>()?)?,
        )?;
        let request = SaveRequestId {
            session: id.clone(),
            sequence,
        };
        self.state_mut(index)?.last_sequence = sequence;
        self.sessions
            .get_mut(index)
            .ok_or(SaveError::ExpiredSession)?
            .queue
            .push_back(PendingSave {
                id: request.clone(),
                capture,
                intent,
            });
        Ok(request)
    }
    pub fn queued_capture(&self, id: &SaveRequestId) -> HostResult<&CanonicalCapture, B> {
        let index = self.session_index(&id.session)?;
        self.sessions
            .get(index)
            .and_then(|s| s.queue.iter().find(|p| p.id == *id))
            .map(|p| &p.capture)
            .ok_or(SaveError::ExpiredSession)
    }
    pub fn cancel(&mut self, id: &SaveRequestId) -> HostResult<SaveRequestId, B> {
        let index = self.session_index(&id.session)?;
        let queue = &mut self
            .sessions
            .get_mut(index)
            .ok_or(SaveError::ExpiredSession)?
            .queue;
        let position = queue
            .iter()
            .position(|p| p.id == *id)
            .ok_or(SaveError::ExpiredSession)?;
        let cancelled = queue.remove(position).ok_or(SaveError::ExpiredSession)?;
        Ok(cancelled.id)
    }
}

#[cfg(test)]
mod tests;
