//! Revision-pinned asynchronous pattern audio analysis and deterministic 2D SVG
//! visualization jobs executed on the shared [`NativeJobs`] registry (`ADR-0028`, `MCP-05`).

use super::{Context, NativeJobOptions, NativeJobResult, NativeJobs, preparation};
use crate::{
    analysis::{
        FftSize, LevelMeterAnalyzer, LevelMeterConfig, LevelReading, SpectrumAnalyzer,
        SpectrumConfig, StereoMetrics, TunerAnalyzer, TunerConfig, VectorscopeAnalyzer,
        VectorscopeConfig, WaveformMipmap, WindowFunction,
    },
    owned_patch::jobs::pattern_loop::{PatternLoopPlayback, PatternPlaybackDiagnostic},
    viz::{
        LevelMeterViewSpec, SpectrumViewSpec, VectorscopeViewSpec, VizScene, WaveformBucketCount,
        WaveformChannel, WaveformFrame, WaveformViewSpec, build_level_meter_scene,
        build_spectrum_scene, build_tuner_scene, build_vectorscope_scene,
        build_waveform_overview_scene,
    },
};
use sha2::{Digest, Sha256};
use synth_core_v2::{DeviceSampleRate, Hertz};
use synth_engine_v2::{quantities::SampleRateRange, time::FrameCount};
use synth_project_v2::{
    authoring::{
        application::ApplicationService,
        jobs::{
            JobBytes, JobCapture, JobError, JobId, JobMaterial, JobProgress, JobRequest, JobStage,
            OutputDigest, WorkCount, WorkUnit,
        },
        revision::{ExpectedRevision, ProjectRevision, ProjectSnapshot},
    },
    identity::{InstrumentId, PatternId},
};

/// Maximum frames rendered by a single bounded pattern audio/SVG job (10 s at 48 kHz).
pub const MAX_PATTERN_JOB_FRAMES: usize = 480_000;

/// Maximum playback diagnostics retained in a bounded pattern audio analysis job result.
pub const MAX_PATTERN_JOB_DIAGNOSTICS: usize = 64;

/// Maximum total owned heap string bytes retained across playback diagnostics in a bounded
/// pattern audio analysis job result (`JOB-INV-019`, `MCP-INV-003`).
pub const MAX_PATTERN_JOB_DIAGNOSTIC_TEXT_BYTES: usize = 4_096;

/// Maximum UTF-8 byte length permitted for a bounded deterministic SVG job artifact
/// so every job result (including its envelope and custody metadata) stays strictly inside
/// the 16 KiB local service reply budget (`MCP-INV-003`).
pub const MAX_SVG_JOB_BYTES: usize = 14_848;

/// Chunk size (in stereo frames) between cooperative cancellation checks and progress updates.
const RENDER_CHUNK_FRAMES: usize = 256;

/// Number of discrete analysis stages for `PatternAudioJobRequest` (`JOB-INV-011`).
const PATTERN_ANALYSIS_STEPS: usize = 4;

/// Built-in deterministic 2D visualization view selectable for headless SVG rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternVizView {
    WaveformOverview,
    Spectrum,
    LevelMeter,
    Vectorscope,
    Tuner,
}

/// Validated frame ceiling (`1..=MAX_PATTERN_JOB_FRAMES`) for an async pattern job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct PatternJobFrameLimit(usize);

