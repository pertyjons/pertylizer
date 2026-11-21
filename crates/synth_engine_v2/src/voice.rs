//! Authored controls and fixed-size DSP for native voice nodes.

/// Authored BodyResonance settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyResonanceSettings {
    /// Freq.
    pub freq: synth_core::Hertz,
    /// Resonance.
    pub resonance: synth_core::NormalizedValue,
    /// Size.
    pub size: synth_core::NormalizedValue,
    /// Bright.
    pub bright: synth_core::NormalizedValue,
    /// Mix.
    pub mix: synth_core::NormalizedValue,
}

/// Authored LadderFilter settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LadderFilterSettings {
    /// Cutoff.
    pub cutoff: synth_core::Hertz,
    /// Resonance.
    pub resonance: synth_core::NormalizedValue,
    /// Drive.
    pub drive: synth_core::Gain,
}

/// The two feedback delays of each of the three body resonances.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BodyResonanceState(pub(crate) [[synth_core::FilterState; 2]; 3]);

/// Trapezoidal integrator memory of the four ladder stages.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LadderFilterState(pub(crate) [synth_core::FilterState; 4]);

/// V1's cutoff input spans four octaves per unit before the filter's frequency limit.
pub(crate) fn ladder_cutoff(base: synth_core::Hertz, cv: f32) -> synth_core::Hertz {
    synth_core::Hertz::new((base.as_f32() * (cv * 4.0).exp2()).clamp(20.0, 20000.0))
}

/// Authored FormantFilter settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantFilterSettings {
    /// Vowel.
    pub vowel: synth_core::NormalizedValue,
    /// Cutoff.
    pub cutoff: synth_core::Hertz,
    /// Resonance.
    pub resonance: synth_core::NormalizedValue,
    /// Mix.
    pub mix: synth_core::NormalizedValue,
}

/// Deterministic DSP seed derived from the authored node identity before execution slots are assigned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct VoiceNoiseSeed(u32);

impl VoiceNoiseSeed {
    /// Preserve the authored 32-bit seed.
    pub const fn new(seed: u32) -> Self {
        Self(seed)
    }
    /// Fold both halves of a project-local identity into the generator's 32-bit state.
    pub const fn from_identity(identity: u64) -> Self {
        let [a, b, c, d, e, f, g, h] = u64::to_le_bytes(identity);
        Self(
            u32::from_le_bytes([a, b, c, d])
                ^ u32::from_le_bytes([e, f, g, h]).wrapping_mul(0x9E37_79B1),
        )
    }
    /// Seed before applying the local voice offset.
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

/// Authored DriftGenerator settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftGeneratorSettings {
    /// Seed from the stable authored identity.
    pub seed: VoiceNoiseSeed,
    /// Rate.
    pub rate: synth_core::Hertz,
    /// Depth.
    pub depth: synth_core::NormalizedValue,
    /// Smoothness.
    pub smoothness: synth_core::NormalizedValue,
}

/// Two input and two output delays for each formant band.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FormantFilterState(pub(crate) [[f32; 4]; 3]);

/// Per-voice random walk, oscillator phase and smoothing history.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftGeneratorState {
    pub(crate) seed: u32,
    pub(crate) current: f32,
    pub(crate) target: f32,
    pub(crate) phase: synth_core::Phase,
    pub(crate) random: u32,
}
impl Default for DriftGeneratorState {
    fn default() -> Self {
        Self {
            seed: 0x9E37_79B9,
            current: 0.0,
            target: 0.0,
            phase: synth_core::Phase::ZERO,
            random: 0x9E37_79B9,
        }
    }
}

pub(crate) fn vowel_bands(vowel: f32) -> [[f32; 3]; 3] {
    use synth_core::formant::{FORMANT_BW, FORMANT_FREQ, FORMANT_GAIN};
    let pos = vowel.clamp(0.0, 1.0) * 4.0;
    let index = (pos as usize).min(3);
    let fraction = pos - index as f32;
    let mut result = [[0.0; 3]; 3];
    for band in 0..3 {
        result[band] = [&FORMANT_FREQ, &FORMANT_BW, &FORMANT_GAIN]
            .map(|table| table[index][band] * (1.0 - fraction) + table[index + 1][band] * fraction);
    }
    result
}

