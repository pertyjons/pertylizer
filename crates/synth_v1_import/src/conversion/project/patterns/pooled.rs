//! Pooled Note Grids retain source-local node identity inside reserved root graphs.
mod config;
mod reporting;
mod source;
mod topology;
use super::*;
use crate::authoring::{
    saved_note_config::LegacyNoteConfigEntries,
    saved_note_pool::{
        LegacyNoteControlIndex, LegacyNoteNodeKey, LegacyNotePoolEdgeCount, LegacyNotePoolNodeCount,
    },
};
use std::collections::{BTreeMap, BTreeSet};
use synth_project_v2::{
    editor::{CanvasPosition, EditorLayoutScope, EditorLayoutVersion, GraphLayout, NodeLayout},
    identity::{GraphId, NodeId},
    note_grid::{NoteGrid, NoteGridEdge, NoteGridNode, NoteGridOutput, NoteInput, NoteSignal},
    values::{PortKey, ProjectColor},
};
#[derive(Debug, Clone, Copy)]
pub struct ProjectNoteGraphLimits {
    pub fields: SourceRecordFieldCount,
    pub nodes: LegacyNotePoolNodeCount,
    pub nodes_per_graph: LegacyNotePoolNodeCount,
    pub edges: LegacyNotePoolEdgeCount,
    pub edges_per_graph: LegacyNotePoolEdgeCount,
    /// Total description and position entries, including orphan metadata.
    pub metadata: LegacyNotePoolNodeCount,
    pub configuration_entries: LegacyNoteConfigEntries,
}
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectNoteGraphs {
    pub graphs: Vec<NoteGrid>,
    pub layouts: Vec<GraphLayout>,
    pub trace: ProjectNoteGraphsTrace,
}
#[derive(Debug)]
struct GraphProjection {
    graph: NoteGrid,
    layout: GraphLayout,
    source: JsonPointer,
    rows: Vec<Row>,
    layout_rows: Vec<Row>,
}
#[derive(Debug)]
#[must_use]
pub struct ProjectNoteGraphsTrace {
    source: Arc<SourceDocument>,
    namespace: synth_project_v2::identity::ProjectNamespace,
    graphs: Vec<GraphProjection>,
    omitted: Vec<Row>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
    reserved: BTreeSet<synth_project_v2::identity::EntityOrdinal>,
    pool: JsonPointer,
}
struct Draft {
    invalid_topology: bool,
    record: Option<ProjectSourceRecord>,
    nodes: Vec<(
        JsonPointer,
        Option<LegacyNoteNodeKey>,
        Option<ProjectSourceRecord>,
        Omission,
    )>,
    edges: Vec<ProjectSourceRecord>,
    invalid_edges: Vec<JsonPointer>,
    descriptions: Vec<(JsonPointer, Option<LegacyNoteNodeKey>)>,
    positions: Vec<(
        JsonPointer,
        Option<LegacyNoteNodeKey>,
        Option<ProjectSourceRecord>,
    )>,
}
fn empty_state(source: Arc<SourceDocument>, fields: SourceRecordFieldCount) -> State {
    State {
        source,
        fields,
        rows: Vec::new(),
        repairs: 0,
    }
}
/// Prepare authored pools only; neither graph references nor runtime admission
/// are inferred here. Install the graphs and layouts before emitting the trace.
pub fn prepare_project_note_graphs(
    owners: &ReservedProjectOwners,
    allocation: &mut AllocationBatch,
    authority: &AllocationAuthority,
    limits: ProjectNoteGraphLimits,
) -> Result<PreparedProjectNoteGraphs, ProjectPatternsError> {
    owners.check_allocation(allocation, authority)?;
    if owners.note_owners().is_none() {
        return Err(ProjectPatternsError::Context);
    }
    let capture = owners.census().source();
    let pool = owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::NoteGraph).then_some(pool))
        .ok_or(ProjectPatternsError::Context)?;
    let empty = pool_defaults::empty_pool_projection(capture, pool, limits.fields)?;
    let reserved = owners.reserved_ordinals(allocation, authority)?;
    let mut state = empty_state(capture.clone(), limits.fields);
    // Every raw declaration is bounded before root identity or config filtering.
    let drafts = source::preflight(&state, pool, limits)?;
    let mut omitted = Vec::new();
    let mut graphs = Vec::new();
    for (entry, draft) in pool.entries().iter().zip(drafts) {
        if entry.disposition() != ProjectOwnerDisposition::Unique {
            omitted.push(Row::Omitted(
                entry.path().clone(),
                super::omitted(entry.disposition()),
            ));
            continue;
        }
        if draft.invalid_topology {
            omitted.push(Row::Omitted(
                entry.path().clone(),
                Omission::InvalidTopology,
            ));
            continue;
        }
        let Some(record) = draft.record.as_ref() else {
            omitted.push(Row::Omitted(
                entry.path().clone(),
                Omission::InvalidTopology,
            ));
            continue;
        };
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::NoteGraph(id)) = owners
            .resolve(
                capture,
                allocation,
                authority,
                entry.key().ok_or(ProjectPatternsError::Context)?,
            )?
        else {
            return Err(ProjectPatternsError::Context);
        };
        let id = *id;
        state.rows.clear();
        state.repairs = 0;
        if let Some(graph) = build(&mut state, record, &draft, id, allocation, limits)? {
            graphs.push(graph);
        } else {
            omitted.push(Row::Omitted(
                entry.path().clone(),
                Omission::InvalidTopology,
            ));
        }
    }
    Ok(PreparedProjectNoteGraphs {
        graphs: graphs.iter().map(|g| g.graph.clone()).collect(),
        layouts: graphs.iter().map(|g| g.layout.clone()).collect(),
        trace: ProjectNoteGraphsTrace {
            source: capture.clone(),
            namespace: owners.allocation().namespace(),
            graphs,
            omitted,
            empty,
            reserved,
            pool: pool.path().clone(),
        },
    })
}
fn build(
    state: &mut State,
    record: &ProjectSourceRecord,
    draft: &Draft,
    id: GraphId,
    allocation: &mut AllocationBatch,
    limits: ProjectNoteGraphLimits,
) -> Result<Option<GraphProjection>, ProjectPatternsError> {
    let mut nodes = Vec::new();
    let mut keys = BTreeMap::new();
    for (path, key, config, reason) in &draft.nodes {
        let (Some(key), Some(config)) = (key, config) else {
            state.rows.push(Row::Omitted(path.clone(), *reason));
            continue;
        };
        let node: NodeId = allocation.allocate()?;
        let prefix = format!("/nodes/{}", nodes.len());
        let config = config::project(
            state,
            config,
            &format!("{prefix}/config"),
            limits.configuration_entries,
        )?;
        state
            .rows
            .push(Row::Identity(path.clone(), EntityIdentity::of(node)));
        state.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::Unproven,
                source: path.clone(),
                destination: format!("{prefix}/id"),
                normalization: Some(Normalization::SourceType),
            },
            "v1_graph_local_note_identity_v1".into(),
        ));
        keys.insert(*key, node);
        nodes.push(NoteGridNode {
            id: node,
            description: String::new(),
            config,
        });
    }
    let edges = topology::edges(state, draft, &keys, &nodes, allocation)?;
    for path in &draft.invalid_edges {
        state
            .rows
            .push(Row::Omitted(path.clone(), Omission::InvalidTopology));
    }
    let authored_outgoing = topology::authored_outgoing(draft)?;
    let Some(output) = topology::output(&keys, &nodes, &edges, &authored_outgoing) else {
        return Ok(None);
    };
    let repaired_topology = state.rows.iter().any(|row| {
        matches!(
            row,
            Row::Omitted(
                _,
                Omission::InvalidIdentity
                    | Omission::InvalidTopology
                    | Omission::DependentOmission
                    | Omission::UnsupportedKind
            )
        )
    });
    let has_stream_output = nodes.iter().any(|node| node.config.stream_output());
    let lost_possible_stream = draft.nodes.iter().any(|(_, key, body, _)| {
        (key.is_none() || body.is_none())
            && !matches!(
                body.as_ref().map(ProjectSourceRecord::kind),
                Some(
                    ProjectRecordKind::NoteLfo
                        | ProjectRecordKind::NoteSteps
                        | ProjectRecordKind::NoteEnvelope
                )
            )
    });
    let (output_reason, output_policy) =
        if repaired_topology && (has_stream_output || lost_possible_stream) {
            if output == NoteGridOutput::Source {
                (
                    Normalization::NativeDefault,
                    "native_note_graph_source_output_after_topology_omissions_v1",
                )
            } else {
                (
                    Normalization::SourceRepair,
                    "native_note_graph_retained_authored_terminal_after_omissions_v1",
                )
            }
        } else {
            (
                Normalization::SourceType,
                "v1_note_grid_drawn_spine_terminal_v1",
            )
        };
    state.identity(record, id, "/id".into())?;
    let name = state.value(
        record,
        "name",
        "/name".into(),
        "\"\"",
        false,
        super::values::Wire::Plain,
    )?;
    let description = state.value(
        record,
        "description",
        "/description".into(),
        "\"\"",
        true,
        super::values::Wire::Plain,
    )?;
    let color = color(state, record)?;
    let mut layout_rows = Vec::new();
    let mut positions = Vec::new();
    for (path, key) in &draft.descriptions {
        if let Some(index) = key
            .and_then(|key| keys.get(&key))
            .and_then(|node| nodes.iter().position(|n| n.id == *node))
        {
            match state
                .source
                .value(path)
                .and_then(|raw| serde_json::from_str::<String>(raw).ok())
            {
                Some(value) => {
                    nodes[index].description = value;
                    state.rows.push(Row::Field(
                        metadata::Transfer {
                            origin: metadata::TransferOrigin::Source,
                            source: path.clone(),
                            destination: format!("/nodes/{index}/description"),
                            normalization: None,
                        },
                        String::new(),
                    ));
                }
                None => state.rows.push(Row::Field(
                    metadata::Transfer {
                        origin: metadata::TransferOrigin::RejectedSource,
                        source: path.clone(),
                        destination: format!("/nodes/{index}/description"),
                        normalization: Some(Normalization::NativeDefault),
                    },
                    "native_note_node_description_empty_v1".into(),
                )),
            }
        } else {
            state
                .rows
                .push(Row::Omitted(path.clone(), metadata_omission(draft, *key)));
        }
    }
    for (path, key, position) in &draft.positions {
        let node = key.and_then(|key| keys.get(&key)).copied();
        if let (Some(node), Some(position)) = (node, position) {
            let offset = state.rows.len();
            let prefix = format!("/nodes/{}/position", positions.len());
            let x = state.value(
                position,
                "x",
                format!("{prefix}/x"),
                "0.0",
                false,
                super::values::Wire::Float,
            )?;
            let y = state.value(
                position,
                "y",
                format!("{prefix}/y"),
                "0.0",
                false,
                super::values::Wire::Float,
            )?;
            state.unknown(position);
            if position.is_empty() {
                for component in ["x", "y"] {
                    state.rows.push(Row::Field(
                        metadata::Transfer {
                            origin: metadata::TransferOrigin::ProjectProjection,
                            source: position.path().clone(),
                            destination: format!("{prefix}/{component}"),
                            normalization: Some(Normalization::NativeDefault),
                        },
                        "native_empty_note_position_defaults_v1".into(),
                    ));
                }
            }
            layout_rows.extend(state.rows.drain(offset..));
            layout_rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::Unproven,
                    source: path.clone(),
                    destination: format!("/nodes/{}/node", positions.len()),
                    normalization: Some(Normalization::SourceType),
                },
                "v1_note_position_owned_node_v1".into(),
            ));
            positions.push(NodeLayout {
                node,
                position: CanvasPosition { x, y },
            });
        } else {
            state.rows.push(Row::Omitted(
                path.clone(),
                if node.is_none() {
                    metadata_omission(draft, *key)
                } else {
                    Omission::InvalidValue
                },
            ));
        }
    }
    for name in ["node_descriptions", "node_positions"] {
        if let Some(field) = record.field(name)?
            && !field.raw().starts_with('{')
        {
            state.rows.push(Row::RejectedValue(field.path().clone()));
        }
    }
    if nodes.is_empty()
        && draft.descriptions.is_empty()
        && let Some(field) = record.field("node_descriptions")?
        && field.raw().starts_with('{')
    {
        state.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::ProjectProjection,
                source: field.path().clone(),
                destination: "/nodes".into(),
                normalization: Some(Normalization::SourceDefault),
            },
            "v1_empty_note_descriptions_without_nodes_v1".into(),
        ));
    }
    // Missing annotations are source map defaults, not inferred node identities.
    for (index, node) in nodes.iter().enumerate() {
        let described = draft.descriptions.iter().any(|(_, key)| {
            key.and_then(|key| keys.get(&key))
                .is_some_and(|id| *id == node.id)
        });
        if !described {
            let reason = match record.field("node_descriptions")? {
                None => Normalization::SourceDefault,
                Some(field) if field.raw().starts_with('{') => Normalization::SourceDefault,
                Some(_) => Normalization::NativeDefault,
            };
            state.transfer_policy(
                record,
                "node_descriptions",
                format!("/nodes/{index}/description"),
                Some(reason),
                "v1_unannotated_note_node_description_or_native_empty_v1".into(),
            )?;
        }
    }
    for (source, destination, map) in [("nodes", "/nodes", true), ("connections", "/edges", false)]
    {
        let reason = match record.field(source)? {
            None => Normalization::SourceDefault,
            Some(field) if field.raw().starts_with(if map { '{' } else { '[' }) => {
                Normalization::SourceType
            }
            Some(_) => Normalization::NativeDefault,
        };
        state.transfer(record, source, destination.into(), Some(reason))?;
    }
    let reason = match record.field("node_positions")? {
        None => Normalization::SourceDefault,
        Some(field) if field.raw().starts_with('{') => Normalization::SourceType,
        Some(_) => Normalization::NativeDefault,
    };
    layout_rows.push(Row::Field(
        metadata::Transfer {
            origin: if record.field("node_positions")?.is_some() {
                metadata::TransferOrigin::Source
            } else {
                metadata::TransferOrigin::DefaultAnchor
            },
            source: metadata::field_path(record, "node_positions")?,
            destination: "/nodes".into(),
            normalization: Some(reason),
        },
        "v1_note_graph_position_collection_v1".into(),
    ));
    state.rows.push(Row::Field(
        metadata::Transfer {
            origin: metadata::TransferOrigin::Unproven,
            source: record.path().clone(),
            destination: "/output".into(),
            normalization: Some(output_reason),
        },
        output_policy.into(),
    ));
    state.unknown(record);
    let layout = GraphLayout {
        version: EditorLayoutVersion,
        id: allocation.allocate()?,
        scope: EditorLayoutScope::Graph { graph: id },
        nodes: positions,
        groups: Vec::new(),
        viewport: None,
    };
    let graph = NoteGrid {
        id,
        name,
        description,
        color,
        nodes,
        edges,
        output,
    };
    graph
        .validate_structure()
        .map_err(|_| ProjectPatternsError::Context)?;
    Ok(Some(GraphProjection {
        graph,
        layout,
        source: record.path().clone(),
        rows: std::mem::take(&mut state.rows),
        layout_rows,
    }))
}
fn metadata_omission(draft: &Draft, key: Option<LegacyNoteNodeKey>) -> Omission {
    if key.is_some_and(|key| draft.nodes.iter().any(|(_, k, _, _)| *k == Some(key))) {
        Omission::DependentOmission
    } else {
        Omission::InvalidIdentity
    }
}
fn color(
    state: &mut State,
    record: &ProjectSourceRecord,
) -> Result<Option<ProjectColor>, ProjectPatternsError> {
    let Some(color) = state.block(record, "color", ProjectRecordKind::NoteColor)? else {
        state.absent_block(record, "color", "/color".into())?;
        return Ok(None);
    };
    let before = state.repairs;
    let r: u8 = state.value(
        &color,
        "r",
        "/color/0".into(),
        "0",
        false,
        super::values::Wire::Plain,
    )?;
    let g: u8 = state.value(
        &color,
        "g",
        "/color/1".into(),
        "0",
        false,
        super::values::Wire::Plain,
    )?;
    let b: u8 = state.value(
        &color,
        "b",
        "/color/2".into(),
        "0",
        false,
        super::values::Wire::Plain,
    )?;
    state.unknown(&color);
    state.transfer(
        record,
        "color",
        "/color".into(),
        Some(if before == state.repairs {
            Normalization::SourceType
        } else {
            Normalization::SourceRepair
        }),
    )?;
    Ok(Some(ProjectColor::new([r, g, b, 255])))
}
