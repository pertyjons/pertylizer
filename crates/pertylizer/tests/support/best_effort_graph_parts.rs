//! Actual V1 graph and direct Position decoders; never a shipping converter edge.
use super::*;
use std::sync::Arc;
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    identity::{AllocationState, GraphId, ProjectNamespace},
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    },
    conversion::{catalogue::Catalogue, graph_parts::*, source::*},
};
fn convert(modules: &str, connections: &str) -> GraphParts {
    let source = Arc::new(SourceDocument::decode(Arc::from(format!(r#"{{"file_type":"project","version":"1.1","patch":{{"modules":{modules},"connections":{connections}}}}}"#)),SourceLimits {
        envelope:FormatReadLimits::DEFAULT, values:JsonValueCount::new(10_000), pointer_bytes:JsonPointerBytes::new(1_000_000),
    }).unwrap());
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([31; 16])));
    let mut allocation = authority.begin();
    let voice: GraphId = allocation.allocate().unwrap();
    let effects: GraphId = allocation.allocate().unwrap();
    let targets = InstrumentGraphTargets::new(voice, effects).unwrap();
    let converted = convert_graph_parts(
        source,
        JsonPointer::parse("/patch".into()).unwrap(),
        targets,
        &Catalogue::builtin().unwrap(),
        allocation,
        GraphSourceLimits {
            modules: SavedModuleCount::new(128),
            connections: LegacyConnectionCount::new(4096),
        },
    )
    .unwrap();
    let GraphConversionOutcome::Retained { parts, .. } = converted.outcome else {
        panic!("expected retained pools")
    };
    *parts
}
fn declaration(kind: ModuleType, instance: u16) -> serde_json::Value {
    json!({"id":format!("{}-{instance}",kind.prefix()),"type":kind,"position":{"x":0,"y":0}})
}
#[test]
fn frozen_pool_connections_match_actual_v1_port_direction_and_signal_admission() {
    let kinds: Vec<_> = KINDS
        .into_iter()
        .filter(ModuleType::is_voice_module)
        .collect();
    assert_eq!(kinds.len(), 41);
    let mut cases = 0;
    let mut accepted = 0;
    for from in &kinds {
        for to in &kinds {
            let (from_module, _) = module_factory::create_voice_module(*from).unwrap();
            let (to_module, _) = module_factory::create_voice_module(*to).unwrap();
            let from_descriptor = from_module.descriptor();
            let to_descriptor = to_module.descriptor();
            let from_id: synth_engine::ModuleId = format!("{}-1", from.prefix()).parse().unwrap();
            let to_id: synth_engine::ModuleId = format!("{}-2", to.prefix()).parse().unwrap();
            let modules =
                serde_json::to_string(&json!([declaration(*from, 1), declaration(*to, 2)]))
                    .unwrap();
            for source in &from_descriptor.ports {
                for target in &to_descriptor.ports {
                    let mut actual = synth_engine::ModuleGraph::new();
                    actual.add_module_with_id(
                        from_id,
                        module_factory::create_voice_module(*from).unwrap().0,
                    );
                    actual.add_module_with_id(
                        to_id,
                        module_factory::create_voice_module(*to).unwrap().0,
                    );
                    let result =
                        actual.connect(from_id, source.name.as_str(), to_id, target.name.as_str());
                    let rows=serde_json::to_string(&json!([{"from":[from_id.to_string(),source.name.as_str()],"to":[to_id.to_string(),target.name.as_str()]}])).unwrap();
                    let converted = convert(&modules, &rows);
                    assert_eq!(
                        converted.voice.edges.len(),
                        usize::from(result.is_ok()),
                        "{from:?}.{} -> {to:?}.{}",
                        source.name,
                        target.name
                    );
                    if result.is_ok() {
                        accepted += 1;
                    }
                    cases += 1;
                }
            }
        }
    }
    assert!(cases > 1000);
    assert!(accepted > 100);
}
#[test]
fn connection_set_and_closing_cycle_match_actual_v1_source_order() {
    let kind = ModuleType::Amplifier;
    let modules =
        serde_json::to_string(&json!([declaration(kind, 1), declaration(kind, 2)])).unwrap();
    let mut actual = synth_engine::ModuleGraph::new();
    for index in [1, 2] {
        actual.add_module_with_id(
            format!("amp-{index}").parse().unwrap(),
            module_factory::create_voice_module(kind).unwrap().0,
        );
    }
    let rows = [
        ("amp-1", "amp-2"),
        ("amp-1", "amp-2"),
        ("amp-2", "amp-1"),
        ("amp-1", "amp-1"),
    ];
    let mut source_rows = Vec::new();
    let mut outcomes = Vec::new();
    for (from, to) in rows {
        outcomes.push(
            actual
                .connect(from.parse().unwrap(), "out", to.parse().unwrap(), "in")
                .is_ok(),
        );
        source_rows.push(json!({"from":[from,"out"],"to":[to,"in"]}));
        let converted = convert(&modules, &serde_json::to_string(&source_rows).unwrap());
        assert_eq!(converted.voice.edges.len(), actual.connections().count());
    }
    assert_eq!(outcomes, [true, true, false, false]);
    assert_eq!(actual.connections().count(), 1);
}
#[test]
fn module_positions_use_actual_direct_v1_f32_decode_before_native_construction() {
    for raw in [
        "0.1",
        "-0.0",
        "1e-1000",
        "-1e-1000",
        "1e1000",
        "3.4028234663852886e38",
        "1.401298464324817e-45",
        "1.00000005960464477539062500000000000000000000000000000000000000000000000001",
    ] {
        let position = format!(r#"{{"x":{raw},"y":0}}"#);
        let actual = serde_json::from_str::<pertylizer::patch::Position>(&position);
        let modules = format!(r#"[{{"id":"amp-0","type":"amplifier","position":{position}}}]"#);
        let converted = convert(&modules, "[]");
        let expected = actual
            .ok()
            .filter(|value| value.x.is_finite())
            .map_or(0.0, |value| if value.x == 0.0 { 0.0 } else { value.x });
        assert_eq!(
            converted.positions[0].position.x.as_f32().to_bits(),
            expected.to_bits(),
            "{raw}"
        );
    }
}

#[test]
fn actual_instrument_effects_are_owned_outside_the_connectable_voice_graph() {
    let mut cases = 0;
    for kind in KINDS.into_iter().filter(ModuleType::is_effect) {
        let mut actual =
            synth_engine::Instrument::new(synth_engine::InstrumentId::new(1), "Conformance");
        let voice_id: synth_engine::ModuleId = "amp-1".parse().unwrap();
        let effect_id: synth_engine::ModuleId = format!("{}-1", kind.prefix()).parse().unwrap();
        actual.voice_graph_mut().add_module_with_id(
            voice_id,
            module_factory::create_voice_module(ModuleType::Amplifier)
                .unwrap()
                .0,
        );
        actual.effect_chain_mut().add_effect(
            effect_id,
            module_factory::create_effect(kind).unwrap().0,
            synth_core::SampleRate::default(),
        );
        assert!(
            actual
                .effect_chain_mut()
                .find_effect_by_id(effect_id)
                .is_some()
        );
        for (from, to) in [(voice_id, effect_id), (effect_id, voice_id)] {
            assert!(
                matches!(actual.voice_graph_mut().connect(from,"out",to,"in"),Err(synth_engine::GraphError::ModuleNotFound(id)) if id==effect_id)
            );
        }
        let modules = serde_json::to_string(&json!([
            declaration(ModuleType::Amplifier, 1),
            declaration(kind, 1)
        ]))
        .unwrap();
        let rows = serde_json::to_string(&json!([
            {"from":[voice_id.to_string(),"out"],"to":[effect_id.to_string(),"in"]},
            {"from":[effect_id.to_string(),"out"],"to":[voice_id.to_string(),"in"]}
        ]))
        .unwrap();
        let converted = convert(&modules, &rows);
        assert_eq!(converted.voice.nodes.len(), 1);
        assert_eq!(converted.effects.nodes.len(), 1);
        assert!(converted.voice.edges.is_empty());
        assert!(converted.effects.edges.is_empty());
        cases += 1;
    }
    assert_eq!(cases, 26);
}
#[test]
fn actual_voice_graph_keeps_declared_module_class_under_stale_id_prefixes() {
    let oscillator_id: synth_engine::ModuleId = "amp-1".parse().unwrap();
    let amplifier_id: synth_engine::ModuleId = "osc-2".parse().unwrap();
    let third_id: synth_engine::ModuleId = "amp-3".parse().unwrap();
    let mut actual = synth_engine::ModuleGraph::new();
    for (id, kind) in [
        (oscillator_id, ModuleType::Oscillator),
        (amplifier_id, ModuleType::Amplifier),
        (third_id, ModuleType::Amplifier),
    ] {
        actual.add_module_with_id(id, module_factory::create_voice_module(kind).unwrap().0);
    }
    assert!(
        actual
            .connect(oscillator_id, "out_l", amplifier_id, "in")
            .is_ok()
    );
    assert!(
        actual
            .connect(amplifier_id, "left", third_id, "in")
            .is_err()
    );
    let modules = serde_json::to_string(&json!([
        {"id":"amp-1","type":"oscillator","position":{"x":0,"y":0}},
        {"id":"osc-2","type":"amplifier","position":{"x":0,"y":0}},
        declaration(ModuleType::Amplifier,3)
    ]))
    .unwrap();
    let rows = r#"[
        {"from":["amp-1","left"],"to":["osc-2","in"]},
        {"from":["osc-2","left"],"to":["amp-3","in"]}
    ]"#;
    let converted = convert(&modules, rows);
    assert_eq!(converted.voice.nodes.len(), 3);
    assert_eq!(converted.voice.edges.len(), actual.connections().count());
    assert_eq!(converted.voice.edges[0].from.port.as_str(), "out_l");
    // With the wrong declared-type rename this acyclic second edge would pass.
    assert!(
        actual
            .connect(amplifier_id, "out_l", third_id, "in")
            .is_ok()
    );
    // Drive the real loader's rename, not a reimplementation of its helper.
    // The live engine is undriven: shared control snapshots witness the exact
    // ports which apply_patch sent, while ModuleGraph above checks admission.
    let (_engine, handle) = synth_engine::SynthEngine::new();
    let session =
        pertylizer::session::SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
    let patch: pertylizer::patch::Patch = serde_json::from_str(&format!(
        r#"{{"name":"Prefix control","modules":{modules},"connections":{rows}}}"#
    ))
    .unwrap();
    let instrument = synth_engine::InstrumentId::new(1);
    let result = session.apply_patch(instrument, &patch);
    assert_eq!(result.module_count, 3);
    assert_eq!(result.connection_count, 2);
    let sent = session
        .state()
        .shared_graph
        .get_connections_for_instrument(instrument);
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent.iter()
            .find(|edge| edge.from_module == oscillator_id)
            .unwrap()
            .from_port
            .as_str(),
        "out_l"
    );
    assert_eq!(
        sent.iter()
            .find(|edge| edge.from_module == amplifier_id)
            .unwrap()
            .from_port
            .as_str(),
        "left"
    );
}
