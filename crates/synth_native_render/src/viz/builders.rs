//! Built-in 2D scene builders connecting every [`crate::analysis`] analyzer and generic
//! frequency/time response curves to [`VizScene`].

use super::scales::{DecibelScale, LinearScale, LogFrequencyScale, TimeScale, TimeUnit, VizError};
use super::scene::{LabelAlign, ScatterSample, VizPoint, VizPrimitive, VizRect, VizRole, VizScene};
use crate::analysis::{
    LevelReading, OscilloscopeFrame, PitchEstimate, SpectrogramAnalyzer, SpectrumAnalyzer,
    SpectrumReference, TriggerMode, VectorscopeAnalyzer, VectorscopePoint, WaveformBucket,
    WaveformMipmap,
};

/// Display options for [`build_oscilloscope_scene`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct OscilloscopeViewSpec {
    pub amplitude_scale: LinearScale,
    pub trigger_overlay: Option<TriggerMode>,
    /// Maximum rendered points (downsamples via min/max envelope when trace exceeds this).
    pub max_points: usize,
}

impl Default for OscilloscopeViewSpec {
    fn default() -> Self {
        Self {
            amplitude_scale: LinearScale::BIPOLAR,
            trigger_overlay: None,
            max_points: 512,
        }
    }
}

/// Build a 2D oscilloscope scene (grid, time ticks, trigger marker, L/R traces).
#[allow(clippy::cast_precision_loss)]
pub fn build_oscilloscope_scene(
    frame: &OscilloscopeFrame,
    spec: &OscilloscopeViewSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = "Oscilloscope".to_owned();

    // Horizontal amplitude grid.
    for tick in spec.amplitude_scale.ticks(4) {
        let y = 1.0 - tick.norm;
        scene.push(VizPrimitive::GridLine {
            start: VizPoint::new(0.0, y),
            end: VizPoint::new(1.0, y),
            role: if tick.major {
                VizRole::GridMajor
            } else {
                VizRole::GridMinor
            },
        });
        if tick.major && !tick.label.is_empty() {
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(0.01, (y - 0.01).clamp(0.04, 0.98)),
                text: tick.label,
                role: VizRole::AxisLabel,
                align: LabelAlign::Left,
            });
        }
    }

    // Vertical time grid.
    let dur_ms = (frame.left.len() as f64 / f64::from(frame.sample_rate.as_u32())) * 1000.0;
    if let Ok(time_scale) = TimeScale::new(0.0, dur_ms.max(0.001), TimeUnit::Milliseconds) {
        for tick in time_scale.ticks(4) {
            scene.push(VizPrimitive::GridLine {
                start: VizPoint::new(tick.norm, 0.0),
                end: VizPoint::new(tick.norm, 1.0),
                role: if tick.major {
                    VizRole::GridMajor
                } else {
                    VizRole::GridMinor
                },
            });
            if tick.major {
                scene.push(VizPrimitive::Label {
                    at: VizPoint::new(tick.norm.clamp(0.03, 0.97), 0.98),
                    text: tick.label,
                    role: VizRole::AxisLabel,
                    align: LabelAlign::Center,
                });
            }
        }
    }

    // Trigger threshold overlay (scaled by the frame's applied display gain so the line
    // matches the displayed trace amplitude).
    if let Some(TriggerMode::RisingEdge(lvl) | TriggerMode::FallingEdge(lvl)) = spec.trigger_overlay
    {
        let displayed_level = f64::from(lvl.as_f32()) * f64::from(frame.gain.as_f32());
        let y = 1.0 - spec.amplitude_scale.domain_to_norm(displayed_level);
        scene.push(VizPrimitive::MarkerLine {
            horizontal: true,
            pos: y,
            label: Some(format!("Trig {:+.2}", lvl.as_f32())),
            role: VizRole::MarkerTrigger,
        });
    }

    let push_trace = |samples: &[f32], role: VizRole, out: &mut VizScene| {
        if samples.len() < 2 {
            return;
        }
        let limit = spec.max_points.max(2);
        if samples.len() <= limit {
            let denom = (samples.len() - 1) as f32;
            let points = samples
                .iter()
                .enumerate()
                .map(|(i, &s)| {
                    let x = i as f32 / denom;
                    let y = 1.0 - spec.amplitude_scale.domain_to_norm(f64::from(s));
                    VizPoint::new(x, y)
                })
                .collect();
            out.push(VizPrimitive::Polyline {
                points,
                role,
                stroke_width: 1.5,
            });
        } else {
            let mut xs = Vec::with_capacity(limit);
            let mut y_top = Vec::with_capacity(limit);
            let mut y_bottom = Vec::with_capacity(limit);
            for b in 0..limit {
                let i0 = (b * samples.len()) / limit;
                let i1 = (((b + 1) * samples.len()) / limit)
                    .max(i0 + 1)
                    .min(samples.len());
                let mut lo = f32::INFINITY;
                let mut hi = f32::NEG_INFINITY;
                for &s in &samples[i0..i1] {
                    if s < lo {
                        lo = s;
                    }
                    if s > hi {
                        hi = s;
                    }
                }
                xs.push(b as f32 / (limit - 1) as f32);
                y_top.push(1.0 - spec.amplitude_scale.domain_to_norm(f64::from(hi)));
                y_bottom.push(1.0 - spec.amplitude_scale.domain_to_norm(f64::from(lo)));
            }
            out.push(VizPrimitive::MinMaxBand {
                xs,
                y_top,
                y_bottom,
                role,
            });
        }
    };

    if let Some(right) = &frame.right {
        push_trace(right, VizRole::SecondaryTrace, scene);
    }
    push_trace(&frame.left, VizRole::PrimaryTrace, scene);
}

