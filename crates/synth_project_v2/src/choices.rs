//! Format-owned persisted catalogue choice enumerations for Core V2.
//!
//! Per ADR-0104 clause 4, `synth_project_v2` owns each choice enum's persisted
//! wire spelling and editor presentation metadata independently of V1 `synth_core`.

use serde::{Deserialize, Serialize};

/// Chaotic system type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ChaoticSystem {
    #[default]
    Rossler,
    Lorenz,
}

impl ChaoticSystem {
    pub const ALL: [Self; 2] = [Self::Rossler, Self::Lorenz];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Rossler => "Rössler",
            Self::Lorenz => "Lorenz",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Rossler => {
                "Rössler attractor — a single-scroll chaotic system with smooth, slowly evolving motion."
            }
            Self::Lorenz => {
                "Lorenz attractor — a two-lobe chaotic system with more turbulent motion."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Rossler => "rossler",
            Self::Lorenz => "lorenz",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|s| s == self).unwrap_or(0)
    }
}

/// Impulse response type (mathematically generated).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ImpulseResponse {
    #[default]
    Plate,
    Room,
    Spring,
    Hall,
}

impl ImpulseResponse {
    pub const ALL: [Self; 4] = [Self::Plate, Self::Room, Self::Spring, Self::Hall];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Plate => "Plate",
            Self::Room => "Room",
            Self::Spring => "Spring",
            Self::Hall => "Hall",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Plate => "plate",
            Self::Room => "room",
            Self::Spring => "spring",
            Self::Hall => "hall",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Plate => "Plate reverb — dense, bright, smooth tail with no early reflections.",
            Self::Room => "Small-room ambience — short, natural reflections.",
            Self::Spring => "Spring reverb — boingy, resonant, vintage character.",
            Self::Hall => "Concert-hall reverb — long, lush, spacious decay.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|i| *i == self).unwrap_or(0)
    }
}

/// Delay modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DelayMode {
    #[default]
    Mono,
    Stereo,
    PingPong,
}

impl DelayMode {
    pub const ALL: [Self; 3] = [Self::Mono, Self::Stereo, Self::PingPong];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Mono => "Mono",
            Self::Stereo => "Stereo",
            Self::PingPong => "Ping-Pong",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Mono => "Single delay line summed to both channels.",
            Self::Stereo => "Independent left and right delay times for a wide image.",
            Self::PingPong => "Echoes bounce alternately between left and right.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::PingPong => "ping_pong",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Distortion types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DistortionMode {
    #[default]
    SoftClip,
    HardClip,
    Tube,
    Foldback,
    Bitcrush,
    /// Variable hardness clipping (arctan-based, continuously adjustable).
    /// Algorithm source: <https://github.com/bdejong/musicdsp/blob/master/source/Effects/104-variable-hardness-clipping-function.rst>
    VariableClip,
}