/// Authored SubOscillator settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubOscillatorSettings {
    /// Waveform.
    pub waveform: synth_core::SubOscWaveform,
    /// Octave.
    pub octave: synth_core::SubOscOctave,
    /// Level.
    pub level: synth_core::Gain,
    /// Glide time.
    pub glide_time: synth_core::Seconds,
}

/// Authored AdditiveOsc settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdditiveOscSettings {
    /// Tilt.
    pub tilt: synth_core::NormalizedValue,
    /// Odd even.
    pub odd_even: synth_core::NormalizedValue,
    /// Brightness.
    pub brightness: synth_core::NormalizedValue,
    /// Stretch.
    pub stretch: synth_core::NormalizedValue,
    /// Randomize.
    pub randomize: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
    /// Glide time.
    pub glide_time: synth_core::Seconds,
}

/// Authored AmFormant settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmFormantSettings {
    /// Vowel.
    pub vowel: synth_core::NormalizedValue,
    /// Carrier ratio.
    pub carrier_ratio: synth_core::NormalizedValue,
    /// Depth.
    pub depth: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
}

/// Authored RingMod settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModSettings {
    /// Carrier freq.
    pub carrier_freq: synth_core::Hertz,
    /// Carrier wave.
    pub carrier_wave: synth_core::Waveform,
    /// Mix.
    pub mix: synth_core::NormalizedValue,
    /// Freq ratio.
    pub freq_ratio: synth_core::NormalizedValue,
    /// Key track.
    pub key_track: synth_core::NormalizedValue,
}

/// Authored MechanicalNoise settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MechanicalNoiseSettings {
    /// Seed from the stable authored identity.
    pub seed: VoiceNoiseSeed,
    /// Noise type.
    pub noise_type: synth_core::MechanicalNoiseType,
    /// Duration.
    pub duration: synth_core::Milliseconds,
    /// Cutoff.
    pub cutoff: synth_core::Hertz,
    /// Vel sens.
    pub vel_sens: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::Gain,
}

/// Authored EnvelopeFollower settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFollowerSettings {
    /// Attack.
    pub attack: synth_core::Milliseconds,
    /// Release.
    pub release: synth_core::Milliseconds,
    /// Sensitivity.
    pub sensitivity: synth_core::NormalizedValue,
}

/// Oscillator pitch and phase history for SubOscillator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubOscillatorState {
    pub(crate) pitch: synth_core::Hertz,
    pub(crate) held: bool,
    pub(crate) phase: synth_core::Phase,
}
impl Default for SubOscillatorState {
    fn default() -> Self {
        Self {
            pitch: synth_core::Hertz::A4,
            held: false,
            phase: synth_core::Phase::ZERO,
        }
    }
}

/// Oscillator pitch and phase history for AdditiveOsc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdditiveOscState {
    pub(crate) pitch: synth_core::Hertz,
    pub(crate) held: bool,
}
impl Default for AdditiveOscState {
    fn default() -> Self {
        Self {
            pitch: synth_core::Hertz::A4,
            held: false,
        }
    }
}

/// Oscillator pitch and phase history for AmFormant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmFormantState {
    pub(crate) pitch: synth_core::Hertz,
    pub(crate) held: bool,
    pub(crate) phase: synth_core::Phase,
    pub(crate) carriers: [synth_core::Phase; 3],
}
impl Default for AmFormantState {
    fn default() -> Self {
        Self {
            pitch: synth_core::Hertz::ZERO,
            held: false,
            phase: synth_core::Phase::ZERO,
            carriers: [synth_core::Phase::ZERO; 3],
        }
    }
}