/// Display mode for [`build_spectrum_scene`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use]
pub enum SpectrumViewMode {
    /// Live magnitude spectrum (with optional A/B reference overlay).
    #[default]
    Magnitude,
    /// Difference (`current - reference`) in dB centered at `0 dB`.
    Delta,
}

/// Display options for [`build_spectrum_scene`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct SpectrumViewSpec {
    pub freq_scale: LogFrequencyScale,
    pub db_scale: DecibelScale,
    pub delta_scale: DecibelScale,
    pub mode: SpectrumViewMode,
    pub show_peak_hold: bool,
    pub fill_under_curve: bool,
}

impl Default for SpectrumViewSpec {
    fn default() -> Self {
        Self {
            freq_scale: LogFrequencyScale::audio_default(),
            db_scale: DecibelScale::SPECTRUM,
            delta_scale: DecibelScale::DELTA,
            mode: SpectrumViewMode::Magnitude,
            show_peak_hold: true,
            fill_under_curve: true,
        }
    }
}

/// Build a 2D spectrum scene with log-Hz grid, dB scale, peak hold, and A/B reference or delta.
pub fn build_spectrum_scene(
    analyzer: &SpectrumAnalyzer,
    reference: Option<&SpectrumReference>,
    spec: &SpectrumViewSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = match spec.mode {
        SpectrumViewMode::Magnitude => "Spectrum".to_owned(),
        SpectrumViewMode::Delta => "Spectrum A/B Delta".to_owned(),
    };

    let active_db_scale = match spec.mode {
        SpectrumViewMode::Magnitude => spec.db_scale,
        SpectrumViewMode::Delta => spec.delta_scale,
    };

    // Frequency grid.
    for tick in spec.freq_scale.ticks() {
        scene.push(VizPrimitive::GridLine {
            start: VizPoint::new(tick.norm, 0.0),
            end: VizPoint::new(tick.norm, 1.0),
            role: if tick.major {
                VizRole::GridMajor
            } else {
                VizRole::GridMinor
            },
        });
        if tick.major && !tick.label.is_empty() {
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(tick.norm.clamp(0.03, 0.97), 0.98),
                text: tick.label,
                role: VizRole::AxisLabel,
                align: LabelAlign::Center,
            });
        }
    }

    // Decibel grid.
    let step = match spec.mode {
        SpectrumViewMode::Magnitude => 12.0,
        SpectrumViewMode::Delta => 6.0,
    };
    for tick in active_db_scale.ticks(step) {
        let y = 1.0 - tick.norm;
        scene.push(VizPrimitive::GridLine {
            start: VizPoint::new(0.0, y),
            end: VizPoint::new(1.0, y),
            role: if tick.major {
                VizRole::GridMajor
            } else {
                VizRole::GridMinor
            },
        });
        if tick.major {
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(0.01, (y - 0.01).clamp(0.04, 0.95)),
                text: tick.label,
                role: VizRole::AxisLabel,
                align: LabelAlign::Left,
            });
        }
    }

    let freqs = analyzer.frequencies_hz();
    let map_curve = |mags: &[f32], scale: DecibelScale| -> Vec<VizPoint> {
        let mut pts = Vec::with_capacity(freqs.len());
        for (&hz, &db) in freqs.iter().zip(mags.iter()) {
            let hz_f64 = f64::from(hz);
            if hz_f64 < spec.freq_scale.min_hz() || hz_f64 > spec.freq_scale.max_hz() {
                continue;
            }
            let x = spec.freq_scale.hz_to_norm(hz_f64);
            let y = 1.0 - scale.db_to_norm(f64::from(db));
            pts.push(VizPoint::new(x, y));
        }
        pts
    };

    match spec.mode {
        SpectrumViewMode::Magnitude => {
            if let Some(ref_snap) = reference
                && ref_snap.sample_rate == analyzer.config().sample_rate
                && ref_snap.fft_size == analyzer.config().fft_size
                && ref_snap.magnitudes_db.len() == freqs.len()
            {
                let ref_pts = map_curve(&ref_snap.magnitudes_db, spec.db_scale);
                scene.push(VizPrimitive::Polyline {
                    points: ref_pts,
                    role: VizRole::ReferenceTrace,
                    stroke_width: 1.25,
                });
            }
            if spec.show_peak_hold {
                let peak_pts = map_curve(analyzer.peak_hold_db(), spec.db_scale);
                scene.push(VizPrimitive::Polyline {
                    points: peak_pts,
                    role: VizRole::PeakHold,
                    stroke_width: 1.0,
                });
            }
            let live_pts = map_curve(analyzer.magnitudes_db(), spec.db_scale);
            if spec.fill_under_curve {
                scene.push(VizPrimitive::FilledCurve {
                    points: live_pts.clone(),
                    baseline_y: 1.0,
                    role: VizRole::FillPrimary,
                });
            }
            scene.push(VizPrimitive::Polyline {
                points: live_pts,
                role: VizRole::PrimaryTrace,
                stroke_width: 1.5,
            });
        }
        SpectrumViewMode::Delta => {
            let zero_y = 1.0 - spec.delta_scale.db_to_norm(0.0);
            scene.push(VizPrimitive::MarkerLine {
                horizontal: true,
                pos: zero_y,
                label: Some("0 dB".to_owned()),
                role: VizRole::GridMajor,
            });
            if let Some(ref_snap) = reference {
                let mut diff = Vec::new();
                if analyzer.diff_against(ref_snap, &mut diff).is_ok() {
                    let delta_pts = map_curve(&diff, spec.delta_scale);
                    if spec.fill_under_curve {
                        scene.push(VizPrimitive::FilledCurve {
                            points: delta_pts.clone(),
                            baseline_y: zero_y,
                            role: VizRole::DeltaTrace,
                        });
                    }
                    scene.push(VizPrimitive::Polyline {
                        points: delta_pts,
                        role: VizRole::DeltaTrace,
                        stroke_width: 1.5,
                    });
                }
            }
        }
    }
}

