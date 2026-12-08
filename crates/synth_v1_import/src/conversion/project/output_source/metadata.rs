//! Frozen V1 constructor port/category knowledge, checked against all actual factories.
//! Source-only kinds are included. No native support or runtime claim follows.
use super::{SourceVoiceDescriptor, SourceVoicePort};
use synth_core::{ModuleType, PortDirection, PortName, PortType};

pub(super) fn descriptor(kind: ModuleType) -> Option<SourceVoiceDescriptor> {
    match kind {
        ModuleType::Oscillator => Some(oscillator()),
        ModuleType::MathOscillator => Some(math_oscillator()),
        ModuleType::SubOscillator => Some(sub_oscillator()),
        ModuleType::Noise => Some(noise()),
        ModuleType::Filter => Some(filter()),
        ModuleType::Envelope => Some(envelope()),
        ModuleType::Lfo => Some(lfo()),
        ModuleType::Amplifier => Some(amplifier()),
        ModuleType::Mixer => Some(mixer()),
        ModuleType::StereoOutput => Some(stereo_output()),
        ModuleType::ModMatrix => Some(mod_matrix()),
        ModuleType::RingMod => Some(ring_mod()),
        ModuleType::EnvelopeFollower => Some(envelope_follower()),
        ModuleType::WavetableOsc => Some(wavetable_osc()),
        ModuleType::Mseg => Some(mseg()),
        ModuleType::AdditiveOsc => Some(additive_osc()),
        ModuleType::Euclidean => Some(euclidean()),
        ModuleType::TuringMachine => Some(turing_machine()),
        ModuleType::RandomGates => Some(random_gates()),
        ModuleType::KeyboardPanner => Some(keyboard_panner()),
        ModuleType::BodyResonance => Some(body_resonance()),
        ModuleType::MechanicalNoise => Some(mechanical_noise()),
        ModuleType::GranularOsc => Some(granular_osc()),
        ModuleType::KineticModulator => Some(kinetic_modulator()),
        ModuleType::VectorMixer => Some(vector_mixer()),
        ModuleType::LaSynth => Some(la_synth()),
        ModuleType::PitchTracker => Some(pitch_tracker()),
        ModuleType::FractalOsc => Some(fractal_osc()),
        ModuleType::Sampler => Some(sampler()),
        ModuleType::AudioInput => Some(audio_input()),
        ModuleType::LadderFilter => Some(ladder_filter()),
        ModuleType::DriftGenerator => Some(drift_generator()),
        ModuleType::ChaoticOsc => Some(chaotic_osc()),
        ModuleType::FormantFilter => Some(formant_filter()),
        ModuleType::Fooglers => Some(fooglers()),
        ModuleType::BeatDetector => Some(beat_detector()),
        ModuleType::PadSynth => Some(pad_synth()),
        ModuleType::AmFormant => Some(am_formant()),
        ModuleType::VoiceSynth => Some(voice_synth()),
        ModuleType::VocalTract => Some(vocal_tract()),
        ModuleType::Fof => Some(fof()),
        ModuleType::Script => Some(script()),
        ModuleType::AudioScript => Some(audio_script()),
        ModuleType::SidOscillator => Some(sid_oscillator()),
        ModuleType::SpatialPanner => Some(spatial_panner()),
        ModuleType::Delay
        | ModuleType::Reverb
        | ModuleType::Distortion
        | ModuleType::Chorus
        | ModuleType::Phaser
        | ModuleType::Flanger
        | ModuleType::Compressor
        | ModuleType::Eq
        | ModuleType::Waveshaper
        | ModuleType::Oscilloscope
        | ModuleType::LevelMeter
        | ModuleType::SpectrumAnalyzer
        | ModuleType::BbdDelay
        | ModuleType::MidSide
        | ModuleType::Limiter
        | ModuleType::Convolver
        | ModuleType::PhaseVocoder
        | ModuleType::SignalMonitor
        | ModuleType::FrequencyShifter
        | ModuleType::EnsembleChorus
        | ModuleType::ShimmerReverb
        | ModuleType::GranularFx
        | ModuleType::SpectralBlur
        | ModuleType::ModalResonator
        | ModuleType::ReverseGateReverb
        | ModuleType::TiltEq
        | ModuleType::Univibe
        | ModuleType::CrossoverSplitter
        | ModuleType::Vocoder
        | ModuleType::TransientShaper => None,
    }
}

