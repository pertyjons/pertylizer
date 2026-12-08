//! Actual saved five-node DSP source, independently decoded by real V1 setters.
use super::*;
use converted_sampler_graph::{DspSource, captured_dsp_source};
use synth_engine_v2::ir::IrNodeKind;

pub(super) fn source() -> DspSource {
    DspSource {
        pitch: MidiNote::A4,
        patch_settings: json!({}),
        instrument_mix: json!({}),
        global: json!({}),
        effect_order_limit:
            synth_v1_import::authoring::copy::legacy_modules::effects::LegacyEffectOrderCount::new(
                0,
            ),
        modules: json!([
            {"id":"osc-1","type":"oscillator","position":{"x":0.0,"y":0.0},"parameters":{"waveform":"sine","uni_phase":0.0,"level":0.5}},
            {"id":"env-1","type":"envelope","position":{"x":0.0,"y":0.0},"parameters":{"attack":0.0,"decay":0.0,"sustain":1.0,"release":0.0,"time_scale":1.0,"atk_curve":0.0,"dec_curve":0.0,"rel_curve":0.0,"vel_sens":0.0}},
            {"id":"amp-1","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}},
            {"id":"flt-1","type":"filter","position":{"x":0.0,"y":0.0},"parameters":{"cutoff":1200.0,"resonance":0.5}},
            {"id":"out-1","type":"stereo_output","position":{"x":0.0,"y":0.0},"parameters":{"master":0.75,"limit":false}}
        ]),
        connections: json!([
            {"from":["osc-1","out"],"to":["flt-1","in"]},
            {"from":["flt-1","out"],"to":["amp-1","in"]},
            {"from":["env-1","out"],"to":["amp-1","cv"]},
            {"from":["amp-1","out"],"to":["out-1","in"]}
        ]),
    }
}
fn audio(source: &DspSource) -> Vec<f32> {
    let snapshot = captured_dsp_source(source);
    let program = compile(&snapshot, MixPolicy::FloatHeadroom);
    render(&program, 8192)
}
#[test]
fn saved_native_oscillator_filter_output_keep_actual_parameters_identity_and_audio() {
    let source = source();
    let snapshot = captured_dsp_source(&source);
    let program = compile(&snapshot, MixPolicy::FloatHeadroom);
    let graph = &snapshot.document().data().instruments[0].patch.graph;
    assert_eq!(graph.nodes.len(), 5);
    assert_eq!(program.authored().len(), 5);
    for node in &graph.nodes {
        let lowered = program
            .lowered_nodes()
            .iter()
            .find(|n| n.id() == program.authored()[&node.id])
            .unwrap();
        assert_eq!(
            lowered.logical_identity(),
            Some(
                LogicalNodeIdentity::new(
                    CoreNamespace::from_bytes(
                        *snapshot.document().data().allocation.namespace().as_bytes()
                    ),
                    node.id.as_u64()
                )
                .unwrap()
            )
        );
        match &node.definition {
            synth_project_v2::graph::NodeDefinition::Oscillator(_) => assert!(
                matches!(lowered.kind(), IrNodeKind::Sine{frequency,amplitude} if frequency.as_f32()==440.0 && amplitude.as_f32()==0.5)
            ),
            synth_project_v2::graph::NodeDefinition::Filter(_) => assert!(
                matches!(lowered.kind(), IrNodeKind::Filter{cutoff,resonance} if cutoff.as_f32()==1200.0 && resonance.as_f32()==1.0)
            ),
            synth_project_v2::graph::NodeDefinition::StereoOutput(_) => assert!(
                matches!(lowered.kind(), IrNodeKind::VoiceOutput{master,limiting:synth_engine_v2::output::OutputLimiting::HardClamp,..} if master.as_f32()==0.75)
            ),
            _ => {}
        }
    }
    let base = render(&program, 8192);
    assert!(base.iter().any(|v| v.abs() > 0.01));
    assert!(
        program
            .dispositions()
            .contains(&owned_patch::Disposition::UnqualifiedWholePerformance)
    );
    for (index, key, value) in [
        (0, "waveform", json!("sawtooth")),
        (0, "level", json!(0.25)),
        (3, "cutoff", json!(200.0)),
        (3, "resonance", json!(0.8)),
        (4, "master", json!(0.25)),
        (4, "pan", json!(0.8)),
    ] {
        let mut changed = source.clone();
        changed.modules[index]["parameters"][key] = value;
        let changed = audio(&changed);
        assert!(
            base.iter().zip(changed).any(|(a, b)| (a - b).abs() > 1e-5),
            "{index}.{key} must reach audio"
        );
    }
    let mut static_filter = source.clone();
    static_filter.modules[3]["parameters"]["env_amt"] = json!(0.0);
    assert_eq!(audio(&static_filter), base);
    static_filter.modules[1]["parameters"]["sustain"] = json!(0.0);
    assert!(
        audio(&static_filter)[512..]
            .iter()
            .all(|sample| *sample == 0.0)
    );
    let mut muted = source.clone();
    muted.modules[4]["parameters"]["mute"] = json!(true);
    assert!(audio(&muted).iter().all(|v| *v == 0.0));
}

#[test]
fn saved_native_source_order_pitch_and_limiting_are_audible_or_invariant_as_declared() {
    let source = source();
    let base = audio(&source);
    let mut reordered = source.clone();
    reordered.modules.as_array_mut().unwrap().reverse();
    reordered.connections.as_array_mut().unwrap().reverse();
    assert_eq!(audio(&reordered), base);
    let mut pitched = source.clone();
    pitched.pitch = MidiNote::new(70).unwrap();
    let pitched_snapshot = captured_dsp_source(&pitched);
    assert_eq!(
        pitched_snapshot.document().data().tunings[0]
            .frequency_at(MidiNote::new(70).unwrap())
            .unwrap()
            .as_f32(),
        880.0
    );
    let octave = audio(&pitched);
    let crossings = |samples: &[f32]| {
        samples
            .as_chunks::<2>()
            .0
            .iter()
            .take(2000)
            .map(|f| f[0])
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count()
    };
    let a = crossings(&base);
    let b = crossings(&octave);
    assert!((18..=21).contains(&a));
    assert!((38..=41).contains(&b), "crossings {a} -> {b}");
    let mut loud = source.clone();
    loud.modules[0]["parameters"]["level"] = json!(2.0);
    loud.modules[4]["parameters"]["master"] = json!(1.0);
    let hard = audio(&loud);
    loud.modules[4]["parameters"]["limit"] = json!(true);
    let soft = audio(&loud);
    assert!(hard.iter().zip(soft).any(|(a, b)| (a - b).abs() > 1e-4));
}
#[test]
fn saved_native_unqualified_fields_refuse_by_actual_owner_before_program_publication() {
    for (index, key, value, field) in [
        (0, "frequency", json!(880.0), "frequency"),
        (0, "detune", json!(7.0), "detune"),
        (0, "octave", json!(12.0), "octave"),
        (0, "phase", json!(0.2), "phase"),
        (0, "pulse_width", json!(0.3), "pulse_width"),
        (0, "fm_mode", json!("linear"), "fm_mode"),
        (0, "fm_amt", json!(0.5), "fm_amount"),
        (0, "unison", json!(2), "unison_voices"),
        (0, "uni_detune", json!(12.0), "unison_detune"),
        (0, "uni_spread", json!(0.2), "unison_spread"),
        (0, "uni_phase", json!(0.1), "unison_phase_random"),
        (0, "x_mod", json!(0.5), "cross_mod_amount"),
        (0, "anti_alias", json!("raw"), "anti_alias"),
        (0, "glide_time", json!(0.1), "glide_time"),
        (0, "waveform", json!("square"), "waveform"),
        (3, "type", json!("highpass"), "mode"),
        (3, "key_track", json!(0.5), "key_tracking"),
        (3, "drive", json!(2.0), "drive"),
        (3, "cv_amt", json!(0.5), "cutoff_mod"),
        (3, "morph", json!(0.5), "morph"),
        (3, "model", json!("fluid"), "model"),
        (4, "dither", json!(true), "dither"),
    ] {
        let mut source = source();
        source.modules[index]["parameters"][key] = value;
        let snapshot = captured_dsp_source(&source);
        let before = serde_json::to_value(snapshot.document().data()).unwrap();
        let expected = match index {
            0 => snapshot.document().data().instruments[0]
                .patch
                .graph
                .nodes
                .iter()
                .find(|n| {
                    matches!(
                        n.definition,
                        synth_project_v2::graph::NodeDefinition::Oscillator(_)
                    )
                }),
            3 => snapshot.document().data().instruments[0]
                .patch
                .graph
                .nodes
                .iter()
                .find(|n| {
                    matches!(
                        n.definition,
                        synth_project_v2::graph::NodeDefinition::Filter(_)
                    )
                }),
            _ => snapshot.document().data().instruments[0]
                .patch
                .graph
                .nodes
                .iter()
                .find(|n| {
                    matches!(
                        n.definition,
                        synth_project_v2::graph::NodeDefinition::StereoOutput(_)
                    )
                }),
        }
        .unwrap()
        .id;
        assert!(
            matches!(owned_patch::compile(&snapshot,&requests(&snapshot),profile(),limits(),MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Unsupported{owner,field:actual}) if actual==field && owner==synth_project_v2::identity_table::EntityIdentity::of(expected)),
            "{index}.{key}"
        );
        assert_eq!(
            serde_json::to_value(snapshot.document().data()).unwrap(),
            before
        );
    }
}
#[test]
fn unsupported_phase_outlet_and_filter_control_inlet_are_refused() {
    for (index, side, port, field) in [
        (0, "from", "phase", "source port"),
        (0, "to", "cutoff_cv", "target port/domain"),
    ] {
        let mut source = source();
        source.connections[index][side][1] = json!(port);
        let snapshot = captured_dsp_source(&source);
        assert!(
            matches!(owned_patch::compile(&snapshot,&requests(&snapshot),profile(),limits(),MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Unsupported{field:actual,..}) if actual==field)
        );
    }
}

#[test]
fn sideband_matrix_routes_refuse_even_without_a_cable_but_disabled_routes_are_inert() {
    // This is a native candidate guard, not a claim about saved matrix import.
    let original = captured_dsp_source(&source());
    let mut data = original.document().candidate();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let id = mint::<NodeId>(&mut batch);
    let graph = &mut data.instruments[0].patch.graph;
    let osc = graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Oscillator(_)
            )
        })
        .unwrap()
        .id;
    let filter = graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Filter(_)
            )
        })
        .unwrap()
        .id;
    fn parameter<P: From<synth_project_v2::values::ParameterKey>>() -> P {
        P::from(synth_project_v2::values::ParameterKey::try_from("cutoff".to_owned()).unwrap())
    }
    let destination = synth_project_v2::mod_matrix::ModulationParameter {
        node: filter,
        parameter: parameter(),
    };
    let matrix = json!({"mod_matrix":{"grid_size":"Grid1x1","slots":(0..16).map(|position|json!({"position":position,"source":if position==0 { json!({"signal":{"node":osc,"port":"out"}}) } else { json!(null) },"destination":if position==0 { json!(destination) } else { json!(null) },"amount":0.5,"enabled":position==0,"script":null})).collect::<Vec<_>>()}});
    graph.nodes.push(GraphNode {
        id,
        description: "Sideband route".into(),
        definition: serde_json::from_value(matrix.clone()).unwrap(),
    });
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let active = capture(data.clone(), original.assets().clone());
    assert!(
        matches!(owned_patch::compile(&active,&requests(&active),profile(),limits(),MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Unsupported{owner,field:"modulation source kind"}) if owner==synth_project_v2::identity_table::EntityIdentity::of(id))
    );
    let mut disabled = matrix;
    disabled["mod_matrix"]["slots"][0]["enabled"] = json!(false);
    data.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|n| n.id == id)
        .unwrap()
        .definition = serde_json::from_value(disabled).unwrap();
    let disabled = capture(data, original.assets().clone());
    assert_eq!(
        render(&compile(&disabled, MixPolicy::FloatHeadroom), 8192),
        render(&compile(&original, MixPolicy::FloatHeadroom), 8192)
    );
}

