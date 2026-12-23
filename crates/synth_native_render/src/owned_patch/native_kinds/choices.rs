//! Maps authored choices to engine choices.
use super::*;

pub(super) fn map_filter_mode(v: FilterMode) -> ev::FilterMode {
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

pub(super) fn map_filter_model(v: FilterModel) -> ev::FilterModel {
    match v {
        FilterModel::Standard => ev::FilterModel::Standard,
        FilterModel::Fluid => ev::FilterModel::Fluid,
        FilterModel::Screamer => ev::FilterModel::Screamer,
        FilterModel::Acid => ev::FilterModel::Acid,
        FilterModel::Karlsen => ev::FilterModel::Karlsen,
    }
}

pub(super) fn map_sub_osc_waveform(
    v: synth_project_v2::choices::SubOscWaveform,
) -> ev::SubOscWaveform {
    match v {
        synth_project_v2::choices::SubOscWaveform::Sine => ev::SubOscWaveform::Sine,
        synth_project_v2::choices::SubOscWaveform::Triangle => ev::SubOscWaveform::Triangle,
        synth_project_v2::choices::SubOscWaveform::Sawtooth => ev::SubOscWaveform::Sawtooth,
        synth_project_v2::choices::SubOscWaveform::Square => ev::SubOscWaveform::Square,
        synth_project_v2::choices::SubOscWaveform::Pulse25 => ev::SubOscWaveform::Pulse25,
        synth_project_v2::choices::SubOscWaveform::DsfSaw => ev::SubOscWaveform::DsfSaw,
    }
}

pub(super) fn map_sub_osc_octave(v: synth_project_v2::choices::SubOscOctave) -> ev::SubOscOctave {
    match v {
        synth_project_v2::choices::SubOscOctave::MinusOne => ev::SubOscOctave::MinusOne,
        synth_project_v2::choices::SubOscOctave::MinusTwo => ev::SubOscOctave::MinusTwo,
    }
}

pub(super) fn map_waveform(v: synth_project_v2::choices::Waveform) -> ev::Waveform {
    match v {
        synth_project_v2::choices::Waveform::Sine => ev::Waveform::Sine,
        synth_project_v2::choices::Waveform::Triangle => ev::Waveform::Triangle,
        synth_project_v2::choices::Waveform::Sawtooth => ev::Waveform::Sawtooth,
        synth_project_v2::choices::Waveform::Square => ev::Waveform::Square,
        synth_project_v2::choices::Waveform::Pulse => ev::Waveform::Pulse,
        synth_project_v2::choices::Waveform::DsfSaw => ev::Waveform::DsfSaw,
    }
}

pub(super) fn map_mechanical_noise_type(
    v: synth_project_v2::choices::MechanicalNoiseType,
) -> ev::MechanicalNoiseType {
    match v {
        synth_project_v2::choices::MechanicalNoiseType::KeyDown => ev::MechanicalNoiseType::KeyDown,
        synth_project_v2::choices::MechanicalNoiseType::KeyUp => ev::MechanicalNoiseType::KeyUp,
        synth_project_v2::choices::MechanicalNoiseType::Pedal => ev::MechanicalNoiseType::Pedal,
        synth_project_v2::choices::MechanicalNoiseType::Hammer => ev::MechanicalNoiseType::Hammer,
    }
}

pub(super) fn map_easing_curve(v: synth_project_v2::choices::EasingCurve) -> ev::EasingCurve {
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

pub(super) fn map_kinetic_loop_mode(
    v: synth_project_v2::choices::KineticLoopMode,
) -> ev::KineticLoopMode {
    match v {
        synth_project_v2::choices::KineticLoopMode::OneShot => ev::KineticLoopMode::OneShot,
        synth_project_v2::choices::KineticLoopMode::Loop => ev::KineticLoopMode::Loop,
        synth_project_v2::choices::KineticLoopMode::PingPong => ev::KineticLoopMode::PingPong,
    }
}

pub(super) fn map_chaotic_system(v: synth_project_v2::choices::ChaoticSystem) -> ev::ChaoticSystem {
    match v {
        synth_project_v2::choices::ChaoticSystem::Rossler => ev::ChaoticSystem::Rossler,
        synth_project_v2::choices::ChaoticSystem::Lorenz => ev::ChaoticSystem::Lorenz,
    }
}

pub(super) fn map_math_algo(v: synth_project_v2::choices::MathAlgo) -> ev::MathAlgo {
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

pub(super) fn map_polarity(v: synth_project_v2::choices::Polarity) -> ev::Polarity {
    match v {
        synth_project_v2::choices::Polarity::Normal => ev::Polarity::Normal,
        synth_project_v2::choices::Polarity::Inverted => ev::Polarity::Inverted,
    }
}

pub(super) fn map_turing_scale(v: synth_project_v2::choices::TuringScale) -> ev::TuringScale {
    match v {
        synth_project_v2::choices::TuringScale::Chromatic => ev::TuringScale::Chromatic,
        synth_project_v2::choices::TuringScale::Major => ev::TuringScale::Major,
        synth_project_v2::choices::TuringScale::Minor => ev::TuringScale::Minor,
        synth_project_v2::choices::TuringScale::Pentatonic => ev::TuringScale::Pentatonic,
    }
}

pub(super) fn map_grain_window(v: synth_project_v2::choices::GrainWindow) -> ev::GrainWindow {
    match v {
        synth_project_v2::choices::GrainWindow::Hann => ev::GrainWindow::Hann,
        synth_project_v2::choices::GrainWindow::Gaussian => ev::GrainWindow::Gaussian,
        synth_project_v2::choices::GrainWindow::Trapezoid => ev::GrainWindow::Trapezoid,
    }
}

pub(super) fn map_grain_source(v: synth_project_v2::choices::GrainSource) -> ev::GrainSource {
    match v {
        synth_project_v2::choices::GrainSource::Saw => ev::GrainSource::Saw,
        synth_project_v2::choices::GrainSource::Sine => ev::GrainSource::Sine,
        synth_project_v2::choices::GrainSource::Square => ev::GrainSource::Square,
        synth_project_v2::choices::GrainSource::Triangle => ev::GrainSource::Triangle,
        synth_project_v2::choices::GrainSource::Noise => ev::GrainSource::Noise,
    }
}

pub(super) fn map_sid_model(v: synth_project_v2::choices::SidModel) -> ev::SidModel {
    match v {
        synth_project_v2::choices::SidModel::Mos6581 => ev::SidModel::Mos6581,
        synth_project_v2::choices::SidModel::Mos8580 => ev::SidModel::Mos8580,
    }
}

pub(super) fn map_sid_clock(v: synth_project_v2::choices::SidClock) -> ev::SidClock {
    match v {
        synth_project_v2::choices::SidClock::Pal => ev::SidClock::Pal,
        synth_project_v2::choices::SidClock::Ntsc => ev::SidClock::Ntsc,
    }
}

pub(super) fn map_sid_quality(v: synth_project_v2::choices::SidQuality) -> ev::SidQuality {
    match v {
        synth_project_v2::choices::SidQuality::Fast => ev::SidQuality::Fast,
        synth_project_v2::choices::SidQuality::High => ev::SidQuality::High,
    }
}

pub(super) fn map_oscillator_waveform(v: Waveform) -> ev::OscillatorWaveform {
    match v {
        Waveform::Sine => ev::OscillatorWaveform::Sine,
        Waveform::Triangle => ev::OscillatorWaveform::Triangle,
        Waveform::Sawtooth => ev::OscillatorWaveform::Sawtooth,
        Waveform::Square => ev::OscillatorWaveform::Square,
        Waveform::Pulse => ev::OscillatorWaveform::Pulse,
        Waveform::DsfSaw => ev::OscillatorWaveform::DsfSaw,
    }
}

pub(super) fn map_oscillator_fm_mode(v: FmMode) -> ev::OscillatorFmMode {
    match v {
        FmMode::Exponential => ev::OscillatorFmMode::Exponential,
        FmMode::Linear => ev::OscillatorFmMode::Linear,
    }
}

pub(super) fn map_oscillator_anti_alias(v: AntiAliasMode) -> ev::OscillatorAntiAlias {
    match v {
        AntiAliasMode::PolyBlep => ev::OscillatorAntiAlias::PolyBlep,
        AntiAliasMode::MinBlep => ev::OscillatorAntiAlias::MinBlep,
        AntiAliasMode::Raw => ev::OscillatorAntiAlias::Raw,
    }
}
