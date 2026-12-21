//! Engine-owned per-note articulation intents and prepared voice pitch state.
//!
//! Covers per-note `legato`, explicit per-note `glide` (`Continuous` / `Stepped`,
//! relative semitones or tuned source key), and per-note `vibrato` (`Sine`,
//! `Triangle`, `Square`, `Saw` with linear fade-in). Cold validation and
//! preparation live here; real-time per-sample evaluation lives in [`hot`].

pub(crate) mod hot;

pub use hot::{VoiceArticulationState, VoicePitchSample};

use crate::{
    quantities::{Hertz, MidiNote, SampleRate, Seconds, Semitones},
    tuning::PreparedTuning,
};
use thiserror::Error;

/// Maximum absolute per-note glide excursion in semitones (8 octaves).
pub const MAX_GLIDE_SEMITONES: f32 = 96.0;
/// Maximum per-note glide duration in seconds.
pub const MAX_GLIDE_SECONDS: f32 = 60.0;
/// Maximum absolute per-note vibrato depth in semitones (4 octaves).
pub const MAX_VIBRATO_SEMITONES: f32 = 48.0;
/// Maximum per-note vibrato LFO rate in hertz.
pub const MAX_VIBRATO_RATE_HZ: f32 = 100.0;
/// Maximum per-note vibrato fade-in duration in seconds.
pub const MAX_VIBRATO_FADE_SECONDS: f32 = 60.0;

/// Validation error for per-note articulation intents and preparation.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum ArticulationError {
    /// A glide semitone offset is non-finite or outside `[-MAX_GLIDE_SEMITONES, MAX_GLIDE_SEMITONES]`.
    #[error(
        "per-note glide offset {semitones} st exceeds supported range +/-{MAX_GLIDE_SEMITONES} st"
    )]
    GlideOffsetOutOfRange { semitones: f32 },
    /// A glide duration is non-finite, negative, or exceeds `MAX_GLIDE_SECONDS`.
    #[error(
        "per-note glide duration {seconds} s exceeds supported range 0..={MAX_GLIDE_SECONDS} s"
    )]
    GlideDurationOutOfRange { seconds: f32 },
    /// A vibrato depth is non-finite or outside `[-MAX_VIBRATO_SEMITONES, MAX_VIBRATO_SEMITONES]`.
    #[error(
        "per-note vibrato depth {semitones} st exceeds supported range +/-{MAX_VIBRATO_SEMITONES} st"
    )]
    VibratoDepthOutOfRange { semitones: f32 },
    /// A vibrato rate is non-finite, negative, or exceeds `MAX_VIBRATO_RATE_HZ`.
    #[error("per-note vibrato rate {hz} Hz exceeds supported range 0..={MAX_VIBRATO_RATE_HZ} Hz")]
    VibratoRateOutOfRange { hz: f32 },
    /// A vibrato fade-in duration is non-finite, negative, or exceeds `MAX_VIBRATO_FADE_SECONDS`.
    #[error(
        "per-note vibrato fade-in {seconds} s exceeds supported range 0..={MAX_VIBRATO_FADE_SECONDS} s"
    )]
    VibratoFadeOutOfRange { seconds: f32 },
    /// An absolute-key glide targets a note slot with no scope tuning table.
    #[error("absolute-key per-note glide requires a pitched scope tuning")]
    UnpitchedGlideSource,
    /// Tuned source or target frequency is non-positive or non-finite.
    #[error("tuned frequencies for per-note glide are non-positive or non-finite")]
    InvalidGlideFrequencies,
    /// Converted duration frame count overflows `u32`.
    #[error("per-note articulation duration overflows frame counter")]
    DurationFrameOverflow,
}

/// Source pitch for an explicit per-note glide.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub enum GlideSource {
    /// Signed semitone offset relative to the note's final tuned target pitch.
    Relative(Semitones),
    /// Authored keyboard key resolved through the same scope tuning as the target.
    Key(MidiNote),
}

/// Trajectory shape for an explicit per-note glide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use]
pub enum GlideInterpolation {
    /// Linear in musical pitch (exponential in frequency).
    #[default]
    Continuous,
    /// Chromatic glissando quantized to whole semitones relative to target.
    Stepped,
}

