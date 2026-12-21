//! Sweep registered travel, closed choices, and bit-for-bit audio counterfactuals
//! in executable native graphs.
use super::*;
#[path = "../../../synth_project_v2/tests/support/native_configurations.rs"]
mod native_configurations;
use converted_sampler_graph::captured_dsp_source;
use std::collections::BTreeSet;
use synth_core::params::ModuleType;
use synth_project_v2::{
    authoring::{
        parameter_domains::{CatalogueStage, ParameterDomain, PlaybackClass, REGISTER, fields},
        parameter_fields::{FieldChange, ParameterOwner},
    },
    sampling::{
        SampleFrame, SampleFrameLength, SampleLoop, SampleMap, SampleRegion, SampleZone,
        SamplingData,
    },
};

fn baseline(variant: &str) -> Option<ProjectSnapshot> {
    let name = if variant == "wavetable_oscillator" {
        "wavetable_osc"
    } else {
        variant
    };
    let kind: ModuleType = serde_json::from_value(json!(name)).unwrap();
    use ModuleType::*;
    match kind {
        LevelMeter | Oscilloscope | SignalMonitor | SpectrumAnalyzer => None,
        Amplifier | Envelope | Oscillator | Filter | StereoOutput => {
            Some(captured_dsp_source(&native_dsp::source()))
        }
        ModMatrix | Lfo => Some(captured_dsp_source(&modulation_cases::source())),
        Sampler => Some(sampler_counterfactual_fixture().0),
        Chorus | Eq | Reverb | Limiter | Waveshaper | Phaser | Univibe | Flanger
        | EnsembleChorus | TransientShaper | CrossoverSplitter | FrequencyShifter
        | ModalResonator | BbdDelay | ReverseGateReverb | GranularFx | ShimmerReverb
        | Convolver | PhaseVocoder | SpectralBlur | Vocoder | MidSide | TiltEq | Distortion
        | Delay | Compressor => Some(effect_cases::effect_snapshot(kind)),
        _ => Some(voice_cases::voice_snapshot(kind, &json!({}))),
    }
}

fn values(domain: &ParameterDomain, current: &str) -> Vec<String> {
    let mut tokens = vec![current.to_owned()];
    if let (Some(low), Some(high)) = (domain.minimum, domain.maximum) {
        tokens.push(domain.display_token_to_native(&low.to_string()).unwrap());
        if domain.upper_exclusive {
            tokens.push(f32::from_bits(1.0_f32.to_bits() - 1).to_string());
        } else {
            tokens.push(domain.display_token_to_native(&high.to_string()).unwrap());
        }
    }
    for (value, _) in domain.choices().unwrap() {
        tokens.push(value.to_string());
    }
    if (domain.variant, domain.path) == ("lfo", "/rate") {
        tokens.extend(["0.125", "1000", "1000000000"].map(str::to_owned));
    }
    tokens
}

fn same_token(a: &str, b: &str) -> bool {
    let (a, b): (serde_json::Value, serde_json::Value) = (
        serde_json::from_str(a).unwrap(),
        serde_json::from_str(b).unwrap(),
    );
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

fn audio_differs(a: &[f32], b: &[f32]) -> bool {
    a.len() != b.len()
        || a.iter()
            .zip(b.iter())
            .any(|(lhs, rhs)| lhs.to_bits() != rhs.to_bits())
}

fn assert_named_refusal(variant: &str, path: &str, token: &str, err: &owned_patch::Fault) {
    assert!(
        err.is_named_parameter_refusal(),
        "expected named refusal for {variant}{path} {token}, got: {err}"
    );
}

fn apply_field(
    snapshot: &ProjectSnapshot,
    node_id: NodeId,
    path: &str,
    token: &str,
) -> ProjectSnapshot {
    let mut candidate = snapshot.document().candidate();
    let instrument = &mut candidate.instruments[0];
    let target = instrument
        .patch
        .graph
        .nodes
        .iter_mut()
        .chain(&mut instrument.channel.inserts.nodes)
        .chain(&mut candidate.master.effects.nodes)
        .find(|n| n.id == node_id)
        .unwrap();
    FieldChange::new(path, token)
        .unwrap()
        .apply(&mut target.definition)
        .unwrap_or_else(|err| panic!("FieldChange {path} = {token} failed: {err}"));
    capture(candidate, snapshot.assets().clone())
}

fn find_variant_node(snapshot: &ProjectSnapshot, variant: &str) -> GraphNode {
    let original = snapshot.document().data();
    original.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .chain(&original.instruments[0].channel.inserts.nodes)
        .chain(&original.master.effects.nodes)
        .find(|node| ParameterOwner::Native(&node.definition).variant().unwrap() == variant)
        .unwrap_or_else(|| panic!("missing {variant}"))
        .clone()
}

fn with_two_notes_for_glide(snapshot: &ProjectSnapshot) -> ProjectSnapshot {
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
    let env_id = data.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Envelope(_)
            )
        })
        .map(|n| n.id);
    let snap = capture(data, snapshot.assets().clone());
    if let Some(env_id) = env_id {
        apply_field(&snap, env_id, "/release", "0.0")
    } else {
        snap
    }
}

fn with_note_shape(
    snapshot: &ProjectSnapshot,
    pitch: Option<MidiNote>,
    duration_ticks: Option<u64>,
    velocity: Option<f32>,
) -> ProjectSnapshot {
    let mut data = snapshot.document().candidate();
    let note = &mut data.patterns[0].notes[0];
    if let Some(p) = pitch {
        note.pitch = p;
    }
    if let Some(ticks) = duration_ticks {
        note.duration = Some(TickSpan::new(ticks));
    }
    if let Some(vel) = velocity {
        note.velocity = NoteVelocity::new(vel.try_into().unwrap());
    }
    capture(data, snapshot.assets().clone())
}

