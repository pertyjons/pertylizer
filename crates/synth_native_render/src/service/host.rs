//! In-process single-client local delivery host enforcing `ADR-0109` and `MCP-INV-001..004`.
//!
//! Owns the sole [`ApplicationService`] document owner, enforces one opt-in local session
//! lifetime per host instance, refuses any second attachment without disturbing the incumbent,
//! bounds queued requests and unsent replies inside at most 32 shared FIFO slots plus one
//! unadmitted staging slot, enforces strict FIFO owner ordering (including denials and
//! cancellations), retains reply slot custody until explicit OS write acknowledgement
//! (`peek_next_reply` -> `ack_reply_delivered`), enforces a fixed 5-second stalled-output
//! expiry that never resets on partial progress, and preserves the owner's live document and
//! history across disconnects.

use super::{
    DocumentHandle, HostId, MAX_STALL_EXPIRY_MS, MonotonicInstant, ReplyByteBudget,
    RequestByteBudget, RequestId, ServiceError, ServiceJobLimits, SessionHandle, SlotCapacity,
    StallTimeout, bounded_error_text,
    grants::ServiceGrants,
    operations::{ServiceRequest, ServiceResponse, execute_on_owner},
};
use crate::owned_patch::jobs::NativeJobs;
use std::collections::VecDeque;
use std::sync::Mutex;
use synth_project_v2::authoring::{
    application::ApplicationService,
    jobs::{CloseResult, JobError, JobRegistryInstanceId},
    revision::ProjectRevision,
};

/// Process-wide registry identity ledger ensuring distinct 128-bit [`JobRegistryInstanceId`]
/// tokens across every [`NativeJobs`] instance minted in this process (`JOB-INV-001`).
static MINTED_JOB_REGISTRIES: Mutex<Vec<JobRegistryInstanceId>> = Mutex::new(Vec::new());

/// Default fixed stalled-writer expiry (`MCP-INV-003`: 5 seconds from the first incomplete
/// write, never reset by partial trickle progress).
pub const DEFAULT_STALL_EXPIRY_MS: u64 = MAX_STALL_EXPIRY_MS;

/// Custody policy for headless mutations (`MCP-INV-002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadlessCustodyMode {
    /// Default headless policy: read-only operations on preexisting sources only.
    #[default]
    ReadOnly,
    /// Explicitly enabled mutable custody strictly for local conformance tests or a
    /// separately qualified local operator custody path (`MCP-INV-002`).
    QualifiedMutable,
}

/// Configuration limits for [`LocalServiceHost`] (`MCP-INV-003`).
/// Every ceiling is capped at the normative `MCP-INV-003` bound (`<= 32` slots, `<= 64 KiB`
/// request, `<= 16 KiB` reply, `<= 5 s` stall expiry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct HostDeliveryLimits {
    pub slots: SlotCapacity,
    pub max_request_bytes: RequestByteBudget,
    pub max_reply_bytes: ReplyByteBudget,
    pub stall_timeout: StallTimeout,
    pub custody: HeadlessCustodyMode,
    /// Optional qualified background job registry limits (`MCP-INV-003`: disabled by default —
    /// zero slots, zero bytes, and no worker until explicitly opted in).
    pub job_limits: Option<ServiceJobLimits>,
}

impl Default for HostDeliveryLimits {
    fn default() -> Self {
        Self {
            slots: SlotCapacity::DEFAULT,
            max_request_bytes: RequestByteBudget::DEFAULT,
            max_reply_bytes: ReplyByteBudget::DEFAULT,
            stall_timeout: StallTimeout::DEFAULT,
            custody: HeadlessCustodyMode::ReadOnly,
            job_limits: None,
        }
    }
}

/// Separate bounded diagnostic counters (`MCP-INV-004`). Never logs private payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use]
pub struct ServiceCounters {
    pub admitted: u64,
    pub refused: u64,
    pub denied: u64,
    pub stale: u64,
    pub cancelled: u64,
    pub committed: u64,
    pub undelivered_outcomes: u64,
    pub abandoned_staging: u64,
}

/// Operator reconciliation snapshot after disconnect or uncertain reply (`MCP-INV-004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ReconciliationSnapshot {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub counters: ServiceCounters,
    pub uncertain_commits: u64,
    pub retained_jobs: usize,
}