impl DistortionMode {
    pub const ALL: [Self; 6] = [
        Self::SoftClip,
        Self::HardClip,
        Self::Tube,
        Self::Foldback,
        Self::Bitcrush,
        Self::VariableClip,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::SoftClip => "Soft Clip",
            Self::HardClip => "Hard Clip",
            Self::Tube => "Tube",
            Self::Foldback => "Foldback",
            Self::Bitcrush => "Bitcrush",
            Self::VariableClip => "Variable",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::SoftClip => "Smooth tanh-style saturation — warm, gentle overdrive.",
            Self::HardClip => "Abrupt clipping at the ceiling — harsh, buzzy edge.",
            Self::Tube => "Asymmetric tube-style saturation — warm, even-harmonic grit.",
            Self::Foldback => "Folds peaks back on themselves — aggressive, ring-mod-like timbres.",
            Self::Bitcrush => "Reduces bit depth — quantized, lo-fi digital distortion.",
            Self::VariableClip => {
                "Arctan clipping with continuously adjustable hardness — soft to hard via Drive."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::SoftClip => "soft_clip",
            Self::HardClip => "hard_clip",
            Self::Tube => "tube",
            Self::Foldback => "foldback",
            Self::Bitcrush => "bitcrush",
            Self::VariableClip => "variable_clip",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Playback mode for reverse/gate reverb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ReverseGateMode {
    #[default]
    Reverse,
    Gate,
    Stutter,
}

impl ReverseGateMode {
    pub const ALL: [Self; 3] = [Self::Reverse, Self::Gate, Self::Stutter];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Reverse => "Reverse",
            Self::Gate => "Gate",
            Self::Stutter => "Stutter",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Reverse => {
                "Plays the reverb tail backwards — swelling, sucked-in reverse reverb."
            }
            Self::Gate => "Cuts the reverb tail abruptly — the classic gated-reverb snare effect.",
            Self::Stutter => "Re-triggers the captured tail in slices — rhythmic stutter.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Reverse => "reverse",
            Self::Gate => "gate",
            Self::Stutter => "stutter",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Trigger mode for reverse/gate reverb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ReverseGateTrigger {
    #[default]
    Periodic,
    Threshold,
}

impl ReverseGateTrigger {
    pub const ALL: [Self; 2] = [Self::Periodic, Self::Threshold];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Periodic => "Periodic",
            Self::Threshold => "Threshold",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Periodic => "Re-captures the buffer at a fixed time interval.",
            Self::Threshold => "Re-captures when the input level crosses a threshold.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Periodic => "periodic",
            Self::Threshold => "threshold",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Filter types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FilterMode {
    #[default]
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
    Peak,
    LowShelf,
    HighShelf,
}

impl FilterMode {
    pub const ALL: [Self; 7] = [
        Self::Lowpass,
        Self::Highpass,
        Self::Bandpass,
        Self::Notch,
        Self::Peak,
        Self::LowShelf,
        Self::HighShelf,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Lowpass => "Lowpass",
            Self::Highpass => "Highpass",
            Self::Bandpass => "Bandpass",
            Self::Notch => "Notch",
            Self::Peak => "Peak",
            Self::LowShelf => "Low Shelf",
            Self::HighShelf => "High Shelf",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Lowpass => {
                "Passes frequencies below cutoff and attenuates above — removes brightness."
            }
            Self::Highpass => {
                "Passes frequencies above cutoff and attenuates below — removes body and rumble."
            }
            Self::Bandpass => {
                "Passes a band around cutoff, attenuating both sides — narrow and nasal."
            }
            Self::Notch => {
                "Attenuates a narrow band at cutoff, passing the rest — removes one frequency."
            }
            Self::Peak => "Boosts or cuts a band around cutoff — a resonant bell EQ.",
            Self::LowShelf => "Boosts or cuts everything below cutoff — a bass tilt.",
            Self::HighShelf => "Boosts or cuts everything above cutoff — a treble tilt.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Lowpass => "lowpass",
            Self::Highpass => "highpass",
            Self::Bandpass => "bandpass",
            Self::Notch => "notch",
            Self::Peak => "peak",
            Self::LowShelf => "low_shelf",
            Self::HighShelf => "high_shelf",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "lowpass" | "lp" => Some(Self::Lowpass),
            "highpass" | "hp" => Some(Self::Highpass),
            "bandpass" | "bp" => Some(Self::Bandpass),
            "notch" => Some(Self::Notch),
            "peak" => Some(Self::Peak),
            "low_shelf" => Some(Self::LowShelf),
            "high_shelf" => Some(Self::HighShelf),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Filter character model.
///
/// Selects the analog filter algorithm used for processing.
/// Standard uses the existing SVF, while Fluid/Screamer/Acid
/// provide distinct analog character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FilterModel {
    #[default]
    Standard,
    Fluid,
    Screamer,
    Acid,
    /// Karlsen fast ladder filter with constant Q.
    /// Algorithm source: <https://github.com/bdejong/musicdsp/blob/master/source/Filters/240-karlsen-fast-ladder.rst>
    Karlsen,
}

impl FilterModel {
    pub const ALL: [Self; 5] = [
        Self::Standard,
        Self::Fluid,
        Self::Screamer,
        Self::Acid,
        Self::Karlsen,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Fluid => "Fluid",
            Self::Screamer => "Screamer",
            Self::Acid => "Acid",
            Self::Karlsen => "Karlsen",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Standard => "Clean state-variable filter — neutral, transparent character.",
            Self::Fluid => "Morphing SVF — crossfades LP→BP→HP→Notch via the Morph control.",
            Self::Screamer => "Aggressive, overdriven voicing — screaming resonance.",
            Self::Acid => "TB-303-style ladder voicing — squelchy, acid resonance.",
            Self::Karlsen => {
                "Karlsen fast ladder with constant Q — warm, self-oscillating ladder tone."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Fluid => "fluid",
            Self::Screamer => "screamer",
            Self::Acid => "acid",
            Self::Karlsen => "karlsen",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "standard" => Some(Self::Standard),
            "fluid" => Some(Self::Fluid),
            "screamer" => Some(Self::Screamer),
            "acid" => Some(Self::Acid),
            "karlsen" => Some(Self::Karlsen),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Scale type for Turing Machine quantization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TuringScale {
    #[default]
    Chromatic,
    Major,
    Minor,
    Pentatonic,
}

impl TuringScale {
    pub const ALL: [Self; 4] = [Self::Chromatic, Self::Major, Self::Minor, Self::Pentatonic];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Chromatic => "Chromatic",
            Self::Major => "Major",
            Self::Minor => "Minor",
            Self::Pentatonic => "Pentatonic",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Chromatic => "All twelve semitones — unquantized pitch range.",
            Self::Major => "Quantizes generated pitches to the major scale.",
            Self::Minor => "Quantizes generated pitches to the natural minor scale.",
            Self::Pentatonic => "Quantizes to the five-note pentatonic scale — always consonant.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Chromatic => "chromatic",
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Pentatonic => "pentatonic",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|s| s == self).unwrap_or(0)
    }
}

/// Grain source waveform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GrainSource {
    #[default]
    Saw,
    Sine,
    Square,
    Triangle,
    Noise,
}

impl GrainSource {
    pub const ALL: [Self; 5] = [
        Self::Saw,
        Self::Sine,
        Self::Square,
        Self::Triangle,
        Self::Noise,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Saw => "Saw",
            Self::Sine => "Sine",
            Self::Square => "Square",
            Self::Triangle => "Triangle",
            Self::Noise => "Noise",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Saw => "saw",
            Self::Sine => "sine",
            Self::Square => "square",
            Self::Triangle => "triangle",
            Self::Noise => "noise",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Saw => "Sawtooth grains — bright, with full harmonics.",
            Self::Sine => "Sine grains — pure, smooth tone.",
            Self::Square => "Square grains — hollow, odd-harmonic character.",
            Self::Triangle => "Triangle grains — soft, mellow tone.",
            Self::Noise => "Noise grains — textured, unpitched clouds.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// Grain window envelope shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GrainWindow {
    #[default]
    Hann,
    Gaussian,
    Trapezoid,
}

impl GrainWindow {
    pub const ALL: [Self; 3] = [Self::Hann, Self::Gaussian, Self::Trapezoid];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Hann => "Hann",
            Self::Gaussian => "Gaussian",
            Self::Trapezoid => "Trapezoid",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Hann => "hann",
            Self::Gaussian => "gaussian",
            Self::Trapezoid => "trapezoid",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Hann => "Raised-cosine envelope — smooth grains with low artifacts.",
            Self::Gaussian => "Bell-shaped envelope — the smoothest, cleanest grains.",
            Self::Trapezoid => "Flat sustain with short ramps — louder but grittier grains.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|w| *w == self).unwrap_or(0)
    }
}

/// Easing curve type (Penner-style "ease out" curves).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum EasingCurve {
    #[default]
    Linear,
    QuadOut,
    CubicOut,
    QuartOut,
    QuintOut,
    ExpoOut,
    CircOut,
    BackOut,
    ElasticOut,
    BounceOut,
}

impl EasingCurve {
    pub const ALL: [Self; 10] = [
        Self::Linear,
        Self::QuadOut,
        Self::CubicOut,
        Self::QuartOut,
        Self::QuintOut,
        Self::ExpoOut,
        Self::CircOut,
        Self::BackOut,
        Self::ElasticOut,
        Self::BounceOut,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::QuadOut => "Quad Out",
            Self::CubicOut => "Cubic Out",
            Self::QuartOut => "Quart Out",
            Self::QuintOut => "Quint Out",
            Self::ExpoOut => "Expo Out",
            Self::CircOut => "Circ Out",
            Self::BackOut => "Back Out",
            Self::ElasticOut => "Elastic Out",
            Self::BounceOut => "Bounce Out",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Linear => "Constant-rate ramp — a straight line from start to end.",
            Self::QuadOut => "Quadratic ease-out — fast start, gentle settle.",
            Self::CubicOut => "Cubic ease-out — stronger deceleration than quadratic.",
            Self::QuartOut => "Quartic ease-out — sharp start, long tail.",
            Self::QuintOut => "Quintic ease-out — very sharp start, very long tail.",
            Self::ExpoOut => {
                "Exponential ease-out — near-instant start, smooth exponential settle."
            }
            Self::CircOut => "Circular ease-out — a rounded, gradually slowing arc.",
            Self::BackOut => "Overshoots past the target, then settles back.",
            Self::ElasticOut => "Springs past the target and oscillates into place.",
            Self::BounceOut => "Bounces against the target before coming to rest.",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::QuadOut => "quad_out",
            Self::CubicOut => "cubic_out",
            Self::QuartOut => "quart_out",
            Self::QuintOut => "quint_out",
            Self::ExpoOut => "expo_out",
            Self::CircOut => "circ_out",
            Self::BackOut => "back_out",
            Self::ElasticOut => "elastic_out",
            Self::BounceOut => "bounce_out",
        }
    }

    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// Loop mode for the kinetic modulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum KineticLoopMode {
    /// Play once and hold at end value.
    #[default]
    OneShot,
    /// Loop back to start when reaching end.
    Loop,
    /// Alternate direction at each end.
    PingPong,
}

impl KineticLoopMode {
    pub const ALL: [Self; 3] = [Self::OneShot, Self::Loop, Self::PingPong];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::OneShot => "One Shot",
            Self::Loop => "Loop",
            Self::PingPong => "Ping Pong",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::OneShot => "Plays the curve once and holds at the end value.",
            Self::Loop => "Restarts from the beginning each time it reaches the end.",
            Self::PingPong => "Reverses direction at each end for back-and-forth motion.",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::OneShot => "one_shot",
            Self::Loop => "loop",
            Self::PingPong => "ping_pong",
        }
    }

    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0)
    }
}

