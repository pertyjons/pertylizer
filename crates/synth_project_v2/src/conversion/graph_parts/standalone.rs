//! Actual standalone roots with a separate declared library capture.
use super::*;
use crate::{
    authoring::AllocationAuthority,
    conversion::{
        sampler::{SamplerMapBindings, StandaloneSamplerGraph, StandaloneSamplerNodeConversion},
        source::StandaloneSamplerCapture,
    },
};

/// Unpublished graph data and two-source trace custody. This is neither a
/// complete package nor a report. On an omitted graph, the minted graph IDs
/// remain reserved in the returned batch; no allocation is published here.
#[derive(Debug)]
#[must_use]
pub struct StandaloneGraphConversion<T = GraphParts> {
    pub outcome: GraphConversionOutcome<T>,
    pub allocation: AllocationBatch,
    pub samplers: StandaloneSamplerGraph,
}
impl GraphTrace {
    pub fn standalone_sampler_capture(&self) -> Option<&Arc<StandaloneSamplerCapture>> {
        self.standalone_sampler_capture.as_ref()
    }
    /// Includes unavailable nodes and overwritten selections. Final resources
    /// must be projected from these observations before package admission.
    pub fn standalone_sampler_nodes(&self) -> &[StandaloneSamplerNodeConversion] {
        &self.standalone_sampler_nodes
    }
}
/// Mint a voice/channel graph pair from the resources' live batch. Source Patch
/// parameters and export resources retain independent immutable coordinates.
pub fn convert_standalone_patch_graphs(
    capture: Arc<StandaloneSamplerCapture>,
    resources: Arc<SamplerMapBindings>,
    catalogue: &Catalogue,
    mut allocation: AllocationBatch,
    authority: &AllocationAuthority,
    limits: GraphSourceLimits,
) -> Result<StandaloneGraphConversion, GraphConversionError> {
    validate_input(&capture, &resources, catalogue, StandaloneSourceKind::Patch)?;
    let samplers = StandaloneSamplerGraph::prepare(capture, resources, &mut allocation, authority)?;
    let targets = InstrumentGraphTargets::new(samplers.graph(), allocation.allocate()?)?;
    let converted = convert_graph_parts_inner(
        Arc::clone(samplers.capture().source().primary()),
        JsonPointer::root(),
        targets,
        catalogue,
        allocation,
        limits,
        Some(SamplerContext::Standalone {
            scope: &samplers,
            authority,
        }),
    )?;
    Ok(StandaloneGraphConversion {
        outcome: converted.outcome,
        allocation: converted.allocation,
        samplers,
    })
}
/// Mint one unhosted graph, keeping the source's selected patch-load role law.
/// No graph output, effect order, host or source-project context is inferred.
pub fn convert_standalone_template_graph(
    capture: Arc<StandaloneSamplerCapture>,
    resources: Arc<SamplerMapBindings>,
    catalogue: &Catalogue,
    mut allocation: AllocationBatch,
    authority: &AllocationAuthority,
    limits: GraphSourceLimits,
) -> Result<StandaloneGraphConversion<UnhostedGraphParts>, GraphConversionError> {
    validate_input(
        &capture,
        &resources,
        catalogue,
        StandaloneSourceKind::GroupTemplate,
    )?;
    let samplers = StandaloneSamplerGraph::prepare(capture, resources, &mut allocation, authority)?;
    let converted = convert_graph_parts_inner(
        Arc::clone(samplers.capture().source().primary()),
        JsonPointer::root(),
        UnhostedTarget(samplers.graph()),
        catalogue,
        allocation,
        limits,
        Some(SamplerContext::Standalone {
            scope: &samplers,
            authority,
        }),
    )?;
    Ok(StandaloneGraphConversion {
        outcome: converted.outcome,
        allocation: converted.allocation,
        samplers,
    })
}
fn validate_input(
    capture: &StandaloneSamplerCapture,
    resources: &SamplerMapBindings,
    catalogue: &Catalogue,
    kind: StandaloneSourceKind,
) -> Result<(), GraphConversionError> {
    if capture.source().primary().kind() != ConversionSourceKind::Standalone(kind) {
        return Err(GraphConversionError::SourceContext);
    }
    if resources.catalogue() != catalogue.source_revision() {
        return Err(super::super::sampler::SamplerError::LibraryContext.into());
    }
    Ok(())
}
