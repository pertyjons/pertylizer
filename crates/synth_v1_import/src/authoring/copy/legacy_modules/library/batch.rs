//! Exact graph-set admission, all roles staged against one real destination.
use super::super::{
    bound::AdmittedBoundLegacyModules,
    effects::{LegacyEffectOrderCount, LegacyEffectOrderResolution, ProjectedEffectOrder},
};
use super::*;
use crate::authoring::{
    saved_modules::SavedModuleSourceKey, saved_parameters::LegacyParameterLookup,
};
use synth_project_v2::{
    editor::NodeLayout,
    graph::{DspGraphRole, GraphNode},
    identity::NodeId,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyGraphCount(usize);
impl LegacyGraphCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyGraphSetLimits {
    pub graphs: LegacyGraphCount,
    pub order: LegacyEffectOrderCount,
}
#[derive(Debug, Error)]
pub enum LegacyGraphSetError {
    #[error(transparent)]
    Library(#[from] LegacyLibraryGraphError),
    #[error("graph set requires {required:?}, capacity {limit:?}")]
    Count {
        required: LegacyGraphCount,
        limit: LegacyGraphCount,
    },
    #[error("graph {graph}: {reason}")]
    Graph {
        graph: GraphId,
        reason: &'static str,
    },
}
type BatchResult<T> = std::result::Result<T, LegacyGraphSetError>;
fn bad(graph: GraphId, reason: &'static str) -> LegacyGraphSetError {
    LegacyGraphSetError::Graph { graph, reason }
}
#[derive(Debug)]
pub enum LegacyGraphTopologyInput {
    Voice(SavedLegacyConnections),
    Effects(Vec<SavedModuleSourceKey>),
}
#[derive(Debug)]
#[must_use]
pub struct LegacyGraphInput {
    pub graph: GraphId,
    pub contexts: Vec<SavedNativeModuleContext>,
    pub effective: Vec<SavedNativeModuleEffective>,
    pub layout: GraphLayout,
    pub topology: LegacyGraphTopologyInput,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyLibraryGraphSetPlan {
    library: StagedLibrary,
    graphs: BTreeMap<GraphId, (DspGraphRole, LegacyModuleIdentityPlan)>,
    allocation: AllocationState,
    limits: LegacyGraphSetLimits,
}
pub trait LegacyBatchPlanExt {
    fn plan_legacy_library_graph_set(
        &self,
        sources: Vec<SavedNativeModules>,
        metadata: LegacyBundleMetadata,
        waves: Vec<LegacyWaveCapture>,
        library_limits: LegacyLibraryLimits,
        limits: LegacyGraphSetLimits,
    ) -> BatchResult<LegacyLibraryGraphSetPlan>;
}
impl LegacyBatchPlanExt for DocumentRevisionOwner {
    fn plan_legacy_library_graph_set(
        &self,
        sources: Vec<SavedNativeModules>,
        metadata: LegacyBundleMetadata,
        waves: Vec<LegacyWaveCapture>,
        library_limits: LegacyLibraryLimits,
        limits: LegacyGraphSetLimits,
    ) -> BatchResult<LegacyLibraryGraphSetPlan> {
        let destination = self.snapshot();
        let sorted = validate_sources(destination.document().data(), sources, limits)?;
        let library = stage_library(destination, metadata, waves, library_limits)?;
        LegacyLibraryGraphSetPlan::capture_sorted(library, sorted, limits)
    }
}
fn validate_sources(
    candidate: &ProjectCandidate,
    sources: Vec<SavedNativeModules>,
    limits: LegacyGraphSetLimits,
) -> BatchResult<BTreeMap<GraphId, (DspGraphRole, SavedNativeModules)>> {
    let required = LegacyGraphCount::new(sources.len());
    if required > limits.graphs {
        return Err(LegacyGraphSetError::Count {
            required,
            limit: limits.graphs,
        });
    }
    let mut sorted = BTreeMap::new();
    for source in sources {
        let graph = source.graph();
        let capture = candidate
            .dsp_graph_captures()
            .find(|c| c.graph().id == graph)
            .ok_or_else(|| bad(graph, "source graph is absent from captured destination"))?;
        if !capture.graph().nodes.is_empty()
            || !capture.graph().edges.is_empty()
            || capture.graph().output.is_some()
        {
            return Err(bad(graph, "destination graph must be empty"));
        }
        if sorted.insert(graph, (capture.role(), source)).is_some() {
            return Err(bad(graph, "duplicate source graph"));
        }
    }
    Ok(sorted)
}
impl LegacyLibraryGraphSetPlan {
    pub(super) fn capture_staged(
        library: StagedLibrary,
        sources: Vec<SavedNativeModules>,
        limits: LegacyGraphSetLimits,
    ) -> BatchResult<Self> {
        let sorted = validate_sources(&library.candidate, sources, limits)?;
        Self::capture_sorted(library, sorted, limits)
    }
    fn capture_sorted(
        library: StagedLibrary,
        sorted: BTreeMap<GraphId, (DspGraphRole, SavedNativeModules)>,
        limits: LegacyGraphSetLimits,
    ) -> BatchResult<Self> {
        let mut allocation = library.allocation.clone();
        let mut graphs = BTreeMap::new();
        for (graph, (role, source)) in sorted {
            let plan = LegacyModuleIdentityPlan::capture_in_candidate(
                library.destination.clone(),
                source,
                allocation,
                &library.candidate,
            )
            .map_err(LegacyLibraryGraphError::from)?;
            allocation = plan.candidate_allocation().clone();
            let _previous = graphs.insert(graph, (role, plan));
        }
        Ok(LegacyLibraryGraphSetPlan {
            library,
            graphs,
            allocation,
            limits,
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyOrderedGraphReport {
    projection: ProjectedEffectOrder,
}
impl LegacyOrderedGraphReport {
    pub fn order(&self) -> &[NodeId] {
        &self.projection.order
    }
    pub fn rows(&self) -> &[LegacyEffectOrderResolution] {
        &self.projection.rows
    }
    pub fn appended_unlisted(&self) -> &[NodeId] {
        &self.projection.appended
    }
}
#[derive(Debug)]
pub enum LegacyGraphTopologyReport {
    Voice(PreparedLegacyVoiceTopology),
    Effects(LegacyOrderedGraphReport),
}
#[derive(Debug)]
#[must_use]
pub struct LegacyGraphReport {
    graph: GraphId,
    role: DspGraphRole,
    modules: AdmittedBoundLegacyModules,
    topology: LegacyGraphTopologyReport,
}
impl LegacyGraphReport {
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub const fn role(&self) -> DspGraphRole {
        self.role
    }
    pub fn modules(&self) -> &AdmittedBoundLegacyModules {
        &self.modules
    }
    pub fn topology(&self) -> &LegacyGraphTopologyReport {
        &self.topology
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyGraphSet {
    snapshot: PreparedDocumentSnapshot,
    library: Arc<LegacyLibraryReport>,
    graphs: Vec<LegacyGraphReport>,
}
impl PreparedLegacyGraphSet {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        &self.snapshot
    }
    pub fn library(&self) -> &LegacyLibraryReport {
        &self.library
    }
    pub fn graphs(&self) -> &[LegacyGraphReport] {
        &self.graphs
    }
    #[must_use = "commit one prepared snapshot and retain its complete graph/library reports"]
    pub fn into_parts(
        self,
    ) -> (
        PreparedDocumentSnapshot,
        Arc<LegacyLibraryReport>,
        Vec<LegacyGraphReport>,
    ) {
        (self.snapshot, self.library, self.graphs)
    }
}
impl LegacyLibraryGraphSetPlan {
    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.graphs.values().map(|(_, plan)| plan)
    }
    pub fn report(&self) -> &LegacyLibraryReport {
        &self.library.report
    }
    pub fn bindings(&self) -> &[LegacySamplerMapBinding] {
        &self.library.bindings
    }
    pub fn candidate_allocation(&self) -> &AllocationState {
        &self.allocation
    }
    pub(super) fn check_destination(&self, owner: &DocumentRevisionOwner) -> BatchResult<()> {
        if !owner.is_current(&self.library.destination) {
            return Err(LegacyLibraryGraphError::Identity(
                LegacyModuleIdentityError::DestinationNotCurrent,
            )
            .into());
        }
        Ok(())
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        inputs: Vec<LegacyGraphInput>,
    ) -> BatchResult<PreparedLegacyGraphSet> {
        self.prepare_preserving_layouts(owner, inputs, &std::collections::BTreeSet::new())
    }
    pub(super) fn prepare_preserving_layouts(
        &self,
        owner: &DocumentRevisionOwner,
        inputs: Vec<LegacyGraphInput>,
        preserved: &std::collections::BTreeSet<GraphId>,
    ) -> BatchResult<PreparedLegacyGraphSet> {
        self.prepare_finalized(owner, inputs, preserved, |_| Ok(()))
    }
    pub(crate) fn prepare_finalized<E>(
        &self,
        owner: &DocumentRevisionOwner,
        inputs: Vec<LegacyGraphInput>,
        preserved: &std::collections::BTreeSet<GraphId>,
        finalize: impl FnOnce(&mut ProjectCandidate) -> std::result::Result<(), E>,
    ) -> std::result::Result<PreparedLegacyGraphSet, E>
    where
        E: From<LegacyGraphSetError>,
    {
        let (mut candidate, reports) = self
            .build_candidate(owner, inputs, preserved)
            .map_err(E::from)?;
        finalize(&mut candidate)?;
        let snapshot = owner
            .prepare(
                self.library.destination.revision().expected(),
                candidate,
                self.library.assets.clone(),
            )
            .map_err(|e| LegacyLibraryGraphError::Revision(Box::new(e)))
            .map_err(LegacyGraphSetError::from)
            .map_err(E::from)?;
        Ok(PreparedLegacyGraphSet {
            snapshot,
            library: Arc::clone(&self.library.report),
            graphs: reports,
        })
    }
    fn build_candidate(
        &self,
        owner: &DocumentRevisionOwner,
        inputs: Vec<LegacyGraphInput>,
        preserved: &std::collections::BTreeSet<GraphId>,
    ) -> BatchResult<(ProjectCandidate, Vec<LegacyGraphReport>)> {
        self.check_destination(owner)?;
        if let Some(graph) = preserved.iter().find(|graph| {
            !self
                .graphs
                .get(graph)
                .is_some_and(|(role, _)| matches!(role, DspGraphRole::Master))
        }) {
            return Err(bad(
                *graph,
                "layout preservation requires a captured master graph",
            ));
        }
        let mut requested = BTreeMap::new();
        for input in inputs {
            let graph = input.graph;
            if !self.graphs.contains_key(&graph) {
                return Err(bad(graph, "extra graph request"));
            }
            if requested.insert(graph, input).is_some() {
                return Err(bad(graph, "duplicate graph request"));
            }
        }
        let mut candidate = self.library.candidate.clone();
        let mut allocation = self.allocation.clone();
        let mut reports = Vec::new();
        for (graph, (role, plan)) in &self.graphs {
            let mut input = requested
                .remove(graph)
                .ok_or_else(|| bad(*graph, "missing graph request"))?;
            if !input.layout.nodes.is_empty() || !input.layout.groups.is_empty() {
                return Err(LegacyLibraryGraphError::NonemptyLayout.into());
            }
            if !input.layout.targets_graph(*graph) {
                return Err(LegacyLibraryGraphError::LayoutScope {
                    layout: input.layout.id,
                    graph: *graph,
                }
                .into());
            }
            let lookup = if matches!(role, DspGraphRole::Master | DspGraphRole::Return) {
                LegacyParameterLookup::GlobalEffect
            } else {
                LegacyParameterLookup::Patch
            };
            if *role != DspGraphRole::Patch
                && plan.bindings().any(|b| !b.address().kind().is_effect())
            {
                return Err(bad(*graph, "ordered graph has non-effect declaration"));
            }
            let modules = plan
                .prepare_bound_modules_with_lookup(
                    &input.contexts,
                    &self.library.bindings,
                    LegacySamplerBindingCount::new(self.library.bindings.len()),
                    &self.library.sampling,
                    lookup,
                )
                .map_err(LegacyLibraryGraphError::from)?
                .admit(&input.effective)
                .map_err(LegacyLibraryGraphError::from)?;
            modules
                .check_source(plan)
                .map_err(LegacyLibraryGraphError::from)?;
            modules
                .check_destination(owner)
                .map_err(LegacyLibraryGraphError::from)?;
            let (topology, edges, output, order) = match (&input.topology, role) {
                (LegacyGraphTopologyInput::Voice(saved), DspGraphRole::Patch) => {
                    let topology = plan
                        .prepare_staged_voice_topology(saved, &input.contexts, &allocation)
                        .map_err(LegacyBoundModuleError::from)
                        .map_err(LegacyLibraryGraphError::from)?;
                    allocation = topology.candidate_allocation().clone();
                    let edges = topology.edges().to_vec();
                    let output = topology.output().cloned();
                    let order = topology.processing_order().to_vec();
                    (
                        LegacyGraphTopologyReport::Voice(topology),
                        edges,
                        output,
                        order,
                    )
                }
                (LegacyGraphTopologyInput::Effects(rows), role) if *role != DspGraphRole::Patch => {
                    if rows.len() > self.limits.order.get() {
                        return Err(bad(*graph, "effect order exceeds capacity"));
                    }
                    let projection = plan
                        .project_effect_order(rows)
                        .map_err(LegacyLibraryGraphError::from)?;
                    let order = projection.order.clone();
                    (
                        LegacyGraphTopologyReport::Effects(LegacyOrderedGraphReport { projection }),
                        Vec::new(),
                        None,
                        order,
                    )
                }
                _ => {
                    return Err(bad(
                        *graph,
                        "topology kind disagrees with captured graph role",
                    ));
                }
            };
            let nodes = modules
                .modules()
                .iter()
                .map(|m| GraphNode {
                    id: m.node(),
                    description: m.description().to_owned(),
                    definition: m.definition().clone(),
                })
                .collect();
            input.layout.nodes = modules
                .modules()
                .iter()
                .map(|m| NodeLayout {
                    node: m.node(),
                    position: m.position(),
                })
                .collect();
            let preserved_layout = if preserved.contains(graph) {
                candidate
                    .editor
                    .layouts
                    .iter_mut()
                    .find(|layout| layout.targets_graph(*graph))
            } else {
                None
            };
            if let Some(layout) = preserved_layout {
                if !layout.nodes.is_empty() {
                    return Err(bad(
                        *graph,
                        "captured preserved layout already has node positions",
                    ));
                }
                layout.nodes = std::mem::take(&mut input.layout.nodes);
            } else {
                let authority = AllocationAuthority::open(allocation);
                let mut batch = authority.begin();
                input.layout.id = batch.allocate().map_err(LegacyLibraryGraphError::from)?;
                allocation = batch
                    .candidate_snapshot(&authority)
                    .map_err(LegacyLibraryGraphError::from)?;
                candidate.editor.layouts.push(input.layout);
            }
            install(
                &mut candidate,
                GraphDefinition {
                    id: *graph,
                    nodes,
                    edges,
                    output,
                },
                &order,
            )?;
            reports.push(LegacyGraphReport {
                graph: *graph,
                role: *role,
                modules,
                topology,
            });
        }
        candidate.allocation = allocation;
        candidate.sampling = self.library.sampling.clone();
        Ok((candidate, reports))
    }
}
