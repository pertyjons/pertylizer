//! Reference-free authored configurations, not renderer admission or V1 conversion.
//! Physical values may exceed an initial renderer's supported execution subset.

#[path = "snapshot_storage/native.rs"]
mod snapshot_backing;

mod decimal;
mod values;
use crate::{
    sampling::UnitValue,
    values::{AuthoredCents, BipolarAmount, Frequency, GlideTime, LinearGain, ModulationRate, Pan},
};
use serde::{Deserialize, Serialize};
use synth_core::{
    Octaves,
    params::{
        DelayMode, DistortionMode, FilterMode, FilterModel, LfoWaveform, NoiseType, WavetableSelect,
    },
};
use thiserror::Error;
pub use values::{
    AuthoredBeatDivision, AuthoredDecibels, AuthoredMilliseconds, AuthoredSeconds, BbdTime,
    ChorusVoiceCount, CompressionRatio, ContinuousBitDepth, CrossoverFrequency, CurveShape,
    DriftRate, EnsembleDelay, EnsembleDepth, EnsembleRate, EnsembleVoices, FlangerDelay,
    FollowerAttack, FollowerRelease, FormantCutoff, GateTime, GrainBufferTime, GrainSize,
    LadderCutoff, MidSideGain, ModalModes, ModalNote, MsegActiveCount, MsegSegmentSlot, PhaseCycle,
    PhaserCenter, QualityFactor, ReverseThreshold, ReverseWindow, RingFrequency, ShiftFrequency,
    ShimmerPitch, ShimmerPreDelay, SignedAmplitude, SweepFeedback, SweepRate, TiltCenterFrequency,
    TimeMultiplier, TransientGain, TransientWindow, VibeFeedback, VibeRate, VocoderWindow,
    VoiceFrequency, VoiceLevel,
};
pub(crate) use values::{BbdSecondsToken, DriftHertzToken};