impl PatternJobFrameLimit {
    pub fn new(frames: usize) -> Result<Self, JobError> {
        if frames == 0 || frames > MAX_PATTERN_JOB_FRAMES {
            return Err(JobError::Limit(
                "pattern job frame limit must be within 1..=480_000",
            ));
        }
        Ok(Self(frames))
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Exact heap byte capacity owned by one [`PatternPlaybackDiagnostic`] (`JOB-INV-019`).
/// Exhaustively matched so adding a new heap-bearing variant cannot bypass accounting.
pub(crate) fn playback_diagnostic_heap_capacity(diag: &PatternPlaybackDiagnostic) -> usize {
    match diag {
        PatternPlaybackDiagnostic::ScriptDiagnostic(d) => d.diagnostic.message.capacity(),
        PatternPlaybackDiagnostic::PassPreparationFailed { message, .. } => message.capacity(),
        PatternPlaybackDiagnostic::SilentVelocity { .. }
        | PatternPlaybackDiagnostic::ZeroDuration { .. }
        | PatternPlaybackDiagnostic::CollapsedToZeroFrames { .. }
        | PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd { .. }
        | PatternPlaybackDiagnostic::OutsideLoopWindow { .. }
        | PatternPlaybackDiagnostic::KeyOutsideInstrumentRange { .. }
        | PatternPlaybackDiagnostic::TransposedKeyOutOfRange { .. }
        | PatternPlaybackDiagnostic::PitchReachesNyquist { .. }
        | PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd { .. }
        | PatternPlaybackDiagnostic::RetriggerWithinQuantum { .. }
        | PatternPlaybackDiagnostic::NoteStreamRejected { .. }
        | PatternPlaybackDiagnostic::ScriptRejections { .. }
        | PatternPlaybackDiagnostic::InvalidArticulation { .. } => 0,
    }
}

/// Exact UTF-8 text byte length owned by one [`PatternPlaybackDiagnostic`] (`MCP-INV-003`).
pub(crate) fn playback_diagnostic_text_len(diag: &PatternPlaybackDiagnostic) -> usize {
    match diag {
        PatternPlaybackDiagnostic::ScriptDiagnostic(d) => d.diagnostic.message.len(),
        PatternPlaybackDiagnostic::PassPreparationFailed { message, .. } => message.len(),
        PatternPlaybackDiagnostic::SilentVelocity { .. }
        | PatternPlaybackDiagnostic::ZeroDuration { .. }
        | PatternPlaybackDiagnostic::CollapsedToZeroFrames { .. }
        | PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd { .. }
        | PatternPlaybackDiagnostic::OutsideLoopWindow { .. }
        | PatternPlaybackDiagnostic::KeyOutsideInstrumentRange { .. }
        | PatternPlaybackDiagnostic::TransposedKeyOutOfRange { .. }
        | PatternPlaybackDiagnostic::PitchReachesNyquist { .. }
        | PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd { .. }
        | PatternPlaybackDiagnostic::RetriggerWithinQuantum { .. }
        | PatternPlaybackDiagnostic::NoteStreamRejected { .. }
        | PatternPlaybackDiagnostic::ScriptRejections { .. }
        | PatternPlaybackDiagnostic::InvalidArticulation { .. } => 0,
    }
}

fn shrink_diagnostic_strings(diag: &mut PatternPlaybackDiagnostic) {
    match diag {
        PatternPlaybackDiagnostic::ScriptDiagnostic(d) => d.diagnostic.message.shrink_to_fit(),
        PatternPlaybackDiagnostic::PassPreparationFailed { message, .. } => message.shrink_to_fit(),
        PatternPlaybackDiagnostic::SilentVelocity { .. }
        | PatternPlaybackDiagnostic::ZeroDuration { .. }
        | PatternPlaybackDiagnostic::CollapsedToZeroFrames { .. }
        | PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd { .. }
        | PatternPlaybackDiagnostic::OutsideLoopWindow { .. }
        | PatternPlaybackDiagnostic::KeyOutsideInstrumentRange { .. }
        | PatternPlaybackDiagnostic::TransposedKeyOutOfRange { .. }
        | PatternPlaybackDiagnostic::PitchReachesNyquist { .. }
        | PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd { .. }
        | PatternPlaybackDiagnostic::RetriggerWithinQuantum { .. }
        | PatternPlaybackDiagnostic::NoteStreamRejected { .. }
        | PatternPlaybackDiagnostic::ScriptRejections { .. }
        | PatternPlaybackDiagnostic::InvalidArticulation { .. } => {}
    }
}

/// Typed request for a revision-pinned asynchronous pattern audio analysis job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PatternAudioJobRequest {
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub max_frames: PatternJobFrameLimit,
}

impl JobMaterial for PatternAudioJobRequest {
    fn retained_bytes(&self) -> Result<JobBytes, JobError> {
        Ok(JobBytes::new(size_of::<Self>()))
    }
}

/// Typed request for a revision-pinned asynchronous 2D SVG visualization job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PatternSvgJobRequest {
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub max_frames: PatternJobFrameLimit,
    pub view: PatternVizView,
}

impl JobMaterial for PatternSvgJobRequest {
    fn retained_bytes(&self) -> Result<JobBytes, JobError> {
        Ok(JobBytes::new(size_of::<Self>()))
    }
}

