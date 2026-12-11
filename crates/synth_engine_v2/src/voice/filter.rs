//! Native V2 multimode and character filter (`Standard`, `Fluid`, `Screamer`,
//! `Acid`, and `Karlsen`) with 7 response modes, key tracking, drive, morph,
//! resonance up to `1.0`, quantum-rate parameter modulation, and direct
//! `cutoff_cv` / `res_cv` inputs.
//!
//! Audited under `tests/render_loop_purity.rs` (`REGION`): allocation-free,
//! lock-free, I/O-free, and panic-free on the audio thread.

use super::{FilterMode, FilterModel, MultimodeFilterSettings};
use crate::quantities::SampleRate;

/// Reference MIDI note (C4 = 60) where key tracking applies zero semitone shift.
const KEY_TRACKING_REFERENCE_NOTE: f32 = 60.0;

/// Full-scale direct `cutoff_cv` sweep in semitones (±4 octaves at `cutoff_mod = 1`,
/// `envelope_amount = 1`, `cutoff_cv = ±1`).
pub(crate) const CUTOFF_CV_SEMITONES: f32 = 48.0;

/// Minimum audible effective cutoff frequency in Hz after modulation and key tracking.
const MIN_EFFECTIVE_CUTOFF_HZ: f32 = 20.0;

/// Maximum effective SVF resonance parameter (`k = 2 - 2 * r >= 0.002 => Q <= 500`),
/// preserving audible self-oscillation boost above `0.99` while keeping ZDF TPT SVF
/// strictly stable.
const MAX_SVF_RESONANCE: f32 = 0.999;

/// Continuous pre-filter drive: linear gain for `drive <= 1.0` (unity pass-through at
/// `1.0`, silence at `0.0`) smoothly blending into `tanh` soft saturation as `drive`
/// increases above `1.0` with no step discontinuity at unity.
#[inline]
fn drive_pre_saturate(input: f32, drive: f32) -> f32 {
    if drive <= 1.0 {
        input * drive
    } else {
        let blend = 1.0 - 1.0 / drive;
        input * (1.0 - blend) + (input * drive).tanh() * blend
    }
}

/// Asymmetric diode-clipping nonlinearity in `(-1, 1)` for `Screamer` feedback.
#[inline]
fn asymmetric_diode_clip(x: f32) -> f32 {
    if x >= 0.0 {
        let arg = (-x * 0.8).clamp(-80.0, 0.0);
        1.0 - arg.exp()
    } else {
        let arg = (x * 1.2).clamp(-80.0, 0.0);
        -(1.0 - arg.exp())
    }
}

/// Resonance-dependent saturation morphing from `tanh` (`res = 0`) to sine-fold
/// (`res = 1`) for `Acid` feedback; bounded in `[-1, 1]`.
#[inline]
fn acid_variable_saturate(x: f32, resonance: f32) -> f32 {
    let clamped = x.clamp(-10_000.0, 10_000.0);
    let blend = resonance * resonance;
    let tanh_out = clamped.tanh();
    let fold_out = (clamped * std::f32::consts::FRAC_PI_2).sin();
    tanh_out * (1.0 - blend) + fold_out * blend
}

/// Prepared immutable parameters and sample rate for `MultimodeFilter`.
///
/// Fields are private so `max_cutoff_hz` stays consistent with `rate` after validation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreparedMultimodeFilter {
    /// Authored filter controls.
    settings: MultimodeFilterSettings,
    /// Render sample rate.
    rate: SampleRate,
    /// Upper runtime cutoff clamp (`max(20.0, rate * 0.49)`).
    max_cutoff_hz: f32,
}

impl PreparedMultimodeFilter {
    /// Prepare and validate authored multimode filter settings for `rate`.
    ///
    /// Returns `Err(field_name)` if any setting or stream sample rate leaves its
    /// representable domain.
    pub(crate) fn new(
        settings: MultimodeFilterSettings,
        rate: SampleRate,
    ) -> Result<Self, &'static str> {
        let rate_hz = rate.as_f32();
        if !rate_hz.is_finite() || !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&rate_hz) {
            return Err("sample rate");
        }
        let cutoff_hz = settings.cutoff.as_f32();
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= rate_hz * 0.5 {
            return Err("cutoff");
        }
        let res = settings.resonance.as_f32();
        if !res.is_finite() || !(0.0..=1.0).contains(&res) {
            return Err("resonance");
        }
        let kt = settings.key_tracking.as_f32();
        if !kt.is_finite() || !(0.0..=1.0).contains(&kt) {
            return Err("key_tracking");
        }
        let drive = settings.drive.as_f32();
        if !drive.is_finite() || drive < 0.0 {
            return Err("drive");
        }
        let env_amt = settings.envelope_amount.as_f32();
        if !env_amt.is_finite() || !(-1.0..=1.0).contains(&env_amt) {
            return Err("envelope_amount");
        }
        let cut_mod = settings.cutoff_mod.as_f32();
        if !cut_mod.is_finite() || !(-1.0..=1.0).contains(&cut_mod) {
            return Err("cutoff_mod");
        }
        let morph = settings.morph.as_f32();
        if !morph.is_finite() || !(0.0..=1.0).contains(&morph) {
            return Err("morph");
        }

        let max_cutoff_hz = (rate_hz * 0.49).max(MIN_EFFECTIVE_CUTOFF_HZ);
        Ok(Self {
            settings,
            rate,
            max_cutoff_hz,
        })
    }

    /// Validated authored filter controls.
    #[inline]
    #[must_use]
    pub const fn settings(&self) -> MultimodeFilterSettings {
        self.settings
    }

    /// Stream sample rate this filter was prepared for.
    #[inline]
    pub const fn rate(&self) -> SampleRate {
        self.rate
    }
}

