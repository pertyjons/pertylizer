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
        route.ir().source_signal(),
        Some((
            program.authored()[&lfo.id],
            synth_engine_v2::ir::PortId::FIRST
        ))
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
        (5, "waveform", json!("sample_and_hold")),
        (5, "waveform", json!("smooth_random")),
        (5, "tempo_sync", json!(true)),
        (6, "slot_1_amount", json!(-0.25)),
        (6, "slot_1_dest", json!("osc-1.frequency")),
    ] {
        let mut changed = source.clone();
        changed.modules[index]["parameters"][key] = value;
        different(&base, &audio(&changed));
    }
    // Sync division changes rendered audio when tempo_sync is enabled.
    let mut synced_a = source.clone();
    synced_a.modules[5]["parameters"]["tempo_sync"] = json!(true);
    synced_a.modules[5]["parameters"]["sync_division"] = json!(1.0);
    let mut synced_b = synced_a.clone();
    synced_b.modules[5]["parameters"]["sync_division"] = json!(0.25);
    different(&audio(&synced_a), &audio(&synced_b));

    // Retrigger restarts voice LFO phase at note onset when note starts after t = 0.
    let mut delayed_off = captured_dsp_source(&source).document().candidate();
    delayed_off.patterns[0].notes[0].start = synth_project_v2::notes::ClipTick::new(60);
    let mut delayed_on = delayed_off.clone();
    if let Some(synth_project_v2::graph::NodeDefinition::Lfo(lfo)) = delayed_on.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Lfo(_)
            )
        })
        .map(|n| &mut n.definition)
    {
        lfo.retrigger = true;
    }
    let assets = captured_dsp_source(&source).assets().clone();
    let off_snap = capture(delayed_off, assets.clone());
    let on_snap = capture(delayed_on, assets);
    different(
        &render(&compile(&off_snap, MixPolicy::FloatHeadroom), 8192),
        &render(&compile(&on_snap, MixPolicy::FloatHeadroom), 8192),
    );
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
    assert_eq!(
        program.modulations()[0]
            .identity()
            .matrix_position()
            .unwrap()
            .as_u8(),
        15
    );
    source.modules[6]["parameters"]["slot_1_source"] = json!("lfo-1.out");
    source.modules[6]["parameters"]["slot_1_dest"] = json!("flt-1.cutoff");
    source.modules[6]["parameters"]["slot_1_amount"] = json!(0.25);
    source.modules[6]["parameters"]["slot_1_enabled"] = json!(true);
    let two = captured_dsp_source(&source);
    let two_program = compile(&two, MixPolicy::FloatHeadroom);
    assert_eq!(two_program.modulations().len(), 2);
    assert_eq!(
        two_program.modulations()[0]
            .identity()
            .matrix_position()
            .unwrap()
            .as_u8(),
        0
    );
    assert_eq!(
        two_program.modulations()[1]
            .identity()
            .matrix_position()
            .unwrap()
            .as_u8(),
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
                .find(|node| node.id() == program.modulations()[0].ir().source_node())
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
fn saved_modulation_unqualified_fields_and_stage8_routes_behave_as_specified() {
    // Stage 8: `velocity`, `env-1.out`, `flt-1.resonance`, and `osc-1.level` now compile
    // and audibly affect rendered audio (while audio-only source `osc-1.out` still refuses).
    let base_audio = audio(&source());
    for (key, value) in [
        ("slot_1_source", json!("velocity")),
        ("slot_1_source", json!("env-1.out")),
        ("slot_1_dest", json!("flt-1.resonance")),
        ("slot_1_dest", json!("osc-1.level")),
        ("slot_1_dest", json!("amp-1.level")),
        ("slot_1_dest", json!("amp-1.pan")),
    ] {
        let mut s = source();
        s.modules[6]["parameters"][key] = value;
        s.modules[6]["parameters"]["slot_1_amount"] = json!(0.5);
        let rendered = audio(&s);
        assert!(rendered.iter().all(|v| v.is_finite()), "{key}");
        assert!(rendered.iter().any(|v| v.abs() > 0.01), "{key}");
        different(&rendered, &base_audio);
    }
    // Audio-only source (`osc-1.out`) is still refused even at zero amount.
    {
        let mut s = source();
        s.modules[6]["parameters"]["slot_1_source"] = json!("osc-1.out");
        s.modules[6]["parameters"]["slot_1_amount"] = json!(0.0);
        let snapshot = captured_dsp_source(&s);
        let before = serde_json::to_value(snapshot.document().data()).unwrap();
        assert!(matches!(
            owned_patch::compile(
                &snapshot,
                &requests(&snapshot),
                profile(),
                limits(),
                MixPolicy::FloatHeadroom,
            ),
            Err(owned_patch::Fault::Unsupported {
                field: "modulation source kind",
                ..
            })
        ));
        assert_eq!(
            serde_json::to_value(snapshot.document().data()).unwrap(),
            before
        );
    }
    // Stage 6: native LFO rate = 0.0 compiles and holds stationary at phase_offset.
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
    let stationary = render(&compile(&native, MixPolicy::FloatHeadroom), 8192);
    different(
        &render(&compile(&original, MixPolicy::FloatHeadroom), 8192),
        &stationary,
    );

    // Tempo-synced LFO compiles under non-empty tempo_changes and tracks the tempo change.
    let tempo_change = synth_project_v2::transport::TempoChange {
        at: synth_project_v2::automation::SongTick::new(60),
        bpm: synth_project_v2::transport::TempoBpm::try_from(240.0).unwrap(),
        shape: synth_project_v2::transport::TempoShape::Step,
    };
    let mut free_with_changes = original.document().candidate();
    free_with_changes.transport.tempo_changes.push(tempo_change);
    let free_snap = capture(free_with_changes, original.assets().clone());
    assert!(
        owned_patch::compile(
            &free_snap,
            &requests(&free_snap),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .is_ok(),
        "free-running LFO must still compile under tempo_changes"
    );
    let mut synced_with_changes = original.document().candidate();
    synced_with_changes
        .transport
        .tempo_changes
        .push(tempo_change);
    let lfo = synced_with_changes.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find_map(|node| match &mut node.definition {
            synth_project_v2::graph::NodeDefinition::Lfo(lfo) => Some(lfo),
            _ => None,
        })
        .unwrap();
    lfo.tempo_sync = true;
    // Tempo-synced LFO compiles under non-empty tempo_changes and tracks the tempo change.
    let synced_snap = capture(synced_with_changes, original.assets().clone());
    let synced_changed = owned_patch::compile(
        &synced_snap,
        &requests(&synced_snap),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .expect("tempo-synced LFO must compile under tempo_changes");
    let mut synced_constant = original.document().candidate();
    let const_lfo = synced_constant.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find_map(|node| match &mut node.definition {
            synth_project_v2::graph::NodeDefinition::Lfo(lfo) => Some(lfo),
            _ => None,
        })
        .unwrap();
    const_lfo.tempo_sync = true;
    let synced_const_snap = capture(synced_constant, original.assets().clone());
    let synced_const_prog = compile(&synced_const_snap, MixPolicy::FloatHeadroom);
    different(
        &render(&synced_changed, 24_000),
        &render(&synced_const_prog, 24_000),
    );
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
fn direct_lfo_cables_compile_and_modulate_alongside_mod_matrix() {
    // Stage 8: direct LFO cable to filter `cutoff_cv` compiles and audibly modulates the
    // filter, both standalone and simultaneously alongside a Mod Matrix route.
    let mut s = source();
    // Add direct cable `lfo-1.out -> flt-1.cutoff_cv` alongside existing Mod Matrix route.
    s.connections.as_array_mut().unwrap().push(json!({
        "from": ["lfo-1", "out"],
        "to": ["flt-1", "cutoff_cv"]
    }));
    let with_cable = audio(&s);
    assert!(with_cable.iter().all(|v| v.is_finite()));
    different(&with_cable, &audio(&source()));

    // Direct cable into LFO `rate_cv` from `env-1.out` also compiles and shifts LFO speed.
    let mut with_rate_cv = source();
    with_rate_cv
        .connections
        .as_array_mut()
        .unwrap()
        .push(json!({
            "from": ["env-1", "out"],
            "to": ["lfo-1", "rate_cv"]
        }));
    let rate_cv_audio = audio(&with_rate_cv);
    assert!(rate_cv_audio.iter().all(|v| v.is_finite()));
    different(&rate_cv_audio, &audio(&source()));
}

#[test]
fn stage8_all_macros_parameter_sources_and_lfo_envelope_destinations_compile() {
    use synth_project_v2::{
        choices::MacroSource,
        graph::NodeDefinition,
        mod_matrix::{
            ModMatrixDefinition, ModMatrixSlot, ModulationParameter, ModulationParameterLayer,
            ModulationSource,
        },
        parameter_reference::ParameterSelector,
        values::{BipolarAmount, ParameterKey},
    };

    let original = captured_dsp_source(&source());
    let base_audio = render(&compile(&original, MixPolicy::FloatHeadroom), 8192);

    // Every MacroSource variant compiles cleanly as a Mod Matrix source.
    for macro_source in MacroSource::ALL {
        let mut data = original.document().candidate();
        let matrix = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
            .unwrap();
        let NodeDefinition::ModMatrix(def) = &matrix.definition else {
            unreachable!()
        };
        let mut slots = def.slots().to_vec();
        slots[0].source = Some(ModulationSource::Macro(macro_source));
        slots[0].amount = BipolarAmount::try_from(0.5).unwrap();
        matrix.definition = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(def.grid_size(), slots).unwrap(),
        ));
        let snap = capture(data, original.assets().clone());
        let out = render(&compile(&snap, MixPolicy::FloatHeadroom), 8192);
        assert!(out.iter().all(|v| v.is_finite()), "{macro_source:?}");
        if matches!(
            macro_source,
            MacroSource::Velocity | MacroSource::NoteNumber
        ) {
            different(&out, &base_audio);
        }
    }

    // `ModulationSource::Parameter` (Base / Automated / PreviousResolved) compiles and affects audio.
    let flt_id = original.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .unwrap()
        .id;
    let lfo_id = original.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Lfo(_)))
        .unwrap()
        .id;
    let env_id = original.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Envelope(_)))
        .unwrap()
        .id;

    for layer in [
        ModulationParameterLayer::Base,
        ModulationParameterLayer::Automated,
        ModulationParameterLayer::PreviousResolved,
    ] {
        let mut data = original.document().candidate();
        let matrix = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
            .unwrap();
        let NodeDefinition::ModMatrix(def) = &matrix.definition else {
            unreachable!()
        };
        let mut slots = def.slots().to_vec();
        slots[0].source = Some(ModulationSource::Parameter {
            address: ModulationParameter {
                node: lfo_id,
                parameter: ParameterSelector::Native(
                    ParameterKey::try_from("depth".to_owned()).unwrap(),
                ),
            },
            layer,
        });
        slots[0].amount = BipolarAmount::try_from(0.5).unwrap();
        matrix.definition = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(def.grid_size(), slots).unwrap(),
        ));
        let snap = capture(data, original.assets().clone());
        let out = render(&compile(&snap, MixPolicy::FloatHeadroom), 8192);
        assert!(out.iter().all(|v| v.is_finite()), "{layer:?}");
        different(&out, &base_audio);
    }

    // LFO (`rate`, `depth`) and Envelope (`attack`, `sustain`) destinations compile and affect audio.
    for (target_node, param_name) in [
        (lfo_id, "rate"),
        (lfo_id, "depth"),
        (env_id, "attack"),
        (env_id, "sustain"),
    ] {
        let mut data = original.document().candidate();
        let matrix = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
            .unwrap();
        let NodeDefinition::ModMatrix(def) = &matrix.definition else {
            unreachable!()
        };
        let mut slots = def.slots().to_vec();
        let second = ModMatrixSlot {
            position: slots[1].position,
            enabled: true,
            source: slots[0].source.clone(),
            destination: Some(ModulationParameter {
                node: target_node,
                parameter: ParameterSelector::Native(
                    ParameterKey::try_from(param_name.to_owned()).unwrap(),
                ),
            }),
            amount: BipolarAmount::try_from(0.5).unwrap(),
            script: None,
        };
        slots[1] = second;
        // Keep filter cutoff active on slot 0 so LFO changes propagate to audio.
        slots[0].destination = Some(ModulationParameter {
            node: flt_id,
            parameter: ParameterSelector::Native(
                ParameterKey::try_from("cutoff".to_owned()).unwrap(),
            ),
        });
        matrix.definition = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(def.grid_size(), slots).unwrap(),
        ));
        let snap = capture(data, original.assets().clone());
        let out = render(&compile(&snap, MixPolicy::FloatHeadroom), 8192);
        assert!(out.iter().all(|v| v.is_finite()), "{param_name}");
        different(&out, &base_audio);
    }
}