/// Validated vertical row count for spectrogram heatmap rendering (`1..=1024`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct SpectrogramRows(usize);

impl SpectrogramRows {
    /// Minimum vertical row count.
    pub const MIN: usize = 1;
    /// Maximum vertical row count to bound heatmap grid allocation.
    pub const MAX: usize = 1024;
    /// Default balanced log-frequency spectrogram resolution (`64` rows).
    pub const DEFAULT: Self = Self(64);

    /// Construct a validated spectrogram row count within `1..=1024`.
    pub fn new(rows: usize) -> Result<Self, VizError> {
        if !(Self::MIN..=Self::MAX).contains(&rows) {
            return Err(VizError::OutOfRange {
                field: "vertical_rows",
                min: Self::MIN,
                max: Self::MAX,
            });
        }
        Ok(Self(rows))
    }

    /// Underlying row count.
    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

impl Default for SpectrogramRows {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Display options for [`build_spectrogram_scene`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct SpectrogramViewSpec {
    pub freq_scale: LogFrequencyScale,
    /// Bounded number of vertical log-frequency rows emitted into the `Heatmap2D` grid.
    pub vertical_rows: SpectrogramRows,
}

impl Default for SpectrogramViewSpec {
    fn default() -> Self {
        Self {
            freq_scale: LogFrequencyScale::audio_default(),
            vertical_rows: SpectrogramRows::DEFAULT,
        }
    }
}

/// Build a 2D log-frequency spectrogram heatmap scene (`width = retained slices`, `height = rows`).
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn build_spectrogram_scene(
    analyzer: &SpectrogramAnalyzer,
    spec: &SpectrogramViewSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = "Spectrogram".to_owned();

    let cols = analyzer.retained_slices();
    let rows = spec.vertical_rows.as_usize();
    let bins = analyzer.bin_count();
    let cfg = analyzer.config();

    if cols > 0
        && bins > 1
        && let Some(cell_count) = cols.checked_mul(rows)
    {
        // Precompute the inclusive FFT bin span for each vertical log-frequency row
        // (top = max_hz, bottom = min_hz) so narrow-band tones between row centers are
        // preserved by max-pooling rather than dropped by nearest-bin sampling. Rows whose
        // band lies strictly above Nyquist carry `None` and remain at 0.0.
        let mut row_ranges: Vec<Option<(usize, usize)>> = Vec::with_capacity(rows);
        let nyquist = f64::from(cfg.sample_rate.as_u32()) * 0.5;
        let denom = rows.saturating_sub(1).max(1) as f32;
        for r in 0..rows {
            let norm_hi = if r == 0 {
                1.0
            } else {
                (1.0 - (r as f32 - 0.5) / denom).clamp(0.0, 1.0)
            };
            let norm_lo = if r + 1 >= rows {
                0.0
            } else {
                (1.0 - (r as f32 + 0.5) / denom).clamp(0.0, 1.0)
            };
            let hz_lo = spec.freq_scale.norm_to_hz(norm_lo);
            let hz_hi = spec.freq_scale.norm_to_hz(norm_hi);
            if hz_lo > nyquist {
                row_ranges.push(None);
            } else {
                let hz_hi_eff = hz_hi.min(nyquist);
                let bin_lo = ((hz_lo / nyquist) * (bins - 1) as f64)
                    .floor()
                    .clamp(0.0, (bins - 1) as f64) as usize;
                let bin_hi = ((hz_hi_eff / nyquist) * (bins - 1) as f64)
                    .ceil()
                    .clamp(0.0, (bins - 1) as f64) as usize;
                row_ranges.push(Some((bin_lo, bin_hi.max(bin_lo))));
            }
        }

        let mut values = vec![0.0_f32; cell_count];
        for c in 0..cols {
            if let Some(slice) = analyzer.slice(c) {
                for (r, &range_opt) in row_ranges.iter().enumerate() {
                    if let Some((bin_lo, bin_hi)) = range_opt {
                        let mut peak = 0.0_f32;
                        for &v in &slice.normalized[bin_lo..=bin_hi] {
                            if v > peak {
                                peak = v;
                            }
                        }
                        values[r * cols + c] = peak;
                    }
                }
            }
        }
        // Combine analyzer instance identity, reset epoch, slice count, analyzer geometry, and
        // view mapping into a deterministic 64-bit FNV-1a revision so renderers invalidate
        // cached textures on source switches, new slices, resets, or zoom/resolution changes.
        let mut rev: u64 = 0xcbf2_9ce4_8422_2325;
        for word in [
            analyzer.instance_id(),
            analyzer.reset_epoch(),
            analyzer.slices_written(),
            u64::from(cfg.sample_rate.as_u32()),
            cfg.fft_size.as_usize() as u64,
            rows as u64,
            spec.freq_scale.min_hz().to_bits(),
            spec.freq_scale.max_hz().to_bits(),
            u64::from(cfg.floor.as_f32().to_bits()),
            u64::from(cfg.ceiling_db.to_bits()),
        ] {
            for byte in word.to_le_bytes() {
                rev ^= u64::from(byte);
                rev = rev.wrapping_mul(0x0100_0000_01b3);
            }
        }
        scene.push(VizPrimitive::Heatmap2D {
            rect: VizRect::UNIT,
            width: cols,
            height: rows,
            revision: rev,
            values,
        });
    }

    // Frequency guide labels on left edge.
    for tick in spec.freq_scale.ticks() {
        if tick.major && !tick.label.is_empty() {
            let y = 1.0 - tick.norm;
            scene.push(VizPrimitive::GridLine {
                start: VizPoint::new(0.0, y),
                end: VizPoint::new(1.0, y),
                role: VizRole::GridMinor,
            });
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(0.01, (y - 0.01).clamp(0.04, 0.96)),
                text: tick.label,
                role: VizRole::AxisLabel,
                align: LabelAlign::Left,
            });
        }
    }
}

/// Display options for [`build_level_meter_scene`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LevelMeterViewSpec {
    pub db_scale: DecibelScale,
    pub warning_db: f64,
    pub show_lufs_readout: bool,
}