/// Per-frame inputs to [`MultimodeFilterState::frame`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MultimodeFilterFrameInputs {
    /// Audio input sample.
    pub(crate) input: f32,
    /// Quantum-rate resolved base cutoff in Hz (includes Mod Matrix / overrides).
    pub(crate) cutoff_hz: f32,
    /// Quantum-rate resolved base resonance in `[0, 1]`.
    pub(crate) resonance: f32,
    /// Direct `cutoff_cv` control port sample.
    pub(crate) cutoff_cv: f32,
    /// Direct `res_cv` control port sample.
    pub(crate) res_cv: f32,
}

/// Compact per-voice mutable state for `MultimodeFilter`.
///
/// Stores up to 4 integrator states (shared across all 5 immutable models), the
/// current MIDI key number for key tracking (default C4 = `60.0`), and a cached
/// prewarped cutoff coefficient `g = tan(pi * fc / fs)` so static filters avoid
/// per-sample `tan` recomputation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultimodeFilterState {
    /// Filter integrator states (`[ic1, ic2]` for 2-pole models; `[s1..s4]` for 4-pole).
    s: [f32; 4],
    /// Current note MIDI key number (`60.0` = C4 before the first note-on).
    pub(crate) key_number: f32,
    velocity_multiplier: f32,
    /// Effective cutoff in Hz corresponding to `last_g` (`0.0` before first frame).
    last_cutoff_hz: f32,
    /// Cached TPT prewarp coefficient `tan(pi * last_cutoff_hz / rate)`.
    last_g: f32,
}

impl Default for MultimodeFilterState {
    fn default() -> Self {
        Self::initial()
    }
}

impl MultimodeFilterState {
    /// Fresh zeroed filter state anchored at C4 (MIDI note 60).
    #[must_use]
    pub const fn initial() -> Self {
        Self {
            s: [0.0; 4],
            key_number: KEY_TRACKING_REFERENCE_NOTE,
            velocity_multiplier: 1.0,
            last_cutoff_hz: 0.0,
            last_g: 0.0,
        }
    }

    /// Clear integrator state and cached cutoff on voice reset, returning key to C4.
    #[inline]
    pub(crate) fn reset(&mut self) {
        self.velocity_multiplier = 1.0;
        self.s = [0.0; 4];
        self.key_number = KEY_TRACKING_REFERENCE_NOTE;
        self.last_cutoff_hz = 0.0;
        self.last_g = 0.0;
    }

    /// Flush decaying subnormal integrator values to zero once per quantum.
    #[inline]
    pub(crate) fn flush_subnormals(&mut self) {
        for slot in &mut self.s {
            if slot.abs() < 1.0e-30 {
                *slot = 0.0;
            }
        }
    }

    /// Update key-tracking note from a normalized `VOICE_KEY` control value (`key / 127`).
    #[inline]
    pub(crate) fn set_normalized_key(&mut self, normalized_key: f32) {
        if normalized_key.is_finite() {
            self.key_number = (normalized_key * 127.0).round().clamp(0.0, 127.0);
        }
    }

    pub(crate) fn set_velocity(
        &mut self,
        sensitivity: crate::quantities::NormalizedValue,
        velocity: crate::quantities::Velocity,
    ) {
        self.velocity_multiplier = (-4.0 * sensitivity.as_f32() * (1.0 - velocity.as_f32())).exp2();
    }

    /// Return cached `tan(pi * eff_cutoff / rate_hz)`, recomputing only on movement.
    #[inline]
    fn tan_coeff(&mut self, eff_cutoff: f32, rate_hz: f32) -> f32 {
        if eff_cutoff != self.last_cutoff_hz {
            self.last_cutoff_hz = eff_cutoff;
            self.last_g = (std::f32::consts::PI * eff_cutoff / rate_hz).tan();
        }
        self.last_g
    }