/// Retained terminal result of a revision-pinned pattern audio analysis job.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternAudioJobResult {
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub requested_frames: FrameCount,
    pub rendered_frames: FrameCount,
    /// SHA-256 over interleaved IEEE float32 little-endian stereo samples.
    pub pcm_digest: OutputDigest,
    pub level: LevelReading,
    pub stereo: StereoMetrics,
    pub dominant_frequency: Option<Hertz>,
    pub estimated_pitch: Option<Hertz>,
    pub playback_diagnostics: Vec<PatternPlaybackDiagnostic>,
    /// Count of runtime render-loop event diagnostics (e.g. `StreamCapacity` or
    /// `SameFrameQuotaReached`) observed during pattern rendering.
    pub render_event_diagnostic_count: WorkCount,
}

impl JobMaterial for PatternAudioJobResult {
    fn retained_bytes(&self) -> Result<JobBytes, JobError> {
        let mut diag_strings = 0usize;
        for diag in &self.playback_diagnostics {
            diag_strings = diag_strings
                .checked_add(playback_diagnostic_heap_capacity(diag))
                .ok_or(JobError::Limit("pattern audio job diagnostic text bytes"))?;
        }
        self.playback_diagnostics
            .capacity()
            .checked_mul(size_of::<PatternPlaybackDiagnostic>())
            .and_then(|bytes| bytes.checked_add(diag_strings))
            .and_then(|bytes| bytes.checked_add(size_of::<Self>()))
            .map(JobBytes::new)
            .ok_or(JobError::Limit("pattern audio job result bytes"))
    }
}

/// Retained terminal result of a revision-pinned 2D SVG visualization job.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternSvgJobResult {
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub view: PatternVizView,
    pub requested_frames: FrameCount,
    pub rendered_frames: FrameCount,
    /// SHA-256 over interleaved IEEE float32 little-endian stereo samples.
    pub pcm_digest: OutputDigest,
    pub svg: String,
}

impl JobMaterial for PatternSvgJobResult {
    fn retained_bytes(&self) -> Result<JobBytes, JobError> {
        self.svg
            .capacity()
            .checked_add(size_of::<Self>())
            .map(JobBytes::new)
            .ok_or(JobError::Limit("pattern SVG job result bytes"))
    }
}

fn validate_sample_rate(rate: DeviceSampleRate) -> Result<(), JobError> {
    let requested = rate.as_f32();
    let range = SampleRateRange::engine_supported();
    if requested < range.minimum().as_f32() || requested > range.maximum().as_f32() {
        return Err(JobError::Preparation(format!(
            "LIMIT-0004: requested {} Hz; supported range {}..={} Hz",
            rate.as_u32(),
            range.minimum().as_f32(),
            range.maximum().as_f32(),
        )));
    }
    Ok(())
}

fn validate_pattern_targets(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    instrument: InstrumentId,
) -> Result<(), JobError> {
    let data = snapshot.document().data();
    if !data.patterns.iter().any(|p| p.id == pattern) {
        return Err(JobError::Preparation("unknown pattern".into()));
    }
    if !data.instruments.iter().any(|i| i.id == instrument) {
        return Err(JobError::Preparation("unknown instrument".into()));
    }
    Ok(())
}

/// Admit a revision-pinned asynchronous pattern audio analysis job onto `jobs` (`JOB-INV-002`,
/// `JOB-INV-003`, `JOB-INV-020`).
pub fn admit_pattern_analysis<P>(
    jobs: &mut NativeJobs,
    service: &ApplicationService<P>,
    expected: ExpectedRevision,
    request: PatternAudioJobRequest,
) -> Result<JobId, JobError> {
    validate_sample_rate(request.sample_rate)?;
    {
        let read = service.read();
        let snapshot = read.snapshot();
        if snapshot.revision().expected() != expected {
            return Err(JobError::Revision);
        }
        validate_pattern_targets(snapshot, request.pattern, request.instrument)?;
    }
    let diagnostics_bytes = MAX_PATTERN_JOB_DIAGNOSTICS
        .checked_mul(size_of::<PatternPlaybackDiagnostic>())
        .and_then(|v| v.checked_add(MAX_PATTERN_JOB_DIAGNOSTIC_TEXT_BYTES))
        .ok_or(JobError::Limit("pattern diagnostics bytes"))?;
    let retained = size_of::<NativeJobResult>()
        .checked_add(size_of::<PatternAudioJobResult>())
        .and_then(|v| v.checked_add(diagnostics_bytes))
        .ok_or(JobError::Limit("pattern analysis result bytes"))?;
    jobs.admit_canonical(
        service,
        expected,
        JobRequest {
            options: NativeJobOptions::PatternAnalysis(request),
            result_reservation: JobBytes::new(retained),
            items: WorkCount::new(PATTERN_ANALYSIS_STEPS),
            frames: WorkCount::new(request.max_frames.get()),
            outputs: Vec::new(),
        },
        super::run,
    )
}

