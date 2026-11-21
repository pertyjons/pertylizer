//! Immutable authored settings for stereo inserts. The compiler validates effect-specific ranges.
/// Authored Waveshaper insert settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveshaperSettings {
    /// Shaping curve.
    pub curve: synth_core::WaveshaperCurve,
    /// Drive amount.
    pub drive: crate::quantities::NormalizedLevel,
    /// DC offset before shaping.
    pub bias: crate::controller::BipolarLevel,
    /// Curve asymmetry.
    pub symmetry: crate::controller::BipolarLevel,
    /// Wet proportion.
    pub mix: crate::quantities::NormalizedLevel,
}

/// Authored Phaser insert settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserSettings {
    /// Modulator frequency.
    pub rate: synth_core::Hertz,
    /// Modulation depth.
    pub depth: crate::quantities::NormalizedLevel,
    /// Feedback proportion.
    pub feedback: crate::controller::BipolarLevel,
    /// Sweep center frequency.
    pub center_freq: synth_core::Hertz,
    /// Wet proportion.
    pub mix: crate::quantities::NormalizedLevel,
}

/// Authored Univibe insert settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnivibeSettings {
    /// Modulator frequency.
    pub rate: synth_core::Hertz,
    /// Modulation depth.
    pub depth: crate::quantities::NormalizedLevel,
    /// Feedback proportion.
    pub feedback: crate::quantities::NormalizedLevel,
    /// Wet proportion.
    pub mix: crate::quantities::NormalizedLevel,
}

/// Authored Flanger insert settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlangerSettings {
    /// Modulator frequency.
    pub rate: synth_core::Hertz,
    /// Modulation depth.
    pub depth: crate::quantities::NormalizedLevel,
    /// Feedback proportion.
    pub feedback: crate::controller::BipolarLevel,
    /// Base delay in milliseconds.
    pub delay: synth_core::Milliseconds,
    /// Wet proportion.
    pub mix: crate::quantities::NormalizedLevel,
}

/// Authored EnsembleChorus insert settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnsembleChorusSettings {
    /// Modulator frequency.
    pub rate: synth_core::Hertz,
    /// Modulation depth.
    pub depth: synth_core::Milliseconds,
    /// Base delay in milliseconds.
    pub base_delay: synth_core::Milliseconds,
    /// Wet proportion.
    pub mix: crate::quantities::NormalizedLevel,
    /// Tone filter control.
    pub tone: crate::quantities::NormalizedLevel,
    /// BBD noise amount.
    pub noise: crate::quantities::NormalizedLevel,
    /// Stereo field width.
    pub stereo_width: crate::quantities::NormalizedLevel,
    /// Active chorus voices.
    pub voices: synth_core::VoiceCount,
}

