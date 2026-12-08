//! Actual V1 constructors/getters/setters shared by non-shipping conformance tests.
use synth_core::{AudioEffect, ModuleDescriptor, ModuleParam, PolyModule, params::*};
use synth_modules::{self as legacy, effects};
pub(crate) const KINDS: [ModuleType; 67] = [
    ModuleType::BeatDetector,
    ModuleType::ChaoticOsc,
    ModuleType::Convolver,
    ModuleType::Euclidean,
    ModuleType::Fof,
    ModuleType::Fooglers,
    ModuleType::FractalOsc,
    ModuleType::GranularOsc,
    ModuleType::KeyboardPanner,
    ModuleType::KineticModulator,
    ModuleType::LaSynth,
    ModuleType::MathOscillator,
    ModuleType::PadSynth,
    ModuleType::PhaseVocoder,
    ModuleType::PitchTracker,
    ModuleType::RandomGates,
    ModuleType::SidOscillator,
    ModuleType::SpatialPanner,
    ModuleType::SpectralBlur,
    ModuleType::TuringMachine,
    ModuleType::VectorMixer,
    ModuleType::VocalTract,
    ModuleType::VoiceSynth,
    ModuleType::Amplifier,
    ModuleType::AudioInput,
    ModuleType::Chorus,
    ModuleType::Compressor,
    ModuleType::Delay,
    ModuleType::Distortion,
    ModuleType::Envelope,
    ModuleType::Eq,
    ModuleType::Filter,
    ModuleType::Lfo,
    ModuleType::Limiter,
    ModuleType::Waveshaper,
    ModuleType::Phaser,
    ModuleType::Univibe,
    ModuleType::Flanger,
    ModuleType::EnsembleChorus,
    ModuleType::TransientShaper,
    ModuleType::CrossoverSplitter,
    ModuleType::FrequencyShifter,
    ModuleType::ModalResonator,
    ModuleType::BbdDelay,
    ModuleType::ReverseGateReverb,
    ModuleType::GranularFx,
    ModuleType::ShimmerReverb,
    ModuleType::Vocoder,
    ModuleType::SubOscillator,
    ModuleType::AdditiveOsc,
    ModuleType::AmFormant,
    ModuleType::MechanicalNoise,
    ModuleType::RingMod,
    ModuleType::LadderFilter,
    ModuleType::FormantFilter,
    ModuleType::BodyResonance,
    ModuleType::EnvelopeFollower,
    ModuleType::DriftGenerator,
    ModuleType::MidSide,
    ModuleType::Mixer,
    ModuleType::Mseg,
    ModuleType::Noise,
    ModuleType::Oscillator,
    ModuleType::Reverb,
    ModuleType::StereoOutput,
    ModuleType::TiltEq,
    ModuleType::WavetableOsc,
];
pub(crate) enum Legacy {
    Module(Box<dyn PolyModule>),
    Effect(Box<dyn AudioEffect>),
}
impl Legacy {
    pub(crate) fn new(kind: ModuleType) -> Self {
        match kind {
            ModuleType::BeatDetector => Self::Module(Box::new(legacy::BeatDetector::new())),
            ModuleType::ChaoticOsc => Self::Module(Box::new(legacy::ChaoticOsc::new())),
            ModuleType::Convolver => Self::Effect(Box::new(effects::Convolver::new())),
            ModuleType::Euclidean => Self::Module(Box::new(legacy::Euclidean::new())),
            ModuleType::Fof => Self::Module(Box::new(legacy::Fof::new())),
            ModuleType::Fooglers => Self::Module(Box::new(legacy::Fooglers::new())),
            ModuleType::FractalOsc => Self::Module(Box::new(legacy::FractalOscillator::new())),
            ModuleType::GranularOsc => Self::Module(Box::new(legacy::GranularOsc::new())),
            ModuleType::KeyboardPanner => Self::Module(Box::new(legacy::KeyboardPanner::new())),
            ModuleType::KineticModulator => Self::Module(Box::new(legacy::KineticModulator::new())),
            ModuleType::LaSynth => Self::Module(Box::new(legacy::LaSynth::new())),
            ModuleType::MathOscillator => Self::Module(Box::new(legacy::MathOscillator::new())),
            ModuleType::PadSynth => Self::Module(Box::new(legacy::PadSynth::new())),
            ModuleType::PhaseVocoder => Self::Effect(Box::new(effects::PhaseVocoder::new())),
            ModuleType::PitchTracker => Self::Module(Box::new(legacy::PitchTracker::new())),
            ModuleType::RandomGates => Self::Module(Box::new(legacy::RandomGates::new())),
            ModuleType::SidOscillator => Self::Module(Box::new(legacy::SidOscillator::new())),
            ModuleType::SpatialPanner => Self::Module(Box::new(legacy::SpatialPanner::new())),
            ModuleType::SpectralBlur => Self::Effect(Box::new(effects::SpectralBlur::new())),
            ModuleType::TuringMachine => Self::Module(Box::new(legacy::TuringMachine::new())),
            ModuleType::VectorMixer => Self::Module(Box::new(legacy::VectorMixer::new())),
            ModuleType::VocalTract => Self::Module(Box::new(legacy::VocalTract::new())),
            ModuleType::VoiceSynth => Self::Module(Box::new(legacy::VoiceSynth::new())),
            ModuleType::SubOscillator => Self::Module(Box::new(legacy::SubOscillator::new())),
            ModuleType::AdditiveOsc => Self::Module(Box::new(legacy::AdditiveOsc::new())),
            ModuleType::AmFormant => Self::Module(Box::new(legacy::AmFormant::new())),
            ModuleType::MechanicalNoise => Self::Module(Box::new(legacy::MechanicalNoise::new())),
            ModuleType::RingMod => Self::Module(Box::new(legacy::RingMod::new())),
            ModuleType::LadderFilter => Self::Module(Box::new(legacy::LadderFilter::new())),
            ModuleType::FormantFilter => Self::Module(Box::new(legacy::FormantFilter::new())),
            ModuleType::BodyResonance => Self::Module(Box::new(legacy::BodyResonance::new())),
            ModuleType::EnvelopeFollower => Self::Module(Box::new(legacy::EnvelopeFollower::new())),
            ModuleType::DriftGenerator => Self::Module(Box::new(legacy::DriftGenerator::new())),
            ModuleType::Amplifier => Self::Module(Box::new(legacy::Amplifier::new())),
            ModuleType::AudioInput => Self::Module(Box::new(legacy::AudioInput::new())),
            ModuleType::Envelope => Self::Module(Box::new(legacy::Envelope::new())),
            ModuleType::Filter => Self::Module(Box::new(legacy::Filter::new())),
            ModuleType::Lfo => Self::Module(Box::new(legacy::Lfo::new())),
            ModuleType::Mixer => Self::Module(Box::new(legacy::Mixer::new())),
            ModuleType::Mseg => Self::Module(Box::new(legacy::Mseg::new())),
            ModuleType::Sampler => Self::Module(Box::new(legacy::Sampler::new())),
            ModuleType::Script => Self::Module(Box::new(legacy::ScriptModule::new())),
            ModuleType::AudioScript => Self::Module(Box::new(legacy::AudioScript::new())),
            ModuleType::ModMatrix => Self::Module(Box::new(legacy::ModMatrix::new())),
            ModuleType::SignalMonitor => Self::Module(Box::new(legacy::SignalMonitor::new())),
            ModuleType::LevelMeter => {
                Self::Effect(Box::new(synth_engine::visualizers::LevelMeter::new()))
            }
            ModuleType::Oscilloscope => {
                Self::Effect(Box::new(synth_engine::visualizers::Oscilloscope::new()))
            }
            ModuleType::SpectrumAnalyzer => {
                Self::Effect(Box::new(synth_engine::visualizers::SpectrumAnalyzer::new()))
            }
            ModuleType::Noise => Self::Module(Box::new(legacy::NoiseGenerator::new())),
            ModuleType::Oscillator => Self::Module(Box::new(legacy::Oscillator::new())),
            ModuleType::StereoOutput => Self::Module(Box::new(legacy::StereoOutput::new())),
            ModuleType::WavetableOsc => Self::Module(Box::new(legacy::WavetableOsc::new())),
            ModuleType::Chorus => Self::Effect(Box::new(effects::Chorus::new())),
            ModuleType::Compressor => Self::Effect(Box::new(effects::Compressor::new())),
            ModuleType::Delay => Self::Effect(Box::new(effects::Delay::new())),
            ModuleType::Waveshaper => Self::Effect(Box::new(effects::Waveshaper::new())),
            ModuleType::Phaser => Self::Effect(Box::new(effects::Phaser::new())),
            ModuleType::Univibe => Self::Effect(Box::new(effects::Univibe::new())),
            ModuleType::Flanger => Self::Effect(Box::new(effects::Flanger::new())),
            ModuleType::EnsembleChorus => Self::Effect(Box::new(effects::EnsembleChorus::new())),
            ModuleType::TransientShaper => Self::Effect(Box::new(effects::TransientShaper::new())),
            ModuleType::CrossoverSplitter => {
                Self::Effect(Box::new(effects::CrossoverSplitter::new()))
            }
            ModuleType::FrequencyShifter => {
                Self::Effect(Box::new(effects::FrequencyShifter::new()))
            }
            ModuleType::ModalResonator => Self::Effect(Box::new(effects::ModalResonator::new())),
            ModuleType::BbdDelay => Self::Effect(Box::new(effects::BbdDelay::new())),
            ModuleType::ReverseGateReverb => {
                Self::Effect(Box::new(effects::ReverseGateReverb::new()))
            }
            ModuleType::GranularFx => Self::Effect(Box::new(effects::GranularFx::new())),
            ModuleType::ShimmerReverb => Self::Effect(Box::new(effects::ShimmerReverb::new())),
            ModuleType::Vocoder => Self::Effect(Box::new(effects::Vocoder::new())),
            ModuleType::MidSide => Self::Effect(Box::new(effects::MidSide::new())),
            ModuleType::TiltEq => Self::Effect(Box::new(effects::TiltEq::new())),
            ModuleType::Distortion => Self::Effect(Box::new(effects::Distortion::new())),
            ModuleType::Eq => Self::Effect(Box::new(effects::Eq::new())),
            ModuleType::Limiter => Self::Effect(Box::new(effects::Limiter::new())),
            ModuleType::Reverb => Self::Effect(Box::new(effects::Reverb::new())),
        }
    }
    pub(crate) fn descriptor(&self) -> ModuleDescriptor {
        match self {
            Self::Module(value) => value.descriptor(),
            Self::Effect(value) => value.descriptor(),
        }
    }
    pub(crate) fn params(&self) -> Vec<Param> {
        match self {
            Self::Module(value) => value.get_params(),
            Self::Effect(value) => value.get_params(),
        }
    }
    pub(crate) fn set(&mut self, parameter: Param) {
        match self {
            Self::Module(value) => value.set_param(parameter),
            Self::Effect(value) => value.set_param(parameter),
        }
    }
    /// Read actual dormant MSEG state without activating or resetting it.
    pub(crate) fn materialize(&mut self, kind: ModuleType) -> Vec<Param> {
        let mut result = self.params();
        if kind == ModuleType::Mseg {
            result.retain(|parameter| {
                !matches!(
                    parameter,
                    Param::Mseg(
                        MsegParam::SegmentTime(..)
                            | MsegParam::SegmentLevel(..)
                            | MsegParam::SegmentCurve(..)
                    )
                )
            });
            let Self::Module(module) = self else {
                unreachable!()
            };
            for slot in 0..16_u8 {
                for template in [
                    Param::Mseg(MsegParam::SegmentTime(slot, synth_core::Seconds::ZERO)),
                    Param::Mseg(MsegParam::SegmentLevel(
                        slot,
                        synth_core::NormalizedValue::MIN,
                    )),
                    Param::Mseg(MsegParam::SegmentCurve(
                        slot,
                        synth_core::BipolarValue::CENTER,
                    )),
                ] {
                    let raw = module.get_param(&template).unwrap();
                    assert!(raw.is_finite());
                    let parameter = template.with_f32(raw);
                    assert_eq!(parameter.as_f32().to_bits(), raw.to_bits());
                    result.push(parameter);
                }
            }
        }
        result
    }
}