/// Admit a revision-pinned asynchronous 2D SVG visualization job onto `jobs` (`JOB-INV-002`,
/// `JOB-INV-003`, `JOB-INV-020`).
pub fn admit_pattern_svg<P>(
    jobs: &mut NativeJobs,
    service: &ApplicationService<P>,
    expected: ExpectedRevision,
    request: PatternSvgJobRequest,
) -> Result<JobId, JobError> {
    validate_sample_rate(request.sample_rate)?;
    {
        let read = service.read();
        let snapshot = read.snapshot();
        if snapshot.revision().expected() != expected {
            return Err(JobError::Revision);
        }
        validate_pattern_targets(snapshot, request.pattern, request.instrument)?;
    }
    let retained = size_of::<NativeJobResult>()
        .checked_add(size_of::<PatternSvgJobResult>())
        .and_then(|v| v.checked_add(MAX_SVG_JOB_BYTES))
        .ok_or(JobError::Limit("pattern SVG result bytes"))?;
    jobs.admit_canonical(
        service,
        expected,
        JobRequest {
            options: NativeJobOptions::PatternSvg(request),
            result_reservation: JobBytes::new(retained),
            items: WorkCount::new(1),
            frames: WorkCount::new(request.max_frames.get()),
            outputs: Vec::new(),
        },
        super::run,
    )
}

struct RenderedPatternPcm {
    pcm: Vec<f32>,
    rendered_frames: usize,
    pcm_digest: OutputDigest,
    playback_diagnostics: Vec<PatternPlaybackDiagnostic>,
    render_event_diagnostic_count: usize,
}

fn push_bounded_playback_diagnostics(
    dst: &mut Vec<PatternPlaybackDiagnostic>,
    total_text_bytes: &mut usize,
    incoming: &[PatternPlaybackDiagnostic],
) -> Result<(), JobError> {
    let needed = dst
        .len()
        .checked_add(incoming.len())
        .ok_or(JobError::Limit("pattern playback diagnostics"))?;
    if needed > MAX_PATTERN_JOB_DIAGNOSTICS {
        return Err(JobError::Limit("pattern playback diagnostics"));
    }
    if dst.capacity() < needed {
        dst.try_reserve_exact(incoming.len()).map_err(preparation)?;
        if dst.capacity() > MAX_PATTERN_JOB_DIAGNOSTICS {
            return Err(JobError::Limit("pattern playback diagnostics"));
        }
    }
    for diag in incoming {
        let mut owned = diag.clone();
        shrink_diagnostic_strings(&mut owned);
        *total_text_bytes = total_text_bytes
            .checked_add(playback_diagnostic_heap_capacity(&owned))
            .ok_or(JobError::Limit("pattern playback diagnostic text bytes"))?;
        if *total_text_bytes > MAX_PATTERN_JOB_DIAGNOSTIC_TEXT_BYTES {
            return Err(JobError::Limit("pattern playback diagnostic text bytes"));
        }
        dst.push(owned);
    }
    Ok(())
}

