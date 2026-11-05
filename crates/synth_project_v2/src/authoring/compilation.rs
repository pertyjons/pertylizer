//! Cold compilation coordination for one canonical open lifetime.
//!
//! This module owns revision/session bookkeeping, not a compiler or audio owner.
//! A host must confirm activation only after its actual rendered acknowledgement,
//! and end a session only after its actual retirement. No enqueue or successful
//! compilation alone claims audible activation. All methods run off audio; stale
//! prepared candidates may be destroyed here. Live-plan retirement stays with the
//! host's existing owning transfer protocol.

use super::{
    operations::CompileImpact,
    revision::{OpenInstanceId, ProjectRevision, ProjectSnapshot, RevisionOrdinal},
};
use std::sync::Arc;
use thiserror::Error;

mod diagnostics;
pub use diagnostics::*;
mod confirmation;
pub use confirmation::*;

#[cfg(test)]
mod unavailable_tests;

/// A managed host's previously confirmed work may already have been superseded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeUnavailabilityDisposition {
    Observed,
    IgnoredStale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeSessionOrdinal(u64);
impl RuntimeSessionOrdinal {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Application runtime lifetime, distinct from device stream epochs and tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeSessionId {
    instance: OpenInstanceId,
    ordinal: RuntimeSessionOrdinal,
}
impl RuntimeSessionId {
    pub const fn instance(self) -> OpenInstanceId {
        self.instance
    }
    pub const fn ordinal(self) -> RuntimeSessionOrdinal {
        self.ordinal
    }
}

/// Opaque coordinator-owner identity, independent of public session labels.
/// This observation is not proof of native rendering or a PCM source.
///
/// ```compile_fail
/// use synth_project_v2::authoring::compilation::RuntimeOwnerIdentity;
/// let forged = RuntimeOwnerIdentity(std::sync::Arc::new(()));
/// ```
#[derive(Debug, Clone)]
#[must_use]
pub struct RuntimeOwnerIdentity(Arc<()>);
impl RuntimeOwnerIdentity {
    /// One independently charged identity view. Shared handles do not discount
    /// the supported-build Arc body; the containing wrapper is priced separately.
    pub fn backing_bytes()
    -> Result<super::recording::RuntimeBytes, super::recording::RuntimeStorageError> {
        use std::{alloc::Layout, sync::atomic::AtomicUsize};
        let layout = Layout::new::<[AtomicUsize; 2]>()
            .extend(Layout::new::<()>())
            .map_err(|_| super::recording::RuntimeStorageError::Overflow)?
            .0
            .pad_to_align();
        Ok(super::recording::RuntimeBytes::new(
            u64::try_from(layout.size())
                .map_err(|_| super::recording::RuntimeStorageError::Overflow)?,
        ))
    }
}
impl PartialEq for RuntimeOwnerIdentity {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for RuntimeOwnerIdentity {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct CompilationSequence(u64);
impl CompilationSequence {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeDiagnosticCode {
    CompilationFailed,
    AdmissionRefused,
    PublicationFailed,
    ResourceLimit,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDiagnostic {
    pub code: RuntimeDiagnosticCode,
    pub message: String,
}

/// Checked complete diagnostic payload, prepared before consuming a work token.
#[derive(Debug)]
#[must_use]
pub struct RuntimeDiagnostics {
    rows: Vec<RuntimeDiagnostic>,
    // Cold destruction order: text/rows precede their byte entitlement.
    reservation: Option<super::recording::RuntimeDiagnosticReservation>,
}
impl PartialEq for RuntimeDiagnostics {
    fn eq(&self, other: &Self) -> bool {
        // Equality compares diagnostic content, not its accounting provenance.
        self.rows == other.rows
    }
}
impl Eq for RuntimeDiagnostics {}
impl RuntimeDiagnostics {
    /// Ordinary caller-owned diagnostics, outside native runtime accounting.
    pub fn new(diagnostics: Vec<RuntimeDiagnostic>) -> Result<Self, CoordinatorError> {
        validate_diagnostics(&diagnostics)?;
        Ok(Self {
            rows: diagnostics,
            reservation: None,
        })
    }
    pub fn as_slice(&self) -> &[RuntimeDiagnostic] {
        &self.rows
    }
    /// Original host-owned diagnostic credit, retained by shared failure views.
    /// Independently copied strings/rows are caller-owned and carry no authority.
    pub fn charged_bytes(&self) -> Option<super::recording::RuntimeBytes> {
        self.reservation
            .as_ref()
            .map(super::recording::RuntimeDiagnosticReservation::charged_bytes)
    }
}

/// One separately observed runtime refusal; it never changes authored content.
#[derive(Debug)]
#[must_use]
pub struct RuntimeFailure {
    session: RuntimeSessionId,
    revision: ProjectRevision,
    diagnostics: RuntimeDiagnostics,
}

/// Allocation-free control refusal, separate from delivered compiler/host text.
/// The named session/revision remain readable after the scheduling caller drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeSchedulingFailure {
    session: RuntimeSessionId,
    revision: ProjectRevision,
    error: CoordinatorError,
}
impl RuntimeSchedulingFailure {
    pub const fn session(self) -> RuntimeSessionId {
        self.session
    }
    pub const fn revision(self) -> ProjectRevision {
        self.revision
    }
    pub const fn error(self) -> CoordinatorError {
        self.error
    }
}
impl RuntimeFailure {
    pub const fn session(&self) -> RuntimeSessionId {
        self.session
    }
    pub const fn revision(&self) -> ProjectRevision {
        self.revision
    }
    pub fn diagnostics(&self) -> &[RuntimeDiagnostic] {
        self.diagnostics.as_slice()
    }
}

/// Immutable telemetry capture; last refusal explicitly names its own revision.
#[derive(Debug, Clone)]
#[must_use]
pub struct RuntimeObservation {
    owner: RuntimeOwnerIdentity,
    session: RuntimeSessionId,
    ended: bool,
    editing: ProjectRevision,
    queued: Option<ProjectRevision>,
    compiling: Option<ProjectRevision>,
    prepared: Option<ProjectRevision>,
    installing: Option<ProjectRevision>,
    audible: Option<ProjectRevision>,
    audible_sequence: Option<CompilationSequence>,
    scheduling_deferred: bool,
    scheduling_failure: Option<RevisionOrdinal>,
    last_failure: Option<Arc<RuntimeFailure>>,
}
impl RuntimeObservation {
    pub(in crate::authoring) fn has_runtime_claims(&self) -> bool {
        self.compiling.is_some()
            || self.prepared.is_some()
            || self.installing.is_some()
            || self.audible.is_some()
    }
    pub const fn owner_identity(&self) -> &RuntimeOwnerIdentity {
        &self.owner
    }
    /// Host-confirmed work, never queued/prepared/installing work. This is not
    /// proof of rendering or a PCM source. Combine with owner identity and
    /// session; revision alone can be recompiled.
    pub const fn audible_sequence(&self) -> Option<CompilationSequence> {
        self.audible_sequence
    }
    pub const fn scheduling_deferred(&self) -> bool {
        self.scheduling_deferred
    }
    /// Last control-side scheduling failure, cleared by successful enqueue or a
    /// new session. Compiler/host refusals retain their separately charged text.
    pub const fn scheduling_failure(&self) -> Option<RuntimeSchedulingFailure> {
        match self.scheduling_failure {
            Some(ordinal) => Some(RuntimeSchedulingFailure {
                session: self.session,
                revision: self.editing.with_ordinal(ordinal),
                error: CoordinatorError::CounterExhausted,
            }),
            None => None,
        }
    }
    pub const fn session(&self) -> RuntimeSessionId {
        self.session
    }
    pub const fn is_ended(&self) -> bool {
        self.ended
    }
    pub const fn editing(&self) -> ProjectRevision {
        self.editing
    }
    pub const fn queued(&self) -> Option<ProjectRevision> {
        self.queued
    }
    pub const fn compiling(&self) -> Option<ProjectRevision> {
        self.compiling
    }
    pub const fn prepared(&self) -> Option<ProjectRevision> {
        self.prepared
    }
    pub const fn installing(&self) -> Option<ProjectRevision> {
        self.installing
    }
    pub const fn audible(&self) -> Option<ProjectRevision> {
        self.audible
    }
    pub fn last_failure(&self) -> Option<&RuntimeFailure> {
        self.last_failure.as_deref()
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum CoordinatorError {
    #[error("snapshot belongs to another canonical open lifetime")]
    ForeignLifetime,
    #[error("snapshot predates the current editing revision")]
    StaleSnapshot,
    #[error("the runtime session has ended")]
    SessionEnded,
    #[error("the current runtime session has not ended")]
    SessionStillActive,
    #[error("the checked runtime session or compilation counter is exhausted")]
    CounterExhausted,
    #[error("another compilation is in flight")]
    CompilationInFlight,
    #[error("another activation is waiting for host acknowledgement")]
    ActivationInFlight,
    #[error("ticket does not belong to the current coordinator/session/work item")]
    ForeignTicket,
    #[error("a runtime refusal must retain at least one nonempty diagnostic")]
    EmptyDiagnostic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Work {
    sequence: CompilationSequence,
    revision: ProjectRevision,
    impact: CompileImpact,
}

/// Exclusive cold compilation claim with its exact immutable assets/document.
#[derive(Debug)]
#[must_use]
pub struct CompilationTicket {
    owner: Arc<()>,
    session: RuntimeSessionId,
    work: Work,
    snapshot: ProjectSnapshot,
}
impl CompilationTicket {
    pub fn is_owned_by(&self, identity: &RuntimeOwnerIdentity) -> bool {
        Arc::ptr_eq(&self.owner, &identity.0)
    }
    pub fn owner_identity(&self) -> RuntimeOwnerIdentity {
        RuntimeOwnerIdentity(Arc::clone(&self.owner))
    }
    pub const fn session(&self) -> RuntimeSessionId {
        self.session
    }
    pub const fn sequence(&self) -> CompilationSequence {
        self.work.sequence
    }
    pub fn snapshot(&self) -> &ProjectSnapshot {
        &self.snapshot
    }
    pub const fn compile_impact(&self) -> CompileImpact {
        self.work.impact
    }
}

struct Prepared<P> {
    work: Work,
    plan: P,
}

/// A compile result can be superseded without becoming a host installation.
#[derive(Debug)]
#[must_use]
pub enum CompilationCompletion<P> {
    Prepared,
    Failed,
    Superseded(Result<P, RuntimeDiagnostics>),
}

/// Host-only acknowledgement capability. It is neither cloneable nor decoded
/// from frontend input. The host pairs it with its actual transfer identity.
#[derive(Debug)]
#[must_use]
pub struct ActivationToken {
    owner: Arc<()>,
    session: RuntimeSessionId,
    work: Work,
}
impl ActivationToken {
    pub const fn session(&self) -> RuntimeSessionId {
        self.session
    }
    pub const fn revision(&self) -> ProjectRevision {
        self.work.revision
    }
    pub const fn sequence(&self) -> CompilationSequence {
        self.work.sequence
    }
}
#[derive(Debug)]
#[must_use]
pub struct ActivationRequest<P> {
    token: ActivationToken,
    plan: P,
}
impl<P> ActivationRequest<P> {
    pub const fn program(&self) -> &P {
        &self.plan
    }
    pub fn token(&self) -> &ActivationToken {
        &self.token
    }
    /// Move the candidate into the host's owning preparation/transfer protocol.
    /// Keep the token until actual acknowledgement or explicit host refusal.
    pub fn into_parts(self) -> (P, ActivationToken) {
        (self.plan, self.token)
    }
}

/// A checked coordinator confirmation delivered only through the managed owner.
/// It records host acknowledgement, not independently verified native rendering.
#[derive(Debug)]
#[must_use]
pub struct ConfirmedActivation {
    owner: RuntimeOwnerIdentity,
    session: RuntimeSessionId,
    work: Work,
}
impl ConfirmedActivation {
    pub const fn owner_identity(&self) -> &RuntimeOwnerIdentity {
        &self.owner
    }
    pub const fn session(&self) -> RuntimeSessionId {
        self.session
    }
    pub const fn sequence(&self) -> CompilationSequence {
        self.work.sequence
    }
    pub const fn revision(&self) -> ProjectRevision {
        self.work.revision
    }
    pub fn matches(&self, observation: &RuntimeObservation) -> bool {
        !observation.ended
            && self.owner == observation.owner
            && self.session == observation.session
            && Some(self.work.sequence) == observation.audible_sequence
            && Some(self.work.revision) == observation.audible
    }
}

/// Borrowed actual queued compilation input, never the latest editing snapshot.
#[must_use]
pub struct RuntimeCompilationInput<'a> {
    owner: &'a Arc<()>,
    session: RuntimeSessionId,
    work: &'a Work,
    snapshot: &'a ProjectSnapshot,
}
impl RuntimeCompilationInput<'_> {
    pub fn is_owned_by(&self, identity: &RuntimeOwnerIdentity) -> bool {
        Arc::ptr_eq(self.owner, &identity.0)
    }
    pub fn owner_identity(&self) -> RuntimeOwnerIdentity {
        RuntimeOwnerIdentity(Arc::clone(self.owner))
    }
    pub const fn session(&self) -> RuntimeSessionId {
        self.session
    }
    pub const fn snapshot(&self) -> &ProjectSnapshot {
        self.snapshot
    }
    pub const fn sequence(&self) -> CompilationSequence {
        self.work.sequence
    }
    pub const fn compile_impact(&self) -> CompileImpact {
        self.work.impact
    }
}
/// Borrowed prepared program for storage preflight before taking its token.
#[must_use]
pub struct RuntimePreparedInput<'a, P> {
    work: &'a Work,
    program: &'a P,
}
impl<P> RuntimePreparedInput<'_, P> {
    pub const fn program(&self) -> &P {
        self.program
    }
    pub const fn sequence(&self) -> CompilationSequence {
        self.work.sequence
    }
    pub const fn revision(&self) -> ProjectRevision {
        self.work.revision
    }
}

/// At most one queued snapshot, one compiler claim, one prepared candidate and
/// one host transfer. Arbitrarily many edits coalesce into the newest request.
/// There is no worker, progress/job API, or callback mutation in this tracker.
#[must_use]
pub struct CompilationCoordinator<P> {
    owner: Arc<()>,
    session: RuntimeSessionId,
    ended: bool,
    editing: ProjectSnapshot,
    last_sequence: CompilationSequence,
    wanted: Option<Work>,
    required_impact: CompileImpact,
    queued: Option<(Work, ProjectSnapshot)>,
    compiling: Option<Work>,
    prepared: Option<Prepared<P>>,
    installing: Option<Work>,
    audible: Option<Work>,
    last_failure: Option<Arc<RuntimeFailure>>,
    // Only counter exhaustion is recorded here. Session/open identity never
    // changes without clearing this field, so its captured ordinal is sufficient.
    scheduling_failure: Option<RevisionOrdinal>,
}
impl<P> CompilationCoordinator<P> {
    #[cfg(test)]
    pub(super) fn exhaust_request_counter_for_test(&mut self) {
        self.last_sequence = CompilationSequence(u64::MAX);
    }
    pub fn new(snapshot: ProjectSnapshot) -> Self {
        let session = RuntimeSessionId {
            instance: snapshot.revision().instance(),
            ordinal: RuntimeSessionOrdinal(1),
        };
        let work = Work {
            sequence: CompilationSequence(1),
            revision: snapshot.revision(),
            impact: CompileImpact::Plan,
        };
        Self {
            owner: Arc::new(()),
            session,
            ended: false,
            editing: snapshot.clone(),
            last_sequence: work.sequence,
            wanted: Some(work),
            required_impact: CompileImpact::Plan,
            queued: Some((work, snapshot)),
            compiling: None,
            prepared: None,
            installing: None,
            audible: None,
            last_failure: None,
            scheduling_failure: None,
        }
    }
    pub fn observation(&self) -> RuntimeObservation {
        RuntimeObservation {
            owner: RuntimeOwnerIdentity(Arc::clone(&self.owner)),
            session: self.session,
            ended: self.ended,
            editing: self.editing.revision(),
            queued: self.queued.as_ref().map(|(work, _)| work.revision),
            compiling: self.compiling.map(|work| work.revision),
            prepared: self
                .prepared
                .as_ref()
                .map(|prepared| prepared.work.revision),
            installing: self.installing.map(|work| work.revision),
            audible: self.audible.map(|work| work.revision),
            audible_sequence: self.audible.map(|work| work.sequence),
            scheduling_deferred: !self.ended
                && self.required_impact != CompileImpact::None
                && self.wanted.is_none(),
            last_failure: self.last_failure.clone(),
            scheduling_failure: self.scheduling_failure,
        }
    }