impl Default for LevelMeterViewSpec {
    fn default() -> Self {
        Self {
            db_scale: DecibelScale::METER,
            warning_db: -6.0,
            show_lufs_readout: true,
        }
    }
}

/// Build a 2D stereo level & loudness meter scene (L/R bars, RMS, peak hold, dB scale, LUFS).
pub fn build_level_meter_scene(
    reading: &LevelReading,
    spec: &LevelMeterViewSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = "Level Meter".to_owned();

    let bar_top = 0.04_f32;
    let bar_height = 0.84_f32;
    for tick in spec.db_scale.ticks(6.0) {
        let y = bar_top + (1.0 - tick.norm) * bar_height;
        scene.push(VizPrimitive::GridLine {
            start: VizPoint::new(0.0, y),
            end: VizPoint::new(1.0, y),
            role: if tick.major {
                VizRole::GridMajor
            } else {
                VizRole::GridMinor
            },
        });
        if tick.major {
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(0.98, (y - 0.01).clamp(bar_top, bar_top + bar_height)),
                text: tick.label,
                role: VizRole::AxisLabel,
                align: LabelAlign::Right,
            });
        }
    }

    let bars = [
        (0, VizRect::new(0.12, bar_top, 0.24, bar_height)),
        (1, VizRect::new(0.42, bar_top, 0.24, bar_height)),
    ];
    for (ch, rect) in bars {
        let peak_db = f64::from(reading.peak_db[ch]);
        let role = if reading.clipped[ch] {
            VizRole::MeterClip
        } else if peak_db >= spec.warning_db {
            VizRole::MeterWarning
        } else {
            VizRole::MeterNominal
        };
        scene.push(VizPrimitive::MeterBar {
            rect,
            vertical: true,
            fill_norm: spec.db_scale.db_to_norm(peak_db),
            rms_norm: Some(spec.db_scale.db_to_norm(f64::from(reading.rms_db[ch]))),
            peak_hold_norm: Some(
                spec.db_scale
                    .db_to_norm(f64::from(reading.peak_hold_db[ch])),
            ),
            clipped: reading.clipped[ch],
            role,
        });
    }

    if spec.show_lufs_readout {
        scene.push(VizPrimitive::Label {
            at: VizPoint::new(0.5, 0.96),
            text: format!(
                "M {:.1}  S {:.1}  I {:.1} LUFS  TP {:.1} dBTP",
                reading.momentary_lufs,
                reading.short_term_lufs,
                reading.integrated_lufs,
                reading.true_peak_db[0].max(reading.true_peak_db[1])
            ),
            role: VizRole::AxisLabel,
            align: LabelAlign::Center,
        });
    }
}