/// One admitted reply waiting in bounded outbound custody (`MCP-INV-003`).
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct DeliveredReply {
    pub request_id: RequestId,
    pub outcome: Result<ServiceResponse, ServiceError>,
    pub committed: bool,
}

enum QueuedState {
    Pending(Box<ServiceRequest>),
    PreDenied(ServiceError),
    CancelRequested,
}

struct QueuedRequest {
    request_id: RequestId,
    state: QueuedState,
}

struct ActiveSession {
    handle: SessionHandle,
    grants: ServiceGrants,
    next_request_serial: u64,
    /// Fixed stall start instant plus the front reply ID that stalled (if any).
    /// When a reply stalled, the stall clears only on complete handoff of that reply in
    /// [`LocalServiceHost::ack_reply_delivered`], never on partial progress (`MCP-INV-003`).
    output_stalled: Option<(MonotonicInstant, Option<RequestId>)>,
    staging: Option<(RequestId, Box<ServiceRequest>)>,
    queue: VecDeque<QueuedRequest>,
    replies: VecDeque<DeliveredReply>,
}

enum SessionState {
    NeverAttached,
    Attached(Box<ActiveSession>),
    Disconnected,
}

/// Windowless single-client local delivery host over the sole [`ApplicationService`] owner.
///
/// Constructs no window, no UI mailbox, no network listener, and no broadcast hub
/// (`ADR-0109`, `MCP-INV-001`).
#[must_use]
pub struct LocalServiceHost<P> {
    host_id: HostId,
    owner: ApplicationService<P>,
    jobs: Option<NativeJobs>,
    limits: HostDeliveryLimits,
    state: SessionState,
    counters: ServiceCounters,
    uncertain_commits: u64,
}

impl<P> LocalServiceHost<P> {
    /// Create a new headless local delivery host owning `owner` and, when explicitly enabled
    /// via `limits.job_limits`, its bounded [`NativeJobs`] registry (`JOB-INV-001`,
    /// `MCP-INV-003`). Fails closed if the process-wide host identity counter is exhausted
    /// (`MCP-INV-001`) or job registry initialization fails.
    pub fn try_new(
        owner: ApplicationService<P>,
        limits: HostDeliveryLimits,
    ) -> Result<Self, ServiceError> {
        let jobs = match limits.job_limits {
            None => None,
            Some(job_limits) => {
                let mut minted = MINTED_JOB_REGISTRIES.lock().map_err(|_| {
                    ServiceError::Execution(bounded_error_text(
                        "process job registry ledger lock poisoned",
                    ))
                })?;
                let registry = NativeJobs::new(job_limits.into_job_limits(), &minted)
                    .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
                minted.push(registry.instance_id());
                Some(registry)
            }
        };
        Ok(Self {
            host_id: HostId::try_mint()?,
            owner,
            jobs,
            limits,
            state: SessionState::NeverAttached,
            counters: ServiceCounters::default(),
            uncertain_commits: 0,
        })
    }

    /// Borrow the sole document owner directly (local/GUI operator read access).
    pub fn owner(&self) -> &ApplicationService<P> {
        &self.owner
    }

    /// Mutably borrow the sole document owner directly (e.g., concurrent local/GUI edits
    /// while a client is attached or its outbound writer is stalled — `MCP-INV-001`).
    pub fn owner_mut(&mut self) -> &mut ApplicationService<P> {
        &mut self.owner
    }

    /// Borrow the host-owned [`NativeJobs`] registry, if background jobs are enabled on this host.
    pub fn jobs(&self) -> Option<&NativeJobs> {
        self.jobs.as_ref()
    }

    /// Mutably borrow the host-owned [`NativeJobs`] registry so the local operator can poll,
    /// resolve, or forget retained job custody independently of any client session
    /// (`JOB-INV-015`, `JOB-INV-016`, `JOB-INV-018`).
    pub fn jobs_mut(&mut self) -> Option<&mut NativeJobs> {
        self.jobs.as_mut()
    }

    /// Borrow the document owner read-only alongside a mutable handle to the host-owned
    /// [`NativeJobs`] registry (when enabled) so operator callers can admit jobs directly.
    pub fn owner_and_jobs_mut(&mut self) -> (&ApplicationService<P>, Option<&mut NativeJobs>) {
        (&self.owner, self.jobs.as_mut())
    }