fn sampler_counterfactual_fixture() -> (ProjectSnapshot, String, String) {
    let (mut data, mut assets) = fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();

    let frames = 2048_usize;
    let wave_a: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / frames as f32;
            (0.15 + 0.75 * t) * (i as f32 * 0.083).sin()
        })
        .collect();
    let wave_b: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / frames as f32;
            (0.85 - 0.6 * t) * (i as f32 * 0.191).cos()
        })
        .collect();
    let shape = PcmShape::new(
        SourceSampleRate::try_from(DeviceSampleRate::CD_QUALITY).unwrap(),
        SourceChannelCount::try_from(1).unwrap(),
        SourceFrameCount::try_from(frames as u64).unwrap(),
    );
    let pcm_a = assets
        .insert(CanonicalAsset::from_pcm(shape, &wave_a).unwrap())
        .unwrap();
    let pcm_b = assets
        .insert(CanonicalAsset::from_pcm(shape, &wave_b).unwrap())
        .unwrap();

    let sample_a = &data.sampling.samples()[0];
    let replacement_a = SampleAsset::new(
        sample_a.id(),
        sample_a.name().into(),
        sample_a.description().into(),
        pcm_a,
        sample_a.defaults(),
        sample_a.source().clone(),
    );
    let sample_b = SampleAsset::new(
        batch.allocate().unwrap(),
        "Second".into(),
        "Counterfactual sample".into(),
        pcm_b,
        sample_a.defaults(),
        sample_a.source().clone(),
    );
    let map_a = &data.sampling.maps()[0];
    let zone_a = map_a.zones()[0];
    let settings = zone_a.settings();
    let settings = SampleZoneSettings::new(
        settings.keys(),
        settings.velocities(),
        settings.root_key(),
        settings.fine_tune(),
        SampleRegion::new(SampleFrame::new(0), SampleFrame::new(frames as u64)).unwrap(),
        Some(SampleLoop::new(
            SampleRegion::new(SampleFrame::new(32), SampleFrame::new(128)).unwrap(),
            SampleFrameLength::new(0),
        )),
        settings.gain(),
    )
    .unwrap();
    let map_a_new = SampleMap::new(
        map_a.id(),
        map_a.name().into(),
        map_a.selection(),
        vec![SampleZone::new(zone_a.id(), replacement_a.id(), settings)],
    )
    .unwrap();
    let map_b_id = batch.allocate().unwrap();
    let map_b = SampleMap::new(
        map_b_id,
        "Second map".into(),
        map_a.selection(),
        vec![SampleZone::new(
            batch.allocate().unwrap(),
            sample_b.id(),
            settings,
        )],
    )
    .unwrap();
    let map_a_token = serde_json::to_string(&map_a_new.id()).unwrap();
    let map_b_token = serde_json::to_string(&map_b.id()).unwrap();

    data.sampling =
        SamplingData::new(vec![replacement_a, sample_b], vec![map_a_new, map_b]).unwrap();
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    // Non-root key (canonical_fixture maps adjacent keys to octaves around A4=69, so key 68
    // plays at 0.5x rate and crosses the 32..128 loop region before release), partial velocity,
    // short note + release tail so pitch_tracking, velocity_sensitivity, direction, play_mode
    // (including Loop), fine_tune, start_offset, and level all show.
    data.patterns[0].notes[0].pitch = MidiNote::new(68).unwrap();
    data.patterns[0].notes[0].duration = Some(TickSpan::new(16));
    data.patterns[0].notes[0].velocity = NoteVelocity::new(0.5_f32.try_into().unwrap());
    let env_id = data.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Envelope(_)
            )
        })
        .unwrap()
        .id;
    let snap = capture(data, assets);
    let snap = apply_field(&snap, env_id, "/release", "0.2");
    (snap, map_a_token, map_b_token)
}

fn mod_matrix_base_fixture() -> (ProjectSnapshot, NodeId, NodeId, NodeId, NodeId) {
    let mut source = native_dsp::source();
    source.modules.as_array_mut().unwrap().extend([
        json!({"id":"lfo-1","type":"lfo","position":{"x":3.0,"y":5.0},"parameters":{"waveform":"sine","rate":10.0,"depth":0.8,"phase":0.25}}),
        json!({"id":"lfo-2","type":"lfo","position":{"x":4.0,"y":5.0},"parameters":{"waveform":"triangle","rate":3.0,"depth":0.6,"phase":0.0}}),
        json!({"id":"mmx-1","type":"mod_matrix","position":{"x":7.0,"y":11.0},"parameters":{"grid_size":"1x1","slot_1_source":"lfo-1.out","slot_1_dest":"flt-1.cutoff","slot_1_amount":0.5,"slot_1_enabled":true}}),
    ]);
    let snap = captured_dsp_source(&source);
    let graph = &snap.document().data().instruments[0].patch.graph;
    let matrix = find_variant_node(&snap, "mod_matrix");
    let synth_project_v2::graph::NodeDefinition::ModMatrix(mm) = &matrix.definition else {
        panic!("expected mod_matrix");
    };
    let Some(synth_project_v2::mod_matrix::ModulationSource::Signal { node: lfo1_id, .. }) =
        mm.slots()[0].source
    else {
        panic!("expected signal source in slot 0");
    };
    let lfo2_id = graph
        .nodes
        .iter()
        .filter(|n| {
            matches!(
                n.definition,
                synth_project_v2::graph::NodeDefinition::Lfo(_)
            )
        })
        .map(|n| n.id)
        .find(|id| *id != lfo1_id)
        .unwrap();
    let flt_id = find_variant_node(&snap, "filter").id;
    let osc_id = find_variant_node(&snap, "oscillator").id;
    (snap, lfo1_id, lfo2_id, flt_id, osc_id)
}

fn mod_matrix_slot_fixture(
    base: &ProjectSnapshot,
    lfo1_id: NodeId,
    lfo2_id: NodeId,
    flt_id: NodeId,
    osc_id: NodeId,
    slot: usize,
) -> (ProjectSnapshot, String, String, String, String) {
    let source_a = serde_json::to_string(&synth_project_v2::mod_matrix::ModulationSource::Signal {
        node: lfo1_id,
        port: PortKey::try_from("out".to_owned()).unwrap(),
    })
    .unwrap();
    let source_b = serde_json::to_string(&synth_project_v2::mod_matrix::ModulationSource::Signal {
        node: lfo2_id,
        port: PortKey::try_from("out".to_owned()).unwrap(),
    })
    .unwrap();
    let dest_a = serde_json::to_string(&synth_project_v2::mod_matrix::ModulationParameter {
        node: flt_id,
        parameter: synth_project_v2::parameter_reference::ParameterSelector::Native(
            synth_project_v2::values::ParameterKey::try_from("cutoff".to_owned()).unwrap(),
        ),
    })
    .unwrap();
    let dest_b = serde_json::to_string(&synth_project_v2::mod_matrix::ModulationParameter {
        node: osc_id,
        parameter: synth_project_v2::parameter_reference::ParameterSelector::Native(
            synth_project_v2::values::ParameterKey::try_from("pitch".to_owned()).unwrap(),
        ),
    })
    .unwrap();
    let matrix_id = find_variant_node(base, "mod_matrix").id;
    let mut snap = base.clone();
    if slot != 0 {
        snap = apply_field(&snap, matrix_id, "/slots/0/enabled", "false");
        snap = apply_field(
            &snap,
            matrix_id,
            &format!("/slots/{slot}/source"),
            &source_a,
        );
        snap = apply_field(
            &snap,
            matrix_id,
            &format!("/slots/{slot}/destination"),
            &dest_a,
        );
        snap = apply_field(&snap, matrix_id, &format!("/slots/{slot}/amount"), "0.5");
        snap = apply_field(&snap, matrix_id, &format!("/slots/{slot}/enabled"), "true");
    }
    (snap, source_a, source_b, dest_a, dest_b)
}

struct CounterfactualCase {
    snapshot: ProjectSnapshot,
    frames: usize,
    referents: Option<(String, String)>,
    extra_tokens: Vec<String>,
}

struct VariantFixtures {
    base: ProjectSnapshot,
    node_id: NodeId,
    sampler: Option<(ProjectSnapshot, String, String)>,
    mod_matrix: Option<(ProjectSnapshot, NodeId, NodeId, NodeId, NodeId)>,
    sid_seq: Option<ProjectSnapshot>,
    sid_sync_ring: Option<ProjectSnapshot>,
    pitch_tracker_cv: Option<ProjectSnapshot>,
    beat_detector_shaped: Option<ProjectSnapshot>,
    kinetic_retrigger: Option<ProjectSnapshot>,
    random_gates_gate: Option<ProjectSnapshot>,
    turing_clocked: Option<ProjectSnapshot>,
    mechanical_noise_vel: Option<ProjectSnapshot>,
    osc_fm: Option<ProjectSnapshot>,
    osc_cross_mod: Option<ProjectSnapshot>,
    filter_cutoff_cv: Option<ProjectSnapshot>,
    amp_bipolar_cv: Option<ProjectSnapshot>,
}

