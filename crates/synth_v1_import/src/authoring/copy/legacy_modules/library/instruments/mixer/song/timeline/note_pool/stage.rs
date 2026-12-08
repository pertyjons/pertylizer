use super::*;
use crate::authoring::saved_note_config::SavedLegacyNoteConfig;
use synth_project_v2::{
    document::ProjectCandidate,
    editor::{GraphLayout, NodeLayout},
    identity::NodeId,
    note_grid::{NoteGrid, NoteGridEdge, NoteGridNode, NoteGridOutput, NoteInput, NoteSignal},
};
fn layout(id: EditorLayoutId, graph: GraphId, nodes: Vec<NodeLayout>) -> GraphLayout {
    GraphLayout {
        version: synth_project_v2::editor::EditorLayoutVersion,
        id,
        scope: synth_project_v2::editor::EditorLayoutScope::Graph { graph },
        nodes,
        groups: Vec::new(),
        viewport: None,
    }
}
fn mapped(
    map: &BTreeMap<crate::authoring::saved_note_pool::LegacyNoteNodeKey, NodeId>,
    source: crate::authoring::saved_note_pool::LegacyNoteNodeKey,
) -> JoinResult<NodeId> {
    map.get(&source)
        .copied()
        .ok_or_else(|| invalid("note_graphs", "missing private scoped node allocation"))
}
pub(super) fn append(
    candidate: &mut ProjectCandidate,
    source: SavedLegacyNotePool,
    timeline: &SavedLegacyTimeline,
    limits: LegacyRetiredRackLimits,
) -> JoinResult<(LegacyNotePoolJoinReport, TimelineGraphBindings)> {
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut report = LegacyNotePoolJoinReport {
        source,
        graphs: Vec::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
        racks: Vec::new(),
    };
    let mut bindings = TimelineGraphBindings::default();
    let sorted: BTreeMap<_, _> = report
        .source
        .graphs()
        .iter()
        .map(|g| (g.key(), g))
        .collect();
    for (key, source) in sorted {
        let graph: GraphId = batch.allocate()?;
        let editor: EditorLayoutId = batch.allocate()?;
        let mut map = BTreeMap::new();
        let mut nodes = Vec::new();
        let mut positions = Vec::new();
        for (key, source_node) in source.nodes() {
            let node: NodeId = batch.allocate()?;
            let _previous = map.insert(*key, node);
            report.nodes.push(LegacyPooledNodeBinding {
                source: LegacyScopedNoteNodeKey {
                    graph: source.key(),
                    node: *key,
                },
                node,
            });
            nodes.push(NoteGridNode {
                id: node,
                description: source_node.description().to_owned(),
                config: source_node.config().clone(),
            });
            if let Some(position) = source_node.position() {
                positions.push(NodeLayout { node, position });
            }
        }
        let mut edges = Vec::new();
        for source_edge in source.connections() {
            let edge = batch.allocate()?;
            edges.push(NoteGridEdge {
                id: edge,
                from: mapped(&map, source_edge.from())?,
                to: mapped(&map, source_edge.to())?,
                signal: source_edge.signal(),
                input: source_edge.input().clone(),
            });
            report.edges.push(LegacyPooledEdgeBinding {
                source_graph: key,
                source_index: source_edge.source_index(),
                edge,
            });
        }
        let output = source
            .output()
            .map(|key| mapped(&map, key).map(NoteGridOutput::Node))
            .transpose()?
            .unwrap_or(NoteGridOutput::Source);
        candidate.note_graphs.push(NoteGrid {
            id: graph,
            name: source.name().to_owned(),
            description: source.description().to_owned(),
            color: source.color(),
            nodes,
            edges,
            output,
        });
        candidate
            .editor
            .layouts
            .push(layout(editor, graph, positions));
        report.graphs.push(LegacyPooledGraphBinding {
            source: key,
            graph,
            layout: editor,
        });
        let _previous = bindings.pool.insert(key, graph);
    }
    append_racks(
        candidate,
        timeline,
        limits,
        &mut batch,
        &mut report.racks,
        &mut bindings,
    )?;
    candidate.allocation = batch.candidate_snapshot(&authority)?;
    Ok((report, bindings))
}
fn append_racks(
    candidate: &mut ProjectCandidate,
    timeline: &SavedLegacyTimeline,
    limits: LegacyRetiredRackLimits,
    batch: &mut synth_project_v2::authoring::AllocationBatch,
    racks: &mut Vec<LegacyRetiredRackBinding>,
    bindings: &mut TimelineGraphBindings,
) -> JoinResult<()> {
    let mut total = 0usize;
    let sorted: BTreeMap<_, _> = timeline
        .patterns
        .iter()
        .map(|(key, pattern)| (*key, pattern))
        .collect();
    for (key, pattern) in sorted {
        let path = format!("patterns[{}].processors", key.get());
        let fields = &pattern.entry.fields;
        let reference_path = format!("patterns[{}].note_graph", key.get());
        let reference: Option<u32> = super::super::source::read(
            super::super::source::field(fields, "note_graph").unwrap_or("null"),
            &reference_path,
        )?;
        let pooled = reference
            .map(|key| {
                bindings
                    .pool
                    .get(&LegacyNoteGraphKey::new(key))
                    .copied()
                    .ok_or_else(|| {
                        invalid(
                            &reference_path,
                            "missing source pooled Note Grid; fallback is not inferred",
                        )
                    })
            })
            .transpose()?;
        let cap = limits
            .stages_per_pattern
            .get()
            .min(limits.stages.get().saturating_sub(total));
        let raw = rack_entries(
            super::super::source::field(fields, "processors").unwrap_or("[]"),
            cap,
            &path,
        )?;
        total += raw.len();
        if raw.is_empty() {
            continue;
        }
        let graph: GraphId = batch.allocate()?;
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut stages = Vec::new();
        let mut previous = None;
        for (index, raw) in raw.into_iter().enumerate() {
            // Check the complete tagged wrapper size before constructing it.
            const PREFIX: &str = "{\"Processor\":";
            let bytes = raw
                .get()
                .len()
                .checked_add(PREFIX.len() + 1)
                .ok_or_else(|| invalid(&path, "configuration byte arithmetic"))?;
            if bytes > limits.configuration.bytes.get() {
                return Err(invalid(&path, "configuration byte capacity"));
            }
            let wrapped = format!("{PREFIX}{}}}", raw.get());
            let (config, receipt) = SavedLegacyNoteConfig::parse(&wrapped, limits.configuration)
                .and_then(SavedLegacyNoteConfig::project)
                .map_err(|e| invalid(&path, e.to_string()))?
                .into_parts();
            let node: NodeId = batch.allocate()?;
            if let Some(from) = previous {
                edges.push(NoteGridEdge {
                    id: batch.allocate()?,
                    from,
                    to: node,
                    signal: NoteSignal::Notes,
                    input: NoteInput::Notes,
                });
            }
            nodes.push(NoteGridNode {
                id: node,
                description: String::new(),
                config,
            });
            stages.push(LegacyRetiredStageBinding {
                source_index: LegacyRetiredStageIndex::new(index),
                node,
                receipt,
            });
            previous = Some(node);
        }
        let name: String = super::super::source::read(
            super::super::source::required(fields, "name", &path)?,
            &path,
        )?;
        candidate.note_graphs.push(NoteGrid {
            id: graph,
            name: format!("{name} processors"),
            description: "Imported ordered note processors.".to_owned(),
            color: None,
            nodes,
            edges,
            output: previous.map_or(NoteGridOutput::Source, NoteGridOutput::Node),
        });
        let _previous = bindings.racks.insert(key, graph);
        racks.push(LegacyRetiredRackBinding {
            source: key,
            graph,
            disposition: pooled.map_or(LegacyRetiredRackDisposition::Active, |graph| {
                LegacyRetiredRackDisposition::ShadowedByPool { graph }
            }),
            stages,
        });
    }
    Ok(())
}

struct RackEntries {
    limit: usize,
}
impl<'de> serde::de::DeserializeSeed<'de> for RackEntries {
    type Value = Vec<&'de serde_json::value::RawValue>;
    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> serde::de::Visitor<'de> for RackEntries {
    type Value = Vec<&'de serde_json::value::RawValue>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bounded processor sequence")
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut entries = Vec::new();
        while let Some(raw) = seq.next_element::<&serde_json::value::RawValue>()? {
            if entries.len() == self.limit {
                return Err(serde::de::Error::custom("processor stage capacity"));
            }
            entries.push(raw);
        }
        Ok(entries)
    }
}
fn rack_entries<'a>(
    text: &'a str,
    limit: usize,
    path: &str,
) -> JoinResult<Vec<&'a serde_json::value::RawValue>> {
    use serde::de::DeserializeSeed;
    let mut de = serde_json::Deserializer::from_str(text);
    let entries = RackEntries { limit }
        .deserialize(&mut de)
        .map_err(|e| invalid(path, e.to_string()))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(entries)
}
