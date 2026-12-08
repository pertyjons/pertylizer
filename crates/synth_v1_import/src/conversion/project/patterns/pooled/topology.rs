use super::*;
use serde::Deserialize;
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Port {
    NoteStream,
    Value,
    Gate,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SourceEdgeKey {
    from: LegacyNoteNodeKey,
    to: LegacyNoteNodeKey,
    port: Port,
    input: LegacyNoteControlIndex,
}
struct StreamInputRepair {
    source: JsonPointer,
    key: SourceEdgeKey,
}
struct Sanitized<'a> {
    kept: Vec<&'a ProjectSourceRecord>,
    repairs: Vec<StreamInputRepair>,
}
struct EdgeDraft<'a> {
    record: &'a ProjectSourceRecord,
    from: NodeId,
    to: NodeId,
    signal: NoteSignal,
    input: NoteInput,
}
fn endpoint(
    record: &ProjectSourceRecord,
    key: &str,
) -> Result<Option<LegacyNoteNodeKey>, ProjectPatternsError> {
    Ok(record
        .field(key)?
        .and_then(|f| serde_json::from_str(f.raw()).ok())
        .map(LegacyNoteNodeKey::new))
}
fn selected<'a>(
    state: &mut State,
    record: &'a ProjectSourceRecord,
    draft: &Draft,
    keys: &BTreeMap<LegacyNoteNodeKey, NodeId>,
    nodes: &[NoteGridNode],
) -> Result<Option<EdgeDraft<'a>>, ProjectPatternsError> {
    let (from, to) = (endpoint(record, "from")?, endpoint(record, "to")?);
    let mut reason = None;
    for endpoint in [from, to] {
        match endpoint {
            None => reason = Some(Omission::InvalidIdentity),
            Some(key) if !keys.contains_key(&key) => {
                let declared = draft.nodes.iter().any(|(_, k, _, _)| *k == Some(key));
                let next = if declared {
                    Omission::DependentOmission
                } else {
                    Omission::InvalidIdentity
                };
                if !matches!(reason, Some(Omission::InvalidIdentity)) {
                    reason = Some(next);
                }
            }
            _ => {}
        }
    }
    if let Some(reason) = reason {
        state.rows.push(Row::Omitted(record.path().clone(), reason));
        return Ok(None);
    }
    let from = from
        .and_then(|key| keys.get(&key))
        .copied()
        .ok_or(ProjectPatternsError::Context)?;
    let to = to
        .and_then(|key| keys.get(&key))
        .copied()
        .ok_or(ProjectPatternsError::Context)?;
    let port = record
        .field("port")?
        .and_then(|f| serde_json::from_str::<Port>(f.raw()).ok());
    let index = match record.field("to_input")? {
        None => Some(LegacyNoteControlIndex::new(0)),
        Some(f) => serde_json::from_str::<u8>(f.raw())
            .ok()
            .map(LegacyNoteControlIndex::new),
    };
    let source = nodes
        .iter()
        .find(|n| n.id == from)
        .ok_or(ProjectPatternsError::Context)?;
    let target = nodes
        .iter()
        .find(|n| n.id == to)
        .ok_or(ProjectPatternsError::Context)?;
    let choice = match (port, index) {
        (Some(Port::NoteStream), _)
            if source.config.stream_output() && target.config.stream_input() =>
        {
            Some((NoteSignal::Notes, NoteInput::Notes))
        }
        (Some(port), Some(index)) if source.config.value_output() => {
            let key = match (&target.config, index.get()) {
                (synth_project_v2::note_grid::NoteGridConfig::ProbabilityGate { .. }, 0) => {
                    Some("threshold")
                }
                (synth_project_v2::note_grid::NoteGridConfig::Script { .. }, 0) => Some("in1"),
                (synth_project_v2::note_grid::NoteGridConfig::Script { .. }, 1) => Some("in2"),
                (synth_project_v2::note_grid::NoteGridConfig::Script { .. }, 2) => Some("in3"),
                (synth_project_v2::note_grid::NoteGridConfig::Script { .. }, 3) => Some("in4"),
                _ => None,
            };
            match (port, key) {
                (Port::Value, Some(key)) => Some((
                    NoteSignal::Value,
                    NoteInput::Control(
                        PortKey::try_from(key.to_owned())
                            .map_err(|_| ProjectPatternsError::Context)?,
                    ),
                )),
                (Port::Gate, Some(key)) => Some((
                    NoteSignal::Gate,
                    NoteInput::Control(
                        PortKey::try_from(key.to_owned())
                            .map_err(|_| ProjectPatternsError::Context)?,
                    ),
                )),
                _ => None,
            }
        }
        _ => None,
    };
    let Some((signal, input)) = choice else {
        state.rows.push(Row::Omitted(
            record.path().clone(),
            Omission::InvalidTopology,
        ));
        return Ok(None);
    };
    Ok(Some(EdgeDraft {
        record,
        from,
        to,
        signal,
        input,
    }))
}
pub(super) fn edges(
    state: &mut State,
    draft: &Draft,
    keys: &BTreeMap<LegacyNoteNodeKey, NodeId>,
    nodes: &[NoteGridNode],
    allocation: &mut AllocationBatch,
) -> Result<Vec<NoteGridEdge>, ProjectPatternsError> {
    let Sanitized { kept, repairs } = unshadowed(state, draft)?;
    let mut candidates = Vec::new();
    for edge in kept {
        if let Some(edge) = selected(state, edge, draft, keys, nodes)? {
            candidates.push(edge);
        }
    }
    let mut writers = BTreeMap::new();
    let mut streams = BTreeMap::new();
    for edge in &candidates {
        *writers
            .entry((edge.to, edge.input.clone()))
            .or_insert(0usize) += 1;
        if edge.signal == NoteSignal::Notes {
            *streams.entry(edge.from).or_insert(0usize) += 1;
        }
    }
    let mut edges = Vec::new();
    let mut retained_streams = BTreeSet::new();
    for edge in candidates {
        if writers
            .get(&(edge.to, edge.input.clone()))
            .is_some_and(|count| *count > 1)
            || (edge.signal == NoteSignal::Notes
                && streams.get(&edge.from).is_some_and(|count| *count > 1))
        {
            state.rows.push(Row::Omitted(
                edge.record.path().clone(),
                Omission::InvalidTopology,
            ));
            continue;
        }
        let prefix = format!("/edges/{}", edges.len());
        let id = allocation.allocate()?;
        state.rows.push(Row::Identity(
            edge.record.path().clone(),
            EntityIdentity::of(id),
        ));
        state.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::Unproven,
                source: edge.record.path().clone(),
                destination: format!("{prefix}/id"),
                normalization: Some(Normalization::SourceType),
            },
            "v1_note_graph_fresh_edge_identity_v1".into(),
        ));
        for (source, native) in [("from", "from"), ("to", "to"), ("port", "signal")] {
            state.transfer(
                edge.record,
                source,
                format!("{prefix}/{native}"),
                Some(Normalization::SourceType),
            )?;
        }
        if let Some(source) = edge
            .record
            .field("port")?
            .and_then(|field| field.unit_variant_path::<Port>())
        {
            state.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::ProjectProjection,
                    source,
                    destination: format!("{prefix}/signal"),
                    normalization: Some(Normalization::SourceType),
                },
                "v1_note_graph_unit_port_signal_v1".into(),
            ));
        }
        if edge.signal == NoteSignal::Notes {
            retained_streams.insert(stream_key(edge.record)?.ok_or(ProjectPatternsError::Context)?);
            if let Some(field) = edge.record.field("to_input")?
                && serde_json::from_str::<u8>(field.raw()).is_ok()
            {
                state
                    .rows
                    .push(Row::Omitted(field.path().clone(), Omission::SourceIgnored));
            }
            state.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::Unproven,
                    source: edge
                        .record
                        .field("port")?
                        .ok_or(ProjectPatternsError::Context)?
                        .path()
                        .clone(),
                    destination: format!("{prefix}/input"),
                    normalization: Some(Normalization::SourceType),
                },
                "v1_note_stream_input_role_v1".into(),
            ));
        } else {
            let reason = if edge.record.field("to_input")?.is_none() {
                Normalization::SourceDefault
            } else {
                Normalization::SourceType
            };
            state.transfer(
                edge.record,
                "to_input",
                format!("{prefix}/input"),
                Some(reason),
            )?;
        }
        state.unknown(edge.record);
        edges.push(NoteGridEdge {
            id,
            from: edge.from,
            to: edge.to,
            signal: edge.signal,
            input: edge.input,
        });
    }
    for repair in repairs {
        if retained_streams.contains(&repair.key) {
            state.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::Unproven,
                    source: repair.source,
                    destination: "/edges".into(),
                    normalization: Some(Normalization::SourceRepair),
                },
                "native_invalid_ignored_note_stream_input_zero_before_topology_v1".into(),
            ));
        }
    }
    Ok(edges)
}
/// Match V1's drawn-edge terminal rule in source key order; do not truncate
/// nodes or consult compiled programs, event buffers or non-edge execution reads.
pub(super) fn output(
    keys: &BTreeMap<LegacyNoteNodeKey, NodeId>,
    nodes: &[NoteGridNode],
    edges: &[NoteGridEdge],
    authored_outgoing: &BTreeSet<LegacyNoteNodeKey>,
) -> Option<NoteGridOutput> {
    let mut indegree: BTreeMap<_, usize> = nodes.iter().map(|node| (node.id, 0)).collect();
    let mut next: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut incoming = BTreeMap::new();
    let mut outgoing = BTreeSet::new();
    for edge in edges {
        let degree = indegree.get_mut(&edge.to)?;
        *degree = degree.checked_add(1)?;
        next.entry(edge.from).or_default().push(edge.to);
        if edge.signal == NoteSignal::Notes {
            incoming.insert(edge.to, edge.from);
            outgoing.insert(edge.from);
        }
    }
    let mut ready: BTreeSet<_> = indegree
        .iter()
        .filter_map(|(id, count)| (*count == 0).then_some(*id))
        .collect();
    let mut lengths: BTreeMap<NodeId, usize> = BTreeMap::new();
    while let Some(node) = ready.pop_first() {
        let length = match incoming.get(&node) {
            Some(parent) => lengths.get(parent)?.checked_add(1)?,
            None => 1,
        };
        lengths.insert(node, length);
        if let Some(children) = next.get(&node) {
            for child in children {
                let degree = indegree.get_mut(child)?;
                *degree = degree.checked_sub(1)?;
                if *degree == 0 {
                    ready.insert(*child);
                }
            }
        }
    }
    if lengths.len() != nodes.len() {
        return None;
    }
    let mut best = NoteGridOutput::Source;
    let mut longest = 0;
    for (key, id) in keys {
        let node = nodes.iter().find(|node| node.id == *id)?;
        if node.config.stream_output() && !outgoing.contains(id) && !authored_outgoing.contains(key)
        {
            let length = *lengths.get(id)?;
            if length > longest {
                longest = length;
                best = NoteGridOutput::Node(*id);
            }
        }
    }
    Some(best)
}