// Only explicitly reference-free values can enter the scalar copy helper.
// A later persistent ID/reference field must acquire its own classified walker.
trait PlainNativeValue: Clone {}
macro_rules! plain {
    ($($ty:ty),+ $(,)?) => { $(impl PlainNativeValue for $ty {})+ };
}
plain!(
    bool,
    Octaves,
    DelayMode,
    DistortionMode,
    FilterMode,
    FilterModel,
    LfoWaveform,
    NoiseType,
    WavetableSelect,
    UnitValue,
    AuthoredCents,
    BipolarAmount,
    Frequency,
    GlideTime,
    LinearGain,
    ModulationRate,
    Pan,
    AuthoredBeatDivision,
    AuthoredDecibels,
    AuthoredMilliseconds,
    AuthoredSeconds,
    ChorusVoiceCount,
    CompressionRatio,
    ContinuousBitDepth,
    CurveShape,
    MsegActiveCount,
    MsegSegmentSlot,
    PhaseCycle,
    QualityFactor,
    SignedAmplitude,
    synth_core::WaveshaperCurve,
    SweepRate,
    SweepFeedback,
    PhaserCenter,
    VibeRate,
    VibeFeedback,
    FlangerDelay,
    EnsembleRate,
    EnsembleDepth,
    EnsembleDelay,
    EnsembleVoices,
    TransientGain,
    TransientWindow,
    CrossoverFrequency,
    ShiftFrequency,
    BbdTime,
    ReverseWindow,
    ReverseThreshold,
    GateTime,
    GrainBufferTime,
    GrainSize,
    ShimmerPreDelay,
    ShimmerPitch,
    ModalNote,
    ModalModes,
    VocoderWindow,
    synth_core::ReverseGateMode,
    synth_core::ReverseGateTrigger,
    VoiceFrequency,
    VoiceLevel,
    RingFrequency,
    LadderCutoff,
    FormantCutoff,
    FollowerAttack,
    FollowerRelease,
    DriftRate,
    synth_core::SubOscWaveform,
    synth_core::SubOscOctave,
    synth_core::MechanicalNoiseType,
    synth_core::Waveform,
    MidSideGain,
    TiltCenterFrequency,
    TimeMultiplier
);
impl<T: PlainNativeValue, const N: usize> PlainNativeValue for [T; N] {}
fn clone_plain<T: PlainNativeValue>(value: &T) -> T {
    value.clone()
}
macro_rules! definition {
    ($name:ident { $($field:ident:$ty:ty),+ $(,)? }) => {
        #[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field:$ty),+ }
        crate::snapshot_storage::fields!($name { $($field),+ });
        impl $name {
            pub(crate) fn copy_authoring(&self)->Self { Self { $($field:clone_plain(&self.$field)),+ } }
        }
        impl PlainNativeValue for $name {}
    };
}
// Authored observation settings only. peak_hold is peak retention in seconds.
// For both waveform views, time_scale is the complete capture-window duration
// in seconds, never seconds per grid division. A zero window is retained for
// editing but requires a host diagnostic instead of an empty capture.
// trigger_level is a normalized knob: threshold = 2 * trigger_level - 1 on the
// pre-display-gain left input sample; 0.5 selects a zero-crossing trigger.
// gain scales only displayed waveform/spectrum magnitudes, never audible audio.
// Initially frozen means a new host subscription starts paused; captured frames,
// current pause state and peaks are never serialized.
definition!(LevelMeterDefinition {
    peak_hold: AuthoredSeconds
});
definition!(OscilloscopeDefinition {
    time_scale: AuthoredSeconds,
    gain: LinearGain,
    trigger_level: UnitValue,
    initially_frozen: bool
});
definition!(SignalMonitorDefinition {
    time_scale: AuthoredSeconds,
    gain: LinearGain,
    trigger_level: UnitValue,
    initially_frozen: bool
});
definition!(SpectrumAnalyzerDefinition { gain: LinearGain });
definition!(AudioInputDefinition { level: LinearGain });
definition!(ChorusDefinition {
    rate: ModulationRate,
    depth: UnitValue,
    mix: UnitValue,
    voices: ChorusVoiceCount
});
definition!(CompressorDefinition {
    threshold: AuthoredDecibels,
    ratio: CompressionRatio,
    attack: AuthoredMilliseconds,
    release: AuthoredMilliseconds,
    makeup: AuthoredDecibels,
    mix: UnitValue,
    sidechain_enabled: bool,
    sidechain_filter: Frequency
});
definition!(DelayDefinition {
    mode: DelayMode,
    time_left: AuthoredSeconds,
    time_right: AuthoredSeconds,
    feedback: UnitValue,
    mix: UnitValue,
    high_cut_position: UnitValue,
    tempo_sync: bool,
    sync_division: AuthoredBeatDivision
});
definition!(WaveshaperDefinition {
    curve: synth_core::WaveshaperCurve,
    drive: UnitValue,
    bias: BipolarAmount,
    symmetry: BipolarAmount,
    mix: UnitValue
});
definition!(PhaserDefinition {
    rate: SweepRate,
    depth: UnitValue,
    feedback: SweepFeedback,
    center_freq: PhaserCenter,
    mix: UnitValue
});
definition!(UnivibeDefinition {
    rate: VibeRate,
    depth: UnitValue,
    feedback: VibeFeedback,
    mix: UnitValue
});
definition!(FlangerDefinition {
    rate: SweepRate,
    depth: UnitValue,
    feedback: SweepFeedback,
    delay: FlangerDelay,
    mix: UnitValue
});
definition!(EnsembleChorusDefinition {
    rate: EnsembleRate,
    depth: EnsembleDepth,
    base_delay: EnsembleDelay,
    mix: UnitValue,
    tone: UnitValue,
    noise: UnitValue,
    stereo_width: UnitValue,
    voices: EnsembleVoices
});
definition!(TransientShaperDefinition {
    attack: TransientGain,
    sustain: TransientGain,
    sensitivity: UnitValue,
    window: TransientWindow,
    mix: UnitValue
});
definition!(CrossoverSplitterDefinition {
    frequency: CrossoverFrequency,
    low_gain: UnitValue,
    high_gain: UnitValue,
    mix: UnitValue
});
definition!(FrequencyShifterDefinition {
    shift: ShiftFrequency,
    mix: UnitValue,
    mode: UnitValue
});
definition!(ModalResonatorDefinition {
    base_note: ModalNote,
    spread: UnitValue,
    modes: ModalModes,
    decay: UnitValue,
    brightness: UnitValue,
    mix: UnitValue
});
definition!(BbdDelayDefinition {
    time: BbdTime,
    feedback: VibeFeedback,
    tone: UnitValue,
    wow_flutter: UnitValue,
    clock_noise: UnitValue,
    mix: UnitValue
});
definition!(ReverseGateReverbDefinition {
    window: ReverseWindow,
    mode: synth_core::ReverseGateMode,
    trigger: synth_core::ReverseGateTrigger,
    threshold: ReverseThreshold,
    gate_time: GateTime,
    mix: UnitValue
});
definition!(GranularFxDefinition {
    buffer: GrainBufferTime,
    grain_size: GrainSize,
    density: UnitValue,
    position: UnitValue,
    pos_spread: UnitValue,
    pitch_spread: UnitValue,
    pan_spread: UnitValue,
    freeze: bool,
    mix: UnitValue
});
definition!(ShimmerReverbDefinition {
    room_size: UnitValue,
    decay: UnitValue,
    damping: UnitValue,
    pre_delay: ShimmerPreDelay,
    pitch: ShimmerPitch,
    shimmer: UnitValue,
    mix: UnitValue
});
definition!(VocoderDefinition {
    order: UnitValue,
    window_size: VocoderWindow,
    mix: UnitValue
});
definition!(SubOscillatorDefinition {
    waveform: synth_core::SubOscWaveform,
    octave: synth_core::SubOscOctave,
    level: VoiceLevel,
    glide_time: GlideTime
});
definition!(AdditiveOscDefinition {
    tilt: UnitValue,
    odd_even: UnitValue,
    brightness: UnitValue,
    stretch: UnitValue,
    randomize: UnitValue,
    level: UnitValue,
    glide_time: GlideTime
});
definition!(AmFormantDefinition {
    vowel: UnitValue,
    carrier_ratio: UnitValue,
    depth: UnitValue,
    level: UnitValue
});
definition!(MechanicalNoiseDefinition {
    noise_type: synth_core::MechanicalNoiseType,
    duration: AuthoredMilliseconds,
    cutoff: VoiceFrequency,
    vel_sens: UnitValue,
    level: SignedAmplitude
});
definition!(RingModDefinition {
    carrier_freq: RingFrequency,
    carrier_wave: synth_core::Waveform,
    mix: UnitValue,
    freq_ratio: UnitValue,
    key_track: UnitValue
});
definition!(LadderFilterDefinition {
    cutoff: LadderCutoff,
    resonance: UnitValue,
    drive: SignedAmplitude
});
definition!(FormantFilterDefinition {
    vowel: UnitValue,
    cutoff: FormantCutoff,
    resonance: UnitValue,
    mix: UnitValue
});
definition!(BodyResonanceDefinition {
    freq: VoiceFrequency,
    resonance: UnitValue,
    size: UnitValue,
    bright: UnitValue,
    mix: UnitValue
});
definition!(EnvelopeFollowerDefinition {
    attack: FollowerAttack,
    release: FollowerRelease,
    sensitivity: UnitValue
});
definition!(DriftGeneratorDefinition {
    rate: DriftRate,
    depth: UnitValue,
    smoothness: UnitValue
});
definition!(MidSideDefinition {
    width: UnitValue,
    mid_gain: MidSideGain,
    side_gain: MidSideGain,
    rotation: BipolarAmount,
    mix: UnitValue
});
definition!(TiltEqDefinition {
    tilt: BipolarAmount,
    center_freq: TiltCenterFrequency,
    mix: UnitValue
});
definition!(DistortionDefinition {
    mode: DistortionMode,
    drive: UnitValue,
    tone: UnitValue,
    mix: UnitValue,
    bit_depth: ContinuousBitDepth
});
definition!(EnvelopeDefinition {
    attack: AuthoredSeconds,
    decay: AuthoredSeconds,
    sustain: UnitValue,
    release: AuthoredSeconds,
    time_scale: TimeMultiplier,
    attack_curve: CurveShape,
    decay_curve: CurveShape,
    release_curve: CurveShape,
    velocity_sensitivity: UnitValue
});
definition!(EqDefinition {
    low_frequency: Frequency,
    low_gain: AuthoredDecibels,
    mid_frequency: Frequency,
    mid_gain: AuthoredDecibels,
    mid_q: QualityFactor,
    high_frequency: Frequency,
    high_gain: AuthoredDecibels,
    mix: UnitValue
});
definition!(FilterDefinition {
    mode: FilterMode,
    cutoff: Frequency,
    resonance: UnitValue,
    key_tracking: UnitValue,
    drive: LinearGain,
    envelope_amount: BipolarAmount,
    cutoff_mod: BipolarAmount,
    model: FilterModel,
    morph: UnitValue
});
definition!(LfoDefinition {
    waveform: LfoWaveform,
    rate: ModulationRate,
    depth: UnitValue,
    phase: PhaseCycle,
    tempo_sync: bool,
    sync_division: AuthoredBeatDivision,
    retrigger: bool
});
definition!(LimiterDefinition {
    ceiling: AuthoredDecibels,
    look_ahead: AuthoredMilliseconds,
    release: AuthoredMilliseconds,
    mix: UnitValue
});
definition!(MixerDefinition {
    // Fixed domain tuple: index N-1 is declared parameter input_N / port inN.
    // These are parameter roles, not allocated entities or presentation order.
    input_levels: [SignedAmplitude; 8],
    master: LinearGain,
    mute: bool,
    limiter_enabled: bool
});
definition!(NoiseDefinition {
    noise_type: NoiseType,
    level: LinearGain
});
definition!(ReverbDefinition {
    room_size: UnitValue,
    pre_delay: AuthoredSeconds,
    damping: UnitValue,
    width: UnitValue,
    mix: UnitValue,
    decay: UnitValue,
    diffusion: UnitValue,
    low_cut: Frequency
});
definition!(StereoOutputDefinition {
    level: LinearGain,
    pan: Pan,
    mute: bool,
    limiter_enabled: bool,
    dither: bool
});
definition!(WavetableOscillatorDefinition {
    table: WavetableSelect,
    position: UnitValue,
    detune: AuthoredCents,
    octave: Octaves,
    level: LinearGain,
    glide_time: GlideTime
});

