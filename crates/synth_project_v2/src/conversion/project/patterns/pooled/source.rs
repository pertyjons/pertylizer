use super::*;
fn block(
    state: &State,
    path: &JsonPointer,
    kind: ProjectRecordKind,
) -> Result<Option<ProjectSourceRecord>, ProjectPatternsError> {
    if !state
        .source
        .value(path)
        .is_some_and(|raw| raw.starts_with(['{', '[']))
    {
        return Ok(None);
    }
    Ok(Some(ProjectSourceRecord::capture(
        state.source.clone(),
        path.clone(),
        kind,
        state.fields,
    )?))
}
struct Collection {
    paths: Vec<JsonPointer>,
    expected_shape: bool,
}
fn collection(
    state: &State,
    parent: &ProjectSourceRecord,
    key: &str,
    limit: usize,
    map: bool,
) -> Result<Collection, ProjectPatternsError> {
    let Some(field) = parent.field(key)? else {
        return Ok(Collection {
            paths: Vec::new(),
            expected_shape: false,
        });
    };
    if !field.raw().starts_with(['{', '[']) {
        return Ok(Collection {
            paths: Vec::new(),
            expected_shape: false,
        });
    }
    let capture = ProjectSourceRecord::capture(
        state.source.clone(),
        field.path().clone(),
        ProjectRecordKind::RackUnknown,
        SourceRecordFieldCount::new(limit),
    )
    .map_err(|e| match e {
        SourceRecordError::Limit => ProjectPatternsError::GraphLimit,
        e => ProjectPatternsError::Record(e),
    })?;
    Ok(Collection {
        paths: capture.unknown_fields().cloned().collect(),
        expected_shape: field.raw().starts_with(if map { '{' } else { '[' }),
    })
}
fn key(path: &JsonPointer) -> Option<LegacyNoteNodeKey> {
    let spelling = path.as_str().rsplit('/').next()?;
    crate::schema::json::legacy_u32_map_key::<serde::de::value::Error>(spelling)
        .ok()
        .map(LegacyNoteNodeKey::new)
}
fn node(
    state: &State,
    path: &JsonPointer,
    entries: LegacyNoteConfigEntries,
) -> Result<(Option<ProjectSourceRecord>, Omission), ProjectPatternsError> {
    let Some(tag) = block(state, path, ProjectRecordKind::NoteNode)? else {
        return Ok((None, Omission::InvalidTopology));
    };
    let mut count = tag.unknown_fields().count();
    let mut selected = None;
    let mut omission = Omission::InvalidTopology;
    for name in [
        "Processor",
        "Euclidean",
        "ProbabilityGate",
        "NoteLfo",
        "StepLfo",
        "NoteEnvelope",
        "NoteScriptTransform",
        "NoteDelay",
        "Ratchet",
    ] {
        let Some(field) = tag.field(name)? else {
            continue;
        };
        count += 1;
        if name == "Processor" {
            let stage = super::super::racks::stage(state, field.path().clone(), entries)?;
            selected = stage.body;
            omission = stage.omission;
        } else if let Some(kind) = config::profile(name) {
            let body = block(state, field.path(), kind)?;
            if let Some(body) = &body {
                if kind == ProjectRecordKind::NoteSteps
                    && let Some(steps) = body.field("steps")?
                {
                    match bounded_array(steps.raw(), entries.get()) {
                        Err(SourceArrayError::Limit) => {
                            return Err(ProjectPatternsError::GraphLimit);
                        }
                        Ok(_) | Err(SourceArrayError::Json(_)) => {}
                    }
                }
                for key in match kind {
                    ProjectRecordKind::NoteLfo => &["shape"][..],
                    ProjectRecordKind::NoteEnvelope => &["trigger"][..],
                    _ => &[][..],
                } {
                    let _bounded = state.block(body, key, ProjectRecordKind::RackUnknown)?;
                }
            }
            selected = body;
        }
    }
    for path in tag.unknown_fields() {
        let _bounded = block(state, path, ProjectRecordKind::RackUnknown)?;
    }
    if tag.shape() != SourceRecordShape::Object || count != 1 {
        return Ok((None, Omission::InvalidTopology));
    }
    if tag.unknown_fields().next().is_some() {
        omission = Omission::UnsupportedKind;
    }
    Ok((selected, omission))
}
pub(super) fn preflight(
    state: &State,
    pool: &ProjectOwnerPool,
    limits: ProjectNoteGraphLimits,
) -> Result<Vec<Draft>, ProjectPatternsError> {
    let mut drafts = Vec::new();
    let mut nodes = 0usize;
    let mut edges = 0usize;
    let mut metadata = 0usize;
    for entry in pool.entries() {
        let record = block(state, entry.path(), ProjectRecordKind::NoteGraph)?;
        let mut draft = Draft {
            invalid_topology: false,
            record,
            nodes: Vec::new(),
            edges: Vec::new(),
            invalid_edges: Vec::new(),
            descriptions: Vec::new(),
            positions: Vec::new(),
        };
        if let Some(record) = &draft.record {
            for (name, shape) in [("nodes", '{'), ("connections", '[')] {
                if record
                    .field(name)?
                    .is_some_and(|field| !field.raw().starts_with(shape))
                {
                    draft.invalid_topology = true;
                }
            }
            let remaining = limits
                .nodes
                .get()
                .checked_sub(nodes)
                .ok_or(ProjectPatternsError::GraphLimit)?;
            let raw = collection(
                state,
                record,
                "nodes",
                remaining.min(limits.nodes_per_graph.get()),
                true,
            )?;
            nodes = nodes
                .checked_add(raw.paths.len())
                .ok_or(ProjectPatternsError::GraphLimit)?;
            for path in raw.paths {
                let (body, reason) = node(state, &path, limits.configuration_entries)?;
                if !raw.expected_shape {
                    continue;
                }
                let key = key(&path);
                draft.nodes.push((
                    path,
                    key,
                    body,
                    if key.is_none() {
                        Omission::InvalidIdentity
                    } else {
                        reason
                    },
                ));
            }
            draft.nodes.sort_by_key(|(_, key, _, _)| *key);
            let remaining = limits
                .edges
                .get()
                .checked_sub(edges)
                .ok_or(ProjectPatternsError::GraphLimit)?;
            let raw = collection(
                state,
                record,
                "connections",
                remaining.min(limits.edges_per_graph.get()),
                false,
            )?;
            edges = edges
                .checked_add(raw.paths.len())
                .ok_or(ProjectPatternsError::GraphLimit)?;
            for path in raw.paths {
                if let Some(edge) = block(state, &path, ProjectRecordKind::NoteEdge)? {
                    let _bounded = state.block(&edge, "port", ProjectRecordKind::RackUnknown)?;
                    if raw.expected_shape {
                        draft.edges.push(edge);
                    }
                } else {
                    if raw.expected_shape {
                        draft.invalid_edges.push(path);
                    }
                }
            }
            for name in ["node_descriptions", "node_positions"] {
                let remaining = limits
                    .metadata
                    .get()
                    .checked_sub(metadata)
                    .ok_or(ProjectPatternsError::GraphLimit)?;
                let raw = collection(state, record, name, remaining, true)?;
                metadata = metadata
                    .checked_add(raw.paths.len())
                    .ok_or(ProjectPatternsError::GraphLimit)?;
                for path in raw.paths {
                    if name == "node_positions" {
                        let position = block(state, &path, ProjectRecordKind::NotePosition)?;
                        if raw.expected_shape {
                            draft.positions.push((path.clone(), key(&path), position));
                        }
                    } else {
                        let _bounded = block(state, &path, ProjectRecordKind::RackUnknown)?;
                        if raw.expected_shape {
                            draft.descriptions.push((path.clone(), key(&path)));
                        }
                    }
                }
            }
            draft.positions.sort_by_key(|(_, key, _)| *key);
            let _bounded = state.block(record, "color", ProjectRecordKind::NoteColor)?;
        }
        drafts.push(draft);
    }
    Ok(drafts)
}