pub(super) fn authored_outgoing(
    draft: &Draft,
) -> Result<BTreeSet<LegacyNoteNodeKey>, ProjectPatternsError> {
    let mut result = BTreeSet::new();
    for edge in &draft.edges {
        if edge
            .field("port")?
            .and_then(|field| serde_json::from_str::<Port>(field.raw()).ok())
            == Some(Port::NoteStream)
            && let Some(from) = endpoint(edge, "from")?
        {
            result.insert(from);
        }
    }
    Ok(result)
}
fn stream_key(record: &ProjectSourceRecord) -> Result<Option<SourceEdgeKey>, ProjectPatternsError> {
    let (Some(from), Some(to)) = (endpoint(record, "from")?, endpoint(record, "to")?) else {
        return Ok(None);
    };
    let input = record
        .field("to_input")?
        .and_then(|field| serde_json::from_str::<u8>(field.raw()).ok())
        .map_or(LegacyNoteControlIndex::new(0), LegacyNoteControlIndex::new);
    Ok(Some(SourceEdgeKey {
        from,
        to,
        port: Port::NoteStream,
        input,
    }))
}
fn unshadowed<'a>(
    state: &mut State,
    draft: &'a Draft,
) -> Result<Sanitized<'a>, ProjectPatternsError> {
    let mut seen = BTreeSet::new();
    let mut inputs = BTreeSet::new();
    let mut kept = Vec::new();
    let mut repairs = Vec::new();
    for edge in draft.edges.iter().rev() {
        let port = edge
            .field("port")?
            .and_then(|field| serde_json::from_str::<Port>(field.raw()).ok());
        let field = edge.field("to_input")?;
        let mut index = match &field {
            None => Some(LegacyNoteControlIndex::new(0)),
            Some(field) => serde_json::from_str::<u8>(field.raw())
                .ok()
                .map(LegacyNoteControlIndex::new),
        };
        let repaired = port == Some(Port::NoteStream) && index.is_none();
        if repaired {
            index = Some(LegacyNoteControlIndex::new(0));
        }
        let (from, to) = (endpoint(edge, "from")?, endpoint(edge, "to")?);
        let key = match (from, to, port, index) {
            (Some(from), Some(to), Some(port), Some(input)) => Some(SourceEdgeKey {
                from,
                to,
                port,
                input,
            }),
            _ => None,
        };
        if repaired && let (Some(key), Some(field)) = (key, &field) {
            repairs.push(StreamInputRepair {
                source: field.path().clone(),
                key,
            });
        }
        let repeated = key.is_some_and(|key| !seen.insert(key));
        // Input ownership depends on the sink, even when the winning source
        // identity is undecodable and the edge will subsequently be omitted.
        let shadowed = match (to, port, index) {
            (Some(to), Some(port), Some(index)) if port != Port::NoteStream => {
                !inputs.insert((to, index))
            }
            _ => false,
        };
        if repeated || shadowed {
            state
                .rows
                .push(Row::Omitted(edge.path().clone(), Omission::SourceShadowed));
        } else {
            kept.push(edge);
        }
    }
    kept.reverse();
    Ok(Sanitized { kept, repairs })
}
