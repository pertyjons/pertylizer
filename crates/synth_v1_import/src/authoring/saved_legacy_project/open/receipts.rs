//! Data-only DSP conversion evidence. Never retain an admitted batch or draft:
//! their source/destination checks deliberately capture the staging lifetime.
use crate::authoring::{
    copy::legacy_modules::{
        bound::AdmittedBoundLegacyModule,
        connections::LegacyConnectionResolution,
        effects::LegacyEffectOrderResolution,
        library::batch::{LegacyGraphReport, LegacyGraphTopologyReport},
    },
    copy::legacy_sampler::LegacySamplerMapBinding,
    saved_modules::{DefaultedModuleField, SavedModuleSourceKey},
    saved_parameters::{
        SavedParameterResolution, global_effects::IgnoredGlobalParameter,
        sampler::SavedSamplerReferenceUpdate,
    },
};
use synth_core::params::ModuleType;
use synth_project_v2::{
    editor::CanvasPosition,
    graph::{DspGraphRole, GraphEdge, GraphEndpoint, NodeDefinition},
    identity::{AllocationState, GraphId, NodeId},
};

/// The admitted definition and every scalar/default/reference diagnostic, but
/// no sampler draft, source-plan token, descriptor capture or destination check.
/// ```compile_fail,E0599
/// use synth_project_v2::authoring::revision::DocumentRevisionOwner;
/// use synth_v1_import::authoring::saved_legacy_project::LegacyOpenModuleReport;
/// fn bypass(report: &LegacyOpenModuleReport, owner: &DocumentRevisionOwner) {
///     let _ = report.check_destination(owner);
/// }
/// ```
#[derive(Debug)]
#[must_use]
pub struct LegacyOpenModuleReport {
    source: SavedModuleSourceKey,
    node: NodeId,
    kind: ModuleType,
    description: String,
    position: CanvasPosition,
    definition: NodeDefinition,
    defaulted_fields: Vec<DefaultedModuleField>,
    ignored_global: Vec<IgnoredGlobalParameter>,
    parameters: Vec<SavedParameterResolution>,
    defaulted_parameters: Vec<String>,
    sampler: Option<LegacyOpenSamplerReport>,
    connections: crate::authoring::saved_parameters::dsp_differences::ModuleConnectionContext,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyOpenSamplerReport {
    binding: LegacySamplerMapBinding,
    reference_updates: Vec<SavedSamplerReferenceUpdate>,
    hydration_raw: Option<String>,
}
impl LegacyOpenSamplerReport {
    pub const fn binding(&self) -> LegacySamplerMapBinding {
        self.binding
    }
    pub fn reference_updates(&self) -> &[SavedSamplerReferenceUpdate] {
        &self.reference_updates
    }
    pub fn hydration_raw(&self) -> Option<&str> {
        self.hydration_raw.as_deref()
    }
}
impl LegacyOpenModuleReport {
    fn from_import(
        module: &AdmittedBoundLegacyModule,
        connections: crate::authoring::saved_parameters::dsp_differences::ModuleConnectionContext,
    ) -> Self {
        let parameters = module.source_parameter_resolutions().to_vec();
        let defaulted_parameters = module.source_defaulted_parameters().to_vec();
        let sampler = module.sampler_parameters().map(|sampler| {
            let draft = sampler.draft();
            LegacyOpenSamplerReport {
                binding: draft.binding(),
                reference_updates: draft.reference_updates().to_vec(),
                hydration_raw: draft.hydration_raw().map(str::to_owned),
            }
        });
        Self {
            source: module.source().clone(),
            node: module.node(),
            kind: module.kind(),
            description: module.description().into(),
            position: module.position(),
            definition: module.definition().clone(),
            defaulted_fields: module.defaulted_fields().to_vec(),
            ignored_global: module.ignored_global_parameters().to_vec(),
            parameters,
            defaulted_parameters,
            sampler,
            connections,
        }
    }
    pub fn source(&self) -> &SavedModuleSourceKey {
        &self.source
    }
    pub const fn node(&self) -> NodeId {
        self.node
    }
    pub const fn kind(&self) -> ModuleType {
        self.kind
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn position(&self) -> CanvasPosition {
        self.position
    }
    pub fn definition(&self) -> &NodeDefinition {
        &self.definition
    }
    pub fn defaulted_fields(&self) -> &[DefaultedModuleField] {
        &self.defaulted_fields
    }
    pub fn ignored_global_parameters(&self) -> &[IgnoredGlobalParameter] {
        &self.ignored_global
    }
    pub fn parameters(&self) -> &[SavedParameterResolution] {
        &self.parameters
    }
    pub fn defaulted_parameters(&self) -> &[String] {
        &self.defaulted_parameters
    }
    /// Execution differences exposed by the conversion receipt. Values and
    /// references remain unchanged; this does not certify runtime admission.
    pub fn sampler_playback_differences(
        &self,
    ) -> impl Iterator<Item = crate::authoring::saved_parameters::sampler::SamplerPlaybackDifference>
    {
        crate::authoring::saved_parameters::sampler::playback_differences(&self.definition)
    }
    /// Envelope curve execution differences exposed by the conversion receipt
    /// (ADR-0105). Values remain unchanged; this does not certify runtime admission.
    pub fn envelope_playback_differences(
        &self,
    ) -> impl Iterator<Item = crate::authoring::saved_parameters::envelope::EnvelopePlaybackDifference>
    {
        crate::authoring::saved_parameters::envelope::playback_differences(&self.definition)
    }
    /// DSP execution differences exposed by the conversion receipt where V2
    /// fixes a V1 DSP defect or aligns algorithmic latency. Values remain
    /// unchanged; this does not certify runtime admission.
    pub fn dsp_playback_differences(
        &self,
    ) -> impl Iterator<Item = crate::authoring::saved_parameters::dsp_differences::DspPlaybackDifference>
    {
        crate::authoring::saved_parameters::dsp_differences::playback_differences_with_connections(
            &self.definition,
            self.connections,
        )
    }
    pub fn sampler(&self) -> Option<&LegacyOpenSamplerReport> {
        self.sampler.as_ref()
    }
}

#[derive(Debug)]
#[must_use]
pub struct LegacyOpenVoiceTopologyReport {
    edges: Vec<GraphEdge>,
    output: Option<GraphEndpoint>,
    terminal: Option<NodeId>,
    left: Option<GraphEndpoint>,
    right: Option<GraphEndpoint>,
    order: Vec<NodeId>,
    allocation: AllocationState,
    resolutions: Vec<LegacyConnectionResolution>,
}
impl LegacyOpenVoiceTopologyReport {
    pub fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }
    pub fn output(&self) -> Option<&GraphEndpoint> {
        self.output.as_ref()
    }
    pub const fn terminal(&self) -> Option<NodeId> {
        self.terminal
    }
    pub fn left(&self) -> Option<&GraphEndpoint> {
        self.left.as_ref()
    }
    pub fn right(&self) -> Option<&GraphEndpoint> {
        self.right.as_ref()
    }
    pub fn processing_order(&self) -> &[NodeId] {
        &self.order
    }
    pub fn allocation(&self) -> &AllocationState {
        &self.allocation
    }
    pub fn resolutions(&self) -> &[LegacyConnectionResolution] {
        &self.resolutions
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyOpenEffectOrderReport {
    order: Vec<NodeId>,
    rows: Vec<LegacyEffectOrderResolution>,
    appended: Vec<NodeId>,
}
impl LegacyOpenEffectOrderReport {
    pub fn order(&self) -> &[NodeId] {
        &self.order
    }
    pub fn rows(&self) -> &[LegacyEffectOrderResolution] {
        &self.rows
    }
    pub fn appended_unlisted(&self) -> &[NodeId] {
        &self.appended
    }
}
#[derive(Debug)]
pub enum LegacyOpenGraphTopologyReport {
    Voice(LegacyOpenVoiceTopologyReport),
    Effects(LegacyOpenEffectOrderReport),
}
/// Data-only counterpart of the original-owner graph receipt.
/// ```compile_fail,E0599
/// use synth_project_v2::authoring::revision::DocumentRevisionOwner;
/// use synth_v1_import::authoring::saved_legacy_project::LegacyOpenVoiceTopologyReport;
/// fn bypass(report: &LegacyOpenVoiceTopologyReport, owner: &DocumentRevisionOwner) {
///     let _ = report.check_destination(owner);
/// }
/// ```
#[derive(Debug)]
#[must_use]
pub struct LegacyOpenGraphReport {
    graph: GraphId,
    role: DspGraphRole,
    modules: Vec<LegacyOpenModuleReport>,
    topology: LegacyOpenGraphTopologyReport,
}
impl LegacyOpenGraphReport {
    pub(crate) fn from_import(report: LegacyGraphReport) -> Self {
        let topology = match report.topology() {
            LegacyGraphTopologyReport::Voice(voice) => {
                LegacyOpenGraphTopologyReport::Voice(LegacyOpenVoiceTopologyReport {
                    edges: voice.edges().to_vec(),
                    output: voice.output().cloned(),
                    terminal: voice.voice_outputs().terminal(),
                    left: voice.voice_outputs().left().cloned(),
                    right: voice.voice_outputs().right().cloned(),
                    order: voice.processing_order().to_vec(),
                    allocation: voice.candidate_allocation().clone(),
                    resolutions: voice.resolutions().to_vec(),
                })
            }
            LegacyGraphTopologyReport::Effects(effects) => {
                LegacyOpenGraphTopologyReport::Effects(LegacyOpenEffectOrderReport {
                    order: effects.order().to_vec(),
                    rows: effects.rows().to_vec(),
                    appended: effects.appended_unlisted().to_vec(),
                })
            }
        };
        let (vowel_cv_targets, pitch_cv_targets, clock_targets): (
            std::collections::BTreeSet<NodeId>,
            std::collections::BTreeSet<(NodeId, String)>,
            std::collections::BTreeSet<NodeId>,
        ) = match report.topology() {
            LegacyGraphTopologyReport::Voice(voice) => (
                voice
                    .edges()
                    .iter()
                    .filter(|edge| edge.to.port.as_str() == "vowel_cv")
                    .map(|edge| edge.to.node)
                    .collect(),
                voice
                    .edges()
                    .iter()
                    .filter(|edge| matches!(edge.to.port.as_str(), "pitch_cv" | "freq_cv" | "fm"))
                    .map(|edge| (edge.to.node, edge.to.port.as_str().to_owned()))
                    .collect(),
                voice
                    .edges()
                    .iter()
                    .filter(|edge| edge.to.port.as_str() == "clock")
                    .map(|edge| edge.to.node)
                    .collect(),
            ),
            LegacyGraphTopologyReport::Effects(_) => (
                std::collections::BTreeSet::new(),
                std::collections::BTreeSet::new(),
                std::collections::BTreeSet::new(),
            ),
        };
        Self {
            graph: report.graph(),
            role: report.role(),
            modules: report
                .modules()
                .modules()
                .iter()
                .map(|module| {
                    let pitch_port = match module.definition() {
                        synth_project_v2::graph::NodeDefinition::SubOscillator(_)
                        | synth_project_v2::graph::NodeDefinition::AmFormant(_)
                        | synth_project_v2::graph::NodeDefinition::PadSynth(_)
                        | synth_project_v2::graph::NodeDefinition::GranularOsc(_) => {
                            Some("pitch_cv")
                        }
                        synth_project_v2::graph::NodeDefinition::AdditiveOsc(_)
                        | synth_project_v2::graph::NodeDefinition::RingMod(_)
                        | synth_project_v2::graph::NodeDefinition::FractalOsc(_) => Some("freq_cv"),
                        synth_project_v2::graph::NodeDefinition::WavetableOscillator(_) => {
                            Some("fm")
                        }
                        _ => None,
                    };
                    let pitch_cv_connected = pitch_port.is_some_and(|port| {
                        pitch_cv_targets.contains(&(module.node(), port.to_owned()))
                    });
                    // Instrument graphs lower LFOs into voice scope, not global beat-lock scope.
                    let connections =
                        crate::authoring::saved_parameters::dsp_differences::ModuleConnectionContext {
                            vowel_cv_connected: vowel_cv_targets.contains(&module.node()),
                            pitch_cv_connected,
                            clock_connected: clock_targets.contains(&module.node()),
                            global_retrigger_connected: false,
                        };
                    LegacyOpenModuleReport::from_import(module, connections)
                })
                .collect(),
            topology,
        }
    }
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub const fn role(&self) -> DspGraphRole {
        self.role
    }
    pub fn modules(&self) -> &[LegacyOpenModuleReport] {
        &self.modules
    }
    pub fn topology(&self) -> &LegacyOpenGraphTopologyReport {
        &self.topology
    }
}
