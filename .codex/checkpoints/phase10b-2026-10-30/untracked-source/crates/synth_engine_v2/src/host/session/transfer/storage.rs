//! One exact session's cold owners and bounded command lifetime. Independent
//! input/control/renderer plan views and PCM leases remain host charges.
use super::*;
use crate::{
    identity::{IdentityConstructionStorageQuote, IdentityStorageError},
    quantities::PreparedBytes,
    render::storage::RendererStorageQuote,
    schedule::{ScheduleEventCount, ScheduleStorageError, ScheduleStorageQuote,
        exact::AdmittedExactCompiledStream, storage as arrays},
    stream::TransportActivationStorageQuote,
};
#[derive(Debug, thiserror::Error)]
pub enum SessionPreparationStorageError {
    #[error(transparent)]
    Layout(#[from] ScheduleStorageError),
    #[error(transparent)]
    Identity(#[from] IdentityStorageError),
    #[error(transparent)]
    Renderer(#[from] crate::diagnostics::CompileError),
    #[error(transparent)]
    Publication(#[from] crate::profile::ProfileError),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SessionPreparationStorageQuote {
    construction: PreparedBytes,
    retained: PreparedBytes,
}
impl SessionPreparationStorageQuote {
    /// Pure layout composition for the actual admitted input. Includes one
    /// checked input-stream copy, header/command owners and publication storage.
    /// It validates neither provenance nor native adoption. It issues no IDs.
    pub fn for_exact(plan: &CompiledPlan, stream: &AdmittedExactCompiledStream,
        profile: &HostProfile, limits: SessionTransferLimits)
        -> Result<Self, SessionPreparationStorageError> {
        let count = usize::try_from(limits.session.commands.as_u32())
            .map_err(|_| ScheduleStorageError::Layout)?;
        let events = ScheduleEventCount::new(stream.events().len());
        let renderer = RendererStorageQuote::for_plan(plan)?;
        let identity = IdentityConstructionStorageQuote::for_ranges(plan.note_producer_ranges())?;
        let scheduler = ScheduleStorageQuote::for_plan(plan, events)?;
        let activation = TransportActivationStorageQuote::for_plan(plan, events)?;
        let indices = plan.note_producer_ranges().iter().try_fold(0usize, |n, range| {
            n.checked_add(usize::try_from(range.get()).map_err(|_| ScheduleStorageError::Layout)?)
                .ok_or(ScheduleStorageError::Layout)
        })?;
        let mut base = PreparedBytes::NONE;
        for term in [
            arrays::bytes::<SessionControl>(1)?, arrays::bytes::<SessionAudio>(1)?,
            arrays::bytes::<Option<SessionBoundary>>(count)?,
            arrays::bytes::<replacement::PreparedPlanReplacement>(replacement::REPLACEMENT_CREDITS)?,
            arrays::bytes::<super::super::SessionRuntime>(1)?,
            arrays::bytes::<Option<Box<super::super::CommandEntry>>>(count)?,
            arrays::bytes::<super::super::CommandEntry>(count)?,
            arrays::bytes::<PreparedSessionCommand>(count)?,
            arrays::bytes::<CompletedSessionCommand>(count)?,
            PublicationArbiter::preparation_backing_bound(profile)?,
            stream.retained_backing_bytes()?,
        ] { base = arrays::add(base, term)?; }
        let mut retained = base;
        for term in [renderer.retained_backing_bound(), identity.table_backing_bound(),
            scheduler.retained_backing_bound(), arrays::bytes::<crate::identity::NoteIdentity>(indices)?] {
            retained = arrays::add(retained, term)?;
        }
        let mut construction = base;
        for term in [renderer.construction_backing_bound(), identity.table_backing_bound(),
            identity.table_backing_bound(), scheduler.construction_backing_bound(),
            crate::schedule::exact::scheduler_placement_backing(events)?,
            arrays::bytes::<crate::identity::NoteIdentity>(indices)?] {
            construction = arrays::add(construction, term)?;
        }
        // After a Play is collected its expanded arrays can remain in the
        // active scheduler while every command credit admits another candidate.
        // Pay one active view PLUS the complete bounded command population.
        let populations = count.checked_add(1).ok_or(ScheduleStorageError::Layout)?;
        let populations = u64::try_from(populations).map_err(|_| ScheduleStorageError::Layout)?;
        construction = arrays::add(construction, multiply(activation.construction_backing_bound(), populations)?)?;
        retained = arrays::add(retained, multiply(activation.retained_backing_bound(), populations)?)?;
        Ok(Self { construction, retained })
    }
    pub const fn construction_backing_bound(self) -> PreparedBytes { self.construction }
    pub const fn retained_backing_bound(self) -> PreparedBytes { self.retained }
}
fn multiply(value: PreparedBytes, count: u64) -> Result<PreparedBytes, ScheduleStorageError> {
    value.get().checked_mul(count).map(PreparedBytes::measured).ok_or(ScheduleStorageError::Layout)
}