fn render_pattern_pcm_cancellable(
    context: &Context,
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    max_frames: PatternJobFrameLimit,
    retain_diagnostics: bool,
) -> Result<RenderedPatternPcm, JobError> {
    context.progress(JobProgress {
        stage: JobStage::Preparation,
        unit: WorkUnit::Frames,
        completed: WorkCount::new(0),
        total: None,
    })?;
    context.checkpoint()?;

    let mut player =
        PatternLoopPlayback::prepare_pattern(snapshot, pattern, instrument, sample_rate)
            .map_err(preparation)?;
    let mut playback_diagnostics = Vec::new();
    let mut total_text_bytes = 0usize;
    if retain_diagnostics
        && let Err(err) = push_bounded_playback_diagnostics(
            &mut playback_diagnostics,
            &mut total_text_bytes,
            player.diagnostics(),
        )
    {
        let _ = player.interrupt();
        return Err(err);
    }

    let loop_frames = usize::try_from(player.clock().loop_frames().as_u64())
        .map_err(|_| JobError::Limit("pattern loop frame count"))?;
    let total_frames = loop_frames.min(max_frames.get());
    if total_frames == 0 {
        let _ = player.interrupt();
        return Err(JobError::Preparation(
            "pattern loop rendered zero frames".into(),
        ));
    }
    let sample_count = total_frames
        .checked_mul(2)
        .ok_or(JobError::Limit("pattern PCM sample count"))?;
    let mut pcm = Vec::new();
    pcm.try_reserve_exact(sample_count).map_err(preparation)?;
    pcm.resize(sample_count, 0.0_f32);

    context.progress(JobProgress {
        stage: JobStage::Rendering,
        unit: WorkUnit::Frames,
        completed: WorkCount::new(0),
        total: Some(WorkCount::new(total_frames)),
    })?;

    let mut hasher = Sha256::new();
    let mut completed = 0usize;
    let mut render_event_diagnostic_count = 0usize;
    while completed < total_frames {
        if let Err(err) = context.checkpoint() {
            let _ = player.interrupt();
            return Err(err);
        }
        let chunk = (total_frames - completed).min(RENDER_CHUNK_FRAMES);
        let slice = &mut pcm[completed * 2..(completed + chunk) * 2];
        let progress = match player.render(slice) {
            Ok(progress) => progress,
            Err(error) => {
                let _ = player.interrupt();
                return Err(JobError::Execution {
                    stage: JobStage::Rendering,
                    message: error.to_string(),
                });
            }
        };
        render_event_diagnostic_count =
            render_event_diagnostic_count.saturating_add(progress.event_diagnostics.len());
        if retain_diagnostics
            && !progress.pass_diagnostics.is_empty()
            && let Err(err) = push_bounded_playback_diagnostics(
                &mut playback_diagnostics,
                &mut total_text_bytes,
                &progress.pass_diagnostics,
            )
        {
            let _ = player.interrupt();
            return Err(err);
        }
        for &sample in slice.iter() {
            if !sample.is_finite() {
                let _ = player.interrupt();
                return Err(JobError::Execution {
                    stage: JobStage::Rendering,
                    message: "pattern renderer produced non-finite audio".into(),
                });
            }
            hasher.update(sample.to_le_bytes());
        }
        completed += chunk;
        if let Err(err) = context.progress(JobProgress {
            stage: JobStage::Rendering,
            unit: WorkUnit::Frames,
            completed: WorkCount::new(completed),
            total: Some(WorkCount::new(total_frames)),
        }) {
            let _ = player.interrupt();
            return Err(err);
        }
    }

    player.interrupt().map_err(|error| JobError::Execution {
        stage: JobStage::Rendering,
        message: error.to_string(),
    })?;

    Ok(RenderedPatternPcm {
        pcm,
        rendered_frames: total_frames,
        pcm_digest: OutputDigest::from_sha256(hasher.finalize().into()),
        playback_diagnostics,
        render_event_diagnostic_count,
    })
}

/// Shared multi-analyzer measurements computed over stereo interleaved PCM.
pub(crate) struct PatternPcmMeasurements {
    pub level: LevelReading,
    pub stereo: StereoMetrics,
    pub dominant_frequency: Option<Hertz>,
    pub estimated_pitch: Option<Hertz>,
}

/// Analyze rendered interleaved stereo PCM with bounded level, stereo, spectrum, and tuner
/// analyzers. Shared between synchronous and asynchronous V2 service paths.
pub(crate) fn measure_pattern_pcm(
    pcm: &[f32],
    sample_rate: DeviceSampleRate,
) -> Result<PatternPcmMeasurements, JobError> {
    measure_pattern_pcm_with_progress(pcm, sample_rate, None)
}