    /// Process one audio sample through the prepared multimode filter.
    ///
    /// - Effective cutoff is computed as `cutoff_hz * 2^((tracking_st + cv_st) / 12)`,
    ///   clamped to `[20.0, max(20.0, rate * 0.49)]` Hz.
    /// - Effective resonance is `(resonance + res_cv).clamp(0.0, 1.0)`.
    /// - Non-finite inputs fall back safely so `NaN` cannot latch into filter state.
    #[inline]
    #[must_use]
    pub(crate) fn frame(
        &mut self,
        prepared: &PreparedMultimodeFilter,
        inputs: MultimodeFilterFrameInputs,
    ) -> f32 {
        let settings = &prepared.settings;
        let input = if inputs.input.is_finite() {
            inputs.input
        } else {
            0.0
        };
        let base_cutoff = if inputs.cutoff_hz.is_finite() && inputs.cutoff_hz > 0.0 {
            inputs.cutoff_hz
        } else {
            settings.cutoff.as_f32()
        };
        let base_res = if inputs.resonance.is_finite() {
            inputs.resonance
        } else {
            settings.resonance.as_f32()
        };
        let cutoff_cv = if inputs.cutoff_cv.is_finite() {
            inputs.cutoff_cv
        } else {
            0.0
        };
        let res_cv = if inputs.res_cv.is_finite() {
            inputs.res_cv
        } else {
            0.0
        };

        let tracking_st =
            (self.key_number - KEY_TRACKING_REFERENCE_NOTE) * settings.key_tracking.as_f32();
        let cv_st = cutoff_cv
            * settings.cutoff_mod.as_f32()
            * settings.envelope_amount.as_f32()
            * CUTOFF_CV_SEMITONES;
        let total_st = (tracking_st + cv_st).clamp(-192.0, 192.0);
        let scaled_cutoff = if total_st == 0.0 {
            base_cutoff
        } else {
            base_cutoff * (total_st / 12.0).exp2()
        };
        let scaled_cutoff = scaled_cutoff * self.velocity_multiplier;
        let eff_cutoff = if scaled_cutoff.is_finite() {
            scaled_cutoff
                .max(MIN_EFFECTIVE_CUTOFF_HZ)
                .min(prepared.max_cutoff_hz)
        } else if scaled_cutoff > 0.0 {
            prepared.max_cutoff_hz
        } else {
            MIN_EFFECTIVE_CUTOFF_HZ
        };

        let eff_res = (base_res + res_cv).clamp(0.0, 1.0);
        let g = self.tan_coeff(eff_cutoff, prepared.rate.as_f32());
        let drive = settings.drive.as_f32();

        let out = match settings.model {
            FilterModel::Standard => self.process_standard(input, g, eff_res, drive, settings.mode),
            FilterModel::Fluid => {
                self.process_fluid(input, g, eff_res, drive, settings.morph.as_f32())
            }
            FilterModel::Screamer => self.process_screamer(input, g, eff_res, drive),
            FilterModel::Acid => self.process_acid(input, g, eff_res, drive, settings.mode),
            FilterModel::Karlsen => {
                self.process_karlsen(input, eff_cutoff, prepared.rate.as_f32(), eff_res, drive)
            }
        };

        if out.is_finite() {
            out
        } else {
            self.s = [0.0; 4];
            0.0
        }
    }

    #[inline]
    fn process_standard(
        &mut self,
        input: f32,
        g: f32,
        resonance: f32,
        drive: f32,
        mode: FilterMode,
    ) -> f32 {
        let driven = drive_pre_saturate(input, drive);
        let k = 2.0 - 2.0 * resonance.min(MAX_SVF_RESONANCE);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let ic1 = self.s[0];
        let ic2 = self.s[1];
        let v3 = driven - ic2;
        let v1 = a1 * ic1 + a2 * v3;
        let v2 = ic2 + a2 * ic1 + a3 * v3;
        self.s[0] = 2.0 * v1 - ic1;
        self.s[1] = 2.0 * v2 - ic2;

        match mode {
            FilterMode::Lowpass => v2,
            FilterMode::Highpass => driven - k * v1 - v2,
            FilterMode::Bandpass => v1,
            FilterMode::Notch => driven - k * v1,
            FilterMode::Peak => {
                let hp = driven - k * v1 - v2;
                v2 - hp
            }
            FilterMode::LowShelf => 0.5 * driven + 0.5 * v2,
            FilterMode::HighShelf => {
                let hp = driven - k * v1 - v2;
                0.5 * driven + 0.5 * hp
            }
        }
    }