/// LFO waveform types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    Sawtooth,
    Square,
    SampleAndHold,
    /// Smooth random: continuous random modulation without discontinuities.
    /// Algorithm source: <https://github.com/bdejong/musicdsp/blob/master/source/Synthesis/269-smooth-random-lfo-generator.rst>
    SmoothRandom,
}

impl LfoWaveform {
    pub const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::Sawtooth,
        Self::Square,
        Self::SampleAndHold,
        Self::SmoothRandom,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Sine => "Sine",
            Self::Triangle => "Triangle",
            Self::Sawtooth => "Sawtooth",
            Self::Square => "Square",
            Self::SampleAndHold => "Sample & Hold",
            Self::SmoothRandom => "Smooth Random",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Sine => "Smooth sinusoidal sweep up and down.",
            Self::Triangle => "Linear ramp up then down — even, symmetric motion.",
            Self::Sawtooth => "Linear ramp that resets sharply — ramp-style modulation.",
            Self::Square => "Instant switch between two levels — on/off, trill-like.",
            Self::SampleAndHold => "Random stepped value held each cycle — classic S&H jitter.",
            Self::SmoothRandom => {
                "Continuously interpolated random motion — drifting, with no sudden jumps."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Triangle => "triangle",
            Self::Sawtooth => "sawtooth",
            Self::Square => "square",
            Self::SampleAndHold => "sample_and_hold",
            Self::SmoothRandom => "smooth_random",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "sine" => Some(Self::Sine),
            "triangle" => Some(Self::Triangle),
            "sawtooth" => Some(Self::Sawtooth),
            "square" => Some(Self::Square),
            "sample_and_hold" | "s&h" => Some(Self::SampleAndHold),
            "smooth_random" | "random" => Some(Self::SmoothRandom),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|w| w == self).unwrap_or(0)
    }
}