/// Validated per-note glide intent.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct NoteGlideIntent {
    from: GlideSource,
    duration: Seconds,
    interpolation: GlideInterpolation,
}

impl NoteGlideIntent {
    /// Construct a validated per-note glide intent.
    pub fn new(
        from: GlideSource,
        duration: Seconds,
        interpolation: GlideInterpolation,
    ) -> Result<Self, ArticulationError> {
        if let GlideSource::Relative(offset) = from {
            let st = offset.as_f32();
            if !st.is_finite() || st.abs() > MAX_GLIDE_SEMITONES {
                return Err(ArticulationError::GlideOffsetOutOfRange { semitones: st });
            }
        }
        let secs = duration.as_f32();
        if !secs.is_finite() || !(0.0..=MAX_GLIDE_SECONDS).contains(&secs) {
            return Err(ArticulationError::GlideDurationOutOfRange { seconds: secs });
        }
        Ok(Self {
            from,
            duration,
            interpolation,
        })
    }

    /// Glide source endpoint.
    pub const fn from(self) -> GlideSource {
        self.from
    }

    /// Glide duration in seconds (`0.0` snaps immediately while still overriding instrument glide).
    pub const fn duration(self) -> Seconds {
        self.duration
    }

    /// Continuous portamento vs chromatic stepped glissando.
    pub const fn interpolation(self) -> GlideInterpolation {
        self.interpolation
    }
}

/// Bipolar LFO waveform for per-note vibrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use]
pub enum VibratoShape {
    #[default]
    Sine,
    Triangle,
    Square,
    Saw,
}

/// Validated per-note vibrato intent.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct NoteVibratoIntent {
    depth: Semitones,
    rate: Hertz,
    fade_in: Seconds,
    shape: VibratoShape,
}

impl NoteVibratoIntent {
    /// Construct a validated per-note vibrato intent.
    pub fn new(
        depth: Semitones,
        rate: Hertz,
        fade_in: Seconds,
        shape: VibratoShape,
    ) -> Result<Self, ArticulationError> {
        let st = depth.as_f32();
        if !st.is_finite() || st.abs() > MAX_VIBRATO_SEMITONES {
            return Err(ArticulationError::VibratoDepthOutOfRange { semitones: st });
        }
        let hz = rate.as_f32();
        if !hz.is_finite() || !(0.0..=MAX_VIBRATO_RATE_HZ).contains(&hz) {
            return Err(ArticulationError::VibratoRateOutOfRange { hz });
        }
        let secs = fade_in.as_f32();
        if !secs.is_finite() || !(0.0..=MAX_VIBRATO_FADE_SECONDS).contains(&secs) {
            return Err(ArticulationError::VibratoFadeOutOfRange { seconds: secs });
        }
        Ok(Self {
            depth,
            rate,
            fade_in,
            shape,
        })
    }

    /// Signed peak pitch deviation in semitones.
    pub const fn depth(self) -> Semitones {
        self.depth
    }

    /// Vibrato LFO frequency in hertz.
    pub const fn rate(self) -> Hertz {
        self.rate
    }

    /// Linear fade-in duration in seconds (`0.0` reaches full depth immediately).
    pub const fn fade_in(self) -> Seconds {
        self.fade_in
    }

    /// LFO waveform shape.
    pub const fn shape(self) -> VibratoShape {
        self.shape
    }
}

/// Complete engine-domain per-note articulation intent attached to a projected note target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[must_use]
pub struct NoteArticulation {
    /// Request phrase continuation onto an eligible predecessor without retriggering envelopes.
    pub legato: bool,
    /// Optional explicit per-note pitch glide (overrides instrument/oscillator glide when present).
    pub glide: Option<NoteGlideIntent>,
    /// Optional per-note additive pitch vibrato (applied post-glide).
    pub vibrato: Option<NoteVibratoIntent>,
}

impl NoteArticulation {
    /// Plain note with no per-note legato, glide, or vibrato.
    pub const NONE: Self = Self {
        legato: false,
        glide: None,
        vibrato: None,
    };
}