    #[inline]
    fn process_fluid(&mut self, input: f32, g: f32, resonance: f32, drive: f32, morph: f32) -> f32 {
        // Continuous across all `drive >= 0`: `tanh(input * drive)` below unity
        // (reaching 0 at drive = 0), normalized by `drive` above unity.
        let saturated = (input * drive).tanh() / drive.max(1.0);
        let k = 2.0 - 2.0 * resonance.min(MAX_SVF_RESONANCE);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let ic1 = self.s[0];
        let ic2 = self.s[1];
        let v3 = saturated - ic2;
        let v1 = a1 * ic1 + a2 * v3;
        let v2 = ic2 + a2 * ic1 + a3 * v3;
        self.s[0] = 2.0 * v1 - ic1;
        self.s[1] = 2.0 * v2 - ic2;

        let lp = v2;
        let bp = v1;
        let hp = saturated - k * v1 - v2;
        let notch = saturated - k * v1;

        let scaled = morph.clamp(0.0, 1.0) * 3.0;
        let (a, b, t) = if scaled < 1.0 {
            (lp, bp, scaled)
        } else if scaled < 2.0 {
            (bp, hp, scaled - 1.0)
        } else {
            (hp, notch, (scaled - 2.0).min(1.0))
        };
        let angle = t * std::f32::consts::FRAC_PI_2;
        a * angle.cos() + b * angle.sin()
    }

    #[inline]
    fn process_screamer(&mut self, input: f32, g: f32, resonance: f32, drive: f32) -> f32 {
        let alpha = g / (1.0 + g);
        let fb = asymmetric_diode_clip(self.s[3] * drive) * resonance * 4.0;
        let mut stage_in = input - fb;

        for idx in 0..4 {
            let prev = self.s[idx];
            let v = (stage_in - prev) * alpha;
            let out = v + prev;
            self.s[idx] = out + v;
            stage_in = out;
        }
        stage_in
    }

    #[inline]
    fn process_acid(
        &mut self,
        input: f32,
        g: f32,
        resonance: f32,
        drive: f32,
        mode: FilterMode,
    ) -> f32 {
        let inv_1pg = 1.0 / (1.0 + g);
        let q_scale = match mode {
            FilterMode::Lowpass => 4.0,
            FilterMode::Bandpass => 3.0,
            FilterMode::Highpass => 2.5,
            FilterMode::Notch | FilterMode::Peak | FilterMode::LowShelf | FilterMode::HighShelf => {
                3.5
            }
        };
        let fb = acid_variable_saturate(self.s[1] * drive, resonance) * resonance * q_scale;
        let v0 = input - fb;

        let s1 = self.s[0];
        let s2 = self.s[1];
        let v1 = (g * v0 + s1) * inv_1pg;
        let v2 = (g * v1 + s2) * inv_1pg;
        self.s[0] = 2.0 * v1 - s1;
        self.s[1] = 2.0 * v2 - s2;

        // Exact 2-pole cascade mode taps from `v0 = input_fb`, `v1 = v0/(1+s)`,
        // `v2 = v0/(1+s)^2`:
        //   LP = v2
        //   HP = v0 - 2*v1 + v2           (DC = 0, HF = +1)
        //   BP = 2*(v1 - v2)              (DC = 0, HF = 0, corner = +1)
        //   Notch = LP + HP = v0 - 2*v1 + 2*v2
        //   Peak  = 0.5*(LP + HP) + (1 + 2*res)*BP  (equal DC/HF, resonant peak at cutoff)
        let hp = v0 - 2.0 * v1 + v2;
        let bp = 2.0 * (v1 - v2);
        match mode {
            FilterMode::Lowpass => v2,
            FilterMode::Highpass => hp,
            FilterMode::Bandpass => bp,
            FilterMode::Notch => v2 + hp,
            FilterMode::Peak => 0.5 * (v2 + hp) + (1.0 + 2.0 * resonance) * bp,
            FilterMode::LowShelf => 0.5 * v0 + 0.5 * v2,
            FilterMode::HighShelf => 0.5 * v0 + 0.5 * hp,
        }
    }

    #[inline]
    fn process_karlsen(
        &mut self,
        input: f32,
        cutoff_hz: f32,
        rate_hz: f32,
        resonance: f32,
        drive: f32,
    ) -> f32 {
        let driven = drive_pre_saturate(input, drive);
        // Exact one-pole exponential corner `1 - exp(-2*pi*fc/fs)` keeps each stage's
        // -3 dB point tuned to `cutoff_hz` (so 4 stages land at -12 dB at `cutoff_hz`).
        let cut = (1.0 - (-std::f32::consts::TAU * cutoff_hz / rate_hz).exp()).clamp(0.001, 0.999);
        // Soft-saturated feedback bounds self-oscillation smoothly at resonance = 1.0.
        let fb = self.s[3].tanh() * (resonance * 3.9);
        let mut stage_in = driven - fb;

        for idx in 0..4 {
            let next = self.s[idx] + cut * (stage_in - self.s[idx]);
            self.s[idx] = next;
            stage_in = next;
        }
        stage_in
    }
}
