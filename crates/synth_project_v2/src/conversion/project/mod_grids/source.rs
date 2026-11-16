use super::*;
struct Collection {
    paths: Vec<JsonPointer>,
    shape: bool,
}
pub(super) fn record(
    state: &State,
    path: &JsonPointer,
    kind: ProjectRecordKind,
) -> Result<Option<ProjectSourceRecord>, ProjectModGridError> {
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
fn collection(
    state: &State,
    parent: &ProjectSourceRecord,
    key: &str,
    limit: usize,
    map: bool,
) -> Result<Collection, ProjectModGridError> {
    let Some(field) = parent.field(key)? else {
        return Ok(Collection {
            paths: vec![],
            shape: true,
        });
    };
    if !field.raw().starts_with(['{', '[']) {
        return Ok(Collection {
            paths: vec![],
            shape: false,
        });
    }
    let bounded = ProjectSourceRecord::capture(
        state.source.clone(),
        field.path().clone(),
        ProjectRecordKind::RackUnknown,
        SourceRecordFieldCount::new(limit),
    )
    .map_err(|error| match error {
        SourceRecordError::Limit => ProjectModGridError::Limit,
        error => ProjectModGridError::Record(error),
    })?;
    Ok(Collection {
        paths: bounded.unknown_fields().cloned().collect(),
        shape: field.raw().starts_with(if map { '{' } else { '[' }),
    })
}
pub(super) fn key(path: &JsonPointer) -> Option<LegacyModNodeKey> {
    crate::schema::json::legacy_u32_map_key::<serde::de::value::Error>(
        path.as_str().rsplit('/').next()?,
    )
    .ok()
    .map(LegacyModNodeKey::new)
}
fn add(total: &mut usize, count: usize, limit: usize) -> Result<(), ProjectModGridError> {
    *total = total
        .checked_add(count)
        .filter(|v| *v <= limit)
        .ok_or(ProjectModGridError::Limit)?;
    Ok(())
}
#[derive(Default)]
struct Totals {
    nodes: usize,
    edges: usize,
    metadata: usize,
    assignments: usize,
    parameters: usize,
}
fn bounded_variant(
    state: &State,
    parent: &ProjectSourceRecord,
    key: &str,
) -> Result<(), ProjectModGridError> {
    if let Some(field) = parent.field(key)? {
        let _bounded = record(state, field.path(), ProjectRecordKind::RackUnknown)?;
    }
    Ok(())
}
fn node(
    state: &State,
    path: JsonPointer,
    limits: ProjectModGridLimits,
    total: &mut Totals,
) -> Result<NodeDraft, ProjectModGridError> {
    let mut result = NodeDraft {
        key: key(&path),
        path: path.clone(),
        tag: None,
        body: None,
        omission: Omission::InvalidTopology,
    };
    let Some(tag) = record(state, &path, ProjectRecordKind::ModNode)? else {
        return Ok(result);
    };
    let mut count = tag.unknown_fields().count();
    for (name, kind) in [
        ("Module", ProjectRecordKind::ModModule),
        ("Macro", ProjectRecordKind::ModMacro),
        ("Transport", ProjectRecordKind::ModTransport),
        ("MidiCc", ProjectRecordKind::ModMidi),
        ("AudioTap", ProjectRecordKind::ModTap),
        ("Target", ProjectRecordKind::ModTarget),
    ] {
        let Some(field) = tag.field(name)? else {
            continue;
        };
        count += 1;
        let body = record(state, field.path(), kind)?;
        if let Some(body) = &body {
            for key in match name {
                "Module" => &["module_type"][..],
                "Transport" => &["source"][..],
                "Target" => &["combine"][..],
                _ => &[][..],
            } {
                bounded_variant(state, body, key)?;
            }
            if name == "Module" {
                let params = collection(
                    state,
                    body,
                    "params",
                    limits
                        .parameters_per_module
                        .get()
                        .min(limits.parameters.get().saturating_sub(total.parameters)),
                    true,
                )?;
                add(
                    &mut total.parameters,
                    params.paths.len(),
                    limits.parameters.get(),
                )?;
            }
            if name == "Target"
                && let Some(field) = body.field("target")?
                && let Some(target) = record(state, field.path(), ProjectRecordKind::ModTargetKind)?
            {
                for (variant, kind) in [
                    ("Instrument", ProjectRecordKind::ModInstrumentTarget),
                    ("Track", ProjectRecordKind::ModTrackTarget),
                    ("Module", ProjectRecordKind::ModModuleTarget),
                    ("Global", ProjectRecordKind::RackUnknown),
                ] {
                    if let Some(field) = target.field(variant)?
                        && let Some(nested) = record(state, field.path(), kind)?
                    {
                        for key in match kind {
                            ProjectRecordKind::ModInstrumentTarget
                            | ProjectRecordKind::ModTrackTarget => &["param"][..],
                            ProjectRecordKind::ModModuleTarget => &["module_type"][..],
                            _ => &[][..],
                        } {
                            bounded_variant(state, &nested, key)?;
                        }
                    }
                }
            }
            if name == "AudioTap"
                && let Some(field) = body.field("source")?
            {
                let _bounded = record(state, field.path(), ProjectRecordKind::ModTapSource)?;
            }
        }
        result.tag = Some(name);
        result.body = body;
    }
    for path in tag.unknown_fields() {
        let _bounded = record(state, path, ProjectRecordKind::RackUnknown)?;
    }
    if count == 1 && tag.shape() == SourceRecordShape::Object && tag.unknown_fields().count() == 1 {
        result.omission = Omission::UnsupportedKind;
    }
    if count != 1
        || tag.shape() != SourceRecordShape::Object
        || tag.unknown_fields().next().is_some()
    {
        result.tag = None;
        result.body = None;
    }
    Ok(result)
}
pub(super) fn preflight(
    state: &State,
    pool: &ProjectOwnerPool,
    limits: ProjectModGridLimits,
) -> Result<Vec<Draft>, ProjectModGridError> {
    if pool.entries().len() > limits.graphs.get() {
        return Err(ProjectModGridError::Limit);
    }
    let mut total = Totals::default();
    let mut drafts = vec![];
    for entry in pool.entries() {
        let mut draft = Draft {
            record: record(state, entry.path(), ProjectRecordKind::ModGraph)?,
            invalid_shape: false,
            nodes: vec![],
            edges: vec![],
            descriptions: vec![],
            positions: vec![],
            assignments: vec![],
        };
        if let Some(record) = &draft.record {
            bounded_variant(state, record, "scope")?;
            if let Some(field) = record.field("color")? {
                let _bounded = source::record(state, field.path(), ProjectRecordKind::NoteColor)?;
            }
            let raw = collection(
                state,
                record,
                "nodes",
                limits
                    .nodes_per_graph
                    .get()
                    .min(limits.nodes.get().saturating_sub(total.nodes)),
                true,
            )?;
            add(&mut total.nodes, raw.paths.len(), limits.nodes.get())?;
            draft.invalid_shape |= !raw.shape;
            for path in raw.paths {
                draft.nodes.push(node(state, path, limits, &mut total)?);
            }
            let raw = collection(
                state,
                record,
                "connections",
                limits
                    .edges_per_graph
                    .get()
                    .min(limits.edges.get().saturating_sub(total.edges)),
                false,
            )?;
            add(&mut total.edges, raw.paths.len(), limits.edges.get())?;
            draft.invalid_shape |= !raw.shape;
            for path in &raw.paths {
                let _bounded = source::record(state, path, ProjectRecordKind::ModEdge)?;
            }
            draft.edges = raw.paths;
            for (name, positions) in [("node_descriptions", false), ("node_positions", true)] {
                let raw = collection(
                    state,
                    record,
                    name,
                    limits.metadata.get().saturating_sub(total.metadata),
                    true,
                )?;
                add(&mut total.metadata, raw.paths.len(), limits.metadata.get())?;
                if positions {
                    for path in &raw.paths {
                        let _bounded =
                            source::record(state, path, ProjectRecordKind::NotePosition)?;
                    }
                }
                if raw.shape {
                    if positions {
                        draft.positions = raw.paths;
                    } else {
                        draft.descriptions = raw.paths;
                    }
                }
            }
            let raw = collection(
                state,
                record,
                "assigned_tracks",
                limits.assignments.get().saturating_sub(total.assignments),
                false,
            )?;
            add(
                &mut total.assignments,
                raw.paths.len(),
                limits.assignments.get(),
            )?;
            if raw.shape {
                draft.assignments = raw.paths;
            }
        }
        draft
            .nodes
            .sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.path.cmp(&b.path)));
        drafts.push(draft);
    }
    Ok(drafts)
}
