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
            synth_project_v2::graph::NodeDefinition::Oscillator(_) => assert!(matches!(
                lowered.kind(),
                IrNodeKind::Oscillator { settings }
                    if settings.waveform == synth_engine_v2::voice::OscillatorWaveform::Sine
                        && settings.frequency.as_f32() == 440.0
                        && settings.level.as_f32() == 0.5
            )),
            synth_project_v2::graph::NodeDefinition::Filter(_) => assert!(matches!(
                lowered.kind(),
                IrNodeKind::MultimodeFilter { settings }
                    if settings.cutoff.as_f32() == 1200.0
                        && settings.resonance.as_f32() == 0.5
                        && settings.mode == synth_engine_v2::voice::FilterMode::Lowpass
                        && settings.model == synth_engine_v2::voice::FilterModel::Standard
            )),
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
fn native_oscillator_and_instrument_glide_render_with_override_precedence() {
    let with_two_notes = |snapshot: &ProjectSnapshot| {
        let mut data = snapshot.document().candidate();
        let template = data.patterns[0].notes[0].clone();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();

        let mut first = template.clone();
        first.id = batch.allocate().unwrap();
        first.start = synth_project_v2::notes::ClipTick::new(0);
        first.duration = Some(TickSpan::new(60));
        first.pitch = MidiNote::new(60).unwrap();

        let mut second = template;
        second.id = batch.allocate().unwrap();
        second.start = synth_project_v2::notes::ClipTick::new(80);
        second.duration = Some(TickSpan::new(400));
        second.pitch = MidiNote::new(72).unwrap();

        data.patterns[0].notes = vec![first, second];
        data.patterns[0].note_order = data.patterns[0].notes.iter().map(|n| n.id).collect();
        data.editor.note_lanes.clear();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();
        capture(data, snapshot.assets().clone())
    };
    let glide = |s: f32| {
        synth_project_v2::values::GlideTime::try_from(synth_core_v2::Seconds::new(s).unwrap())
            .unwrap()
    };

    let base_snap = with_two_notes(&captured_dsp_source(&source()));
    let dry = render(&compile(&base_snap, MixPolicy::FloatHeadroom), 16384);

    // 1. Per-oscillator glide_time = 0.1 compiles and glides audibly on Note 2.
    let mut osc_glide_source = source();
    osc_glide_source.modules[0]["parameters"]["glide_time"] = json!(0.1);
    let osc_glide_snap = with_two_notes(&captured_dsp_source(&osc_glide_source));
    let osc_glide_audio = render(&compile(&osc_glide_snap, MixPolicy::FloatHeadroom), 16384);
    assert!(osc_glide_audio.iter().all(|v| v.is_finite()));
    assert!(
        dry.iter()
            .zip(&osc_glide_audio)
            .any(|(a, b)| (a - b).abs() > 1e-3),
        "per-oscillator glide_time must alter Note 2 transition audio"
    );

    // 2. Project default_glide = 0.1 is inherited by oscillator with glide_time = 0.0 bit-identically.
    let mut default_glide_doc = base_snap.document().candidate();
    default_glide_doc.default_glide = glide(0.1);
    let default_glide_snap = capture(default_glide_doc, base_snap.assets().clone());
    let default_glide_audio = render(
        &compile(&default_glide_snap, MixPolicy::FloatHeadroom),
        16384,
    );
    assert_eq!(
        default_glide_audio, osc_glide_audio,
        "oscillator glide_time == 0 must inherit instrument default_glide bit-identically"
    );

    // 3. Instrument glide_override = Some(0.0) overrides non-zero default_glide back to dry.
    let mut override_zero_doc = default_glide_snap.document().candidate();
    override_zero_doc.instruments[0].performance.glide_override = Some(glide(0.0));
    let override_zero_snap = capture(override_zero_doc, base_snap.assets().clone());
    let override_zero_audio = render(
        &compile(&override_zero_snap, MixPolicy::FloatHeadroom),
        16384,
    );
    assert_eq!(
        override_zero_audio, dry,
        "instrument glide_override = Some(0.0) must override default_glide"
    );

    // 4. Positive per-oscillator glide_time overrides a different instrument glide.
    let mut osc_override_doc = osc_glide_snap.document().candidate();
    osc_override_doc.default_glide = glide(0.4);
    let osc_override_snap = capture(osc_override_doc, osc_glide_snap.assets().clone());
    let osc_override_audio = render(
        &compile(&osc_override_snap, MixPolicy::FloatHeadroom),
        16384,
    );
    assert_eq!(
        osc_override_audio, osc_glide_audio,
        "positive per-oscillator glide_time must override instrument glide"
    );
}