/// Oscillator pitch and phase history for RingMod.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModState {
    pub(crate) pitch: synth_core::Hertz,
    pub(crate) held: bool,
    pub(crate) phase: synth_core::Phase,
}
impl Default for RingModState {
    fn default() -> Self {
        Self {
            pitch: synth_core::Hertz::A4,
            held: false,
            phase: synth_core::Phase::ZERO,
        }
    }
}

/// Envelope follower amplitude history and note gate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EnvelopeFollowerState {
    pub(crate) envelope: synth_core::FilterState,
    pub(crate) held: bool,
}
/// Burst envelope, edge detector and deterministic noise source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MechanicalNoiseState {
    pub(crate) seed: u32,
    pub(crate) length: usize,
    pub(crate) position: usize,
    pub(crate) filtered: synth_core::FilterState,
    pub(crate) velocity: synth_core::Velocity,
    pub(crate) strength: synth_core::NormalizedValue,
    pub(crate) held: bool,
    pub(crate) last_trigger: f32,
    pub(crate) random: synth_core::hash::RtRng,
}
impl Default for MechanicalNoiseState {
    fn default() -> Self {
        Self {
            seed: 0,
            length: 0,
            position: 0,
            filtered: synth_core::FilterState::ZERO,
            velocity: synth_core::Velocity::new(1.0),
            strength: synth_core::NormalizedValue::MIN,
            held: false,
            last_trigger: 0.0,
            random: synth_core::hash::RtRng::new(0x004D_4543_4801),
        }
    }
}

pub(crate) fn fast_sin_turns(turns: f32) -> f32 {
    // Wrap to [0, 1) — floor is a single instruction on x86 (vroundss)
    let phase = turns - turns.floor();
    // Map to [-0.5, 0.5] centered at zero crossing
    let x = if phase < 0.5 { phase } else { phase - 1.0 };
    // Parabolic approximation: exact at 0, ±0.25, ±0.5
    let y = 16.0 * x * (0.5 - x.abs());
    // Correction term: reduces max error from ~0.056 to ~0.001
    y * (0.225 * y.abs() + 0.775)
}

pub(crate) fn spectral_rolloff(harmonic_num: f32, tilt: f32) -> f32 {
    let octave = f32::log2(harmonic_num.max(1.0));
    (-tilt * octave * 3.0).exp()
}

pub(crate) fn odd_even_balance(harmonic_index: usize, balance: f32) -> f32 {
    let is_odd = (harmonic_index + 1) % 2 == 1;
    if is_odd {
        1.0 - balance * 0.8
    } else {
        balance * 1.2 + 0.2
    }
}

pub(crate) fn brightness_boost(harmonic_num: f32, brightness: f32) -> f32 {
    if harmonic_num > 4.0 {
        let boost = (brightness - 0.5) * 2.0;
        (1.0 + boost * (harmonic_num / 8.0).min(1.0)).max(0.0)
    } else {
        1.0
    }
}

pub(crate) fn triangle_wave(phase: f32) -> f32 {
    if phase < 0.5 {
        phase * 4.0 - 1.0
    } else {
        3.0 - phase * 4.0
    }
}

