use super::*;
use synth_core::PortDirection;
use synth_project_v2::graph::GraphEndpoint;
fn endpoint(
    record: &ProjectSourceRecord,
    key: &str,
) -> Result<Option<LegacyModNodeKey>, ProjectModGridError> {
    Ok(record
        .field(key)?
        .and_then(|f| serde_json::from_str::<u32>(f.raw()).ok())
        .map(LegacyModNodeKey::new))
}
fn reaches(
    edges: &BTreeMap<LegacyModNodeKey, Vec<LegacyModNodeKey>>,
    from: LegacyModNodeKey,
    to: LegacyModNodeKey,
) -> bool {
    let mut pending = vec![from];
    let mut seen = BTreeSet::new();
    while let Some(node) = pending.pop() {
        if node == to {
            return true;
        }
        if seen.insert(node)
            && let Some(next) = edges.get(&node)
        {
            pending.extend(next.iter().copied());
        }
    }
    false
}
fn port(
    catalogue: &Catalogue,
    source_version: synth_project_v2::format::LegacyProjectVersion,
    node: &ModGridNode,
    kind: Option<ModuleType>,
    name: &str,
    direction: PortDirection,
) -> Option<PortKey> {
    let valid = match &node.config {
        ModGridConfig::Module { .. } => kind
            .and_then(|kind| catalogue.module(source_version, kind))
            .is_some_and(|module| {
                module
                    .ports()
                    .any(|port| port.name().as_str() == name && *port.direction() == direction)
            }),
        ModGridConfig::Target { .. } => direction == PortDirection::Input && name == "in",
        _ => direction == PortDirection::Output,
    };
    let name = if !matches!(
        node.config,
        ModGridConfig::Module { .. } | ModGridConfig::Target { .. }
    ) && direction == PortDirection::Output
    {
        "out"
    } else {
        name
    };
    valid
        .then(|| PortKey::try_from(name.to_owned()).ok())
        .flatten()
}
pub(super) struct ReplayedEdges {
    pub(super) edges: Vec<ModGridEdge>,
    pub(super) native_repair: bool,
}
pub(super) fn project(
    state: &mut State,
    draft: &Draft,
    keys: &BTreeMap<LegacyModNodeKey, NodeId>,
    nodes: &[ModGridNode],
    catalogue: &Catalogue,
    allocation: &mut AllocationBatch,
) -> Result<ReplayedEdges, ProjectModGridError> {
    let mut kinds = BTreeMap::new();
    for node in &draft.nodes {
        if node.tag == Some("Module")
            && let Some(id) = node.key.and_then(|key| keys.get(&key))
            && let Some(body) = &node.body
            && let Some(kind) = body
                .field("module_type")?
                .and_then(|field| serde_json::from_str::<ModuleType>(field.raw()).ok())
        {
            kinds.insert(*id, kind);
        }
    }
    let mut native_repair = false;
    let mut declared = BTreeMap::new();
    for node in &draft.nodes {
        if let Some(key) = node.key {
            let entry = declared.entry(key).or_insert((0usize, false, false));
            entry.0 += 1;
            entry.1 |= node.tag == Some("Target");
            entry.2 |= node.tag.is_none();
        }
    }
    let mut claimed = BTreeSet::new();
    let mut source_edges = BTreeMap::new();
    let mut result = vec![];
    for path in &draft.edges {
        let Some(record) = source::record(state, path, ProjectRecordKind::ModEdge)? else {
            native_repair = true;
            state.omitted(path.clone(), Omission::InvalidTopology);
            continue;
        };
        state.unknown(&record);
        let from = endpoint(&record, "from")?;
        let to = endpoint(&record, "to")?;
        let from_port = record
            .field("from_port")?
            .and_then(|f| serde_json::from_str::<String>(f.raw()).ok());
        let to_port = record
            .field("to_port")?
            .and_then(|f| serde_json::from_str::<String>(f.raw()).ok());
        let malformed = from.is_none() || to.is_none() || from_port.is_none() || to_port.is_none();
        if malformed {
            native_repair = true;
            if let Some(to) = to
                && declared.contains_key(&to)
            {
                let source_may_write = match from {
                    None => true,
                    Some(from) => declared.get(&from).is_some_and(|(_, sink, _)| !*sink),
                };
                let input_available = to_port
                    .as_ref()
                    .is_none_or(|port| !claimed.contains(&(to, port.clone())));
                if source_may_write
                    && input_available
                    && from.is_none_or(|from| !reaches(&source_edges, to, from))
                {
                    if let Some(to_port) = &to_port {
                        claimed.insert((to, to_port.clone()));
                    }
                    if let Some(from) = from {
                        source_edges.entry(from).or_insert_with(Vec::new).push(to);
                    }
                }
            }
            state.omitted(path.clone(), Omission::InvalidTopology);
            continue;
        }
        let (Some(from), Some(to), Some(from_port), Some(to_port)) = (from, to, from_port, to_port)
        else {
            return Err(ProjectModGridError::Context);
        };
        if !declared.contains_key(&from) || !declared.contains_key(&to) {
            state.omitted(path.clone(), Omission::InvalidIdentity);
            continue;
        }
        if declared.get(&from).is_some_and(|(_, sink, _)| *sink)
            || claimed.contains(&(to, to_port.clone()))
            || reaches(&source_edges, to, from)
        {
            state.omitted(path.clone(), Omission::InvalidTopology);
            continue;
        }
        // Keep V1's first writer and cycle history even when native drops the cable.
        if declared.get(&from).is_some_and(|(_, _, unknown)| *unknown) {
            native_repair = true;
        }
        claimed.insert((to, to_port.clone()));
        source_edges.entry(from).or_insert_with(Vec::new).push(to);
        let resolved = keys.get(&from).zip(keys.get(&to));
        let Some((from_id, to_id)) = resolved else {
            state.omitted(
                path.clone(),
                if declared.get(&from).is_some_and(|(count, _, _)| *count != 1)
                    || declared.get(&to).is_some_and(|(count, _, _)| *count != 1)
                {
                    Omission::InvalidIdentity
                } else {
                    Omission::DependentOmission
                },
            );
            continue;
        };
        let source = nodes
            .iter()
            .find(|n| n.id == *from_id)
            .ok_or(ProjectModGridError::Context)?;
        let target = nodes
            .iter()
            .find(|n| n.id == *to_id)
            .ok_or(ProjectModGridError::Context)?;
        let ports = port(
            catalogue,
            state.source.version(),
            source,
            kinds.get(from_id).copied(),
            &from_port,
            PortDirection::Output,
        )
        .zip(port(
            catalogue,
            state.source.version(),
            target,
            kinds.get(to_id).copied(),
            &to_port,
            PortDirection::Input,
        ));
        let Some((from_native, to_native)) = ports else {
            state.omitted(path.clone(), Omission::InvalidTopology);
            continue;
        };
        let id = allocation.allocate()?;
        if let Some((from_kind, to_kind)) = kinds.get(from_id).zip(kinds.get(to_id))
            && from_kind.is_voice_module()
            && to_kind.is_voice_module()
        {
            let source_module = catalogue
                .module(state.source.version(), *from_kind)
                .ok_or(ProjectModGridError::Context)?;
            let target_module = catalogue
                .module(state.source.version(), *to_kind)
                .ok_or(ProjectModGridError::Context)?;
            let source_port = source_module
                .ports()
                .find(|port| {
                    port.name().as_str() == from_native.as_str()
                        && *port.direction() == PortDirection::Output
                })
                .ok_or(ProjectModGridError::Context)?;
            let target_port = target_module
                .ports()
                .find(|port| {
                    port.name().as_str() == to_native.as_str()
                        && *port.direction() == PortDirection::Input
                })
                .ok_or(ProjectModGridError::Context)?;
            if !source_port.port_type().can_drive(*target_port.port_type()) {
                state.project_capability(
                    path.clone(),
                    id,
                    "v1_mod_grid_hosted_cable_types_rejected",
                );
            }
        }
        let index = result.len();
        state.rows.push(Row::CreatedIdentity(
            path.clone(),
            synth_project_v2::identity_table::EntityIdentity::of(id),
        ));
        for key in ["from", "to"] {
            state.field(
                &record,
                key,
                format!("/edges/{index}/{key}/node"),
                Some(Normalization::SourceType),
                "v1_mod_grid_cable_endpoint_v1",
            )?;
        }
        for (key, name) in [("from_port", "from"), ("to_port", "to")] {
            state.field(
                &record,
                key,
                format!("/edges/{index}/{name}/port"),
                if key == "from_port" && from_port != from_native.as_str() {
                    Some(Normalization::SourceType)
                } else {
                    None
                },
                if key == "from_port" && from_port != from_native.as_str() {
                    "v1_mod_grid_ignored_cheap_source_label_v1"
                } else {
                    "v1_mod_grid_cable_port_v1"
                },
            )?;
        }
        result.push(ModGridEdge {
            id,
            from: GraphEndpoint {
                node: *from_id,
                port: from_native,
            },
            to: GraphEndpoint {
                node: *to_id,
                port: to_native,
            },
        });
    }
    Ok(ReplayedEdges {
        edges: result,
        native_repair,
    })
}