fn measure_pattern_pcm_with_progress(
    pcm: &[f32],
    sample_rate: DeviceSampleRate,
    context: Option<&Context>,
) -> Result<PatternPcmMeasurements, JobError> {
    let analysis_err = |error: Box<dyn std::fmt::Display>| JobError::Execution {
        stage: JobStage::Analysis,
        message: error.to_string(),
    };
    let report = |step: usize| -> Result<(), JobError> {
        if let Some(ctx) = context {
            ctx.checkpoint()?;
            ctx.progress(JobProgress {
                stage: JobStage::Analysis,
                unit: WorkUnit::Items,
                completed: WorkCount::new(step),
                total: Some(WorkCount::new(PATTERN_ANALYSIS_STEPS)),
            })?;
        }
        Ok(())
    };

    report(0)?;

    let mut level_meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sample_rate))
        .map_err(|e| analysis_err(Box::new(e)))?;
    level_meter.push_interleaved_stereo(pcm);
    let level = level_meter.reading();
    report(1)?;

    let mut vectorscope = VectorscopeAnalyzer::new(VectorscopeConfig::default())
        .map_err(|e| analysis_err(Box::new(e)))?;
    vectorscope.push_interleaved_stereo(pcm);
    let stereo = vectorscope.metrics();
    report(2)?;

    let mut spectrum = SpectrumAnalyzer::new(SpectrumConfig {
        fft_size: FftSize::N2048,
        window: WindowFunction::Hann,
        ..SpectrumConfig::default_for(sample_rate)
    })
    .map_err(|e| analysis_err(Box::new(e)))?;
    spectrum.push_interleaved_stereo(pcm);
    spectrum.flush();
    let freqs = spectrum.frequencies_hz();
    let mags = spectrum.magnitudes_db();
    let dominant_frequency = mags
        .iter()
        .enumerate()
        .skip(1)
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .and_then(|(bin, &db)| {
            (db > -90.0)
                .then(|| freqs.get(bin).copied())
                .flatten()
                .and_then(|hz| Hertz::new(hz).ok())
        });
    report(3)?;

    let mut tuner = TunerAnalyzer::new(TunerConfig::default_for(sample_rate))
        .map_err(|e| analysis_err(Box::new(e)))?;
    tuner.push_interleaved_stereo(pcm);
    tuner.flush();
    let estimated_pitch = tuner.estimate().map(|est| est.frequency);
    report(4)?;

    Ok(PatternPcmMeasurements {
        level,
        stereo,
        dominant_frequency,
        estimated_pitch,
    })
}

/// Render a deterministic, bounded 2D SVG scene from stereo interleaved PCM.
/// Shared between synchronous and asynchronous V2 service paths.
pub(crate) fn render_pattern_svg_from_pcm(
    pcm: &[f32],
    rendered_frames: usize,
    sample_rate: DeviceSampleRate,
    view: PatternVizView,
) -> Result<String, JobError> {
    let analysis_err = |error: Box<dyn std::fmt::Display>| JobError::Execution {
        stage: JobStage::Analysis,
        message: error.to_string(),
    };
    let mut scene = VizScene::new("Pattern Visualization");
    // Bound visualization density so every built-in view fits comfortably inside
    // `MAX_SVG_JOB_BYTES` and the `MCP-INV-003` 16 KiB reply custody ceiling.
    match view {
        PatternVizView::WaveformOverview => {
            let mipmap = WaveformMipmap::build(pcm, 2).map_err(|e| analysis_err(Box::new(e)))?;
            let target_buckets =
                WaveformBucketCount::new(48).map_err(|e| analysis_err(Box::new(e)))?;
            let spec = WaveformViewSpec {
                channel: WaveformChannel::new(0),
                start_frame: WaveformFrame::new(0),
                end_frame: WaveformFrame::new(rendered_frames),
                target_buckets,
                playhead_frame: None,
                loop_range: None,
            };
            build_waveform_overview_scene(&mipmap, &spec, &mut scene);
        }
        PatternVizView::Spectrum => {
            let mut analyzer = SpectrumAnalyzer::new(SpectrumConfig {
                fft_size: FftSize::N512,
                window: WindowFunction::Hann,
                ..SpectrumConfig::default_for(sample_rate)
            })
            .map_err(|e| analysis_err(Box::new(e)))?;
            analyzer.push_interleaved_stereo(pcm);
            analyzer.flush();
            build_spectrum_scene(&analyzer, None, &SpectrumViewSpec::default(), &mut scene);
        }
        PatternVizView::LevelMeter => {
            let mut meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sample_rate))
                .map_err(|e| analysis_err(Box::new(e)))?;
            meter.push_interleaved_stereo(pcm);
            let reading = meter.reading();
            build_level_meter_scene(&reading, &LevelMeterViewSpec::default(), &mut scene);
        }
        PatternVizView::Vectorscope => {
            let mut scope = VectorscopeAnalyzer::new(VectorscopeConfig {
                max_points: 128,
                ..VectorscopeConfig::default()
            })
            .map_err(|e| analysis_err(Box::new(e)))?;
            scope.push_interleaved_stereo(pcm);
            build_vectorscope_scene(&scope, &VectorscopeViewSpec::default(), &mut scene);
        }
        PatternVizView::Tuner => {
            let mut tuner = TunerAnalyzer::new(TunerConfig::default_for(sample_rate))
                .map_err(|e| analysis_err(Box::new(e)))?;
            tuner.push_interleaved_stereo(pcm);
            tuner.flush();
            build_tuner_scene(tuner.estimate(), &mut scene);
        }
    }
    let mut svg = scene.to_svg(640, 240);
    svg.shrink_to_fit();
    if svg.len() > MAX_SVG_JOB_BYTES || svg.capacity() > MAX_SVG_JOB_BYTES {
        return Err(JobError::Limit("pattern SVG exceeds bounded byte ceiling"));
    }
    Ok(svg)
}

