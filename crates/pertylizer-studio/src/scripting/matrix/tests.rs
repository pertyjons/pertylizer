use super::*;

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
    assert!(apply(&mut song, plan, Vec::new()).is_err());
    let after = song.core.snapshot();
    let ids = |graph: &GraphDefinition| graph.nodes.iter().map(|n| n.id).collect::<Vec<_>>();
    assert_eq!(
        ids(&after.document().data().instruments[0].patch.graph),
        ids(&graph)
    );
    Ok(())
}

/// A slot field's new value updates, adds or drops its route, and the
/// list stays in matrix and slot order.
#[test]
fn following_a_slot_field_keeps_the_list_in_order() -> Result<(), Error> {
    let id = |n: u64| -> Result<NodeId, Error> {
        Ok(serde_json::from_value(serde_json::json!(n.to_string()))?)
    };
    let (first, second) = (id(70)?, id(5)?);
    let at = |n: u8| ModMatrixPosition::try_from(n);
    let (p0, p1, p4) = (at(0)?, at(1)?, at(4)?);
    let order = [first, second];
    let mut list = Vec::new();
    let lfo = serde_json::json!({"signal": {"node": "60", "port": "out"}});
    let cutoff = serde_json::json!({"node": "43", "parameter": {"native": "cutoff"}});
    follow(&mut list, &order, second, p0, End::Source, &lfo)?;
    follow(&mut list, &order, first, p4, End::Destination, &cutoff)?;
    follow(
        &mut list,
        &order,
        first,
        p1,
        End::Source,
        &serde_json::json!({"macro": "mod_wheel"}),
    )?;
    let slots = |list: &[RouteEnds]| list.iter().map(|r| (r.matrix, r.slot)).collect::<Vec<_>>();
    assert_eq!(slots(&list), [(first, p1), (first, p4), (second, p0)]);
    assert_eq!(list[1].field(), Some((id(43)?, "cutoff".to_owned())));
    // A Script parameter is named as its card keys the dial.
    let script = RouteEnds {
        destination: Some(serde_json::from_value(
            serde_json::json!({"node": "70", "parameter": {"script": "3"}}),
        )?),
        ..list[1].clone()
    };
    assert_eq!(script.field(), Some((id(70)?, "parameters-3".to_owned())));
    assert_eq!(list[2].socket(), Some((id(60)?, "out")));
    assert_eq!(list[0].socket(), None);
    follow(
        &mut list,
        &order,
        first,
        p1,
        End::Source,
        &serde_json::Value::Null,
    )?;
    assert_eq!(slots(&list), [(first, p4), (second, p0)]);
    // A value that is no source is an error, not an empty end.
    assert!(
        follow(
            &mut list,
            &order,
            second,
            p0,
            End::Source,
            &serde_json::json!(3)
        )
        .is_err()
    );
    assert_eq!(slots(&list), [(first, p4), (second, p0)]);
    Ok(())
}

/// Only a control output on an input that modulates a field is a route;
/// an audio output stays a cable question.
#[test]
fn only_control_outputs_on_modulating_inputs_plan_routes() -> Result<(), Error> {
    let song = Song::connection_lab()?;
    let snapshot = song.core.snapshot();
    let graph = &snapshot.document().data().instruments[0].patch.graph;
    let find = |wanted: fn(&NodeDefinition) -> bool| {
        graph
            .nodes
            .iter()
            .find(|n| wanted(&n.definition))
            .map(|n| n.id)
            .ok_or("node")
    };
    let oscillator = find(|d| matches!(d, NodeDefinition::Oscillator(_)))?;
    let envelope = find(|d| matches!(d, NodeDefinition::Envelope(_)))?;
    let filter = find(|d| matches!(d, NodeDefinition::Filter(_)))?;
    let cable = |from: NodeId, to: NodeId, port: &str| -> Result<GraphConnection, Error> {
        Ok(GraphConnection {
            graph: graph.id,
            from: synth_project_v2::graph::GraphEndpoint {
                node: from,
                port: "out".to_owned().try_into()?,
            },
            to: synth_project_v2::graph::GraphEndpoint {
                node: to,
                port: port.to_owned().try_into()?,
            },
        })
    };
    assert_eq!(
        plan(graph, &cable(oscillator, filter, "cutoff_cv")?),
        Err(NoRoute::Ineligible)
    );
    assert_eq!(
        plan(graph, &cable(envelope, filter, "in")?),
        Err(NoRoute::Ineligible)
    );
    let route =
        plan(graph, &cable(envelope, filter, "cutoff_cv")?).map_err(|e| format!("{e:?}"))?;
    assert_eq!(route.slot, None);
    assert_eq!(
        route.destination,
        ModulationParameter {
            node: filter,
            parameter: ParameterSelector::Native(ParameterKey::try_from("cutoff".to_owned())?),
        }
    );
    Ok(())
}
