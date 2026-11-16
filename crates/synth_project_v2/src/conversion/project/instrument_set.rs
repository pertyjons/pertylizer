//! Construct all retained instruments before resolving cross-instrument taps.
use super::*;
use crate::{
    authoring::{AllocationAuthority, AllocationBatch},
    conversion::{
        catalogue::Catalogue,
        graph_parts::GraphBindings,
        report::{Omission, ReportBuilder, ReportError},
        sampler::SamplerMapBindings,
        source::{JsonPointer, SourceDocument},
    },
    document::InstrumentInstance,
    editor::GraphLayout,
    identity::InstrumentId,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug)]
pub struct InstrumentSetContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub catalogue: &'a Catalogue,
    pub resources: Option<Arc<SamplerMapBindings>>,
    pub limits: InstrumentPreparationLimits,
}

#[derive(Debug, thiserror::Error)]
pub enum InstrumentSetError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Instrument(#[from] InstrumentPreparationError),
    #[error(transparent)]
    Sidechain(#[from] SidechainError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("instrument census or resource scope differs from the preparation context")]
    Context,
}

/// Unpublished candidate parts for the later complete-project constructor. No
/// candidate validation, report completion or publication is implied by this set.
#[derive(Debug)]
#[must_use]
pub struct PreparedInstrumentSet {
    pub instruments: Vec<InstrumentInstance>,
    pub layouts: Vec<GraphLayout>,
    pub bindings: BTreeMap<ProjectOwnerKey, GraphBindings>,
    pub trace: InstrumentSetTrace,
    pub allocation: AllocationBatch,
}

#[derive(Debug)]
#[must_use]
pub struct InstrumentSetTrace {
    source: Arc<SourceDocument>,
    revision: String,
    retained: BTreeSet<InstrumentId>,
    instruments: Vec<(ProjectOwnerKey, InstrumentPreparationTrace)>,
    omitted: Vec<OmittedInstrumentTrace>,
    invalid: Vec<(JsonPointer, Omission)>,
    sidechains: Vec<ConvertedSidechain>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
}
impl InstrumentSetTrace {
    /// The complete-project producer must invoke this aggregate, which includes
    /// every sidechain receipt, rather than emitting individual owner traces.
    /// Return output evidence with its source owner identity for later inspection.
    pub fn emit_report(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<BTreeMap<ProjectOwnerKey, ConvertedInstrumentOutputs>, ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<BTreeMap<ProjectOwnerKey, ConvertedInstrumentOutputs>, ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) || !report.binds_catalogue(&self.revision) {
            return Err(ReportError::Source);
        }
        let native = &report.candidate()?.data().instruments;
        let identities: BTreeSet<_> = native.iter().map(|instrument| instrument.id).collect();
        if native.len() != self.retained.len() || identities != self.retained {
            return Err(ReportError::Destination);
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::Instruments)?;
        }
        for (path, reason) in self.invalid {
            report.omit_interpreted_value(path, reason)?;
        }
        for trace in self.omitted {
            trace.emit_report(report)?;
        }
        let mut outputs = BTreeMap::new();
        for (source_id, trace) in self.instruments {
            if outputs
                .insert(source_id, trace.emit_report(report)?)
                .is_some()
            {
                return Err(ReportError::Destination);
            }
        }
        for sidechain in self.sidechains {
            sidechain.emit_report(report)?;
        }
        Ok(outputs)
    }
}

/// Raw census and reservations precede this operation. Limits remain per-owner
/// within the already bounded source capture and census. Any fatal child failure
/// drops all staged parts and leaves the central allocation authority unchanged.
pub fn prepare_project_instruments(
    context: InstrumentSetContext<'_>,
    mut allocation: AllocationBatch,
) -> Result<PreparedInstrumentSet, InstrumentSetError> {
    context
        .owners
        .check_allocation(&allocation, context.authority)?;
    let source = context.owners.census().source();
    if context.resources.as_ref().is_some_and(|resources| {
        !Arc::ptr_eq(resources.capture().primary(), source)
            || !resources.binds_allocation(&allocation)
    }) {
        return Err(InstrumentSetError::Context);
    }
    let pool = context
        .owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::Instrument).then_some(pool))
        .ok_or(InstrumentSetError::Context)?;
    let empty = pool_defaults::empty_pool_projection(source, pool, context.limits.fields)?;
    let mut instruments = Vec::new();
    let mut layouts = Vec::new();
    let mut bindings = BTreeMap::new();
    let mut traces = Vec::new();
    let mut omitted = Vec::new();
    let mut invalid = Vec::new();
    // This parallel list records actual source identity, never a source-row
    // index interpreted as identity. It follows the retained native vector.
    let mut source_ids = Vec::new();
    for entry in pool.entries() {
        if entry.disposition() != ProjectOwnerDisposition::Unique {
            invalid.push((
                entry.path().clone(),
                if entry.disposition() == ProjectOwnerDisposition::InvalidOwner {
                    Omission::InvalidTopology
                } else {
                    Omission::InvalidIdentity
                },
            ));
            continue;
        }
        let Some(ProjectOwnerKey::Instrument(source_id)) = entry.key() else {
            return Err(InstrumentSetError::Context);
        };
        let prepared = prepare_project_instrument(
            InstrumentPreparationContext {
                owners: context.owners,
                authority: context.authority,
                catalogue: context.catalogue,
                source_id,
                resources: context.resources.clone(),
                limits: context.limits,
            },
            allocation,
        )?;
        allocation = prepared.allocation;
        match prepared.outcome {
            InstrumentPreparationOutcome::Retained { prepared, trace } => {
                let PreparedProjectInstrument {
                    instrument,
                    layout,
                    bindings: graph,
                } = *prepared;
                instruments.push(instrument);
                layouts.push(layout);
                let key = ProjectOwnerKey::Instrument(source_id);
                if bindings.insert(key, graph).is_some() {
                    return Err(InstrumentSetError::Context);
                }
                source_ids.push(source_id);
                traces.push((key, *trace));
            }
            InstrumentPreparationOutcome::Omitted { trace } => omitted.push(*trace),
        }
    }
    // Resolve every decision against the complete set before changing any tap.
    let sidechains: Vec<_> = source_ids
        .into_iter()
        .map(|source_id| {
            convert_instrument_sidechain(
                context.owners,
                &allocation,
                context.authority,
                source_id,
                &instruments,
                context.limits.fields,
            )
        })
        .collect::<Result<_, _>>()?;
    for (instrument, sidechain) in instruments.iter_mut().zip(&sidechains) {
        sidechain.apply_to(instrument)?;
    }
    let trace = InstrumentSetTrace {
        source: source.clone(),
        revision: context.catalogue.source_revision().to_owned(),
        retained: instruments.iter().map(|instrument| instrument.id).collect(),
        instruments: traces,
        omitted,
        invalid,
        sidechains,
        empty,
    };
    Ok(PreparedInstrumentSet {
        instruments,
        layouts,
        bindings,
        trace,
        allocation,
    })
}