pub(crate) fn poly_blep(t: f32, dt: f32) -> f32 {
    let dt = dt.max(f32::EPSILON);
    if t < dt {
        // Rising edge at start of period
        let t = t / dt;
        2.0 * t - t * t - 1.0
    } else if t > 1.0 - dt {
        // Falling edge at end of period
        let t = (t - 1.0) / dt;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

pub(crate) fn dsf_sawtooth(
    phase: synth_core::Phase,
    num_harmonics: u32,
    rolloff: synth_core::NormalizedValue,
) -> f32 {
    if num_harmonics == 0 {
        return 0.0;
    }
    let a = rolloff.as_f32().clamp(0.001, 0.999);
    let omega = phase.as_f32() * std::f32::consts::TAU;

    // Direct summation for small harmonic counts (RT-safe, bounded loop)
    let mut sum = 0.0_f32;
    let mut amp = 1.0_f32;
    let n = num_harmonics.min(64); // cap at 64 for RT safety
    for k in 1..=n {
        sum += amp * (k as f32 * omega).sin() / k as f32;
        amp *= a;
    }

    // Normalize to approximately [-1, 1]
    sum * (2.0 / std::f32::consts::PI)
}

pub(crate) fn carrier_ratio(value: synth_core::NormalizedValue) -> f32 {
    0.25 * 16.0_f32.powf(value.as_f32())
}

pub(crate) fn mechanical_envelope(
    noise_type: synth_core::MechanicalNoiseType,
    position: usize,
    length: usize,
) -> f32 {
    use synth_core::MechanicalNoiseType;
    match noise_type {
        MechanicalNoiseType::KeyDown => {
            // Sharp attack, quick decay
            let progress = position as f32 / length as f32;
            let attack_end = 0.1;
            if progress < attack_end {
                progress / attack_end
            } else {
                (1.0 - (progress - attack_end) / (1.0 - attack_end)).powf(2.0)
            }
        }
        MechanicalNoiseType::KeyUp => {
            // Softer attack, longer decay
            let progress = position as f32 / length as f32;
            let attack_end = 0.2;
            if progress < attack_end {
                progress / attack_end
            } else {
                (1.0 - (progress - attack_end) / (1.0 - attack_end)).powf(1.5)
            }
        }
        MechanicalNoiseType::Pedal => {
            // Very short click
            let progress = position as f32 / length as f32;
            (1.0 - progress).powf(3.0)
        }
        MechanicalNoiseType::Hammer => {
            // Punchy attack
            let progress = position as f32 / length as f32;
            if progress < 0.05 {
                progress / 0.05
            } else {
                (1.0 - (progress - 0.05) / 0.95).powf(4.0)
            }
        }
    }
}

impl MechanicalNoiseState {
    pub(crate) fn for_seed(seed: u32) -> Self {
        Self {
            seed,
            random: synth_core::hash::RtRng::new(u64::from(seed) ^ 0x004D_4543_4801),
            ..Self::default()
        }
    }
}
impl DriftGeneratorState {
    pub(crate) fn for_seed(seed: u32) -> Self {
        Self {
            seed,
            random: seed.max(1),
            ..Self::default()
        }
    }
}

/// Authored KineticModulator controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KineticModulatorSettings {
    /// Duration.
    pub duration: synth_core::Seconds,
    /// Curve.
    pub curve: synth_core::EasingCurve,
    /// Overshoot.
    pub overshoot: synth_core::NormalizedValue,
    /// Loop mode.
    pub loop_mode: synth_core::KineticLoopMode,
    /// Bipolar.
    pub bipolar: bool,
    /// Retrigger.
    pub retrigger: bool,
}

/// Authored Fooglers controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FooglersSettings {
    /// Tap1.
    pub tap1: synth_core::NormalizedValue,
    /// Tap2.
    pub tap2: synth_core::NormalizedValue,
    /// Feedback.
    pub feedback: synth_core::NormalizedValue,
    /// Damping.
    pub damping: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
}

/// Authored LaSynth controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaSynthSettings {
    /// Attack type.
    pub attack_type: synth_core::NormalizedValue,
    /// Attack time.
    pub attack_time: synth_core::Milliseconds,
    /// Attack level.
    pub attack_level: synth_core::NormalizedValue,
    /// X fade time.
    pub x_fade_time: synth_core::Milliseconds,
    /// Brightness.
    pub brightness: synth_core::NormalizedValue,
}

/// Cursor and low-pass history of the Fooglers delay line.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FooglersState {
    pub(crate) write: usize,
    pub(crate) damping: f32,
}

/// Progress of the current easing sweep and previous trigger level.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KineticModulatorState {
    pub(crate) phase: f32,
    pub(crate) backwards: bool,
    pub(crate) active: bool,
    pub(crate) last_trigger: f32,
}

