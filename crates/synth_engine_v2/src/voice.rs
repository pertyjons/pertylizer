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