/// A *true macro* source — a named per-voice scalar with no `ModuleId`
/// (it is not a module output). The six decided macros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MacroSource {
    Velocity,
    NoteNumber,
    Aftertouch,
    ModWheel,
    PitchBend,
    PolyAftertouch,
}

impl MacroSource {
    pub const ALL: [Self; 6] = [
        Self::Velocity,
        Self::NoteNumber,
        Self::Aftertouch,
        Self::ModWheel,
        Self::PitchBend,
        Self::PolyAftertouch,
    ];

    /// Stable id (matches the legacy `ModSource` id for these macros).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Velocity => "velocity",
            Self::NoteNumber => "note",
            Self::Aftertouch => "aftertouch",
            Self::ModWheel => "mod_wheel",
            Self::PitchBend => "pitch_bend",
            Self::PolyAftertouch => "poly_aftertouch",
        }
    }

    #[must_use]
    pub fn from_id(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|m| m.id() == s)
    }
}

/// Grid size for the mod matrix display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ModMatrixGridSize {
    /// 1x1 grid (1 slot).
    Grid1x1,
    /// 2x2 grid (4 slots).
    #[default]
    Grid2x2,
    /// 3x3 grid (9 slots).
    Grid3x3,
    /// 4x4 grid (16 slots).
    Grid4x4,
}

impl ModMatrixGridSize {
    pub const ALL: [Self; 4] = [Self::Grid1x1, Self::Grid2x2, Self::Grid3x3, Self::Grid4x4];

    /// Number of visible positions for this display grid size.
    #[must_use]
    pub const fn slot_count(self) -> usize {
        match self {
            Self::Grid1x1 => 1,
            Self::Grid2x2 => 4,
            Self::Grid3x3 => 9,
            Self::Grid4x4 => 16,
        }
    }

    /// Grid dimension (columns = rows).
    #[must_use]
    pub const fn grid_dimension(self) -> usize {
        match self {
            Self::Grid1x1 => 1,
            Self::Grid2x2 => 2,
            Self::Grid3x3 => 3,
            Self::Grid4x4 => 4,
        }
    }

    /// Display name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Grid1x1 => "1\u{d7}1",
            Self::Grid2x2 => "2\u{d7}2",
            Self::Grid3x3 => "3\u{d7}3",
            Self::Grid4x4 => "4\u{d7}4",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Grid1x1 => "1\u{d7}1 grid — 1 visible position.",
            Self::Grid2x2 => "2\u{d7}2 grid — 4 visible positions.",
            Self::Grid3x3 => "3\u{d7}3 grid — 9 visible positions.",
            Self::Grid4x4 => "4\u{d7}4 grid — 16 visible positions.",
        }
    }

    /// Identifier string.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Grid1x1 => "1x1",
            Self::Grid2x2 => "2x2",
            Self::Grid3x3 => "3x3",
            Self::Grid4x4 => "4x4",
        }
    }

    /// Create from index (0-3).
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// Get the index (0-3).
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|g| *g == self).unwrap_or(0)
    }
}

/// Noise color/type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NoiseType {
    /// White noise - flat spectrum
    #[default]
    White,
    /// Pink noise - -3dB/octave
    Pink,
    /// Brown noise - -6dB/octave
    Brown,
    /// Blue noise - +3dB/octave
    Blue,
    /// Violet noise - +6dB/octave
    Violet,
    /// Clocked linear-feedback shift register noise - retro digital texture
    Lfsr,
    /// SID-inspired chip noise from a 23-bit shift register
    Chip,
}

impl NoiseType {
    pub const ALL: [Self; 7] = [
        Self::White,
        Self::Pink,
        Self::Brown,
        Self::Blue,
        Self::Violet,
        Self::Lfsr,
        Self::Chip,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Pink => "Pink",
            Self::Brown => "Brown",
            Self::Blue => "Blue",
            Self::Violet => "Violet",
            Self::Lfsr => "LFSR",
            Self::Chip => "Chip",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::White => "Flat spectrum, equal energy per frequency — bright, full hiss.",
            Self::Pink => "−3 dB/octave, equal energy per octave — natural, balanced hiss.",
            Self::Brown => "−6 dB/octave — dark, rumbling low-end noise.",
            Self::Blue => "+3 dB/octave — bright, airy hiss tilted toward the highs.",
            Self::Violet => "+6 dB/octave — very bright, sharp high-frequency noise.",
            Self::Lfsr => {
                "Deterministic linear-feedback shift register — gritty retro digital noise (NES-style)."
            }
            Self::Chip => {
                "SID-inspired 23-bit shift register — sparse, metallic chip noise, great for drums and FX."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Pink => "pink",
            Self::Brown => "brown",
            Self::Blue => "blue",
            Self::Violet => "violet",
            Self::Lfsr => "lfsr",
            Self::Chip => "chip",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|t| t == self).unwrap_or(0)
    }
}

/// Anti-aliasing mode for the oscillator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AntiAliasMode {
    /// Polynomial band-limited step (lightweight, good quality)
    #[default]
    PolyBlep,
    /// Minimum-phase band-limited step (higher quality, uses lookup table)
    MinBlep,
    /// No band-limiting — naive (aliased) waveform. Restores the raw, gritty
    /// "SID / lo-fi" edge of an unfiltered 8-bit oscillator.
    Raw,
}

impl AntiAliasMode {
    pub const ALL: [Self; 3] = [Self::PolyBlep, Self::MinBlep, Self::Raw];