/// Compact, `Copy`, audio-thread-ready articulation coefficients carried on note-on and
/// legato repitch events.
///
/// Resolved once off-thread against the note's scope tuning and sample rate so the audio
/// thread never touches tuning tables, project types, or fallible conversions.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct PreparedVoiceArticulation {
    pub(crate) glide_from_semitones: f32,
    pub(crate) glide_duration_frames: u32,
    pub(crate) vibrato_depth_semitones: f32,
    pub(crate) vibrato_rate_hz: f32,
    pub(crate) vibrato_fade_frames: u32,
    pub(crate) override_glide: bool,
    pub(crate) stepped: bool,
    pub(crate) vibrato_shape: VibratoShape,
}

impl Default for PreparedVoiceArticulation {
    fn default() -> Self {
        Self::NONE
    }
}

impl PreparedVoiceArticulation {
    /// Plain unarticulated note: use instrument/oscillator glide, no vibrato.
    pub const NONE: Self = Self {
        glide_from_semitones: 0.0,
        glide_duration_frames: 0,
        vibrato_depth_semitones: 0.0,
        vibrato_rate_hz: 0.0,
        vibrato_fade_frames: 0,
        override_glide: false,
        stepped: false,
        vibrato_shape: VibratoShape::Sine,
    };

    /// Whether this articulation has neither an explicit glide override nor active vibrato.
    #[must_use]
    pub const fn is_none(self) -> bool {
        !self.override_glide && self.vibrato_depth_semitones == 0.0
    }

    /// Resolve a validated [`NoteArticulation`] against the target key, optional scope tuning,
    /// and plan sample rate.
    pub fn prepare(
        intent: NoteArticulation,
        target_key: MidiNote,
        tuning: Option<&PreparedTuning>,
        sample_rate: SampleRate,
    ) -> Result<Self, ArticulationError> {
        let rate_hz = f64::from(sample_rate.as_f32());
        if !rate_hz.is_finite() || rate_hz <= 0.0 {
            return Err(ArticulationError::DurationFrameOverflow);
        }

        let (override_glide, stepped, glide_from_semitones, glide_duration_frames) =
            if let Some(glide) = intent.glide {
                let offset_st = match glide.from() {
                    GlideSource::Relative(st) => st.as_f32(),
                    GlideSource::Key(source_key) => {
                        let table = tuning.ok_or(ArticulationError::UnpitchedGlideSource)?;
                        let f_src = f64::from(table.frequency_of(source_key).as_f32());
                        let f_dst = f64::from(table.frequency_of(target_key).as_f32());
                        if !f_src.is_finite() || !f_dst.is_finite() || f_src <= 0.0 || f_dst <= 0.0
                        {
                            return Err(ArticulationError::InvalidGlideFrequencies);
                        }
                        let st = 12.0 * (f_src / f_dst).log2();
                        #[allow(clippy::cast_possible_truncation)]
                        let st_f32 = st as f32;
                        if !st_f32.is_finite() || st_f32.abs() > MAX_GLIDE_SEMITONES {
                            return Err(ArticulationError::GlideOffsetOutOfRange {
                                semitones: st_f32,
                            });
                        }
                        st_f32
                    }
                };
                let frames = seconds_to_frames(glide.duration(), rate_hz)?;
                (
                    true,
                    glide.interpolation() == GlideInterpolation::Stepped,
                    if frames == 0 { 0.0 } else { offset_st },
                    frames,
                )
            } else {
                (false, false, 0.0, 0)
            };

        let (vibrato_depth_semitones, vibrato_rate_hz, vibrato_fade_frames, vibrato_shape) =
            if let Some(vib) = intent.vibrato {
                let fade_frames = seconds_to_frames(vib.fade_in(), rate_hz)?;
                (
                    vib.depth().as_f32(),
                    vib.rate().as_f32(),
                    fade_frames,
                    vib.shape(),
                )
            } else {
                (0.0, 0.0, 0, VibratoShape::Sine)
            };

        Ok(Self {
            glide_from_semitones,
            glide_duration_frames,
            vibrato_depth_semitones,
            vibrato_rate_hz,
            vibrato_fade_frames,
            override_glide,
            stepped,
            vibrato_shape,
        })
    }
}

