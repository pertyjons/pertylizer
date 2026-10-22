//! Owned-only associated graph editor intent, never layout reattachment.

use super::{CopyContext, CopyModelBindings, CopyModelError, graph::owned};
use crate::{
    editor::{
        EditorMetadata, EditorRowGrid, ExposedPort, GraphLayout, ModuleGroup, NodeLayout,
        NoteLaneIntent,
    },
    identity_table::EntityIdentity,
};
use std::collections::BTreeSet;

pub(super) fn associated_layout(
    plan: &CopyContext,
    source: &GraphLayout,
) -> Result<GraphLayout, CopyModelError> {
    let GraphLayout {
        id,
        graph,
        nodes,
        groups,
        viewport,
    } = source;
    Ok(GraphLayout {
        id: owned(plan, *id)?,
        graph: owned(plan, *graph)?,
        nodes: nodes
            .iter()
            .map(|node| {
                let NodeLayout { node, position } = node;
                Ok(NodeLayout {
                    node: owned(plan, *node)?,
                    position: *position,
                })
            })
            .collect::<Result<Vec<_>, CopyModelError>>()?,
        groups: groups
            .iter()
            .map(|group| {
                let ModuleGroup {
                    id,
                    name,
                    color,
                    position,
                    collapsed,
                    members,
                    inputs,
                    outputs,
                } = group;
                Ok(ModuleGroup {
                    id: owned(plan, *id)?,
                    name: name.clone(),
                    color: *color,
                    position: *position,
                    collapsed: *collapsed,
                    members: members
                        .iter()
                        .map(|node| owned(plan, *node))
                        .collect::<Result<Vec<_>, _>>()?,
                    inputs: inputs
                        .iter()
                        .map(|port| exposed_port(plan, port))
                        .collect::<Result<Vec<_>, _>>()?,
                    outputs: outputs
                        .iter()
                        .map(|port| exposed_port(plan, port))
                        .collect::<Result<Vec<_>, _>>()?,
                })
            })
            .collect::<Result<Vec<_>, CopyModelError>>()?,
        viewport: *viewport,
    })
}

fn exposed_port(plan: &CopyContext, source: &ExposedPort) -> Result<ExposedPort, CopyModelError> {
    let ExposedPort { label, node, port } = source;
    Ok(ExposedPort {
        label: label.clone(),
        node: owned(plan, *node)?,
        port: port.clone(),
    })
}

/// Explicit disposition of project-level focus and row-grid intent during a merge.
/// Layout and note-lane fragments always follow their selected copied entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorProjectIntentCopy {
    KeepDestination,
    CopySource,
}

impl CopyContext {
    /// Prepare the single combined editor section. Do not append the individual
    /// model layout deltas as well; they describe the same newly mapped layouts.
    pub fn copy_editor(
        &self,
        bindings: &CopyModelBindings<'_>,
        project_intent: EditorProjectIntentCopy,
    ) -> Result<EditorMetadata, CopyModelError> {
        self.copy_editor_excluding(bindings, project_intent, &BTreeSet::new())
    }
    pub(super) fn copy_editor_excluding(
        &self,
        bindings: &CopyModelBindings<'_>,
        project_intent: EditorProjectIntentCopy,
        removed_layouts: &BTreeSet<crate::identity::EditorLayoutId>,
    ) -> Result<EditorMetadata, CopyModelError> {
        bindings.check_plan(self)?;
        let EditorMetadata {
            focused_instrument,
            layouts,
            row_grid,
            note_lanes,
        } = &self.source.document().data().editor;
        let EditorRowGrid {
            rows: _,
            ticks_per_row: _,
        } = row_grid;
        let mut generated = Vec::new();
        for layout in layouts.iter().filter(|layout| {
            self.closure.contains(layout.id) || self.closure.contains(layout.graph)
        }) {
            if !self.closure.contains(layout.id) {
                return Err(CopyModelError::LayoutNotSelected(layout.id));
            }
            if !self.closure.contains(layout.graph) {
                return Err(CopyModelError::EditorGraphNotSelected {
                    layout: layout.id,
                    graph: layout.graph,
                });
            }
            generated.push(associated_layout(self, layout)?);
        }
        editor_coverage(self, layouts, &generated)?;
        let destination = &self.destination.document().data().editor;
        let (focused_instrument, row_grid) = match project_intent {
            EditorProjectIntentCopy::KeepDestination => {
                (destination.focused_instrument, destination.row_grid)
            }
            EditorProjectIntentCopy::CopySource => (
                focused_instrument
                    .map(|id| bindings.references().required(id))
                    .transpose()?,
                *row_grid,
            ),
        };
        let copied_lanes = note_lanes
            .iter()
            .filter(|intent| self.closure.contains(intent.note))
            .map(|intent| {
                let NoteLaneIntent { note, lane } = intent;
                Ok(NoteLaneIntent {
                    note: owned(self, *note)?,
                    lane: *lane,
                })
            })
            .collect::<Result<Vec<_>, CopyModelError>>()?;
        Ok(EditorMetadata {
            focused_instrument,
            row_grid,
            layouts: destination
                .layouts
                .iter()
                .filter(|layout| !removed_layouts.contains(&layout.id))
                .cloned()
                .chain(generated)
                .collect(),
            note_lanes: destination
                .note_lanes
                .iter()
                .copied()
                .chain(copied_lanes)
                .collect(),
        })
    }
}
fn editor_coverage(
    plan: &CopyContext,
    source: &[GraphLayout],
    generated: &[GraphLayout],
) -> Result<(), CopyModelError> {
    let ids = |layouts: &[GraphLayout]| {
        layouts
            .iter()
            .flat_map(|layout| {
                std::iter::once(EntityIdentity::of(layout.id))
                    .chain(layout.groups.iter().map(|g| EntityIdentity::of(g.id)))
            })
            .collect::<BTreeSet<_>>()
    };
    let source_ids = ids(source);
    let mut remaining: BTreeSet<_> = plan
        .mappings()
        .filter(|(s, _)| source_ids.contains(s))
        .map(|(_, d)| d)
        .collect();
    for layout in generated {
        for id in std::iter::once(EntityIdentity::of(layout.id))
            .chain(layout.groups.iter().map(|g| EntityIdentity::of(g.id)))
        {
            if !remaining.remove(&id) {
                return Err(CopyModelError::EditorCoverage(id));
            }
        }
    }
    if let Some(missing) = remaining.first() {
        return Err(CopyModelError::EditorCoverage(*missing));
    }
    Ok(())
}

impl super::CopyIdentityPlan {
    /// Prepare the single combined editor section. Do not append the individual
    /// model layout deltas as well; they describe the same newly mapped layouts.
    pub fn copy_editor(
        &self,
        bindings: &CopyModelBindings<'_>,
        project_intent: EditorProjectIntentCopy,
    ) -> Result<EditorMetadata, CopyModelError> {
        self.context.copy_editor(bindings, project_intent)
    }
}