fn oscillator() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Oscillator,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("fm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("pm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("pwm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("cross_mod"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("sync"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("phase"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn math_oscillator() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::MathOscillator,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("fm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("param_a"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("param_b"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn sub_oscillator() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::SubOscillator,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("level_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn noise() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Noise,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("level_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn filter() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Filter,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("cutoff_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("res_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn envelope() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Envelope,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("velocity"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn lfo() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Lfo,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("retrigger"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("rate_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn amplifier() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Amplifier,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_l"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_r"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("pan_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn mixer() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Mixer,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in1"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in2"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in3"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in4"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in5"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in6"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in7"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in8"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn stereo_output() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::StereoOutput,
        output_category: true,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_l"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_r"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn mod_matrix() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::ModMatrix,
        output_category: false,
        ports: vec![],
    }
}

fn ring_mod() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::RingMod,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("freq_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn envelope_follower() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::EnvelopeFollower,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn wavetable_osc() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::WavetableOsc,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("fm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("pos_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn mseg() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Mseg,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("trigger"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn additive_osc() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::AdditiveOsc,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("freq_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn euclidean() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Euclidean,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("clock"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Output,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("accent"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn turing_machine() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::TuringMachine,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("clock"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("pitch"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Output,
                signal: PortType::Gate,
            },
        ],
    }
}

fn random_gates() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::RandomGates,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("clock"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Output,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("cv"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn keyboard_panner() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::KeyboardPanner,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn body_resonance() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::BodyResonance,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn mechanical_noise() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::MechanicalNoise,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("trigger"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("level_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn granular_osc() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::GranularOsc,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("pos_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("density_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn kinetic_modulator() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::KineticModulator,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("trigger"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("duration_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn vector_mixer() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::VectorMixer,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in_a"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_b"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_c"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_d"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("x_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("y_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn la_synth() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::LaSynth,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn pitch_tracker() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::PitchTracker,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Output,
                signal: PortType::Gate,
            },
        ],
    }
}

fn fractal_osc() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::FractalOsc,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("freq_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn sampler() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Sampler,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn audio_input() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::AudioInput,
        output_category: false,
        ports: vec![SourceVoicePort {
            name: PortName::from("out"),
            direction: PortDirection::Output,
            signal: PortType::Audio,
        }],
    }
}

fn ladder_filter() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::LadderFilter,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("cutoff_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn drift_generator() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::DriftGenerator,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("rate_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn chaotic_osc() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::ChaoticOsc,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("reset"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("rate_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out_y"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn formant_filter() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::FormantFilter,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("vowel_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn fooglers() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Fooglers,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn beat_detector() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::BeatDetector,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("gate"),
                direction: PortDirection::Output,
                signal: PortType::Gate,
            },
        ],
    }
}

fn pad_synth() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::PadSynth,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn am_formant() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::AmFormant,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("vowel_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn voice_synth() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::VoiceSynth,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("vowel_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("breath_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn vocal_tract() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::VocalTract,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("tongue_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("lips_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("nasality_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn fof() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Fof,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("pitch_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("vowel_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("breath_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn script() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::Script,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in1"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("in2"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("in3"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("in4"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out1"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out2"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out3"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out4"),
                direction: PortDirection::Output,
                signal: PortType::Control,
            },
        ],
    }
}

fn audio_script() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::AudioScript,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in_l"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("in_r"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn sid_oscillator() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::SidOscillator,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("fm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("pwm"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("sync"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("ring"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("test"),
                direction: PortDirection::Input,
                signal: PortType::Gate,
            },
            SourceVoicePort {
                name: PortName::from("out"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("msb"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}

fn spatial_panner() -> SourceVoiceDescriptor {
    SourceVoiceDescriptor {
        kind: ModuleType::SpatialPanner,
        output_category: false,
        ports: vec![
            SourceVoicePort {
                name: PortName::from("in"),
                direction: PortDirection::Input,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("x_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("y_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("z_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("distance_cv"),
                direction: PortDirection::Input,
                signal: PortType::Control,
            },
            SourceVoicePort {
                name: PortName::from("out_l"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
            SourceVoicePort {
                name: PortName::from("out_r"),
                direction: PortDirection::Output,
                signal: PortType::Audio,
            },
        ],
    }
}