    /// Nonblockingly poll finished background workers and (unless closing) dispatch queued
    /// work up to the admitted worker limit (`JOB-INV-018`). No-op when jobs are disabled.
    pub fn poll_jobs(&mut self) -> Result<(), JobError> {
        let Some(jobs) = self.jobs.as_mut() else {
            return Ok(());
        };
        if jobs.is_closing() {
            jobs.poll()
        } else {
            jobs.dispatch()
        }
    }

    /// Nonblocking host job shutdown: stops new job admission/dispatch, requests cooperative
    /// cancellation before publication, joins only observed-finished workers, and returns
    /// [`CloseResult::NotReady`] while any worker, record, or custody remains (`JOB-INV-018`).
    pub fn close_jobs(&mut self) -> Result<CloseResult, JobError> {
        let Some(jobs) = self.jobs.as_mut() else {
            return Ok(CloseResult::Ready);
        };
        jobs.close()
    }

    pub const fn limits(&self) -> HostDeliveryLimits {
        self.limits
    }

    pub const fn counters(&self) -> ServiceCounters {
        self.counters
    }

    /// Current live document revision and uncertain-commit accounting for operator
    /// reconciliation (`MCP-INV-004`). Never automatically retries or mutates the document.
    pub fn reconcile_live_state(&self) -> ReconciliationSnapshot {
        let revision = self.owner.read().snapshot().revision();
        ReconciliationSnapshot {
            document: DocumentHandle::from_revision(revision),
            revision,
            counters: self.counters,
            uncertain_commits: self.uncertain_commits,
            retained_jobs: self.jobs.as_ref().map_or(0, NativeJobs::retained_count),
        }
    }

    /// Number of currently occupied FIFO slots (admitted queued requests + unacknowledged replies).
    pub fn occupied_slots(&self) -> usize {
        match &self.state {
            SessionState::Attached(session) => session.queue.len() + session.replies.len(),
            SessionState::NeverAttached | SessionState::Disconnected => 0,
        }
    }

    /// Whether an unadmitted frame currently rests in the single staging buffer (`MCP-INV-003`).
    pub fn has_staged_request(&self) -> bool {
        matches!(&self.state, SessionState::Attached(s) if s.staging.is_some())
    }

    /// Whether a client session is currently attached.
    pub fn is_attached(&self) -> bool {
        matches!(self.state, SessionState::Attached(_))
    }

    /// Attach the sole local client session with explicit operator-selected `grants`
    /// (`MCP-INV-001`).
    ///
    /// - Refuses a second attachment while a client is attached WITHOUT disturbing the
    ///   incumbent session (`ServiceError::ClientAlreadyAttached`).
    /// - Refuses re-attachment after disconnect (`ServiceError::SessionLifetimeEnded`:
    ///   one stdio lifetime per host process).
    pub fn attach(&mut self, grants: ServiceGrants) -> Result<SessionHandle, ServiceError> {
        match &self.state {
            SessionState::Attached(_) => {
                self.counters.refused = self.counters.refused.saturating_add(1);
                return Err(ServiceError::ClientAlreadyAttached);
            }
            SessionState::Disconnected => {
                self.counters.refused = self.counters.refused.saturating_add(1);
                return Err(ServiceError::SessionLifetimeEnded);
            }
            SessionState::NeverAttached => {}
        }
        let handle = SessionHandle::new(self.host_id, 1);
        self.state = SessionState::Attached(Box::new(ActiveSession {
            handle,
            grants,
            next_request_serial: 0,
            output_stalled: None,
            staging: None,
            queue: VecDeque::with_capacity(self.limits.slots.get()),
            replies: VecDeque::with_capacity(self.limits.slots.get()),
        }));
        Ok(handle)
    }

    /// Revoke grants on the live session by intersecting with `remaining_mask` (`MCP-INV-002`).
    /// Serialized with subsequent dispatch and commit checks.
    pub fn revoke_grants(&mut self, remaining_mask: ServiceGrants) -> Result<(), ServiceError> {
        let SessionState::Attached(session) = &mut self.state else {
            return Err(ServiceError::SessionInvalid);
        };
        session.grants = session.grants.restrict(remaining_mask);
        Ok(())
    }

