//! Bounded serial registry; no callback owns this cold service.
use super::{backend::*, context::RecordingContext, types::*};
use crate::authoring::{
    application::{ApplicationOperationResult, ApplicationRead, ApplicationService},
    compilation::{CoordinatorError, RuntimeObservation},
    operations::{
        AtomicEdit, OperationDiagnostic, OperationEffect, OperationId, OperationResult,
        PreparedOperation,
    },
    revision::ExpectedRevision,
};
use std::sync::Arc;
pub(in crate::authoring::recording) mod project;
pub use project::*;

#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct ResultBinding {
    pub(super) attempt: AttemptCapability,
    pub(super) operation: OperationId,
}
impl ResultBinding {
    pub fn attempt(&self) -> &AttemptCapability {
        &self.attempt
    }
    pub const fn operation(&self) -> OperationId {
        self.operation
    }
}
#[derive(Debug, Clone, Copy)]
pub struct CurrentQuality<Q> {
    pub version: QualityVersion,
    pub observation: BackendObservation<Q>,
}
pub struct CaptureListing<'a, B: CaptureBackend> {
    pub capture: CaptureCapability,
    pub attempt: AttemptCapability,
    pub arm: &'a B::Context,
    pub status: RetainedStatus,
    pub quality: CurrentQuality<B::Quality>,
    pub admission_refused: bool,
    pub result_binding: Option<ResultBinding>,
    pub quality_observation_failure: Option<&'a OperationDiagnostic>,
}
pub struct CommitReply<'a, B: CaptureBackend> {
    pub binding: ResultBinding,
    pub historical: &'a OperationResult,
    pub quality: CurrentQuality<B::Quality>,
    pub projection: Option<&'a <B::Context as RecordingContext>::Projection>,
    pub original_tempo_differs: bool,
    pub scheduling_failure: Option<&'a CoordinatorError>,
    pub runtime: RuntimeObservation,
    /// If present, `quality` is the last successful observation. Historical
    /// results remain readable and independently acknowledgeable.
    pub quality_observation_failure: Option<&'a OperationDiagnostic>,
}
struct Row<B: CaptureBackend> {
    origin: crate::authoring::operations::OperationOrigin,
    arm: B::Context,
    take: B::Take,
    charge: u64,
    observation: BackendObservation<B::Quality>,
    observation_failure: Option<OperationDiagnostic>,
    version: QualityVersion,
    quality_ack: Option<QualityVersion>,
    attempt: AttemptCapability,
    draft: Option<<B::Context as RecordingContext>::Draft>,
    prepared: Option<PreparedOperation>,
    prepared_quality: Option<QualityVersion>,
    result: Option<OperationResult>,
    result_ack: bool,
    transition: Option<ResultBinding>,
    projection: Option<<B::Context as RecordingContext>::Projection>,
    tempo_differs: bool,
    admission_refused: bool,
    scheduling_failure: Option<CoordinatorError>,
}
struct Slot<B: CaptureBackend> {
    generation: u64,
    row: Option<Row<B>>,
    disposed: Option<DisposalIdentity>,
}
#[must_use]
pub struct RecordingOwner<P, B: CaptureBackend> {
    application: ApplicationService<P>,
    backend: B,
    owner: Arc<()>,
    limits: RecordingLimits,
    slots: Vec<Slot<B>>,
    last_generation: u64,
    charged: u64,
}
#[derive(thiserror::Error)]
#[error("recording owner preparation refused: {reason}")]
pub struct RecordingBuildError<P, B: CaptureBackend> {
    pub reason: RecordingError,
    pub application: ApplicationService<P>,
    pub backend: B,
}
impl<P, B: CaptureBackend> std::fmt::Debug for RecordingBuildError<P, B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordingBuildError")
            .field("reason", &self.reason)
            .finish_non_exhaustive()
    }
}
pub enum RecordingClose<P, B: CaptureBackend> {
    Closed {
        application: ApplicationService<P>,
        backend: B,
    },
    Retained(RecordingOwner<P, B>),
}
pub(in crate::authoring) enum RecordingRelease<P, B: CaptureBackend> {
    Closed {
        application: ApplicationService<P>,
        backend: B,
    },
    Retained {
        owner: RecordingOwner<P, B>,
        reason: RecordingError,
    },
}
impl<P, B: CaptureBackend> RecordingOwner<P, B> {
    /// Failure returns both owners; it cannot silently destroy existing custody.
    pub fn new(
        application: ApplicationService<P>,
        mut backend: B,
        limits: RecordingLimits,
    ) -> Result<Self, Box<RecordingBuildError<P, B>>> {
        let current = application.read();
        if backend.managed_runtime() && current.runtime().has_runtime_claims() {
            return Err(Box::new(RecordingBuildError {
                reason: RecordingError::Intent(
                    "managed construction requires an idle or ended coordinator",
                ),
                application,
                backend,
            }));
        }
        if let Err(error) = backend.preflight_runtime_bind(&current) {
            return Err(Box::new(RecordingBuildError {
                reason: error.into(),
                application,
                backend,
            }));
        }
        let bytes = limits
            .rows
            .get()
            .checked_mul(size_of::<Slot<B>>())
            .and_then(|n| n.checked_add(size_of::<Self>()))
            // The private owner Arc<()> has no payload, only two counters.
            .and_then(|n| n.checked_add(size_of::<[std::sync::atomic::AtomicUsize; 2]>()))
            .and_then(|n| u64::try_from(n).ok())
            .and_then(|n| n.checked_add(backend.base_bytes().as_u64()));
        let invalid = if backend.retained_count().get() != 0 || backend.has_active_capture() {
            Some(RecordingError::Unresolved)
        } else if limits.rows.get() == 0
            || limits.receipt_bytes.as_u64() < 2048
            || bytes.is_none_or(|n| n > limits.total_bytes.as_u64())
        {
            Some(RecordingError::Capacity(
                "registry or minimum refusal receipt storage",
            ))
        } else {
            None
        };
        if let Some(reason) = invalid {
            return Err(Box::new(RecordingBuildError {
                reason,
                application,
                backend,
            }));
        }
        let mut slots = Vec::new();
        if slots.try_reserve_exact(limits.rows.get()).is_err() {
            return Err(Box::new(RecordingBuildError {
                reason: RecordingError::Capacity("registry allocation"),
                application,
                backend,
            }));
        }
        if slots.capacity() != limits.rows.get() {
            return Err(Box::new(RecordingBuildError {
                reason: RecordingError::Capacity("unexpected granted registry capacity"),
                application,
                backend,
            }));
        }
        slots.resize_with(limits.rows.get(), || Slot {
            generation: 0,
            row: None,
            disposed: None,
        });
        backend.bind_runtime(&application.read());
        Ok(Self {
            application,
            backend,
            owner: Arc::new(()),
            limits,
            slots,
            last_generation: 0,
            charged: bytes.unwrap_or(0),
        })
    }
    pub fn read(&self) -> ApplicationRead {
        self.application.read()
    }
    pub fn history(&self) -> &[crate::authoring::operations::CommittedChange] {
        self.application.history()
    }
    pub fn edit(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<ApplicationOperationResult, RecordingError> {
        Ok(self.application.execute(expected, edit)?)
    }
    pub fn edit_with_origin(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
        origin: crate::authoring::operations::OperationOrigin,
    ) -> Result<ApplicationOperationResult, RecordingError> {
        Ok(self
            .application
            .execute_with_origin(expected, edit, origin)?)
    }
    pub fn charged_bytes(&self) -> RecordingBytes {
        RecordingBytes::new(self.charged)
    }
    pub fn arm(
        &mut self,
        context: B::Context,
        input: B::ArmInput,
    ) -> Result<AttemptCapability, RecordingError> {
        self.arm_with_origin(
            context,
            input,
            crate::authoring::operations::OperationOrigin::Local,
        )
    }
    /// Capture request attribution before delayed preparation or retry can occur.
    pub fn arm_with_origin(
        &mut self,
        context: B::Context,
        input: B::ArmInput,
        origin: crate::authoring::operations::OperationOrigin,
    ) -> Result<AttemptCapability, RecordingError> {
        context.validate_arm()?;
        let current = self.application.read();
        if !current.snapshot().shares_lifetime(context.base())
            || current.snapshot().revision() != context.base().revision()
        {
            return Err(RecordingError::Intent(
                "arm base is not the actual current capture",
            ));
        }
        let index = self
            .slots
            .iter()
            .position(|slot| slot.row.is_none())
            .ok_or(RecordingError::Capacity("retained capture rows"))?;
        let generation = self
            .last_generation
            .checked_add(1)
            .ok_or(RecordingError::CounterExhausted)?;
        let pins = context
            .arm_retained_bytes()?
            .as_u64()
            .checked_add(context.first_draft_retained_bytes()?.as_u64())
            .ok_or(RecordingError::Capacity(
                "arm and first-draft retention arithmetic",
            ))?;
        if pins > self.limits.pinned_bytes.as_u64() {
            return Err(RecordingError::Capacity("arm and first-draft retention"));
        }
        let prepared = self.backend.prepare_arm(&context, &current, input)?;
        let charge = self
            .backend
            .arm_bytes(&prepared)
            .as_u64()
            .checked_add(self.limits.projection_bytes.as_u64())
            .and_then(|n| n.checked_add(self.limits.receipt_bytes.as_u64()))
            .and_then(|n| n.checked_add(self.limits.pinned_bytes.as_u64()))
            .and_then(|n| n.checked_add(self.limits.preparation_bytes.as_u64()))
            .ok_or(RecordingError::Capacity("capture accounting overflow"))?;
        let charged = self
            .charged
            .checked_add(charge)
            .filter(|n| *n <= self.limits.total_bytes.as_u64())
            .ok_or(RecordingError::Capacity("aggregate capture bytes"))?;
        let capture = CaptureCapability {
            owner: Arc::clone(&self.owner),
            generation,
        };
        let attempt = AttemptCapability {
            capture,
            ordinal: 1,
        };
        let take = self.backend.arm(prepared)?;
        // Everything after accepted arm is movement into already allocated storage.
        self.slots[index] = Slot {
            generation,
            disposed: None,
            row: Some(Row {
                origin,
                arm: context,
                take,
                charge,
                observation: BackendObservation {
                    state: CaptureState::ArmedOrActive,
                    quality: None,
                    sources_quiescent: false,
                    saturated: false,
                },
                version: QualityVersion {
                    ordinal: 1,
                    saturated: false,
                },
                observation_failure: None,
                quality_ack: None,
                attempt: attempt.clone(),
                draft: None,
                prepared: None,
                prepared_quality: None,
                result: None,
                result_ack: false,
                transition: None,
                projection: None,
                tempo_differs: false,
                admission_refused: false,
                scheduling_failure: None,
            }),
        };
        self.last_generation = generation;
        self.charged = charged;
        Ok(attempt)
    }
    pub fn input(
        &mut self,
        capture: &CaptureCapability,
        input: B::Input,
    ) -> Result<B::InputReceipt, RecordingError> {
        let index = self.index(capture)?;
        let take = self.row(index)?.take;
        let receipt = self.backend.consume(take, input)?;
        // The source change already happened. Observation is a separate read;
        // its failure must not discard this receipt and invite duplicate input.
        Ok(receipt)
    }
    /// Authorized in-process enumeration recovers lost Arm responses and capabilities.
    /// It only borrows payload/context; no extra take or snapshot is admitted.
    pub fn enumerate(&mut self) -> Result<Vec<CaptureListing<'_, B>>, RecordingError> {
        for index in 0..self.slots.len() {
            if self.slots[index].row.is_some() {
                self.refresh_for_reply(index)?;
            }
        }
        Ok(self
            .slots
            .iter()
            .filter_map(|slot| slot.row.as_ref())
            .map(|row| CaptureListing {
                capture: row.attempt.capture.clone(),
                attempt: row.attempt.clone(),
                arm: &row.arm,
                status: status(row),
                quality: quality(row),
                admission_refused: row.admission_refused,
                result_binding: row.result.as_ref().map(|result| ResultBinding {
                    attempt: row.attempt.clone(),
                    operation: result.id(),
                }),
                quality_observation_failure: row.observation_failure.as_ref(),
            })
            .collect())
    }
    pub fn current_attempt(
        &self,
        capture: &CaptureCapability,
    ) -> Result<AttemptCapability, RecordingError> {
        Ok(self.row(self.index(capture)?)?.attempt.clone())
    }
    /// Perform a bounded off-thread preview projection of a sealed, complete, quiescent take
    /// (e.g., for pass selection and carry-out inspection).
    ///
    /// Calls `refresh` to verify current backend quality/quiescence (which may advance
    /// `QualityVersion` if backend quality changed) and `backend.project` bounded by
    /// `self.limits.projection_bytes`, without advancing attempt custody or modifying
    /// `row.projection`. Commit still re-verifies quality and projects under
    /// `prepare_commit` / `publish_commit`.
    pub fn project_for_preview(
        &mut self,
        capture: &CaptureCapability,
    ) -> Result<<B::Context as RecordingContext>::Projection, RecordingError> {
        let index = self.index(capture)?;
        self.refresh(index)?;
        if self.backend.has_active_capture() {
            return Err(RecordingError::ActiveCapture);
        }
        let row = self.row(index)?;
        if row.prepared.is_some() {
            return Err(RecordingError::Busy);
        }
        if row
            .result
            .as_ref()
            .is_some_and(|result| result.effect() != OperationEffect::None)
        {
            return Err(RecordingError::Intent("successful capture is terminal"));
        }
        if row.observation.state != CaptureState::Complete
            || row.observation.saturated
            || !row.observation.sources_quiescent
        {
            return Err(RecordingError::Unresolved);
        }
        let take = row.take;
        let projection = self.backend.project(take, self.limits)?;
        if B::Context::projection_retained_bytes(&projection)?.as_u64()
            > self.limits.projection_bytes.as_u64()
        {
            return Err(RecordingError::Capacity("preview projection storage"));
        }
        Ok(projection)
    }
    pub fn result_acknowledgement(
        &self,
        binding: &ResultBinding,
    ) -> Result<AcknowledgementStatus, RecordingError> {
        let row = self.row(self.index(binding.attempt.capture())?)?;
        if row.transition.as_ref() == Some(binding) {
            return Ok(AcknowledgementStatus::Acknowledged);
        }
        if row.attempt != binding.attempt {
            return Ok(AcknowledgementStatus::Expired);
        }
        if row.result.as_ref().map(OperationResult::id) != Some(binding.operation) {
            return Err(RecordingError::Acknowledgement);
        }
        Ok(if row.result_ack {
            AcknowledgementStatus::Acknowledged
        } else {
            AcknowledgementStatus::NotAcknowledged
        })
    }
    pub fn acknowledge_result(
        &mut self,
        binding: &ResultBinding,
    ) -> Result<AcknowledgementStatus, RecordingError> {
        let status = self.result_acknowledgement(binding)?;
        if status == AcknowledgementStatus::Expired {
            return Ok(status);
        }
        let index = self.index(binding.attempt.capture())?;
        let row = self.row_mut(index)?;
        if row.attempt == binding.attempt {
            row.result_ack = true;
        }
        Ok(AcknowledgementStatus::Acknowledged)
    }
    pub fn acknowledge_quality(
        &mut self,
        capture: &CaptureCapability,
        version: QualityVersion,
    ) -> Result<AcknowledgementStatus, RecordingError> {
        let index = self.index(capture)?;
        self.refresh(index)?;
        let row = self.row_mut(index)?;
        if row.version != version {
            return Err(RecordingError::Acknowledgement);
        }
        if (version.saturated || row.observation.saturated) && !row.observation.sources_quiescent {
            return Err(RecordingError::Unresolved);
        }
        row.quality_ack = Some(version);
        Ok(AcknowledgementStatus::Acknowledged)
    }
    pub fn quality_acknowledgement(
        &mut self,
        capture: &CaptureCapability,
        version: QualityVersion,
    ) -> Result<AcknowledgementStatus, RecordingError> {
        let index = self.index(capture)?;
        self.refresh(index)?;
        let row = self.row(index)?;
        Ok(
            if row.quality_ack == Some(version) && row.version == version {
                AcknowledgementStatus::Acknowledged
            } else {
                AcknowledgementStatus::NotAcknowledged
            },
        )
    }
    pub fn install_successor(
        &mut self,
        previous: &ResultBinding,
        next: AttemptCapability,
        draft: <B::Context as RecordingContext>::Draft,
    ) -> Result<AttemptCapability, RecordingError> {
        let index = self.index(previous.attempt.capture())?;
        let row = self.row(index)?;
        if next.capture != previous.attempt.capture
            || next.ordinal
                != previous
                    .attempt
                    .ordinal
                    .checked_add(1)
                    .ok_or(RecordingError::CounterExhausted)?
        {
            return Err(RecordingError::Acknowledgement);
        }
        if row.attempt == next && row.transition.as_ref() == Some(previous) {
            return if row.draft.as_ref() == Some(&draft) {
                Ok(next)
            } else {
                Err(RecordingError::PayloadMismatch)
            };
        }
        if previous.attempt.ordinal < row.attempt.ordinal {
            return Err(RecordingError::Expired);
        }
        if row.attempt != previous.attempt
            || row.result.as_ref().map(OperationResult::id) != Some(previous.operation)
            || !row.result_ack
        {
            return Err(RecordingError::Acknowledgement);
        }
        if row
            .result
            .as_ref()
            .is_none_or(|result| result.effect() != OperationEffect::None)
        {
            return Err(RecordingError::Intent("successful capture is terminal"));
        }
        validate_attempt(row, &draft, false)?;
        draft_pins(row, &draft, self.limits.pinned_bytes)?;
        let row = self.row_mut(index)?;
        row.attempt = next.clone();
        row.transition = Some(previous.clone());
        row.draft = Some(draft);
        row.result = None;
        row.result_ack = false;
        row.prepared = None;
        row.prepared_quality = None;
        row.projection = None;
        row.scheduling_failure = None;
        row.admission_refused = false;
        Ok(next)
    }
    pub fn disposal_status(
        &self,
        identity: &DisposalIdentity,
    ) -> Result<RetainedStatus, RecordingError> {
        let index = self.slot_index(&identity.capture)?;
        let slot = &self.slots[index];
        if slot.disposed.as_ref() == Some(identity) {
            Ok(RetainedStatus::Resolved)
        } else if let Some(row) = &slot.row {
            Ok(status(row))
        } else {
            Err(RecordingError::Expired)
        }
    }
    pub fn dispose(
        &mut self,
        identity: &DisposalIdentity,
    ) -> Result<RetainedStatus, RecordingError> {
        let index = self.slot_index(&identity.capture)?;
        if self.slots[index].disposed.as_ref() == Some(identity) {
            return Ok(RetainedStatus::Resolved);
        }
        self.refresh(index)?;
        let row = self.row(index)?;
        if row.prepared.is_some()
            || row.result.is_some() && !row.result_ack
            || row.quality_ack != Some(row.version)
            || !row.observation.sources_quiescent
            || self.backend.has_active_capture()
        {
            return Err(RecordingError::Unresolved);
        }
        let (take, observation, charge) = (row.take, row.observation, row.charge);
        self.backend.discard(take, observation)?;
        self.slots[index].row = None;
        self.slots[index].disposed = Some(identity.clone());
        self.charged -= charge;
        Ok(RetainedStatus::Resolved)
    }
    pub fn can_close(&self) -> Result<(), RecordingError> {
        let current = self.application.read();
        if (self.backend.managed_runtime() && current.runtime().has_runtime_claims())
            || !self.backend.runtime_release_ready(&current)?
            || self.slots.iter().any(|slot| slot.row.is_some())
            || self.backend.retained_count().get() != 0
            || self.backend.has_active_capture()
        {
            Err(RecordingError::Unresolved)
        } else {
            Ok(())
        }
    }
    /// Fence capture custody before a managed project-lifetime replacement.
    /// Runtime claims themselves are resolved by managed retirement afterwards.
    pub(in crate::authoring) fn preflight_replacement_capture(&self) -> Result<(), RecordingError> {
        if !self.backend.managed_runtime() {
            return Err(RecordingError::Intent(
                "project replacement requires a managed runtime",
            ));
        }
        if self.slots.iter().any(|slot| slot.row.is_some())
            || self.backend.retained_count().get() != 0
            || self.backend.has_active_capture()
        {
            return Err(RecordingError::Unresolved);
        }
        Ok(())
    }
    pub(in crate::authoring) fn preflight_replacement_successor(
        &self,
    ) -> Result<(), RecordingError> {
        self.preflight_replacement_capture()?;
        if self.backend.runtime_ending() {
            return Err(RecordingError::Intent(
                "successor runtime is already ending",
            ));
        }
        Ok(self
            .backend
            .preflight_project_successor(&self.application.read())?)
    }
    /// Supported close returns the unresolved owner rather than dropping custody.
    pub fn close(self) -> RecordingClose<P, B> {
        match self.release_with_reason() {
            RecordingRelease::Closed {
                application,
                backend,
            } => RecordingClose::Closed {
                application,
                backend,
            },
            RecordingRelease::Retained { owner, .. } => RecordingClose::Retained(owner),
        }
    }
    pub(in crate::authoring) fn release_with_reason(self) -> RecordingRelease<P, B> {
        match self.can_close() {
            Ok(()) => RecordingRelease::Closed {
                application: self.application,
                backend: self.backend,
            },
            Err(reason) => RecordingRelease::Retained {
                owner: self,
                reason,
            },
        }
    }
    fn slot_index(&self, capture: &CaptureCapability) -> Result<usize, RecordingError> {
        if !Arc::ptr_eq(&self.owner, &capture.owner) {
            return Err(RecordingError::Expired);
        }
        self.slots
            .iter()
            .position(|slot| slot.generation == capture.generation)
            .ok_or(RecordingError::Expired)
    }
    fn index(&self, capture: &CaptureCapability) -> Result<usize, RecordingError> {
        let index = self.slot_index(capture)?;
        self.row(index)?;
        Ok(index)
    }
    fn row(&self, index: usize) -> Result<&Row<B>, RecordingError> {
        self.slots
            .get(index)
            .and_then(|slot| slot.row.as_ref())
            .ok_or(RecordingError::Expired)
    }
    fn row_mut(&mut self, index: usize) -> Result<&mut Row<B>, RecordingError> {
        self.slots
            .get_mut(index)
            .and_then(|slot| slot.row.as_mut())
            .ok_or(RecordingError::Expired)
    }
    fn refresh(&mut self, index: usize) -> Result<(), RecordingError> {
        let take = self.row(index)?.take;
        match self.backend.observe(take) {
            Ok(observation) => {
                let row = self.row_mut(index)?;
                row.observation_failure = None;
                refresh(row, observation);
                Ok(())
            }
            Err(error) => {
                self.row_mut(index)?.observation_failure =
                    Some(commit::recording_diagnostic(&error.into()));
                Err(RecordingError::ObservationUnavailable)
            }
        }
    }
    fn refresh_for_reply(&mut self, index: usize) -> Result<(), RecordingError> {
        match self.refresh(index) {
            Ok(()) | Err(RecordingError::ObservationUnavailable) => Ok(()),
            Err(error) => Err(error),
        }
    }
}
fn refresh<B: CaptureBackend>(row: &mut Row<B>, observation: BackendObservation<B::Quality>) {
    if row.observation.state != observation.state
        || row.observation.quality != observation.quality
        || row.observation.saturated != observation.saturated
    {
        row.quality_ack = None;
        if let Some(next) = row.version.ordinal.checked_add(1) {
            row.version.ordinal = next;
        } else {
            row.version.saturated = true;
        }
    }
    row.observation = observation;
}
fn quality<B: CaptureBackend>(row: &Row<B>) -> CurrentQuality<B::Quality> {
    CurrentQuality {
        version: row.version,
        observation: row.observation,
    }
}
fn status<B: CaptureBackend>(row: &Row<B>) -> RetainedStatus {
    if row.result.is_some() {
        RetainedStatus::Finished
    } else if row.prepared.is_some() {
        RetainedStatus::Prepared
    } else {
        RetainedStatus::Unattempted
    }
}
fn validate_attempt<B: CaptureBackend>(
    row: &Row<B>,
    draft: &<B::Context as RecordingContext>::Draft,
    first: bool,
) -> Result<(), RecordingError> {
    let base = B::Context::draft_base(draft);
    if !row.arm.base().shares_lifetime(base) {
        return Err(RecordingError::Intent(
            "attempt base belongs to another actual open lifetime",
        ));
    }
    row.arm.validate_draft(draft, first)?;
    if base.document().data().transport != row.arm.base().document().data().transport
        && !B::Context::acknowledges_original_tempo(draft)
    {
        return Err(RecordingError::Intent(
            "CaptureTempoDiffersFromBase requires explicit original-map acknowledgement",
        ));
    }
    B::Context::validate_recovery(draft)
}

