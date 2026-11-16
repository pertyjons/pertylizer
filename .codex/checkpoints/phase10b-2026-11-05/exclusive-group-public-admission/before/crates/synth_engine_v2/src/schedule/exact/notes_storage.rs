//! New projected-builder arrays; inherited projection and opaque intent behavior are separate.
use super::{Edge, ExactNoteEventCount, ExactNoteTarget, ProjectedNoteIntent};
use crate::{
    plan::CompiledPlan,
    quantities::PreparedBytes,
    schedule::{
        ScheduleEventCount, ScheduleStorageError,
        exact::{ExactAdmissionStorageQuote, ExactNoteReference, ExactPlanEvent},
        storage as arrays,
    },
    tempo::projection::{
        IntervalProjectionDisposition, PreparedIntervalProjection, ProjectionInputCount,
        ProjectionInputIndex,
    },
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ProjectedNoteStorageQuote {
    inputs: ProjectionInputCount,
    events: ExactNoteEventCount,
    construction: PreparedBytes,
    retained: PreparedBytes,
    failure: PreparedBytes,
}
impl ProjectedNoteStorageQuote {
    /// Counts shape without invoking intent methods or comparing their keys.
    pub fn for_projection<T: ProjectedNoteIntent>(
        plan: &CompiledPlan,
        projection: &PreparedIntervalProjection<T>,
    ) -> Result<Self, ScheduleStorageError> {
        let positive = projection
            .dispositions()
            .iter()
            .filter(|d| matches!(d, IntervalProjectionDisposition::Interval(_)))
            .count();
        Self::for_shape::<T::LogicalKey>(plan, projection.dispositions().len(), positive)
    }
    /// Conservative shape: every input emits two edges. No intent instance is inspected.
    pub fn for_capacity<T: ProjectedNoteIntent>(
        plan: &CompiledPlan,
        inputs: ProjectionInputCount,
    ) -> Result<Self, ScheduleStorageError> {
        Self::for_shape::<T::LogicalKey>(plan, inputs.get(), inputs.get())
    }
    /// Conservative pre-plan quote for producer capacities and stealing policy.
    /// Instrument-group backing is excluded: this shape has no note-target or
    /// grant metadata. Grouped callers must add the corresponding policy
    /// construction quote before preparation; public grouped compilation is
    /// currently fenced independently of this component quote.
    pub fn for_capacity_with_producers<T: ProjectedNoteIntent>(
        inputs: ProjectionInputCount,
        ranges: &[crate::quantities::HeldNoteCount],
        compiled: crate::quantities::HeldNoteCount,
        policy: crate::ir::StealingPolicy,
    ) -> Result<Self, ScheduleStorageError> {
        let events = inputs
            .get()
            .checked_mul(2)
            .ok_or(ScheduleStorageError::Layout)?;
        let inner = ExactAdmissionStorageQuote::for_producers(
            ScheduleEventCount::new(events),
            ranges,
            compiled,
            policy,
        )?;
        Self::compose::<T::LogicalKey>(inputs.get(), events, inner)
    }
    fn for_shape<K: Ord + ?Sized>(
        plan: &CompiledPlan,
        n: usize,
        positive: usize,
    ) -> Result<Self, ScheduleStorageError> {
        let events = positive
            .checked_mul(2)
            .ok_or(ScheduleStorageError::Layout)?;
        let inner = ExactAdmissionStorageQuote::for_plan(plan, ScheduleEventCount::new(events))?;
        Self::compose::<K>(n, events, inner)
    }
    fn compose<K: Ord + ?Sized>(
        n: usize,
        events: usize,
        inner: ExactAdmissionStorageQuote,
    ) -> Result<Self, ScheduleStorageError> {
        let reference = arrays::bytes::<Option<ExactNoteReference>>(n)?;
        let failure = arrays::bytes::<ProjectionInputIndex>(events)?;
        let retained = arrays::add(
            arrays::add(reference, failure)?,
            inner.retained_backing_bound(),
        )?;
        let mut construction = arrays::add(reference, failure)?;
        for bytes in [
            arrays::bytes::<Option<ExactNoteTarget>>(n)?,
            arrays::bytes::<(&K, ProjectionInputIndex)>(n)?,
            arrays::bytes::<Edge>(events)?,
            arrays::bytes::<ExactPlanEvent>(events)?,
            inner.construction_backing_bound(),
        ] {
            construction = arrays::add(construction, bytes)?;
        }
        Ok(Self {
            inputs: ProjectionInputCount::new(n),
            events: ExactNoteEventCount::new(events),
            construction,
            retained,
            failure,
        })
    }
    pub const fn inputs(self) -> ProjectionInputCount {
        self.inputs
    }
    pub const fn events(self) -> ExactNoteEventCount {
        self.events
    }
    pub const fn construction_backing_bound(self) -> PreparedBytes {
        self.construction
    }
    pub const fn retained_additional_backing_bound(self) -> PreparedBytes {
        self.retained
    }
    pub const fn failure_backing_bound(self) -> PreparedBytes {
        self.failure
    }
}
