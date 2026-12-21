//! Explicit, deliberately bounded saved native DSP subset; no value clamping.
use super::*;
use synth_engine_v2::{output::OutputLimiting, quantities::Hertz, voice as ev};
use synth_project_v2::choices::{AntiAliasMode, FilterMode, FilterModel, FmMode, Waveform};

fn map_filter_mode(v: FilterMode) -> ev::FilterMode {
    match v {
        FilterMode::Lowpass => ev::FilterMode::Lowpass,
        FilterMode::Highpass => ev::FilterMode::Highpass,
        FilterMode::Bandpass => ev::FilterMode::Bandpass,
        FilterMode::Notch => ev::FilterMode::Notch,
        FilterMode::Peak => ev::FilterMode::Peak,
        FilterMode::LowShelf => ev::FilterMode::LowShelf,
        FilterMode::HighShelf => ev::FilterMode::HighShelf,
    }
}
fn map_filter_model(v: FilterModel) -> ev::FilterModel {
    match v {
        FilterModel::Standard => ev::FilterModel::Standard,
        FilterModel::Fluid => ev::FilterModel::Fluid,
        FilterModel::Screamer => ev::FilterModel::Screamer,
        FilterModel::Acid => ev::FilterModel::Acid,
        FilterModel::Karlsen => ev::FilterModel::Karlsen,
    }
}
fn map_sub_osc_waveform(v: synth_project_v2::choices::SubOscWaveform) -> ev::SubOscWaveform {
    match v {
        synth_project_v2::choices::SubOscWaveform::Sine => ev::SubOscWaveform::Sine,
        synth_project_v2::choices::SubOscWaveform::Triangle => ev::SubOscWaveform::Triangle,
        synth_project_v2::choices::SubOscWaveform::Sawtooth => ev::SubOscWaveform::Sawtooth,
        synth_project_v2::choices::SubOscWaveform::Square => ev::SubOscWaveform::Square,
        synth_project_v2::choices::SubOscWaveform::Pulse25 => ev::SubOscWaveform::Pulse25,
        synth_project_v2::choices::SubOscWaveform::DsfSaw => ev::SubOscWaveform::DsfSaw,
    }
}
fn map_sub_osc_octave(v: synth_project_v2::choices::SubOscOctave) -> ev::SubOscOctave {
    match v {
        synth_project_v2::choices::SubOscOctave::MinusOne => ev::SubOscOctave::MinusOne,
        synth_project_v2::choices::SubOscOctave::MinusTwo => ev::SubOscOctave::MinusTwo,
    }
}
fn map_waveform(v: synth_project_v2::choices::Waveform) -> ev::Waveform {
    match v {
        synth_project_v2::choices::Waveform::Sine => ev::Waveform::Sine,
        synth_project_v2::choices::Waveform::Triangle => ev::Waveform::Triangle,
        synth_project_v2::choices::Waveform::Sawtooth => ev::Waveform::Sawtooth,
        synth_project_v2::choices::Waveform::Square => ev::Waveform::Square,
        synth_project_v2::choices::Waveform::Pulse => ev::Waveform::Pulse,
        synth_project_v2::choices::Waveform::DsfSaw => ev::Waveform::DsfSaw,
    }
}
fn map_mechanical_noise_type(
    v: synth_project_v2::choices::MechanicalNoiseType,
) -> ev::MechanicalNoiseType {
    match v {
        synth_project_v2::choices::MechanicalNoiseType::KeyDown => ev::MechanicalNoiseType::KeyDown,
        synth_project_v2::choices::MechanicalNoiseType::KeyUp => ev::MechanicalNoiseType::KeyUp,
        synth_project_v2::choices::MechanicalNoiseType::Pedal => ev::MechanicalNoiseType::Pedal,
        synth_project_v2::choices::MechanicalNoiseType::Hammer => ev::MechanicalNoiseType::Hammer,
    }
}
fn map_easing_curve(v: synth_project_v2::choices::EasingCurve) -> ev::EasingCurve {
    match v {
        synth_project_v2::choices::EasingCurve::Linear => ev::EasingCurve::Linear,
        synth_project_v2::choices::EasingCurve::QuadOut => ev::EasingCurve::QuadOut,
        synth_project_v2::choices::EasingCurve::CubicOut => ev::EasingCurve::CubicOut,
        synth_project_v2::choices::EasingCurve::QuartOut => ev::EasingCurve::QuartOut,
        synth_project_v2::choices::EasingCurve::QuintOut => ev::EasingCurve::QuintOut,
        synth_project_v2::choices::EasingCurve::ExpoOut => ev::EasingCurve::ExpoOut,
        synth_project_v2::choices::EasingCurve::CircOut => ev::EasingCurve::CircOut,
        synth_project_v2::choices::EasingCurve::BackOut => ev::EasingCurve::BackOut,
        synth_project_v2::choices::EasingCurve::ElasticOut => ev::EasingCurve::ElasticOut,
        synth_project_v2::choices::EasingCurve::BounceOut => ev::EasingCurve::BounceOut,
    }
}
fn map_kinetic_loop_mode(v: synth_project_v2::choices::KineticLoopMode) -> ev::KineticLoopMode {
    match v {
        synth_project_v2::choices::KineticLoopMode::OneShot => ev::KineticLoopMode::OneShot,
        synth_project_v2::choices::KineticLoopMode::Loop => ev::KineticLoopMode::Loop,
        synth_project_v2::choices::KineticLoopMode::PingPong => ev::KineticLoopMode::PingPong,
    }
}
fn map_chaotic_system(v: synth_project_v2::choices::ChaoticSystem) -> ev::ChaoticSystem {
    match v {
        synth_project_v2::choices::ChaoticSystem::Rossler => ev::ChaoticSystem::Rossler,
        synth_project_v2::choices::ChaoticSystem::Lorenz => ev::ChaoticSystem::Lorenz,
    }
}
fn map_math_algo(v: synth_project_v2::choices::MathAlgo) -> ev::MathAlgo {
    match v {
        synth_project_v2::choices::MathAlgo::SineFM => ev::MathAlgo::SineFM,
        synth_project_v2::choices::MathAlgo::TanChaos => ev::MathAlgo::TanChaos,
        synth_project_v2::choices::MathAlgo::SuperSaw => ev::MathAlgo::SuperSaw,
        synth_project_v2::choices::MathAlgo::BitWise => ev::MathAlgo::BitWise,
        synth_project_v2::choices::MathAlgo::WaveFolder => ev::MathAlgo::WaveFolder,
        synth_project_v2::choices::MathAlgo::Formant => ev::MathAlgo::Formant,
        synth_project_v2::choices::MathAlgo::PhaseDist => ev::MathAlgo::PhaseDist,
        synth_project_v2::choices::MathAlgo::Metallic => ev::MathAlgo::Metallic,
        synth_project_v2::choices::MathAlgo::Fractal => ev::MathAlgo::Fractal,
        synth_project_v2::choices::MathAlgo::Chebyshev => ev::MathAlgo::Chebyshev,
        synth_project_v2::choices::MathAlgo::Bytebeat => ev::MathAlgo::Bytebeat,
        synth_project_v2::choices::MathAlgo::Lorenz => ev::MathAlgo::Lorenz,
        synth_project_v2::choices::MathAlgo::KarplusStrong => ev::MathAlgo::KarplusStrong,
        synth_project_v2::choices::MathAlgo::Walsh => ev::MathAlgo::Walsh,
        synth_project_v2::choices::MathAlgo::Logistic => ev::MathAlgo::Logistic,
        synth_project_v2::choices::MathAlgo::Pulsar => ev::MathAlgo::Pulsar,
        synth_project_v2::choices::MathAlgo::Shepard => ev::MathAlgo::Shepard,
        synth_project_v2::choices::MathAlgo::FeedbackFM => ev::MathAlgo::FeedbackFM,
        synth_project_v2::choices::MathAlgo::Vosim => ev::MathAlgo::Vosim,
    }
}
fn map_polarity(v: synth_project_v2::choices::Polarity) -> ev::Polarity {
    match v {
        synth_project_v2::choices::Polarity::Normal => ev::Polarity::Normal,
        synth_project_v2::choices::Polarity::Inverted => ev::Polarity::Inverted,
    }
}
fn map_turing_scale(v: synth_project_v2::choices::TuringScale) -> ev::TuringScale {
    match v {
        synth_project_v2::choices::TuringScale::Chromatic => ev::TuringScale::Chromatic,
        synth_project_v2::choices::TuringScale::Major => ev::TuringScale::Major,
        synth_project_v2::choices::TuringScale::Minor => ev::TuringScale::Minor,
        synth_project_v2::choices::TuringScale::Pentatonic => ev::TuringScale::Pentatonic,
    }
}
fn map_grain_window(v: synth_project_v2::choices::GrainWindow) -> ev::GrainWindow {
    match v {
        synth_project_v2::choices::GrainWindow::Hann => ev::GrainWindow::Hann,
        synth_project_v2::choices::GrainWindow::Gaussian => ev::GrainWindow::Gaussian,
        synth_project_v2::choices::GrainWindow::Trapezoid => ev::GrainWindow::Trapezoid,
    }
}
fn map_grain_source(v: synth_project_v2::choices::GrainSource) -> ev::GrainSource {
    match v {
        synth_project_v2::choices::GrainSource::Saw => ev::GrainSource::Saw,
        synth_project_v2::choices::GrainSource::Sine => ev::GrainSource::Sine,
        synth_project_v2::choices::GrainSource::Square => ev::GrainSource::Square,
        synth_project_v2::choices::GrainSource::Triangle => ev::GrainSource::Triangle,
        synth_project_v2::choices::GrainSource::Noise => ev::GrainSource::Noise,
    }
}
fn map_sid_model(v: synth_project_v2::choices::SidModel) -> ev::SidModel {
    match v {
        synth_project_v2::choices::SidModel::Mos6581 => ev::SidModel::Mos6581,
        synth_project_v2::choices::SidModel::Mos8580 => ev::SidModel::Mos8580,
    }
}
fn map_sid_clock(v: synth_project_v2::choices::SidClock) -> ev::SidClock {
    match v {
        synth_project_v2::choices::SidClock::Pal => ev::SidClock::Pal,
        synth_project_v2::choices::SidClock::Ntsc => ev::SidClock::Ntsc,
    }
}
fn map_sid_quality(v: synth_project_v2::choices::SidQuality) -> ev::SidQuality {
    match v {
        synth_project_v2::choices::SidQuality::Fast => ev::SidQuality::Fast,
        synth_project_v2::choices::SidQuality::High => ev::SidQuality::High,
    }
}
fn map_oscillator_waveform(v: Waveform) -> ev::OscillatorWaveform {
    match v {
        Waveform::Sine => ev::OscillatorWaveform::Sine,
        Waveform::Triangle => ev::OscillatorWaveform::Triangle,
        Waveform::Sawtooth => ev::OscillatorWaveform::Sawtooth,
        Waveform::Square => ev::OscillatorWaveform::Square,
        Waveform::Pulse => ev::OscillatorWaveform::Pulse,
        Waveform::DsfSaw => ev::OscillatorWaveform::DsfSaw,
    }
}
fn map_oscillator_fm_mode(v: FmMode) -> ev::OscillatorFmMode {
    match v {
        FmMode::Exponential => ev::OscillatorFmMode::Exponential,
        FmMode::Linear => ev::OscillatorFmMode::Linear,
    }
}
fn map_oscillator_anti_alias(v: AntiAliasMode) -> ev::OscillatorAntiAlias {
    match v {
        AntiAliasMode::PolyBlep => ev::OscillatorAntiAlias::PolyBlep,
        AntiAliasMode::MinBlep => ev::OscillatorAntiAlias::MinBlep,
        AntiAliasMode::Raw => ev::OscillatorAntiAlias::Raw,
    }
}

