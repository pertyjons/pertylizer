//! Original-owner Mod Grid pools; source topology precedes native filtering.
mod config;
mod matrices;
mod reporting;
mod scripts;
pub use scripts::ModScriptError;
mod source;
mod taps;
mod targets;
mod topology;
use super::*;
use crate::{
    authoring::saved_mod_pool::*,
    conversion::{
        catalogue::Catalogue,
        graph_parts::{GraphBindings, ModuleResolution},
        parameter_object::{
            ModGridParameterLimits, ParameterTarget, ParameterTrace, convert_mod_grid_parameters,
        },
        report::*,
        source::{JsonPointer, SourceDocument},
    },
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_core::ModuleType;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{InstrumentInstance, ProjectCandidate, Track},
    editor::{CanvasPosition, EditorLayoutScope, EditorLayoutVersion, GraphLayout, NodeLayout},
    identity::{EntityOrdinal, GraphId, NodeId, PersistentId, ProjectNamespace},
    mod_grid::*,
    values::{PortKey, ProjectColor},
};
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct ProjectModMetadataCount(usize);
impl ProjectModMetadataCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ProjectModGridLimits {
    pub fields: SourceRecordFieldCount,
    pub graphs: LegacyModGraphCount,
    pub nodes: LegacyModNodeCount,
    pub nodes_per_graph: LegacyModNodeCount,
    pub edges: LegacyModEdgeCount,
    pub edges_per_graph: LegacyModEdgeCount,
    pub assignments: LegacyModAssignmentCount,
    pub metadata: ProjectModMetadataCount,
    pub parameters: LegacyModParameterCount,
    pub parameters_per_module: LegacyModParameterCount,
}
pub struct ProjectModGridContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub catalogue: &'a Catalogue,
    pub candidate: &'a ProjectCandidate,
    pub bindings: &'a BTreeMap<ProjectOwnerKey, GraphBindings>,
    pub resources: Option<Arc<crate::conversion::sampler::SamplerMapBindings>>,
    pub limits: ProjectModGridLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectModGridError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Allocation(#[from] synth_project_v2::identity::AllocationError),
    #[error(transparent)]
    Parameters(#[from] crate::conversion::parameter_object::ParameterObjectError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Graph(#[from] crate::conversion::graph_parts::GraphConversionError),
    #[error(transparent)]
    Value(#[from] synth_project_v2::values::ValueError),
    #[error(transparent)]
    Local(#[from] ModGridDataError),
    #[error(transparent)]
    Script(#[from] ModScriptError),
    #[error(transparent)]
    Sampler(#[from] crate::conversion::sampler::SamplerError),
    #[error(transparent)]
    Matrix(#[from] crate::conversion::matrix::MatrixConversionError),
    #[error("raw Mod Grid collections exceed their trusted limits")]
    Limit,
    #[error("Mod Grid source, owner role or original allocation context differs")]
    Context,
    #[error("Mod Grid resource or tap construction remains pending at {0:?}")]
    Pending(JsonPointer),
}
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectModGrids {
    pub graphs: Vec<ModGridDefinition>,
    pub layouts: Vec<GraphLayout>,
    pub trace: ProjectModGridsTrace,
}
#[derive(Debug, Clone, Copy)]
enum FieldOrigin {
    Source,
    DefaultAnchor,
    ProjectProjection,
}
#[derive(Debug)]
enum Row {
    Field {
        origin: FieldOrigin,
        source: JsonPointer,
        destination: String,
        reason: Option<Normalization>,
        policy: &'static str,
    },
    OmittedValue(JsonPointer, Omission),
    RejectedValue(JsonPointer),
    SourceIdentity(
        JsonPointer,
        synth_project_v2::identity_table::EntityIdentity,
    ),
    CreatedIdentity(
        JsonPointer,
        synth_project_v2::identity_table::EntityIdentity,
    ),
    Capability(
        JsonPointer,
        synth_project_v2::identity_table::EntityIdentity,
        &'static str,
        FieldOrigin,
    ),
}
#[derive(Debug)]
struct Projection {
    graph: ModGridDefinition,
    layout: GraphLayout,
    source: JsonPointer,
    rows: Vec<Row>,
    parameters: Vec<ModuleTrace>,
}
#[derive(Debug)]
enum ModuleTrace {
    Scalar(Box<ParameterTrace>),
    Script(Box<scripts::ModScriptTrace>),
    Sampler(Box<crate::conversion::sampler::SamplerNodeTrace>),
    Matrix(Box<crate::conversion::matrix::nodes::MatrixNodeTrace>),
}
#[derive(Debug)]
#[must_use]
pub struct ProjectModGridsTrace {
    source: Arc<SourceDocument>,
    namespace: ProjectNamespace,
    revision: String,
    graphs: Vec<Projection>,
    omitted: Vec<Row>,
    pool: JsonPointer,
    reserved: BTreeSet<EntityOrdinal>,
    source_graphs: BTreeSet<EntityOrdinal>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
    master: synth_project_v2::identity::BusId,
    instruments: Vec<InstrumentInstance>,
    tracks: Vec<Track>,
}
struct State {
    source: Arc<SourceDocument>,
    fields: SourceRecordFieldCount,
    rows: Vec<Row>,
    resources: Vec<crate::conversion::sampler::SamplerNodeTrace>,
}
impl State {
    fn field(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        reason: Option<Normalization>,
        policy: &'static str,
    ) -> Result<(), ProjectModGridError> {
        self.rows.push(Row::Field {
            origin: if record.field(key)?.is_some() {
                FieldOrigin::Source
            } else {
                FieldOrigin::DefaultAnchor
            },
            source: metadata::field_path(record, key)?,
            destination,
            reason,
            policy,
        });
        Ok(())
    }
    fn projection(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        policy: &'static str,
    ) -> Result<(), ProjectModGridError> {
        if let Some(field) = record.field(key)? {
            self.project_at(field.path().clone(), destination, policy);
        }
        Ok(())
    }
    fn project_at(&mut self, source: JsonPointer, destination: String, policy: &'static str) {
        self.rows.push(Row::Field {
            origin: FieldOrigin::ProjectProjection,
            source,
            destination,
            reason: Some(Normalization::SourceType),
            policy,
        });
    }
    fn unit_at<T: DeserializeOwned>(
        &mut self,
        field: &SourceRecordField<'_>,
        destination: String,
        policy: &'static str,
    ) {
        if let Some(path) = field.unit_variant_path::<T>() {
            self.project_at(path, destination, policy);
        }
    }
    fn unit_projection<T: DeserializeOwned>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        policy: &'static str,
    ) -> Result<(), ProjectModGridError> {
        if let Some(field) = record.field(key)? {
            self.unit_at::<T>(&field, destination, policy);
        }
        Ok(())
    }
    fn empty_default(&mut self, record: &ProjectSourceRecord, destination: String) {
        self.rows.push(Row::Field {
            origin: FieldOrigin::ProjectProjection,
            source: record.path().clone(),
            destination,
            reason: Some(Normalization::NativeDefault),
            policy: "native_empty_mod_grid_record_defaults_v1",
        });
    }
    fn value<T: DeserializeOwned + Serialize>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        default: &str,
        source_default: bool,
    ) -> Result<T, ProjectModGridError> {
        let field = record.field(key)?;
        let selected = field
            .as_ref()
            .and_then(|f| serde_json::from_str::<T>(f.raw()).ok());
        let rejected = field.is_some() && selected.is_none();
        let reason = if selected.is_none() {
            Some(if field.is_none() && source_default {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            })
        } else {
            None
        };
        let value = match selected {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        self.field(
            record,
            key,
            destination,
            reason,
            "v1_mod_grid_authored_value_v1",
        )?;
        if rejected {
            self.rows
                .push(Row::RejectedValue(metadata::field_path(record, key)?));
        }
        Ok(value)
    }
    fn transform(&mut self, destination: &str, policy: &'static str) {
        for row in &mut self.rows {
            if let Row::Field {
                destination: target,
                reason,
                policy: old,
                ..
            } = row
                && target == destination
            {
                if reason.is_none() {
                    *reason = Some(Normalization::SourceType);
                }
                *old = policy;
            }
        }
    }
    fn omitted(&mut self, path: JsonPointer, reason: Omission) {
        self.rows.push(Row::OmittedValue(path, reason));
    }
    fn unknown(&mut self, record: &ProjectSourceRecord) {
        for path in record.unknown_fields() {
            self.omitted(path.clone(), Omission::UnknownField);
        }
    }
    fn project_capability<I: PersistentId>(
        &mut self,
        path: JsonPointer,
        id: I,
        capability: &'static str,
    ) {
        self.rows.push(Row::Capability(
            path,
            synth_project_v2::identity_table::EntityIdentity::of(id),
            capability,
            FieldOrigin::ProjectProjection,
        ));
    }
    fn capability<I: PersistentId>(&mut self, path: JsonPointer, id: I, capability: &'static str) {
        self.rows.push(Row::Capability(
            path,
            synth_project_v2::identity_table::EntityIdentity::of(id),
            capability,
            FieldOrigin::DefaultAnchor,
        ));
    }
}
struct NodeDraft {
    path: JsonPointer,
    key: Option<LegacyModNodeKey>,
    tag: Option<&'static str>,
    body: Option<ProjectSourceRecord>,
    omission: Omission,
}
struct Draft {
    record: Option<ProjectSourceRecord>,
    invalid_shape: bool,
    nodes: Vec<NodeDraft>,
    edges: Vec<JsonPointer>,
    descriptions: Vec<JsonPointer>,
    positions: Vec<JsonPointer>,
    assignments: Vec<JsonPointer>,
}
/// Install every returned graph/layout before consuming the mandatory aggregate trace.
/// Pending qualifications fail before child allocation; no native publication occurs.
pub fn prepare_project_mod_grids(
    context: ProjectModGridContext<'_>,
    allocation: &mut AllocationBatch,
) -> Result<PreparedProjectModGrids, ProjectModGridError> {
    context
        .owners
        .check_allocation(allocation, context.authority)?;
    if context.owners.note_owners().is_none()
        || context.candidate.allocation.namespace() != context.owners.allocation().namespace()
    {
        return Err(ProjectModGridError::Context);
    }
    super::track_controls::retained_instruments(
        context.owners,
        allocation,
        context.authority,
        &context.candidate.instruments,
    )
    .map_err(|_| ProjectModGridError::Context)?;
    targets::validate_context(&context, allocation)?;
    let source = context.owners.census().source().clone();
    let pool = context
        .owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::ModGraph).then_some(pool))
        .ok_or(ProjectModGridError::Context)?;
    let mut state = State {
        source: source.clone(),
        fields: context.limits.fields,
        rows: vec![],
        resources: vec![],
    };
    let empty = pool_defaults::empty_pool_projection(&source, pool, context.limits.fields)?;
    let drafts = source::preflight(&state, pool, context.limits)?;
    if let Some(resources) = &context.resources {
        if !resources.binds_allocation(allocation)
            || !Arc::ptr_eq(resources.capture().primary(), &source)
            || resources.namespace() != context.owners.allocation().namespace()
            || resources.catalogue() != context.catalogue.source_revision()
        {
            return Err(ProjectModGridError::Context);
        }
        resources.verify_sampling(&context.candidate.sampling)?;
    }
    // Resource profiles must be qualified before this batch changes.
    for (entry, draft) in pool.entries().iter().zip(&drafts) {
        if entry.disposition() != ProjectOwnerDisposition::Unique || draft.invalid_shape {
            continue;
        }
        let mut counts = BTreeMap::new();
        for node in &draft.nodes {
            if let Some(key) = node.key {
                *counts.entry(key).or_insert(0usize) += 1;
            }
        }
        for node in &draft.nodes {
            if node.key.is_none() || node.key.is_some_and(|key| counts.get(&key) != Some(&1)) {
                continue;
            }
            if let Some(body) = &node.body
                && node.tag == Some("Module")
                && body
                    .field("module_type")?
                    .and_then(|f| serde_json::from_str::<ModuleType>(f.raw()).ok())
                    .is_some_and(|kind| kind == ModuleType::Sampler && context.resources.is_none())
            {
                return Err(ProjectModGridError::Pending(node.path.clone()));
            }
        }
    }
    let reserved = context
        .owners
        .reserved_ordinals(allocation, context.authority)?;
    let mut source_graphs = BTreeSet::new();
    for entry in pool.entries() {
        if entry.disposition() == ProjectOwnerDisposition::Unique
            && let Some(key) = entry.key()
            && let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ModGraph(id)) = context
                .owners
                .resolve(&source, allocation, context.authority, key)?
        {
            source_graphs.insert(id.ordinal());
        }
    }
    let mut graphs = vec![];
    let mut omitted = vec![];
    for (entry, draft) in pool.entries().iter().zip(drafts) {
        if entry.disposition() != ProjectOwnerDisposition::Unique
            || draft.invalid_shape
            || draft.record.is_none()
        {
            omitted.push(Row::OmittedValue(
                entry.path().clone(),
                if entry.disposition() != ProjectOwnerDisposition::Unique {
                    if entry.disposition() == ProjectOwnerDisposition::InvalidOwner {
                        Omission::InvalidTopology
                    } else {
                        Omission::InvalidIdentity
                    }
                } else {
                    Omission::InvalidTopology
                },
            ));
            continue;
        }
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ModGraph(id)) =
            context.owners.resolve(
                &source,
                allocation,
                context.authority,
                entry.key().ok_or(ProjectModGridError::Context)?,
            )?
        else {
            return Err(ProjectModGridError::Context);
        };
        graphs.push(build(&context, allocation, &mut state, *id, draft)?);
    }
    Ok(PreparedProjectModGrids {
        graphs: graphs.iter().map(|g| g.graph.clone()).collect(),
        layouts: graphs.iter().map(|g| g.layout.clone()).collect(),
        trace: ProjectModGridsTrace {
            source,
            namespace: context.owners.allocation().namespace(),
            revision: context.catalogue.source_revision().into(),
            graphs,
            omitted,
            pool: pool.path().clone(),
            reserved,
            source_graphs,
            empty,
            master: context.candidate.master.id,
            instruments: context.candidate.instruments.clone(),
            tracks: context
                .candidate
                .tracks
                .iter()
                .filter(|t| matches!(t, Track::Instrument(_)))
                .cloned()
                .collect(),
        },
    })
}
fn build(
    context: &ProjectModGridContext<'_>,
    allocation: &mut AllocationBatch,
    state: &mut State,
    id: GraphId,
    draft: Draft,
) -> Result<Projection, ProjectModGridError> {
    let record = draft.record.as_ref().ok_or(ProjectModGridError::Context)?;
    state.rows.clear();
    if !state.resources.is_empty() {
        return Err(ProjectModGridError::Context);
    }
    state.unknown(record);
    state.rows.push(Row::SourceIdentity(
        metadata::field_path(record, "id")?,
        synth_project_v2::identity_table::EntityIdentity::of(id),
    ));
    state.field(
        record,
        "id",
        "/id".into(),
        Some(Normalization::SourceType),
        "v1_mod_grid_reserved_graph_identity_v1",
    )?;
    let name = state.value(record, "name", "/name".into(), "\"\"", false)?;
    let description = state.value(record, "description", "/description".into(), "\"\"", true)?;
    let scope = config::scope(state, record)?;
    let color = config::color(state, record)?;
    let mut key_counts = BTreeMap::new();
    for node in &draft.nodes {
        if let Some(key) = node.key {
            *key_counts.entry(key).or_insert(0usize) += 1;
        }
    }
    let host_census = matrices::SourceHostCensus::capture(&draft)?;
    let mut nodes = vec![];
    let mut keys = BTreeMap::new();
    let mut parameters = vec![];
    for node in &draft.nodes {
        if node.key.is_none() || node.key.is_some_and(|key| key_counts.get(&key) != Some(&1)) {
            state.omitted(node.path.clone(), Omission::InvalidIdentity);
            continue;
        }
        let (Some(tag), Some(body)) = (node.tag, node.body.as_ref()) else {
            state.omitted(node.path.clone(), node.omission);
            continue;
        };
        let node_id = allocation.allocate()?;
        let destination = format!("/nodes/{}", nodes.len());
        let Some((config, trace)) = config::node(
            context,
            allocation,
            state,
            body,
            tag,
            ParameterTarget {
                graph: id,
                node: node_id,
            },
            &destination,
        )?
        else {
            continue;
        };
        let key = node.key.ok_or(ProjectModGridError::Context)?;
        let description = config::description(
            state,
            record,
            key,
            &draft.descriptions,
            format!("{destination}/description"),
        )?;
        state.rows.push(Row::Field {
            origin: FieldOrigin::Source,
            source: node.path.clone(),
            destination: format!("{destination}/id"),
            reason: Some(Normalization::SourceType),
            policy: "v1_mod_grid_numeric_node_order_and_fresh_identity_v1",
        });
        state.rows.push(Row::SourceIdentity(
            node.path.clone(),
            synth_project_v2::identity_table::EntityIdentity::of(node_id),
        ));
        keys.insert(key, node_id);
        nodes.push(ModGridNode {
            id: node_id,
            description,
            config,
        });
        if let Some(trace) = trace {
            parameters.push(trace);
        }
    }
    let host_bindings = host_census.bind(state, record.path().clone(), id, &keys)?;
    matrices::finish(
        &mut parameters,
        &mut nodes,
        &host_bindings,
        context.catalogue,
    )?;
    let declared: BTreeSet<_> = draft.nodes.iter().filter_map(|node| node.key).collect();
    for path in &draft.descriptions {
        if source::key(path).is_none() {
            state.omitted(path.clone(), Omission::InvalidIdentity);
        } else if source::key(path).is_some_and(|key| !keys.contains_key(&key)) {
            state.omitted(
                path.clone(),
                if source::key(path).is_some_and(|key| declared.contains(&key)) {
                    Omission::DependentOmission
                } else {
                    Omission::InvalidIdentity
                },
            );
        }
    }
    parameters.extend(
        state
            .resources
            .drain(..)
            .map(|trace| ModuleTrace::Sampler(Box::new(trace))),
    );
    let replay = topology::project(state, &draft, &keys, &nodes, context.catalogue, allocation)?;
    let assigned_tracks =
        targets::assignments(context, allocation, state, record, &draft.assignments)?;
    let graph = ModGridDefinition::try_from(ModGridCandidate {
        version: ModGridVersion,
        id,
        name,
        description,
        color,
        scope,
        assigned_tracks,
        nodes,
        edges: replay.edges,
    })?;
    let layout_id = allocation.allocate()?;
    let layout = config::layout(state, layout_id, id, &keys, &draft.positions, &declared)?;
    let positions = record.field("node_positions")?;
    if let Some(field) = &positions
        && !field.raw().starts_with('{')
    {
        state.rows.push(Row::RejectedValue(field.path().clone()));
    }
    let reason = if positions.is_none() {
        Normalization::SourceDefault
    } else if positions.is_some_and(|field| field.raw().starts_with('{')) {
        Normalization::SourceType
    } else {
        Normalization::NativeDefault
    };
    state.field(
        record,
        "node_positions",
        "@layout/nodes".into(),
        Some(reason),
        "v1_mod_grid_position_map_projection_v1",
    )?;
    if graph.data().nodes.is_empty()
        && draft.descriptions.is_empty()
        && let Some(field) = record.field("node_descriptions")?
        && field.raw().starts_with('{')
    {
        state.rows.push(Row::Field {
            origin: FieldOrigin::ProjectProjection,
            source: field.path().clone(),
            destination: "/nodes".into(),
            reason: Some(Normalization::SourceDefault),
            policy: "v1_empty_mod_descriptions_without_nodes_v1",
        });
    }
    if let Some(field) = record.field("node_descriptions")?
        && !field.raw().starts_with('{')
    {
        state.omitted(field.path().clone(), Omission::InvalidValue);
    }
    if let Some(field) = record.field("nodes")? {
        state.rows.push(Row::SourceIdentity(
            field.path().clone(),
            synth_project_v2::identity_table::EntityIdentity::of(id),
        ));
    } else {
        state.field(
            record,
            "nodes",
            "/nodes".into(),
            Some(Normalization::SourceDefault),
            "v1_mod_grid_node_pool_projection_v1",
        )?;
    }
    let conservative = replay.native_repair;
    state.field(
        record,
        "connections",
        "/edges".into(),
        Some(if record.field("connections")?.is_none() {
            Normalization::SourceDefault
        } else if conservative {
            Normalization::SourceRepair
        } else {
            Normalization::SourceType
        }),
        if conservative {
            "native_mod_grid_conservative_cable_replay_v1"
        } else {
            "v1_mod_grid_source_order_cable_replay_v1"
        },
    )?;
    if conservative {
        state.capability(
            record.path().clone(),
            id,
            "native_mod_grid_conservative_topology_recovery",
        );
    }
    state.capability(
        record.path().clone(),
        id,
        "v1_mod_grid_execution_not_qualified",
    );
    Ok(Projection {
        graph,
        layout,
        source: record.path().clone(),
        rows: std::mem::take(&mut state.rows),
        parameters,
    })
}
