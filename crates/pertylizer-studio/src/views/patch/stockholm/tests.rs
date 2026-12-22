use super::*;

fn edge(id: u64, from: (u64, &str), to: (u64, &str)) -> Result<GraphEdge, Error> {
    Ok(serde_json::from_value(serde_json::json!({
        "id": id.to_string(),
        "from": {"node": from.0.to_string(), "port": from.1},
        "to": {"node": to.0.to_string(), "port": to.1},
    }))?)
}

/// An undeclared output feeding an undeclared input and a control input
/// carries control on both cables, in either edge order.
#[test]
fn retained_socket_signals_do_not_depend_on_edge_order() -> Result<(), Error> {
    let node = |id: u64| -> Result<NodeId, Error> {
        Ok(serde_json::from_value(serde_json::json!(id.to_string()))?)
    };
    let mut sockets = BTreeMap::new();
    sockets.insert(
        node(1)?,
        module::ModuleType::lookup("filter".into()).sockets()?,
    );
    sockets.insert(
        node(2)?,
        module::ModuleType::lookup("amplifier".into()).sockets()?,
    );
    let unknown = edge(10, (1, "mystery"), (2, "unknown"))?;
    let control = edge(11, (1, "mystery"), (2, "cv"))?;
    let forward = signals(&sockets, &[&unknown, &control]);
    let backward = signals(&sockets, &[&control, &unknown]);
    assert_eq!(forward, [Signal::Control, Signal::Control]);
    assert_eq!(backward, forward);
    // Conflicting neighbours fall back to audio.
    let audio = edge(12, (1, "mystery"), (2, "in"))?;
    assert_eq!(
        signals(&sockets, &[&unknown, &control, &audio])[0],
        Signal::Audio
    );
    Ok(())
}