#[test]
fn authored_output_is_a_terminal_and_cannot_masquerade_as_a_mono_source() {
    let mut source = source();
    source.connections = json!([
        {"from":["osc-1","out"],"to":["out-1","in"]},
        {"from":["out-1","out"],"to":["flt-1","in"]},
        {"from":["env-1","out"],"to":["amp-1","cv"]},
        {"from":["flt-1","out"],"to":["amp-1","in"]}
    ]);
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
            field: "terminating output source",
            ..
        })
    ));
}

#[test]
fn studio_connection_fixture_renders_after_connecting_the_free_filter_input() {
    use synth_project_v2::authoring::operations::{
        AtomicEdit, GraphConnection, GraphEdit, ProjectOperation,
    };
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../synth_project_v2/tests/fixtures/studio_connection.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let mut project = fixture["project"].clone();
        let nodes = project["instruments"][0]["patch"]["graph"]["nodes"]
            .as_array_mut()
            .unwrap();
        for (side, kind) in [("from", "source_type"), ("to", "target_type")] {
            let n = nodes
                .iter_mut()
                .find(|n| n["id"] == case[side]["node"])
                .unwrap();
            if side == "from"
                && let Some(definition) = case.get("source_definition")
            {
                n["definition"] = definition.clone();
            }
            assert!(n["definition"].get(case[kind].as_str().unwrap()).is_some());
        }
        let data = serde_json::from_value(project).unwrap();
        let assets = synth_project_v2::assets::CanonicalAssets::default();
        let mut core = super::application::service_from_candidate(data, assets);
        let original = core.read().snapshot().clone();
        let graph = &original.document().data().instruments[0].patch.graph;
        let connection = GraphConnection {
            graph: serde_json::from_value(case["graph"].clone()).unwrap(),
            from: serde_json::from_value(case["from"].clone()).unwrap(),
            to: serde_json::from_value(case["to"].clone()).unwrap(),
        };
        assert!(graph.edges.iter().all(|e| e.to != connection.to));
        let expected = original.revision().expected();
        let result = core
            .execute(
                expected,
                AtomicEdit::single(ProjectOperation::Graph(GraphEdit::Connect(connection))),
            )
            .unwrap();
        assert!(result.operation().diagnostics().is_empty());
        let read = core.read();
        let snapshot = read.snapshot();
        if let Some(reason) = case["compiler_reason"].as_str() {
            assert!(
                matches!(owned_patch::compile(snapshot,&requests(snapshot),profile(),limits(),MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Unsupported{field,..}) if field==reason),
                "{reason}"
            );
        } else {
            assert_eq!(case["outcome"], "rendered");
            let rendered = render(&compile(snapshot, MixPolicy::FloatHeadroom), 8192);
            assert!(rendered.iter().any(|v| v.abs() > 0.01));
        }
    }
}

