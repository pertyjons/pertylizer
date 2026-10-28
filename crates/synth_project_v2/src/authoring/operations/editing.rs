//! Explicit record replacement and non-owning editor-reference repairs.
use super::*;
use crate::{
    editor::{EditorRowGrid, VoiceLaneIndex},
    identity::EditorLayoutId,
    patterns::ClipLength,
    script_parameters::ScriptStoredValue,
};
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptValue {
    pub name: crate::values::ParameterKey,
    pub value: crate::script_parameters::ScriptKnobValue,
}
#[derive(Debug, Clone, PartialEq)]
pub enum EditorEdit {
    /// Remove this node from positions, membership and exposed ports while retaining groups.
    RemoveNodeReferences {
        layout: EditorLayoutId,
        node: NodeId,
    },
    SetFocusedInstrument(Option<InstrumentTarget>),
    SetRowGrid(EditorRowGrid),
    SetNoteLane {
        note: NoteId,
        lane: Option<VoiceLaneIndex>,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub struct PatternProperties {
    pub name: String,
    pub description: String,
    pub length: ClipLength,
    pub note_graph: Option<GraphId>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum MusicalEdit {
    ReplaceNote {
        pattern: PatternTarget,
        note: NoteId,
        draft: NoteDraft,
    },
    SetPatternProperties {
        pattern: PatternTarget,
        properties: PatternProperties,
    },
    SetNoteOrder {
        pattern: PatternTarget,
        order: Vec<NoteId>,
    },
}
pub(super) fn editor(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    registry: &factories::FactoryState,
    edit: EditorEdit,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    match edit {
        EditorEdit::RemoveNodeReferences { layout, node } => {
            if !base.data().dsp_nodes().any(|n| n.id == node) {
                return Err(EditError::Missing(EntityIdentity::of(node)));
            }
            if !base.data().editor.layouts.iter().any(|l| l.id == layout) {
                return Err(EditError::Missing(EntityIdentity::of(layout)));
            }
            let target = candidate
                .editor
                .layouts
                .iter_mut()
                .find(|l| l.id == layout)
                .ok_or(EditError::Missing(EntityIdentity::of(layout)))?;
            target.nodes.retain(|n| n.node != node);
            for group in &mut target.groups {
                group.members.retain(|id| *id != node);
                group.inputs.retain(|p| p.node != node);
                group.outputs.retain(|p| p.node != node);
                touched.insert(EditedEntity::Group(group.id));
            }
            touched.insert(EditedEntity::Layout(layout));
        }
        EditorEdit::SetFocusedInstrument(target) => {
            let instrument = target
                .map(|t| locals::instrument(base, registry, t))
                .transpose()?;
            candidate.editor.focused_instrument = instrument;
            touched.insert(EditedEntity::ProjectEditor);
        }
        EditorEdit::SetRowGrid(grid) => {
            candidate.editor.row_grid = grid;
            touched.insert(EditedEntity::ProjectEditor);
        }
        EditorEdit::SetNoteLane { note, lane } => {
            if !base
                .data()
                .patterns
                .iter()
                .any(|p| p.notes.iter().any(|n| n.id == note))
            {
                return Err(EditError::Missing(EntityIdentity::of(note)));
            }
            candidate
                .editor
                .note_lanes
                .retain(|intent| intent.note != note);
            if let Some(lane) = lane {
                candidate
                    .editor
                    .note_lanes
                    .push(crate::editor::NoteLaneIntent { note, lane });
            }
            touched.insert(EditedEntity::ProjectEditor);
        }
    }
    Ok(())
}
pub(super) fn musical(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    registry: &factories::FactoryState,
    edit: MusicalEdit,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    match edit {
        MusicalEdit::ReplaceNote {
            pattern,
            note,
            draft,
        } => {
            let pattern = registry.pattern(base, pattern)?;
            if !base
                .data()
                .patterns
                .iter()
                .any(|p| p.id == pattern && p.notes.iter().any(|n| n.id == note))
            {
                return Err(EditError::Missing(EntityIdentity::of(note)));
            }
            require_note_graph(base, draft.note_graph)?;
            let target = candidate
                .patterns
                .iter_mut()
                .find(|p| p.id == pattern)
                .and_then(|p| p.notes.iter_mut().find(|n| n.id == note))
                .ok_or(EditError::Missing(EntityIdentity::of(note)))?;
            let NoteDraft {
                start,
                duration,
                pitch,
                velocity,
                legato,
                glide,
                expression,
                ornament,
                note_graph,
            } = draft;
            *target = crate::notes::Note {
                id: note,
                start,
                duration,
                pitch,
                velocity,
                legato,
                glide,
                expression,
                ornament,
                note_graph,
            };
            touched.insert(EditedEntity::Note(note));
        }
        MusicalEdit::SetPatternProperties {
            pattern,
            properties,
        } => {
            let id = registry.pattern(base, pattern)?;
            require_note_graph(base, properties.note_graph)?;
            let target = candidate
                .patterns
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or(EditError::Missing(EntityIdentity::of(id)))?;
            let PatternProperties {
                name,
                description,
                length,
                note_graph,
            } = properties;
            target.name = name;
            target.description = description;
            target.length = length;
            target.note_graph = note_graph;
            touched.insert(EditedEntity::Pattern(id));
        }
        MusicalEdit::SetNoteOrder { pattern, order } => {
            let id = registry.pattern(base, pattern)?;
            for note in &order {
                if !base
                    .data()
                    .patterns
                    .iter()
                    .any(|p| p.id == id && p.notes.iter().any(|n| n.id == *note))
                {
                    return Err(EditError::Missing(EntityIdentity::of(*note)));
                }
            }
            candidate
                .patterns
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or(EditError::Missing(EntityIdentity::of(id)))?
                .note_order = order;
            touched.insert(EditedEntity::Pattern(id));
        }
    }
    Ok(())
}
fn require_note_graph(base: &ProjectDocument, graph: Option<GraphId>) -> Result<(), EditError> {
    if let Some(id) = graph
        && !base.data().note_graphs.iter().any(|g| g.id == id)
    {
        return Err(EditError::Missing(EntityIdentity::of(id)));
    }
    Ok(())
}
pub(super) fn script_values(
    candidate: &mut ProjectCandidate,
    graph: GraphId,
    node: NodeId,
    values: Vec<ScriptValue>,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    let target = candidate
        .dsp_graphs_mut()
        .find(|g| g.id == graph)
        .and_then(|g| g.nodes.iter_mut().find(|n| n.id == node))
        .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
    let NodeDefinition::Script(definition) = &mut target.definition else {
        return Err(EditError::ParameterKind);
    };
    let values = values
        .into_iter()
        .map(|v| {
            let id = definition
                .parameters()
                .get(&v.name)
                .ok_or(EditError::Invalid(
                    "Script value name has no existing or explicitly staged reservation",
                ))?;
            Ok(ScriptStoredValue { id, value: v.value })
        })
        .collect::<Result<Vec<_>, EditError>>()?;
    *definition = definition.with_values(values)?;
    touched.insert(EditedEntity::Node(node));
    Ok(())
}

/// Explicit source/reservation edits use SetScriptSource; this is a helper for
/// typed same-kind native configuration replacement, including every field.
/// ModMatrix hosted references require their own vocabulary and refuse explicitly.
pub(super) fn configuration(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    graph: GraphId,
    node: NodeId,
    factory: NativeNodeFactory,
    effects: &mut factories::FactoryEffects<'_>,
) -> Result<(), EditError> {
    let target = candidate
        .dsp_graphs_mut()
        .find(|g| g.id == graph)
        .and_then(|g| g.nodes.iter_mut().find(|n| n.id == node))
        .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
    if matches!(target.definition, NodeDefinition::ModMatrix(_)) {
        return Err(EditError::Invalid(
            "ModMatrix configuration requires hosted-reference authoring vocabulary",
        ));
    }
    if matches!(factory, NativeNodeFactory::Script { .. }) {
        return Err(EditError::Invalid(
            "Script configuration uses explicit source, reservation and value operations",
        ));
    }
    let configuration = factory.create(base, batch, effects.created, effects.samples)?;
    if std::mem::discriminant(&configuration) != std::mem::discriminant(&target.definition) {
        return Err(EditError::ParameterKind);
    }
    target.definition = configuration;
    effects.touched.insert(EditedEntity::Node(node));
    Ok(())
}