#[test]
fn saved_native_unqualified_fields_refuse_by_actual_owner_before_program_publication() {
    // Native V2 accepts unison_voices >= 8 in the document schema, while the owned-patch
    // compiler refuses counts above 7 by owner and field name ("unison_voices").
    let base = captured_dsp_source(&source());
    let mut candidate = base.document().candidate();
    let osc_node = candidate.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Oscillator(_)
            )
        })
        .unwrap();
    let osc_id = osc_node.id;
    synth_project_v2::authoring::parameter_fields::FieldChange::new("/unison_voices", "8")
        .unwrap()
        .apply(&mut osc_node.definition)
        .unwrap();
    let snapshot = capture(candidate, base.assets().clone());
    assert!(
        matches!(
            owned_patch::compile(
                &snapshot,
                &requests(&snapshot),
                profile(),
                limits(),
                MixPolicy::FloatHeadroom
            ),
            Err(owned_patch::Fault::Unsupported {
                owner,
                field: "unison_voices"
            }) if owner == synth_project_v2::identity_table::EntityIdentity::of(osc_id)
        ),
        "native oscillator unison_voices = 8 must refuse by owner and field name"
    );
}
#[test]
fn amplifier_stereo_inlets_and_outlets_render_and_mixed_inlets_or_pan_cv_refuse() {
    // Stage 5: `out_l` and `out_r` carry constant-power panned left/right outputs.
    let mut stereo_out = source();
    stereo_out.modules[2]["parameters"]["pan"] = json!(0.6);
    stereo_out.connections[3] = json!({"from":["amp-1","out_l"],"to":["out-1","in_l"]});
    stereo_out
        .connections
        .as_array_mut()
        .unwrap()
        .push(json!({"from":["amp-1","out_r"],"to":["out-1","in_r"]}));
    let snapshot = captured_dsp_source(&stereo_out);
    let rendered = render(&compile(&snapshot, MixPolicy::FloatHeadroom), 2048);
    let left_energy: f32 = rendered
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[0] * f[0])
        .sum();
    let right_energy: f32 = rendered
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[1] * f[1])
        .sum();
    assert!(
        right_energy > left_energy * 2.0,
        "positive pan on amp out_l/out_r must favor right: L={left_energy} R={right_energy}"
    );

    // Stereo amplifier inlets (`in_l`/`in_r`) now compile and preserve stereo separation,
    // while `pan_cv` remains refused by port/domain.
    {
        let mut stereo_src = source();
        stereo_src.connections[1]["to"][1] = json!("in_l");
        stereo_src.connections[3] = json!({"from":["amp-1","out_l"],"to":["out-1","in_l"]});
        stereo_src
            .connections
            .as_array_mut()
            .unwrap()
            .push(json!({"from":["amp-1","out_r"],"to":["out-1","in_r"]}));
        let snapshot = captured_dsp_source(&stereo_src);
        let program = owned_patch::compile(
            &snapshot,
            &requests(&snapshot),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .expect("stereo in_l amplifier routing must compile");
        let rendered = render(&program, 2048);
        let l_energy: f32 = rendered
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0] * f[0])
            .sum();
        let r_energy: f32 = rendered
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[1] * f[1])
            .sum();
        assert!(
            l_energy > 1e-4 && r_energy == 0.0,
            "in_l only must feed left channel only: L={l_energy} R={r_energy}"
        );
    }
    // Mixing mono `in` and stereo `in_l` on the same Amplifier MUST refuse rather than
    // silently dropping `in`.
    {
        let mut mixed_amp = source();
        mixed_amp
            .connections
            .as_array_mut()
            .unwrap()
            .push(json!({"from":["flt-1","out"],"to":["amp-1","in_l"]}));
        let snapshot = captured_dsp_source(&mixed_amp);
        assert!(matches!(
            owned_patch::compile(
                &snapshot,
                &requests(&snapshot),
                profile(),
                limits(),
                MixPolicy::FloatHeadroom
            ),
            Err(owned_patch::Fault::Unsupported {
                field: "mixed mono and stereo amplifier inputs",
                ..
            })
        ));
    }
    {
        let mut src = source();
        src.connections[2]["to"][1] = json!("pan_cv");
        let snapshot = captured_dsp_source(&src);
        assert!(
            matches!(
                owned_patch::compile(
                    &snapshot,
                    &requests(&snapshot),
                    profile(),
                    limits(),
                    MixPolicy::FloatHeadroom
                ),
                Err(owned_patch::Fault::Unsupported {
                    field: "target port/domain",
                    ..
                })
            ),
            "2.pan_cv"
        );
    }
}

