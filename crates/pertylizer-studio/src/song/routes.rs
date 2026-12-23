//! Writes Mod Matrix routes made on the canvas.
use super::*;
use crate::scripting::matrix::{End, RoutePlan};
use synth_project_v2::{
    authoring::operations::{GraphTarget, NativeNodeFactory, NodeDraft},
    mod_matrix::ModMatrixPosition,
};

/// Writes the route, adding a matrix first when the plan has no slot. A
/// matrix added for a route the document then refuses is taken back, so
/// the patch ends as it began. `placement` is part of adding a matrix.
/// Returns the matrix that holds the route.
pub(crate) fn apply_route(
    song: &mut Song,
    plan: RoutePlan,
    placement: Vec<ProjectOperation>,
) -> Result<NodeId, Error> {
    let voice = |song: &Song| -> Result<GraphDefinition, Error> {
        song.core
            .snapshot()
            .document()
            .data()
            .instruments
            .iter()
            .map(|i| &i.patch.graph)
            .find(|g| g.id == plan.graph)
            .cloned()
            .ok_or_else(|| "Instrument voice patch removed".into())
    };
    let (matrix, slot, added) = match plan.slot {
        Some((matrix, slot)) => (matrix, slot, false),
        None => {
            let before = voice(song)?;
            let add = ProjectOperation::AddNode {
                graph: GraphTarget::Existing(plan.graph),
                draft: NodeDraft {
                    description: String::new(),
                    factory: NativeNodeFactory::ModMatrix(Default::default()),
                },
            };
            let edit = std::iter::once(add).chain(placement).collect();
            song.apply_all(AtomicEdit::new(edit))?;
            let matrix = voice(song)?
                .nodes
                .iter()
                .find(|n| !before.nodes.iter().any(|old| old.id == n.id))
                .ok_or("The new matrix is missing")?
                .id;
            // A new matrix's first slot.
            (matrix, ModMatrixPosition::try_from(0)?, true)
        }
    };
    let index = slot.as_u8();
    let fields = vec![
        (End::Source.path(slot), serde_json::to_string(&plan.source)?),
        (
            End::Destination.path(slot),
            serde_json::to_string(&plan.destination)?,
        ),
        (format!("/slots/{index}/amount"), "0".to_owned()),
        (format!("/slots/{index}/enabled"), "true".to_owned()),
    ];
    let expected = song.core.snapshot().revision().expected();
    if let Err(error) = song.write_fields_json(expected, matrix, &fields) {
        if added {
            let revision = song.core.snapshot().revision();
            if let Err(undo) = restore(song, revision) {
                return Err(format!(
                    "{error}. Removing the matrix added for the route also failed: {undo}"
                )
                .into());
            }
        }
        return Err(error);
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests;