#[test]
fn studio_audio_chain_renders_through_the_authored_filter_preset() {
    use synth_project_v2::{
        authoring::presentation::{filter, oscillator_preset},
        graph::NodeDefinition,
    };
    let original = captured_dsp_source(&source());
    let mut project = original.document().candidate();
    let mut filter_preset = filter::creation_preset().unwrap();
    let run = |project: &mut ProjectCandidate,
               filter: &synth_project_v2::native::FilterDefinition| {
        for node in &mut project.instruments[0].patch.graph.nodes {
            match &mut node.definition {
                NodeDefinition::Oscillator(value) => *value = oscillator_preset().unwrap(),
                NodeDefinition::Filter(value) => *value = filter.clone(),
                _ => (),
            }
        }
        let snapshot = capture(project.clone(), original.assets().clone());
        render(&compile(&snapshot, MixPolicy::FloatHeadroom), 8192)
    };
    let standard = run(&mut project, &filter_preset);
    assert!(standard.iter().any(|v| v.abs() > 0.01));
    filter_preset.cutoff = synth_core_v2::Hertz::new(80.).unwrap().try_into().unwrap();
    let low = run(&mut project, &filter_preset);
    let energy = |samples: &[f32]| samples.iter().map(|v| v * v).sum::<f32>();
    assert!(energy(&low) < energy(&standard) * 0.25);
}
