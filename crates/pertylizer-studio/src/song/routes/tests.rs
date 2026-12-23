use super::*;
use synth_project_v2::{
    mod_matrix::ModulationParameter, parameter_reference::ParameterSelector, values::ParameterKey,
};

/// A matrix added for a route the document refuses is deleted again: the
/// voice patch keeps the nodes it had.
#[test]
fn a_refused_route_leaves_no_matrix_behind() -> Result<(), Error> {
    let mut song = Song::connection_lab()?;
    let before = song.core.snapshot();
    let graph = before.document().data().instruments[0].patch.graph.clone();
    let filter = graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .ok_or("filter")?
        .id;
    // A source in no graph: the document refuses it.
    let plan = RoutePlan {
        graph: graph.id,
        slot: None,
        source: serde_json::from_value(
            serde_json::json!({"signal": {"node": "9999", "port": "out"}}),
        )?,
        destination: ModulationParameter {
            node: filter,
            parameter: ParameterSelector::Native(ParameterKey::try_from("cutoff".to_owned())?),
        },
    };
    assert!(apply_route(&mut song, plan, Vec::new()).is_err());
    let after = song.core.snapshot();
    let ids = |graph: &GraphDefinition| graph.nodes.iter().map(|n| n.id).collect::<Vec<_>>();
    assert_eq!(
        ids(&after.document().data().instruments[0].patch.graph),
        ids(&graph)
    );
    Ok(())
}