    pub fn name(self) -> &'static str {
        match self {
            Self::PolyBlep => "PolyBLEP",
            Self::MinBlep => "MinBLEP",
            Self::Raw => "Raw",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::PolyBlep => "polyblep",
            Self::MinBlep => "minblep",
            Self::Raw => "raw",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(self) -> &'static str {
        match self {
            Self::PolyBlep => {
                "Polynomial band-limited step — lightweight anti-aliasing with good quality."
            }
            Self::MinBlep => {
                "Minimum-phase band-limited step — higher-quality anti-aliasing via a lookup table."
            }
            Self::Raw => {
                "No band-limiting — the raw, aliased waveform for a gritty lo-fi / SID edge."
            }
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::MinBlep,
            2 => Self::Raw,
            _ => Self::PolyBlep,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::PolyBlep => 0,
            Self::MinBlep => 1,
            Self::Raw => 2,
        }
    }
}

/// FM mode for oscillator frequency modulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FmMode {
    /// Exponential FM (pitch-tracking, musical intervals)
    #[default]
    Exponential,
    /// Linear FM (true frequency modulation, can go through zero)
    Linear,
}

impl FmMode {
    pub const ALL: [Self; 2] = [Self::Exponential, Self::Linear];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Exponential => "Exponential",
            Self::Linear => "Linear",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Exponential => {
                "Pitch-tracking FM in musical intervals — modulation stays harmonic across the keyboard."
            }
            Self::Linear => {
                "True linear frequency modulation — can pass through zero for classic DX-style sidebands."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Exponential => "exponential",
            Self::Linear => "linear",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Math oscillator algorithm types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum MathAlgo {
    #[default]
    SineFM,
    TanChaos,
    SuperSaw,
    BitWise,
    WaveFolder,
    Formant,
    PhaseDist,
    Metallic,
    Fractal,
    Chebyshev,
    Bytebeat,
    Lorenz,
    KarplusStrong,
    Walsh,
    Logistic,
    Pulsar,
    Shepard,
    FeedbackFM,
    Vosim,
}

impl MathAlgo {
    pub const ALL: [Self; 19] = [
        Self::SineFM,
        Self::TanChaos,
        Self::SuperSaw,
        Self::BitWise,
        Self::WaveFolder,
        Self::Formant,
        Self::PhaseDist,
        Self::Metallic,
        Self::Fractal,
        Self::Chebyshev,
        Self::Bytebeat,
        Self::Lorenz,
        Self::KarplusStrong,
        Self::Walsh,
        Self::Logistic,
        Self::Pulsar,
        Self::Shepard,
        Self::FeedbackFM,
        Self::Vosim,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::SineFM => "Sine FM",
            Self::TanChaos => "Tan Chaos",
            Self::SuperSaw => "Super Saw",
            Self::BitWise => "BitWise",
            Self::WaveFolder => "Wave Folder",
            Self::Formant => "Formant",
            Self::PhaseDist => "Phase Dist",
            Self::Metallic => "Metallic",
            Self::Fractal => "Fractal",
            Self::Chebyshev => "Chebyshev",
            Self::Bytebeat => "Bytebeat",
            Self::Lorenz => "Lorenz",
            Self::KarplusStrong => "Karplus-Strong",
            Self::Walsh => "Walsh",
            Self::Logistic => "Logistic",
            Self::Pulsar => "Pulsar",
            Self::Shepard => "Shepard",
            Self::FeedbackFM => "Feedback FM",
            Self::Vosim => "VOSIM",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::SineFM => {
                "Two-operator FM: a sine carrier modulated by a sine — DX-style metallic and bell tones."
            }
            Self::TanChaos => {
                "Tangent waveshaping pushed toward chaos — harsh, unstable digital timbres."
            }
            Self::SuperSaw => "Stack of detuned saws — wide, lush supersaw character.",
            Self::BitWise => "Bitwise logic on the phase counter — glitchy, aliased digital tones.",
            Self::WaveFolder => {
                "Sine driven through a wavefolder — rich West-Coast harmonics that grow with drive."
            }
            Self::Formant => {
                "Sine shaped around a movable formant peak — vocal, vowel-like resonance."
            }
            Self::PhaseDist => {
                "Casio-style phase distortion — morphs a sine toward saw and resonant shapes."
            }
            Self::Metallic => "Inharmonic partials — clangorous, bell- and metal-like tones.",
            Self::Fractal => "Self-similar fractal waveform — complex, evolving spectra.",
            Self::Chebyshev => {
                "Chebyshev-polynomial waveshaping — precise control over the harmonic series."
            }
            Self::Bytebeat => {
                "Bytebeat formula (integer math on a sample counter) — lo-fi 8-bit/chiptune textures."
            }
            Self::Lorenz => "Lorenz strange attractor — smooth chaotic, noise-like motion.",
            Self::KarplusStrong => {
                "Karplus-Strong plucked string — tuned, decaying string and percussion tones."
            }
            Self::Walsh => "Walsh functions (square-wave basis) — hard, hollow digital timbres.",
            Self::Logistic => {
                "Logistic-map iteration — chaotic noise that sharpens with the control parameter."
            }
            Self::Pulsar => {
                "Pulsar synthesis — trains of band-limited pulses with strong, movable formants."
            }
            Self::Shepard => "Shepard tone — the illusion of endlessly rising or falling pitch.",
            Self::FeedbackFM => {
                "Single operator feeding back on itself — saw-like, turning noisy as feedback rises."
            }
            Self::Vosim => {
                "VOSIM voice simulation — pulse bursts producing strong formants, vocal and speech-like."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::SineFM => "sine_fm",
            Self::TanChaos => "tan_chaos",
            Self::SuperSaw => "super_saw",
            Self::BitWise => "bitwise",
            Self::WaveFolder => "wave_folder",
            Self::Formant => "formant",
            Self::PhaseDist => "phase_dist",
            Self::Metallic => "metallic",
            Self::Fractal => "fractal",
            Self::Chebyshev => "chebyshev",
            Self::Bytebeat => "bytebeat",
            Self::Lorenz => "lorenz",
            Self::KarplusStrong => "karplus_strong",
            Self::Walsh => "walsh",
            Self::Logistic => "logistic",
            Self::Pulsar => "pulsar",
            Self::Shepard => "shepard",
            Self::FeedbackFM => "feedback_fm",
            Self::Vosim => "vosim",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "sine_fm" => Some(Self::SineFM),
            "tan_chaos" => Some(Self::TanChaos),
            "super_saw" => Some(Self::SuperSaw),
            "bitwise" => Some(Self::BitWise),
            "wave_folder" => Some(Self::WaveFolder),
            "formant" => Some(Self::Formant),
            "phase_dist" => Some(Self::PhaseDist),
            "metallic" => Some(Self::Metallic),
            "fractal" => Some(Self::Fractal),
            "chebyshev" => Some(Self::Chebyshev),
            "bytebeat" => Some(Self::Bytebeat),
            "lorenz" => Some(Self::Lorenz),
            "karplus_strong" => Some(Self::KarplusStrong),
            "walsh" => Some(Self::Walsh),
            "logistic" => Some(Self::Logistic),
            "pulsar" => Some(Self::Pulsar),
            "shepard" => Some(Self::Shepard),
            "feedback_fm" => Some(Self::FeedbackFM),
            "vosim" => Some(Self::Vosim),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|a| a == self).unwrap_or(0)
    }
}

/// Oscillator waveform types.
/// Note: Noise waveforms have been moved to the dedicated NoiseGenerator module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Waveform {
    #[default]
    Sine,
    Triangle,
    Sawtooth,
    Square,
    Pulse,
    DsfSaw,
}

impl Waveform {
    pub const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::Sawtooth,
        Self::Square,
        Self::Pulse,
        Self::DsfSaw,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Sine => "Sine",
            Self::Triangle => "Triangle",
            Self::Sawtooth => "Sawtooth",
            Self::Square => "Square",
            Self::Pulse => "Pulse",
            Self::DsfSaw => "DSF Saw",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Sine => "Pure fundamental with no harmonics — smooth and hollow.",
            Self::Triangle => "Odd harmonics rolling off steeply — soft and slightly hollow.",
            Self::Sawtooth => {
                "Every harmonic present — bright and buzzy, the classic analog lead/bass wave."
            }
            Self::Square => "Odd harmonics only — hollow and woody (a 50% pulse).",
            Self::Pulse => "Rectangular wave with adjustable pulse width — thin and nasal.",
            Self::DsfSaw => {
                "Discrete-summation saw with a controllable harmonic count — band-limited and smooth."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Triangle => "triangle",
            Self::Sawtooth => "sawtooth",
            Self::Square => "square",
            Self::Pulse => "pulse",
            Self::DsfSaw => "dsf_saw",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "sine" => Some(Self::Sine),
            "triangle" => Some(Self::Triangle),
            "sawtooth" => Some(Self::Sawtooth),
            "square" => Some(Self::Square),
            "pulse" => Some(Self::Pulse),
            "dsf_saw" => Some(Self::DsfSaw),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|w| w == self).unwrap_or(0)
    }
}