#[test]
fn native_filter_modes_models_key_tracking_drive_morph_and_cv_render_distinctly() {
    // Rich sawtooth source so every filter mode, model, morph, drive, key_tracking,
    // resonance > 0.99, cutoff_cv, and res_cv change produces a clear audio difference.
    let mut base = source();
    base.modules[0]["parameters"]["waveform"] = json!("sawtooth");
    base.modules[3]["parameters"]["cutoff"] = json!(800.0);
    base.modules[3]["parameters"]["resonance"] = json!(0.4);
    let base_audio = audio(&base);
    assert!(base_audio.iter().all(|s| s.is_finite()));

    // All non-default modes differ from Lowpass.
    for mode in [
        "highpass",
        "bandpass",
        "notch",
        "peak",
        "low_shelf",
        "high_shelf",
    ] {
        let mut s = base.clone();
        s.modules[3]["parameters"]["type"] = json!(mode);
        let rendered = audio(&s);
        assert!(rendered.iter().all(|v| v.is_finite()), "mode={mode}");
        assert_ne!(base_audio, rendered, "filter mode {mode} must alter audio");
    }

    // All non-default models differ from Standard, and Fluid morph sweeps response.
    for model in ["fluid", "screamer", "acid", "karlsen"] {
        let mut s = base.clone();
        s.modules[3]["parameters"]["model"] = json!(model);
        let rendered = audio(&s);
        assert!(rendered.iter().all(|v| v.is_finite()), "model={model}");
        assert_ne!(
            base_audio, rendered,
            "filter model {model} must alter audio"
        );
    }
    let mut fluid_lo = base.clone();
    fluid_lo.modules[3]["parameters"]["model"] = json!("fluid");
    fluid_lo.modules[3]["parameters"]["morph"] = json!(0.0);
    let mut fluid_hi = fluid_lo.clone();
    fluid_hi.modules[3]["parameters"]["morph"] = json!(0.67);
    assert_ne!(
        audio(&fluid_lo),
        audio(&fluid_hi),
        "Fluid morph must alter audio"
    );

    // Resonance > 0.99 (1.0) compiles, stays finite, and differs from 0.99.
    let mut res_99 = base.clone();
    res_99.modules[3]["parameters"]["resonance"] = json!(0.99);
    let mut res_100 = base.clone();
    res_100.modules[3]["parameters"]["resonance"] = json!(1.0);
    let r99 = audio(&res_99);
    let r100 = audio(&res_100);
    assert!(r100.iter().all(|v| v.is_finite()));
    assert_ne!(r99, r100, "resonance 1.0 must differ from 0.99");

    // Key tracking (source plays A4 = 69 != C4 = 60) and drive alter audio.
    let mut kt = base.clone();
    kt.modules[3]["parameters"]["key_track"] = json!(1.0);
    assert_ne!(base_audio, audio(&kt), "key_tracking must alter audio");

    let mut drv = base.clone();
    drv.modules[3]["parameters"]["drive"] = json!(3.0);
    assert_ne!(base_audio, audio(&drv), "drive must alter audio");

    // Direct cutoff_cv (with env_amt and cv_amt) and res_cv cables compile and alter audio.
    let mut cv_src = base.clone();
    cv_src.modules[3]["parameters"]["env_amt"] = json!(0.5);
    cv_src.modules[3]["parameters"]["cv_amt"] = json!(1.0);
    let unpatched = audio(&cv_src);
    cv_src
        .connections
        .as_array_mut()
        .unwrap()
        .push(json!({"from": ["env-1", "out"], "to": ["flt-1", "cutoff_cv"]}));
    let cutoff_cv_pos = audio(&cv_src);
    assert_ne!(unpatched, cutoff_cv_pos, "cutoff_cv cable must alter audio");

    let mut cv_neg = cv_src.clone();
    cv_neg.modules[3]["parameters"]["cv_amt"] = json!(-1.0);
    assert_ne!(
        cutoff_cv_pos,
        audio(&cv_neg),
        "cutoff_mod polarity must alter audio"
    );

    let mut res_cv_src = base.clone();
    res_cv_src
        .connections
        .as_array_mut()
        .unwrap()
        .push(json!({"from": ["env-1", "out"], "to": ["flt-1", "res_cv"]}));
    assert_ne!(
        base_audio,
        audio(&res_cv_src),
        "res_cv cable must alter audio"
    );
}

