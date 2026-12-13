//! Intermediate standalone node replay; no project hydration or wire authority.
use super::{SamplerError, SamplerMapBindings, SamplerNodeTrace, SamplerReferenceEvent, nodes};
use crate::conversion::{
    catalogue::Module,
    parameter_object::{ParameterTarget, ParameterTrace},
    source::{JsonPointer, StandaloneSamplerCapture},
};
use std::sync::Arc;
use synth_core::SampleId;
use synth_project_v2::graph::NodeDefinition;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    identity::GraphId,
};

mod projection;
pub use projection::StandaloneSamplerProjection;

#[cfg(test)]
mod tests;

/// Intermediate graph value and complete two-source trace, not a package/report.
#[derive(Debug)]
#[must_use]
pub struct StandaloneSamplerNodeConversion {
    pub definition: Option<NodeDefinition>,
    pub trace: StandaloneSamplerNodeTrace,
}
/// Source observations and staged resource references. An intermediate map ID
/// does not establish membership in a future exact standalone package closure.
/// This type intentionally has no project trace extraction or report emitter.
#[derive(Debug)]
#[must_use]
pub struct StandaloneSamplerNodeTrace {
    capture: Arc<StandaloneSamplerCapture>,
    replay: SamplerNodeTrace,
}
impl StandaloneSamplerNodeTrace {
    pub(crate) fn emit_captured_report(
        mut self,
        report: &mut crate::conversion::report::ReportBuilder<'_>,
    ) -> Result<(), crate::conversion::report::ReportError> {
        use crate::conversion::report::{
            CapturedEvidence, CapturedOrigin, Omission, ReportAction, ReportError,
        };
        if !report.binds_captured(&self.capture) {
            return Err(report.reject(ReportError::Source));
        }
        report.with_captured_origin(CapturedOrigin::Parameters, |report| {
            if self.expected().is_none() {
                let coordinate = self
                    .capture
                    .source()
                    .coordinate(
                        &self.capture.source().primary_member_name(),
                        self.path().clone(),
                    )
                    .map_err(|_| ReportError::Source)?;
                let reason = match self
                    .reference_events()
                    .last()
                    .map(SamplerReferenceEvent::outcome)
                {
                    Some(super::SamplerReferenceOutcome::Undeclared) => Omission::MissingAsset,
                    _ => Omission::InvalidAsset,
                };
                report.record_at_interpreted(coordinate, ReportAction::Omitted { reason })?;
            }
            let parameters = crate::conversion::project::graph_field_path(
                self.capture.source().primary(),
                self.path(),
                crate::conversion::project::ProjectRecordKind::Module,
                "parameters",
            );
            if self
                .capture
                .source()
                .primary()
                .value(&parameters)
                .is_some_and(|raw| !raw.starts_with('{'))
            {
                report.record_interpreted(
                    parameters.clone(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidValue,
                    },
                )?;
            }
            if let Some(empty) =
                CapturedEvidence::empty_parameters(Arc::clone(&self.capture), self.path())?
            {
                report.record_captured(empty)?;
            }
            for index in 0..self.reference_events().len() {
                let event = &self.reference_events()[index];
                if matches!(
                    event.input().route(),
                    super::SamplerReferenceRoute::SourceDefault
                        | super::SamplerReferenceRoute::NativeDefault
                ) && self
                    .capture
                    .source()
                    .primary()
                    .value(&parameters)
                    .is_some_and(|raw| raw.starts_with('{'))
                    && event.coordinate().pointer().parent().as_ref() == Some(&parameters)
                    && event
                        .coordinate()
                        .capture()
                        .member(event.coordinate().member())
                        .and_then(|member| member.value(event.coordinate().pointer()))
                        .is_some_and(|raw| raw.starts_with(['{', '[']))
                {
                    report.record_at_interpreted(
                        event.coordinate().clone(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue,
                        },
                    )?;
                }
                report.record_captured(CapturedEvidence::reference(&self, index)?)?;
                for coordinate in event.additive_fields() {
                    report.record_at_interpreted(
                        coordinate.clone(),
                        ReportAction::Omitted {
                            reason: Omission::UnknownField,
                        },
                    )?;
                }
            }
            if let Some(scalars) = self.replay.take_captured_scalars()? {
                scalars.emit_report(report)?;
            }
            self.replay.emit_common_qualifications(report)?;
            Ok(())
        })
    }
    pub fn capture(&self) -> &Arc<StandaloneSamplerCapture> {
        &self.capture
    }
    pub fn bindings(&self) -> &Arc<SamplerMapBindings> {
        self.replay.bindings()
    }
    pub fn path(&self) -> &JsonPointer {
        self.replay.path()
    }
    pub fn target(&self) -> ParameterTarget {
        self.replay.target()
    }
    pub fn expected(&self) -> Option<&NodeDefinition> {
        self.replay.expected()
    }
    pub fn scalar_trace(&self) -> Option<&ParameterTrace> {
        self.replay.scalar_trace()
    }
    pub fn reference_events(&self) -> &[SamplerReferenceEvent] {
        self.replay.reference_events()
    }
    pub fn selected(&self) -> SampleId {
        self.replay.selected()
    }
    pub fn parameter_repaired(&self) -> bool {
        self.replay.parameter_repaired()
    }
}
/// One graph and any replayed nodes, minted only in the resources' live batch.
/// Raw foreign ParameterTarget IDs cannot be supplied through this interface.
#[derive(Debug)]
#[must_use]
pub struct StandaloneSamplerGraph {
    capture: Arc<StandaloneSamplerCapture>,
    bindings: Arc<SamplerMapBindings>,
    graph: GraphId,
}
impl StandaloneSamplerGraph {
    pub(crate) fn capture(&self) -> &Arc<StandaloneSamplerCapture> {
        &self.capture
    }
    /// Mint the graph after checking the exact export, batch, namespace and live
    /// authority generation. Source defaults and native publication stay separate.
    pub fn prepare(
        capture: Arc<StandaloneSamplerCapture>,
        bindings: Arc<SamplerMapBindings>,
        allocation: &mut AllocationBatch,
        authority: &AllocationAuthority,
    ) -> Result<Self, SamplerError> {
        if !Arc::ptr_eq(capture.library_export(), bindings.capture()) {
            return Err(SamplerError::LibraryContext);
        }
        check_batch(&bindings, allocation, authority)?;
        let graph = allocation.allocate()?;
        Ok(Self {
            capture,
            bindings,
            graph,
        })
    }
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    /// Continue the same unpublished batch; a different/stale batch is refused
    /// before minting the node. The caller must abort conversion on any error.
    pub fn convert_node(
        &self,
        path: JsonPointer,
        module: Module<'_>,
        allocation: &mut AllocationBatch,
        authority: &AllocationAuthority,
    ) -> Result<StandaloneSamplerNodeConversion, SamplerError> {
        check_batch(&self.bindings, allocation, authority)?;
        let target = ParameterTarget {
            graph: self.graph,
            node: allocation.allocate()?,
        };
        let converted = nodes::replay_standalone(
            Arc::clone(self.capture.source()),
            path,
            target,
            module,
            Arc::clone(&self.bindings),
        )?;
        if converted.trace.hydration().is_some() {
            return Err(SamplerError::LibraryContext);
        }
        Ok(StandaloneSamplerNodeConversion {
            definition: converted.definition,
            trace: StandaloneSamplerNodeTrace {
                capture: Arc::clone(&self.capture),
                replay: converted.trace,
            },
        })
    }
}
fn check_batch(
    bindings: &SamplerMapBindings,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
) -> Result<(), SamplerError> {
    if !bindings.binds_allocation(allocation) {
        return Err(SamplerError::LibraryContext);
    }
    if allocation.candidate_snapshot(authority)?.namespace() != bindings.namespace() {
        return Err(SamplerError::LibraryContext);
    }
    Ok(())
}