/// Display options for [`build_vectorscope_scene`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct VectorscopeViewSpec {
    pub show_correlation_bar: bool,
}

impl Default for VectorscopeViewSpec {
    fn default() -> Self {
        Self {
            show_correlation_bar: true,
        }
    }
}

/// Build a 2D stereo vectorscope / goniometer scene with M/S crosshairs and correlation bar.
pub fn build_vectorscope_scene(
    analyzer: &VectorscopeAnalyzer,
    spec: &VectorscopeViewSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = "Vectorscope".to_owned();

    let scope_height = if spec.show_correlation_bar { 0.86 } else { 1.0 };
    let cx = 0.5_f32;
    let cy = scope_height * 0.5;
    let radius = scope_height * 0.45;

    // Crosshair and diagonal L/R axes.
    scene.push(VizPrimitive::GridLine {
        start: VizPoint::new(cx, cy - radius),
        end: VizPoint::new(cx, cy + radius),
        role: VizRole::GridMajor,
    });
    scene.push(VizPrimitive::GridLine {
        start: VizPoint::new(cx - radius, cy),
        end: VizPoint::new(cx + radius, cy),
        role: VizRole::GridMajor,
    });
    scene.push(VizPrimitive::GridLine {
        start: VizPoint::new(cx - radius * 0.707, cy - radius * 0.707),
        end: VizPoint::new(cx + radius * 0.707, cy + radius * 0.707),
        role: VizRole::GridMinor,
    });
    scene.push(VizPrimitive::GridLine {
        start: VizPoint::new(cx + radius * 0.707, cy - radius * 0.707),
        end: VizPoint::new(cx - radius * 0.707, cy + radius * 0.707),
        role: VizRole::GridMinor,
    });

    let mut raw_points: Vec<VectorscopePoint> = Vec::new();
    analyzer.points(&mut raw_points);
    let scatter: Vec<ScatterSample> = raw_points
        .iter()
        .map(|p| ScatterSample {
            x: (cx + p.x.clamp(-1.0, 1.0) * radius).clamp(0.0, 1.0),
            y: (cy - p.y.clamp(-1.0, 1.0) * radius).clamp(0.0, scope_height),
            intensity: (1.0 - p.age).clamp(0.05, 1.0),
        })
        .collect();
    scene.push(VizPrimitive::ScatterCloud {
        points: scatter,
        role: VizRole::PrimaryTrace,
    });

    if spec.show_correlation_bar {
        let metrics = analyzer.metrics();
        let corr_norm = ((metrics.correlation + 1.0) * 0.5).clamp(0.0, 1.0);
        let role = if metrics.correlation >= 0.0 {
            VizRole::CorrelationPositive
        } else {
            VizRole::CorrelationNegative
        };
        scene.push(VizPrimitive::MeterBar {
            rect: VizRect::new(0.1, 0.90, 0.8, 0.05),
            vertical: false,
            fill_norm: corr_norm,
            rms_norm: None,
            peak_hold_norm: Some(0.5),
            clipped: metrics.correlation < -0.5,
            role,
        });
        scene.push(VizPrimitive::Label {
            at: VizPoint::new(0.5, 0.99),
            text: format!(
                "Corr {:+.2}  Width {:.0}%  Bal {:+.2}",
                metrics.correlation,
                metrics.width * 100.0,
                metrics.balance
            ),
            role: VizRole::AxisLabel,
            align: LabelAlign::Center,
        });
    }
}