/// FFT size option for phase vocoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FftSizeOption {
    /// 512 samples (low latency, lower quality).
    Fft512,
    /// 1024 samples (balanced).
    #[default]
    Fft1024,
    /// 2048 samples (high quality, higher latency).
    Fft2048,
    /// 4096 samples (highest quality).
    Fft4096,
}

impl FftSizeOption {
    pub const ALL: [Self; 4] = [Self::Fft512, Self::Fft1024, Self::Fft2048, Self::Fft4096];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Fft512 => "512",
            Self::Fft1024 => "1024",
            Self::Fft2048 => "2048",
            Self::Fft4096 => "4096",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Fft512 => "512",
            Self::Fft1024 => "1024",
            Self::Fft2048 => "2048",
            Self::Fft4096 => "4096",
        }
    }

    #[must_use]
    pub fn size(self) -> usize {
        match self {
            Self::Fft512 => 512,
            Self::Fft1024 => 1024,
            Self::Fft2048 => 2048,
            Self::Fft4096 => 4096,
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Fft512 => "512-sample FFT — low latency and CPU, coarser frequency resolution.",
            Self::Fft1024 => "1024-sample FFT — a balance of latency and quality.",
            Self::Fft2048 => "2048-sample FFT — finer frequency resolution, higher latency.",
            Self::Fft4096 => "4096-sample FFT — the finest resolution, highest latency and CPU.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|f| *f == self).unwrap_or(1)
    }
}

/// Mechanical noise type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MechanicalNoiseType {
    /// Key down noise
    #[default]
    KeyDown,
    /// Key release noise
    KeyUp,
    /// Damper pedal noise
    Pedal,
    /// Hammer strike
    Hammer,
}

impl MechanicalNoiseType {
    pub const ALL: [Self; 4] = [Self::KeyDown, Self::KeyUp, Self::Pedal, Self::Hammer];