impl VariantFixtures {
    fn new(variant: &str, base: ProjectSnapshot) -> Self {
        let node_id = find_variant_node(&base, variant).id;
        let sampler = (variant == "sampler").then(sampler_counterfactual_fixture);
        let mod_matrix = (variant == "mod_matrix").then(mod_matrix_base_fixture);
        let sid_seq = (variant == "sid_oscillator").then(|| {
            let mut snap = with_note_shape(&base, None, Some(960), None);
            snap = apply_field(&snap, node_id, "/track_pitch", "false");
            snap = apply_field(&snap, node_id, "/freq_reg", "8000");
            snap = apply_field(&snap, node_id, "/seq_len", "16");
            snap = apply_field(&snap, node_id, "/seq_rate", "1");
            snap = apply_field(&snap, node_id, "/seq_loop", "true");
            snap = apply_field(&snap, node_id, "/seq_freq_mask", "65535");
            for step in 0..16 {
                snap = apply_field(
                    &snap,
                    node_id,
                    &format!("/waveform_steps/{step}"),
                    if step % 2 == 0 { "1" } else { "2" },
                );
                snap = apply_field(
                    &snap,
                    node_id,
                    &format!("/frequency_steps/{step}"),
                    &format!("{}", 4000 + step * 500),
                );
            }
            snap
        });
        let sid_sync_ring = (variant == "sid_oscillator").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::SidOscillator.prefix());
            source.modules[0]["parameters"]["level"] = json!(1.0);
            source.modules.as_array_mut().unwrap().push(
                json!({"id":id,"type":"sid_oscillator","position":{"x":0.0,"y":0.0},"parameters":{"triangle":true,"sawtooth":false}}),
            );
            source.connections[0]["from"] = json!([id, "out"]);
            source.connections.as_array_mut().unwrap().extend([
                json!({"from":["osc-1","out"],"to":[id,"sync"]}),
                json!({"from":["osc-1","out"],"to":[id,"ring"]}),
            ]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        let pitch_tracker_cv = (variant == "pitch_tracker").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::PitchTracker.prefix());
            source.modules.as_array_mut().unwrap().extend([
                json!({"id":id,"type":"pitch_tracker","position":{"x":0.0,"y":0.0},"parameters":{"sensitivity":0.01,"min_freq":50.0,"max_freq":2000.0,"smoothing":0.3}}),
                json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
            ]);
            source.connections[3]["to"] = json!(["amp-2", "in"]);
            source.connections.as_array_mut().unwrap().extend([
                json!({"from":["osc-1","out"],"to":[id,"in"]}),
                json!({"from":[id,"pitch_cv"],"to":["amp-2","cv"]}),
                json!({"from":["amp-2","out"],"to":["out-1","in"]}),
            ]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        let beat_detector_shaped = (variant == "beat_detector").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::BeatDetector.prefix());
            source.modules[0]["parameters"]["level"] = json!(1.0);
            source.modules[1]["parameters"]["attack"] = json!(0.0);
            source.modules[1]["parameters"]["decay"] = json!(0.02);
            source.modules[1]["parameters"]["sustain"] = json!(0.0);
            source.modules.as_array_mut().unwrap().extend([
                json!({"id":id,"type":"beat_detector","position":{"x":0.0,"y":0.0},"parameters":{"sensitivity":0.9,"filter_freq":150.0,"hold_time":50.0}}),
                json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
            ]);
            source.connections[3]["to"] = json!(["amp-2", "in"]);
            source.connections.as_array_mut().unwrap().extend([
                json!({"from":["amp-1","out"],"to":[id,"in"]}),
                json!({"from":[id,"gate"],"to":["amp-2","cv"]}),
                json!({"from":["amp-2","out"],"to":["out-1","in"]}),
            ]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        let kinetic_retrigger = (variant == "kinetic_modulator").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::KineticModulator.prefix());
            let trig_id = format!("{}-2", ModuleType::KineticModulator.prefix());
            source.modules.as_array_mut().unwrap().extend([
                json!({"id":id,"type":"kinetic_modulator","position":{"x":0.0,"y":0.0},"parameters":{"duration":0.5,"retrigger":true}}),
                json!({"id":trig_id,"type":"kinetic_modulator","position":{"x":0.0,"y":0.0},"parameters":{"duration":0.01,"loop_mode":"loop"}}),
                json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
            ]);
            source.connections[3]["to"] = json!(["amp-2", "in"]);
            source.connections.as_array_mut().unwrap().extend([
                json!({"from":[trig_id,"out"],"to":[id,"trigger"]}),
                json!({"from":[id,"out"],"to":["amp-2","cv"]}),
                json!({"from":["amp-2","out"],"to":["out-1","in"]}),
            ]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        let random_gates_gate = (variant == "random_gates").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::RandomGates.prefix());
            source.modules.as_array_mut().unwrap().extend([
                json!({"id":id,"type":"random_gates","position":{"x":0.0,"y":0.0},"parameters":{"density":0.5,"burst":0.1,"gate_len":0.5,"seed":42}}),
                json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
            ]);
            source.connections[3]["to"] = json!(["amp-2", "in"]);
            source.connections.as_array_mut().unwrap().extend([
                json!({"from":[id,"gate"],"to":["amp-2","cv"]}),
                json!({"from":["amp-2","out"],"to":["out-1","in"]}),
            ]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        let turing_clocked = (variant == "turing_machine").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::TuringMachine.prefix());
            let clk_id = format!("{}-1", ModuleType::KineticModulator.prefix());
            source.modules.as_array_mut().unwrap().extend([
                json!({"id":id,"type":"turing_machine","position":{"x":0.0,"y":0.0},"parameters":{"mutation":0.5,"range":0.5,"length":16}}),
                json!({"id":clk_id,"type":"kinetic_modulator","position":{"x":0.0,"y":0.0},"parameters":{"duration":0.01,"loop_mode":"loop"}}),
                json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
            ]);
            source.connections[3]["to"] = json!(["amp-2", "in"]);
            source.connections.as_array_mut().unwrap().extend([
                json!({"from":[clk_id,"out"],"to":[id,"clock"]}),
                json!({"from":[id,"pitch"],"to":["amp-2","cv"]}),
                json!({"from":["amp-2","out"],"to":["out-1","in"]}),
            ]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        let mechanical_noise_vel = (variant == "mechanical_noise").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::MechanicalNoise.prefix());
            source.modules[0] = json!({"id":id,"type":"mechanical_noise","position":{"x":0.0,"y":0.0},"parameters":{}});
            source.connections[0]["from"] = json!([id, "out"]);
            with_note_shape(&captured_dsp_source(&source), None, Some(960), Some(0.5))
        });
        let osc_fm = (variant == "oscillator").then(|| {
            let mut source = native_dsp::source();
            source
                .connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from":["env-1","out"],"to":["osc-1","fm"]}));
            captured_dsp_source(&source)
        });
        let osc_cross_mod = (variant == "oscillator").then(|| {
            let mut source = native_dsp::source();
            source.modules.as_array_mut().unwrap().push(json!({
                "id": "osc-2",
                "type": "oscillator",
                "position": {"x": 0.0, "y": 0.0},
                "parameters": {"waveform": "sawtooth", "frequency": 220.0, "level": 1.0, "uni_phase": 0.0}
            }));
            source
                .connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from":["osc-2","out"],"to":["osc-1","cross_mod"]}));
            captured_dsp_source(&source)
        });
        let filter_cutoff_cv = (variant == "filter").then(|| {
            let mut source = native_dsp::source();
            source.modules[0]["parameters"]["waveform"] = json!("sawtooth");
            source.modules[3]["parameters"]["cutoff"] = json!(800.0);
            source
                .connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from":["env-1","out"],"to":["flt-1","cutoff_cv"]}));
            captured_dsp_source(&source)
        });
        let amp_bipolar_cv = (variant == "amplifier").then(|| {
            let mut source = native_dsp::source();
            let id = format!("{}-1", ModuleType::ChaoticOsc.prefix());
            source.modules.as_array_mut().unwrap().push(json!({
                "id": id,
                "type": "chaotic_osc",
                "position": {"x": 0.0, "y": 0.0},
                "parameters": {"rate": 20.0, "depth": 1.0}
            }));
            // Route chaotic bipolar control into amp-1.cv while keeping env-1 connected to filter.
            let conns = source.connections.as_array_mut().unwrap();
            for conn in conns.iter_mut() {
                if conn["to"] == json!(["amp-1", "cv"]) {
                    conn["from"] = json!([id, "out"]);
                }
            }
            conns.push(json!({"from":["env-1","out"],"to":["flt-1","cutoff_cv"]}));
            with_note_shape(&captured_dsp_source(&source), None, Some(960), None)
        });
        Self {
            base,
            node_id,
            sampler,
            mod_matrix,
            sid_seq,
            sid_sync_ring,
            pitch_tracker_cv,
            beat_detector_shaped,
            kinetic_retrigger,
            random_gates_gate,
            turing_clocked,
            mechanical_noise_vel,
            osc_fm,
            osc_cross_mod,
            filter_cutoff_cv,
            amp_bipolar_cv,
        }
    }

    fn case(&self, variant: &str, path: &str) -> CounterfactualCase {
        if let Some((snap, map_a, map_b)) = &self.sampler {
            return CounterfactualCase {
                snapshot: if path == "/direction" {
                    apply_field(snap, self.node_id, "/play_mode", r#""Loop""#)
                } else {
                    snap.clone()
                },
                frames: 4096,
                referents: (path == "/map").then(|| (map_a.clone(), map_b.clone())),
                extra_tokens: Vec::new(),
            };
        }
        if let Some((mm_base, lfo1, lfo2, flt, osc)) = &self.mod_matrix {
            if path == "/grid_size" {
                return CounterfactualCase {
                    snapshot: mm_base.clone(),
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                };
            }
            let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            let slot: usize = parts[1].parse().unwrap();
            let leaf = parts[2];
            let (snap, source_a, source_b, dest_a, dest_b) =
                mod_matrix_slot_fixture(mm_base, *lfo1, *lfo2, *flt, *osc, slot);
            let referents = match leaf {
                "source" => Some((source_a, source_b)),
                "destination" => Some((dest_a, dest_b)),
                _ => None,
            };
            return CounterfactualCase {
                snapshot: snap,
                frames: 2048,
                referents,
                extra_tokens: Vec::new(),
            };
        }

        let base = &self.base;
        let node_id = self.node_id;
        match (variant, path) {
            ("additive_osc", "/brightness") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/tilt", "0.1"),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("beat_detector", "/filter_freq" | "/hold_time") => CounterfactualCase {
                snapshot: self.beat_detector_shaped.clone().unwrap(),
                frames: 8192,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("amplifier", "/cv_bipolar") => CounterfactualCase {
                snapshot: self.amp_bipolar_cv.clone().unwrap(),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("compressor", "/attack") => {
                let osc_id = find_variant_node(base, "oscillator").id;
                let env_id = find_variant_node(base, "envelope").id;
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, osc_id, "/level", "1.0");
                snap = apply_field(&snap, env_id, "/attack", "0.02");
                snap = apply_field(&snap, env_id, "/sustain", "1.0");
                snap = apply_field(&snap, node_id, "/threshold", "-40.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 4096,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("compressor", "/sidechain_enabled" | "/sidechain_filter") => {
                let osc_id = find_variant_node(base, "oscillator").id;
                let mut snap = apply_field(base, osc_id, "/level", "1.0");
                snap = apply_field(&snap, node_id, "/threshold", "-40.0");
                let mut candidate = snap.document().candidate();
                let index = candidate
                    .master
                    .effects
                    .nodes
                    .iter()
                    .position(|node| node.id == node_id)
                    .unwrap();
                let compressor = candidate.master.effects.nodes.remove(index);
                candidate.editor.layouts.clear();
                candidate.master.effect_order.retain(|id| *id != node_id);
                let instance = &mut candidate.instruments[0];
                instance.channel.inserts.nodes.push(compressor);
                instance.channel.insert_order.push(node_id);
                instance.performance.sidechain = Some(synth_project_v2::document::AudioTap {
                    owner: synth_project_v2::document::AudioTapOwner::Channel(instance.channel.id),
                    position: synth_project_v2::document::TapPosition::PreEffects,
                });
                snap = capture(candidate, snap.assets().clone());
                if path == "/sidechain_filter" {
                    snap = apply_field(&snap, node_id, "/sidechain_enabled", "true");
                }
                CounterfactualCase {
                    snapshot: snap,
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("distortion", "/bit_depth") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/mode", "\"Bitcrush\""),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("drift_generator", "/depth" | "/smoothness") => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/rate", "5.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 32768,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("drift_generator", "/rate") => CounterfactualCase {
                snapshot: with_note_shape(base, None, Some(960), None),
                frames: 32768,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("envelope", _) => {
                let mut snap = with_note_shape(base, None, Some(120), Some(0.5));
                snap = apply_field(&snap, node_id, "/attack", "0.02");
                snap = apply_field(&snap, node_id, "/decay", "0.02");
                snap = apply_field(&snap, node_id, "/sustain", "0.5");
                snap = apply_field(&snap, node_id, "/release", "0.05");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 12288,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("euclidean", "/swing") => {
                // With step 0 no longer skipped, default `(16, 4)` puts its second pulse at step 4
                // (5th tick); enabling pulses on odd steps lets swing shift step 1 within the probe.
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/pulses", "16");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 24576,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("euclidean", _) => CounterfactualCase {
                snapshot: with_note_shape(base, None, Some(960), None),
                frames: 24576,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("frequency_shifter", "/mode") => {
                let mut snap = apply_field(base, node_id, "/shift", "200.0");
                let out_id = find_variant_node(base, "stereo_output").id;
                snap = apply_field(&snap, out_id, "/pan", "0.0");
                let mut data = snap.document().candidate();
                data.instruments[0].channel.mix.pan = serde_json::from_str("0.0").unwrap();
                snap = capture(data, snap.assets().clone());
                CounterfactualCase {
                    snapshot: snap,
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("granular_fx", "/buffer") => {
                // Cursor-relative lookback only depends on `buffer` once captured history exceeds
                // the minimum 0.5 s (22050-frame) ring length.
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/position", "0.5");
                snap = apply_field(&snap, node_id, "/pos_spread", "0.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 32768,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("granular_fx", "/freeze") => {
                // Initial `freeze: true` captures one full ring buffer before locking,
                // so probe past the 0.5 s (22050-frame) minimum buffer to observe frozen vs live capture.
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/buffer", "0.5");
                snap = apply_field(&snap, node_id, "/position", "0.0");
                snap = apply_field(&snap, node_id, "/pos_spread", "0.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 32768,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("granular_fx", _) => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/buffer", "0.5");
                snap = apply_field(&snap, node_id, "/position", "0.0");
                snap = apply_field(&snap, node_id, "/pos_spread", "0.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 8192,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("kinetic_modulator", "/loop_mode") => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/duration", "0.02");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 4096,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("kinetic_modulator", "/overshoot") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/curve", "\"BackOut\""),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("kinetic_modulator", "/retrigger") => CounterfactualCase {
                snapshot: self.kinetic_retrigger.clone().unwrap(),
                frames: 8192,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("math_oscillator", "/param_c") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/algorithm", "\"TanChaos\""),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("math_oscillator", "/frequency") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/algorithm", "\"KarplusStrong\""),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("mechanical_noise", "/vel_sens") => CounterfactualCase {
                snapshot: self.mechanical_noise_vel.clone().unwrap(),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("mid_side", "/mix") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/width", "0.0"),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("filter", "/morph") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/model", "\"Fluid\""),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("filter", "/cutoff_mod") => CounterfactualCase {
                snapshot: apply_field(
                    self.filter_cutoff_cv.as_ref().unwrap(),
                    node_id,
                    "/envelope_amount",
                    "0.5",
                ),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("filter", "/envelope_amount") => CounterfactualCase {
                snapshot: apply_field(
                    self.filter_cutoff_cv.as_ref().unwrap(),
                    node_id,
                    "/cutoff_mod",
                    "1.0",
                ),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("oscillator", "/anti_alias") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/waveform", "\"Sawtooth\""),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("oscillator", "/cross_mod_amount") => CounterfactualCase {
                snapshot: self.osc_cross_mod.clone().unwrap(),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("oscillator", "/fm_amount" | "/fm_mode") => CounterfactualCase {
                snapshot: self.osc_fm.clone().unwrap(),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("oscillator", "/phase") => CounterfactualCase {
                snapshot: base.clone(),
                frames: 2048,
                referents: None,
                extra_tokens: vec!["0.25".to_owned()],
            },
            ("oscillator", "/pulse_width") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/waveform", "\"Pulse\""),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("oscillator", "/unison_detune" | "/unison_spread") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/unison_voices", "3"),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("random_gates", _) => CounterfactualCase {
                snapshot: self.random_gates_gate.clone().unwrap(),
                frames: 24576,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("reverse_gate_reverb", "/gate_time" | "/mode") => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/window", "100.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 8192,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("reverse_gate_reverb", "/threshold") => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/window", "100.0");
                snap = apply_field(&snap, node_id, "/trigger", "\"Threshold\"");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 8192,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("ring_mod", "/key_track") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/carrier_freq", "220.0"),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("stereo_output", "/limiter_enabled") => {
                let osc_id = find_variant_node(base, "oscillator").id;
                let flt_id = find_variant_node(base, "filter").id;
                let mut snap = apply_field(base, osc_id, "/level", "2.0");
                snap = apply_field(&snap, flt_id, "/cutoff", "20000.0");
                snap = apply_field(&snap, node_id, "/level", "1.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("transient_shaper", "/mix" | "/sensitivity" | "/window") => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                snap = apply_field(&snap, node_id, "/attack", "12.0");
                snap = apply_field(&snap, node_id, "/sustain", "-6.0");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 4096,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("turing_machine", _) => CounterfactualCase {
                snapshot: self.turing_clocked.clone().unwrap(),
                frames: 12288,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("waveshaper", "/symmetry") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/curve", "\"Asymmetric\""),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("lfo", "/phase") => CounterfactualCase {
                snapshot: base.clone(),
                frames: 2048,
                referents: None,
                extra_tokens: vec!["0.25".to_owned()],
            },
            ("lfo", "/sync_division") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/tempo_sync", "true"),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("lfo", "/retrigger") => {
                let mut data = base.document().candidate();
                data.patterns[0].notes[0].start = synth_project_v2::notes::ClipTick::new(60);
                CounterfactualCase {
                    snapshot: capture(data, base.assets().clone()),
                    frames: 6144,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("pitch_tracker", "/sensitivity") => CounterfactualCase {
                snapshot: with_note_shape(base, None, Some(960), None),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("pitch_tracker", "/min_freq" | "/max_freq" | "/smoothing") => CounterfactualCase {
                snapshot: self.pitch_tracker_cv.clone().unwrap(),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("fof", "/unison_detune" | "/unison_spread") => {
                let mut source = native_dsp::source();
                let id = format!("{}-1", ModuleType::Fof.prefix());
                source.modules[0] = json!({"id":id,"type":"fof","position":{"x":0.0,"y":0.0},"parameters":{"unison_voices":0.25,"unison_detune":15.0,"unison_spread":0.7}});
                source.connections[0]["from"] = json!([id, "out_l"]);
                CounterfactualCase {
                    snapshot: captured_dsp_source(&source),
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("fof", "/vibrato_rate") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/vibrato_depth", "50.0"),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("voice_synth", "/unison_detune" | "/unison_spread") => {
                let mut source = native_dsp::source();
                let id = format!("{}-1", ModuleType::VoiceSynth.prefix());
                source.modules[0] = json!({"id":id,"type":"voice_synth","position":{"x":0.0,"y":0.0},"parameters":{"unison_voices":0.25,"unison_detune":15.0,"unison_spread":0.7}});
                source.connections[0]["from"] = json!([id, "out_l"]);
                CounterfactualCase {
                    snapshot: captured_dsp_source(&source),
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("voice_synth", "/vibrato_rate") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/vibrato_depth", "50.0"),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("sid_oscillator", "/pw_reg") => {
                let mut snap = apply_field(base, node_id, "/sawtooth", "false");
                snap = apply_field(&snap, node_id, "/pulse", "true");
                CounterfactualCase {
                    snapshot: snap,
                    frames: 2048,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("sid_oscillator", "/hard_sync" | "/ring_mod") => CounterfactualCase {
                snapshot: self.sid_sync_ring.clone().unwrap(),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("sid_oscillator", "/noise_seed") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/noise", "true"),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("sid_oscillator", "/freq_reg") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/track_pitch", "false"),
                frames: 2048,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("sid_oscillator", p)
                if p == "/seq_len"
                    || p == "/seq_rate"
                    || p == "/seq_loop"
                    || p == "/seq_freq_mask"
                    || p.starts_with("/waveform_steps/")
                    || p.starts_with("/frequency_steps/") =>
            {
                CounterfactualCase {
                    snapshot: self.sid_seq.clone().unwrap(),
                    frames: 16384,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("eq", _) => {
                let mut snapshot = base.clone();
                for field in ["/low_gain", "/mid_gain", "/high_gain"] {
                    snapshot = apply_field(&snapshot, node_id, field, "9");
                }
                CounterfactualCase {
                    snapshot,
                    frames: 4096,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("limiter", _) => {
                let snapshot = apply_field(base, node_id, "/ceiling", "-30");
                CounterfactualCase {
                    snapshot,
                    frames: 8192,
                    referents: None,
                    extra_tokens: vec![],
                }
            }
            (
                "bbd_delay"
                | "reverb"
                | "chorus"
                | "delay"
                | "shimmer_reverb"
                | "reverse_gate_reverb"
                | "phase_vocoder"
                | "spectral_blur"
                | "convolver"
                | "vocoder",
                _,
            ) => {
                let mut snap = with_note_shape(base, None, Some(960), None);
                if variant == "bbd_delay" {
                    snap = apply_field(&snap, node_id, "/time", "0.02");
                }
                if variant == "delay" {
                    snap = apply_field(&snap, node_id, "/time_left", "0.02");
                    snap = apply_field(&snap, node_id, "/time_right", "0.03");
                    if path == "/sync_division" {
                        snap = apply_field(&snap, node_id, "/tempo_sync", "true");
                    }
                }
                CounterfactualCase {
                    snapshot: snap,
                    frames: 16384,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            (_, "/glide_time") => CounterfactualCase {
                snapshot: with_two_notes_for_glide(base),
                frames: 16384,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("wavetable_oscillator", "/table") => CounterfactualCase {
                snapshot: apply_field(base, node_id, "/position", "0.37"),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
            ("mixer", _) => {
                let mut data = base.document().candidate();
                let edge = data.instruments[0]
                    .patch
                    .graph
                    .edges
                    .iter_mut()
                    .find(|e| e.to.node == node_id)
                    .unwrap();
                if let Some(index) = path.strip_prefix("/input_levels/") {
                    edge.to.port =
                        PortKey::try_from(format!("in{}", index.parse::<usize>().unwrap() + 1))
                            .unwrap();
                }
                let mut snapshot = capture(data, base.assets().clone());
                if path == "/limiter_enabled" {
                    snapshot = apply_field(&snapshot, node_id, "/master", "8.0");
                }
                CounterfactualCase {
                    snapshot,
                    frames: 4096,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("mseg", _) => {
                let mut snapshot = with_note_shape(base, None, Some(960), None);
                for (p, value) in [
                    ("/active_count", "16"),
                    ("/sustain_segment", "15"),
                    ("/loop_end", "3"),
                ] {
                    snapshot = apply_field(&snapshot, node_id, p, value);
                }
                for index in 0..16 {
                    snapshot = apply_field(
                        &snapshot,
                        node_id,
                        &format!("/segments/{index}/time"),
                        "0.002",
                    );
                    snapshot = apply_field(
                        &snapshot,
                        node_id,
                        &format!("/segments/{index}/level"),
                        if index % 2 == 0 { "0.8" } else { "0.2" },
                    );
                }
                if path.starts_with("/loop_") {
                    snapshot = apply_field(&snapshot, node_id, "/loop_enabled", "true");
                }
                CounterfactualCase {
                    snapshot,
                    frames: 8192,
                    referents: None,
                    extra_tokens: if path.ends_with("/time") {
                        vec!["0.005".to_owned()]
                    } else {
                        Vec::new()
                    },
                }
            }
            ("granular_osc", "/pan_spread") => {
                let mut source = native_dsp::source();
                let id = format!("{}-1", ModuleType::GranularOsc.prefix());
                source.modules[0] = json!({"id":id,"type":"granular_osc","position":{"x":0.0,"y":0.0},"parameters":{}});
                source.connections[0]["from"] = json!([id, "out"]);
                source.connections.as_array_mut().unwrap().extend([
                    json!({"from":[id,"out"],"to":["out-1","in_l"]}),
                    json!({"from":[id,"out"],"to":["out-1","in_r"]}),
                ]);
                let imported = captured_dsp_source(&source);
                let mut data = imported.document().candidate();
                for edge in &mut data.instruments[0].patch.graph.edges {
                    let output = match edge.to.port.as_str() {
                        "in_l" => "out_l",
                        "in_r" => "out_r",
                        _ => continue,
                    };
                    edge.from.port = PortKey::try_from(output.to_owned()).unwrap();
                }
                CounterfactualCase {
                    snapshot: capture(data, imported.assets().clone()),
                    frames: 8192,
                    referents: None,
                    extra_tokens: Vec::new(),
                }
            }
            ("granular_osc", _) => CounterfactualCase {
                snapshot: with_note_shape(base, None, Some(960), None),
                frames: 8192,
                referents: None,
                extra_tokens: Vec::new(),
            },
            _ => CounterfactualCase {
                snapshot: with_note_shape(base, None, Some(960), None),
                frames: 4096,
                referents: None,
                extra_tokens: Vec::new(),
            },
        }
    }
}

#[test]
fn registered_fields_reach_the_owned_patch_renderer_or_have_an_explicit_refusal() {
    let variants: BTreeSet<_> = REGISTER.iter().map(|domain| domain.variant).collect();
    let tested: Vec<_> = REGISTER
        .iter()
        .filter(|d| d.probe_refusals.is_some())
        .collect();
    let tested_variants: BTreeSet<_> = tested.iter().map(|d| d.variant).collect();
    assert_eq!((tested.len(), tested_variants.len()), (548, 69));
    assert_eq!(
        (
            REGISTER.len() - tested.len(),
            variants.len() - tested_variants.len()
        ),
        (10, 4)
    );
    assert_eq!(
        tested
            .iter()
            .filter(|d| d.probe_refusals.is_some_and(|v| !v.is_empty()))
            .count(),
        0
    );

    let mut played_count = 0_usize;
    let mut reference_count = 0_usize;
    let mut refused_count = 0_usize;
    let mut inert_count = 0_usize;
    let mut presentation_count = 0_usize;
    let mut observation_count = 0_usize;
    let mut failures = Vec::new();

    for variant in variants {
        let Some(base) = baseline(variant) else {
            let (_, config) = native_configurations::cases()
                .into_iter()
                .find(|(name, _)| *name == variant)
                .unwrap();
            let node = GraphNode {
                id: 1.try_into().unwrap(),
                description: String::new(),
                definition: serde_json::from_str(&json!({variant:config}).to_string()).unwrap(),
            };
            let is_observer = matches!(
                variant,
                "oscilloscope" | "signal_monitor" | "spectrum_analyzer" | "level_meter"
            );
            if is_observer {
                assert!(
                    !owned_patch::refuses_unavailable_parameter_routes(&node),
                    "{variant} observer must compile as a passive tap node"
                );
            } else {
                assert!(
                    owned_patch::refuses_unavailable_parameter_routes(&node),
                    "{variant} needs an executable fixture"
                );
            }
            let modulation = captured_dsp_source(&modulation_cases::source());
            let mut candidate = modulation.document().candidate();
            let source = candidate.instruments[0]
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
                .unwrap();
            source.definition = node.definition;
            let snapshot = capture(candidate, modulation.assets().clone());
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
                        field: "modulation source kind",
                        ..
                    })
                ),
                "{variant} needs a modulation fixture"
            );
            for field in fields(variant) {
                assert!(
                    field.probe_refusals.is_none()
                        && field.playback_route.starts_with("Unavailable"),
                    "{variant}{} unavailable contract",
                    field.path
                );
                if is_observer {
                    assert_eq!(field.playback_class, PlaybackClass::Observation);
                    observation_count += 1;
                } else {
                    assert_eq!(field.playback_class, PlaybackClass::Refused);
                    refused_count += 1;
                }
            }
            continue;
        };

        let node = find_variant_node(&base, variant);
        let encoded: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&node.definition).unwrap()).unwrap();
        let variant_fixtures = VariantFixtures::new(variant, base.clone());
        for domain in fields(variant) {
            // Part 1: exact refusal & finiteness sweep on the baseline fixture.
            let current = encoded[variant].pointer(domain.path).unwrap().to_string();
            let mut refusals = Vec::new();
            for token in values(domain, &current) {
                let snap = apply_field(&base, node.id, domain.path, &token);
                let result = owned_patch::compile(
                    &snap,
                    &requests(&snap),
                    profile(),
                    limits(),
                    MixPolicy::FloatHeadroom,
                );
                match result {
                    Ok(program) => assert!(
                        render(&program, 256).iter().all(|value| value.is_finite()),
                        "{variant}{} {token}",
                        domain.path
                    ),
                    Err(err) => {
                        assert_named_refusal(variant, domain.path, &token, &err);
                        assert!(
                            domain.probe_refusals.unwrap().contains(&token.as_str()),
                            "unexpected refusal for {variant}{} {token}: {err}",
                            domain.path
                        );
                        if !refusals.contains(&token) {
                            refusals.push(token);
                        }
                    }
                }
            }
            assert_eq!(
                refusals,
                domain.probe_refusals.unwrap(),
                "{variant}{}",
                domain.path
            );

            // Part 2: classification-specific audio counterfactual.
            match domain.playback_class {
                PlaybackClass::Played => {
                    played_count += 1;
                    let case = variant_fixtures.case(variant, domain.path);
                    let cf_node_id = find_variant_node(&case.snapshot, variant).id;
                    let default_token = domain.default_value.unwrap_or_else(|| {
                        panic!("played field {variant}{} missing default", domain.path)
                    });
                    let default_snap =
                        apply_field(&case.snapshot, cf_node_id, domain.path, default_token);
                    let default_prog = owned_patch::compile(
                        &default_snap,
                        &requests(&default_snap),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom,
                    )
                    .unwrap_or_else(|err| {
                        panic!("default compile failed for {variant}{}: {err}", domain.path)
                    });
                    let render_case = |program: &owned_patch::NativeProgram| {
                        if variant == "audio_input" {
                            let input = vec![0.25; case.frames * 2];
                            crate::owned_patch_cases::render_partitioned_input(
                                program,
                                case.frames,
                                profile(),
                                &[37, 64, 256],
                                Some(&input),
                            )
                        } else {
                            render(program, case.frames)
                        }
                    };
                    let base_audio = render_case(&default_prog);
                    assert!(
                        base_audio.iter().all(|v| v.is_finite()),
                        "nonfinite base audio for {variant}{}",
                        domain.path
                    );

                    let choices: Vec<String> = domain
                        .choices()
                        .unwrap()
                        .into_iter()
                        .map(|(v, _)| v.to_string())
                        .collect();
                    let has_choices = !choices.is_empty();
                    let mut candidates = values(domain, default_token);
                    candidates.extend(case.extra_tokens);
                    let mut changed = false;
                    let mut accepted_alts = 0_usize;
                    let mut unchanged_choices = Vec::new();
                    let mut seen = BTreeSet::new();
                    for token in candidates {
                        if same_token(&token, default_token) || !seen.insert(token.clone()) {
                            continue;
                        }
                        // For `vocoder/order`, the register default `0.5` and the interior
                        // choice representative `14.5 / 28.0` (`0.51785713`) both select
                        // LPC order 18 (`4 + floor(x * 28)`).
                        let same_discrete_choice = (variant, domain.path) == ("vocoder", "/order")
                            && same_token(&token, "0.51785713");
                        let is_choice_token =
                            !same_discrete_choice && choices.iter().any(|c| same_token(c, &token));
                        let alt_snap = apply_field(&case.snapshot, cf_node_id, domain.path, &token);
                        match owned_patch::compile(
                            &alt_snap,
                            &requests(&alt_snap),
                            profile(),
                            limits(),
                            MixPolicy::FloatHeadroom,
                        ) {
                            Ok(prog) => {
                                accepted_alts += 1;
                                let alt_audio = render_case(&prog);
                                assert!(
                                    alt_audio.iter().all(|v| v.is_finite()),
                                    "nonfinite alt audio for {variant}{} {token}",
                                    domain.path
                                );
                                if (variant, domain.path) == ("granular_osc", "/pan_spread") {
                                    assert!(
                                        alt_audio
                                            .as_chunks::<2>()
                                            .0
                                            .iter()
                                            .any(|frame| frame[0] != frame[1]),
                                        "spread must separate the stereo channels"
                                    );
                                    assert!(
                                        base_audio.as_chunks::<2>().0.iter().all(|frame| (frame
                                            [0]
                                            - frame[1])
                                            .abs()
                                            <= 2.0 * f32::EPSILON),
                                        "centered grains must agree"
                                    );
                                }
                                if audio_differs(&base_audio, &alt_audio) {
                                    changed = true;
                                    if !has_choices {
                                        break;
                                    }
                                } else if is_choice_token {
                                    unchanged_choices.push(token);
                                }
                            }
                            Err(err) => {
                                assert_named_refusal(variant, domain.path, &token, &err);
                                assert!(
                                    domain.probe_refusals.unwrap().contains(&token.as_str()),
                                    "unexpected counterfactual refusal for {variant}{} {token}: {err}",
                                    domain.path
                                );
                            }
                        }
                    }
                    if accepted_alts == 0 {
                        failures.push(format!(
                            "{variant}{}: classified Played but zero non-default tokens accepted",
                            domain.path
                        ));
                    } else if !changed {
                        failures.push(format!(
                            "{variant}{}: classified Played but no accepted token changed audio",
                            domain.path
                        ));
                    } else if !unchanged_choices.is_empty() {
                        failures.push(format!(
                            "{variant}{}: accepted choice(s) unchanged relative to default {default_token}: {}",
                            domain.path,
                            unchanged_choices.join(", ")
                        ));
                    }
                }
                PlaybackClass::Reference => {
                    reference_count += 1;
                    let case = variant_fixtures.case(variant, domain.path);
                    let cf_node_id = find_variant_node(&case.snapshot, variant).id;
                    let (ref_a, ref_b) = case.referents.unwrap_or_else(|| {
                        panic!("reference field {variant}{} missing referents", domain.path)
                    });
                    let snap_a = apply_field(&case.snapshot, cf_node_id, domain.path, &ref_a);
                    let snap_b = apply_field(&case.snapshot, cf_node_id, domain.path, &ref_b);
                    let prog_a = owned_patch::compile(
                        &snap_a,
                        &requests(&snap_a),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom,
                    )
                    .unwrap_or_else(|err| {
                        panic!(
                            "referent A compile failed for {variant}{}: {err}",
                            domain.path
                        )
                    });
                    let prog_b = owned_patch::compile(
                        &snap_b,
                        &requests(&snap_b),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom,
                    )
                    .unwrap_or_else(|err| {
                        panic!(
                            "referent B compile failed for {variant}{}: {err}",
                            domain.path
                        )
                    });
                    let audio_a = render(&prog_a, case.frames);
                    let audio_b = render(&prog_b, case.frames);
                    assert!(audio_a.iter().all(|v| v.is_finite()));
                    assert!(audio_b.iter().all(|v| v.is_finite()));
                    if !audio_differs(&audio_a, &audio_b) {
                        failures.push(format!(
                            "{variant}{}: reference switch did not change audio",
                            domain.path
                        ));
                    }
                }
                PlaybackClass::Refused => {
                    refused_count += 1;
                    let default_token = domain.default_value.unwrap();
                    let default_snap = apply_field(&base, node.id, domain.path, default_token);
                    let default_prog = owned_patch::compile(
                        &default_snap,
                        &requests(&default_snap),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom,
                    )
                    .unwrap_or_else(|err| {
                        panic!(
                            "refused-field default compile failed for {variant}{}: {err}",
                            domain.path
                        )
                    });
                    assert!(render(&default_prog, 256).iter().all(|v| v.is_finite()));
                    let mut accepted_alts = 0_usize;
                    let mut refused_alts = 0_usize;
                    for token in values(domain, default_token) {
                        if same_token(&token, default_token) {
                            continue;
                        }
                        let alt_snap = apply_field(&base, node.id, domain.path, &token);
                        match owned_patch::compile(
                            &alt_snap,
                            &requests(&alt_snap),
                            profile(),
                            limits(),
                            MixPolicy::FloatHeadroom,
                        ) {
                            Ok(_) => accepted_alts += 1,
                            Err(err) => {
                                assert_named_refusal(variant, domain.path, &token, &err);
                                refused_alts += 1;
                            }
                        }
                    }
                    if accepted_alts > 0 {
                        failures.push(format!(
                            "{variant}{}: classified Refused but accepted {accepted_alts} non-default token(s)",
                            domain.path
                        ));
                    }
                    if refused_alts == 0 {
                        failures.push(format!(
                            "{variant}{}: classified Refused but probed zero refused alternatives",
                            domain.path
                        ));
                    }
                }
                PlaybackClass::DeclaredInert { stage } => {
                    inert_count += 1;
                    assert!(!stage.label().is_empty());
                    let case = variant_fixtures.case(variant, domain.path);
                    let cf_node_id = find_variant_node(&case.snapshot, variant).id;
                    let default_token = domain.default_value.unwrap();
                    let default_snap =
                        apply_field(&case.snapshot, cf_node_id, domain.path, default_token);
                    let default_prog = owned_patch::compile(
                        &default_snap,
                        &requests(&default_snap),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom,
                    )
                    .unwrap();
                    let base_audio = render(&default_prog, case.frames);
                    assert!(base_audio.iter().all(|v| v.is_finite()));
                    assert!(
                        base_audio.iter().any(|&s| s != 0.0),
                        "declared-inert fixture for {variant}{} must produce non-silent audio",
                        domain.path
                    );

                    let mut accepted_alts = 0_usize;
                    for token in values(domain, default_token) {
                        if same_token(&token, default_token) {
                            continue;
                        }
                        let alt_snap = apply_field(&case.snapshot, cf_node_id, domain.path, &token);
                        match owned_patch::compile(
                            &alt_snap,
                            &requests(&alt_snap),
                            profile(),
                            limits(),
                            MixPolicy::FloatHeadroom,
                        ) {
                            Ok(prog) => {
                                accepted_alts += 1;
                                let alt_audio = render(&prog, case.frames);
                                assert!(alt_audio.iter().all(|v| v.is_finite()));
                                if audio_differs(&base_audio, &alt_audio) {
                                    failures.push(format!(
                                        "{variant}{}: declared inert until {} but token {token} changed audio",
                                        domain.path,
                                        stage.label()
                                    ));
                                }
                            }
                            Err(err) => {
                                assert_named_refusal(variant, domain.path, &token, &err);
                                assert!(
                                    domain.probe_refusals.unwrap().contains(&token.as_str()),
                                    "unexpected counterfactual refusal for declared-inert {variant}{} {token}: {err}",
                                    domain.path
                                );
                            }
                        }
                    }
                    if accepted_alts == 0 {
                        failures.push(format!(
                            "{variant}{}: declared inert but zero non-default tokens accepted",
                            domain.path
                        ));
                    }
                }
                PlaybackClass::Presentation => {
                    presentation_count += 1;
                    let case = variant_fixtures.case(variant, domain.path);
                    let cf_node_id = find_variant_node(&case.snapshot, variant).id;
                    let default_token = domain.default_value.unwrap();
                    let default_snap =
                        apply_field(&case.snapshot, cf_node_id, domain.path, default_token);
                    let default_prog = owned_patch::compile(
                        &default_snap,
                        &requests(&default_snap),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom,
                    )
                    .unwrap();
                    let base_audio = render(&default_prog, case.frames);
                    assert!(base_audio.iter().all(|v| v.is_finite()));
                    assert!(
                        base_audio.iter().any(|&s| s != 0.0),
                        "presentation fixture for {variant}{} must produce non-silent audio",
                        domain.path
                    );

                    let mut accepted_alts = 0_usize;
                    for token in values(domain, default_token) {
                        if same_token(&token, default_token) {
                            continue;
                        }
                        let alt_snap = apply_field(&case.snapshot, cf_node_id, domain.path, &token);
                        let prog = owned_patch::compile(
                            &alt_snap,
                            &requests(&alt_snap),
                            profile(),
                            limits(),
                            MixPolicy::FloatHeadroom,
                        )
                        .unwrap();
                        accepted_alts += 1;
                        let alt_audio = render(&prog, case.frames);
                        assert!(alt_audio.iter().all(|v| v.is_finite()));
                        if audio_differs(&base_audio, &alt_audio) {
                            failures.push(format!(
                                "{variant}{}: presentation field changed audio for {token}",
                                domain.path
                            ));
                        }
                    }
                    assert!(accepted_alts > 0);
                }
                PlaybackClass::Observation => {
                    panic!(
                        "observation field {variant}{} should not have an executable baseline",
                        domain.path
                    );
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "counterfactual probe failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!(
        (
            played_count,
            reference_count,
            refused_count,
            inert_count,
            presentation_count,
            observation_count,
        ),
        (514, 33, 0, 0, 1, 10)
    );
    assert_eq!(
        played_count
            + reference_count
            + refused_count
            + inert_count
            + presentation_count
            + observation_count,
        REGISTER.len()
    );
    assert_eq!(
        REGISTER
            .iter()
            .filter(|d| matches!(
                d.playback_class,
                PlaybackClass::DeclaredInert {
                    stage: CatalogueStage::Stage11
                }
            ))
            .count(),
        0
    );
}

#[test]
fn pitch_tracker_confidence_normalization_opens_gate_across_default_sensitivity_and_closes_at_unity()
 {
    // V2 fixes V1's missing `sqrt(2 * N)` Goertzel normalization factor (A3.3):
    // a pure sinusoid now reaches `confidence ~ 1.0` instead of V1's ~0.125 cap,
    // opening the gate cleanly at default `sensitivity = 0.5` and closing only at `1.0`.
    let base = with_note_shape(
        &baseline("pitch_tracker").unwrap(),
        Some(MidiNote::A4),
        Some(960),
        None,
    );
    let node_id = find_variant_node(&base, "pitch_tracker").id;

    let render_at = |pitch: MidiNote, sensitivity: &str| {
        let pitched = with_note_shape(&base, Some(pitch), Some(960), None);
        let snap = apply_field(&pitched, node_id, "/sensitivity", sensitivity);
        let prog = owned_patch::compile(
            &snap,
            &requests(&snap),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap();
        render(&prog, 8192)
    };

    // The retained fixture tuning maps adjacent keys to octaves anchored at A4 (69):
    // 67 -> 110 Hz, 68 -> 220 Hz, 69 -> 440 Hz, 70 -> 880 Hz (all within [50, 2000] Hz).
    for pitch in [
        MidiNote::new(67).unwrap(),
        MidiNote::new(68).unwrap(),
        MidiNote::A4,
        MidiNote::new(70).unwrap(),
    ] {
        for open in ["0.0", "0.05", "0.15", "0.2", "0.5"] {
            let gated = render_at(pitch, open);
            assert!(
                gated.iter().any(|&s| s != 0.0),
                "pitch {pitch:?}: sensitivity {open} should open pitch tracker gate on a pure tone"
            );
        }

        let closed = render_at(pitch, "1.0");
        assert!(
            closed.iter().all(|&s| s == 0.0),
            "pitch {pitch:?}: sensitivity 1.0 must keep gate closed (`confidence <= 1.0`)"
        );
    }
}
