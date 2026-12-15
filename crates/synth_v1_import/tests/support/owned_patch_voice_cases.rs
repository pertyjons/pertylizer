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

pub(super) fn voice_snapshot(kind: ModuleType, params: &serde_json::Value) -> ProjectSnapshot {
    let mut source = native_dsp::source();
    let id = format!("{}-1", kind.prefix());
    let decl = json!({"id":id,"type":kind,"position":{"x":0.0,"y":0.0},"parameters":params});
    let control = matches!(
        kind,
        ModuleType::Mseg
            | ModuleType::Euclidean
            | ModuleType::RandomGates
            | ModuleType::TuringMachine
            | ModuleType::BeatDetector
            | ModuleType::PitchTracker
            | ModuleType::ChaoticOsc
            | ModuleType::DriftGenerator
            | ModuleType::KineticModulator
            | ModuleType::EnvelopeFollower
    );
    if control {
        source.modules.as_array_mut().unwrap().extend([
            decl,
            json!({"id":"amp-2","type":"amplifier","position":{"x":0.0,"y":0.0},"parameters":{}}),
        ]);
        source.connections[3]["to"] = json!(["amp-2", "in"]);
        source.connections.as_array_mut().unwrap().extend([
            json!({"from":[id,match kind {ModuleType::Euclidean=>"accent",ModuleType::RandomGates=>"cv",ModuleType::TuringMachine=>"pitch",ModuleType::ChaoticOsc=>"out_y",ModuleType::BeatDetector|ModuleType::PitchTracker=>"gate",_=>"out"}],"to":["amp-2","cv"]}),
            json!({"from":["amp-2","out"],"to":["out-1","in"]}),
        ]);
        if matches!(
            kind,
            ModuleType::EnvelopeFollower | ModuleType::BeatDetector | ModuleType::PitchTracker
        ) {
            source
                .connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from":["osc-1","out"],"to":[id,"in"]}));
        }
    } else if matches!(
        kind,
        ModuleType::Noise
            | ModuleType::AudioInput
            | ModuleType::WavetableOsc
            | ModuleType::SidOscillator
            | ModuleType::VoiceSynth
            | ModuleType::Fof
            | ModuleType::VocalTract
            | ModuleType::GranularOsc
            | ModuleType::FractalOsc
            | ModuleType::MathOscillator
            | ModuleType::PadSynth
            | ModuleType::SubOscillator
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
        source.connections[0]["from"] = json!([
            id,
            if kind == ModuleType::FractalOsc {
                "out_r"
            } else {
                "out"
            }
        ]);
    } else {
        source.modules[3] = decl;
        source.connections[0]["to"] = json!([
            id,
            if kind == ModuleType::Mixer {
                "in1"
            } else if kind == ModuleType::VectorMixer {
                "in_a"
            } else {
                "in"
            }
        ]);
        source.connections[1]["from"] = json!([
            id,
            if matches!(kind, ModuleType::KeyboardPanner | ModuleType::SpatialPanner) {
                "out_r"
            } else {
                "out"
            }
        ]);
    }
    let mut snapshot = captured_dsp_source(&source);
    if matches!(
        kind,
        ModuleType::DriftGenerator
            | ModuleType::Euclidean
            | ModuleType::RandomGates
            | ModuleType::TuringMachine
    ) {
        // Keep the oscillator audible through the first drift period.
        let mut data = snapshot.document().candidate();
        data.patterns[0].notes[0].duration = Some(TickSpan::new(960));
        snapshot = capture(data, snapshot.assets().clone());
    }
    snapshot
}

