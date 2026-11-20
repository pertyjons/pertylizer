//! Qualify real V1 import, compiled voice routing and allocation-free kernels.
use super::*;
use converted_sampler_graph::{captured_dsp_source, loaded_voice};
use synth_core::{
    AudioBuffer, InputPorts, ModuleType, PortName, ProcessContext, SampleCount, Velocity,
};
use synth_engine_v2::node::kernels::{
    self, InputBuffer, MAX_INPUTS, NodeIo, NodeState, PreparedNode, TimedControl,
};
use synth_engine_v2::{
    quantities::{ChannelLayout, ParameterValue},
    time::{QuantumOffset, QuantumTimeline},
};

fn check(kind: ModuleType, params: serde_json::Value) {
    let mut source = native_dsp::source();
    let id = format!("{}-1", kind.prefix());
    let decl = json!({"id":id,"type":kind,"position":{"x":0.0,"y":0.0},"parameters":params});
    let control = matches!(
        kind,
        ModuleType::DriftGenerator | ModuleType::EnvelopeFollower
    );
    if control {
        source.modules.as_array_mut().unwrap().extend([
            decl,
            json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
        ]);
        source.connections[3]["to"] = json!(["amp-2", "in"]);
        source.connections.as_array_mut().unwrap().extend([
            json!({"from":[id,"out"],"to":["amp-2","cv"]}),
            json!({"from":["amp-2","out"],"to":["out-1","in"]}),
        ]);
        if kind == ModuleType::EnvelopeFollower {
            source
                .connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from":["osc-1","out"],"to":[id,"in"]}));
        }
    } else if matches!(
        kind,
        ModuleType::SubOscillator
            | ModuleType::AmFormant
            | ModuleType::AdditiveOsc
            | ModuleType::MechanicalNoise
    ) {
        if kind == ModuleType::MechanicalNoise {
            source
                .connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from":["env-1","out"],"to":[id,"trigger"]}));
        }
        source.modules[0] = decl;
        source.connections[0]["from"] = json!([id, "out"]);
    } else {
        source.modules[3] = decl;
        source.connections[0]["to"] = json!([id, "in"]);
        source.connections[1]["from"] = json!([id, "out"]);
    }
    let mut snapshot = captured_dsp_source(&source);
    if kind == ModuleType::DriftGenerator {
        // Keep the oscillator audible through the first drift period.
        let mut data = snapshot.document().candidate();
        data.patterns[0].notes[0].duration = Some(TickSpan::new(960));
        snapshot = capture(data, snapshot.assets().clone());
    }
    for rate in [
        synth_core::SampleRate::CD_QUALITY,
        synth_core::SampleRate::DVD_QUALITY,
    ] {
        check_at_rate(kind, &params, &snapshot, rate);
    }
}