#[test]
fn stage8_hosted_mod_matrix_script_replaces_route_at_unity_with_knobs_and_bindings() {
    use synth_project_v2::{
        authoring::AllocationAuthority,
        graph::NodeDefinition,
        identity::{NodeId, ScriptStateId},
        mod_matrix::{ControlScriptNode, ModMatrixDefinition},
        script_bindings::{
            ScriptBinding, ScriptBindingTable, ScriptBindingTarget, ScriptModuleInstance,
            ScriptModuleSelector,
        },
        script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
        scripts::{
            ScriptDefinition, ScriptDomain, ScriptParameterHistory, ScriptParameterId,
            ScriptParameterReservation, ScriptSourceText,
        },
        values::{BipolarAmount, ParameterKey, PortKey},
    };

    let original = captured_dsp_source(&source());
    let lfo_id = original.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Lfo(_)))
        .unwrap()
        .id;

    let build_hosted = |gain_value: f32, include_seed: bool| {
        let mut data = original.document().candidate();
        if !include_seed {
            data.seed = None;
        }
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let script_node_id = batch.allocate::<NodeId>().unwrap();
        let state_id = batch.allocate::<ScriptStateId>().unwrap();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();

        let param_id = ScriptParameterId::new(0);
        let history = ScriptParameterHistory::new(
            Some(ScriptParameterId::new(1)),
            vec![ScriptParameterReservation {
                name: ParameterKey::try_from("gain".to_owned()).unwrap(),
                id: param_id,
            }],
        )
        .unwrap();
        let param_state = ScriptParameterState::new(
            history,
            vec![ScriptStoredValue {
                id: param_id,
                value: ScriptKnobValue::try_from(gain_value).unwrap(),
            }],
        )
        .unwrap();
        let bindings = ScriptBindingTable::new(vec![ScriptBinding {
            selector: ScriptModuleSelector::new(
                ParameterKey::try_from("lfo".to_owned()).unwrap(),
                ScriptModuleInstance::new(1),
                ParameterKey::try_from("out".to_owned()).unwrap(),
            )
            .unwrap(),
            target: ScriptBindingTarget::Signal {
                node: lfo_id,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
        }])
        .unwrap();
        let script_def = ScriptDefinition::new(
            ScriptDomain::Control,
            ScriptSourceText::from(
                "src lfo_sig = lfo-1.out\nparam gain = 0.5 [0, 1]\nout = (lfo_sig * velocity) * gain"
                    .to_owned(),
            ),
            state_id,
            param_state,
            bindings,
        );
        let hosted =
            ControlScriptNode::new(script_node_id, "Hosted mod script".to_owned(), script_def)
                .unwrap();
        let matrix = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
            .unwrap();
        let NodeDefinition::ModMatrix(def) = &matrix.definition else {
            unreachable!()
        };
        let mut slots = def.slots().to_vec();
        // Hosted script replaces `source * amount` at unity scale even when `slot.amount == 0.0`.
        slots[0].amount = BipolarAmount::try_from(0.0).unwrap();
        slots[0].script = Some(hosted);
        matrix.definition = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(def.grid_size(), slots).unwrap(),
        ));
        capture(data, original.assets().clone())
    };

    let low_gain = render(
        &compile(&build_hosted(0.1, true), MixPolicy::FloatHeadroom),
        8192,
    );
    let high_gain = render(
        &compile(&build_hosted(0.9, true), MixPolicy::FloatHeadroom),
        8192,
    );
    assert!(low_gain.iter().all(|v| v.is_finite()));
    assert!(high_gain.iter().all(|v| v.is_finite()));
    different(&low_gain, &high_gain);

    // Missing project seed is refused cleanly.
    let seedless = build_hosted(0.5, false);
    assert!(matches!(
        owned_patch::compile(
            &seedless,
            &requests(&seedless),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        ),
        Err(owned_patch::Fault::Unsupported {
            field: "missing project seed",
            ..
        })
    ));
}