definition!(MsegSegment {
    slot: MsegSegmentSlot,
    time: AuthoredSeconds,
    level: UnitValue,
    curve: CurveShape
});

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MsegFields {
    active_count: MsegActiveCount,
    sustain_segment: MsegSegmentSlot,
    loop_start: MsegSegmentSlot,
    loop_end: MsegSegmentSlot,
    loop_enabled: bool,
    time_scale: TimeMultiplier,
    segments: [MsegSegment; 16],
}
/// Sixteen predefined node-local parameter addresses, independent of storage order.
/// Inactive sustain/loop addresses and inverted loops are valid authored intent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "MsegFields", into = "MsegFields")]
#[must_use]
pub struct MsegDefinition(MsegFields);
impl MsegDefinition {
    pub fn new(
        active_count: MsegActiveCount,
        sustain_segment: MsegSegmentSlot,
        loop_start: MsegSegmentSlot,
        loop_end: MsegSegmentSlot,
        loop_enabled: bool,
        time_scale: TimeMultiplier,
        segments: [MsegSegment; 16],
    ) -> Result<Self, NativeConfigurationError> {
        MsegFields {
            active_count,
            sustain_segment,
            loop_start,
            loop_end,
            loop_enabled,
            time_scale,
            segments,
        }
        .try_into()
    }
    pub const fn active_count(&self) -> MsegActiveCount {
        self.0.active_count
    }
    pub const fn sustain_segment(&self) -> MsegSegmentSlot {
        self.0.sustain_segment
    }
    pub const fn loop_start(&self) -> MsegSegmentSlot {
        self.0.loop_start
    }
    pub const fn loop_end(&self) -> MsegSegmentSlot {
        self.0.loop_end
    }
    pub const fn loop_enabled(&self) -> bool {
        self.0.loop_enabled
    }
    pub const fn time_scale(&self) -> TimeMultiplier {
        self.0.time_scale
    }
    pub const fn segments(&self) -> &[MsegSegment; 16] {
        &self.0.segments
    }
    pub(crate) fn copy_authoring(&self) -> Self {
        let MsegFields {
            active_count,
            sustain_segment,
            loop_start,
            loop_end,
            loop_enabled,
            time_scale,
            segments,
        } = &self.0;
        Self(MsegFields {
            active_count: clone_plain(active_count),
            sustain_segment: clone_plain(sustain_segment),
            loop_start: clone_plain(loop_start),
            loop_end: clone_plain(loop_end),
            loop_enabled: clone_plain(loop_enabled),
            time_scale: clone_plain(time_scale),
            segments: std::array::from_fn(|i| segments[i].copy_authoring()),
        })
    }
}
impl TryFrom<MsegFields> for MsegDefinition {
    type Error = NativeConfigurationError;
    fn try_from(mut fields: MsegFields) -> Result<Self, Self::Error> {
        fields.segments.sort_by_key(|s| s.slot);
        for pair in fields.segments.windows(2) {
            // windows(2) proves both positions exist; all addresses are in 0..16.
            if pair[0].slot == pair[1].slot {
                return Err(NativeConfigurationError::DuplicateMsegSlot(pair[0].slot));
            }
        }
        Ok(Self(fields))
    }
}
impl From<MsegDefinition> for MsegFields {
    fn from(value: MsegDefinition) -> Self {
        value.0
    }
}
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum NativeConfigurationError {
    #[error("MSEG repeats fixed parameter slot {0:?}")]
    DuplicateMsegSlot(MsegSegmentSlot),
}

/// Static segment parameter roles; these are not independently allocated entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsegSegmentParameter {
    Time,
    Level,
    Curve,
}
impl MsegSegmentSlot {
    /// Construct the declared descriptor key off the audio thread.
    pub fn parameter_key(
        self,
        parameter: MsegSegmentParameter,
    ) -> Result<crate::values::ParameterKey, crate::values::ValueError> {
        let suffix = match parameter {
            MsegSegmentParameter::Time => "time",
            MsegSegmentParameter::Level => "level",
            MsegSegmentParameter::Curve => "curve",
        };
        crate::values::ParameterKey::try_from(format!("seg{}_{}", self.as_u8(), suffix))
    }
}
