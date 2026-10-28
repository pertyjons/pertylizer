//! Trusted cold backend seam. It grants no authority to reinterpret engine IDs.
use super::types::*;
use crate::{automation::SongTick, notes::NoteVelocity};
use synth_core::MidiNote;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureState {
    ArmedOrActive,
    Complete,
    Partial,
    Interrupted,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendObservation<Q> {
    pub state: CaptureState,
    pub quality: Option<Q>,
    pub sources_quiescent: bool,
    pub saturated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectedRecordedNote {
    pub occurrence: RecordedOccurrence,
    pub start: SongTick,
    pub end: SongTick,
    pub pitch: MidiNote,
    pub velocity: NoteVelocity,
    pub onset_error: NativeFrameError,
    pub release_error: NativeFrameError,
}
#[derive(Debug)]
#[must_use]
pub struct OwnedNoteProjection {
    pub notes: Vec<ProjectedRecordedNote>,
}

/// Implementations own the actual capture publisher and raw payload. This is a
/// trusted in-process adapter contract, not an externally implementable protocol
/// promise. No source mutation may happen behind &self or outside consume/arm.
/// Input must not arm/discard/replace an unregistered take. All storage, including
/// temporary projection views plus their owned conversion, must fit charged
/// reservations. Partial recovery is refused until the backend certifies it.
pub trait NoteCaptureBackend {
    type Take: Copy + Eq + std::fmt::Debug;
    type Quality: Copy + Eq + std::fmt::Debug;
    type ArmInput;
    type PreparedArm;
    type Input;
    type InputReceipt;
    type Reservation<'a>
    where
        Self: 'a;
    /// Fixed backend storage already retained before any arm is admitted.
    fn base_bytes(&self) -> RecordingBytes;
    fn has_active_capture(&self) -> bool;
    fn retained_count(&self) -> usize;
    fn prepare_arm(
        &self,
        context: &ArmContext,
        input: Self::ArmInput,
    ) -> Result<Self::PreparedArm, BackendError>;
    /// Conservative raw/context/native-projection storage entitlement, before arm.
    fn arm_bytes(&self, arm: &Self::PreparedArm) -> RecordingBytes;
    /// Err must not accept a new capture. The owner already reserved its ledger row.
    fn arm(&mut self, arm: Self::PreparedArm) -> Result<Self::Take, BackendError>;
    fn consume(
        &mut self,
        take: Self::Take,
        input: Self::Input,
    ) -> Result<Self::InputReceipt, BackendError>;
    fn observe(&self, take: Self::Take) -> Result<BackendObservation<Self::Quality>, BackendError>;
    /// Return unsnapped song ticks from the immutable arm map; the application
    /// applies the selected quantization once. End any borrowed raw/native
    /// projection view before returning this owned value.
    fn project(
        &mut self,
        take: Self::Take,
        notes: RecordedNoteCount,
        bytes: RecordingBytes,
    ) -> Result<OwnedNoteProjection, BackendError>;
    /// Consume the declared finite source fence, recheck actual binding/quality,
    /// active-state and equality to expected. Successful return is the FINAL cut;
    /// it may not allocate. Hold its exclusive source loan through canonical publish.
    /// On failure no successful cut occurred; cold refusal preparation is still legal.
    fn reserve(
        &mut self,
        take: Self::Take,
        expected: BackendObservation<Self::Quality>,
    ) -> Result<Self::Reservation<'_>, BackendError>;
    /// Must enforce actual source quiescence/current quality, preserving raw data on Err.
    fn discard(
        &mut self,
        take: Self::Take,
        expected: BackendObservation<Self::Quality>,
    ) -> Result<(), BackendError>;
}