fn check(kind: ModuleType, params: serde_json::Value) {
    let snapshot = voice_snapshot(kind, &params);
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
                    (ModuleType::VectorMixer, PreparedNode::VectorMixer { .. }) => {
                        kernels::VECTOR_MIXER
                    }
                    (ModuleType::LadderFilter, PreparedNode::LadderFilter { .. }) => {
                        kernels::LADDER_FILTER
                    }
                    (ModuleType::FormantFilter, PreparedNode::FormantFilter { .. }) => {
                        kernels::FORMANT_FILTER
                    }
                    (ModuleType::BodyResonance, PreparedNode::BodyResonance { .. }) => {
                        kernels::BODY_RESONANCE
                    }
                    (ModuleType::KineticModulator, PreparedNode::KineticModulator { .. }) => {
                        kernels::KINETIC_MODULATOR
                    }
                    (ModuleType::Fooglers, PreparedNode::Fooglers { .. }) => kernels::FOOGLERS,
                    (ModuleType::LaSynth, PreparedNode::LaSynth { .. }) => kernels::LA_SYNTH,
                    (ModuleType::PadSynth, PreparedNode::PadSynth { .. }) => kernels::PAD_SYNTH,
                    (ModuleType::ChaoticOsc, PreparedNode::ChaoticOsc { .. }) => {
                        kernels::CHAOTIC_OSC
                    }
                    (ModuleType::MathOscillator, PreparedNode::MathOscillator { .. }) => {
                        kernels::MATH_OSCILLATOR
                    }
                    (ModuleType::BeatDetector, PreparedNode::BeatDetector { .. }) => {
                        kernels::BEAT_DETECTOR
                    }
                    (ModuleType::PitchTracker, PreparedNode::PitchTracker { .. }) => {
                        kernels::PITCH_TRACKER
                    }
                    (ModuleType::KeyboardPanner, PreparedNode::KeyboardPanner { .. }) => {
                        kernels::KEYBOARD_PANNER
                    }
                    (ModuleType::FractalOsc, PreparedNode::FractalOsc { .. }) => {
                        kernels::FRACTAL_OSC
                    }
                    (ModuleType::Euclidean, PreparedNode::Euclidean { .. }) => kernels::EUCLIDEAN,
                    (ModuleType::RandomGates, PreparedNode::RandomGates { .. }) => {
                        kernels::RANDOM_GATES
                    }
                    (ModuleType::TuringMachine, PreparedNode::TuringMachine { .. }) => {
                        kernels::TURING_MACHINE
                    }
                    (ModuleType::GranularOsc, PreparedNode::GranularOsc { .. }) => {
                        kernels::GRANULAR_OSC
                    }
                    (ModuleType::VocalTract, PreparedNode::VocalTract { .. }) => {
                        kernels::VOCAL_TRACT
                    }
                    (ModuleType::SpatialPanner, PreparedNode::SpatialPanner { .. }) => {
                        kernels::SPATIAL_PANNER
                    }
                    (ModuleType::Fof, PreparedNode::Fof { .. }) => kernels::FOF,
                    (ModuleType::VoiceSynth, PreparedNode::VoiceSynth { .. }) => {
                        kernels::VOICE_SYNTH
                    }
                    (ModuleType::SidOscillator, PreparedNode::SidOscillator { .. }) => {
                        kernels::SID_OSCILLATOR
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
        use synth_engine_v2::quantities::{MidiNote as EngineMidiNote, Velocity as EngineVelocity};
        let value = program
            .plan()
            .magnitude_value(
                target,
                EngineMidiNote::new(57).unwrap(),
                EngineVelocity::new(0.25).unwrap(),
            )
            .unwrap();
        let expected = match target.control {
            // This retained fixture has one octave per key, anchored at A4.
            kernels::KEYBOARD_KEY => 57.0 / 127.0,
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
        ModuleType::KeyboardPanner => assert!(bound.contains(&kernels::KEYBOARD_KEY)),
        ModuleType::FractalOsc => {
            assert!(bound.contains(&kernels::SAMPLER_PITCH))
        }
        ModuleType::ChaoticOsc => assert!(bound.is_empty()),
        ModuleType::SidOscillator
        | ModuleType::VoiceSynth
        | ModuleType::Fof
        | ModuleType::VocalTract
        | ModuleType::GranularOsc
        | ModuleType::MathOscillator
        | ModuleType::PadSynth
        | ModuleType::SubOscillator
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
        ModuleType::Euclidean
        | ModuleType::RandomGates
        | ModuleType::TuringMachine
        | ModuleType::KineticModulator
        | ModuleType::Fooglers
        | ModuleType::LaSynth
        | ModuleType::EnvelopeFollower => assert!(bound.contains(&kernels::SAMPLER_TRIGGER)),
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
    assert!(synth_engine_v2::node::initialize_history(
        node,
        &mut history
    ));
    let mut heard = false;
    let mut differs_from_legacy = false;
    let mut centered_energy = 0.0;
    let mut legacy_energy = 0.0;
    let mut expected = std::collections::HashMap::from([(PortName::OUT, AudioBuffer::new(64))]);
    let (primary, secondary_name) = match kind {
        ModuleType::VoiceSynth | ModuleType::Fof => (PortName::OUT, Some(PortName::OUT_L)),
        ModuleType::Euclidean => (PortName::GATE, Some(PortName::ACCENT)),
        ModuleType::RandomGates => (PortName::GATE, Some(PortName::CV)),
        ModuleType::TuringMachine => (PortName::PITCH, Some(PortName::GATE)),
        ModuleType::ChaoticOsc => (PortName::OUT, Some(PortName::intern("out_y"))),
        ModuleType::BeatDetector => (PortName::OUT, Some(PortName::GATE)),
        ModuleType::SidOscillator => (PortName::OUT, Some(PortName::intern("msb"))),
        ModuleType::PitchTracker => (PortName::PITCH_CV, Some(PortName::GATE)),
        ModuleType::SpatialPanner | ModuleType::KeyboardPanner | ModuleType::FractalOsc => {
            (PortName::OUT_L, Some(PortName::OUT_R))
        }
        _ => (PortName::OUT, None),
    };
    let third = matches!(kind, ModuleType::VoiceSynth | ModuleType::Fof).then_some(PortName::OUT_R);
    if let Some(port) = third {
        expected.insert(port, AudioBuffer::new(64));
    }
    expected.insert(primary, AudioBuffer::new(64));
    if let Some(name) = secondary_name {
        expected.insert(name, AudioBuffer::new(64));
    }
    legacy.set_sample_rate(rate);
    let mut context = ProcessContext {
        sample_rate: rate,
        samples: SampleCount::new(64),
        ..Default::default()
    };
    if matches!(kind, ModuleType::PadSynth | ModuleType::MathOscillator) {
        context.samples = SampleCount::new(0);
        legacy.process(InputPorts::new(&[]), &mut expected, &context);
    }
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
                synth_core::MidiNote::A4
            } else {
                synth_core::MidiNote::new(57)
            };
            let velocity = Velocity::new(0.75);
            legacy.note_on(note, velocity);
            for (control, value) in [
                (kernels::SAMPLER_PITCH, note.to_frequency().as_f32()),
                (kernels::KEYBOARD_KEY, f32::from(note.as_u8()) / 127.0),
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
        let mut buffers: [AudioBuffer; 6] = std::array::from_fn(|_| AudioBuffer::new(64));
        for (port, buf) in buffers.iter_mut().enumerate() {
            for i in 0..64 {
                buf[i] = (((block * 64 + i) as f32) * 0.013 + port as f32).sin() * 0.33;
            }
        }
        if matches!(
            kind,
            ModuleType::Euclidean | ModuleType::RandomGates | ModuleType::TuringMachine
        ) {
            for i in 0..64 {
                buffers[0][i] = if (block * 64 + i) % 127 < 3 { 1.0 } else { 0.0 };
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
        let mut secondary = vec![0.0; frames];
        let mut tertiary = vec![0.0; frames];
        let mut io = NodeIo {
            assignments: Default::default(),
            auxiliary: [Some(&mut secondary), Some(&mut tertiary), None],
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
        let v2_fixed = matches!(
            kind,
            ModuleType::VoiceSynth
                | ModuleType::SpatialPanner
                | ModuleType::PadSynth
                | ModuleType::BeatDetector
                | ModuleType::PitchTracker
                | ModuleType::FormantFilter
                | ModuleType::Fooglers
                | ModuleType::Euclidean
                | ModuleType::TuringMachine
                | ModuleType::BodyResonance
                | ModuleType::VocalTract
                | ModuleType::MechanicalNoise
                | ModuleType::KineticModulator
                | ModuleType::AmFormant
        ) || (kind == ModuleType::MathOscillator
            && matches!(params["algorithm"].as_str(), Some("logistic" | "super_saw")))
            || (kind == ModuleType::RingMod && params["carrier_wave"].as_str() == Some("dsf_saw"));
        for (i, sample) in out.iter().enumerate() {
            let reference = expected[&primary][i];
            if v2_fixed {
                assert!(sample.is_finite(), "{kind:?} primary non-finite");
                differs_from_legacy |= (*sample - reference).abs() > 1e-6;
                if let Some(name) = secondary_name {
                    assert!(secondary[i].is_finite(), "{kind:?} secondary non-finite");
                    differs_from_legacy |= (secondary[i] - expected[&name][i]).abs() > 1e-6;
                }
                if let Some(port) = third {
                    assert!(tertiary[i].is_finite(), "{kind:?} tertiary non-finite");
                    differs_from_legacy |= (tertiary[i] - expected[&port][i]).abs() > 1e-6;
                }
            } else {
                if let Some(port) = third {
                    assert_eq!(
                        tertiary[i], expected[&port][i],
                        "{kind:?} right block {block} frame {i}"
                    );
                }
                if let Some(name) = secondary_name {
                    assert_eq!(
                        secondary[i], expected[&name][i],
                        "{kind:?} secondary block {block} sample {i}"
                    );
                }
                if kind == ModuleType::GranularOsc {
                    assert_eq!(*sample, secondary[i] * 0.5 + tertiary[i] * 0.5);
                    if params["pan_spread"] == 0.0 && params["freeze"] == false {
                        assert!((secondary[i] - tertiary[i]).abs() <= 2.0 * f32::EPSILON);
                        centered_energy += f64::from(*sample).powi(2);
                        legacy_energy += f64::from(reference).powi(2);
                    }
                    differs_from_legacy |= (sample - reference).abs() > 0.000002;
                } else {
                    assert_eq!(
                        sample.to_bits(),
                        reference.to_bits(),
                        "{kind:?} {params:?} block {block} frame {i}: {sample} vs {reference}"
                    );
                }
            }
            heard |= *sample != 0.0;
        }
    }
    // A stolen voice resets before the note controls at the same sample.
    let mut fresh = NodeState::initial(node);
    let mut zero_history = vec![0.0; history.len()];
    assert!(synth_engine_v2::node::initialize_history(
        node,
        &mut zero_history
    ));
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
            assignments: Default::default(),
            auxiliary: [None, None, None],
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
    let expects_v2_divergence = matches!(
        kind,
        ModuleType::GranularOsc
            | ModuleType::SpatialPanner
            | ModuleType::VoiceSynth
            | ModuleType::PadSynth
            | ModuleType::BeatDetector
            | ModuleType::PitchTracker
            | ModuleType::FormantFilter
            | ModuleType::Fooglers
            | ModuleType::Euclidean
            | ModuleType::TuringMachine
            | ModuleType::BodyResonance
            | ModuleType::MechanicalNoise
            | ModuleType::AmFormant
    ) || (kind == ModuleType::MathOscillator
        && matches!(params["algorithm"].as_str(), Some("logistic" | "super_saw")))
        || (kind == ModuleType::RingMod && params["carrier_wave"].as_str() == Some("dsf_saw"));
    if expects_v2_divergence {
        assert!(
            differs_from_legacy,
            "{kind:?} {params:?} expected intentional V2 fix difference"
        );
        if kind == ModuleType::GranularOsc
            && params["pan_spread"] == 0.0
            && params["freeze"] == false
        {
            assert!(legacy_energy > 0.0);
            let change_db = 10.0 * (centered_energy / legacy_energy).log10();
            assert!(
                (change_db + 3.01).abs() < 0.05,
                "center level change {change_db} dB"
            );
        }
    }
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

#[test]
fn imported_vector_mixer_matches_the_real_voice_module() {
    check(ModuleType::VectorMixer, json!({"x":-0.32,"y":0.6}));
}

#[test]
fn imported_fooglers_matches_the_real_voice_module() {
    check(
        ModuleType::Fooglers,
        json!({"tap1":0.19,"tap2":0.83,"level":0.78,"feedback":0.9}),
    );
}
#[test]
fn imported_kinetic_modulator_matches_the_real_voice_module() {
    for mode in ["one_shot", "loop", "ping_pong"] {
        check(
            ModuleType::KineticModulator,
            json!({"curve":"cubic_out","duration":0.03,"loop_mode":mode,"overshoot":0.65}),
        );
    }
}
#[test]
fn imported_la_synth_matches_the_real_voice_module() {
    for transient in [0.1, 0.4, 0.6, 0.9] {
        check(
            ModuleType::LaSynth,
            json!({"attack_type":transient,"attack_time":12.0,"x_fade_time":25.0,"brightness":0.85}),
        );
    }
}

#[test]
fn imported_pad_synth_matches_the_real_voice_module() {
    check(
        ModuleType::PadSynth,
        json!({"bandwidth":0.55,"tilt":0.41,"detune":0.25,"base_freq":198.5,"level":0.7}),
    );
}

#[test]
fn imported_chaotic_osc_routes_independent_attractor_axes() {
    for system in ["lorenz", "rossler"] {
        check(
            ModuleType::ChaoticOsc,
            json!({"system":system,"rate":10.0,"chaos":0.7,"depth":0.9}),
        );
    }
}

#[test]
fn imported_math_oscillator_matches_all_algorithms() {
    for algorithm in synth_core::MathAlgo::ALL {
        check(
            ModuleType::MathOscillator,
            json!({"algorithm":algorithm.id(),"param_a":0.4,"param_b":0.7,"param_c":0.35}),
        );
    }
}

#[test]
fn imported_detectors_and_panners_render_independent_ports() {
    for (kind, params) in [
        (ModuleType::BeatDetector, json!({"sensitivity":0.99})),
        (
            ModuleType::PitchTracker,
            // Fixture plays A4 (440 Hz); V2 rejects out-of-range tones above max_freq rather
            // than falsely locking onto the 220 Hz subharmonic, so keep 440 Hz inside range.
            json!({"sensitivity":0.01,"min_freq":75.0,"max_freq":500.0}),
        ),
        (
            ModuleType::KeyboardPanner,
            json!({"spread":0.71,"curve":0.8}),
        ),
        (
            ModuleType::FractalOsc,
            json!({"spread":0.43,"dispersion":0.41}),
        ),
    ] {
        check(kind, params);
    }
}

#[test]
fn imported_clocked_controls_match_both_v1_ports() {
    for kind in [
        ModuleType::Euclidean,
        ModuleType::RandomGates,
        ModuleType::TuringMachine,
    ] {
        check(
            kind,
            match kind {
                ModuleType::Euclidean => json!({"pulses":16}),
                ModuleType::RandomGates => json!({"density":1.0}),
                _ => json!({}),
            },
        );
    }
}

#[test]
fn imported_granular_oscillator_follows_the_native_stereo_and_mono_law() {
    check(
        ModuleType::GranularOsc,
        json!({"density":0.9,"position":0.28,"source":"saw","window":"hann","freeze":false,"pan_spread":0.0}),
    );
    check(
        ModuleType::GranularOsc,
        json!({"density":0.9,"position":0.28,"source":"saw","window":"hann","freeze":true,"pan_spread":0.7}),
    );
}

#[test]
fn imported_vocal_tract_matches_v1() {
    check(
        ModuleType::VocalTract,
        json!({"nasality":0.65,"length":0.67,"breathiness":0.21}),
    );
}

#[test]
fn imported_spatial_panner_matches_v1() {
    check(
        ModuleType::SpatialPanner,
        json!({"er_level":0.8,"x":0.7,"distance":0.6}),
    );
}

#[test]
fn imported_fof_matches_v1() {
    check(
        ModuleType::Fof,
        json!({"unison_voices":0.2,"unison_spread":0.76,"vowel":0.31,"breathiness":0.14}),
    );
}

#[test]
fn imported_voice_synth_matches_v1() {
    check(
        ModuleType::VoiceSynth,
        json!({"unison_voices":0.2,"unison_spread":0.76,"vowel":0.31,"breathiness":0.14}),
    );
}

#[test]
fn imported_sid_matches_v1() {
    for params in [
        json!({}),
        json!({"triangle":true,"ring_mod":true,"hard_sync":true,"quality":"high"}),
        json!({"noise":true,"seq_len":2,"seq_step_0":8,"seq_step_1":5,"seq_loop":true}),
    ] {
        check(ModuleType::SidOscillator, params);
    }
}
