//! Shared audio coordinate scales with bidirectional domain ↔ normalized `[0.0, 1.0]` mapping
//! and formatted axis ticks/hover readouts.

use thiserror::Error;

/// Error constructing an invalid 2D visualization scale or viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum VizError {
    /// Scale bounds are non-finite or inverted (`min >= max`).
    #[error("invalid bounds for {field}")]
    InvalidBounds { field: &'static str },
    /// Logarithmic scale requires strictly positive minimum frequency.
    #[error("logarithmic scale requires strictly positive bounds")]
    NonPositiveLogBound,
    /// Discrete visualization dimension lies outside its bounded domain.
    #[error("{field} must lie within {min}..={max}")]
    OutOfRange {
        field: &'static str,
        min: usize,
        max: usize,
    },
}

/// One labeled or unlabeled gridline tick along an axis in normalized `[0.0, 1.0]` space.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct AxisTick {
    /// Position along the axis in `[0.0, 1.0]`.
    pub norm: f32,
    /// Major ticks carry labels and heavier lines; minor ticks are subtle guides.
    pub major: bool,
    /// Human-readable tick label (empty for unlabeled minor ticks).
    pub label: String,
}

/// Linear numeric scale (bipolar amplitude, phase correlation, normalized parameters).
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LinearScale {
    min: f64,
    max: f64,
}

impl LinearScale {
    /// Standard bipolar `[-1.0, +1.0]` audio amplitude scale.
    pub const BIPOLAR: Self = Self {
        min: -1.0,
        max: 1.0,
    };

    /// Standard unipolar `[0.0, 1.0]` normalized scale.
    pub const UNIT: Self = Self { min: 0.0, max: 1.0 };

    /// Validate strictly ordered finite `[min, max]` bounds.
    pub fn new(min: f64, max: f64) -> Result<Self, VizError> {
        if !min.is_finite() || !max.is_finite() || min >= max {
            return Err(VizError::InvalidBounds {
                field: "linear_scale",
            });
        }
        Ok(Self { min, max })
    }

    pub const fn min(self) -> f64 {
        self.min
    }

    pub const fn max(self) -> f64 {
        self.max
    }

    /// Map domain value into `[0.0, 1.0]` (clamped).
    #[must_use]
    pub fn domain_to_norm(self, value: f64) -> f32 {
        if !value.is_finite() {
            return 0.0;
        }
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) as f32
    }

    /// Map normalized `[0.0, 1.0]` coordinate back to domain units.
    #[must_use]
    pub fn norm_to_domain(self, norm: f32) -> f64 {
        let n = f64::from(norm.clamp(0.0, 1.0));
        self.min + n * (self.max - self.min)
    }

    /// Generate `steps + 1` evenly spaced ticks.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn ticks(self, steps: usize) -> Vec<AxisTick> {
        let count = steps.max(1);
        let mut out = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let norm = (i as f64 / count as f64) as f32;
            let val = self.norm_to_domain(norm);
            let label = if val.abs() < 1e-9 {
                "0".to_owned()
            } else {
                format!("{val:+.2}")
            };
            out.push(AxisTick {
                norm,
                major: i == 0 || i == count || (count.is_multiple_of(2) && i == count / 2),
                label,
            });
        }
        out
    }
}

/// Logarithmic frequency scale (`20 Hz..20 kHz` standard) with decade/musical ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LogFrequencyScale {
    min_hz: f64,
    max_hz: f64,
    log_min: f64,
    log_max: f64,
}

impl LogFrequencyScale {
    /// Standard audible spectrum range (`20 Hz..20 kHz`).
    pub fn audio_default() -> Self {
        Self {
            min_hz: 20.0,
            max_hz: 20_000.0,
            log_min: 20.0_f64.ln(),
            log_max: 20_000.0_f64.ln(),
        }
    }

    /// Construct a logarithmic frequency scale with strictly positive `min_hz < max_hz`.
    pub fn new(min_hz: f64, max_hz: f64) -> Result<Self, VizError> {
        if !min_hz.is_finite() || !max_hz.is_finite() || min_hz <= 0.0 || max_hz <= 0.0 {
            return Err(VizError::NonPositiveLogBound);
        }
        if min_hz >= max_hz {
            return Err(VizError::InvalidBounds {
                field: "frequency_hz",
            });
        }
        Ok(Self {
            min_hz,
            max_hz,
            log_min: min_hz.ln(),
            log_max: max_hz.ln(),
        })
    }

    pub const fn min_hz(self) -> f64 {
        self.min_hz
    }

    pub const fn max_hz(self) -> f64 {
        self.max_hz
    }