#[test]
fn stage8_standalone_control_and_audio_scripts_compile_and_process_signals() {
    use synth_project_v2::{
        authoring::AllocationAuthority,
        graph::{GraphEdge, GraphEndpoint, GraphNode, NodeDefinition},
        identity::{EdgeId, NodeId, ScriptStateId},
        script_bindings::ScriptBindingTable,
        script_parameters::ScriptParameterState,
        scripts::{ScriptDefinition, ScriptDomain, ScriptParameterHistory, ScriptSourceText},
        values::PortKey,
    };

    let original = captured_dsp_source(&source());
    let base_audio = render(&compile(&original, MixPolicy::FloatHeadroom), 8192);

    // 1. Standalone Control Script: lfo-1.out -> script.in1 -> flt-1.cutoff_cv
    {
        let mut data = original.document().candidate();
        let graph = &mut data.instruments[0].patch.graph;
        let lfo_id = graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Lfo(_)))
            .unwrap()
            .id;
        let flt_id = graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
            .unwrap()
            .id;
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let script_id = batch.allocate::<NodeId>().unwrap();
        let state_id = batch.allocate::<ScriptStateId>().unwrap();
        let edge_in = batch.allocate::<EdgeId>().unwrap();
        let edge_out = batch.allocate::<EdgeId>().unwrap();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();

        let script_def = ScriptDefinition::new(
            ScriptDomain::Control,
            ScriptSourceText::from("out = in1 * 0.75 + 0.25".to_owned()),
            state_id,
            ScriptParameterState::empty(),
            ScriptBindingTable::empty(),
        );
        let graph = &mut data.instruments[0].patch.graph;
        graph.nodes.push(GraphNode {
            id: script_id,
            description: "Control script".into(),
            definition: NodeDefinition::Script(script_def),
        });
        graph.edges.push(GraphEdge {
            id: edge_in,
            from: GraphEndpoint {
                node: lfo_id,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
            to: GraphEndpoint {
                node: script_id,
                port: PortKey::try_from("in1".to_owned()).unwrap(),
            },
        });
        graph.edges.push(GraphEdge {
            id: edge_out,
            from: GraphEndpoint {
                node: script_id,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
            to: GraphEndpoint {
                node: flt_id,
                port: PortKey::try_from("cutoff_cv".to_owned()).unwrap(),
            },
        });
        let snap = capture(data, original.assets().clone());
        let out = render(&compile(&snap, MixPolicy::FloatHeadroom), 8192);
        assert!(out.iter().all(|v| v.is_finite()));
        different(&out, &base_audio);
    }

    // 2. Standalone AudioMono Script: osc-1.out -> script.in -> flt-1.in (inverts + scales audio)
    {
        let mut data = original.document().candidate();
        let graph = &mut data.instruments[0].patch.graph;
        let osc_id = graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Oscillator(_)))
            .unwrap()
            .id;
        let flt_id = graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
            .unwrap()
            .id;
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let script_id = batch.allocate::<NodeId>().unwrap();
        let state_id = batch.allocate::<ScriptStateId>().unwrap();
        let edge_in = batch.allocate::<EdgeId>().unwrap();
        let edge_out = batch.allocate::<EdgeId>().unwrap();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();

        let script_def = ScriptDefinition::new(
            ScriptDomain::AudioMono,
            ScriptSourceText::from("out = in * -0.5".to_owned()),
            state_id,
            ScriptParameterState::empty(),
            ScriptBindingTable::empty(),
        );
        let graph = &mut data.instruments[0].patch.graph;
        graph
            .edges
            .retain(|e| !(e.from.node == osc_id && e.to.node == flt_id));
        graph.nodes.push(GraphNode {
            id: script_id,
            description: "Audio mono script".into(),
            definition: NodeDefinition::Script(script_def),
        });
        graph.edges.push(GraphEdge {
            id: edge_in,
            from: GraphEndpoint {
                node: osc_id,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
            to: GraphEndpoint {
                node: script_id,
                port: PortKey::try_from("in".to_owned()).unwrap(),
            },
        });
        graph.edges.push(GraphEdge {
            id: edge_out,
            from: GraphEndpoint {
                node: script_id,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
            to: GraphEndpoint {
                node: flt_id,
                port: PortKey::try_from("in".to_owned()).unwrap(),
            },
        });
        let snap = capture(data, original.assets().clone());
        let out = render(&compile(&snap, MixPolicy::FloatHeadroom), 8192);
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(out.iter().any(|v| v.abs() > 0.01));
        different(&out, &base_audio);
    }

    // 3. Standalone AudioStereo Script: amp-1 out_l/out_r -> script.in_l/in_r -> graph output
    {
        let mut data = original.document().candidate();
        let graph = &mut data.instruments[0].patch.graph;
        let amp_id = graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Amplifier(_)))
            .unwrap()
            .id;
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let script_id = batch.allocate::<NodeId>().unwrap();
        let state_id = batch.allocate::<ScriptStateId>().unwrap();
        let edge_l = batch.allocate::<EdgeId>().unwrap();
        let edge_r = batch.allocate::<EdgeId>().unwrap();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();

        let script_def = ScriptDefinition::new(
            ScriptDomain::AudioStereo,
            ScriptSourceText::from("out.left = in_l * 0.25\nout.right = in_r * 0.9".to_owned()),
            state_id,
            ScriptParameterState::empty(),
            ScriptBindingTable::empty(),
        );
        let graph = &mut data.instruments[0].patch.graph;
        graph.nodes.push(GraphNode {
            id: script_id,
            description: "Audio stereo script".into(),
            definition: NodeDefinition::Script(script_def),
        });
        graph.edges.push(GraphEdge {
            id: edge_l,
            from: GraphEndpoint {
                node: amp_id,
                port: PortKey::try_from("out_l".to_owned()).unwrap(),
            },
            to: GraphEndpoint {
                node: script_id,
                port: PortKey::try_from("in_l".to_owned()).unwrap(),
            },
        });
        graph.edges.push(GraphEdge {
            id: edge_r,
            from: GraphEndpoint {
                node: amp_id,
                port: PortKey::try_from("out_r".to_owned()).unwrap(),
            },
            to: GraphEndpoint {
                node: script_id,
                port: PortKey::try_from("in_r".to_owned()).unwrap(),
            },
        });
        graph.output = Some(GraphEndpoint {
            node: script_id,
            port: PortKey::try_from("out".to_owned()).unwrap(),
        });
        let snap = capture(data, original.assets().clone());
        let out = render(&compile(&snap, MixPolicy::FloatHeadroom), 8192);
        assert!(out.iter().all(|v| v.is_finite()));
        // Right channel (0.9x) must be louder than left channel (0.25x).
        let peak_l = out
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0].abs())
            .fold(0.0_f32, f32::max);
        let peak_r = out
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[1].abs())
            .fold(0.0_f32, f32::max);
        assert!(
            peak_r > peak_l * 2.5 && peak_l > 0.005,
            "L={peak_l}, R={peak_r}"
        );
    }
}