fn check_at_rate(
    kind: ModuleType,
    params: &serde_json::Value,
    snapshot: &ProjectSnapshot,
    rate: synth_core::SampleRate,
) {
    let host = HostProfile::harness(
        SampleRate::new(rate.as_f32()).unwrap(),
        FrameCount::new(256),
        ChannelLayout::Stereo,
    )
    .unwrap();
    let mut bounds = limits();
    bounds.pcm_profile = sampler_core_bridge::preparation_profile(host).unwrap();
    let program = owned_patch::compile(
        snapshot,
        &requests(snapshot),
        host,
        bounds,
        MixPolicy::FloatHeadroom,
    )
    .unwrap();
    if rate == synth_core::SampleRate::CD_QUALITY {
        let rendered = render(&program, 24576);
        assert!(
            rendered.iter().all(|v| v.is_finite()),
            "{kind:?} nonfinite in voice graph"
        );
        assert!(
            rendered.iter().any(|v| v.abs() > 0.00001),
            "{kind:?} silent in scheduled playback"
        );
    }
    let (node, kernel) = program
        .plan()
        .prepared_nodes()
        .iter()
        .find_map(|node| {
            Some((
                node,
                match (kind, node) {
                    (ModuleType::SubOscillator, PreparedNode::SubOscillator { .. }) => {
                        kernels::SUB_OSCILLATOR
                    }
                    (ModuleType::AdditiveOsc, PreparedNode::AdditiveOsc { .. }) => {
                        kernels::ADDITIVE_OSC
                    }
                    (ModuleType::AmFormant, PreparedNode::AmFormant { .. }) => kernels::AM_FORMANT,
                    (ModuleType::MechanicalNoise, PreparedNode::MechanicalNoise { .. }) => {
                        kernels::MECHANICAL_NOISE
                    }
                    (ModuleType::RingMod, PreparedNode::RingMod { .. }) => kernels::RING_MOD,
                    (ModuleType::LadderFilter, PreparedNode::LadderFilter { .. }) => {
                        kernels::LADDER_FILTER
                    }
                    (ModuleType::FormantFilter, PreparedNode::FormantFilter { .. }) => {
                        kernels::FORMANT_FILTER
                    }
                    (ModuleType::BodyResonance, PreparedNode::BodyResonance { .. }) => {
                        kernels::BODY_RESONANCE
                    }
                    (ModuleType::EnvelopeFollower, PreparedNode::EnvelopeFollower { .. }) => {
                        kernels::ENVELOPE_FOLLOWER
                    }
                    (ModuleType::DriftGenerator, PreparedNode::DriftGenerator { .. }) => {
                        kernels::DRIFT_GENERATOR
                    }
                    _ => return None,
                },
            ))
        })
        .unwrap();
    let slot = program
        .plan()
        .prepared_nodes()
        .iter()
        .position(|p| std::ptr::eq(p, node))
        .unwrap();
    let mut bound = Vec::new();
    for target in program
        .plan()
        .note_magnitudes()
        .iter()
        .filter(|m| m.prepared.slot().index() == slot)
    {
        use synth_engine_v2::quantities::{KeyIdentity, NoteVelocity};
        let value = program
            .plan()
            .magnitude_value(
                target,
                KeyIdentity::new(57).unwrap(),
                NoteVelocity::new(0.25).unwrap(),
            )
            .unwrap();
        let expected = match target.control {
            // This retained fixture has one octave per key, anchored at A4.
            kernels::SAMPLER_PITCH => 440.0 / 4096.0,
            kernels::SAMPLER_VELOCITY => 0.25,
            kernels::SAMPLER_TRIGGER => 1.0,
            _ => panic!("unexpected voice control"),
        };
        assert!(
            (value.as_f32() - expected).abs() < 0.001,
            "{kind:?} {value:?}"
        );
        if !bound.contains(&target.control) {
            bound.push(target.control);
        }
    }
    match kind {
        ModuleType::SubOscillator
        | ModuleType::AdditiveOsc
        | ModuleType::AmFormant
        | ModuleType::RingMod => {
            assert!(
                bound.contains(&kernels::SAMPLER_PITCH)
                    && bound.contains(&kernels::SAMPLER_TRIGGER)
            );
        }
        ModuleType::MechanicalNoise => assert!(
            bound.contains(&kernels::SAMPLER_VELOCITY) && bound.contains(&kernels::SAMPLER_TRIGGER)
        ),
        ModuleType::EnvelopeFollower => assert!(bound.contains(&kernels::SAMPLER_TRIGGER)),
        _ => assert!(bound.is_empty()),
    }
    let mut legacy = loaded_voice(kind, params);
    let seed = match node {
        PreparedNode::MechanicalNoise { settings, .. } => Some(settings.seed),
        PreparedNode::DriftGenerator { settings, .. } => Some(settings.seed),
        _ => None,
    };
    if let Some(seed) = seed {
        let authored = snapshot.document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| {
                matches!(
                    (&n.definition, kind),
                    (
                        NodeDefinition::MechanicalNoise(_),
                        ModuleType::MechanicalNoise
                    ) | (
                        NodeDefinition::DriftGenerator(_),
                        ModuleType::DriftGenerator
                    )
                )
            })
            .unwrap();
        assert_eq!(
            seed,
            synth_engine_v2::voice::VoiceNoiseSeed::from_identity(authored.id.as_u64())
        );
        legacy.set_voice_index(seed.as_u32());
    }
    let ports: Vec<_> = legacy
        .descriptor()
        .ports
        .iter()
        .filter(|p| p.direction == synth_core::PortDirection::Input)
        .map(|p| p.name)
        .collect();
    let mut state = NodeState::initial(node);
    let mut history = vec![0.0; kernels::history_frames(node)];
    let mut heard = false;
    let mut expected = std::collections::HashMap::from([(PortName::OUT, AudioBuffer::new(64))]);
    legacy.set_sample_rate(rate);
    let mut context = ProcessContext {
        sample_rate: rate,
        samples: SampleCount::new(64),
        ..Default::default()
    };
    for block in 0..256 {
        // V1 starts the accumulated Formant Filter vowel from its base each block.
        let frames = if kind == ModuleType::FormantFilter && block >= 128 {
            32
        } else {
            64
        };
        context.samples = SampleCount::new(frames);
        let mut events = Vec::new();
        if block == 0 || block == 45 || block == 117 {
            let note = if block == 0 {
                MidiNote::A4
            } else {
                MidiNote::new(57)
            };
            let velocity = Velocity::new(0.75);
            legacy.note_on(note, velocity);
            for (control, value) in [
                (kernels::SAMPLER_PITCH, note.to_frequency().as_f32()),
                (kernels::SAMPLER_VELOCITY, velocity.as_f32()),
                (kernels::SAMPLER_TRIGGER, 1.0),
            ] {
                events.push(TimedControl::parameter(
                    QuantumOffset::ZERO,
                    control,
                    ParameterValue::new(value).unwrap(),
                ));
            }
        } else if block == 99 || block == 104 {
            legacy.note_off();
            events.push(TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ZERO,
            ));
        }
        let mut buffers = [AudioBuffer::new(64), AudioBuffer::new(64)];
        for (port, buf) in buffers.iter_mut().enumerate() {
            for i in 0..64 {
                buf[i] = (((block * 64 + i) as f32) * 0.013 + port as f32).sin() * 0.33;
            }
        }
        if kind == ModuleType::MechanicalNoise {
            for i in 0..64 {
                buffers[0][i] = if (block * 64 + i) % 111 == 0 {
                    0.8
                } else {
                    0.0
                };
            }
        }
        let refs: Vec<_> = ports
            .iter()
            .copied()
            .zip(&buffers)
            .take(if block < 192 { ports.len() } else { 0 })
            .collect();
        legacy.process(InputPorts::new(&refs), &mut expected, &context);
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        for (i, (_, buf)) in refs.iter().enumerate() {
            inputs[i] = InputBuffer::Patched(buf.as_slice());
        }
        let mut out = vec![0.0; frames];
        let mut io = NodeIo {
            out: &mut out,
            inputs,
            channels: ChannelLayout::Mono,
            history: &mut history,
            timeline: QuantumTimeline::linear(None),
            controls: &events,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        };
        assert_eq!(
            allocation_counter::measure(|| kernel.run(node, &mut state, &mut io)).count_total,
            0
        );
        for (i, sample) in out.iter().enumerate() {
            let reference = expected[&PortName::OUT][i];
            assert_eq!(
                sample.to_bits(),
                reference.to_bits(),
                "{kind:?} block {block} frame {i}: {sample} vs {reference}"
            );
            heard |= *sample != 0.0;
        }
    }
    // A stolen voice resets before the note controls at the same sample.
    let mut fresh = NodeState::initial(node);
    let mut zero_history = vec![0.0; history.len()];
    let mut warm_out = [0.0; 64];
    let mut fresh_out = [0.0; 47];
    for (test_state, test_history, output, offset) in [
        (&mut state, &mut history, &mut warm_out[..], 17),
        (&mut fresh, &mut zero_history, &mut fresh_out[..], 0),
    ] {
        let at = QuantumOffset::new(offset).unwrap();
        let mut events = vec![];
        if offset != 0 {
            events.push(TimedControl::parameter(
                at,
                kernels::ControlIndex::RESET,
                ParameterValue::ONE,
            ));
        }
        for (control, value) in [
            (kernels::SAMPLER_PITCH, 220.0),
            (kernels::SAMPLER_VELOCITY, 0.25),
            (kernels::SAMPLER_TRIGGER, 1.0),
        ] {
            events.push(TimedControl::parameter(
                at,
                control,
                ParameterValue::new(value).unwrap(),
            ));
        }
        let mut io = NodeIo {
            out: output,
            inputs: [InputBuffer::Patched(&[0.4; 64]); MAX_INPUTS],
            channels: ChannelLayout::Mono,
            history: test_history,
            timeline: QuantumTimeline::linear(None),
            controls: &events,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        };
        kernel.run(node, test_state, &mut io);
    }
    assert_eq!(&warm_out[17..], &fresh_out, "{kind:?} reset audio");
    assert_eq!(state, fresh, "{kind:?} reset state");
    assert_eq!(history, zero_history, "{kind:?} reset history");
    assert!(heard, "{kind:?} produced only silence");
}