    /// Map frequency in Hz to normalized `[0.0, 1.0]` position.
    #[must_use]
    pub fn hz_to_norm(self, hz: f64) -> f32 {
        if !hz.is_finite() || hz <= self.min_hz {
            return 0.0;
        }
        if hz >= self.max_hz {
            return 1.0;
        }
        ((hz.ln() - self.log_min) / (self.log_max - self.log_min)).clamp(0.0, 1.0) as f32
    }

    /// Map normalized `[0.0, 1.0]` position back to Hz.
    #[must_use]
    pub fn norm_to_hz(self, norm: f32) -> f64 {
        let n = f64::from(norm.clamp(0.0, 1.0));
        (self.log_min + n * (self.log_max - self.log_min)).exp()
    }

    /// Standard decade + 2/5 sub-decade audio frequency ticks.
    #[must_use]
    pub fn ticks(self) -> Vec<AxisTick> {
        const CANDIDATES: &[(f64, bool, &str)] = &[
            (20.0, true, "20 Hz"),
            (30.0, false, ""),
            (40.0, false, ""),
            (50.0, true, "50"),
            (60.0, false, ""),
            (80.0, false, ""),
            (100.0, true, "100"),
            (200.0, true, "200"),
            (300.0, false, ""),
            (500.0, true, "500"),
            (1_000.0, true, "1 kHz"),
            (2_000.0, true, "2k"),
            (3_000.0, false, ""),
            (5_000.0, true, "5k"),
            (10_000.0, true, "10 kHz"),
            (20_000.0, true, "20k"),
        ];
        let mut out = Vec::new();
        for &(hz, major, label) in CANDIDATES {
            if hz >= self.min_hz && hz <= self.max_hz {
                out.push(AxisTick {
                    norm: self.hz_to_norm(hz),
                    major,
                    label: label.to_owned(),
                });
            }
        }
        out
    }

    /// Format a hover readout string including nearest musical pitch (e.g. `"440.0 Hz (A4)"`).
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn format_readout(self, norm: f32) -> String {
        let hz = self.norm_to_hz(norm);
        let freq_str = if hz >= 1_000.0 {
            format!("{:.2} kHz", hz / 1_000.0)
        } else {
            format!("{hz:.1} Hz")
        };
        if (16.0..=16_000.0).contains(&hz) {
            let midi = (69.0 + 12.0 * (hz / 440.0).log2()).round() as i32;
            const NAMES: [&str; 12] = [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
            ];
            let pc = usize::try_from(midi.rem_euclid(12)).unwrap_or(0);
            let oct = midi.div_euclid(12) - 1;
            format!("{freq_str} ({}{oct})", NAMES[pc])
        } else {
            freq_str
        }
    }
}

/// Decibel / LUFS vertical amplitude scale (e.g. `-96..+6 dB` or `-60..0 dB`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct DecibelScale {
    min_db: f64,
    max_db: f64,
}

impl DecibelScale {
    /// Standard spectrum analyzer range (`-96..0 dB`).
    pub const SPECTRUM: Self = Self {
        min_db: -96.0,
        max_db: 0.0,
    };

    /// Standard mixer / peak meter range (`-60..+6 dB`).
    pub const METER: Self = Self {
        min_db: -60.0,
        max_db: 6.0,
    };

    /// Standard A/B delta spectrum range (`-24..+24 dB`).
    pub const DELTA: Self = Self {
        min_db: -24.0,
        max_db: 24.0,
    };

    /// Validate finite ordered `[min_db, max_db]` bounds.
    pub fn new(min_db: f64, max_db: f64) -> Result<Self, VizError> {
        if !min_db.is_finite() || !max_db.is_finite() || min_db >= max_db {
            return Err(VizError::InvalidBounds {
                field: "decibel_scale",
            });
        }
        Ok(Self { min_db, max_db })
    }

    pub const fn min_db(self) -> f64 {
        self.min_db
    }

    pub const fn max_db(self) -> f64 {
        self.max_db
    }

    /// Map dB value to normalized `[0.0, 1.0]` (`0.0` = `min_db`, `1.0` = `max_db`).
    #[must_use]
    pub fn db_to_norm(self, db: f64) -> f32 {
        if !db.is_finite() {
            return 0.0;
        }
        ((db - self.min_db) / (self.max_db - self.min_db)).clamp(0.0, 1.0) as f32
    }

    /// Map normalized `[0.0, 1.0]` coordinate back to dB.
    #[must_use]
    pub fn norm_to_db(self, norm: f32) -> f64 {
        let n = f64::from(norm.clamp(0.0, 1.0));
        self.min_db + n * (self.max_db - self.min_db)
    }