#[test]
fn native_oscillator_phase_sync_audio_fm_and_stereo_unison_render_distinctly() {
    // Hard sync via phase outlet: master osc-2.phase -> slave osc-1.sync.
    let mut sync_source = source();
    sync_source.modules[0]["parameters"]["waveform"] = json!("sawtooth");
    sync_source.modules[0]["parameters"]["frequency"] = json!(660.0);
    sync_source.modules.as_array_mut().unwrap().push(json!({
        "id": "osc-2",
        "type": "oscillator",
        "position": {"x": 0.0, "y": 0.0},
        "parameters": {"waveform": "sawtooth", "frequency": 220.0, "level": 1.0, "uni_phase": 0.0}
    }));
    let free = audio(&sync_source);
    sync_source
        .connections
        .as_array_mut()
        .unwrap()
        .push(json!({"from": ["osc-2", "phase"], "to": ["osc-1", "sync"]}));
    let synced = audio(&sync_source);
    assert!(synced.iter().all(|s| s.is_finite()));
    assert_ne!(free, synced, "hard sync from osc-2.phase must alter audio");

    // Audio-rate FM, PM, PWM, and cross-mod: osc-2.out -> osc-1.{fm, pm, pwm, cross_mod}.
    for (port, extra_param) in [
        ("fm", None),
        ("pm", None),
        ("pwm", Some(("waveform", json!("pulse")))),
        ("cross_mod", Some(("x_mod", json!(0.8)))),
    ] {
        let mut mod_source = source();
        if let Some((key, val)) = extra_param {
            mod_source.modules[0]["parameters"][key] = val;
        }
        mod_source.modules.as_array_mut().unwrap().push(json!({
            "id": "osc-2",
            "type": "oscillator",
            "position": {"x": 0.0, "y": 0.0},
            "parameters": {"waveform": "sine", "frequency": 110.0, "level": 1.0, "uni_phase": 0.0}
        }));
        let dry = audio(&mod_source);
        mod_source
            .connections
            .as_array_mut()
            .unwrap()
            .push(json!({"from": ["osc-2", "out"], "to": ["osc-1", port]}));
        let wet = audio(&mod_source);
        assert!(wet.iter().all(|s| s.is_finite()), "{port}");
        assert_ne!(
            dry, wet,
            "audio-rate {port} from osc-2.out must alter audio"
        );
    }

    // Stereo unison outputs out_l and out_r carry distinct left/right channels.
    let mut stereo_source = source();
    stereo_source.modules[0]["parameters"]["waveform"] = json!("sawtooth");
    stereo_source.modules[0]["parameters"]["unison"] = json!(5);
    stereo_source.modules[0]["parameters"]["uni_detune"] = json!(30.0);
    stereo_source.modules[0]["parameters"]["uni_spread"] = json!(1.0);
    stereo_source.modules.as_array_mut().unwrap().push(json!({
        "id": "amp-2",
        "type": "amplifier",
        "position": {"x": 0.0, "y": 0.0},
        "parameters": {}
    }));
    stereo_source.connections = json!([
        {"from": ["osc-1", "out_l"], "to": ["amp-1", "in"]},
        {"from": ["env-1", "out"], "to": ["amp-1", "cv"]},
        {"from": ["amp-1", "out"], "to": ["out-1", "in_l"]},
        {"from": ["osc-1", "out_r"], "to": ["amp-2", "in"]},
        {"from": ["env-1", "out"], "to": ["amp-2", "cv"]},
        {"from": ["amp-2", "out"], "to": ["out-1", "in_r"]}
    ]);
    let stereo = audio(&stereo_source);
    assert!(stereo.iter().all(|s| s.is_finite()));
    assert!(
        stereo
            .as_chunks::<2>()
            .0
            .iter()
            .any(|frame| (frame[0] - frame[1]).abs() > 1e-4),
        "stereo unison out_l/out_r must diverge when spread = 1.0"
    );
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
            let compiled = compile(snapshot, MixPolicy::FloatHeadroom);
            let rendered = render(&compiled, 8192);
            if case["source_type"] == "oscillator" {
                assert!(rendered.iter().any(|v| v.abs() > 0.01));
            } else {
                // Case 2 replaces node 42 (the oscillator) with an LFO wired to `filter.cutoff_cv`,
                // leaving `filter.in` unpatched. Verify the LFO lowered and patched `cutoff_cv`.
                let from_id: synth_project_v2::identity::NodeId =
                    serde_json::from_value(case["from"]["node"].clone()).unwrap();
                let to_id: synth_project_v2::identity::NodeId =
                    serde_json::from_value(case["to"]["node"].clone()).unwrap();
                let from_core = *compiled.authored().get(&from_id).expect("lfo node lowered");
                let to_core = *compiled
                    .authored()
                    .get(&to_id)
                    .expect("filter node lowered");
                assert!(compiled.lowered_nodes().iter().any(|node| {
                    node.id() == from_core
                        && matches!(node.kind(), synth_engine_v2::ir::IrNodeKind::Lfo { .. })
                }));
                assert!(compiled.lowered_nodes().iter().any(|node| {
                    node.id() == to_core
                        && matches!(
                            node.kind(),
                            synth_engine_v2::ir::IrNodeKind::MultimodeFilter { .. }
                                | synth_engine_v2::ir::IrNodeKind::Filter { .. }
                        )
                }));
                assert!(compiled.plan().ops().iter().any(|op| {
                    matches!(
                        op,
                        synth_engine_v2::plan::PlanOp::Node(step)
                            if matches!(
                                compiled.plan().prepared_nodes().get(step.prepared().index()),
                                Some(
                                    synth_engine_v2::node::kernels::PreparedNode::MultimodeFilter(_)
                                        | synth_engine_v2::node::kernels::PreparedNode::Filter { .. }
                                )
                            ) && step.inputs().get(1).copied().flatten().is_some()
                    )
                }));
                assert!(rendered.iter().all(|v| v.is_finite()));
            }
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

#[test]
fn saved_native_envelope_curves_and_time_scale_shape_rendered_audio() {
    let mut base = source();
    base.modules[1]["parameters"]["attack"] = json!(0.02);
    base.modules[1]["parameters"]["decay"] = json!(0.02);
    base.modules[1]["parameters"]["sustain"] = json!(0.4);
    base.modules[1]["parameters"]["release"] = json!(0.04);
    let render_env = |src: &DspSource| {
        let snapshot = captured_dsp_source(src);
        render(&compile(&snapshot, MixPolicy::FloatHeadroom), 12_288)
    };
    let linear = render_env(&base);
    assert!(linear.iter().any(|v| v.abs() > 0.01));

    for (key, value) in [
        ("atk_curve", json!(0.8)),
        ("dec_curve", json!(-0.8)),
        ("rel_curve", json!(0.8)),
        ("time_scale", json!(2.0)),
    ] {
        let mut shaped = base.clone();
        shaped.modules[1]["parameters"][key] = value;
        let out = render_env(&shaped);
        assert!(
            out.iter().all(|v| v.is_finite()),
            "{key} produced non-finite output"
        );
        assert!(
            linear
                .iter()
                .zip(out.iter())
                .any(|(a, b)| (a - b).abs() > 1e-4),
            "envelope {key} did not alter rendered audio"
        );
    }
}

#[test]
fn saved_native_amplifier_level_bipolar_cv_and_output_dither_alter_rendered_audio() {
    let base = source();
    let render_src = |src: &DspSource| {
        let snapshot = captured_dsp_source(src);
        render(&compile(&snapshot, MixPolicy::FloatHeadroom), 4096)
    };
    let baseline = render_src(&base);
    assert!(baseline.iter().any(|v| v.abs() > 0.01));

    // Amplifier level scales output cleanly (0.5 -> half amplitude).
    let mut half_level = base.clone();
    half_level.modules[2]["parameters"]["level"] = json!(0.5);
    let half_out = render_src(&half_level);
    assert!(half_out.iter().all(|v| v.is_finite()));
    let ratio = baseline
        .iter()
        .zip(half_out.iter())
        .find(|(a, _)| a.abs() > 0.1)
        .map(|(a, b)| b / a)
        .unwrap();
    assert!(
        (ratio - 0.5).abs() < 1e-4,
        "expected 0.5x gain, got {ratio}"
    );

    // StereoOutput dither quantizes onto the 24-bit grid and alters bits without NaN.
    let mut dithered_src = base.clone();
    dithered_src.modules[0]["parameters"]["level"] = json!(0.01);
    let clean_low = render_src(&dithered_src);
    dithered_src.modules[4]["parameters"]["dither"] = json!(true);
    let dithered = render_src(&dithered_src);
    assert!(dithered.iter().all(|v| v.is_finite()));
    assert!(
        clean_low
            .iter()
            .zip(dithered.iter())
            .any(|(a, b)| a.to_bits() != b.to_bits()),
        "stereo_output.dither did not alter rendered samples"
    );

    // Amplifier cv_bipolar passes negative CV through instead of clamping to 0.
    let mut bipolar_src = base;
    let chaos_id = format!("{}-1", synth_core::params::ModuleType::ChaoticOsc.prefix());
    bipolar_src.modules.as_array_mut().unwrap().push(json!({
        "id": chaos_id,
        "type": "chaotic_osc",
        "position": {"x": 0.0, "y": 0.0},
        "parameters": {"rate": 20.0, "depth": 1.0}
    }));
    let conns = bipolar_src.connections.as_array_mut().unwrap();
    for conn in conns.iter_mut() {
        if conn["to"] == json!(["amp-1", "cv"]) {
            conn["from"] = json!([chaos_id, "out"]);
        }
    }
    conns.push(json!({"from":["env-1","out"],"to":["flt-1","cutoff_cv"]}));
    let unipolar_out = render_src(&bipolar_src);
    bipolar_src.modules[2]["parameters"]["cv_bipolar"] = json!(true);
    let bipolar_out = render_src(&bipolar_src);
    assert!(bipolar_out.iter().all(|v| v.is_finite()));
    assert!(
        unipolar_out
            .iter()
            .zip(bipolar_out.iter())
            .any(|(a, b)| (a - b).abs() > 1e-4),
        "amplifier.cv_bipolar did not alter rendered audio under bipolar CV"
    );
}

#[test]
fn control_mixer_modulates_filter_and_refuses_mixed_audio_and_control_inputs() {
    let mut base = source();
    base.modules[0]["parameters"]["waveform"] = json!("sawtooth");
    base.modules[3]["parameters"]["cutoff"] = json!(500.0);
    let base_snap = captured_dsp_source(&base);
    let baseline = render(
        &owned_patch::compile(
            &base_snap,
            &requests(&base_snap),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap(),
        2048,
    );

    // Add env-2 + lfo-1 -> mix-1 (control-domain Mixer) -> flt-1.cutoff_cv!
    let mut modulated = base.clone();
    modulated.modules.as_array_mut().unwrap().extend([
        json!({
            "id": "env-2",
            "type": "envelope",
            "position": {"x": 0.0, "y": 0.0},
            "parameters": {"attack": 0.001, "decay": 0.2, "sustain": 0.8, "release": 0.1}
        }),
        json!({
            "id": "lfo-1",
            "type": "lfo",
            "position": {"x": 0.0, "y": 0.0},
            "parameters": {"waveform": "sine", "rate": 6.0, "depth": 0.5}
        }),
        json!({
            "id": "mix-1",
            "type": "mixer",
            "position": {"x": 0.0, "y": 0.0},
            "parameters": {"master": 1.0, "input_1": 0.9, "input_2": 0.4}
        }),
    ]);
    modulated.connections.as_array_mut().unwrap().extend([
        json!({"from": ["env-2", "out"], "to": ["mix-1", "in1"]}),
        json!({"from": ["lfo-1", "out"], "to": ["mix-1", "in2"]}),
        json!({"from": ["mix-1", "out"], "to": ["flt-1", "cutoff_cv"]}),
    ]);
    let mod_snap = captured_dsp_source(&modulated);
    let mod_out = render(
        &owned_patch::compile(
            &mod_snap,
            &requests(&mod_snap),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .expect("control-domain Mixer feeding filter cutoff_cv must compile"),
        2048,
    );
    assert!(
        baseline
            .iter()
            .zip(mod_out.iter())
            .any(|(a, b)| (a - b).abs() > 1e-3),
        "control-domain Mixer must audibly modulate filter cutoff"
    );

    // Mixing Audio (`osc-1.out`) and Control (`env-2.out`) into the same Mixer MUST refuse!
    let mut mixed = modulated.clone();
    mixed
        .connections
        .as_array_mut()
        .unwrap()
        .push(json!({"from": ["osc-1", "out"], "to": ["mix-1", "in3"]}));
    let mixed_snap = captured_dsp_source(&mixed);
    assert!(
        matches!(
            owned_patch::compile(
                &mixed_snap,
                &requests(&mixed_snap),
                profile(),
                limits(),
                MixPolicy::FloatHeadroom,
            ),
            Err(owned_patch::Fault::Unsupported {
                field: "target port/domain",
                ..
            })
        ),
        "mixed Audio+Control inputs on one Mixer must refuse cleanly"
    );

    // Chained control mixers (`env-2 + lfo-1 -> mix-1 -> mix-2 -> flt-1.cutoff_cv`) compile
    // and modulate the filter cleanly in polynomial time!
    let mut chained = modulated;
    chained.modules.as_array_mut().unwrap().push(json!({
        "id": "mix-2",
        "type": "mixer",
        "position": {"x": 0.0, "y": 0.0},
        "parameters": {"master": 1.0, "input_1": 1.0}
    }));
    let conns = chained.connections.as_array_mut().unwrap();
    conns.retain(|c| c["to"] != json!(["flt-1", "cutoff_cv"]));
    conns.push(json!({"from": ["mix-1", "out"], "to": ["mix-2", "in1"]}));
    conns.push(json!({"from": ["mix-2", "out"], "to": ["flt-1", "cutoff_cv"]}));
    let chained_snap = captured_dsp_source(&chained);
    let chained_out = render(
        &owned_patch::compile(
            &chained_snap,
            &requests(&chained_snap),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .expect("chained control-domain Mixers must compile"),
        2048,
    );
    assert!(
        baseline
            .iter()
            .zip(chained_out.iter())
            .any(|(a, b)| (a - b).abs() > 1e-3),
        "chained control-domain Mixers must audibly modulate filter cutoff"
    );
}