    /// Independent monotonic timer wake checking whether a stalled outbound writer has
    /// exceeded the fixed `stall_timeout` (`MCP-INV-003`). Disconnects permanently on expiry.
    pub fn check_stall_expiry(&mut self, now: MonotonicInstant) -> Result<(), ServiceError> {
        let expired = match &self.state {
            SessionState::Attached(session) => session.output_stalled.is_some_and(|(start, _)| {
                now.saturating_elapsed_ms(start) >= self.limits.stall_timeout.as_millis()
            }),
            SessionState::NeverAttached | SessionState::Disconnected => {
                return Err(ServiceError::SessionInvalid);
            }
        };
        if expired {
            self.teardown_session();
            return Err(ServiceError::StallTimeoutDisconnected);
        }
        Ok(())
    }

    /// Observe outbound writer backpressure or resumption (`MCP-INV-003`).
    ///
    /// - ALWAYS checks an existing stall deadline BEFORE accepting either `stalled == true`
    ///   or `stalled == false`, so a late recovery after expiry still disconnects.
    /// - On the first incomplete write (`stalled == true`), records `now` as the fixed stall
    ///   start instant along with the currently front outbound reply ID (if any) and pauses
    ///   admission. Subsequent calls NEVER reset the fixed deadline.
    /// - If a reply was stalled, clearing `stalled == false` does NOT reset the deadline or
    ///   resume admission until that reply completes via [`Self::ack_reply_delivered`].
    pub fn set_output_stalled(
        &mut self,
        stalled: bool,
        now: MonotonicInstant,
    ) -> Result<(), ServiceError> {
        self.check_stall_expiry(now)?;
        let SessionState::Attached(session) = &mut self.state else {
            return Err(ServiceError::SessionInvalid);
        };
        if stalled {
            let front_id = session.replies.front().map(|r| r.request_id);
            let _ = session.output_stalled.get_or_insert((now, front_id));
        } else {
            let still_awaiting_stalled_reply =
                session.output_stalled.is_some_and(|(_, stalled_id)| {
                    stalled_id.is_some_and(|id| {
                        session
                            .replies
                            .front()
                            .is_some_and(|front| front.request_id == id)
                    })
                });
            if !still_awaiting_stalled_reply {
                session.output_stalled = None;
                self.try_promote_staged();
            }
        }
        Ok(())
    }

    /// Independently report pipe hangup even while reads and admission are paused
    /// (`MCP-INV-003`). Permanently tears down the session, abandoning any staged frame,
    /// cancelling admitted-but-unstarted work, and preserving the owner's document.
    pub fn observe_peer_hangup(&mut self) {
        if matches!(self.state, SessionState::Attached(_)) {
            self.teardown_session();
        }
    }

    /// Explicit client disconnect (`MCP-INV-001`, `MCP-INV-004`).
    pub fn disconnect(&mut self, handle: SessionHandle) -> Result<(), ServiceError> {
        self.validate_session(handle)?;
        self.teardown_session();
        Ok(())
    }

    /// Admit a request into the bounded 32-slot FIFO, reserving both request and reply
    /// custody together in strict FIFO order (`MCP-INV-003`).
    ///
    /// - Rejects invalid/foreign/disconnected `SessionHandle` (`MCP-INV-001`).
    /// - Rejects requests exceeding `max_request_bytes` (`MCP-INV-003`).
    /// - When all slots are occupied OR output is stalled, pauses admission and parks at
    ///   most ONE request in the single staging buffer (`SubmitOutcome::Staged`). A further
    ///   submit while the staging buffer is already occupied returns
    ///   `Err(ServiceError::AdmissionPaused)` without disconnecting or losing state.
    pub fn submit(
        &mut self,
        handle: SessionHandle,
        request: ServiceRequest,
    ) -> Result<SubmitOutcome, ServiceError> {
        self.validate_session(handle)?;
        if let Err(err) = request.check_within_bytes(self.limits.max_request_bytes.get()) {
            self.counters.refused = self.counters.refused.saturating_add(1);
            return Err(err);
        }
        let max_slots = self.limits.slots.get();
        let custody = self.limits.custody;
        let jobs_enabled = self.jobs.is_some();
        let max_reply = self.limits.max_reply_bytes.get();
        let SessionState::Attached(session) = &mut self.state else {
            return Err(ServiceError::SessionInvalid);
        };
        let Some(next_serial) = session.next_request_serial.checked_add(1) else {
            self.counters.refused = self.counters.refused.saturating_add(1);
            return Err(ServiceError::IdentityExhausted);
        };
        let request_id = RequestId::try_new(next_serial)?;

        let occupied = session.queue.len() + session.replies.len();
        let paused = occupied >= max_slots || session.output_stalled.is_some();
        if paused {
            if session.staging.is_some() {
                self.counters.refused = self.counters.refused.saturating_add(1);
                return Err(ServiceError::AdmissionPaused);
            }
            session.next_request_serial = next_serial;
            session.staging = Some((request_id, Box::new(request)));
            return Ok(SubmitOutcome::Staged { request_id });
        }

        // Reserve request + reply slot atomically in strict FIFO order (`MCP-INV-003`).
        session.next_request_serial = next_serial;
        let state = match authorize_request(&request, session.grants, custody, jobs_enabled) {
            Ok(()) => QueuedState::Pending(Box::new(request)),
            Err(denial) => {
                let bounded = bound_error_outcome(denial, max_reply, &mut self.counters);
                QueuedState::PreDenied(bounded)
            }
        };
        session.queue.push_back(QueuedRequest { request_id, state });
        self.counters.admitted = self.counters.admitted.saturating_add(1);
        Ok(SubmitOutcome::Admitted { request_id })
    }

