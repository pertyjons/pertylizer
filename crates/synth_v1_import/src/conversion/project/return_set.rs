//! Construct the complete retained return set before binding sends/global FX.
use super::*;
use crate::conversion::{
    report::{Omission, ReportBuilder, ReportError},
    source::{JsonPointer, SourceDocument},
};
use std::{collections::BTreeMap, sync::Arc};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::ReturnBus,
    graph::GraphDefinition,
    identity::{BusId, GraphId},
};
#[derive(Debug, thiserror::Error)]
pub enum ReturnSetError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Controls(#[from] ProjectReturnControlsError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("return census and reservations disagree")]
    Context,
}
#[derive(Debug)]
#[must_use]
pub struct PreparedReturnSet {
    pub returns: Vec<ReturnBus>,
    pub trace: ReturnSetTrace,
}
#[derive(Debug)]
#[must_use]
pub struct ReturnSetTrace {
    source: Arc<SourceDocument>,
    retained: BTreeMap<BusId, GraphId>,
    order: Vec<BusId>,
    controls: Vec<ConvertedProjectReturnControls>,
    omitted: Vec<(JsonPointer, Omission)>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
}
impl ReturnSetTrace {
    /// Emit the aggregate after the complete candidate. Effects and sends have
    /// their own aggregate traces; this set owns identities, metadata and mix.
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let native = &report.candidate()?.data().returns;
        if native
            .iter()
            .map(|bus| bus.id)
            .ne(self.order.iter().copied())
            || native.len() != self.retained.len()
            || native
                .iter()
                .any(|bus| self.retained.get(&bus.id) != Some(&bus.effects.id))
        {
            return Err(ReportError::Destination);
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::Returns)?;
        }
        for (path, reason) in self.omitted {
            // Non-unique entries discard the whole source bus, including its
            // authored fields. Retained buses emit their own controls below.
            report.omit_interpreted_value(path, reason)?;
        }
        for controls in self.controls {
            controls.emit_report(report)?;
        }
        Ok(())
    }
}
/// Reservations precede construction. No native ID is derived from source row
/// order; the row order is retained only as authored display/processing order.
/// Unavailable Song/pool input has an explicit native empty projection.
pub fn prepare_project_returns(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    fields: SourceRecordFieldCount,
) -> Result<PreparedReturnSet, ReturnSetError> {
    owners.check_allocation(allocation, authority)?;
    let source = owners.census().source();
    let pool = owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::ReturnBus).then_some(pool))
        .ok_or(ReturnSetError::Context)?;
    let empty = pool_defaults::empty_pool_projection(source, pool, fields)?;
    let mut returns = Vec::new();
    let mut controls = Vec::new();
    let mut omitted = Vec::new();
    let mut retained = BTreeMap::new();
    for entry in pool.entries() {
        if entry.disposition() != ProjectOwnerDisposition::Unique {
            omitted.push((
                entry.path().clone(),
                if entry.disposition() == ProjectOwnerDisposition::InvalidOwner {
                    Omission::InvalidTopology
                } else {
                    Omission::InvalidIdentity
                },
            ));
            continue;
        }
        let Some(ProjectOwnerKey::ReturnBus(source_id)) = entry.key() else {
            return Err(ReturnSetError::Context);
        };
        let converted = convert_project_return_controls(ProjectReturnControlsContext {
            owners,
            allocation,
            authority,
            source_id,
            fields,
        })?;
        let owner = converted.owner();
        let values = converted.values();
        let bus = ReturnBus {
            id: owner.bus(),
            metadata: values.metadata.clone(),
            mix: values.mix.clone(),
            effects: GraphDefinition {
                id: owner.effects(),
                nodes: Vec::new(),
                edges: Vec::new(),
                output: None,
            },
            effect_order: Vec::new(),
            sends: Vec::new(),
        };
        if retained.insert(owner.bus(), owner.effects()).is_some() {
            return Err(ReturnSetError::Context);
        }
        returns.push(bus);
        controls.push(converted);
    }
    let order = returns.iter().map(|bus| bus.id).collect();
    Ok(PreparedReturnSet {
        returns,
        trace: ReturnSetTrace {
            source: source.clone(),
            order,
            retained,
            controls,
            omitted,
            empty,
        },
    })
}
