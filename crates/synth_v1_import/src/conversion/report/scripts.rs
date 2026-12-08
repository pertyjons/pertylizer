//! Logical Script value identity and structural-path exclusion for report version 3.
use super::ReportError;
use crate::conversion::source::{JsonIndex, JsonPointer};
use std::collections::BTreeMap;
use synth_project_v2::{
    document::ProjectDocument,
    graph::NodeDefinition,
    identity::NodeId,
    scripts::{ScriptDefinition, ScriptParameterId},
};

pub(super) fn census(native: &ProjectDocument) -> BTreeMap<NodeId, &ScriptDefinition> {
    let definitions = native
        .data()
        .dsp_nodes()
        .map(|node| (node.id, &node.definition))
        .chain(
            native
                .data()
                .mod_grids
                .iter()
                .flat_map(|grid| grid.module_definitions()),
        );
    census_definitions(definitions)
}
pub(super) fn census_definitions<'a>(
    definitions: impl Iterator<Item = (NodeId, &'a NodeDefinition)>,
) -> BTreeMap<NodeId, &'a ScriptDefinition> {
    let mut scripts = BTreeMap::new();
    for (node, definition) in definitions {
        match definition {
            NodeDefinition::Script(script) => {
                scripts.insert(node, script);
            }
            NodeDefinition::ModMatrix(matrix) => {
                for slot in matrix.slots() {
                    if let Some(script) = &slot.script {
                        scripts.insert(script.id(), script.definition());
                    }
                }
            }
            _ => {}
        }
    }
    scripts
}
pub(super) fn value(
    scripts: &BTreeMap<NodeId, &ScriptDefinition>,
    node: NodeId,
    parameter: ScriptParameterId,
) -> Result<Option<f32>, ReportError> {
    let script = scripts.get(&node).ok_or(ReportError::Destination)?;
    if !script
        .parameter_state()
        .history()
        .entries()
        .iter()
        .any(|row| row.id == parameter)
    {
        return Err(ReportError::Destination);
    }
    Ok(script
        .parameter_state()
        .value(parameter)
        .map(|value| value.as_f32()))
}
/// Only ScriptDefinition has `parameter_state` in the closed native schema.
/// Read actual indexed object keys, never text inside values or pointer substrings.
pub(super) fn intersects_state(index: &JsonIndex, selected: &JsonPointer) -> bool {
    intersects_paths(state_paths(index), selected)
}
pub(super) fn state_paths(index: &JsonIndex) -> impl Iterator<Item = &JsonPointer> {
    index
        .locations()
        .filter(|path| path.as_str().ends_with("/parameter_state"))
}
pub(super) fn intersects_paths<'a>(
    mut paths: impl Iterator<Item = &'a JsonPointer>,
    selected: &JsonPointer,
) -> bool {
    paths.any(|path| {
        contains(selected.as_str(), path.as_str()) || contains(path.as_str(), selected.as_str())
    })
}
fn contains(parent: &str, child: &str) -> bool {
    parent == child
        || child
            .strip_prefix(parent)
            .is_some_and(|suffix| suffix.starts_with('/'))
}