#[test]
fn stage8_multi_instrument_project_graph_relocates_scripts_and_sums_script_fan_in() {
    use synth_engine_v2::ir::IrNodeKind;
    use synth_project_v2::{
        authoring::AllocationAuthority,
        document::Track,
        graph::{GraphEdge, GraphEndpoint, GraphNode, NodeDefinition},
        identity::{
            ChannelId, EdgeId, GraphId, InstrumentId, NodeId, NoteId, PatchId, PatternId,
            PlacementId, ScriptStateId, TrackId,
        },
        mod_matrix::{ControlScriptNode, ModMatrixDefinition, ModMatrixSlot},
        script_bindings::{
            ScriptBinding, ScriptBindingTable, ScriptBindingTarget, ScriptModuleInstance,
            ScriptModuleSelector,
        },
        script_parameters::ScriptParameterState,
        scripts::{ScriptDefinition, ScriptDomain, ScriptSourceText},
        timeline::Placement,
        values::{BipolarAmount, LinearGain, ParameterKey, PortKey, Transpose},
    };

    // Start from the modulated bass source and add a second instrument:
    // Instrument 0 uses a hosted ModMatrix script reading external `lfo-1.out`.
    // Instrument 1 uses a standalone AudioMono script fed by TWO oscillators fanned-in to `in`.
    let base = captured_dsp_source(&source());
    let build_project = |include_second_osc: bool| {
        let mut data = base.document().candidate();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();

        // 1. Add a hosted ModMatrix script on instrument 0 reading external `lfo-1.out`.
        let hosted_id = batch.allocate::<NodeId>().unwrap();
        let hosted_state = batch.allocate::<ScriptStateId>().unwrap();
        let lfo0_id = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Lfo(_)))
            .unwrap()
            .id;
        let selector = ScriptModuleSelector::new(
            ParameterKey::try_from("lfo".to_owned()).unwrap(),
            ScriptModuleInstance::new(1),
            ParameterKey::try_from("out".to_owned()).unwrap(),
        )
        .unwrap();
        let hosted = ControlScriptNode::new(
            hosted_id,
            "Hosted mod script".to_owned(),
            ScriptDefinition::new(
                ScriptDomain::Control,
                ScriptSourceText::from("src lfo_sig = lfo-1.out\nout = lfo_sig * 0.75".to_owned()),
                hosted_state,
                ScriptParameterState::empty(),
                ScriptBindingTable::new(vec![ScriptBinding {
                    selector,
                    target: ScriptBindingTarget::Signal {
                        node: lfo0_id,
                        port: PortKey::try_from("out".to_owned()).unwrap(),
                    },
                }])
                .unwrap(),
            ),
        )
        .unwrap();
        let mmx0 = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
            .unwrap();
        let NodeDefinition::ModMatrix(def0) = &mmx0.definition else {
            unreachable!()
        };
        let mut slots0: Vec<ModMatrixSlot> = def0.slots().to_vec();
        slots0[0].amount = BipolarAmount::try_from(0.0).unwrap();
        slots0[0].script = Some(hosted);
        mmx0.definition = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(def0.grid_size(), slots0).unwrap(),
        ));

        // 2. Add a second instrument with freshly allocated IDs and a standalone AudioMono
        // script fed by two oscillators fanned-in into `script.in`.
        let inst1_id = batch.allocate::<InstrumentId>().unwrap();
        let patch1_id = batch.allocate::<PatchId>().unwrap();
        let channel1_id = batch.allocate::<ChannelId>().unwrap();
        let inserts1_id = batch.allocate::<GraphId>().unwrap();
        let graph1_id = batch.allocate::<GraphId>().unwrap();
        let osc1a_id = batch.allocate::<NodeId>().unwrap();
        let osc1b_id = batch.allocate::<NodeId>().unwrap();
        let env1_id = batch.allocate::<NodeId>().unwrap();
        let amp1_id = batch.allocate::<NodeId>().unwrap();
        let script1_id = batch.allocate::<NodeId>().unwrap();
        let script1_state = batch.allocate::<ScriptStateId>().unwrap();
        let e1 = batch.allocate::<EdgeId>().unwrap();
        let e2 = batch.allocate::<EdgeId>().unwrap();
        let e3 = batch.allocate::<EdgeId>().unwrap();
        let e4 = batch.allocate::<EdgeId>().unwrap();
        let track1_id = batch.allocate::<TrackId>().unwrap();
        let pattern1_id = batch.allocate::<PatternId>().unwrap();
        let placement1_id = batch.allocate::<PlacementId>().unwrap();
        let note1_id = batch.allocate::<NoteId>().unwrap();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();

        let mut osc_a = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find_map(|n| match &n.definition {
                NodeDefinition::Oscillator(o) => Some(o.clone()),
                _ => None,
            })
            .unwrap();
        let mut osc_b = osc_a.clone();
        // Second oscillator at +1 octave so summing both into `script.in` is clearly audible.
        osc_a.level = LinearGain::try_from(synth_core_v2::Gain::new(0.4).unwrap()).unwrap();
        osc_b.level = osc_a.level;
        osc_b.octave = Transpose::try_from(synth_core_v2::Semitones::new(12.0).unwrap()).unwrap();
        let env_def = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find_map(|n| match &n.definition {
                NodeDefinition::Envelope(e) => Some(e.clone()),
                _ => None,
            })
            .unwrap();
        let amp_def = data.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find_map(|n| match &n.definition {
                NodeDefinition::Amplifier(a) => Some(a.clone()),
                _ => None,
            })
            .unwrap();
        let script_def = ScriptDefinition::new(
            ScriptDomain::AudioMono,
            ScriptSourceText::from("out = in * 0.6".to_owned()),
            script1_state,
            ScriptParameterState::empty(),
            ScriptBindingTable::empty(),
        );

        let mut nodes1 = vec![
            GraphNode {
                id: osc1a_id,
                description: "Osc A".into(),
                definition: NodeDefinition::Oscillator(osc_a),
            },
            GraphNode {
                id: env1_id,
                description: "Env".into(),
                definition: NodeDefinition::Envelope(env_def),
            },
            GraphNode {
                id: script1_id,
                description: "Audio sum script".into(),
                definition: NodeDefinition::Script(script_def),
            },
            GraphNode {
                id: amp1_id,
                description: "Amp".into(),
                definition: NodeDefinition::Amplifier(amp_def),
            },
        ];
        let mut edges1 = vec![
            GraphEdge {
                id: e1,
                from: GraphEndpoint {
                    node: osc1a_id,
                    port: PortKey::try_from("out".to_owned()).unwrap(),
                },
                to: GraphEndpoint {
                    node: script1_id,
                    port: PortKey::try_from("in".to_owned()).unwrap(),
                },
            },
            GraphEdge {
                id: e3,
                from: GraphEndpoint {
                    node: script1_id,
                    port: PortKey::try_from("out".to_owned()).unwrap(),
                },
                to: GraphEndpoint {
                    node: amp1_id,
                    port: PortKey::try_from("in".to_owned()).unwrap(),
                },
            },
            GraphEdge {
                id: e4,
                from: GraphEndpoint {
                    node: env1_id,
                    port: PortKey::try_from("out".to_owned()).unwrap(),
                },
                to: GraphEndpoint {
                    node: amp1_id,
                    port: PortKey::try_from("cv".to_owned()).unwrap(),
                },
            },
        ];
        if include_second_osc {
            nodes1.push(GraphNode {
                id: osc1b_id,
                description: "Osc B".into(),
                definition: NodeDefinition::Oscillator(osc_b),
            });
            edges1.push(GraphEdge {
                id: e2,
                from: GraphEndpoint {
                    node: osc1b_id,
                    port: PortKey::try_from("out".to_owned()).unwrap(),
                },
                to: GraphEndpoint {
                    node: script1_id,
                    port: PortKey::try_from("in".to_owned()).unwrap(),
                },
            });
        }

        let mut inst1 = data.instruments[0].clone();
        inst1.id = inst1_id;
        inst1.name = "Script Fan-In Instrument".into();
        inst1.patch.id = patch1_id;
        inst1.channel.id = channel1_id;
        inst1.channel.inserts.id = inserts1_id;
        inst1.patch.graph.id = graph1_id;
        inst1.patch.graph.nodes = nodes1;
        inst1.patch.graph.edges = edges1;
        inst1.patch.graph.output = Some(GraphEndpoint {
            node: amp1_id,
            port: PortKey::try_from("out".to_owned()).unwrap(),
        });
        data.instruments.push(inst1);

        let mut pat1 = data.patterns[0].clone();
        pat1.id = pattern1_id;
        pat1.notes.truncate(1);
        pat1.notes[0].id = note1_id;
        pat1.note_order = vec![note1_id];
        data.patterns.push(pat1);

        let Track::Instrument(mut track1) = data.tracks[0].clone() else {
            unreachable!()
        };
        track1.id = track1_id;
        track1.instrument = Some(inst1_id);
        data.tracks.push(Track::Instrument(track1));

        let mut placement1 = data.placements[0].clone();
        let Placement::Pattern(ref mut pat_placement) = placement1 else {
            unreachable!()
        };
        pat_placement.id = placement1_id;
        pat_placement.track = track1_id;
        pat_placement.pattern = pattern1_id;
        data.placements.push(placement1);

        capture(data, base.assets().clone())
    };

    let one_osc = compile(&build_project(false), MixPolicy::FloatHeadroom);
    let two_osc = compile(&build_project(true), MixPolicy::FloatHeadroom);
    // Both instruments compiled into the multi-instrument project graph with both Scripts.
    let script_count = |p: &owned_patch::NativeProgram| {
        p.lowered_nodes()
            .iter()
            .filter(|n| {
                matches!(
                    n.kind(),
                    IrNodeKind::Script { .. } | IrNodeKind::AudioScript { .. }
                )
            })
            .count()
    };
    assert_eq!(script_count(&one_osc), 2);
    assert_eq!(script_count(&two_osc), 2);
    let out_one = render(&one_osc, 8192);
    let out_two = render(&two_osc, 8192);
    assert!(out_one.iter().all(|v| v.is_finite()));
    assert!(out_two.iter().all(|v| v.is_finite()));
    assert!(out_two.iter().any(|v| v.abs() > 0.05));
    // Adding the 2nd oscillator into `script.in` must NOT be silently dropped.
    different(&out_one, &out_two);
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
    assert_eq!(
        a.identity().matrix_position(),
        b.identity().matrix_position()
    );
    assert_ne!(a.identity().matrix_owner(), b.identity().matrix_owner());
    assert_ne!(a.ir().id(), b.ir().id());
    assert_eq!(a.ir().source_signal(), b.ir().source_signal());
    for route in program.modulations() {
        assert_eq!(
            route.identity().matrix_owner().unwrap().namespace(),
            CoreNamespace::from_bytes(
                *snapshot.document().data().allocation.namespace().as_bytes()
            )
        );
        assert!(
            route.identity().matrix_owner().unwrap().ordinal()
                > u64::try_from(program.authored().len()).unwrap()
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