/// Active linear-arithmetic attack and its noise and filter memories.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaSynthState {
    pub(crate) elapsed: Option<usize>,
    pub(crate) noise: synth_core::NoiseState,
    pub(crate) filter: f32,
}
impl Default for LaSynthState {
    fn default() -> Self {
        Self {
            elapsed: None,
            noise: synth_core::NoiseState::new(0x1234_5678),
            filter: 0.0,
        }
    }
}

pub(crate) fn kinetic_duration(base: f32, cv: f32) -> f32 {
    (base * (cv * 2.0).exp2()).max(0.001)
}
pub(crate) fn la_brightness_cutoff(brightness: synth_core::NormalizedValue) -> f32 {
    500.0 * 36.0_f32.powf(brightness.as_f32())
}

/// Authored PadSynth controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadSynthSettings {
    /// Bandwidth.
    pub bandwidth: synth_core::NormalizedValue,
    /// Tilt.
    pub tilt: synth_core::NormalizedValue,
    /// Detune.
    pub detune: synth_core::NormalizedValue,
    /// Base freq.
    pub base_freq: synth_core::Hertz,
    /// Level.
    pub level: synth_core::NormalizedValue,
}

/// Playback cursor over an immutable, note-independent pad table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadSynthState {
    pub(crate) held: bool,
    pub(crate) phase: f64,
    pub(crate) pitch: synth_core::Hertz,
    pub(crate) active: bool,
}
impl Default for PadSynthState {
    fn default() -> Self {
        Self {
            held: false,
            phase: 0.0,
            pitch: synth_core::Hertz::new(440.0),
            active: false,
        }
    }
}

/// Authored ChaoticOsc controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaoticOscSettings {
    /// System.
    pub system: synth_core::ChaoticSystem,
    /// Rate.
    pub rate: synth_core::Hertz,
    /// Chaos.
    pub chaos: synth_core::NormalizedValue,
    /// Depth.
    pub depth: synth_core::NormalizedValue,
}

/// Coordinates of one autonomous attractor and its reset input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaoticOscState {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
    pub(crate) previous_reset: f32,
}
impl Default for ChaoticOscState {
    fn default() -> Self {
        Self {
            x: 0.1,
            y: 0.0,
            z: 0.0,
            previous_reset: 0.0,
        }
    }
}

/// Authored MathOscillator controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MathOscillatorSettings {
    /// Algorithm.
    pub algorithm: synth_core::MathAlgo,
    /// Frequency.
    pub frequency: synth_core::Hertz,
    /// Param a.
    pub param_a: synth_core::NormalizedValue,
    /// Param b.
    pub param_b: synth_core::NormalizedValue,
    /// Param c.
    pub param_c: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::Gain,
    /// Glide time.
    pub glide_time: synth_core::Seconds,
}

pub(crate) mod math_oscillator;
pub use math_oscillator::MathOscillatorState;

/// Authored BeatDetector controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatDetectorSettings {
    /// Sensitivity.
    pub sensitivity: synth_core::NormalizedValue,
    /// Filter freq.
    pub filter_freq: synth_core::Hertz,
    /// Hold time.
    pub hold_time: synth_core::Milliseconds,
}

/// Authored PitchTracker controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchTrackerSettings {
    /// Sensitivity.
    pub sensitivity: synth_core::NormalizedValue,
    /// Min freq.
    pub min_freq: synth_core::Hertz,
    /// Max freq.
    pub max_freq: synth_core::Hertz,
    /// Smoothing.
    pub smoothing: synth_core::NormalizedValue,
}

/// Envelope and gate state for an audio onset detector.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BeatDetectorState {
    pub(crate) envelope: f32,
    pub(crate) gate: f32,
    pub(crate) remaining: u32,
}
/// Autocorrelation analysis cursor and the held pitch estimate.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PitchTrackerState {
    pub(crate) cursor: usize,
    pub(crate) hop: usize,
    pub(crate) frequency: f32,
    pub(crate) smoothed: f32,
    pub(crate) gate: bool,
}