pub(super) fn run_pattern_analysis(
    context: &Context,
    request: PatternAudioJobRequest,
) -> Result<PatternAudioJobResult, JobError> {
    let capture = context.capture()?;
    let JobCapture::Canonical(snapshot) = capture.as_ref() else {
        return Err(JobError::State);
    };
    let rendered = render_pattern_pcm_cancellable(
        context,
        snapshot,
        request.pattern,
        request.instrument,
        request.sample_rate,
        request.max_frames,
        true,
    )?;
    let measurements =
        measure_pattern_pcm_with_progress(&rendered.pcm, request.sample_rate, Some(context))?;
    let requested_frames = FrameCount::new(
        u64::try_from(request.max_frames.get())
            .map_err(|_| JobError::Limit("requested frame count"))?,
    );
    let rendered_frames = FrameCount::new(
        u64::try_from(rendered.rendered_frames)
            .map_err(|_| JobError::Limit("rendered frame count"))?,
    );
    Ok(PatternAudioJobResult {
        revision: snapshot.revision(),
        pattern: request.pattern,
        instrument: request.instrument,
        sample_rate: request.sample_rate,
        requested_frames,
        rendered_frames,
        pcm_digest: rendered.pcm_digest,
        level: measurements.level,
        stereo: measurements.stereo,
        dominant_frequency: measurements.dominant_frequency,
        estimated_pitch: measurements.estimated_pitch,
        playback_diagnostics: rendered.playback_diagnostics,
        render_event_diagnostic_count: WorkCount::new(rendered.render_event_diagnostic_count),
    })
}

pub(super) fn run_pattern_svg(
    context: &Context,
    request: PatternSvgJobRequest,
) -> Result<PatternSvgJobResult, JobError> {
    let capture = context.capture()?;
    let JobCapture::Canonical(snapshot) = capture.as_ref() else {
        return Err(JobError::State);
    };
    let rendered = render_pattern_pcm_cancellable(
        context,
        snapshot,
        request.pattern,
        request.instrument,
        request.sample_rate,
        request.max_frames,
        false,
    )?;
    context.checkpoint()?;
    context.progress(JobProgress {
        stage: JobStage::Analysis,
        unit: WorkUnit::Items,
        completed: WorkCount::new(0),
        total: Some(WorkCount::new(1)),
    })?;

    let svg = render_pattern_svg_from_pcm(
        &rendered.pcm,
        rendered.rendered_frames,
        request.sample_rate,
        request.view,
    )?;
    context.checkpoint()?;
    context.progress(JobProgress {
        stage: JobStage::Analysis,
        unit: WorkUnit::Items,
        completed: WorkCount::new(1),
        total: Some(WorkCount::new(1)),
    })?;
    let requested_frames = FrameCount::new(
        u64::try_from(request.max_frames.get())
            .map_err(|_| JobError::Limit("requested frame count"))?,
    );
    let rendered_frames = FrameCount::new(
        u64::try_from(rendered.rendered_frames)
            .map_err(|_| JobError::Limit("rendered frame count"))?,
    );
    Ok(PatternSvgJobResult {
        revision: snapshot.revision(),
        pattern: request.pattern,
        instrument: request.instrument,
        sample_rate: request.sample_rate,
        view: request.view,
        requested_frames,
        rendered_frames,
        pcm_digest: rendered.pcm_digest,
        svg,
    })
}
