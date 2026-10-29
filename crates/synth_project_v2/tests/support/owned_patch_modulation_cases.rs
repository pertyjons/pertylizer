//! Actual raw saved ModMatrix/LFO imports through the original-owner Project path.
use super::*;
use converted_sampler_graph::{DspSource, captured_dsp_source};
use synth_engine_v2::ir::{IrNodeKind, parameters};

pub(super) fn source() -> DspSource {
    let mut source = native_dsp::source();
    source.modules.as_array_mut().unwrap().extend([
        json!({"id":"lfo-1","type":"lfo","position":{"x":3.0,"y":5.0},"parameters":{"waveform":"sine","rate":10.0,"depth":0.8,"phase":0.25}}),
        json!({"id":"mmx-1","type":"mod_matrix","position":{"x":7.0,"y":11.0},"parameters":{"grid_size":"1x1","slot_1_source":"lfo-1.out","slot_1_dest":"flt-1.cutoff","slot_1_amount":0.25,"slot_1_enabled":true}}),
    ]);
    source
}
fn audio(source: &DspSource) -> Vec<f32> {
    let snapshot = captured_dsp_source(source);
    render(&compile(&snapshot, MixPolicy::FloatHeadroom), 8192)
}
fn different(a: &[f32], b: &[f32]) {
    assert!(a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-5));
}
#[test]
fn saved_lfo_matrix_roles_compile_without_proxy_and_actual_route_fields_reach_audio() {
    let source = source();
    let snapshot = captured_dsp_source(&source);
    let program = compile(&snapshot, MixPolicy::FloatHeadroom);
    let graph = &snapshot.document().data().instruments[0].patch.graph;
    let matrix = graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::ModMatrix(_)
            )
        })
        .unwrap();
    let lfo = graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Lfo(_)
            )
        })
        .unwrap();
    let filter = graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Filter(_)
            )
        })
        .unwrap();
    assert_eq!(graph.nodes.len(), 7);
    assert_eq!(program.authored().len(), 6);
    assert!(!program.authored().contains_key(&matrix.id));
    assert!(
        program
            .dispositions()
            .contains(&owned_patch::Disposition::ModulationContainer(matrix.id))
    );
    assert!(
        !program
            .dispositions()
            .contains(&owned_patch::Disposition::InertNode(matrix.id))
    );
    let identity = owned_patch::NativeModulationIdentity::new(
        LogicalNodeIdentity::new(
            CoreNamespace::from_bytes(
                *snapshot.document().data().allocation.namespace().as_bytes(),
            ),
            matrix.id.as_u64(),
        )
        .unwrap(),
        0.try_into().unwrap(),
    );

    assert_eq!(program.modulations().len(), 1);
    let route = program.modulations()[0];
    assert_eq!(route.identity(), identity);
    assert_eq!(
        route.ir().source(),
        (
            program.authored()[&lfo.id],
            synth_engine_v2::ir::PortId::FIRST
        )
    );
    assert_eq!(
        route.ir().target(),
        (program.authored()[&filter.id], parameters::FILTER_CUTOFF)
    );
    assert_eq!(route.ir().depth().amount(), 12.0);
    let base = render(&program, 8192);
    assert!(base.iter().any(|v| v.abs() > 0.01));
    for (index, key, value) in [
        (5, "rate", json!(3.0)),
        (5, "depth", json!(0.2)),
        (5, "phase", json!(0.0)),
        (5, "waveform", json!("triangle")),
        (5, "waveform", json!("sawtooth")),
        (5, "waveform", json!("square")),
        (6, "slot_1_amount", json!(-0.25)),
        (6, "slot_1_dest", json!("osc-1.frequency")),
    ] {
        let mut changed = source.clone();
        changed.modules[index]["parameters"][key] = value;
        different(&base, &audio(&changed));
    }
    let mut disabled = source.clone();
    disabled.modules[6]["parameters"]["slot_1_enabled"] = json!(false);
    different(&base, &audio(&disabled));
    let mut plain = native_dsp::source();
    assert_eq!(audio(&disabled), audio(&plain));
    // A retained but unconnected LFO/matrix never substitutes for the actual voice.
    plain.modules.as_array_mut().unwrap().reverse();
    assert_eq!(audio(&disabled), audio(&plain));
    for key in ["slot_1_source", "slot_1_dest"] {
        let mut absent = source.clone();
        absent.modules[6]["parameters"][key] = json!("none");
        assert_eq!(audio(&absent), audio(&native_dsp::source()));
        assert!(
            compile(&captured_dsp_source(&absent), MixPolicy::FloatHeadroom)
                .modulations()
                .is_empty()
        );
    }
    let mut negative_zero_grid = source.clone();
    negative_zero_grid.modules[6]["parameters"]["grid_size"] = json!(-0.0);
    assert_eq!(audio(&negative_zero_grid), base);
    let mut reordered = source.clone();
    reordered.modules.as_array_mut().unwrap().reverse();
    reordered.connections.as_array_mut().unwrap().reverse();
    assert_eq!(audio(&reordered), base);
}
#[test]
fn matrix_hidden_slot_sixteen_and_two_slot_composition_keep_fixed_role_and_exact_budget() {
    let mut source = source();
    let first = audio(&source);
    let params = source.modules[6]["parameters"].as_object_mut().unwrap();
    for suffix in ["source", "dest", "amount", "enabled"] {
        let value = params.remove(&format!("slot_1_{suffix}")).unwrap();
        params.insert(format!("slot_16_{suffix}"), value);
    }
    assert_eq!(audio(&source), first);
    let snapshot = captured_dsp_source(&source);
    let program = compile(&snapshot, MixPolicy::FloatHeadroom);
    assert_eq!(program.modulations()[0].identity().position().as_u8(), 15);
    source.modules[6]["parameters"]["slot_1_source"] = json!("lfo-1.out");
    source.modules[6]["parameters"]["slot_1_dest"] = json!("flt-1.cutoff");
    source.modules[6]["parameters"]["slot_1_amount"] = json!(0.25);
    source.modules[6]["parameters"]["slot_1_enabled"] = json!(true);
    let two = captured_dsp_source(&source);
    let two_program = compile(&two, MixPolicy::FloatHeadroom);
    assert_eq!(two_program.modulations().len(), 2);
    assert_eq!(
        two_program.modulations()[0].identity().position().as_u8(),
        0
    );
    assert_eq!(
        two_program.modulations()[1].identity().position().as_u8(),
        15
    );
    let mut doubled = source.clone();
    doubled.modules[6]["parameters"]["slot_1_enabled"] = json!(false);
    doubled.modules[6]["parameters"]["slot_16_amount"] = json!(0.5);
    assert_eq!(render(&two_program, 8192), audio(&doubled));
    let mut exact = limits();
    exact.graph_edges = EdgeCount::measured(6);
    assert!(
        owned_patch::compile(
            &two,
            &requests(&two),
            profile(),
            exact,
            MixPolicy::FloatHeadroom
        )
        .is_ok()
    );
    exact.graph_edges = EdgeCount::measured(5);
    assert!(matches!(
        owned_patch::compile(
            &two,
            &requests(&two),
            profile(),
            exact,
            MixPolicy::FloatHeadroom
        ),
        Err(owned_patch::Fault::GraphEdges { .. })
    ));
}
#[test]
fn saved_matrix_pitch_keys_keep_the_actual_v1_scales() {
    for (key, depth) in [("pitch", 0.25), ("detune", 0.25), ("frequency", 3.0)] {
        let mut source = source();
        source.modules[6]["parameters"]["slot_1_dest"] = json!(format!("osc-1.{key}"));
        let snapshot = captured_dsp_source(&source);
        let program = compile(&snapshot, MixPolicy::FloatHeadroom);
        assert_eq!(program.modulations()[0].ir().depth().amount(), depth);
        assert!(matches!(
            program
                .lowered_nodes()
                .iter()
                .find(|node| node.id() == program.modulations()[0].ir().source().0)
                .unwrap()
                .kind(),
            IrNodeKind::Lfo { .. }
        ));
        let actual = render(&program, 8192);
        source.modules[6]["parameters"]["slot_1_amount"] = json!(0.0);
        different(&actual, &audio(&source));
    }
}
#[test]
fn saved_modulation_unqualified_fields_and_zero_amount_routes_refuse_whole_program() {
    for (index, key, value, field) in [
        (5, "tempo_sync", json!(true), "tempo_sync"),
        (5, "retrigger", json!(true), "retrigger"),
        (5, "sync_division", json!(2.0), "sync_division"),
        (5, "waveform", json!("sample_and_hold"), "waveform"),
        (5, "waveform", json!("smooth_random"), "waveform"),
        (
            6,
            "slot_1_source",
            json!("velocity"),
            "modulation source kind",
        ),
        (
            6,
            "slot_1_source",
            json!("env-1.out"),
            "modulation source kind",
        ),
        (
            6,
            "slot_1_dest",
            json!("flt-1.resonance"),
            "modulation target law",
        ),
        (
            6,
            "slot_1_dest",
            json!("osc-1.level"),
            "modulation target law",
        ),
    ] {
        let mut source = source();
        source.modules[index]["parameters"][key] = value;
        source.modules[6]["parameters"]["slot_1_amount"] = json!(0.0);
        let snapshot = captured_dsp_source(&source);
        let before = serde_json::to_value(snapshot.document().data()).unwrap();
        assert!(
            matches!(owned_patch::compile(&snapshot,&requests(&snapshot),profile(),limits(),MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Unsupported{field:actual,..}) if actual==field),
            "{key}"
        );
        assert_eq!(
            serde_json::to_value(snapshot.document().data()).unwrap(),
            before
        );
    }
    let original = captured_dsp_source(&source());
    let mut data = original.document().candidate();
    let lfo = data.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find_map(|node| match &mut node.definition {
            synth_project_v2::graph::NodeDefinition::Lfo(lfo) => Some(lfo),
            _ => None,
        })
        .unwrap();
    lfo.rate = serde_json::from_value(json!(0.0)).unwrap();
    let native = capture(data, original.assets().clone());
    assert!(matches!(
        owned_patch::compile(
            &native,
            &requests(&native),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom
        ),
        Err(owned_patch::Fault::Unsupported { field: "rate", .. })
    ));
}