pub(super) fn kind(
    node: &synth_project_v2::graph::GraphNode,
    transport: Option<&synth_project_v2::transport::Transport>,
) -> Result<Option<IrNodeKind>> {
    Ok(Some(match &node.definition {
        NodeDefinition::BodyResonance(value) => IrNodeKind::BodyResonance {
            settings: synth_engine_v2::voice::BodyResonanceSettings {
                freq: hz(value.freq.as_hertz())?,
                resonance: norm(value.resonance.as_normalized())?,
                size: norm(value.size.as_normalized())?,
                bright: norm(value.bright.as_normalized())?,
                mix: norm(value.mix.as_normalized())?,
            },
        },
        NodeDefinition::VectorMixer(value) => IrNodeKind::VectorMixer {
            x: bipolar(value.x.as_bipolar())?,
            y: bipolar(value.y.as_bipolar())?,
        },
        NodeDefinition::LadderFilter(value) => IrNodeKind::LadderFilter {
            settings: synth_engine_v2::voice::LadderFilterSettings {
                cutoff: hz(value.cutoff.as_hertz())?,
                resonance: norm(value.resonance.as_normalized())?,
                drive: gain(value.drive.as_gain())?,
            },
        },
        NodeDefinition::FormantFilter(value) => IrNodeKind::FormantFilter {
            settings: synth_engine_v2::voice::FormantFilterSettings {
                vowel: norm(value.vowel.as_normalized())?,
                cutoff: hz(value.cutoff.as_hertz())?,
                resonance: norm(value.resonance.as_normalized())?,
                mix: norm(value.mix.as_normalized())?,
            },
        },
        NodeDefinition::DriftGenerator(value) => IrNodeKind::DriftGenerator {
            settings: synth_engine_v2::voice::DriftGeneratorSettings {
                seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(node.id.as_u64()),
                rate: hz(value.rate.as_hertz())?,
                depth: norm(value.depth.as_normalized())?,
                smoothness: norm(value.smoothness.as_normalized())?,
            },
        },
        NodeDefinition::SubOscillator(value) => IrNodeKind::SubOscillator {
            settings: synth_engine_v2::voice::SubOscillatorSettings {
                waveform: map_sub_osc_waveform(value.waveform),
                octave: map_sub_osc_octave(value.octave),
                level: gain(value.level.as_gain())?,
                glide_time: sec(value.glide_time.as_seconds())?,
            },
        },
        NodeDefinition::AdditiveOsc(value) => IrNodeKind::AdditiveOsc {
            settings: synth_engine_v2::voice::AdditiveOscSettings {
                tilt: norm(value.tilt.as_normalized())?,
                odd_even: norm(value.odd_even.as_normalized())?,
                brightness: norm(value.brightness.as_normalized())?,
                stretch: norm(value.stretch.as_normalized())?,
                randomize: norm(value.randomize.as_normalized())?,
                level: norm(value.level.as_normalized())?,
                glide_time: sec(value.glide_time.as_seconds())?,
            },
        },
        NodeDefinition::AmFormant(value) => IrNodeKind::AmFormant {
            settings: synth_engine_v2::voice::AmFormantSettings {
                vowel: norm(value.vowel.as_normalized())?,
                carrier_ratio: norm(value.carrier_ratio.as_normalized())?,
                depth: norm(value.depth.as_normalized())?,
                level: norm(value.level.as_normalized())?,
            },
        },
        NodeDefinition::RingMod(value) => IrNodeKind::RingMod {
            settings: synth_engine_v2::voice::RingModSettings {
                carrier_freq: hz(value.carrier_freq.as_hertz())?,
                carrier_wave: map_waveform(value.carrier_wave),
                mix: norm(value.mix.as_normalized())?,
                freq_ratio: norm(value.freq_ratio.as_normalized())?,
                key_track: norm(value.key_track.as_normalized())?,
            },
        },
        NodeDefinition::Mixer(value) => IrNodeKind::Mixer {
            settings: ev::MixerSettings {
                input_levels: value.input_levels.map(|v| v.as_gain()),
                master: gain(value.master.as_gain())?,
                mute: value.mute,
                limiter_enabled: value.limiter_enabled,
            },
        },
        NodeDefinition::Noise(value) => IrNodeKind::Noise {
            settings: ev::NoiseSettings {
                color: match value.noise_type {
                    synth_project_v2::choices::NoiseType::White => ev::NoiseColor::White,
                    synth_project_v2::choices::NoiseType::Pink => ev::NoiseColor::Pink,
                    synth_project_v2::choices::NoiseType::Brown => ev::NoiseColor::Brown,
                    synth_project_v2::choices::NoiseType::Blue => ev::NoiseColor::Blue,
                    synth_project_v2::choices::NoiseType::Violet => ev::NoiseColor::Violet,
                    synth_project_v2::choices::NoiseType::Lfsr => ev::NoiseColor::Lfsr,
                    synth_project_v2::choices::NoiseType::Chip => ev::NoiseColor::Chip,
                },
                level: gain(value.level.as_gain())?,
                seed: ev::VoiceNoiseSeed::from_identity(node.id.as_u64()),
            },
        },
        NodeDefinition::WavetableOscillator(value) => IrNodeKind::Wavetable {
            settings: ev::WavetableSettings {
                bank: match value.table {
                    synth_project_v2::choices::WavetableSelect::Basic => ev::WaveBank::Basic,
                    synth_project_v2::choices::WavetableSelect::Harmonics => {
                        ev::WaveBank::Harmonics
                    }
                    synth_project_v2::choices::WavetableSelect::Pwm => ev::WaveBank::Pwm,
                    synth_project_v2::choices::WavetableSelect::Formant => ev::WaveBank::Formant,
                    synth_project_v2::choices::WavetableSelect::Digital => ev::WaveBank::Digital,
                    synth_project_v2::choices::WavetableSelect::Warm => ev::WaveBank::Warm,
                },
                level: value.level.as_gain(),
                position: value.position.as_normalized(),
                glide_time: value.glide_time.as_seconds(),
                detune: value.detune.as_cents(),
                octave: checked(synth_engine_v2::quantities::Semitones::new(
                    (f64::from(value.octave.as_i32()) * 12.0) as f32,
                ))?,
            },
        },
        NodeDefinition::Mseg(value) => {
            let slot = |slot: synth_project_v2::native::MsegSegmentSlot| {
                ev::MsegSlot::new(slot.as_u8()).map_err(|_| unsupported(node.id, "segment slot"))
            };
            let segments = value.segments().each_ref().map(|seg| ev::MsegSegment {
                time: seg.time.as_seconds(),
                target: seg.level.as_normalized(),
                curve: BipolarValue::saturating(seg.curve.as_f32()),
            });
            IrNodeKind::Mseg {
                settings: ev::MsegSettings {
                    segments,
                    active: ev::StepCount::new(value.active_count().as_u8()),
                    sustain: slot(value.sustain_segment())?,
                    loop_start: slot(value.loop_start())?,
                    loop_end: slot(value.loop_end())?,
                    loop_enabled: value.loop_enabled(),
                    scale: ev::EnvelopeTimeScale::new(value.time_scale().as_f32())
                        .map_err(|_| unsupported(node.id, "time_scale"))?,
                },
            }
        }
        NodeDefinition::AudioInput(value) => IrNodeKind::AudioInput {
            settings: value.level.as_gain(),
        },
        NodeDefinition::SignalMonitor(_) => IrNodeKind::Monitor,
        NodeDefinition::MechanicalNoise(value) => IrNodeKind::MechanicalNoise {
            settings: synth_engine_v2::voice::MechanicalNoiseSettings {
                seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(node.id.as_u64()),
                noise_type: map_mechanical_noise_type(value.noise_type),
                duration: ms(value.duration.as_milliseconds())?,
                cutoff: hz(value.cutoff.as_hertz())?,
                vel_sens: norm(value.vel_sens.as_normalized())?,
                level: gain(value.level.as_gain())?,
            },
        },
        NodeDefinition::KineticModulator(value) => IrNodeKind::KineticModulator {
            settings: synth_engine_v2::voice::KineticModulatorSettings {
                duration: sec(value.duration.as_seconds())?,
                curve: map_easing_curve(value.curve),
                overshoot: norm(value.overshoot.as_normalized())?,
                loop_mode: map_kinetic_loop_mode(value.loop_mode),
                bipolar: value.bipolar,
                retrigger: value.retrigger,
            },
        },
        NodeDefinition::Fooglers(value) => IrNodeKind::Fooglers {
            settings: synth_engine_v2::voice::FooglersSettings {
                tap1: norm(value.tap1.as_normalized())?,
                tap2: norm(value.tap2.as_normalized())?,
                feedback: norm(value.feedback.as_normalized())?,
                damping: norm(value.damping.as_normalized())?,
                level: norm(value.level.as_normalized())?,
            },
        },
        NodeDefinition::LaSynth(value) => IrNodeKind::LaSynth {
            settings: synth_engine_v2::voice::LaSynthSettings {
                attack_type: norm(value.attack_type.as_normalized())?,
                attack_time: ms(value.attack_time.as_milliseconds())?,
                attack_level: norm(value.attack_level.as_normalized())?,
                x_fade_time: ms(value.x_fade_time.as_milliseconds())?,
                brightness: norm(value.brightness.as_normalized())?,
            },
        },
        NodeDefinition::PadSynth(value) => IrNodeKind::PadSynth {
            settings: synth_engine_v2::voice::PadSynthSettings {
                bandwidth: norm(value.bandwidth.as_normalized())?,
                tilt: norm(value.tilt.as_normalized())?,
                detune: norm(value.detune.as_normalized())?,
                base_freq: hz(value.base_freq.as_hertz())?,
                level: norm(value.level.as_normalized())?,
            },
        },
        NodeDefinition::ChaoticOsc(value) => IrNodeKind::ChaoticOsc {
            settings: synth_engine_v2::voice::ChaoticOscSettings {
                system: map_chaotic_system(value.system),
                rate: hz(value.rate.as_hertz())?,
                chaos: norm(value.chaos.as_normalized())?,
                depth: norm(value.depth.as_normalized())?,
            },
        },
        NodeDefinition::MathOscillator(value) => IrNodeKind::MathOscillator {
            settings: synth_engine_v2::voice::MathOscillatorSettings {
                algorithm: map_math_algo(value.algorithm),
                frequency: hz(value.frequency.as_hertz())?,
                param_a: norm(value.param_a.as_normalized())?,
                param_b: norm(value.param_b.as_normalized())?,
                param_c: norm(value.param_c.as_normalized())?,
                level: gain(value.level.as_gain())?,
                glide_time: sec(value.glide_time.as_seconds())?,
            },
        },
        NodeDefinition::BeatDetector(value) => IrNodeKind::BeatDetector {
            settings: synth_engine_v2::voice::BeatDetectorSettings {
                sensitivity: norm(value.sensitivity.as_normalized())?,
                filter_freq: hz(value.filter_freq.as_hertz())?,
                hold_time: ms(value.hold_time.as_milliseconds())?,
            },
        },
        NodeDefinition::PitchTracker(value) => IrNodeKind::PitchTracker {
            settings: synth_engine_v2::voice::PitchTrackerSettings {
                sensitivity: norm(value.sensitivity.as_normalized())?,
                min_freq: hz(value.min_freq.as_hertz())?,
                max_freq: hz(value.max_freq.as_hertz())?,
                smoothing: norm(value.smoothing.as_normalized())?,
            },
        },
        NodeDefinition::KeyboardPanner(value) => IrNodeKind::KeyboardPanner {
            settings: synth_engine_v2::voice::KeyboardPannerSettings {
                spread: norm(value.spread.as_normalized())?,
                center: midi_note(value.center.as_u8())?,
                curve: bipolar(value.curve.as_bipolar())?,
                invert: map_polarity(value.invert),
            },
        },
        NodeDefinition::FractalOsc(value) => IrNodeKind::FractalOsc {
            settings: synth_engine_v2::voice::FractalOscSettings {
                roughness: norm(value.roughness.as_normalized())?,
                spacing: norm(value.spacing.as_normalized())?,
                dispersion: norm(value.dispersion.as_normalized())?,
                spread: norm(value.spread.as_normalized())?,
                level: norm(value.level.as_normalized())?,
                glide_time: sec(value.glide_time.as_seconds())?,
            },
        },
        NodeDefinition::Euclidean(value) => IrNodeKind::Euclidean {
            settings: synth_engine_v2::voice::EuclideanSettings {
                tempo: synth_engine_v2::tempo::Bpm::DEFAULT,
                steps: ev::StepCount::new(value.steps.as_u8()),
                pulses: ev::StepCount::new(value.pulses.as_u8()),
                rotation: ev::StepCount::new(value.rotation.as_u8()),
                swing: norm(value.swing.as_normalized())?,
            },
        },
        NodeDefinition::RandomGates(value) => IrNodeKind::RandomGates {
            settings: synth_engine_v2::voice::RandomGatesSettings {
                tempo: synth_engine_v2::tempo::Bpm::DEFAULT,
                density: norm(value.density.as_normalized())?,
                seed: synth_engine_v2::voice::VoiceNoiseSeed::new(value.seed.as_u32()),
                burst: norm(value.burst.as_normalized())?,
                gate_len: norm(value.gate_len.as_normalized())?,
            },
        },
        NodeDefinition::TuringMachine(value) => IrNodeKind::TuringMachine {
            settings: synth_engine_v2::voice::TuringMachineSettings {
                tempo: synth_engine_v2::tempo::Bpm::DEFAULT,
                mutation: norm(value.mutation.as_normalized())?,
                range: norm(value.range.as_normalized())?,
                scale: map_turing_scale(value.scale),
                length: ev::StepCount::new(value.length.as_u8()),
            },
        },
        NodeDefinition::GranularOsc(value) => IrNodeKind::GranularOsc {
            settings: synth_engine_v2::voice::GranularOscSettings {
                grain_size: ms(value.grain_size.as_milliseconds())?,
                density: norm(value.density.as_normalized())?,
                position: norm(value.position.as_normalized())?,
                pos_spread: norm(value.pos_spread.as_normalized())?,
                pitch_spread: norm(value.pitch_spread.as_normalized())?,
                pan_spread: norm(value.pan_spread.as_normalized())?,
                freeze: value.freeze,
                window: map_grain_window(value.window),
                source: map_grain_source(value.source),
                level: gain(value.level.as_gain())?,
                glide_time: sec(value.glide_time.as_seconds())?,
            },
        },
        NodeDefinition::VocalTract(value) => IrNodeKind::VocalTract {
            settings: synth_engine_v2::voice::VocalTractSettings {
                tongue: norm(value.tongue.as_normalized())?,
                constriction: norm(value.constriction.as_normalized())?,
                lips: norm(value.lips.as_normalized())?,
                length: norm(value.length.as_normalized())?,
                nasality: norm(value.nasality.as_normalized())?,
                breathiness: norm(value.breathiness.as_normalized())?,
                level: norm(value.level.as_normalized())?,
            },
        },
        NodeDefinition::SpatialPanner(value) => IrNodeKind::SpatialPanner {
            settings: synth_engine_v2::voice::SpatialPannerSettings {
                x: bipolar(value.x.as_bipolar())?,
                y: bipolar(value.y.as_bipolar())?,
                z: bipolar(value.z.as_bipolar())?,
                diffusion: norm(value.diffusion.as_normalized())?,
                er_level: norm(value.er_level.as_normalized())?,
                direct_level: norm(value.direct_level.as_normalized())?,
                absorption: norm(value.absorption.as_normalized())?,
                air_absorption: norm(value.air_absorption.as_normalized())?,
                distance: norm(value.distance.as_normalized())?,
            },
        },
        NodeDefinition::Fof(value) => IrNodeKind::Fof {
            settings: synth_engine_v2::voice::FofSettings {
                vowel: norm(value.vowel.as_normalized())?,
                formant_shift: norm(value.formant_shift.as_normalized())?,
                skirt: norm(value.skirt.as_normalized())?,
                bandwidth: norm(value.bandwidth.as_normalized())?,
                breathiness: norm(value.breathiness.as_normalized())?,
                vibrato_rate: hz(value.vibrato_rate.as_hertz())?,
                vibrato_depth: cents(value.vibrato_depth.as_cents())?,
                unison_voices: norm(value.unison_voices.as_normalized())?,
                unison_detune: cents(value.unison_detune.as_cents())?,
                unison_spread: norm(value.unison_spread.as_normalized())?,
                level: norm(value.level.as_normalized())?,
            },
        },
        NodeDefinition::VoiceSynth(value) => IrNodeKind::VoiceSynth {
            settings: synth_engine_v2::voice::VoiceSynthSettings {
                vowel: norm(value.vowel.as_normalized())?,
                formant_shift: norm(value.formant_shift.as_normalized())?,
                breathiness: norm(value.breathiness.as_normalized())?,
                open_quotient: norm(value.open_quotient.as_normalized())?,
                tilt: norm(value.tilt.as_normalized())?,
                vibrato_rate: hz(value.vibrato_rate.as_hertz())?,
                vibrato_depth: cents(value.vibrato_depth.as_cents())?,
                unison_voices: norm(value.unison_voices.as_normalized())?,
                unison_detune: cents(value.unison_detune.as_cents())?,
                unison_spread: norm(value.unison_spread.as_normalized())?,
                level: norm(value.level.as_normalized())?,
            },
        },
        NodeDefinition::SidOscillator(value) => IrNodeKind::SidOscillator {
            settings: synth_engine_v2::voice::SidOscillatorSettings {
                noise_seed: ev::SidNoiseSeed::new(value.noise_seed.as_u32())
                    .map_err(|_| unsupported(node.id, "noise_seed"))?,
                freq_reg: ev::SidFrequencyRegister::try_from(value.freq_reg.as_u32())
                    .map_err(|_| unsupported(node.id, "freq_reg"))?,
                pw_reg: ev::SidPulseWidthRegister::try_from(value.pw_reg.as_u32())
                    .map_err(|_| unsupported(node.id, "pw_reg"))?,
                seq_len: ev::SidSequenceLength::try_from(value.seq_len.as_u8())
                    .map_err(|_| unsupported(node.id, "seq_len"))?,
                seq_rate: ev::SidSequenceRate::try_from(value.seq_rate.as_u8())
                    .map_err(|_| unsupported(node.id, "seq_rate"))?,
                waveform_steps: {
                    let mut steps = [ev::SidWaveformMask::DEFAULT; 16];
                    for (dst, src) in steps.iter_mut().zip(value.waveform_steps) {
                        *dst = ev::SidWaveformMask::try_from(src.as_u8())
                            .map_err(|_| unsupported(node.id, "waveform_steps"))?;
                    }
                    steps
                },
                seq_freq_mask: ev::SidFrequencyMask::try_from(value.seq_freq_mask.as_u32())
                    .map_err(|_| unsupported(node.id, "seq_freq_mask"))?,
                frequency_steps: {
                    let mut steps = [ev::SidFrequencyRegister::DEFAULT; 16];
                    for (dst, src) in steps.iter_mut().zip(value.frequency_steps) {
                        *dst = ev::SidFrequencyRegister::try_from(src.as_u32())
                            .map_err(|_| unsupported(node.id, "frequency_steps"))?;
                    }
                    steps
                },
                triangle: value.triangle,
                sawtooth: value.sawtooth,
                pulse: value.pulse,
                noise: value.noise,
                track_pitch: value.track_pitch,
                test: value.test,
                ring_mod: value.ring_mod,
                hard_sync: value.hard_sync,
                model: map_sid_model(value.model),
                clock: map_sid_clock(value.clock),
                quality: map_sid_quality(value.quality),
                dc_block: value.dc_block,
                level: gain(value.level.as_gain())?,
                glide_time: sec(value.glide_time.as_seconds())?,
                seq_loop: value.seq_loop,
            },
        },
        NodeDefinition::EnvelopeFollower(value) => IrNodeKind::EnvelopeFollower {
            settings: synth_engine_v2::voice::EnvelopeFollowerSettings {
                attack: ms(value.attack.as_milliseconds())?,
                release: ms(value.release.as_milliseconds())?,
                sensitivity: norm(value.sensitivity.as_normalized())?,
            },
        },
        NodeDefinition::Oscillator(osc) => {
            let unison_voices = ev::OscillatorUnisonCount::try_from(osc.unison_voices.as_u32())
                .map_err(|_| unsupported(node.id, "unison_voices"))?;
            IrNodeKind::Oscillator {
                settings: ev::OscillatorSettings {
                    waveform: map_oscillator_waveform(osc.waveform),
                    frequency: hz(osc.frequency.as_hertz())?,
                    detune: cents(osc.detune.as_cents())?,
                    octave: checked(synth_engine_v2::quantities::Semitones::new(
                        osc.octave.as_semitones().as_f32(),
                    ))?,
                    pulse_width: norm(osc.pulse_width.as_normalized())?,
                    level: gain(osc.level.as_gain())?,
                    phase: norm(osc.phase.as_normalized())?,
                    fm_mode: map_oscillator_fm_mode(osc.fm_mode),
                    fm_amount: bipolar(osc.fm_amount.as_bipolar())?,
                    unison_voices,
                    unison_detune: cents(osc.unison_detune.as_cents())?,
                    unison_spread: norm(osc.unison_spread.as_normalized())?,
                    unison_phase_random: norm(osc.unison_phase_random.as_normalized())?,
                    cross_mod_amount: norm(osc.cross_mod_amount.as_normalized())?,
                    anti_alias: map_oscillator_anti_alias(osc.anti_alias),
                    glide_time: sec(osc.glide_time.as_seconds())?,
                    seed: ev::VoiceNoiseSeed::from_identity(node.id.as_u64()),
                },
            }
        }
        NodeDefinition::Filter(filter) => IrNodeKind::MultimodeFilter {
            settings: ev::MultimodeFilterSettings {
                mode: map_filter_mode(filter.mode),
                model: map_filter_model(filter.model),
                cutoff: hz(filter.cutoff.as_hertz())?,
                resonance: norm(filter.resonance.as_normalized())?,
                velocity_sensitivity: synth_engine_v2::quantities::NormalizedValue::ZERO,
                key_tracking: norm(filter.key_tracking.as_normalized())?,
                drive: gain(filter.drive.as_gain())?,
                envelope_amount: bipolar(filter.envelope_amount.as_bipolar())?,
                cutoff_mod: bipolar(filter.cutoff_mod.as_bipolar())?,
                morph: norm(filter.morph.as_normalized())?,
            },
        },
        NodeDefinition::Lfo(lfo) => {
            use synth_engine_v2::ir::{LfoPolarity, LfoSeed, LfoTempoSync, LfoWaveform};
            use synth_engine_v2::quantities::BeatDivision;
            let waveform = match lfo.waveform {
                synth_project_v2::choices::LfoWaveform::Sine => LfoWaveform::Sine,
                synth_project_v2::choices::LfoWaveform::Triangle => LfoWaveform::Triangle,
                synth_project_v2::choices::LfoWaveform::Sawtooth => LfoWaveform::Sawtooth,
                synth_project_v2::choices::LfoWaveform::Square => LfoWaveform::Square,
                synth_project_v2::choices::LfoWaveform::SampleAndHold => LfoWaveform::SampleAndHold,
                synth_project_v2::choices::LfoWaveform::SmoothRandom => LfoWaveform::SmoothRandom,
            };
            let division = checked(BeatDivision::new(lfo.sync_division.as_f32()))?;
            let tempo_sync = if lfo.tempo_sync {
                let tempo = match transport {
                    Some(transport) => clock_tempo(transport, node.id)?,
                    None => return Err(unsupported(node.id, "tempo_sync")),
                };
                Some(LfoTempoSync::new(tempo, division))
            } else {
                None
            };
            // Native V2 Stage 6 (maintainer decision 2026-12-09): `lfo.retrigger` governs
            // voice assignment restart (`false` = free-running, `true` = restart on note
            // assignment; external retrigger gate cables remain Stage 8).
            IrNodeKind::Lfo {
                restart_on_assignment: lfo.retrigger,
                waveform,
                rate: checked(Hertz::new(lfo.rate.as_hertz().as_f32()))?,
                depth: unit(lfo.depth.as_normalized().as_f32())?,
                phase_offset: checked(synth_engine_v2::quantities::PhaseOffset::new(
                    lfo.phase.as_f32(),
                ))?,
                polarity: LfoPolarity::Bipolar,
                tempo_sync,
                seed: Some(LfoSeed::from_identity(node.id.as_u64())),
            }
        }
        NodeDefinition::StereoOutput(output) => IrNodeKind::VoiceOutput {
            master: unit(output.level.as_gain().as_f32())?,
            pan: pan(output.pan.as_f32())?,
            muted: output.mute,
            limiting: if output.limiter_enabled {
                OutputLimiting::SoftKnee
            } else {
                OutputLimiting::HardClamp
            },
            dither: output.dither,
        },
        _ => return Err(unsupported(node.id, "node kind")),
    }))
}