    /// Request cancellation of an admitted-but-unstarted queued request (`MCP-INV-003`,
    /// `MCP-INV-004`).
    ///
    /// - Does NOT consume or peek inside an unadmitted staging frame (in-band cancels cannot
    ///   be read behind paused reads under `MCP-INV-003`).
    /// - Does NOT report cancellation as finalized until the owner confirms it during
    ///   [`Self::dispatch_next`] in strict FIFO order (`CancelOutcome::CancelRequested`).
    /// - Cannot revoke work that has already executed or committed on the owner.
    pub fn cancel(
        &mut self,
        handle: SessionHandle,
        request_id: RequestId,
    ) -> Result<CancelOutcome, ServiceError> {
        self.validate_session(handle)?;
        let SessionState::Attached(session) = &mut self.state else {
            return Err(ServiceError::SessionInvalid);
        };
        if let Some(item) = session
            .queue
            .iter_mut()
            .find(|item| item.request_id == request_id)
            && matches!(item.state, QueuedState::Pending(_))
        {
            item.state = QueuedState::CancelRequested;
            return Ok(CancelOutcome::CancelRequested);
        }
        Ok(CancelOutcome::AlreadyCompletedOrUnknown)
    }

    /// Dispatch and execute the next single FIFO item on the sole document owner
    /// (`MCP-INV-002`, `MCP-INV-003`). Never blocks on the outbound writer; rechecks
    /// grants, custody mode, and reply byte budgets immediately before owner effects.
    pub fn dispatch_next(&mut self) -> Result<Option<RequestId>, ServiceError> {
        let (request_id, queued_state, grants) = {
            let SessionState::Attached(session) = &mut self.state else {
                return Ok(None);
            };
            let Some(item) = session.queue.pop_front() else {
                return Ok(None);
            };
            (item.request_id, item.state, session.grants)
        };

        let max_reply = self.limits.max_reply_bytes.get();
        let (outcome, committed) = match queued_state {
            QueuedState::PreDenied(denial) => (Err(denial), false),
            QueuedState::CancelRequested => {
                // Owner confirms cancellation here in strict FIFO order (`MCP-INV-004`).
                self.counters.cancelled = self.counters.cancelled.saturating_add(1);
                let err =
                    bound_error_outcome(ServiceError::Cancelled, max_reply, &mut self.counters);
                (Err(err), false)
            }
            QueuedState::Pending(request) => {
                // Re-authorize immediately before touching the owner (`MCP-INV-002`).
                match authorize_request(&request, grants, self.limits.custody, self.jobs.is_some())
                {
                    Err(denial) => {
                        let err = bound_error_outcome(denial, max_reply, &mut self.counters);
                        (Err(err), false)
                    }
                    Ok(()) => {
                        // `MCP-INV-003` & `JOB-INV-012`: reserve worst-case receipt AND
                        // terminal result reply sizes BEFORE any side-effectful operation
                        // (document edit, job submission, cancel, or forget) so a committed
                        // effect or completed job can never become unretrievable with
                        // `ReplyTooLarge`.
                        let worst_case_receipt = request
                            .worst_case_reply_bytes()
                            .max(request.worst_case_result_reply_bytes());
                        if request.has_side_effects() && worst_case_receipt > max_reply {
                            let err = ServiceError::ReplyTooLarge {
                                bytes: worst_case_receipt,
                                limit: max_reply,
                            };
                            record_error_counter(&mut self.counters, &err);
                            (Err(err), false)
                        } else {
                            let exec = execute_on_owner(
                                &mut self.owner,
                                self.jobs.as_mut(),
                                *request,
                                grants,
                                max_reply,
                            );
                            if exec.committed {
                                self.counters.committed = self.counters.committed.saturating_add(1);
                            }
                            match exec.outcome {
                                Ok(response) => {
                                    let bytes = response.estimated_bytes();
                                    if bytes > max_reply {
                                        self.counters.refused =
                                            self.counters.refused.saturating_add(1);
                                        (
                                            Err(ServiceError::ReplyTooLarge {
                                                bytes,
                                                limit: max_reply,
                                            }),
                                            exec.committed,
                                        )
                                    } else {
                                        (Ok(response), exec.committed)
                                    }
                                }
                                Err(err) => {
                                    let bounded =
                                        bound_error_outcome(err, max_reply, &mut self.counters);
                                    (Err(bounded), exec.committed)
                                }
                            }
                        }
                    }
                }
            }
        };

        if let SessionState::Attached(session) = &mut self.state {
            session.replies.push_back(DeliveredReply {
                request_id,
                outcome,
                committed,
            });
        }
        Ok(Some(request_id))
    }