#[test]
fn actual_project_matrix_input_refusals_keep_original_owner_unpublished() {
    use converted_sampler_graph::try_captured_dsp_source;
    for (key, value, reason) in [
        (
            "slot_1_source",
            json!("lfo-999.out"),
            "captured source graph",
        ),
        (
            "slot_1_dest",
            json!("flt-999.cutoff"),
            "captured source graph",
        ),
        (
            "slot_1_source",
            json!("not-a-source"),
            "unrecognized matrix source",
        ),
        (
            "slot_1_source",
            json!("lfo-1.rate"),
            "normalization and layer",
        ),
        ("slot_1_amount", json!(1.1), "bipolar domain"),
        ("slot_1_amount", json!(1.00000001), "bipolar domain"),
        ("slot_1_amount", json!(-1.00000001), "bipolar domain"),
        (
            "slot_1_dest",
            json!("flt-1.nope"),
            "not a captured parameter",
        ),
        ("grid_size", json!(4), "outside declared choices"),
    ] {
        for enabled in [true, false] {
            let mut source = source();
            source.modules[6]["parameters"][key] = value.clone();
            source.modules[6]["parameters"]["slot_1_enabled"] = json!(enabled);
            let error = try_captured_dsp_source(&source).unwrap_err();
            assert!(error.to_string().contains(reason), "{key}: {error}");
        }
        // The shared factory asserts original owner document/revision/allocation
        // on actual root preparation errors, before returning this typed failure.
    }
}
#[test]
fn reached_lfo_cables_refuse_even_when_the_other_endpoint_would_be_filtered() {
    let mut source = source();
    source.connections[0]["from"] = json!(["lfo-1", "out"]);
    let snapshot = captured_dsp_source(&source);
    assert!(matches!(
        owned_patch::compile(
            &snapshot,
            &requests(&snapshot),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom
        ),
        Err(owned_patch::Fault::Unsupported {
            field: "direct LFO cable",
            ..
        })
    ));
}

