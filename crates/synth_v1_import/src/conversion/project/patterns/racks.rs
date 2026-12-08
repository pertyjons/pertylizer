//! Authored retired racks become derived native graphs without V1 migration.
pub(super) mod config;
mod reporting;
use super::*;
use crate::authoring::{
    copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount,
    saved_note_config::LegacyNoteConfigEntries,
};
use synth_project_v2::{
    editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout},
    identity::{EditorLayoutId, GraphId, NodeId},
    note_grid::{NoteGrid, NoteGridEdge, NoteGridNode, NoteGridOutput, NoteInput, NoteSignal},
};
#[derive(Debug, Clone, Copy)]
pub struct ProjectRackLimits {
    pub stages: LegacyRetiredStageCount,
    pub stages_per_pattern: LegacyRetiredStageCount,
    pub array_entries: LegacyNoteConfigEntries,
}
#[derive(Debug, Clone, Copy)]
pub struct ProjectPatternLimits {
    pub fields: SourceRecordFieldCount,
    pub automation: SourceAutomationLimits,
    pub racks: ProjectRackLimits,
    pub graphs: ProjectNoteGraphLimits,
}
#[derive(Debug)]
pub(super) struct Rack {
    pub(super) graph: NoteGrid,
    pub(super) layout: GraphLayout,
    source: JsonPointer,
    rows: Vec<Row>,
}
pub(super) struct Stage {
    source: JsonPointer,
    pub(in crate::conversion::project::patterns) body: Option<ProjectSourceRecord>,
    pub(in crate::conversion::project::patterns) omission: Omission,
}
fn profile(key: &str) -> Option<ProjectRecordKind> {
    match key {
        "ScaleQuantize" => Some(ProjectRecordKind::RackScale),
        "Chord" => Some(ProjectRecordKind::RackChord),
        "Arpeggiator" => Some(ProjectRecordKind::RackArpeggiator),
        "Humanize" => Some(ProjectRecordKind::RackHumanize),
        _ => None,
    }
}
fn array(
    raw: &str,
    limit: usize,
) -> Result<Option<Vec<&serde_json::value::RawValue>>, ProjectPatternsError> {
    match bounded_array(raw, limit) {
        Ok(rows) => Ok(Some(rows)),
        Err(SourceArrayError::Limit) => Err(ProjectPatternsError::RackLimit),
        Err(SourceArrayError::Json(_)) => Ok(None),
    }
}
fn payload_preflight(
    state: &State,
    body: &ProjectSourceRecord,
    limit: crate::authoring::saved_note_config::LegacyNoteConfigEntries,
) -> Result<(), ProjectPatternsError> {
    for key in match body.kind() {
        ProjectRecordKind::RackChord => &["intervals"][..],
        ProjectRecordKind::RackArpeggiator => &["custom"][..],
        _ => &[][..],
    } {
        if let Some(field) = body.field(key)? {
            let _bounded = array(field.raw(), limit.get())?;
        }
    }
    if body.kind() == ProjectRecordKind::RackArpeggiator {
        let _bounded = state.block(body, "rate", ProjectRecordKind::RackRate)?;
    }
    for key in match body.kind() {
        ProjectRecordKind::RackChord => &["direction"][..],
        ProjectRecordKind::RackArpeggiator => &["mode", "velocity"][..],
        _ => &[][..],
    } {
        let _bounded = state.block(body, key, ProjectRecordKind::RackUnknown)?;
    }
    Ok(())
}
pub(in crate::conversion::project::patterns) fn stage(
    state: &State,
    path: JsonPointer,
    limits: crate::authoring::saved_note_config::LegacyNoteConfigEntries,
) -> Result<Stage, ProjectPatternsError> {
    let mut result = Stage {
        source: path.clone(),
        body: None,
        omission: Omission::InvalidTopology,
    };
    let Some(raw) = state.source.value(&path) else {
        return Err(ProjectPatternsError::Context);
    };
    if !raw.starts_with(['{', '[']) {
        return Ok(result);
    }
    let tag = ProjectSourceRecord::capture(
        state.source.clone(),
        path,
        ProjectRecordKind::RackProcessor,
        state.fields,
    )?;
    let mut count = tag.unknown_fields().count();
    let mut known = None;
    for key in ["ScaleQuantize", "Chord", "Arpeggiator", "Humanize"] {
        if let Some(field) = tag.field(key)? {
            count += 1;
            let kind = profile(key).ok_or(ProjectPatternsError::Context)?;
            if field.raw().starts_with(['{', '[']) {
                let body = ProjectSourceRecord::capture(
                    state.source.clone(),
                    field.path().clone(),
                    kind,
                    state.fields,
                )?;
                payload_preflight(state, &body, limits)?;
                known = Some(body);
            }
        }
    }
    for path in tag.unknown_fields() {
        if state
            .source
            .value(path)
            .is_some_and(|raw| raw.starts_with(['{', '[']))
        {
            let _bounded = ProjectSourceRecord::capture(
                state.source.clone(),
                path.clone(),
                ProjectRecordKind::RackUnknown,
                state.fields,
            )?;
        }
    }
    if tag.shape() == SourceRecordShape::Object && count == 1 {
        result.omission = if known.is_some() {
            Omission::InvalidTopology
        } else if tag.unknown_fields().next().is_some() {
            Omission::UnsupportedKind
        } else {
            Omission::InvalidTopology
        };
        result.body = known;
    }
    Ok(result)
}
pub(super) fn preflight(
    state: &State,
    book: &ReservedProjectNoteOwners,
    limits: ProjectRackLimits,
) -> Result<std::collections::BTreeMap<JsonPointer, Vec<Stage>>, ProjectPatternsError> {
    let mut result = std::collections::BTreeMap::new();
    let mut total = 0usize;
    for pool in book.pools() {
        if !state
            .source
            .value(pool.parent())
            .is_some_and(|raw| raw.starts_with(['{', '[']))
        {
            continue;
        }
        let parent = ProjectSourceRecord::capture(
            state.source.clone(),
            pool.parent().clone(),
            ProjectRecordKind::Pattern,
            state.fields,
        )?;
        let Some(field) = parent.field("processors")? else {
            continue;
        };
        let remaining = limits
            .stages
            .get()
            .checked_sub(total)
            .ok_or(ProjectPatternsError::RackLimit)?;
        let Some(rows) = array(field.raw(), limits.stages_per_pattern.get().min(remaining))? else {
            continue;
        };
        total = total
            .checked_add(rows.len())
            .ok_or(ProjectPatternsError::RackLimit)?;
        let stages = rows
            .iter()
            .enumerate()
            .map(|(i, _)| {
                stage(
                    state,
                    field.path().member(&i.to_string()),
                    limits.array_entries,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        result.insert(parent.path().clone(), stages);
    }
    Ok(result)
}
pub(super) fn prepare(
    state: &State,
    drafts: &[(PatternId, ProjectSourceRecord, ClipLength)],
    mut raw: std::collections::BTreeMap<JsonPointer, Vec<Stage>>,
    allocation: &mut AllocationBatch,
    limits: ProjectRackLimits,
) -> Result<std::collections::BTreeMap<PatternId, Rack>, ProjectPatternsError> {
    let mut result = std::collections::BTreeMap::new();
    for (pattern, parent, _) in drafts {
        let Some(stages) = raw
            .remove(parent.path())
            .filter(|stages| !stages.is_empty())
        else {
            continue;
        };
        let rack = build(state, parent, stages, allocation, limits)?;
        result.insert(*pattern, rack);
    }
    Ok(result)
}
fn build(
    state: &State,
    parent: &ProjectSourceRecord,
    stages: Vec<Stage>,
    allocation: &mut AllocationBatch,
    limits: ProjectRackLimits,
) -> Result<Rack, ProjectPatternsError> {
    let id: GraphId = allocation.allocate()?;
    let layout: EditorLayoutId = allocation.allocate()?;
    let source = metadata::field_path(parent, "processors")?;
    let mut fields = State {
        source: state.source.clone(),
        fields: state.fields,
        rows: Vec::new(),
        repairs: 0,
    };
    fields
        .rows
        .push(Row::Identity(source.clone(), EntityIdentity::of(id)));
    fields.rows.push(Row::Field(
        metadata::Transfer {
            origin: metadata::TransferOrigin::Unproven,
            source: source.clone(),
            destination: "/id".into(),
            normalization: Some(Normalization::SourceType),
        },
        "v1_retired_rack_fresh_graph_identity_v1".into(),
    ));
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut previous = None;
    let terminal_source = stages.last().map(|stage| stage.source.clone());
    for stage in stages {
        if let Some(body) = stage.body {
            let node: NodeId = allocation.allocate()?;
            let destination = format!("/nodes/{}/config", nodes.len());
            let config = config::project(&mut fields, &body, &destination, limits.array_entries)?;
            fields.rows.push(Row::Identity(
                stage.source.clone(),
                EntityIdentity::of(node),
            ));
            fields.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::Unproven,
                    source: stage.source.clone(),
                    destination: format!("/nodes/{}/id", nodes.len()),
                    normalization: Some(Normalization::SourceType),
                },
                "v1_retired_rack_fresh_node_identity_v1".into(),
            ));
            nodes.push(NoteGridNode {
                id: node,
                description: String::new(),
                config,
            });
            if let Some(from) = previous {
                edges.push(NoteGridEdge {
                    id: allocation.allocate()?,
                    from,
                    to: node,
                    signal: NoteSignal::Notes,
                    input: NoteInput::Notes,
                });
            } else if stage.source != source.member("0") {
                missing_link(&mut fields, stage.source.clone());
            }
            previous = Some(node);
        } else {
            fields
                .rows
                .push(Row::Omitted(stage.source.clone(), stage.omission));
            if stage.source != source.member("0") {
                missing_link(&mut fields, stage.source.clone());
            }
            previous = None;
        }
    }
    let original_name = parent
        .field("name")?
        .and_then(|field| serde_json::from_str::<String>(field.raw()).ok());
    fields.transfer_policy(
        parent,
        "name",
        "/name".into(),
        Some(if original_name.is_some() {
            Normalization::SourceType
        } else {
            Normalization::NativeDefault
        }),
        "v1_retired_rack_derived_graph_name_v1".into(),
    )?;
    let name = original_name.map_or_else(
        || "Imported processors".into(),
        |name| format!("{name} processors"),
    );
    let output = previous.map_or(NoteGridOutput::Source, NoteGridOutput::Node);
    if previous.is_none()
        && let Some(terminal_source) = terminal_source
    {
        fields.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::Unproven,
                source: terminal_source,
                destination: "/output".into(),
                normalization: Some(Normalization::NativeDefault),
            },
            "native_retired_rack_omitted_terminal_source_output_v1".into(),
        ));
    }
    Ok(Rack {
        graph: NoteGrid {
            id,
            name,
            description: "Imported ordered note processors.".into(),
            color: None,
            nodes,
            edges,
            output,
        },
        layout: GraphLayout {
            version: EditorLayoutVersion,
            id: layout,
            scope: EditorLayoutScope::Graph { graph: id },
            nodes: Vec::new(),
            groups: Vec::new(),
            viewport: None,
        },
        source,
        rows: fields.rows,
    })
}

fn missing_link(fields: &mut State, source: JsonPointer) {
    // The stage disposition is independent of its implicit incoming adjacency.
    // A field disposition names the missing link without declaring its node omitted.
    fields.rows.push(Row::Field(
        metadata::Transfer {
            origin: metadata::TransferOrigin::Unproven,
            source,
            destination: "/edges".into(),
            normalization: Some(Normalization::SourceRepair),
        },
        "v1_retired_rack_omitted_incoming_adjacency_v1".into(),
    ));
}