/// Authored KeyboardPanner controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardPannerSettings {
    /// Spread.
    pub spread: synth_core::NormalizedValue,
    /// Center.
    pub center: synth_core::MidiNote,
    /// Curve.
    pub curve: synth_core::BipolarValue,
    /// Invert.
    pub invert: synth_core::Polarity,
}

/// Authored FractalOsc controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractalOscSettings {
    /// Roughness.
    pub roughness: synth_core::NormalizedValue,
    /// Spacing.
    pub spacing: synth_core::NormalizedValue,
    /// Dispersion.
    pub dispersion: synth_core::NormalizedValue,
    /// Spread.
    pub spread: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
    /// Glide time.
    pub glide_time: synth_core::Seconds,
}

/// Equal-power gains retained between keyboard events.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KeyboardPannerState {
    pub(crate) pan: synth_core::StereoBalance,
}
/// The partial phases live in the voice's quoted history.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractalOscState {
    pub(crate) pitch: synth_core::Hertz,
}
impl Default for FractalOscState {
    fn default() -> Self {
        Self {
            pitch: synth_core::Hertz::new(440.0),
        }
    }
}

/// Authored Euclidean controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EuclideanSettings {
    /// Tempo for the internal sixteenth-note clock.
    pub tempo: synth_core::Bpm,
    /// Steps.
    pub steps: synth_core::StepCount,
    /// Pulses.
    pub pulses: synth_core::StepCount,
    /// Rotation.
    pub rotation: synth_core::StepCount,
    /// Swing.
    pub swing: synth_core::NormalizedValue,
}

/// Authored RandomGates controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RandomGatesSettings {
    /// Tempo for the internal sixteenth-note clock.
    pub tempo: synth_core::Bpm,
    /// Density.
    pub density: synth_core::NormalizedValue,
    /// Seed.
    pub seed: VoiceNoiseSeed,
    /// Burst.
    pub burst: synth_core::NormalizedValue,
    /// Gate len.
    pub gate_len: synth_core::NormalizedValue,
}