#[test]
fn imported_sub_oscillator_matches_the_real_voice_module() {
    for variant in [
        "sine", "triangle", "sawtooth", "square", "pulse25", "dsf_saw",
    ] {
        check(
            ModuleType::SubOscillator,
            json!({"waveform": variant, "octave": "minus2", "level": 0.41}),
        );
    }
}

#[test]
fn imported_additive_osc_matches_the_real_voice_module() {
    check(
        ModuleType::AdditiveOsc,
        json!({"tilt": 0.41, "odd_even": 0.27, "brightness": 0.72, "randomize": 0.58, "stretch": 0.15}),
    );
}

#[test]
fn imported_am_formant_matches_the_real_voice_module() {
    check(
        ModuleType::AmFormant,
        json!({"vowel": 0.42, "carrier_ratio": 0.23, "depth": 0.61}),
    );
}

#[test]
fn imported_mechanical_noise_matches_the_real_voice_module() {
    for variant in ["key_down", "key_up", "pedal", "hammer"] {
        check(
            ModuleType::MechanicalNoise,
            json!({"type": variant, "duration": 15.0, "level": 0.7}),
        );
    }
}

#[test]
fn imported_ring_mod_matches_the_real_voice_module() {
    for variant in ["sine", "triangle", "sawtooth", "square", "pulse", "dsf_saw"] {
        check(
            ModuleType::RingMod,
            json!({"carrier_wave": variant, "carrier_freq": 183.0, "key_track": 0.67, "mix": 0.8}),
        );
    }
}

#[test]
fn imported_ladder_filter_matches_the_real_voice_module() {
    check(
        ModuleType::LadderFilter,
        json!({"cutoff": 1350.0, "resonance": 0.75, "drive": 2.2}),
    );
}

#[test]
fn imported_formant_filter_matches_the_real_voice_module() {
    check(
        ModuleType::FormantFilter,
        json!({"vowel": 0.31, "resonance": 0.8, "cutoff": 782.0, "mix": 0.83}),
    );
}

#[test]
fn imported_body_resonance_matches_the_real_voice_module() {
    check(
        ModuleType::BodyResonance,
        json!({"freq": 413.0, "size": 0.27, "resonance": 0.62, "mix": 0.71}),
    );
}

#[test]
fn imported_envelope_follower_matches_the_real_voice_module() {
    check(
        ModuleType::EnvelopeFollower,
        json!({"attack": 2.3, "release": 70.0, "sensitivity": 0.8}),
    );
}

#[test]
fn imported_drift_generator_matches_the_real_voice_module() {
    check(
        ModuleType::DriftGenerator,
        json!({"rate": 4.5, "depth": 0.85, "smoothness": 0.4}),
    );
}