    /// Generate clean dB ticks spaced by `step_db` (e.g. `12.0` or `6.0`).
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn ticks(self, step_db: f64) -> Vec<AxisTick> {
        let step = if step_db.is_finite() && step_db > 0.0 {
            step_db
        } else {
            12.0
        };
        let first = (self.min_db / step).ceil() * step;
        let mut out = Vec::new();
        let mut db = first;
        while db <= self.max_db + 1e-6 && out.len() < 64 {
            let label = if db.abs() < 1e-6 {
                "0 dB".to_owned()
            } else {
                format!("{db:+.0} dB")
            };
            out.push(AxisTick {
                norm: self.db_to_norm(db),
                major: (db / (step * 2.0)).fract().abs() < 1e-6 || db.abs() < 1e-6,
                label,
            });
            db += step;
        }
        out
    }

    /// Format a dB hover readout (e.g. `"-12.4 dB"`).
    #[must_use]
    pub fn format_readout(self, norm: f32) -> String {
        format!("{:+.1} dB", self.norm_to_db(norm))
    }
}

/// Time axis display unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub enum TimeUnit {
    Seconds,
    Milliseconds,
    Samples,
    Beats,
}

/// Linear time axis supporting seconds, milliseconds, samples, or beats.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct TimeScale {
    start: f64,
    end: f64,
    unit: TimeUnit,
}

impl TimeScale {
    /// Construct a time scale spanning `[start, end]` in `unit`.
    pub fn new(start: f64, end: f64, unit: TimeUnit) -> Result<Self, VizError> {
        if !start.is_finite() || !end.is_finite() || start >= end {
            return Err(VizError::InvalidBounds {
                field: "time_scale",
            });
        }
        Ok(Self { start, end, unit })
    }

    pub const fn start(self) -> f64 {
        self.start
    }

    pub const fn end(self) -> f64 {
        self.end
    }

    pub const fn unit(self) -> TimeUnit {
        self.unit
    }

    /// Map time value to normalized `[0.0, 1.0]`.
    #[must_use]
    pub fn time_to_norm(self, value: f64) -> f32 {
        if !value.is_finite() {
            return 0.0;
        }
        ((value - self.start) / (self.end - self.start)).clamp(0.0, 1.0) as f32
    }

    /// Map normalized `[0.0, 1.0]` back to domain time units.
    #[must_use]
    pub fn norm_to_time(self, norm: f32) -> f64 {
        let n = f64::from(norm.clamp(0.0, 1.0));
        self.start + n * (self.end - self.start)
    }

    /// Format a time value with its unit suffix.
    #[must_use]
    pub fn format_value(self, value: f64) -> String {
        match self.unit {
            TimeUnit::Seconds => format!("{value:.2} s"),
            TimeUnit::Milliseconds => format!("{value:.1} ms"),
            TimeUnit::Samples => format!("{value:.0} smp"),
            TimeUnit::Beats => format!("{value:.2} beat"),
        }
    }

    /// Generate `divisions + 1` evenly spaced time ticks.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn ticks(self, divisions: usize) -> Vec<AxisTick> {
        let count = divisions.max(1);
        let mut out = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let norm = (i as f64 / count as f64) as f32;
            let val = self.norm_to_time(norm);
            out.push(AxisTick {
                norm,
                major: i == 0 || i == count || i % 2 == 0,
                label: self.format_value(val),
            });
        }
        out
    }
}

/// Polymorphic wrapper over all shared audio visualization axis scales.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub enum AxisScale {
    Linear(LinearScale),
    LogFrequency(LogFrequencyScale),
    Decibel(DecibelScale),
    Time(TimeScale),
}

impl AxisScale {
    /// Map domain value into `[0.0, 1.0]`.
    #[must_use]
    pub fn domain_to_norm(self, value: f64) -> f32 {
        match self {
            Self::Linear(s) => s.domain_to_norm(value),
            Self::LogFrequency(s) => s.hz_to_norm(value),
            Self::Decibel(s) => s.db_to_norm(value),
            Self::Time(s) => s.time_to_norm(value),
        }
    }

    /// Map normalized `[0.0, 1.0]` coordinate back into domain units.
    #[must_use]
    pub fn norm_to_domain(self, norm: f32) -> f64 {
        match self {
            Self::Linear(s) => s.norm_to_domain(norm),
            Self::LogFrequency(s) => s.norm_to_hz(norm),
            Self::Decibel(s) => s.norm_to_db(norm),
            Self::Time(s) => s.norm_to_time(norm),
        }
    }

    /// Format a human-readable hover readout at `norm`.
    #[must_use]
    pub fn format_readout(self, norm: f32) -> String {
        match self {
            Self::Linear(s) => format!("{:.3}", s.norm_to_domain(norm)),
            Self::LogFrequency(s) => s.format_readout(norm),
            Self::Decibel(s) => s.format_readout(norm),
            Self::Time(s) => s.format_value(s.norm_to_time(norm)),
        }
    }
}