/// Authored TuringMachine controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuringMachineSettings {
    /// Tempo for the internal sixteenth-note clock.
    pub tempo: synth_core::Bpm,
    /// Mutation.
    pub mutation: synth_core::NormalizedValue,
    /// Range.
    pub range: synth_core::NormalizedValue,
    /// Scale.
    pub scale: synth_core::TuringScale,
    /// Length.
    pub length: synth_core::StepCount,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EuclideanState {
    pub(crate) current_step: usize,
    pub(crate) sample_counter: f32,
    pub(crate) gate_active: bool,
    pub(crate) previous: f32,
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RandomGatesState {
    pub(crate) initial_seed: u32,
    pub(crate) step_counter: f32,
    pub(crate) gate_active: bool,
    pub(crate) gate_remaining: f32,
    pub(crate) burst_remaining: u8,
    pub(crate) cv_value: synth_core::NormalizedValue,
    pub(crate) previous: f32,
    pub(crate) rng_state: u32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuringMachineState {
    pub(crate) step_counter: f32,
    pub(crate) gate_active: bool,
    pub(crate) current_cv: synth_core::NormalizedValue,
    pub(crate) previous: f32,
    pub(crate) rng_state: u32,
    pub(crate) shift_register: u16,
}
impl Default for TuringMachineState {
    fn default() -> Self {
        Self {
            step_counter: 0.0,
            gate_active: false,
            current_cv: synth_core::NormalizedValue::MIN,
            previous: 0.0,
            rng_state: 12345,
            shift_register: 0xACE1,
        }
    }
}

/// Authored GranularOsc controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularOscSettings {
    /// Grain size.
    pub grain_size: synth_core::Milliseconds,
    /// Density.
    pub density: synth_core::NormalizedValue,
    /// Position.
    pub position: synth_core::NormalizedValue,
    /// Pos spread.
    pub pos_spread: synth_core::NormalizedValue,
    /// Pitch spread.
    pub pitch_spread: synth_core::NormalizedValue,
    /// Pan spread.
    pub pan_spread: synth_core::NormalizedValue,
    /// Freeze.
    pub freeze: bool,
    /// Window.
    pub window: synth_core::GrainWindow,
    /// Source.
    pub source: synth_core::GrainSource,
    /// Level.
    pub level: synth_core::Gain,
    /// Glide time.
    pub glide_time: synth_core::Seconds,
}

/// Number of samples in the two-second source, capped at the V1 storage limit.
pub(crate) fn grain_table_samples(rate: f32) -> usize {
    ((rate * 2.0) as usize).min(96_000)
}
pub(crate) fn prepare_grain_table(
    settings: GranularOscSettings,
    rate: synth_core::SampleRate,
    buffer: &mut [f32],
) -> bool {
    let count = grain_table_samples(rate.as_f32());
    if count < 32 || buffer.len() != count + 128 {
        return false;
    }
    let mut random = 12345u32;
    let mut phase = 0.0;
    let increment = 110.0 / rate.as_f32();
    for v in &mut buffer[..count] {
        *v = match settings.source {
            synth_core::GrainSource::Saw => 2.0 * phase - 1.0,
            synth_core::GrainSource::Triangle => {
                if phase < 0.5 {
                    4.0 * phase - 1.0
                } else {
                    3.0 - 4.0 * phase
                }
            }
            synth_core::GrainSource::Sine => (std::f32::consts::TAU * phase).sin(),
            synth_core::GrainSource::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            synth_core::GrainSource::Noise => {
                crate::node::kernels::clock_random(&mut random) * 2.0 - 1.0
            }
        };
        phase += increment;
        if phase >= 1.0 {
            phase -= 1.0;
        }
    }
    true
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularOscState {
    pub(crate) pitch: synth_core::Hertz,
    pub(crate) next: f32,
    pub(crate) playhead: f32,
    pub(crate) rng: u32,
}
impl Default for GranularOscState {
    fn default() -> Self {
        Self {
            pitch: synth_core::Hertz::A4,
            next: 0.0,
            playhead: 0.0,
            rng: 42,
        }
    }
}

/// Authored VocalTract controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalTractSettings {
    /// Tongue.
    pub tongue: synth_core::NormalizedValue,
    /// Constriction.
    pub constriction: synth_core::NormalizedValue,
    /// Lips.
    pub lips: synth_core::NormalizedValue,
    /// Length.
    pub length: synth_core::NormalizedValue,
    /// Nasality.
    pub nasality: synth_core::NormalizedValue,
    /// Breathiness.
    pub breathiness: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
}

pub(crate) mod tract;
pub use tract::VocalTractState;

/// Authored SpatialPanner controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialPannerSettings {
    /// X.
    pub x: synth_core::BipolarValue,
    /// Y.
    pub y: synth_core::BipolarValue,
    /// Z.
    pub z: synth_core::BipolarValue,
    /// Diffusion.
    pub diffusion: synth_core::NormalizedValue,
    /// Er level.
    pub er_level: synth_core::NormalizedValue,
    /// Direct level.
    pub direct_level: synth_core::NormalizedValue,
    /// Absorption.
    pub absorption: synth_core::NormalizedValue,
    /// Air absorption.
    pub air_absorption: synth_core::NormalizedValue,
    /// Distance.
    pub distance: synth_core::NormalizedValue,
}

pub(crate) mod spatial;
pub use spatial::SpatialPannerState;