/// Authored TransientShaper settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperSettings {
    /// Attack control.
    pub attack: synth_core::Decibels,
    /// Sustain control.
    pub sustain: synth_core::Decibels,
    /// Sensitivity control.
    pub sensitivity: synth_core::NormalizedValue,
    /// Window control.
    pub window: synth_core::Milliseconds,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored CrossoverSplitter settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverSplitterSettings {
    /// Frequency control.
    pub frequency: synth_core::Hertz,
    /// Low gain control.
    pub low_gain: synth_core::NormalizedValue,
    /// High gain control.
    pub high_gain: synth_core::NormalizedValue,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored FrequencyShifter settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyShifterSettings {
    /// Shift control.
    pub shift: synth_core::Hertz,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
    /// Mode control.
    pub mode: synth_core::NormalizedValue,
}

/// Authored ModalResonator settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalResonatorSettings {
    /// Base note control.
    pub base_note: synth_core::MidiNote,
    /// Spread control.
    pub spread: synth_core::NormalizedValue,
    /// Modes control.
    pub modes: synth_core::VoiceCount,
    /// Decay control.
    pub decay: synth_core::NormalizedValue,
    /// Brightness control.
    pub brightness: synth_core::NormalizedValue,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored BbdDelay settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdDelaySettings {
    /// Time control.
    pub time: synth_core::Seconds,
    /// Feedback control.
    pub feedback: synth_core::NormalizedValue,
    /// Tone control.
    pub tone: synth_core::NormalizedValue,
    /// Wow flutter control.
    pub wow_flutter: synth_core::NormalizedValue,
    /// Clock noise control.
    pub clock_noise: synth_core::NormalizedValue,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored ReverseGateReverb settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverseGateReverbSettings {
    /// Window control.
    pub window: synth_core::Milliseconds,
    /// Mode control.
    pub mode: synth_core::ReverseGateMode,
    /// Trigger control.
    pub trigger: synth_core::ReverseGateTrigger,
    /// Threshold control.
    pub threshold: synth_core::Decibels,
    /// Gate time control.
    pub gate_time: synth_core::Milliseconds,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored GranularFx settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularFxSettings {
    /// Buffer control.
    pub buffer: synth_core::Seconds,
    /// Grain size control.
    pub grain_size: synth_core::Milliseconds,
    /// Density control.
    pub density: synth_core::NormalizedValue,
    /// Position control.
    pub position: synth_core::NormalizedValue,
    /// Pos spread control.
    pub pos_spread: synth_core::NormalizedValue,
    /// Pitch spread control.
    pub pitch_spread: synth_core::NormalizedValue,
    /// Pan spread control.
    pub pan_spread: synth_core::NormalizedValue,
    /// Freeze control.
    pub freeze: bool,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

impl GranularFxSettings {
    /// Draw the V1 grain speed from a uniform pitch offset spanning up to one octave.
    pub(crate) fn next_grain_speed(&self, noise: &mut synth_core::NoiseState) -> f32 {
        let octave_offset =
            synth_core::NoiseState::next_bipolar(noise) * self.pitch_spread.as_f32();
        2.0_f32.powf(octave_offset)
    }
}

/// Authored ShimmerReverb settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShimmerReverbSettings {
    /// Room size control.
    pub room_size: synth_core::NormalizedValue,
    /// Decay control.
    pub decay: synth_core::NormalizedValue,
    /// Damping control.
    pub damping: synth_core::NormalizedValue,
    /// Pre delay control.
    pub pre_delay: synth_core::Seconds,
    /// Pitch control.
    pub pitch: synth_core::Semitones,
    /// Shimmer control.
    pub shimmer: synth_core::NormalizedValue,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored Vocoder settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderSettings {
    /// Order control.
    pub order: synth_core::NormalizedValue,
    /// Window size control.
    pub window_size: synth_core::Milliseconds,
    /// Mix control.
    pub mix: synth_core::NormalizedValue,
}

/// Authored PhaseVocoder settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseVocoderSettings {
    /// Fft size.
    pub fft_size: synth_core::FftSizeOption,
    /// Mix.
    pub mix: synth_core::NormalizedValue,
    /// Freeze.
    pub freeze: bool,
    /// Pitch shift.
    pub pitch_shift: synth_core::Semitones,
}

/// Authored SpectralBlur settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralBlurSettings {
    /// Fft size.
    pub fft_size: synth_core::FftSizeOption,
    /// Mix.
    pub mix: synth_core::NormalizedValue,
    /// Freeze.
    pub freeze: bool,
    /// Blur time.
    pub blur_time: synth_core::NormalizedValue,
    /// Blur freq.
    pub blur_freq: synth_core::NormalizedValue,
}

/// Authored partitioned convolution controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvolverSettings {
    /// Ir type.
    pub ir_type: synth_core::ImpulseResponse,
    /// Mix.
    pub mix: synth_core::NormalizedValue,
    /// Pre delay.
    pub pre_delay: synth_core::Milliseconds,
    /// Decay.
    pub decay: synth_core::DecayTrim,
    /// Brightness.
    pub brightness: synth_core::NormalizedValue,
    /// Dynamic.
    pub dynamic: synth_core::NormalizedValue,
}