    /// Inspect the next completed reply in strict FIFO owner order WITHOUT releasing its
    /// slot reservation or promoting staged work (`MCP-INV-003`). Call
    /// [`Self::ack_reply_delivered`] only after complete OS write handoff.
    pub fn peek_next_reply(
        &self,
        handle: SessionHandle,
    ) -> Result<Option<&DeliveredReply>, ServiceError> {
        self.validate_session(handle)?;
        let SessionState::Attached(session) = &self.state else {
            return Err(ServiceError::SessionInvalid);
        };
        Ok(session.replies.front())
    }

    /// Confirm complete OS handoff of the front reply, releasing its FIFO slot reservation
    /// and promoting any staged request once capacity and stall clear (`MCP-INV-003`).
    ///
    /// Checks stall expiry against `now` FIRST so an expired writer cannot acknowledge late.
    pub fn ack_reply_delivered(
        &mut self,
        handle: SessionHandle,
        request_id: RequestId,
        now: MonotonicInstant,
    ) -> Result<DeliveredReply, ServiceError> {
        self.validate_session(handle)?;
        self.check_stall_expiry(now)?;
        let delivered = {
            let SessionState::Attached(session) = &mut self.state else {
                return Err(ServiceError::SessionInvalid);
            };
            let Some(front) = session.replies.front() else {
                return Err(ServiceError::UnexpectedReplyAck);
            };
            if front.request_id != request_id {
                return Err(ServiceError::UnexpectedReplyAck);
            }
            let Some(popped) = session.replies.pop_front() else {
                return Err(ServiceError::UnexpectedReplyAck);
            };
            if session
                .output_stalled
                .is_some_and(|(_, stalled_id)| stalled_id == Some(request_id))
            {
                session.output_stalled = None;
            }
            popped
        };
        self.try_promote_staged();
        Ok(delivered)
    }

    fn try_promote_staged(&mut self) {
        let max_slots = self.limits.slots.get();
        let custody = self.limits.custody;
        let jobs_enabled = self.jobs.is_some();
        let max_reply = self.limits.max_reply_bytes.get();
        let SessionState::Attached(session) = &mut self.state else {
            return;
        };
        if session.output_stalled.is_some() {
            return;
        }
        let occupied = session.queue.len() + session.replies.len();
        if occupied >= max_slots {
            return;
        }
        let Some((request_id, request)) = session.staging.take() else {
            return;
        };
        let state = match authorize_request(&request, session.grants, custody, jobs_enabled) {
            Ok(()) => QueuedState::Pending(request),
            Err(denial) => {
                let bounded = bound_error_outcome(denial, max_reply, &mut self.counters);
                QueuedState::PreDenied(bounded)
            }
        };
        session.queue.push_back(QueuedRequest { request_id, state });
        self.counters.admitted = self.counters.admitted.saturating_add(1);
    }