/// Build a 2D harmonic tuner readout scene (cents gauge `-50..+50` + note name + Hz).
pub fn build_tuner_scene(estimate: Option<PitchEstimate>, scene: &mut VizScene) {
    scene.clear();
    scene.title = "Tuner".to_owned();

    // Center 0-cent target line.
    scene.push(VizPrimitive::MarkerLine {
        horizontal: false,
        pos: 0.5,
        label: Some("0c".to_owned()),
        role: VizRole::GridMajor,
    });
    for &c in &[-50.0_f32, -25.0, 25.0, 50.0] {
        let x = 0.5 + (c / 100.0);
        scene.push(VizPrimitive::GridLine {
            start: VizPoint::new(x, 0.45),
            end: VizPoint::new(x, 0.75),
            role: VizRole::GridMinor,
        });
    }

    match estimate {
        Some(est) => {
            let x = (0.5 + est.cents / 100.0).clamp(0.0, 1.0);
            let role = if est.cents.abs() <= 5.0 {
                VizRole::MeterNominal
            } else if est.cents.abs() <= 15.0 {
                VizRole::MeterWarning
            } else {
                VizRole::MeterClip
            };
            scene.push(VizPrimitive::MarkerLine {
                horizontal: false,
                pos: x,
                label: None,
                role,
            });
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(0.5, 0.30),
                text: format!(
                    "{}  ({:.2} Hz, {:+.1} cents)",
                    est.note_name(),
                    est.frequency.as_f32(),
                    est.cents
                ),
                role,
                align: LabelAlign::Center,
            });
        }
        None => {
            scene.push(VizPrimitive::Label {
                at: VizPoint::new(0.5, 0.30),
                text: "---".to_owned(),
                role: VizRole::AxisLabel,
                align: LabelAlign::Center,
            });
        }
    }
}