/// Authored Fof controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FofSettings {
    /// Vowel.
    pub vowel: synth_core::NormalizedValue,
    /// Formant shift.
    pub formant_shift: synth_core::NormalizedValue,
    /// Skirt.
    pub skirt: synth_core::NormalizedValue,
    /// Bandwidth.
    pub bandwidth: synth_core::NormalizedValue,
    /// Breathiness.
    pub breathiness: synth_core::NormalizedValue,
    /// Vibrato rate.
    pub vibrato_rate: synth_core::Hertz,
    /// Vibrato depth.
    pub vibrato_depth: synth_core::Cents,
    /// Unison voices.
    pub unison_voices: synth_core::NormalizedValue,
    /// Unison detune.
    pub unison_detune: synth_core::Cents,
    /// Unison spread.
    pub unison_spread: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
}

/// Authored VoiceSynth controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceSynthSettings {
    /// Vowel.
    pub vowel: synth_core::NormalizedValue,
    /// Formant shift.
    pub formant_shift: synth_core::NormalizedValue,
    /// Breathiness.
    pub breathiness: synth_core::NormalizedValue,
    /// Open quotient.
    pub open_quotient: synth_core::NormalizedValue,
    /// Tilt.
    pub tilt: synth_core::NormalizedValue,
    /// Vibrato rate.
    pub vibrato_rate: synth_core::Hertz,
    /// Vibrato depth.
    pub vibrato_depth: synth_core::Cents,
    /// Unison voices.
    pub unison_voices: synth_core::NormalizedValue,
    /// Unison detune.
    pub unison_detune: synth_core::Cents,
    /// Unison spread.
    pub unison_spread: synth_core::NormalizedValue,
    /// Level.
    pub level: synth_core::NormalizedValue,
}

pub(crate) mod choir;
pub use choir::ChoirState as VoiceSynthState;
pub use choir::ChoirState as FofState;

/// Authored SidOscillator controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidOscillatorSettings {
    /// Authored noise seed.
    pub noise_seed: synth_core::SidNoiseSeed,
    /// Authored freq reg.
    pub freq_reg: synth_core::SidFrequencyRegister,
    /// Authored pw reg.
    pub pw_reg: synth_core::SidPulseWidthRegister,
    /// Authored seq len.
    pub seq_len: synth_core::SidSequenceLength,
    /// Authored seq rate.
    pub seq_rate: synth_core::SidSequenceRate,
    /// Authored waveform steps.
    pub waveform_steps: [synth_core::SidWaveformMask; 16],
    /// Authored seq freq mask.
    pub seq_freq_mask: synth_core::SidFrequencyMask,
    /// Authored frequency steps.
    pub frequency_steps: [synth_core::SidFrequencyRegister; 16],
    /// Triangle.
    pub triangle: bool,
    /// Sawtooth.
    pub sawtooth: bool,
    /// Pulse.
    pub pulse: bool,
    /// Noise.
    pub noise: bool,
    /// Track pitch.
    pub track_pitch: bool,
    /// Test.
    pub test: bool,
    /// Ring mod.
    pub ring_mod: bool,
    /// Hard sync.
    pub hard_sync: bool,
    /// Model.
    pub model: synth_core::SidModel,
    /// Clock.
    pub clock: synth_core::SidClock,
    /// Quality.
    pub quality: synth_core::SidQuality,
    /// Dc block.
    pub dc_block: bool,
    /// Level.
    pub level: synth_core::Gain,
    /// Glide time.
    pub glide_time: synth_core::Seconds,
    /// Seq loop.
    pub seq_loop: bool,
}

pub(crate) mod sid;
pub use sid::SidOscillatorState;

pub(crate) fn keyboard_position(position: f32, curve: synth_core::BipolarValue) -> f32 {
    let curve = curve.as_f32().clamp(-0.99, 0.99);
    if curve > 0.01 {
        position.signum() * position.abs().powf(1.0 + curve)
    } else if curve < -0.01 {
        position.signum() * position.abs().powf(1.0 / (1.0 - curve))
    } else {
        position
    }
}
pub(crate) fn grain_pitch_ratio(semitones: f32) -> f32 {
    (semitones / 12.0).exp2()
}
