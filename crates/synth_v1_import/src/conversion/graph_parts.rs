//! Best-effort root ModuleState and ConnectionState conversion.
//! Parent conversion owns graph output, chain order, metadata and publication.
pub mod effect_chain;
mod reporting;
mod standalone;
use super::{
    catalogue::Catalogue,
    parameter_object::{
        ParameterObjectError, ParameterTarget, ParameterTrace, convert_module_parameters,
    },
    parameters::decimal_changed,
    project::{
        ProjectRecordKind, graph_field_anchor, graph_field_path, graph_record_fields,
        graph_unit_variant_path,
    },
    report::{DiagnosticNumber, Normalization, NumericEvidence, Omission, ReportError},
    source::{ConversionSourceKind, JsonPointer, SourceDocument, StandaloneSourceKind},
};
use crate::authoring::{
    copy::legacy_modules::{LegacyModuleAddress, connections::LegacyConnectionCount},
    saved_modules::SavedModuleCount,
    saved_parameters::LegacyParameterLookup,
};
pub(crate) use reporting::graph_location;
use serde_json::value::RawValue;
pub use standalone::{
    StandaloneGraphConversion, convert_standalone_patch_graphs, convert_standalone_template_graph,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_core::{PortDirection, params::ModuleType};
use synth_project_v2::{
    authoring::AllocationBatch,
    editor::{CanvasPosition, NodeLayout},
    graph::{GraphEdge, GraphEndpoint, GraphNode},
    identity::{AllocationError, EdgeId, GraphId, NodeId},
    values::{CanvasCoordinate, PortKey, ValueError},
};

type Fields<'a> = BTreeMap<String, &'a RawValue>;
#[derive(Debug, Clone, Copy)]
pub struct GraphSourceLimits {
    pub modules: SavedModuleCount,
    pub connections: LegacyConnectionCount,
}
#[derive(Debug, thiserror::Error)]
pub enum GraphConversionError {
    #[error("unhosted graph conversion requires an actual standalone GroupTemplate source")]
    UnhostedSource,
    #[error("voice and effect destinations must be distinct")]
    DestinationAlias,
    #[error("conversion of known source kind {0:?} is not implemented yet")]
    PendingKind(ModuleType),
    #[error("source graph pool exceeds its trusted row limit")]
    Limit,
    #[error("source capture or graph scope does not match the binding")]
    SourceContext,
    #[error("source voice topology replay failed")]
    SourceTopology,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Parameters(#[from] ParameterObjectError),
    #[error(transparent)]
    Sampler(#[from] super::sampler::SamplerError),
    #[error(transparent)]
    Script(#[from] super::scripts::ScriptConversionError),
    #[error(transparent)]
    Matrix(#[from] super::matrix::MatrixConversionError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error(transparent)]
    Report(#[from] ReportError),
}
/// Distinct graph destinations; the final trace requires one instrument to own
/// this exact patch/channel pair. Neither graph output nor insert order is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct InstrumentGraphTargets {
    voice: GraphId,
    effects: GraphId,
}
impl InstrumentGraphTargets {
    pub fn new(voice: GraphId, effects: GraphId) -> Result<Self, GraphConversionError> {
        if voice == effects {
            return Err(GraphConversionError::DestinationAlias);
        }
        Ok(Self { voice, effects })
    }
    pub const fn voice(self) -> GraphId {
        self.voice
    }
    pub const fn effects(self) -> GraphId {
        self.effects
    }
    fn for_kind(self, kind: ModuleType) -> GraphId {
        if kind.is_voice_module() {
            self.voice
        } else {
            self.effects
        }
    }
}
/// Native ownership, separate from the V1 voice/effect classification.
#[derive(Debug, Clone, Copy)]
enum GraphTargets {
    Instrument(InstrumentGraphTargets),
    Unhosted(GraphId),
}
impl GraphTargets {
    fn instrument(self) -> Option<InstrumentGraphTargets> {
        match self {
            Self::Instrument(targets) => Some(targets),
            Self::Unhosted(_) => None,
        }
    }
    fn primary(self) -> GraphId {
        match self {
            Self::Instrument(targets) => targets.voice(),
            Self::Unhosted(graph) => graph,
        }
    }
    fn for_kind(self, kind: ModuleType) -> GraphId {
        match self {
            Self::Instrument(targets) => targets.for_kind(kind),
            Self::Unhosted(graph) => graph,
        }
    }
    fn ids(self) -> impl Iterator<Item = GraphId> {
        match self {
            Self::Instrument(targets) => [Some(targets.voice()), Some(targets.effects())],
            Self::Unhosted(graph) => [Some(graph), None],
        }
        .into_iter()
        .flatten()
    }
}
trait GraphDestination: Copy {
    type Parts;
    fn mapping(self) -> GraphTargets;
    fn assemble(
        self,
        primary: Vec<GraphNode>,
        secondary: Vec<GraphNode>,
        edges: Vec<GraphEdge>,
        positions: Vec<NodeLayout>,
        bindings: GraphBindings,
    ) -> Result<Self::Parts, GraphConversionError>;
}
impl GraphDestination for InstrumentGraphTargets {
    type Parts = GraphParts;
    fn mapping(self) -> GraphTargets {
        GraphTargets::Instrument(self)
    }
    fn assemble(
        self,
        primary: Vec<GraphNode>,
        secondary: Vec<GraphNode>,
        edges: Vec<GraphEdge>,
        positions: Vec<NodeLayout>,
        bindings: GraphBindings,
    ) -> Result<Self::Parts, GraphConversionError> {
        Ok(GraphParts {
            voice: synth_project_v2::graph::GraphDefinition {
                id: self.voice(),
                nodes: primary,
                edges,
                output: None,
            },
            effects: synth_project_v2::graph::GraphDefinition {
                id: self.effects(),
                nodes: secondary,
                edges: Vec::new(),
                output: None,
            },
            positions,
            bindings,
        })
    }
}
#[derive(Clone, Copy)]
struct UnhostedTarget(GraphId);
impl GraphDestination for UnhostedTarget {
    type Parts = UnhostedGraphParts;
    fn mapping(self) -> GraphTargets {
        GraphTargets::Unhosted(self.0)
    }
    fn assemble(
        self,
        primary: Vec<GraphNode>,
        secondary: Vec<GraphNode>,
        edges: Vec<GraphEdge>,
        positions: Vec<NodeLayout>,
        bindings: GraphBindings,
    ) -> Result<Self::Parts, GraphConversionError> {
        if !secondary.is_empty() {
            return Err(GraphConversionError::SourceContext);
        }
        Ok(UnhostedGraphParts {
            graph: synth_project_v2::graph::GraphDefinition {
                id: self.0,
                nodes: primary,
                edges,
                output: None,
            },
            positions,
            bindings,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ModuleBinding {
    node: NodeId,
    graph: GraphId,
    kind: ModuleType,
}
impl ModuleBinding {
    pub const fn node(self) -> NodeId {
        self.node
    }
    pub const fn graph(self) -> GraphId {
        self.graph
    }
    pub const fn kind(self) -> ModuleType {
        self.kind
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleResolution {
    Retained(ModuleBinding),
    Omitted,
    Undeclared,
    InvalidAddress,
}
/// Source factory addresses for a single hosted grid. Kept separately from
/// instrument Patch targets so a grid cannot masquerade as a DSP graph pair.
#[derive(Debug)]
#[must_use]
pub(crate) struct ModGridModuleBindings {
    graph: GraphId,
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    declared: BTreeSet<LegacyModuleAddress>,
    nodes: BTreeMap<LegacyModuleAddress, ModuleBinding>,
}
impl ModGridModuleBindings {
    pub(crate) fn new(
        source: Arc<SourceDocument>,
        scope: JsonPointer,
        graph: GraphId,
        entries: impl IntoIterator<Item = (LegacyModuleAddress, ModuleType, Option<NodeId>)>,
    ) -> Result<Self, GraphConversionError> {
        let mut declared = BTreeSet::new();
        let mut nodes = BTreeMap::new();
        for (address, kind, node) in entries {
            if !declared.insert(address) {
                return Err(GraphConversionError::SourceContext);
            }
            if let Some(node) = node {
                nodes.insert(address, ModuleBinding { node, graph, kind });
            }
        }
        Ok(Self {
            graph,
            source,
            scope,
            declared,
            nodes,
        })
    }
    pub(crate) fn resolve(
        &self,
        source: &Arc<SourceDocument>,
        scope: &JsonPointer,
        address: &str,
    ) -> Result<ModuleResolution, GraphConversionError> {
        if !Arc::ptr_eq(source, &self.source) || scope != &self.scope {
            return Err(GraphConversionError::SourceContext);
        }
        let Ok(address) = address.parse::<LegacyModuleAddress>() else {
            return Ok(ModuleResolution::InvalidAddress);
        };
        Ok(if let Some(binding) = self.nodes.get(&address) {
            ModuleResolution::Retained(*binding)
        } else if self.declared.contains(&address) {
            ModuleResolution::Omitted
        } else {
            ModuleResolution::Undeclared
        })
    }
    pub(crate) fn binds(
        &self,
        source: &Arc<SourceDocument>,
        scope: &JsonPointer,
        graph: GraphId,
    ) -> bool {
        Arc::ptr_eq(source, &self.source) && scope == &self.scope && graph == self.graph
    }
}

/// Temporary source-scoped addresses, never persisted legacy identity.
#[derive(Debug)]
#[must_use]
pub struct GraphBindings {
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    targets: GraphTargets,
    declared: BTreeSet<LegacyModuleAddress>,
    nodes: BTreeMap<LegacyModuleAddress, ModuleBinding>,
    declaration_order: Vec<ModuleBinding>,
    source_voice_addresses: BTreeSet<LegacyModuleAddress>,
    source_gui_skipped_addresses: BTreeSet<LegacyModuleAddress>,
}
pub(crate) enum SourceVoiceWinner {
    Missing,
    Address(LegacyModuleAddress),
    SessionDependent,
}
impl GraphBindings {
    pub(crate) fn source_voice_winner(&self, kind: ModuleType) -> SourceVoiceWinner {
        let headless = self
            .source_voice_addresses
            .iter()
            .find(|address| address.kind() == kind)
            .copied();
        let gui = self
            .source_gui_skipped_addresses
            .iter()
            .find(|address| address.kind() == kind)
            .copied();
        if gui.is_some_and(|gui| headless.is_none_or(|headless| gui < headless)) {
            return SourceVoiceWinner::SessionDependent;
        }
        headless.map_or(SourceVoiceWinner::Missing, SourceVoiceWinner::Address)
    }
    pub(crate) fn binds_source(&self, source: &Arc<SourceDocument>, scope: &JsonPointer) -> bool {
        Arc::ptr_eq(source, &self.source) && scope == &self.scope
    }
    pub(crate) fn declaration_order(&self) -> &[ModuleBinding] {
        &self.declaration_order
    }
    /// Present only for a real instrument graph pair; an unhosted graph has no counterpart.
    pub fn targets(&self) -> Option<InstrumentGraphTargets> {
        self.targets.instrument()
    }
    /// The actual single destination, without fabricating an instrument pair.
    pub fn unhosted_target(&self) -> Option<GraphId> {
        match self.targets {
            GraphTargets::Unhosted(graph) => Some(graph),
            GraphTargets::Instrument(_) => None,
        }
    }
    pub fn scope(&self) -> &JsonPointer {
        &self.scope
    }
    pub fn resolve(
        &self,
        source: &Arc<SourceDocument>,
        scope: &JsonPointer,
        address: &str,
    ) -> Result<ModuleResolution, GraphConversionError> {
        if !self.binds_source(source, scope) {
            return Err(GraphConversionError::SourceContext);
        }
        let Ok(address) = address.parse::<LegacyModuleAddress>() else {
            return Ok(ModuleResolution::InvalidAddress);
        };
        Ok(if let Some(binding) = self.nodes.get(&address) {
            ModuleResolution::Retained(*binding)
        } else if self.declared.contains(&address) {
            ModuleResolution::Omitted
        } else {
            ModuleResolution::Undeclared
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct GraphParts {
    pub voice: synth_project_v2::graph::GraphDefinition,
    pub effects: synth_project_v2::graph::GraphDefinition,
    pub positions: Vec<NodeLayout>,
    pub bindings: GraphBindings,
}
/// One real unhosted destination, never two aliased or coalesced graphs.
#[derive(Debug)]
#[must_use]
pub struct UnhostedGraphParts {
    pub graph: synth_project_v2::graph::GraphDefinition,
    pub positions: Vec<NodeLayout>,
    pub bindings: GraphBindings,
}
#[derive(Debug)]
#[must_use]
pub enum GraphConversionOutcome<Parts = GraphParts> {
    Retained {
        parts: Box<Parts>,
        trace: GraphTrace,
    },
    Omitted {
        trace: GraphTrace,
    },
    /// Recoverable handoff: no source value exists at `path`. The parent must
    /// omit/report its smallest existing required owner and dependent objects.
    /// No graph report is fabricated for a nonexistent source object.
    MissingOwner {
        path: JsonPointer,
    },
}
/// A missing or omitted owner returns the unchanged batch. Only fatal errors
/// (including pending implementation) discard the batch and require job failure.
#[derive(Debug)]
#[must_use]
pub struct GraphConversion<Parts = GraphParts> {
    pub outcome: GraphConversionOutcome<Parts>,
    pub allocation: AllocationBatch,
}
#[derive(Debug, Clone, Copy)]
enum Axis {
    X,
    Y,
}
impl Axis {
    fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
        }
    }
}
#[derive(Debug)]
enum EndpointPart {
    Node,
    Port,
}
#[derive(Debug)]
enum Destination {
    Node(NodeId),
    Definition(NodeId),
    EmptyNodes(GraphId),
    EmptyEdges(GraphId),
    Description(NodeId),
    Position(NodeId, Axis),
    Edge(EdgeId),
    EdgeValue(EdgeId),
    Endpoint(EdgeId, PortDirection, EndpointPart),
}
#[derive(Debug)]
enum Disposition {
    Exact,
    Normalized(Normalization, &'static str),
    ZeroCanonicalization(NumericEvidence),
    Omitted(Omission),
}
#[derive(Debug, Clone, Copy)]
enum RowOrigin {
    Source,
    DefaultAnchor,
    ProjectOnlySource,
}
#[derive(Debug)]
struct Row {
    origin: RowOrigin,
    captured_only: bool,
    path: JsonPointer,
    destination: Option<Destination>,
    disposition: Disposition,
}
impl Row {
    fn omitted(path: JsonPointer, reason: Omission) -> Self {
        Self {
            origin: RowOrigin::Source,
            captured_only: false,
            path,
            destination: None,
            disposition: Disposition::Omitted(reason),
        }
    }
    #[must_use]
    fn with_origin(mut self, origin: RowOrigin) -> Self {
        self.origin = origin;
        self
    }
    fn project_omission(path: JsonPointer, reason: Omission) -> Self {
        Self::omitted(path, reason).with_origin(RowOrigin::ProjectOnlySource)
    }
    fn captured_omission(path: JsonPointer, reason: Omission) -> Self {
        Self {
            captured_only: true,
            ..Self::omitted(path, reason)
        }
    }
    fn mapped(path: JsonPointer, destination: Destination, disposition: Disposition) -> Self {
        Self {
            origin: RowOrigin::Source,
            captured_only: false,
            path,
            destination: Some(destination),
            disposition,
        }
    }
}
#[derive(Debug)]
struct ModuleTrace {
    path: JsonPointer,
    graph: GraphId,
    source_kind: ModuleType,
    stale_prefix: bool,
    node: GraphNode,
    position: NodeLayout,
    parameters: ModuleParameters,
}
#[derive(Debug)]
enum ModuleParameters {
    Scalar(Box<ParameterTrace>),
    Sampler(Box<super::sampler::SamplerNodeTrace>),
    Script(Box<super::scripts::nodes::ScriptNodeTrace>),
    Matrix(Box<super::matrix::nodes::MatrixNodeTrace>),
    StandaloneSampler,
}
#[derive(Debug)]
#[must_use]
pub struct GraphTrace {
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    targets: GraphTargets,
    revision: String,
    retained: bool,
    rows: Vec<Row>,
    modules: Vec<ModuleTrace>,
    omitted_samplers: Vec<super::sampler::SamplerNodeTrace>,
    standalone_sampler_capture: Option<Arc<super::source::StandaloneSamplerCapture>>,
    standalone_sampler_nodes: Vec<super::sampler::StandaloneSamplerNodeConversion>,
    edges: Vec<GraphEdge>,
}
struct Declaration<'a> {
    path: JsonPointer,
    fields: Option<Fields<'a>>,
    address: Option<LegacyModuleAddress>,
}
/// Convert a source instrument patch's `modules` and `connections`. The parent
/// owns other fields, outputs, insert order and whole-project publication.
/// Match every outcome: MissingOwner requires containing-owner omission by the
/// parent, not propagation as a fatal import error. The batch remains available.
pub fn convert_graph_parts(
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    targets: InstrumentGraphTargets,
    catalogue: &Catalogue,
    allocation: AllocationBatch,
    limits: GraphSourceLimits,
) -> Result<GraphConversion, GraphConversionError> {
    convert_graph_parts_inner(source, scope, targets, catalogue, allocation, limits, None)
}
/// Root instrument pools with checked source-library resources. The context owns
/// the exact source capture; no independent foreign source can be substituted.
pub fn convert_graph_parts_with_sampler_resources(
    scope: JsonPointer,
    targets: InstrumentGraphTargets,
    catalogue: &Catalogue,
    allocation: AllocationBatch,
    limits: GraphSourceLimits,
    resources: Arc<super::sampler::SamplerMapBindings>,
) -> Result<GraphConversion, GraphConversionError> {
    convert_graph_parts_inner(
        resources.capture().primary().clone(),
        scope,
        targets,
        catalogue,
        allocation,
        limits,
        Some(SamplerContext::Project(resources)),
    )
}
/// Use the selected native-first patch-load source law at an actual template root.
/// Native ownership is a single graph; source voice/effect roles remain distinct.
pub fn convert_unhosted_graph(
    source: Arc<SourceDocument>,
    target: GraphId,
    catalogue: &Catalogue,
    allocation: AllocationBatch,
    limits: GraphSourceLimits,
) -> Result<GraphConversion<UnhostedGraphParts>, GraphConversionError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::GroupTemplate) {
        return Err(GraphConversionError::UnhostedSource);
    }
    convert_graph_parts_inner(
        source,
        JsonPointer::root(),
        UnhostedTarget(target),
        catalogue,
        allocation,
        limits,
        None,
    )
}
enum SamplerContext<'a> {
    Project(Arc<super::sampler::SamplerMapBindings>),
    Standalone {
        scope: &'a super::sampler::StandaloneSamplerGraph,
        authority: &'a synth_project_v2::authoring::AllocationAuthority,
    },
}
fn convert_graph_parts_inner<T: GraphDestination>(
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    targets: T,
    catalogue: &Catalogue,
    mut allocation: AllocationBatch,
    limits: GraphSourceLimits,
    resources: Option<SamplerContext<'_>>,
) -> Result<GraphConversion<T::Parts>, GraphConversionError> {
    let Some(owner) = source.value(&scope) else {
        return Ok(GraphConversion {
            outcome: GraphConversionOutcome::MissingOwner { path: scope },
            allocation,
        });
    };
    let owner_fields = graph_record_fields(owner, ProjectRecordKind::Patch);
    let modules_path = graph_field_path(&source, &scope, ProjectRecordKind::Patch, "modules");
    let connections_path =
        graph_field_path(&source, &scope, ProjectRecordKind::Patch, "connections");
    let mut trace = GraphTrace {
        source: source.clone(),
        scope: scope.clone(),
        targets: targets.mapping(),
        revision: catalogue.source_revision().to_owned(),
        retained: false,
        rows: Vec::new(),
        modules: Vec::new(),
        omitted_samplers: Vec::new(),
        standalone_sampler_capture: match &resources {
            Some(SamplerContext::Standalone { scope, .. }) => Some(Arc::clone(scope.capture())),
            _ => None,
        },
        standalone_sampler_nodes: Vec::new(),
        edges: Vec::new(),
    };
    // A malformed sibling cannot bypass a present array's trusted row quota.
    let pool = |path: &JsonPointer, limit| {
        source
            .value(path)
            .filter(|raw| raw.starts_with('['))
            .map(|raw| bounded_rows(raw, limit))
            .transpose()
    };
    let modules = pool(&modules_path, limits.modules.get())?;
    let connection_pool = pool(&connections_path, limits.connections.get())?;
    let Some((module_rows, connection_rows)) = modules
        .zip(connection_pool)
        .filter(|_| owner_fields.is_some())
    else {
        trace
            .rows
            .push(Row::omitted(scope, Omission::InvalidTopology));
        return Ok(GraphConversion {
            outcome: GraphConversionOutcome::Omitted { trace },
            allocation,
        });
    };
    // These are admitted, explicitly empty input arrays, not constructor
    // anchors. Their destinations are admitted only while still empty.
    if module_rows.is_empty() {
        for graph in targets.mapping().ids() {
            trace.rows.push(
                Row::mapped(
                    modules_path.clone(),
                    Destination::EmptyNodes(graph),
                    Disposition::Exact,
                )
                .with_origin(RowOrigin::ProjectOnlySource),
            );
        }
    }
    if connection_rows.is_empty() {
        let graph = match targets.mapping() {
            GraphTargets::Instrument(targets) => targets.voice(),
            GraphTargets::Unhosted(graph) => graph,
        };
        trace.rows.push(
            Row::mapped(
                connections_path.clone(),
                Destination::EmptyEdges(graph),
                Disposition::Exact,
            )
            .with_origin(RowOrigin::ProjectOnlySource),
        );
    }
    // Census all parsed addresses before filtering unsupported/malformed kinds.
    let mut counts = BTreeMap::<LegacyModuleAddress, usize>::new();
    let mut declarations = Vec::new();
    for (index, raw) in module_rows.into_iter().enumerate() {
        let fields = graph_record_fields(raw.get(), ProjectRecordKind::Module);
        let address = fields
            .as_ref()
            .and_then(|fields| string(fields, "id"))
            .and_then(|id| id.parse::<LegacyModuleAddress>().ok());
        if let Some(address) = address {
            *counts.entry(address).or_default() += 1;
        }
        declarations.push(Declaration {
            path: modules_path.member(&index.to_string()),
            fields,
            address,
        });
    }
    let mut voice_nodes = Vec::new();
    let mut effect_nodes = Vec::new();
    let mut positions = Vec::new();
    let mut bindings = GraphBindings {
        source: source.clone(),
        scope,
        targets: targets.mapping(),
        declared: counts.keys().copied().collect(),
        nodes: BTreeMap::new(),
        declaration_order: Vec::new(),
        // V1 patch loading chooses the factory from the stored type, but graph
        // lookup keys on the parsed ID prefix. Keep that census before native
        // filtering so an omitted lowest source instance cannot be retargeted.
        source_voice_addresses: declarations
            .iter()
            .filter_map(|declaration| {
                let fields = declaration.fields.as_ref()?;
                let kind = serde_json::from_str::<ModuleType>(fields.get("type")?.get()).ok()?;
                (kind.is_voice_module() && kind != ModuleType::SignalMonitor)
                    .then_some(declaration.address)
                    .flatten()
            })
            .collect(),
        source_gui_skipped_addresses: declarations
            .iter()
            .filter_map(|declaration| {
                let fields = declaration.fields.as_ref()?;
                let kind = serde_json::from_str::<ModuleType>(fields.get("type")?.get()).ok()?;
                (kind.is_visualizer() || kind == ModuleType::SignalMonitor)
                    .then_some(declaration.address)
                    .flatten()
            })
            .collect(),
    };
    let mut matrix_census = None;
    for declaration in declarations {
        let Declaration {
            path,
            fields,
            address,
        } = declaration;
        let Some(fields) = fields else {
            trace
                .rows
                .push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        };
        let Some(address) = address.filter(|address| counts.get(address) == Some(&1)) else {
            trace
                .rows
                .push(Row::omitted(path, Omission::InvalidIdentity));
            continue;
        };
        let Some(kind_raw) = fields.get("type") else {
            trace
                .rows
                .push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        };
        let Ok(kind) = serde_json::from_str::<ModuleType>(kind_raw.get()) else {
            let reason = if kind_raw.get().starts_with('"') {
                Omission::UnsupportedKind
            } else {
                Omission::InvalidTopology
            };
            trace.rows.push(Row::omitted(path, reason));
            continue;
        };
        // Captured source knowledge alone does not activate resource conversion.
        // The Sampler consumer still needs its checked library/map context.
        if kind == ModuleType::Sampler && resources.is_none() {
            return Err(GraphConversionError::PendingKind(kind));
        }
        let Some(module) = catalogue.module(source.version(), kind) else {
            // The closed catalogue covers every source kind with a native
            // representation. Unimplemented supported families are guarded
            // above; a remaining known V1 kind has no native representation.
            trace
                .rows
                .push(Row::omitted(path, Omission::UnsupportedKind));
            continue;
        };
        let graph = targets.mapping().for_kind(kind);
        let standalone_sampler = match (&resources, kind) {
            (Some(SamplerContext::Standalone { scope, authority }), ModuleType::Sampler) => {
                let converted =
                    scope.convert_node(path.clone(), module, &mut allocation, authority)?;
                if converted.trace.target().graph != graph {
                    return Err(GraphConversionError::SourceContext);
                }
                Some(converted)
            }
            _ => None,
        };
        let node: NodeId = match &standalone_sampler {
            Some(converted) => converted.trace.target().node,
            None => allocation.allocate()?,
        };
        let (definition, parameters) = if let Some(converted) = standalone_sampler {
            let definition = converted.definition.clone();
            trace.standalone_sampler_nodes.push(converted);
            let Some(definition) = definition else {
                continue;
            };
            (definition, ModuleParameters::StandaloneSampler)
        } else if matches!(kind, ModuleType::Script | ModuleType::AudioScript) {
            let script = super::scripts::nodes::ScriptNodeTrace::stage(
                source.clone(),
                path.clone(),
                ParameterTarget { graph, node },
                module,
                allocation.allocate()?,
            )?;
            (
                script.definition().clone(),
                ModuleParameters::Script(Box::new(script)),
            )
        } else if kind == ModuleType::ModMatrix {
            if matrix_census.is_none() {
                matrix_census = Some(
                    super::matrix::MatrixReferenceCensus::capture(
                        source.clone(),
                        bindings.scope.clone(),
                        limits.modules,
                    )
                    .map_err(super::matrix::MatrixConversionError::from)?,
                );
            }
            let census = matrix_census
                .as_ref()
                .ok_or(GraphConversionError::SourceContext)?;
            let matrix = super::matrix::nodes::MatrixNodeTrace::stage(
                census,
                path.clone(),
                ParameterTarget { graph, node },
                module,
                &mut allocation,
            )?;
            (
                matrix.definition().clone(),
                ModuleParameters::Matrix(Box::new(matrix)),
            )
        } else if kind == ModuleType::Sampler {
            let Some(SamplerContext::Project(resources)) = resources.as_ref() else {
                return Err(GraphConversionError::PendingKind(kind));
            };
            let converted = super::sampler::convert_sampler_node(
                resources.capture().clone(),
                path.clone(),
                ParameterTarget { graph, node },
                module,
                resources.clone(),
            )?;
            let Some(definition) = converted.definition else {
                trace.omitted_samplers.push(converted.trace);
                continue;
            };
            (
                definition,
                ModuleParameters::Sampler(Box::new(converted.trace)),
            )
        } else {
            let converted = convert_module_parameters(
                source.clone(),
                path.clone(),
                ParameterTarget { graph, node },
                module,
                LegacyParameterLookup::Patch,
            )?;
            let (definition, parameters) = converted.into_parts();
            (definition, ModuleParameters::Scalar(Box::new(parameters)))
        };
        let binding = ModuleBinding { node, graph, kind };
        bindings.nodes.insert(address, binding);
        bindings.declaration_order.push(binding);
        for key in fields.keys().filter(|key| {
            !matches!(
                key.as_str(),
                "id" | "type" | "description" | "position" | "parameters" | "scripts"
            )
        }) {
            trace.rows.push(Row::omitted(
                graph_field_path(&source, &path, ProjectRecordKind::Module, key),
                Omission::UnknownField,
            ));
        }
        for key in ["id", "type"] {
            let (target, disposition) = module_field_mapping(key, kind, node);
            trace.rows.push(Row::mapped(
                graph_field_path(&source, &path, ProjectRecordKind::Module, key),
                target,
                disposition,
            ));
        }
        if let Some(unit) =
            graph_unit_variant_path::<ModuleType>(&source, &path, ProjectRecordKind::Module, "type")
        {
            trace.rows.push(
                Row::mapped(
                    unit,
                    Destination::Definition(node),
                    Disposition::Normalized(
                        Normalization::SourceType,
                        "v1_module_unit_type_definition_v1",
                    ),
                )
                .with_origin(RowOrigin::ProjectOnlySource),
            );
        }
        let description = description(&source, &fields, &path, node, &mut trace.rows);
        let position = position(&source, &fields, &path, node, &mut trace.rows)?;
        if fields.contains_key("scripts")
            && !matches!(
                kind,
                ModuleType::Script | ModuleType::AudioScript | ModuleType::ModMatrix
            )
        {
            trace.rows.push(Row::omitted(
                graph_field_path(&source, &path, ProjectRecordKind::Module, "scripts"),
                Omission::SourceIgnored,
            ));
        }
        let node = GraphNode {
            id: node,
            description,
            definition,
        };
        let position = NodeLayout {
            node: node.id,
            position,
        };
        trace.modules.push(ModuleTrace {
            path,
            graph,
            source_kind: kind,
            stale_prefix: address.kind() != kind,
            node: node.clone(),
            position: position.clone(),
            parameters,
        });
        if targets.mapping().instrument().is_none() || kind.is_voice_module() {
            voice_nodes.push(node);
        } else {
            effect_nodes.push(node);
        }
        positions.push(position);
    }
    finish_script_bindings(
        &mut trace.modules,
        &mut voice_nodes,
        &effect_nodes,
        &bindings,
        catalogue,
    )?;
    let edges = connections(
        connection_rows,
        &connections_path,
        ConnectionSource {
            bindings: &bindings,
            declarations: &counts,
            limits,
        },
        catalogue,
        &mut allocation,
        &mut trace.rows,
    )?;
    trace.retained = true;
    trace.edges = edges.clone();
    Ok(GraphConversion {
        outcome: GraphConversionOutcome::Retained {
            parts: Box::new(targets.assemble(
                voice_nodes,
                effect_nodes,
                edges,
                positions,
                bindings,
            )?),
            trace,
        },
        allocation,
    })
}

fn finish_script_bindings(
    modules: &mut [ModuleTrace],
    voice: &mut [GraphNode],
    effects: &[GraphNode],
    bindings: &GraphBindings,
    catalogue: &Catalogue,
) -> Result<(), GraphConversionError> {
    let mut scripts = BTreeMap::new();
    for module in modules.iter() {
        match &module.parameters {
            ModuleParameters::Script(script) => {
                scripts.insert(script.node(), script.as_ref());
            }
            ModuleParameters::Matrix(matrix) => {
                for script in matrix.scripts() {
                    scripts.insert(script.node(), script);
                }
            }
            _ => {}
        }
    }
    let nodes: Vec<_> = voice
        .iter()
        .chain(effects)
        .map(|node| (node.id, &node.definition))
        .collect();
    let mut prepared = BTreeMap::new();
    for (node, script) in &scripts {
        let (table, issues) = script.bind(bindings, &scripts, catalogue)?;
        table
            .validate_in_nodes(&nodes)
            .map_err(super::scripts::ScriptConversionError::from)?;
        prepared.insert(*node, (table, issues));
    }
    let mut matrices = BTreeMap::new();
    for module in modules.iter() {
        if let ModuleParameters::Matrix(matrix) = &module.parameters {
            matrices.insert(module.node.id, matrix.bind(bindings, &scripts, catalogue)?);
        }
    }
    for module in modules {
        match &mut module.parameters {
            ModuleParameters::Script(script) => {
                let (table, issues) = prepared
                    .remove(&script.node())
                    .ok_or(GraphConversionError::SourceContext)?;
                script.finish(table, issues)?;
                module.node.definition = script.definition().clone();
            }
            ModuleParameters::Matrix(matrix) => {
                for script in matrix.scripts_mut() {
                    let (table, issues) = prepared
                        .remove(&script.node())
                        .ok_or(GraphConversionError::SourceContext)?;
                    script.finish(table, issues)?;
                }
                let (slots, issues) = matrices
                    .remove(&module.node.id)
                    .ok_or(GraphConversionError::SourceContext)?;
                matrix.finish(slots, issues)?;
                module.node.definition = matrix.definition().clone();
            }
            _ => continue,
        }
        let node = voice
            .iter_mut()
            .find(|node| node.id == module.node.id)
            .ok_or(GraphConversionError::SourceContext)?;
        node.definition = module.node.definition.clone();
    }
    Ok(())
}

fn string(fields: &Fields<'_>, key: &str) -> Option<String> {
    fields
        .get(key)
        .and_then(|raw| serde_json::from_str(raw.get()).ok())
}
fn module_field_mapping(key: &str, kind: ModuleType, node: NodeId) -> (Destination, Disposition) {
    let disposition = match (key, kind) {
        ("type", ModuleType::RandomGates) => Disposition::Normalized(
            Normalization::SourceType,
            "v2_random_gates_local_voice_seed",
        ),
        ("type", ModuleType::SpectralBlur) => Disposition::Normalized(
            Normalization::SourceType,
            "v2_spectral_blur_retains_window_tails",
        ),
        ("type", ModuleType::PhaseVocoder) => Disposition::Normalized(
            Normalization::SourceType,
            "v2_phase_vocoder_retains_window_tails_and_wraps_phase",
        ),
        _ => return (Destination::Node(node), Disposition::Exact),
    };
    (Destination::Definition(node), disposition)
}
fn description(
    source: &SourceDocument,
    fields: &Fields<'_>,
    path: &JsonPointer,
    node: NodeId,
    rows: &mut Vec<Row>,
) -> String {
    let rejected_description = fields
        .get("description")
        .is_some_and(|raw| serde_json::from_str::<String>(raw.get()).is_err());
    let (value, disposition) = if let Some(value) = string(fields, "description") {
        (value, Disposition::Exact)
    } else if fields.contains_key("description") {
        (
            String::new(),
            Disposition::Normalized(
                Normalization::NativeDefault,
                "v1_module_description_empty_native_v1",
            ),
        )
    } else {
        (
            String::new(),
            Disposition::Normalized(
                Normalization::SourceDefault,
                "v1_module_description_empty_source_v1",
            ),
        )
    };
    if fields
        .get("description")
        .is_some_and(|raw| raw.get().starts_with(['{', '[']))
    {
        rows.push(Row::captured_omission(
            graph_field_path(source, path, ProjectRecordKind::Module, "description"),
            Omission::InvalidValue,
        ));
    }
    if fields
        .get("description")
        .is_some_and(|raw| !raw.get().starts_with(['{', '[']))
        && rejected_description
    {
        rows.push(Row::project_omission(
            graph_field_path(source, path, ProjectRecordKind::Module, "description"),
            Omission::InvalidValue,
        ));
    }
    rows.push(
        Row::mapped(
            graph_field_anchor(source, path, ProjectRecordKind::Module, "description"),
            Destination::Description(node),
            disposition,
        )
        .with_origin(if fields.contains_key("description") {
            RowOrigin::Source
        } else {
            RowOrigin::DefaultAnchor
        }),
    );
    value
}
fn position(
    source: &SourceDocument,
    fields: &Fields<'_>,
    path: &JsonPointer,
    node: NodeId,
    rows: &mut Vec<Row>,
) -> Result<CanvasPosition, GraphConversionError> {
    let path = graph_field_anchor(source, path, ProjectRecordKind::Module, "position");
    let position = fields
        .get("position")
        .and_then(|raw| graph_record_fields(raw.get(), ProjectRecordKind::Position));
    if fields.contains_key("position") && position.is_none() {
        rows.push(Row::project_omission(path.clone(), Omission::InvalidValue));
    }
    let empty_position = position.as_ref().is_some_and(Fields::is_empty);
    if let Some(fields) = &position {
        for key in fields
            .keys()
            .filter(|key| !matches!(key.as_str(), "x" | "y"))
        {
            rows.push(Row::omitted(
                graph_field_path(source, &path, ProjectRecordKind::Position, key),
                Omission::UnknownField,
            ));
        }
    }
    let mut coordinate = |axis: Axis| -> Result<CanvasCoordinate, GraphConversionError> {
        let raw = position
            .as_ref()
            .and_then(|fields| fields.get(axis.name()))
            .map(|raw| raw.get());
        let value = raw
            .and_then(|text| serde_json::from_str::<f32>(text).ok())
            .filter(|value| value.is_finite());
        let source_path = if position.is_some() {
            graph_field_anchor(source, &path, ProjectRecordKind::Position, axis.name())
        } else {
            path.clone()
        };
        let value = match value {
            Some(decoded) => {
                let canonical = CanvasCoordinate::try_from(decoded)?;
                let numeric = raw.is_some_and(|text| decimal_changed(text, decoded));
                let zero = decoded.to_bits() != canonical.as_f32().to_bits();
                if numeric {
                    rows.push(Row::mapped(
                        source_path.clone(),
                        Destination::Position(node, axis),
                        Disposition::Normalized(
                            Normalization::SourceNumeric,
                            "v1_direct_f32_position_decode_v1",
                        ),
                    ));
                }
                if zero {
                    rows.push(Row::mapped(
                        source_path.clone(),
                        Destination::Position(node, axis),
                        Disposition::ZeroCanonicalization(NumericEvidence {
                            before: DiagnosticNumber::from_binary32(decoded),
                            after: DiagnosticNumber::from_binary32(canonical.as_f32()),
                        }),
                    ));
                }
                if !numeric && !zero {
                    rows.push(Row::mapped(
                        source_path,
                        Destination::Position(node, axis),
                        Disposition::Exact,
                    ));
                }
                canonical
            }
            None => {
                if raw.is_some_and(|raw| raw.starts_with(['{', '['])) {
                    rows.push(Row::captured_omission(
                        source_path.clone(),
                        Omission::InvalidValue,
                    ));
                }
                if raw.is_some_and(|raw| !raw.starts_with(['{', '['])) {
                    rows.push(Row::project_omission(
                        source_path.clone(),
                        Omission::InvalidValue,
                    ));
                }
                rows.push(
                    Row::mapped(
                        source_path,
                        Destination::Position(node, axis),
                        Disposition::Normalized(
                            Normalization::NativeDefault,
                            "v1_module_position_zero_native_v1",
                        ),
                    )
                    .with_origin(if raw.is_some() {
                        RowOrigin::Source
                    } else {
                        RowOrigin::DefaultAnchor
                    }),
                );
                if empty_position {
                    rows.push(
                        Row::mapped(
                            path.clone(),
                            Destination::Position(node, axis),
                            Disposition::Normalized(
                                Normalization::NativeDefault,
                                "v1_empty_module_position_default_v1",
                            ),
                        )
                        .with_origin(RowOrigin::ProjectOnlySource),
                    );
                }
                CanvasCoordinate::try_from(0.0)?
            }
        };
        Ok(value)
    };
    Ok(CanvasPosition {
        x: coordinate(Axis::X)?,
        y: coordinate(Axis::Y)?,
    })
}
pub(crate) fn bounded_rows(
    text: &str,
    limit: usize,
) -> Result<Vec<&RawValue>, GraphConversionError> {
    super::source::bounded_array(text, limit).map_err(|error| match error {
        super::source::SourceArrayError::Limit => GraphConversionError::Limit,
        super::source::SourceArrayError::Json(error) => GraphConversionError::Json(error),
    })
}

struct ConnectionSource<'a> {
    bindings: &'a GraphBindings,
    declarations: &'a BTreeMap<LegacyModuleAddress, usize>,
    limits: GraphSourceLimits,
}
fn connections(
    rows: Vec<&RawValue>,
    path: &JsonPointer,
    source: ConnectionSource<'_>,
    catalogue: &Catalogue,
    allocation: &mut AllocationBatch,
    report: &mut Vec<Row>,
) -> Result<Vec<GraphEdge>, GraphConversionError> {
    use super::project::output_source::{SourceOutputError, analyze_source_voice_outputs};
    let bindings = source.bindings;
    let declarations = source.declarations;
    let original = analyze_source_voice_outputs(
        bindings.source.clone(),
        bindings.scope.clone(),
        source.limits,
    )
    .map_err(|error| match error {
        SourceOutputError::Graph(error) => error,
        _ => GraphConversionError::SourceTopology,
    })?;
    let accepted: BTreeSet<_> = original
        .connections()
        .iter()
        .map(|edge| {
            (
                edge.from().module(),
                edge.from().port(),
                edge.to().module(),
                edge.to().port(),
            )
        })
        .collect();
    let mut edges = Vec::new();
    let mut unique = BTreeMap::new();
    let mut adjacency = BTreeMap::<NodeId, BTreeSet<NodeId>>::new();
    for (index, raw) in rows.into_iter().enumerate() {
        let path = path.member(&index.to_string());
        let Some(fields) = graph_record_fields(raw.get(), ProjectRecordKind::Connection) else {
            report.push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        };
        let pair = |key: &str| {
            fields
                .get(key)
                .and_then(|raw| serde_json::from_str::<(String, String)>(raw.get()).ok())
        };
        let Some((from, to)) = pair("from").zip(pair("to")) else {
            report.push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        };
        let endpoint = |source: &(String, String), direction: PortDirection| {
            let address = source
                .0
                .parse::<LegacyModuleAddress>()
                .map_err(|_| Omission::InvalidIdentity)?;
            let binding = bindings.nodes.get(&address).ok_or_else(|| {
                if declarations.contains_key(&address) {
                    Omission::DependentOmission
                } else {
                    Omission::InvalidIdentity
                }
            })?;
            // V1 never puts effect instances in its connectable voice graph.
            if !binding.kind.is_voice_module() {
                return Err(Omission::InvalidTopology);
            }
            let migrated = match (direction, address.kind(), source.1.as_str()) {
                (
                    PortDirection::Output,
                    ModuleType::Amplifier | ModuleType::StereoOutput,
                    "left",
                ) => "out_l",
                (
                    PortDirection::Output,
                    ModuleType::Amplifier | ModuleType::StereoOutput,
                    "right",
                ) => "out_r",
                _ => source.1.as_str(),
            };
            let module = catalogue
                .module(bindings.source.version(), binding.kind)
                .ok_or(Omission::UnsupportedKind)?;
            let port = module
                .ports()
                .find(|port| port.name().as_str() == migrated && *port.direction() == direction)
                .ok_or(Omission::InvalidTopology)?;
            let endpoint = GraphEndpoint {
                node: binding.node,
                port: PortKey::try_from(migrated.to_owned())
                    .map_err(|_| Omission::InvalidTopology)?,
            };
            Ok::<_, Omission>((
                endpoint,
                *port.port_type(),
                migrated != source.1,
                (address, *port.name()),
            ))
        };
        let (from_endpoint, from_type, migrated, source_from) =
            match endpoint(&from, PortDirection::Output) {
                Ok(endpoint) => endpoint,
                Err(reason) => {
                    report.push(Row::omitted(path, reason));
                    continue;
                }
            };
        let (to_endpoint, to_type, _, source_to) = match endpoint(&to, PortDirection::Input) {
            Ok(endpoint) => endpoint,
            Err(reason) => {
                report.push(Row::omitted(path, reason));
                continue;
            }
        };
        if !from_type.can_drive(to_type)
            || reaches(&adjacency, to_endpoint.node, from_endpoint.node)
        {
            report.push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        }
        let key = (
            from_endpoint.node,
            from_endpoint.port.clone(),
            to_endpoint.node,
            to_endpoint.port.clone(),
        );
        let (id, duplicate) = if let Some(id) = unique.get(&key) {
            (*id, true)
        } else {
            let id = allocation.allocate::<EdgeId>()?;
            unique.insert(key, id);
            adjacency
                .entry(from_endpoint.node)
                .or_default()
                .insert(to_endpoint.node);
            edges.push(GraphEdge {
                id,
                from: from_endpoint,
                to: to_endpoint,
            });
            (id, false)
        };
        for key in fields
            .keys()
            .filter(|key| !matches!(key.as_str(), "from" | "to"))
        {
            report.push(Row::omitted(
                graph_field_path(&bindings.source, &path, ProjectRecordKind::Connection, key),
                Omission::UnknownField,
            ));
        }
        let source_rejected =
            !accepted.contains(&(source_from.0, source_from.1, source_to.0, source_to.1));
        report.push(Row::mapped(
            path.clone(),
            if duplicate || source_rejected {
                Destination::EdgeValue(id)
            } else {
                Destination::Edge(id)
            },
            if source_rejected {
                // Retain the authored native cable, but never call it an exact
                // source connection when V1's original graph rejected it.
                Disposition::Normalized(
                    Normalization::SourceRepair,
                    "v1_retained_cable_source_rejection_v1",
                )
            } else if duplicate {
                Disposition::Normalized(Normalization::SourceSetter, "v1_connection_set_v1")
            } else {
                Disposition::Exact
            },
        ));
        for (key, direction) in [
            ("from", PortDirection::Output),
            ("to", PortDirection::Input),
        ] {
            report.push(Row::mapped(
                graph_field_path(&bindings.source, &path, ProjectRecordKind::Connection, key)
                    .member("0"),
                Destination::Endpoint(id, direction, EndpointPart::Node),
                Disposition::Exact,
            ));
            let disposition = if direction == PortDirection::Output && migrated {
                Disposition::Normalized(
                    Normalization::SourceType,
                    "v1_stereo_output_port_rename_v1",
                )
            } else {
                Disposition::Exact
            };
            report.push(Row::mapped(
                graph_field_path(&bindings.source, &path, ProjectRecordKind::Connection, key)
                    .member("1"),
                Destination::Endpoint(id, direction, EndpointPart::Port),
                disposition,
            ));
        }
    }
    Ok(edges)
}
fn reaches(adjacency: &BTreeMap<NodeId, BTreeSet<NodeId>>, start: NodeId, goal: NodeId) -> bool {
    let mut visited = BTreeSet::new();
    let mut stack = vec![start];
    while let Some(node) = stack.pop() {
        if node == goal {
            return true;
        }
        if visited.insert(node)
            && let Some(next) = adjacency.get(&node)
        {
            stack.extend(next.iter().copied());
        }
    }
    false
}