fn seconds_to_frames(duration: Seconds, sample_rate_hz: f64) -> Result<u32, ArticulationError> {
    let raw = (f64::from(duration.as_f32()) * sample_rate_hz).round();
    if !raw.is_finite() || raw < 0.0 || raw > f64::from(u32::MAX) {
        return Err(ArticulationError::DurationFrameOverflow);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(raw as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::TuningTable;

    #[test]
    fn continuous_glide_hits_exact_endpoints_and_midpoint() {
        let rate = SampleRate::new(48_000.0).unwrap();
        let glide = NoteGlideIntent::new(
            GlideSource::Relative(Semitones::new(12.0).unwrap()),
            Seconds::new(0.1).unwrap(),
            GlideInterpolation::Continuous,
        )
        .unwrap();
        let prepared = PreparedVoiceArticulation::prepare(
            NoteArticulation {
                legato: false,
                glide: Some(glide),
                vibrato: None,
            },
            MidiNote::new(60).unwrap(),
            None,
            rate,
        )
        .unwrap();
        assert_eq!(prepared.glide_duration_frames, 4800);

        let mut state = VoiceArticulationState::default();
        state.activate(prepared);

        let s0 = state.next_sample(48_000.0);
        assert!((s0.glide_ratio - 2.0).abs() < 1e-6, "s0={s0:?}");
        assert!((s0.filter_glide_semitones - 12.0).abs() < 1e-6);

        for _ in 1..2400 {
            let _ = state.next_sample(48_000.0);
        }
        let s_mid = state.next_sample(48_000.0);
        assert!(
            (s_mid.glide_ratio - std::f32::consts::SQRT_2).abs() < 1e-5,
            "mid={s_mid:?}"
        );
        assert!((s_mid.filter_glide_semitones - 6.0).abs() < 1e-5);

        for _ in 2401..4800 {
            let _ = state.next_sample(48_000.0);
        }
        let s_end = state.next_sample(48_000.0);
        assert_eq!(s_end.glide_ratio, 1.0);
        assert_eq!(s_end.filter_glide_semitones, 0.0);
    }

    #[test]
    fn stepped_glide_quantizes_chromatically_and_preserves_fractional_endpoints() {
        let rate = SampleRate::new(48_000.0).unwrap();
        for offset in [3.5_f32, -3.5_f32] {
            let glide = NoteGlideIntent::new(
                GlideSource::Relative(Semitones::new(offset).unwrap()),
                Seconds::new(0.01).unwrap(),
                GlideInterpolation::Stepped,
            )
            .unwrap();
            let prepared = PreparedVoiceArticulation::prepare(
                NoteArticulation {
                    legato: false,
                    glide: Some(glide),
                    vibrato: None,
                },
                MidiNote::new(60).unwrap(),
                None,
                rate,
            )
            .unwrap();
            let mut state = VoiceArticulationState::default();
            state.activate(prepared);

            // Sample 0 keeps the exact fractional source endpoint.
            let first = state.next_sample(48_000.0);
            assert!((first.filter_glide_semitones - offset).abs() < 1e-6);

            // Intermediate samples land only on whole chromatic semitones.
            for _ in 1..prepared.glide_duration_frames {
                let sample = state.next_sample(48_000.0);
                let frac =
                    (sample.filter_glide_semitones - sample.filter_glide_semitones.round()).abs();
                assert!(
                    frac < 1e-6,
                    "intermediate stepped sample must be whole semitone: {sample:?}"
                );
            }

            // Completion lands on exact target (0 st).
            let end = state.next_sample(48_000.0);
            assert_eq!(end.glide_ratio, 1.0);
            assert_eq!(end.filter_glide_semitones, 0.0);
        }
    }

    #[test]
    fn explicit_zero_time_glide_overrides_instrument_glide_without_sliding() {
        let rate = SampleRate::new(48_000.0).unwrap();
        let glide = NoteGlideIntent::new(
            GlideSource::Relative(Semitones::new(12.0).unwrap()),
            Seconds::ZERO,
            GlideInterpolation::Continuous,
        )
        .unwrap();
        let prepared = PreparedVoiceArticulation::prepare(
            NoteArticulation {
                legato: false,
                glide: Some(glide),
                vibrato: None,
            },
            MidiNote::new(60).unwrap(),
            None,
            rate,
        )
        .unwrap();
        assert!(prepared.override_glide);
        assert_eq!(prepared.glide_duration_frames, 0);

        let mut state = VoiceArticulationState::default();
        state.activate(prepared);
        assert!(state.is_active());
        let sample = state.next_sample(48_000.0);
        assert_eq!(sample.glide_ratio, 1.0);
        assert_eq!(sample.filter_glide_semitones, 0.0);
    }

    #[test]
    fn key_glide_uses_scope_tuning_ratio_in_19_tet() {
        let table = PreparedTuning::prepare(&TuningTable::equal_temperament_19()).unwrap();
        let rate = SampleRate::new(48_000.0).unwrap();
        let target = MidiNote::new(60).unwrap();
        let source = MidiNote::new(72).unwrap(); // 12 steps in 19-TET != 12 chromatic semitones
        let glide = NoteGlideIntent::new(
            GlideSource::Key(source),
            Seconds::new(0.1).unwrap(),
            GlideInterpolation::Continuous,
        )
        .unwrap();
        let prepared = PreparedVoiceArticulation::prepare(
            NoteArticulation {
                legato: false,
                glide: Some(glide),
                vibrato: None,
            },
            target,
            Some(&table),
            rate,
        )
        .unwrap();
        let expected_st = 12.0 * (12.0_f32 / 19.0_f32);
        assert!(
            (prepared.glide_from_semitones - expected_st).abs() < 1e-4,
            "got {} expected {}",
            prepared.glide_from_semitones,
            expected_st
        );
    }

    #[test]
    fn vibrato_fades_in_linearly_and_inverts_for_negative_depth() {
        let rate = SampleRate::new(48_000.0).unwrap();
        let pos_vib = NoteVibratoIntent::new(
            Semitones::new(1.0).unwrap(),
            Hertz::new(10.0).unwrap(),
            Seconds::new(0.05).unwrap(), // 2400 frames
            VibratoShape::Square,
        )
        .unwrap();
        let neg_vib = NoteVibratoIntent::new(
            Semitones::new(-1.0).unwrap(),
            Hertz::new(10.0).unwrap(),
            Seconds::new(0.05).unwrap(),
            VibratoShape::Square,
        )
        .unwrap();
        let mut s_pos = VoiceArticulationState::default();
        let mut s_neg = VoiceArticulationState::default();
        s_pos.activate(
            PreparedVoiceArticulation::prepare(
                NoteArticulation {
                    legato: false,
                    glide: None,
                    vibrato: Some(pos_vib),
                },
                MidiNote::new(60).unwrap(),
                None,
                rate,
            )
            .unwrap(),
        );
        s_neg.activate(
            PreparedVoiceArticulation::prepare(
                NoteArticulation {
                    legato: false,
                    glide: None,
                    vibrato: Some(neg_vib),
                },
                MidiNote::new(60).unwrap(),
                None,
                rate,
            )
            .unwrap(),
        );

        // At sample 0 with positive fade_in, depth starts at 0.0 -> ratio 1.0.
        let p0 = s_pos.next_sample(48_000.0);
        let n0 = s_neg.next_sample(48_000.0);
        assert_eq!(p0.vibrato_ratio, 1.0);
        assert_eq!(n0.vibrato_ratio, 1.0);
        assert_eq!(p0.glide_ratio, 0.0);

        // At sample 1200 (halfway through 50ms fade, phase = 0.25 -> square = +1.0): +0.5 st vs -0.5 st.
        for _ in 1..1200 {
            let _ = s_pos.next_sample(48_000.0);
            let _ = s_neg.next_sample(48_000.0);
        }
        let p_half = s_pos.next_sample(48_000.0);
        let n_half = s_neg.next_sample(48_000.0);
        assert!((p_half.vibrato_ratio - (0.5_f32 / 12.0).exp2()).abs() < 1e-5);
        assert!((n_half.vibrato_ratio - (-0.5_f32 / 12.0).exp2()).abs() < 1e-5);
    }
}
