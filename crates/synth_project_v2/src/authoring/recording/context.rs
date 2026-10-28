//! Closed canonical intent laws; backends cannot replace the custody protocol.
use super::types::{RecordingError, RecordingLimits};
use crate::authoring::{operations::AtomicEdit, revision::ProjectSnapshot};
pub(super) mod sealed {
    pub trait Context {}
}
/// Canonical intent and pre-publication preparation only. Implementations are
/// sealed inside the domain crate. No method runs after the final source loan.
/// The current note context retains only its charged snapshots. A context with
/// additional owned metadata must extend admission accounting before it can be
/// admitted here. Payload projection conversions use the declared reservation.
pub trait RecordingContext: sealed::Context {
    type Draft: Clone + PartialEq;
    type Projection;
    fn base(&self) -> &ProjectSnapshot;
    fn draft_base(draft: &Self::Draft) -> &ProjectSnapshot;
    fn acknowledges_original_tempo(draft: &Self::Draft) -> bool;
    fn validate_arm(&self) -> Result<(), RecordingError>;
    fn validate_draft(&self, draft: &Self::Draft, first: bool) -> Result<(), RecordingError>;
    fn validate_recovery(draft: &Self::Draft) -> Result<(), RecordingError>;
    fn prepare_edit(
        &self,
        draft: &Self::Draft,
        projection: &Self::Projection,
        limits: RecordingLimits,
    ) -> Result<AtomicEdit, RecordingError>;
    fn check_preparation(
        snapshot: &ProjectSnapshot,
        edit: &AtomicEdit,
        limits: RecordingLimits,
    ) -> Result<(), RecordingError>;
}
