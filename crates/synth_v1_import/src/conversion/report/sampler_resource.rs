//! Version 5 intended resource observations, issued only by checked node traces.
use super::*;
use crate::conversion::sampler::{
    SamplerHydrationRequest, SamplerMapBindings, SamplerNodeScope, SamplerNodeTrace,
    SamplerReferenceInput, SamplerReferenceOutcome, SamplerReferenceRoute, SamplerResource,
    SamplerResourceResolution,
};
use synth_core::MidiNote;
use synth_project_v2::{
    graph::{NodeDefinition, SamplerDefinition},
    identity::SampleMapId,
};

#[derive(Debug, Clone, Copy)]
enum ProjectEvidenceScope {
    RootPatch,
    ModGrid,
}

#[derive(Debug, Clone)]
#[must_use]
pub struct SamplerResourceEvidence {
    scope: ProjectEvidenceScope,
    coordinate: SourceCoordinate,
    bindings: Arc<SamplerMapBindings>,
    graph: GraphId,
    node: NodeId,
    expected: Option<SamplerDefinition>,
    input: SamplerReferenceInput,
    outcome: SamplerReferenceOutcome,
    hydration: Option<SamplerHydrationRequest>,
}
impl SamplerResourceEvidence {
    pub(crate) fn capture(trace: &SamplerNodeTrace, index: usize) -> Result<Self, ReportError> {
        let scope = match trace.scope() {
            SamplerNodeScope::RootPatch => ProjectEvidenceScope::RootPatch,
            SamplerNodeScope::ModGrid => ProjectEvidenceScope::ModGrid,
            SamplerNodeScope::StandaloneRoot => return Err(ReportError::StandaloneCaptureRequired),
        };
        let event = trace
            .reference_events()
            .get(index)
            .ok_or(ReportError::Source)?;
        let expected = match trace.expected() {
            Some(NodeDefinition::Sampler(expected)) => Some(expected.clone()),
            None => None,
            _ => return Err(ReportError::Destination),
        };
        Ok(Self {
            scope,
            coordinate: event.coordinate().clone(),
            bindings: trace.bindings().clone(),
            graph: trace.target().graph,
            node: trace.target().node,
            expected,
            input: event.input().clone(),
            outcome: event.outcome(),
            hydration: trace.hydration(),
        })
    }
    pub fn coordinate(&self) -> &SourceCoordinate {
        &self.coordinate
    }
    pub const fn source_sample(&self) -> synth_core::SampleId {
        self.input.source()
    }
    fn resource(&self) -> Option<SamplerResource> {
        match self.outcome {
            SamplerReferenceOutcome::Mapped(resource) => Some(resource),
            SamplerReferenceOutcome::Omitted | SamplerReferenceOutcome::Undeclared => None,
        }
    }
    pub fn map(&self) -> Option<SampleMapId> {
        self.resource().map(SamplerResource::map)
    }
    pub(super) fn default_route(&self) -> bool {
        matches!(
            self.input.route(),
            SamplerReferenceRoute::SourceDefault | SamplerReferenceRoute::NativeDefault
        )
    }
    pub(super) fn validate(
        &self,
        report: &ReportBuilder<'_>,
        coordinate: &SourceCoordinate,
    ) -> Result<(), ReportError> {
        if !sources::same_coordinate(coordinate, &self.coordinate)
            || !report.binds_source(self.bindings.capture().primary())
            || !report.binds_catalogue(self.input.provenance().revision())
            || self.input.provenance().version() != coordinate.capture().primary().version()
            || report.candidate()?.data().allocation.namespace() != self.bindings.namespace()
            || !report
                .decoded_samples
                .binds_capture(self.bindings.capture())
        {
            return Err(ReportError::Source);
        }
        let owner_matches = match &self.expected {
            Some(expected) => match self.scope {
                ProjectEvidenceScope::RootPatch => report.binds_node(
                    self.graph,
                    self.node,
                    &NodeDefinition::Sampler(expected.clone()),
                ),
                ProjectEvidenceScope::ModGrid => report.binds_mod_grid_node(
                    self.graph,
                    self.node,
                    &NodeDefinition::Sampler(expected.clone()),
                ),
            },
            None => !report.contains_node_allocation(self.node),
        };
        let resolution = self
            .bindings
            .resolve(self.bindings.capture(), self.input.source())
            .map_err(|_| ReportError::Source)?;
        let resource_matches = match (self.outcome, resolution) {
            (
                SamplerReferenceOutcome::Mapped(expected),
                SamplerResourceResolution::Retained(actual),
            ) => {
                expected == actual
                    && report.decoded_samples.binds_reference(
                        self.bindings.capture(),
                        self.input.source(),
                        actual.sample(),
                    )
            }
            (SamplerReferenceOutcome::Omitted, SamplerResourceResolution::Omitted)
            | (SamplerReferenceOutcome::Undeclared, SamplerResourceResolution::Undeclared) => true,
            _ => false,
        };
        if !owner_matches || !resource_matches {
            return Err(ReportError::Source);
        }
        self.bindings
            .verify_sampling(&report.candidate()?.data().sampling)
            .map_err(|_| ReportError::Destination)?;
        Ok(())
    }
    pub(super) fn wire(&self) -> SamplerResourceWire {
        SamplerResourceWire {
            graph: self.expected.as_ref().map(|_| self.graph),
            node: self.expected.as_ref().map(|_| self.node),
            source_sample: self.input.source(),
            map: self.map(),
            sample: self.resource().and_then(SamplerResource::sample),
            outcome: match self.outcome {
                SamplerReferenceOutcome::Mapped(_) => ReferenceOutcomeWire::Mapped,
                SamplerReferenceOutcome::Omitted => ReferenceOutcomeWire::Omitted,
                SamplerReferenceOutcome::Undeclared => ReferenceOutcomeWire::Undeclared,
            },
            route: self.input.route(),
            policy: match self.scope {
                ProjectEvidenceScope::RootPatch => "v1_root_patch_sampler_resource_v1",
                ProjectEvidenceScope::ModGrid => "v1_mod_grid_sampler_resource_v1",
            },
            numeric_changed: self.input.numeric_changed(),
            type_changed: self.input.type_changed(),
            unknown_choice: self.input.unknown_choice(),
            hydration_request: self.hydration.map(SamplerHydrationRequest::source),
            v1_hydration_root: self.hydration.and_then(SamplerHydrationRequest::root),
            v1_selected_root: self.resource().and_then(SamplerResource::v1_root),
            native_root: self.resource().and_then(SamplerResource::native_root),
            metadata_repaired: self
                .resource()
                .is_some_and(SamplerResource::metadata_repaired),
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum ReferenceOutcomeWire {
    Mapped,
    Omitted,
    Undeclared,
}
#[derive(Serialize)]
pub(super) struct SamplerResourceWire {
    graph: Option<GraphId>,
    node: Option<NodeId>,
    source_sample: synth_core::SampleId,
    map: Option<SampleMapId>,
    sample: Option<SampleId>,
    outcome: ReferenceOutcomeWire,
    route: SamplerReferenceRoute,
    policy: &'static str,
    numeric_changed: bool,
    type_changed: bool,
    unknown_choice: bool,
    hydration_request: Option<synth_core::SampleId>,
    v1_hydration_root: Option<MidiNote>,
    v1_selected_root: Option<MidiNote>,
    native_root: Option<MidiNote>,
    metadata_repaired: bool,
}