#[test]
fn two_saved_matrix_owners_share_source_without_aliasing_identical_slot_roles() {
    let mut source = source();
    let mut other = source.modules[6].clone();
    other["id"] = json!("mmx-2");
    source.modules.as_array_mut().unwrap().push(other);
    let snapshot = captured_dsp_source(&source);
    let program = compile(&snapshot, MixPolicy::FloatHeadroom);
    assert_eq!(program.modulations().len(), 2);
    let a = program.modulations()[0];
    let b = program.modulations()[1];
    assert_eq!(a.identity().position(), b.identity().position());
    assert_ne!(a.identity().owner(), b.identity().owner());
    assert_ne!(a.ir().id(), b.ir().id());
    assert_eq!(a.ir().source(), b.ir().source());
    for route in program.modulations() {
        assert_eq!(
            route.identity().owner().namespace(),
            CoreNamespace::from_bytes(
                *snapshot.document().data().allocation.namespace().as_bytes()
            )
        );
        assert!(
            route.identity().owner().ordinal() > u64::try_from(program.authored().len()).unwrap()
        );
    }
    assert_eq!(program.authored().len(), 6);
    let mut single = source.clone();
    single.modules.as_array_mut().unwrap().pop();
    single.modules[6]["parameters"]["slot_1_amount"] = json!(0.5);
    assert_eq!(render(&program, 8192), audio(&single));
    source.modules.as_array_mut().unwrap().reverse();
    assert_eq!(audio(&source), render(&program, 8192));
}