    /// Infallible observation of an actual same-owner canonical publication.
    /// This path cannot mint counters, allocate or drop a user plan. Stale
    /// prepared plans stay owned until a later cold scheduling/activation call.
    pub(super) fn observe_committed(&mut self, snapshot: ProjectSnapshot, impact: CompileImpact) {
        self.required_impact = self.required_impact.max(impact);
        if impact != CompileImpact::None
            && self.wanted.is_some_and(|work| {
                work.revision != snapshot.revision() || work.impact < self.required_impact
            })
        {
            self.wanted = None;
            self.queued = None;
        }
        self.editing = snapshot;
    }

    /// Publish editing telemetry after the canonical commit, then schedule cold
    /// work. Counter refusal still retains that committed editing revision and
    /// the same instance's old audible plan; it cannot roll back authoring.
    pub fn request(
        &mut self,
        snapshot: ProjectSnapshot,
        impact: CompileImpact,
    ) -> Result<(), CoordinatorError> {
        if !self.editing.shares_lifetime(&snapshot) {
            return Err(CoordinatorError::ForeignLifetime);
        }
        if snapshot.revision().ordinal() < self.editing.revision().ordinal() {
            return Err(CoordinatorError::StaleSnapshot);
        }
        self.observe_committed(snapshot.clone(), impact);
        // A retired runtime does not stop canonical editing. Its next session
        // starts from this latest capture instead of resurrecting old content.
        if self.ended {
            return Ok(());
        }
        let required = self.required_impact;
        if required == CompileImpact::None {
            return Ok(());
        }
        // Editor-only revisions carry the same runtime intent as the pending
        // work. Keep its original revision and failure/activation attribution;
        // repeated view edits must not starve it or implicitly retry a failure.
        if impact == CompileImpact::None && self.wanted.is_some() {
            return Ok(());
        }
        let existing = self.wanted.filter(|work| work.impact >= required);
        if let Some(work) = existing
            && (self.compiling == Some(work)
                || self
                    .queued
                    .as_ref()
                    .is_some_and(|(queued, _)| *queued == work)
                || self
                    .prepared
                    .as_ref()
                    .is_some_and(|prepared| prepared.work == work)
                || self.installing == Some(work))
        {
            return Ok(());
        }
        self.prepared = None; // cold candidate disposal, never a live-plan drop
        let Some(sequence) = self.last_sequence.0.checked_add(1).map(CompilationSequence) else {
            self.queued = None;
            self.wanted = None;
            self.scheduling_failure = Some(snapshot.revision().ordinal());
            return Err(CoordinatorError::CounterExhausted);
        };
        let work = Work {
            sequence,
            revision: snapshot.revision(),
            impact: required,
        };
        self.last_sequence = sequence;
        self.required_impact = required;
        self.wanted = Some(work);
        self.queued = Some((work, snapshot));
        self.scheduling_failure = None;
        Ok(())
    }
    /// Recover a dropped publication scheduling handoff without another edit.
    /// Existing compilation, installation or failure remains explicitly named.
    pub fn resume_scheduling(&mut self) -> Result<(), CoordinatorError> {
        if self.wanted.is_none() && self.required_impact != CompileImpact::None {
            self.request(self.editing.clone(), CompileImpact::None)?;
        }
        Ok(())
    }
    /// Cold stop admission drops only programs that have not entered a host
    /// transfer. Installing tokens and audible truth remain until collection.
    pub(in crate::authoring) fn cancel_queued_for_runtime_end(&mut self) {
        self.queued = None;
        self.prepared = None;
        self.wanted = None;
        self.required_impact = CompileImpact::Plan;
    }
    pub(in crate::authoring) fn queued_runtime_input(
        &self,
    ) -> Result<Option<RuntimeCompilationInput<'_>>, CoordinatorError> {
        self.check_live()?;
        if self.compiling.is_some() {
            return Err(CoordinatorError::CompilationInFlight);
        }
        Ok(self
            .queued
            .as_ref()
            .map(|(work, snapshot)| RuntimeCompilationInput {
                owner: &self.owner,
                session: self.session,
                work,
                snapshot,
            }))
    }
    pub(in crate::authoring) fn discard_stale_runtime_prepared(
        &mut self,
    ) -> Result<(), CoordinatorError> {
        self.check_live()?;
        if self.installing.is_some() {
            return Err(CoordinatorError::ActivationInFlight);
        }
        if self
            .prepared
            .as_ref()
            .is_some_and(|p| self.wanted != Some(p.work))
        {
            self.prepared = None;
        }
        Ok(())
    }
    pub(in crate::authoring) fn prepared_runtime_input(
        &self,
    ) -> Result<Option<RuntimePreparedInput<'_, P>>, CoordinatorError> {
        self.check_live()?;
        if self.installing.is_some() {
            return Err(CoordinatorError::ActivationInFlight);
        }
        Ok(self
            .prepared
            .as_ref()
            .filter(|p| self.wanted == Some(p.work))
            .map(|p| RuntimePreparedInput {
                work: &p.work,
                program: &p.plan,
            }))
    }
    pub fn begin_compilation(&mut self) -> Result<Option<CompilationTicket>, CoordinatorError> {
        self.check_live()?;
        if self.compiling.is_some() {
            return Err(CoordinatorError::CompilationInFlight);
        }
        let Some((work, snapshot)) = self.queued.take() else {
            return Ok(None);
        };
        self.compiling = Some(work);
        Ok(Some(CompilationTicket {
            owner: self.owner.clone(),
            session: self.session,
            work,
            snapshot,
        }))
    }
    /// Results for superseded requests are returned for cold disposal. Invalid
    /// or ended tickets refuse; their uninstalled outcome is also dropped cold.
    pub fn finish_compilation(
        &mut self,
        ticket: CompilationTicket,
        outcome: Result<P, RuntimeDiagnostics>,
    ) -> Result<CompilationCompletion<P>, CoordinatorError> {
        self.check_live()?;
        self.check_ticket(&ticket.owner, ticket.session)?;
        if self.compiling != Some(ticket.work) {
            return Err(CoordinatorError::ForeignTicket);
        }
        self.compiling = None;
        if self.wanted != Some(ticket.work) {
            return Ok(CompilationCompletion::Superseded(outcome));
        }
        match outcome {
            Ok(plan) => {
                self.prepared = Some(Prepared {
                    work: ticket.work,
                    plan,
                });
                Ok(CompilationCompletion::Prepared)
            }
            Err(diagnostics) => {
                self.record_failure(ticket.work.revision, diagnostics);
                Ok(CompilationCompletion::Failed)
            }
        }
    }
    pub fn take_activation(&mut self) -> Result<Option<ActivationRequest<P>>, CoordinatorError> {
        self.discard_stale_runtime_prepared()?;
        let Some(prepared) = self.prepared.take() else {
            return Ok(None);
        };
        self.installing = Some(prepared.work);
        Ok(Some(ActivationRequest {
            token: ActivationToken {
                owner: self.owner.clone(),
                session: self.session,
                work: prepared.work,
            },
            plan: prepared.plan,
        }))
    }
    /// The host calls this after the actual callback/renderer acknowledgement,
    /// including any transition/fade completion required by its existing owner.
    pub fn confirm_activation(&mut self, token: ActivationToken) -> Result<(), CoordinatorError> {
        self.check_activation(&token)?;
        self.installing = None;
        self.audible = Some(token.work);
        if self.wanted == Some(token.work) {
            self.required_impact = CompileImpact::None;
        }
        Ok(())
    }
    pub(in crate::authoring) fn confirm_bound_activation(
        &mut self,
        token: ActivationToken,
    ) -> Result<ConfirmedActivation, CoordinatorError> {
        let work = token.work;
        let session = token.session;
        self.confirm_activation(token)?;
        Ok(ConfirmedActivation {
            owner: RuntimeOwnerIdentity(Arc::clone(&self.owner)),
            session,
            work,
        })
    }
    /// Observe a later native failure through the same opaque confirmation.
    /// Managed hosts compile complete programs even for Controls requests, so
    /// newer queued/prepared/installing work remains a possible recovery plan.
    pub(in crate::authoring) fn observe_unavailable(
        &mut self,
        notice: ConfirmedActivation,
        diagnostics: RuntimeDiagnostics,
    ) -> Result<RuntimeUnavailabilityDisposition, CoordinatorError> {
        self.check_ticket(&notice.owner.0, notice.session)?;
        if self.ended || self.audible != Some(notice.work) {
            return Ok(RuntimeUnavailabilityDisposition::IgnoredStale);
        }
        validate_diagnostics(diagnostics.as_slice())?;
        self.audible = None;
        self.required_impact = CompileImpact::Plan;
        if self.wanted == Some(notice.work) {
            self.wanted = None;
        }
        self.record_failure(notice.work.revision, diagnostics);
        Ok(RuntimeUnavailabilityDisposition::Observed)
    }
    /// Physical adoption invalidated the old sound. Unlike a pre-adoption
    /// refusal, this clears the audible claim and requires a full new plan.
    pub fn reject_adopted_activation(
        &mut self,
        token: ActivationToken,
        diagnostics: RuntimeDiagnostics,
    ) -> Result<(), CoordinatorError> {
        self.check_activation(&token)?;
        validate_diagnostics(diagnostics.as_slice())?;
        self.installing = None;
        self.audible = None;
        self.required_impact = CompileImpact::Plan;
        if self
            .wanted
            .is_some_and(|work| work == token.work || work.impact < CompileImpact::Plan)
        {
            self.wanted = None;
            self.queued = None;
            self.prepared = None;
        }
        self.record_failure(token.work.revision, diagnostics);
        Ok(())
    }
    /// Host admission or delivery failure never clears the old audible revision.
    pub fn refuse_activation(
        &mut self,
        token: ActivationToken,
        diagnostics: RuntimeDiagnostics,
    ) -> Result<(), CoordinatorError> {
        self.check_activation(&token)?;
        self.installing = None;
        self.record_failure(token.work.revision, diagnostics);
        Ok(())
    }
    /// Observe completed host retirement; this is not an audio stop command.
    pub fn observe_session_ended(&mut self) -> Result<(), CoordinatorError> {
        self.check_live()?;
        self.ended = true;
        self.queued = None;
        self.compiling = None;
        self.prepared = None;
        self.installing = None;
        self.audible = None;
        self.wanted = None;
        Ok(())
    }
    /// Restart only after completed retirement, preserving checked session and
    /// request counters and requiring a fresh plan before anything is audible.
    pub fn begin_session(&mut self) -> Result<RuntimeSessionId, CoordinatorError> {
        if !self.ended {
            return Err(CoordinatorError::SessionStillActive);
        }
        let ordinal = self
            .session
            .ordinal
            .0
            .checked_add(1)
            .map(RuntimeSessionOrdinal)
            .ok_or(CoordinatorError::CounterExhausted)?;
        let sequence = self
            .last_sequence
            .0
            .checked_add(1)
            .map(CompilationSequence)
            .ok_or(CoordinatorError::CounterExhausted)?;
        self.session = RuntimeSessionId {
            instance: self.editing.revision().instance(),
            ordinal,
        };
        self.last_sequence = sequence;
        self.ended = false;
        self.required_impact = CompileImpact::Plan;
        let work = Work {
            sequence,
            revision: self.editing.revision(),
            impact: CompileImpact::Plan,
        };
        self.wanted = Some(work);
        self.queued = Some((work, self.editing.clone()));
        self.last_failure = None;
        self.scheduling_failure = None;
        Ok(self.session)
    }
    fn check_live(&self) -> Result<(), CoordinatorError> {
        if self.ended {
            Err(CoordinatorError::SessionEnded)
        } else {
            Ok(())
        }
    }
    fn check_ticket(
        &self,
        owner: &Arc<()>,
        session: RuntimeSessionId,
    ) -> Result<(), CoordinatorError> {
        if !Arc::ptr_eq(owner, &self.owner) || session != self.session {
            Err(CoordinatorError::ForeignTicket)
        } else {
            Ok(())
        }
    }
    fn check_activation(&self, token: &ActivationToken) -> Result<(), CoordinatorError> {
        self.check_live()?;
        self.check_ticket(&token.owner, token.session)?;
        if self.installing != Some(token.work) {
            Err(CoordinatorError::ForeignTicket)
        } else {
            Ok(())
        }
    }
    fn record_failure(&mut self, revision: ProjectRevision, diagnostics: RuntimeDiagnostics) {
        self.last_failure = Some(Arc::new(RuntimeFailure {
            session: self.session,
            revision,
            diagnostics,
        }));
    }
}
fn validate_diagnostics(diagnostics: &[RuntimeDiagnostic]) -> Result<(), CoordinatorError> {
    if diagnostics.is_empty()
        || diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.trim().is_empty())
    {
        Err(CoordinatorError::EmptyDiagnostic)
    } else {
        Ok(())
    }
}
