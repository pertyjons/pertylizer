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
