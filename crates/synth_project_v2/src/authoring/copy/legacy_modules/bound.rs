//! Whole captured native/sampler module admission and checked voice graph composition.
//! Value/reference agreement and structural topology do not qualify complete DSP,
//! performance or original PCM provenance, and confer no publication authority.
use super::connections::{
    LegacyConnectionError, PreparedLegacyVoiceTopology, SavedLegacyConnections,
};
use super::{LegacyModuleIdentityError, LegacyModuleIdentityPlan};
use crate::{
    authoring::{
        copy::legacy_sampler::{
            LegacySamplerBindingCount, LegacySamplerBindingError, LegacySamplerBindingPlan,
            LegacySamplerMapBinding,
        },
        revision::{DocumentRevisionOwner, ProjectSnapshot},
        saved_modules::{
            DefaultedModuleField, SavedModuleError, SavedModuleHeader, SavedModuleSourceKey,
            SavedNativeModuleContext, SavedNativeModuleEffective,
        },
        saved_parameters::{
            AdmittedSavedNativeParameters, LegacyParameterLookup, SavedNativeParameterDraft,
            SavedParameterError,
            global_effects::{IgnoredGlobalParameter, prepare_reported_global_effect_parameters},
            matrix::{self, MatrixBindings, SavedMatrixDraft},
            prepare_saved_native_parameters,
            sampler::{
                AdmittedSavedSamplerParameters, SavedSamplerError, SavedSamplerParameterDraft,
            },
        },
    },
    editor::{CanvasPosition, NodeLayout},
    graph::{GraphDefinition, GraphNode, NodeDefinition},
    identity::{AllocationState, GraphId, NodeId},
    sampling::SamplingData,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_core::params::ModuleType;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LegacyBoundModuleError {
    #[error(transparent)]
    Identity(#[from] LegacyModuleIdentityError),
    #[error(transparent)]
    Modules(#[from] SavedModuleError),
    #[error(transparent)]
    Parameters(#[from] SavedParameterError),
    #[error("node {node}: {source}")]
    Sampler {
        node: NodeId,
        #[source]
        source: SavedSamplerError,
    },
    #[error(transparent)]
    Connections(#[from] LegacyConnectionError),
    #[error(transparent)]
    Bindings(#[from] LegacySamplerBindingError),
}
type Result<T> = std::result::Result<T, LegacyBoundModuleError>;
fn input(graph: GraphId, node: NodeId, reason: &'static str) -> LegacyBoundModuleError {
    SavedModuleError::Input {
        graph,
        field: node.to_string(),
        reason,
    }
    .into()
}
#[derive(Debug)]
enum DraftParameters {
    Native(SavedNativeParameterDraft),
    Sampler(SavedSamplerParameterDraft),
    Matrix(SavedMatrixDraft),
}
#[derive(Debug)]
#[must_use]
pub struct BoundLegacyModuleDraft {
    header: SavedModuleHeader,
    parameters: DraftParameters,
    ignored_global: Vec<IgnoredGlobalParameter>,
}
macro_rules! header_accessors {
    () => {
        pub fn source(&self) -> &SavedModuleSourceKey {
            &self.header.source
        }
        pub const fn node(&self) -> NodeId {
            self.header.node
        }
        pub const fn kind(&self) -> ModuleType {
            self.header.kind
        }
        pub fn description(&self) -> &str {
            &self.header.description
        }
        pub const fn position(&self) -> CanvasPosition {
            self.header.position
        }
        pub fn defaulted_fields(&self) -> &[DefaultedModuleField] {
            &self.header.defaulted
        }
        pub fn ignored_global_parameters(&self) -> &[IgnoredGlobalParameter] {
            &self.ignored_global
        }
    };
}
impl BoundLegacyModuleDraft {
    header_accessors!();
    pub fn definition(&self) -> &NodeDefinition {
        match &self.parameters {
            DraftParameters::Native(p) => p.definition(),
            DraftParameters::Sampler(p) => p.definition(),
            DraftParameters::Matrix(p) => p.definition(),
        }
    }
    pub fn native_parameters(&self) -> Option<&SavedNativeParameterDraft> {
        match &self.parameters {
            DraftParameters::Native(p) => Some(p),
            DraftParameters::Sampler(_) | DraftParameters::Matrix(_) => None,
        }
    }
    pub fn sampler_parameters(&self) -> Option<&SavedSamplerParameterDraft> {
        match &self.parameters {
            DraftParameters::Sampler(p) => Some(p),
            DraftParameters::Native(_) | DraftParameters::Matrix(_) => None,
        }
    }
    pub fn matrix_resolutions(
        &self,
    ) -> Option<&[crate::authoring::saved_parameters::SavedParameterResolution]> {
        match &self.parameters {
            DraftParameters::Matrix(p) => Some(p.resolutions()),
            _ => None,
        }
    }
    pub fn matrix_defaulted_fields(&self) -> Option<&[String]> {
        match &self.parameters {
            DraftParameters::Matrix(p) => Some(p.defaulted_fields()),
            _ => None,
        }
    }
}
#[derive(Debug)]
struct Capture {
    graph: GraphId,
    allocation: AllocationState,
    token: Arc<()>,
    destination: ProjectSnapshot,
}
impl Capture {
    fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        if Arc::ptr_eq(&self.token, &plan.token) {
            Ok(())
        } else {
            Err(LegacyModuleIdentityError::ForeignSourceToken.into())
        }
    }
    fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        if owner.is_current(&self.destination) {
            Ok(())
        } else {
            Err(LegacyModuleIdentityError::DestinationNotCurrent.into())
        }
    }
}
#[derive(Debug)]
#[must_use]
pub struct BoundLegacyModuleBatchDraft {
    capture: Capture,
    modules: Vec<BoundLegacyModuleDraft>,
}
impl BoundLegacyModuleBatchDraft {
    pub fn modules(&self) -> &[BoundLegacyModuleDraft] {
        &self.modules
    }
    pub const fn graph(&self) -> GraphId {
        self.capture.graph
    }
    pub fn candidate_allocation(&self) -> &AllocationState {
        &self.capture.allocation
    }
    pub fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        self.capture.check_source(plan)
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        self.capture.check_destination(owner)
    }
    /// Exact whole-batch agreement under the same trusted host-snapshot law as the old path.
    pub fn admit(
        self,
        effective: &[SavedNativeModuleEffective],
    ) -> Result<AdmittedBoundLegacyModules> {
        let expected: BTreeSet<_> = self
            .modules
            .iter()
            .map(BoundLegacyModuleDraft::node)
            .collect();
        let mut actual = BTreeMap::new();
        for snapshot in effective {
            if !expected.contains(&snapshot.node) {
                return Err(input(
                    self.graph(),
                    snapshot.node,
                    "foreign effective snapshot node",
                ));
            }
            if actual.insert(snapshot.node, &snapshot.parameters).is_some() {
                return Err(input(
                    self.graph(),
                    snapshot.node,
                    "duplicate effective snapshot node",
                ));
            }
        }
        let mut modules = Vec::new();
        for module in self.modules {
            let node = module.header.node;
            let snapshot = actual.get(&node).ok_or_else(|| {
                input(self.capture.graph, node, "missing effective snapshot node")
            })?;
            let parameters = match module.parameters {
                DraftParameters::Native(p) => AdmittedParameters::Native(p.admit(snapshot)?),
                DraftParameters::Matrix(p) => AdmittedParameters::Matrix(p.admit(snapshot)?),
                DraftParameters::Sampler(p) => AdmittedParameters::Sampler(
                    p.admit(snapshot)
                        .map_err(|source| LegacyBoundModuleError::Sampler { node, source })?,
                ),
            };
            modules.push(AdmittedBoundLegacyModule {
                header: module.header,
                parameters,
                ignored_global: module.ignored_global,
            });
        }
        Ok(AdmittedBoundLegacyModules {
            capture: self.capture,
            modules,
        })
    }
}
#[derive(Debug)]
enum AdmittedParameters {
    Native(AdmittedSavedNativeParameters),
    Sampler(AdmittedSavedSamplerParameters),
    Matrix(SavedMatrixDraft),
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedBoundLegacyModule {
    header: SavedModuleHeader,
    parameters: AdmittedParameters,
    ignored_global: Vec<IgnoredGlobalParameter>,
}
impl AdmittedBoundLegacyModule {
    header_accessors!();
    pub fn definition(&self) -> &NodeDefinition {
        match &self.parameters {
            AdmittedParameters::Native(p) => p.definition(),
            AdmittedParameters::Sampler(p) => p.definition(),
            AdmittedParameters::Matrix(p) => p.definition(),
        }
    }
    pub(crate) fn source_parameter_resolutions(
        &self,
    ) -> &[crate::authoring::saved_parameters::SavedParameterResolution] {
        match &self.parameters {
            AdmittedParameters::Native(p) => p.resolutions(),
            AdmittedParameters::Sampler(p) => p.draft().resolutions(),
            AdmittedParameters::Matrix(p) => p.resolutions(),
        }
    }
    pub(crate) fn source_defaulted_parameters(&self) -> &[String] {
        match &self.parameters {
            AdmittedParameters::Native(p) => p.defaulted_fields(),
            AdmittedParameters::Sampler(p) => p.draft().defaulted_fields(),
            AdmittedParameters::Matrix(p) => p.defaulted_fields(),
        }
    }
    pub fn native_parameters(&self) -> Option<&AdmittedSavedNativeParameters> {
        match &self.parameters {
            AdmittedParameters::Native(p) => Some(p),
            AdmittedParameters::Sampler(_) | AdmittedParameters::Matrix(_) => None,
        }
    }
    pub fn sampler_parameters(&self) -> Option<&AdmittedSavedSamplerParameters> {
        match &self.parameters {
            AdmittedParameters::Sampler(p) => Some(p),
            AdmittedParameters::Native(_) | AdmittedParameters::Matrix(_) => None,
        }
    }
    pub fn matrix_resolutions(
        &self,
    ) -> Option<&[crate::authoring::saved_parameters::SavedParameterResolution]> {
        match &self.parameters {
            AdmittedParameters::Matrix(p) => Some(p.resolutions()),
            _ => None,
        }
    }
    pub fn matrix_defaulted_fields(&self) -> Option<&[String]> {
        match &self.parameters {
            AdmittedParameters::Matrix(p) => Some(p.defaulted_fields()),
            _ => None,
        }
    }
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedBoundLegacyModules {
    capture: Capture,
    modules: Vec<AdmittedBoundLegacyModule>,
}
impl AdmittedBoundLegacyModules {
    pub fn modules(&self) -> &[AdmittedBoundLegacyModule] {
        &self.modules
    }
    pub fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        self.capture.check_source(plan)
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        self.capture.check_destination(owner)
    }
    /// Whole candidate graph/asset/revision admission is still mandatory.
    #[must_use = "attach declarations and layouts with the same captured allocation floor"]
    pub fn into_parts(self) -> (GraphId, AllocationState, Vec<GraphNode>, Vec<NodeLayout>) {
        let mut nodes = Vec::new();
        let mut layouts = Vec::new();
        for module in self.modules {
            let definition = match module.parameters {
                AdmittedParameters::Native(p) => p.into_definition(),
                AdmittedParameters::Sampler(p) => p.into_definition(),
                AdmittedParameters::Matrix(p) => p.into_definition(),
            };
            nodes.push(GraphNode {
                id: module.header.node,
                description: module.header.description,
                definition,
            });
            layouts.push(NodeLayout {
                node: module.header.node,
                position: module.header.position,
            });
        }
        (self.capture.graph, self.capture.allocation, nodes, layouts)
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyBoundVoiceGraph {
    modules: BoundLegacyModuleBatchDraft,
    topology: PreparedLegacyVoiceTopology,
}
impl PreparedLegacyBoundVoiceGraph {
    pub fn modules(&self) -> &BoundLegacyModuleBatchDraft {
        &self.modules
    }
    pub fn topology(&self) -> &PreparedLegacyVoiceTopology {
        &self.topology
    }
    pub fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        self.modules.check_source(plan)?;
        self.topology.check_source(plan)?;
        Ok(())
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        self.modules.check_destination(owner)?;
        self.topology.check_destination(owner)?;
        Ok(())
    }
    pub fn admit(
        self,
        effective: &[SavedNativeModuleEffective],
    ) -> Result<AdmittedLegacyBoundVoiceGraph> {
        Ok(AdmittedLegacyBoundVoiceGraph {
            modules: self.modules.admit(effective)?,
            topology: self.topology,
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedLegacyBoundVoiceGraph {
    modules: AdmittedBoundLegacyModules,
    topology: PreparedLegacyVoiceTopology,
}
impl AdmittedLegacyBoundVoiceGraph {
    pub fn modules(&self) -> &AdmittedBoundLegacyModules {
        &self.modules
    }
    pub fn topology(&self) -> &PreparedLegacyVoiceTopology {
        &self.topology
    }
    pub fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        self.modules.check_source(plan)?;
        self.topology.check_source(plan)?;
        Ok(())
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        self.modules.check_destination(owner)?;
        self.topology.check_destination(owner)?;
        Ok(())
    }
    /// Attach graph/layouts and the topology's final edge-inclusive allocation floor together.
    #[must_use = "attach graph and layouts with the retained topology and allocation proof"]
    pub fn into_parts(
        self,
    ) -> (
        GraphDefinition,
        Vec<NodeLayout>,
        PreparedLegacyVoiceTopology,
    ) {
        let (id, _node_floor, nodes, layouts) = self.modules.into_parts();
        let graph = GraphDefinition {
            id,
            nodes,
            edges: self.topology.edges().to_vec(),
            output: self.topology.output().cloned(),
        };
        (graph, layouts, self.topology)
    }
}
impl LegacyModuleIdentityPlan {
    pub fn prepare_bound_modules(
        &self,
        contexts: &[SavedNativeModuleContext],
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
    ) -> Result<BoundLegacyModuleBatchDraft> {
        self.prepare_bound_modules_with_sampling(
            contexts,
            declarations,
            limit,
            &self.destination.document().data().sampling,
        )
    }
    pub(super) fn prepare_bound_modules_with_sampling(
        &self,
        contexts: &[SavedNativeModuleContext],
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
        sampling: &SamplingData,
    ) -> Result<BoundLegacyModuleBatchDraft> {
        self.prepare_bound_modules_with_lookup(
            contexts,
            declarations,
            limit,
            sampling,
            LegacyParameterLookup::Patch,
        )
    }
    pub(super) fn prepare_bound_modules_with_lookup(
        &self,
        contexts: &[SavedNativeModuleContext],
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
        sampling: &SamplingData,
        lookup: LegacyParameterLookup,
    ) -> Result<BoundLegacyModuleBatchDraft> {
        self.check_contexts(contexts)?;
        let required = LegacySamplerBindingCount::new(declarations.len());
        if required.get() > limit.get() {
            return Err(LegacySamplerBindingError::Count { required, limit }.into());
        }
        let matrix_bindings = contexts
            .iter()
            .any(|c| c.kind == ModuleType::ModMatrix)
            .then(|| MatrixBindings::capture(self, contexts))
            .transpose()?;
        let modules = self
            .source
            .prepare_with(contexts, |input, context| -> Result<_> {
                let mut ignored_global = Vec::new();
                let parameters = if lookup == LegacyParameterLookup::GlobalEffect {
                    let (draft, ignored) = prepare_reported_global_effect_parameters(
                        context.node,
                        context.kind,
                        &context.constructor,
                        &context.descriptor,
                        &input.parameters,
                    )?
                    .into_parts();
                    ignored_global = ignored;
                    DraftParameters::Native(draft)
                } else if context.kind == ModuleType::ModMatrix {
                    let bindings =
                        matrix_bindings
                            .as_ref()
                            .ok_or_else(|| SavedModuleError::Input {
                                graph: self.graph(),
                                field: context.node.to_string(),
                                reason: "missing captured matrix index",
                            })?;
                    DraftParameters::Matrix(matrix::prepare(
                        context.node,
                        &context.constructor,
                        &context.descriptor,
                        &input.parameters,
                        Arc::clone(bindings),
                    )?)
                } else if context.kind == ModuleType::Sampler {
                    let prepare = || -> std::result::Result<_, SavedSamplerError> {
                        let sampler = LegacySamplerBindingPlan::capture_sampling(
                            self.destination.clone(),
                            input.parameters,
                            declarations,
                            limit,
                            sampling,
                        )?;
                        sampler.prepare_sampler_parameters(
                            context.node,
                            &context.constructor,
                            &context.descriptor,
                        )
                    };
                    DraftParameters::Sampler(prepare().map_err(|source| {
                        LegacyBoundModuleError::Sampler {
                            node: context.node,
                            source,
                        }
                    })?)
                } else {
                    DraftParameters::Native(prepare_saved_native_parameters(
                        context.node,
                        context.kind,
                        &context.constructor,
                        &context.descriptor,
                        &input.parameters,
                        LegacyParameterLookup::Patch,
                    )?)
                };
                Ok(BoundLegacyModuleDraft {
                    header: input.header,
                    parameters,
                    ignored_global,
                })
            })?;
        Ok(BoundLegacyModuleBatchDraft {
            capture: Capture {
                graph: self.graph(),
                allocation: self.allocation.clone(),
                token: Arc::clone(&self.token),
                destination: self.destination.clone(),
            },
            modules,
        })
    }
    pub fn prepare_bound_voice_graph(
        &self,
        saved: &SavedLegacyConnections,
        contexts: &[SavedNativeModuleContext],
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
    ) -> Result<PreparedLegacyBoundVoiceGraph> {
        self.prepare_bound_voice_graph_with_sampling(
            saved,
            contexts,
            declarations,
            limit,
            &self.destination.document().data().sampling,
        )
    }
    pub(super) fn prepare_bound_voice_graph_with_sampling(
        &self,
        saved: &SavedLegacyConnections,
        contexts: &[SavedNativeModuleContext],
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
        sampling: &SamplingData,
    ) -> Result<PreparedLegacyBoundVoiceGraph> {
        let modules =
            self.prepare_bound_modules_with_sampling(contexts, declarations, limit, sampling)?;
        let topology = self.prepare_captured_voice_topology(saved, contexts)?;
        Ok(PreparedLegacyBoundVoiceGraph { modules, topology })
    }
}