fn draft_pins<B: CaptureBackend>(
    row: &Row<B>,
    draft: &<B::Context as RecordingContext>::Draft,
    limit: RecordingBytes,
) -> Result<(), RecordingError> {
    let mut pins = row
        .arm
        .arm_retained_bytes()?
        .as_u64()
        .checked_add(B::Context::draft_retained_bytes(draft)?.as_u64())
        .ok_or(RecordingError::Capacity(
            "arm and draft retention arithmetic",
        ))?;
    if let Some(old) = &row.draft {
        pins = pins
            .checked_add(B::Context::draft_retained_bytes(old)?.as_u64())
            .ok_or(RecordingError::Capacity("successor retention arithmetic"))?;
    }
    if pins > limit.as_u64() {
        return Err(RecordingError::Capacity(
            "retained arm/old/new attempt snapshots and metadata",
        ));
    }
    Ok(())
}
/// Cold editors still need atomic admission and undo while a take is retained.
/// Only lend reservations, never the replaceable application owner itself.
impl<B: CaptureBackend> RecordingOwner<std::convert::Infallible, B> {
    pub fn reserve_edit(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<
        super::super::application::ApplicationReservation<'_, std::convert::Infallible>,
        super::super::operations::OperationAdmissionError,
    > {
        let prepared = self.application.prepare(expected, edit)?;
        Ok(self.application.reserve(prepared))
    }

    pub fn reserve_history(
        &mut self,
        expected: ExpectedRevision,
        direction: super::super::operations::HistoryDirection,
    ) -> Result<
        super::super::application::ApplicationReservation<'_, std::convert::Infallible>,
        super::super::operations::OperationAdmissionError,
    > {
        let prepared = self.application.prepare_history(expected, direction)?;
        Ok(self.application.reserve(prepared))
    }

    pub fn trim_history(
        &mut self,
        count: super::super::operations::HistoryUnitCount,
    ) -> Result<
        super::super::operations::HistoryTrimReport,
        super::super::operations::HistoryControlError,
    > {
        self.application.trim_history(count)
    }
}

#[path = "commit.rs"]
mod commit;

#[path = "runtime.rs"]
mod runtime;

#[cfg(test)]
#[path = "retention_tests.rs"]
mod retention_tests;