    pub fn name(&self) -> &'static str {
        match self {
            Self::KeyDown => "Key Down",
            Self::KeyUp => "Key Up",
            Self::Pedal => "Pedal",
            Self::Hammer => "Hammer",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::KeyDown => "Key-press mechanical noise — the thud as a key is pressed.",
            Self::KeyUp => "Key-release mechanical noise — the click as a key returns.",
            Self::Pedal => "Damper-pedal mechanism noise.",
            Self::Hammer => "Hammer-strike noise against the string.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::KeyDown => "key_down",
            Self::KeyUp => "key_up",
            Self::Pedal => "pedal",
            Self::Hammer => "hammer",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|t| t == self).unwrap_or(0)
    }
}

/// Playback direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlayDirection {
    #[default]
    Forward,
    Reverse,
    PingPong,
}

/// Playback mode — how the sample responds to `NoteOn`/`NoteOff`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SamplerPlayMode {
    /// Play the full sample regardless of `NoteOff` (drums, one-hit SFX).
    OneShot,
    /// Play until `NoteOff`, then stop. Default for melodic samples.
    #[default]
    Sustain,
    /// Loop within the loop region until `NoteOff`, then release.
    Loop,
}

/// SID master clock standard — sets the accumulator clock for pitch mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SidClock {
    /// PAL C64 clock (985 248 Hz).
    #[default]
    Pal,
    /// NTSC C64 clock (1 022 727 Hz).
    Ntsc,
}

impl SidClock {
    pub const ALL: [Self; 2] = [Self::Pal, Self::Ntsc];

    /// The chip clock frequency in Hz.
    #[must_use]
    pub fn clock_hz(self) -> f64 {
        match self {
            Self::Pal => 985_248.0,
            Self::Ntsc => 1_022_727.0,
        }
    }

    /// The driver frame rate in Hz (the waveform-sequence clock).
    #[must_use]
    pub fn frame_rate_hz(self) -> f32 {
        match self {
            Self::Pal => 50.0,
            Self::Ntsc => 60.0,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Pal => "PAL",
            Self::Ntsc => "NTSC",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Pal => "pal",
            Self::Ntsc => "ntsc",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Pal => "PAL C64 master clock (985 248 Hz), 50 Hz driver frames.",
            Self::Ntsc => "NTSC C64 master clock (1 022 727 Hz), 60 Hz driver frames.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Pal => 0,
            Self::Ntsc => 1,
        }
    }
}

/// SID chip model — selects the combined-waveform model and DAC curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SidModel {
    /// MOS 6581 (original, strongly non-linear DAC and bus behaviour).
    #[default]
    Mos6581,
    /// MOS 8580 (revised, near-linear DAC, cleaner waveform combining).
    Mos8580,
}

impl SidModel {
    pub const ALL: [Self; 2] = [Self::Mos6581, Self::Mos8580];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Mos6581 => "6581",
            Self::Mos8580 => "8580",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Mos6581 => "6581",
            Self::Mos8580 => "8580",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Mos6581 => {
                "MOS 6581 — the original chip: non-linear DAC and gritty combined waveforms."
            }
            Self::Mos8580 => "MOS 8580 — the revision: near-linear DAC, cleaner combining.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Mos6581 => 0,
            Self::Mos8580 => 1,
        }
    }
}

/// Clock-domain conversion quality (plan §2 strategy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SidQuality {
    /// Hybrid: host-rate accumulator with PolyBLEP on pure-waveform and sync
    /// edges; combined-waveform and noise selections auto-escalate to the 4x
    /// oversampled path their step structure needs.
    #[default]
    Fast,
    /// Always 4x oversampled generation with half-band decimation.
    High,
}

impl SidQuality {
    pub const ALL: [Self; 2] = [Self::Fast, Self::High];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::High => "High",
        }
    }

    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::High => "high",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Fast => {
                "Hybrid — PolyBLEP at host rate; combined/noise auto-oversample. Lowest CPU."
            }
            Self::High => "Always 4x oversampled with half-band decimation — cleanest.",
        }
    }

    #[must_use]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Fast => 0,
            Self::High => 1,
        }
    }
}

/// Sub-oscillator octave offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SubOscOctave {
    /// One octave down (-1)
    #[default]
    MinusOne,
    /// Two octaves down (-2)
    MinusTwo,
}

impl SubOscOctave {
    pub const ALL: [Self; 2] = [Self::MinusOne, Self::MinusTwo];

    pub fn name(&self) -> &'static str {
        match self {
            Self::MinusOne => "-1 Oct",
            Self::MinusTwo => "-2 Oct",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::MinusOne => "One octave below the main oscillator.",
            Self::MinusTwo => "Two octaves below the main oscillator.",
        }
    }

    /// Get the frequency divisor for this octave.
    pub fn divisor(self) -> f32 {
        match self {
            Self::MinusOne => 2.0,
            Self::MinusTwo => 4.0,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|o| o == self).unwrap_or(0)
    }
}

/// Sub-oscillator waveform types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SubOscWaveform {
    /// Pure sine - smooth, fundamental bass
    #[default]
    Sine,
    /// Triangle wave - soft, rounded bass with a few odd harmonics
    Triangle,
    /// Sawtooth wave - bright, full harmonic spectrum
    Sawtooth,
    /// Square wave - punchy, full harmonics
    Square,
    /// 25% pulse - hollow, distinctive character
    Pulse25,
    /// Band-limited DSF sawtooth - bright but alias-free
    DsfSaw,
}