/// Typed audio channel selector for waveform overview queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[must_use]
pub struct WaveformChannel(usize);

impl WaveformChannel {
    /// Left or mono channel (`0`).
    pub const LEFT: Self = Self(0);
    /// Right stereo channel (`1`).
    pub const RIGHT: Self = Self(1);

    /// Construct a typed channel index.
    pub const fn new(channel: usize) -> Self {
        Self(channel)
    }

    /// Underlying zero-based channel index.
    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Typed frame offset inside a waveform recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[must_use]
pub struct WaveformFrame(usize);

impl WaveformFrame {
    /// Recording origin (`frame 0`).
    pub const ZERO: Self = Self(0);

    /// Construct a typed frame position.
    pub const fn new(frame: usize) -> Self {
        Self(frame)
    }

    /// Underlying frame offset.
    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Validated bucket resolution for waveform overview queries (`2..=65_536`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct WaveformBucketCount(usize);

impl WaveformBucketCount {
    /// Minimum bucket count needed to form a visible waveform band.
    pub const MIN: usize = 2;
    /// Maximum bucket count matching [`WaveformMipmap::query_range`]'s allocation bound.
    pub const MAX: usize = 65_536;
    /// Default balanced overview resolution (`256` buckets).
    pub const DEFAULT: Self = Self(256);

    /// Construct a validated bucket count within `2..=65_536`.
    pub fn new(buckets: usize) -> Result<Self, VizError> {
        if !(Self::MIN..=Self::MAX).contains(&buckets) {
            return Err(VizError::OutOfRange {
                field: "target_buckets",
                min: Self::MIN,
                max: Self::MAX,
            });
        }
        Ok(Self(buckets))
    }

    /// Underlying bucket count.
    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

impl Default for WaveformBucketCount {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Display options for [`build_waveform_overview_scene`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct WaveformViewSpec {
    pub channel: WaveformChannel,
    pub start_frame: WaveformFrame,
    pub end_frame: WaveformFrame,
    pub target_buckets: WaveformBucketCount,
    pub playhead_frame: Option<WaveformFrame>,
    pub loop_range: Option<(WaveformFrame, WaveformFrame)>,
}

/// Build a 2D multi-resolution waveform overview scene with peak/RMS bands, loop band, and playhead.
#[allow(clippy::cast_precision_loss)]
pub fn build_waveform_overview_scene(
    mipmap: &WaveformMipmap,
    spec: &WaveformViewSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = "Waveform Overview".to_owned();

    // Center 0 line.
    scene.push(VizPrimitive::GridLine {
        start: VizPoint::new(0.0, 0.5),
        end: VizPoint::new(1.0, 0.5),
        role: VizRole::GridMajor,
    });

    let start = spec.start_frame.as_usize();
    let end = spec.end_frame.as_usize();
    let span = end.saturating_sub(start).max(1) as f32;
    if let Some((ls, le)) = spec.loop_range
        && le > ls
    {
        let x0 = ((ls.as_usize().saturating_sub(start)) as f32 / span).clamp(0.0, 1.0);
        let x1 = ((le.as_usize().saturating_sub(start)) as f32 / span).clamp(0.0, 1.0);
        if x1 > x0 {
            scene.push(VizPrimitive::RangeBand {
                horizontal: false,
                start: x0,
                end: x1,
                role: VizRole::MarkerLoop,
            });
        }
    }

    let mut buckets: Vec<WaveformBucket> = Vec::new();
    let clamped_end = end.min(mipmap.total_frames());
    if clamped_end > start
        && mipmap
            .query_range(
                spec.channel.as_usize(),
                start,
                clamped_end,
                spec.target_buckets.as_usize(),
                &mut buckets,
            )
            .is_ok()
        && buckets.len() >= 2
    {
        // Map returned buckets strictly across their true fraction of [start_frame, end_frame)
        // so playhead and loop markers stay sample-aligned when viewing past recording end.
        let active_width = ((clamped_end - start) as f32 / span).clamp(0.0, 1.0);
        let denom = (buckets.len() - 1) as f32;
        let mut xs = Vec::with_capacity(buckets.len());
        let mut peak_top = Vec::with_capacity(buckets.len());
        let mut peak_bot = Vec::with_capacity(buckets.len());
        let mut rms_top = Vec::with_capacity(buckets.len());
        let mut rms_bot = Vec::with_capacity(buckets.len());
        for (i, b) in buckets.iter().enumerate() {
            let x = (i as f32 / denom) * active_width;
            xs.push(x);
            peak_top.push(0.5 - 0.5 * b.max.clamp(-1.0, 1.0));
            peak_bot.push(0.5 - 0.5 * b.min.clamp(-1.0, 1.0));
            let r = b.rms.clamp(0.0, 1.0);
            rms_top.push(0.5 - 0.5 * r);
            rms_bot.push(0.5 + 0.5 * r);
        }
        scene.push(VizPrimitive::MinMaxBand {
            xs: xs.clone(),
            y_top: peak_top,
            y_bottom: peak_bot,
            role: VizRole::FillPrimary,
        });
        scene.push(VizPrimitive::MinMaxBand {
            xs,
            y_top: rms_top,
            y_bottom: rms_bot,
            role: VizRole::PrimaryTrace,
        });
    }

    if let Some(playhead) = spec.playhead_frame
        && playhead >= spec.start_frame
        && playhead <= spec.end_frame
    {
        let x = ((playhead.as_usize() - start) as f32 / span).clamp(0.0, 1.0);
        scene.push(VizPrimitive::MarkerLine {
            horizontal: false,
            pos: x,
            label: None,
            role: VizRole::MarkerPlayhead,
        });
    }
}

/// One domain point on a generic response/envelope curve (filter magnitude, EQ, ADSR, MSEG).
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct ResponseCurvePoint {
    pub x_domain: f64,
    pub y_domain: f64,
}

/// Shared spec for reusable filter/EQ/ADSR/MSEG 2D curves.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct ResponseCurveSpec {
    pub x_scale: super::scales::AxisScale,
    pub y_scale: super::scales::AxisScale,
    pub fill_under_curve: bool,
}

/// Build a generic 2D curve scene reusable across module editors (Filter, EQ, ADSR, MSEG).
pub fn build_response_curve_scene(
    title: impl Into<String>,
    curve: &[ResponseCurvePoint],
    spec: &ResponseCurveSpec,
    scene: &mut VizScene,
) {
    scene.clear();
    scene.title = title.into();

    let points: Vec<VizPoint> = curve
        .iter()
        .map(|p| {
            let x = spec.x_scale.domain_to_norm(p.x_domain);
            let y = 1.0 - spec.y_scale.domain_to_norm(p.y_domain);
            VizPoint::new(x, y)
        })
        .collect();
    if spec.fill_under_curve && points.len() >= 2 {
        scene.push(VizPrimitive::FilledCurve {
            points: points.clone(),
            baseline_y: 1.0,
            role: VizRole::FillPrimary,
        });
    }
    if points.len() >= 2 {
        scene.push(VizPrimitive::Polyline {
            points,
            role: VizRole::PrimaryTrace,
            stroke_width: 1.75,
        });
    }
}
