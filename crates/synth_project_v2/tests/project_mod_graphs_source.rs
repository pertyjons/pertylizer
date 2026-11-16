//! V1 Song rebuild controls via SharedSong, not the complete project-open path.
use serde_json::{Value, json};
use synth_sequencer::{ModGraphId, SharedSong, Song};

fn cable(from: u32, to: u32, input: &str) -> Value {
    json!({"from":from,"from_port":"out","to":to,"to_port":input})
}
fn restored(connections: Vec<Value>) -> Song {
    let mut source = serde_json::to_value(Song::new("Mod repair controls")).unwrap();
    source["mod_graphs"] = json!([{
        "id":0,"name":"Control graph","nodes":{
            "0":{"Module":{"module_type":synth_core::ModuleType::Lfo}},
            "1":{"Module":{"module_type":synth_core::ModuleType::Lfo}},
            "2":{"Module":{"module_type":synth_core::ModuleType::Lfo}},
            "3":{"Target":{"target":{"Global":"MasterVolume"},"amount":1}}
        },"connections":connections
    }]);
    serde_json::from_str(&source.to_string()).unwrap()
}
fn connections(song: &Song) -> Value {
    serde_json::to_value(song.mod_graph(ModGraphId::new(0)).unwrap().connections()).unwrap()
}

#[test]
fn actual_song_rebuild_replays_cables_in_source_order_and_keeps_the_first_valid_writer() {
    let first = cable(0, 2, "rate_cv");
    let second = cable(1, 2, "rate_cv");
    let mut invalid_output = first.clone();
    invalid_output["from_port"] = json!("not_a_descriptor_output");
    for (before, after) in [
        (vec![first.clone(), second.clone()], vec![first.clone()]),
        (
            vec![invalid_output.clone(), second.clone()],
            vec![invalid_output],
        ),
        (vec![second.clone(), first.clone()], vec![second]),
        (
            vec![cable(99, 2, "rate_cv"), first.clone()],
            vec![first.clone()],
        ),
        (
            vec![cable(0, 99, "rate_cv"), first.clone()],
            vec![first.clone()],
        ),
        (
            vec![cable(3, 2, "rate_cv"), first.clone()],
            vec![first.clone()],
        ),
        (vec![first.clone(), first.clone()], vec![first]),
    ] {
        let source = restored(before.clone());
        assert_eq!(
            connections(&source),
            json!(before),
            "decode preserves authored cables"
        );
        assert!(
            source
                .mod_graph(ModGraphId::new(0))
                .unwrap()
                .validate()
                .is_err()
        );
        let loaded = SharedSong::new(source);
        let snapshot = loaded.snapshot();
        assert_eq!(connections(&snapshot), json!(after));
        assert!(
            snapshot
                .mod_graph(ModGraphId::new(0))
                .unwrap()
                .validate()
                .is_ok()
        );
    }
}

#[test]
fn actual_song_rebuild_drops_only_cycle_closing_cables_and_does_not_qualify_port_names() {
    let forward = cable(0, 1, "rate_cv");
    let backward = cable(1, 0, "rate_cv");
    let independent = cable(2, 3, "in");
    for (before, after) in [
        (
            vec![forward.clone(), backward.clone(), independent.clone()],
            vec![forward, independent.clone()],
        ),
        (
            vec![
                backward.clone(),
                cable(0, 1, "rate_cv"),
                independent.clone(),
            ],
            vec![backward, independent],
        ),
        (
            vec![cable(0, 0, "rate_cv"), cable(1, 2, "rate_cv")],
            vec![cable(1, 2, "rate_cv")],
        ),
        (
            vec![cable(0, 1, "not_a_descriptor_input")],
            vec![cable(0, 1, "not_a_descriptor_input")],
        ),
    ] {
        let loaded = SharedSong::new(restored(before));
        assert_eq!(connections(&loaded.snapshot()), json!(after));
    }
}

#[test]
fn actual_song_rebuild_does_not_apply_the_editor_node_cap_or_clean_graph_assignments() {
    let mut raw = serde_json::to_value(restored(Vec::new())).unwrap();
    let graph = &mut raw["mod_graphs"][0];
    let count = synth_sequencer::mod_grid::MAX_MOD_GRID_NODES + 1;
    let nodes: serde_json::Map<String, Value> = (0..count)
        .map(|key| {
            (
                key.to_string(),
                json!({"Module":{"module_type":synth_core::ModuleType::Lfo}}),
            )
        })
        .collect();
    graph["nodes"] = Value::Object(nodes);
    graph["scope"] = json!("Global");
    graph["assigned_tracks"] = json!([999, 999]);
    let song: Song = serde_json::from_str(&raw.to_string()).unwrap();
    let loaded = SharedSong::new(song);
    let snapshot = loaded.snapshot();
    let graph = snapshot.mod_graph(ModGraphId::new(0)).unwrap();
    assert_eq!(graph.node_count(), count);
    assert_eq!(
        serde_json::to_value(&graph.assigned_tracks).unwrap(),
        json!([999, 999])
    );
}