impl SubOscWaveform {
    pub const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::Sawtooth,
        Self::Square,
        Self::Pulse25,
        Self::DsfSaw,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Sine => "Sine",
            Self::Triangle => "Triangle",
            Self::Sawtooth => "Saw",
            Self::Square => "Square",
            Self::Pulse25 => "Pulse 25%",
            Self::DsfSaw => "DSF Saw",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Sine => "Pure sine — a smooth, clean fundamental for deep bass.",
            Self::Triangle => "Triangle — soft and rounded, with gentle odd harmonics.",
            Self::Sawtooth => "Sawtooth — bright, with the full harmonic series.",
            Self::Square => "Square wave — punchy, with full odd harmonics.",
            Self::Pulse25 => "25% pulse — a hollow, reedy character.",
            Self::DsfSaw => "DSF saw — bright like a sawtooth but band-limited (alias-free).",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Triangle => "triangle",
            Self::Sawtooth => "sawtooth",
            Self::Square => "square",
            Self::Pulse25 => "pulse25",
            Self::DsfSaw => "dsf_saw",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|w| w == self).unwrap_or(0)
    }
}

/// Waveshaper curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum WaveshaperCurve {
    #[default]
    SoftClip,
    Asymmetric,
    Fold,
    Chebyshev,
    SineFold,
    Quantize,
}

impl WaveshaperCurve {
    pub const ALL: [Self; 6] = [
        Self::SoftClip,
        Self::Asymmetric,
        Self::Fold,
        Self::Chebyshev,
        Self::SineFold,
        Self::Quantize,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::SoftClip => "Soft Clip",
            Self::Asymmetric => "Asymmetric",
            Self::Fold => "Fold",
            Self::Chebyshev => "Chebyshev",
            Self::SineFold => "Sine Fold",
            Self::Quantize => "Quantize",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::SoftClip => "Smooth saturation — adds warm harmonics without harsh edges.",
            Self::Asymmetric => {
                "Different shaping for the positive and negative halves — even harmonics, tube-like."
            }
            Self::Fold => "Wavefolding — reflects peaks back for complex, bright harmonics.",
            Self::Chebyshev => "Chebyshev polynomial — generates a specific harmonic series.",
            Self::SineFold => "Sine-based folding — smooth, metallic folded timbres.",
            Self::Quantize => {
                "Steps the signal into discrete levels — bitcrush-style digital grit."
            }
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::SoftClip => "soft_clip",
            Self::Asymmetric => "asymmetric",
            Self::Fold => "fold",
            Self::Chebyshev => "chebyshev",
            Self::SineFold => "sine_fold",
            Self::Quantize => "quantize",
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|m| m == self).unwrap_or(0)
    }
}

/// Available wavetable banks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum WavetableSelect {
    /// Sine -> Triangle -> Saw -> Square morph
    #[default]
    Basic,
    /// 1 to 32 harmonics additive
    Harmonics,
    /// Pulse width 50% -> 5%
    Pwm,
    /// Vowel formants a/e/i/o/u
    Formant,
    /// Mathematical waveforms
    Digital,
    /// Soft analog-style variants
    Warm,
}

impl WavetableSelect {
    pub const ALL: [Self; 6] = [
        Self::Basic,
        Self::Harmonics,
        Self::Pwm,
        Self::Formant,
        Self::Digital,
        Self::Warm,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Harmonics => "Harmonics",
            Self::Pwm => "PWM",
            Self::Formant => "Formant",
            Self::Digital => "Digital",
            Self::Warm => "Warm",
        }
    }

    /// One-line description for tooltips, JSON schema, and MCP discovery.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Basic => "Morphs sine → triangle → saw → square across the scan.",
            Self::Harmonics => "Additive sweep from 1 to 32 harmonics.",
            Self::Pwm => "Pulse-width morph from 50% down to 5%.",
            Self::Formant => "Vowel formants a/e/i/o/u for vocal timbres.",
            Self::Digital => "Mathematical, hard-edged digital waveforms.",
            Self::Warm => "Soft, analog-style waveform variants.",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Harmonics => "harmonics",
            Self::Pwm => "pwm",
            Self::Formant => "formant",
            Self::Digital => "digital",
            Self::Warm => "warm",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "basic" => Some(Self::Basic),
            "harmonics" => Some(Self::Harmonics),
            "pwm" => Some(Self::Pwm),
            "formant" => Some(Self::Formant),
            "digital" => Some(Self::Digital),
            "warm" => Some(Self::Warm),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(&self) -> usize {
        Self::ALL.iter().position(|t| t == self).unwrap_or(0)
    }
}

/// Signal polarity (normal or inverted).
///
/// Used for inverting modulation, panning direction, etc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Polarity {
    /// Normal polarity.
    #[default]
    Normal,
    /// Inverted polarity (signal * -1).
    Inverted,
}

impl Polarity {
    /// Check if inverted.
    #[inline]
    #[must_use]
    pub const fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }

    /// Check if normal (not inverted).
    #[inline]
    #[must_use]
    pub const fn is_normal(self) -> bool {
        matches!(self, Self::Normal)
    }

    /// Toggle between normal and inverted.
    #[inline]
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }

    /// Get the multiplier for this polarity.
    #[inline]
    #[must_use]
    pub const fn multiplier(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

impl From<bool> for Polarity {
    fn from(inverted: bool) -> Self {
        if inverted {
            Self::Inverted
        } else {
            Self::Normal
        }
    }
}