    fn validate_session(&self, handle: SessionHandle) -> Result<(), ServiceError> {
        match &self.state {
            SessionState::Attached(session) if session.handle == handle => Ok(()),
            _ => Err(ServiceError::SessionInvalid),
        }
    }

    fn teardown_session(&mut self) {
        let prev = std::mem::replace(&mut self.state, SessionState::Disconnected);
        if let SessionState::Attached(session) = prev {
            if session.staging.is_some() {
                self.counters.abandoned_staging = self.counters.abandoned_staging.saturating_add(1);
            }
            let mut pending_unstarted = 0u64;
            let mut unsent_from_queue = 0u64;
            for item in &session.queue {
                match item.state {
                    QueuedState::Pending(_) | QueuedState::CancelRequested => {
                        pending_unstarted = pending_unstarted.saturating_add(1);
                    }
                    QueuedState::PreDenied(_) => {
                        unsent_from_queue = unsent_from_queue.saturating_add(1);
                    }
                }
            }
            self.counters.cancelled = self.counters.cancelled.saturating_add(pending_unstarted);
            let unsent_replies = u64::try_from(session.replies.len()).unwrap_or(u64::MAX);
            self.counters.undelivered_outcomes = self
                .counters
                .undelivered_outcomes
                .saturating_add(unsent_replies)
                .saturating_add(unsent_from_queue);
            let uncertain = u64::try_from(
                session
                    .replies
                    .iter()
                    .filter(|reply| reply.committed)
                    .count(),
            )
            .unwrap_or(u64::MAX);
            self.uncertain_commits = self.uncertain_commits.saturating_add(uncertain);
        }
        // `MCP-INV-004` & `JOB-INV-015`: NEVER save, discard, or undo `self.owner`, and
        // NEVER cancel, forget, or evict admitted background jobs in `self.jobs` on disconnect!
    }
}

/// Result of submitting a request to [`LocalServiceHost`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum SubmitOutcome {
    /// Admitted directly into the bounded FIFO.
    Admitted { request_id: RequestId },
    /// Held unadmitted in the single staging buffer because slots were full or output stalled;
    /// resumes automatically before further reads once capacity and output clear.
    Staged { request_id: RequestId },
}

/// Result of requesting cancellation of a queued request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum CancelOutcome {
    /// Cancellation recorded on the queued item; confirmed when owner dispatch reaches it.
    CancelRequested,
    /// Request already executed/committed or does not match an admitted pending item.
    AlreadyCompletedOrUnknown,
}

fn record_error_counter(counters: &mut ServiceCounters, error: &ServiceError) {
    match error {
        ServiceError::Denied(_)
        | ServiceError::HeadlessMutationsDisabled
        | ServiceError::UnsupportedOperation(_) => {
            counters.denied = counters.denied.saturating_add(1);
        }
        ServiceError::StaleRevision { .. } => {
            counters.stale = counters.stale.saturating_add(1);
        }
        ServiceError::Cancelled => {
            // Cancelled counter is incremented once at owner confirmation or teardown.
        }
        _ => {
            counters.refused = counters.refused.saturating_add(1);
        }
    }
}

fn bound_error_outcome(
    error: ServiceError,
    max_reply_bytes: usize,
    counters: &mut ServiceCounters,
) -> ServiceError {
    record_error_counter(counters, &error);
    let bytes = error.estimated_bytes();
    if bytes > max_reply_bytes {
        ServiceError::ReplyTooLarge {
            bytes,
            limit: max_reply_bytes,
        }
    } else {
        error
    }
}

fn authorize_request(
    request: &ServiceRequest,
    grants: ServiceGrants,
    custody: HeadlessCustodyMode,
    jobs_enabled: bool,
) -> Result<(), ServiceError> {
    if request.is_job_request() && !jobs_enabled {
        return Err(ServiceError::UnsupportedOperation(
            "background jobs are disabled on this host until qualified",
        ));
    }
    if request.requires_qualified_custody() && custody == HeadlessCustodyMode::ReadOnly {
        return Err(ServiceError::HeadlessMutationsDisabled);
    }
    request.authorize(grants)
}
