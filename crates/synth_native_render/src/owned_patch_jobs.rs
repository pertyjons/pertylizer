//! Revision-pinned native render, analysis, WAV export and conversion jobs.
use super::*;
#[path = "owned_patch_wave_conversion.rs"]
pub mod conversion;
#[path = "owned_patch_wav.rs"]
pub mod wav;
use sha2::{Digest, Sha256};
use synth_engine_v2::{
    host::session::transfer::{SessionAudio, SessionControl, SessionTransferLimits},
    render::AudioBlockMut,
    sample::selection::SelectionLimits,
    time::{FrameCount, SampleTime},
};
use synth_project_v2::{
    assets::PcmShape,
    authoring::{
        application::ApplicationService,
        jobs::*,
        revision::{ExpectedRevision, ProjectRevision},
    },
    automation::SongTick,
    occurrence::{PlacementPass, TransportPass},
    timeline::Placement,
};

#[derive(Clone, Copy)]
pub enum AudioJobKind {
    Render,
    Analyze,
    ExportWav,
    ExportNewWav,
}
#[derive(Clone, Copy)]
#[must_use]
pub struct ResultQualificationCount(usize);
impl ResultQualificationCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    const fn get(self) -> usize {
        self.0
    }
}
#[derive(Clone, Copy)]
pub struct NativeHostSettings {
    pub maximum_block_size: FrameCount,
    pub selection: SelectionLimits,
}
impl NativeHostSettings {
    /// Prepare a `HostProfile` for single-instrument audition using `HostProfile::harness`'s
    /// single-instrument defaults (128 session events, 128 observation taps, 16 MiB scratch).
    pub(super) fn prepare_audition(
        self,
        shape: PcmShape,
    ) -> std::result::Result<HostProfile, JobError> {
        let requested = shape.rate().as_device_rate().as_f32();
        let range = synth_engine_v2::quantities::SampleRateRange::engine_supported();
        if requested < range.minimum().as_f32() || requested > range.maximum().as_f32() {
            return Err(JobError::Preparation(format!(
                "LIMIT-0004: requested {} Hz; supported range {}..={} Hz",
                shape.rate().as_device_rate().as_u32(),
                range.minimum().as_f32(),
                range.maximum().as_f32(),
            )));
        }
        if shape.channels().as_u32() != 2 {
            return Err(JobError::Preparation(
                "offline native output requires two channels".into(),
            ));
        }
        // No HostProfile exists for this request until its rate and format pass.
        let rate = synth_engine_v2::quantities::SampleRate::new(requested).map_err(preparation)?;
        HostProfile::harness(rate, self.maximum_block_size, ChannelLayout::Stereo)
            .map(|profile| profile.with_sampler_selection(self.selection))
            .map_err(preparation)
    }

    /// Prepare a `HostProfile` for full multi-instrument arrangements (live playback,
    /// inspection, and WAV export) with host-sized observation, session-event, and scratch
    /// budgets above `HostProfile::harness`'s minimal fixture defaults.
    fn prepare(self, shape: PcmShape) -> std::result::Result<HostProfile, JobError> {
        let base = self.prepare_audition(shape)?;
        let defaults = base.limits();
        let events_default = defaults.events();
        let shares_default = events_default.shares();
        let session_share =
            synth_engine_v2::quantities::EventCount::limit(1_024).map_err(preparation)?;
        let extra_session = session_share
            .get()
            .saturating_sub(shares_default.session_event_share().get());
        let max_events = synth_engine_v2::quantities::EventCount::limit(
            events_default
                .max_events_per_quantum()
                .get()
                .checked_add(extra_session)
                .ok_or(JobError::Limit("max_events_per_quantum"))?,
        )
        .map_err(preparation)?;
        let shares = synth_engine_v2::profile::ProducerShares::new(
            shares_default.compiled_event_share(),
            shares_default.authored_runtime_event_share(),
            shares_default.live_event_share(),
            session_share,
            shares_default.internal_event_share(),
            shares_default.release_event_share(),
            shares_default.release_hold_capacity(),
        )
        .map_err(preparation)?;
        let events = synth_engine_v2::profile::EventLimits::new(
            max_events,
            events_default.max_note_expansion_per_tick(),
            events_default.max_scheduled_events_in_flight(),
            events_default.forward_event_horizon(),
            events_default.queues(),
            shares,
        )
        .map_err(preparation)?;
        let observation = synth_engine_v2::profile::ObservationLimits::new(
            synth_engine_v2::quantities::TapCount::limit(2_048).map_err(preparation)?,
            defaults.observation().telemetry_ring_frames(),
            defaults.observation().analyzer_fft_size(),
        )
        .map_err(preparation)?;
        // Scale scratch ceiling by 4× (64 MiB vs 16 MiB) so linear event/timed-control scratch
        // growth from the 3.49× higher `max_events_per_quantum` cap (360 -> 1,256) never reduces
        // scratch headroom for existing callers with larger block sizes.
        let memory = synth_engine_v2::profile::MemoryLimits::new(
            defaults.memory().prepared_immutable_bytes(),
            defaults.memory().mutable_state_bytes(),
            PreparedBytes::limit(64 * 1024 * 1024).map_err(preparation)?,
        )
        .map_err(preparation)?;
        let limits = synth_engine_v2::profile::RenderLimits::new(
            defaults.stream(),
            defaults.graph(),
            defaults.voices(),
            events,
            observation,
            defaults.mixing(),
            memory,
            defaults.script(),
            defaults.recording(),
            defaults.cost(),
        )
        .map_err(preparation)?;
        HostProfile::new(base.capabilities(), limits)
            .map(|profile| profile.with_sampler_selection(self.selection))
            .map_err(preparation)
    }
}
pub struct NativeJobRequest {
    pub kind: AudioJobKind,
    pub shape: PcmShape,
    pub source_stop: SongTick,
    pub host: NativeHostSettings,
    pub limits: NativeLimits,
    pub mix: MixPolicy,
    pub transfers: SessionTransferLimits,
    pub qualifications: ResultQualificationCount,
    pub destination: Option<std::path::PathBuf>,
    #[cfg(test)]
    probe: NativeJobProbe,
}
#[cfg(test)]
enum NativeJobProbe {
    None,
    PauseAfterFirstBlock,
}
pub struct NativeAudioOptions {
    request: NativeJobRequest,
    host: HostProfile,
}
impl NativeAudioOptions {
    pub const fn kind(&self) -> AudioJobKind {
        self.request.kind
    }

    pub const fn source_stop(&self) -> SongTick {
        self.request.source_stop
    }
}
pub enum NativeJobOptions {
    Audio(Box<NativeAudioOptions>),
    WaveConversion(conversion::WaveConversionRequest),
    #[cfg(not(test))]
    PatternAnalysis(pattern_jobs::PatternAudioJobRequest),
    #[cfg(not(test))]
    PatternSvg(pattern_jobs::PatternSvgJobRequest),
}
impl JobMaterial for NativeJobOptions {
    fn retained_bytes(&self) -> std::result::Result<JobBytes, JobError> {
        let (body, path_bytes) = match self {
            Self::Audio(options) => (
                size_of::<NativeAudioOptions>(),
                options
                    .request
                    .destination
                    .as_ref()
                    .map_or(0, |path| path.as_os_str().len()),
            ),
            Self::WaveConversion(_) => (0, 0),
            #[cfg(not(test))]
            Self::PatternAnalysis(req) => (req.retained_bytes()?.get(), 0),
            #[cfg(not(test))]
            Self::PatternSvg(req) => (req.retained_bytes()?.get(), 0),
        };
        size_of::<Self>()
            .checked_add(body)
            .ok_or(JobError::Limit("native options bytes"))?
            .checked_add(path_bytes)
            .map(JobBytes::new)
            .ok_or(JobError::Limit("native options bytes"))
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct SignalMagnitude(f64);
impl SignalMagnitude {
    fn new(value: f64) -> std::result::Result<Self, JobError> {
        if value.is_finite() && value >= 0.0 {
            Ok(Self(value))
        } else {
            Err(JobError::Execution {
                stage: JobStage::Analysis,
                message: "non-finite audio magnitude".into(),
            })
        }
    }

    pub const fn as_f64(self) -> f64 {
        self.0
    }
}
pub enum NativeJobOutput {
    Render(Vec<f32>),
    Export(wav::WavArtifact),
    Analysis {
        peak: SignalMagnitude,
        rms: SignalMagnitude,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineRenderer {
    NativeExact,
}
pub struct NativeAudioResult {
    pub revision: ProjectRevision,
    pub renderer: OfflineRenderer,
    pub shape: PcmShape,
    pub mix: MixPolicy,
    /// SHA-256 over interleaved IEEE float32 little-endian samples.
    pub digest: OutputDigest,
    pub qualifications: Vec<Disposition>,
    pub output: NativeJobOutput,
}
impl JobMaterial for NativeAudioResult {
    fn retained_bytes(&self) -> std::result::Result<JobBytes, JobError> {
        let samples = match &self.output {
            NativeJobOutput::Render(samples) => samples.capacity(),
            NativeJobOutput::Analysis { .. } | NativeJobOutput::Export(_) => 0,
        };
        samples
            .checked_mul(size_of::<f32>())
            .and_then(|bytes| {
                self.qualifications
                    .capacity()
                    .checked_mul(size_of::<Disposition>())
                    .and_then(|qualifications| bytes.checked_add(qualifications))
            })
            .and_then(|bytes| bytes.checked_add(size_of::<Self>()))
            .map(JobBytes::new)
            .ok_or(JobError::Limit("native result size"))
    }
}
pub enum NativeJobResult {
    Audio(NativeAudioResult),
    WaveConversion(conversion::ConvertedWave),
    #[cfg(not(test))]
    PatternAnalysis(pattern_jobs::PatternAudioJobResult),
    #[cfg(not(test))]
    PatternSvg(pattern_jobs::PatternSvgJobResult),
}
impl JobMaterial for NativeJobResult {
    fn retained_bytes(&self) -> std::result::Result<JobBytes, JobError> {
        let payload = match self {
            Self::Audio(result) => result.retained_bytes()?,
            Self::WaveConversion(result) => result.retained_bytes()?,
            #[cfg(not(test))]
            Self::PatternAnalysis(result) => result.retained_bytes()?,
            #[cfg(not(test))]
            Self::PatternSvg(result) => result.retained_bytes()?,
        };
        size_of::<Self>()
            .checked_add(payload.get())
            .map(JobBytes::new)
            .ok_or(JobError::Limit("native job result bytes"))
    }
}
pub type NativeJobs = JobRegistry<(), NativeJobOptions, NativeJobResult>;
type Context = WorkerContext<(), NativeJobOptions, NativeJobResult>;

fn preparation(error: impl std::fmt::Display) -> JobError {
    JobError::Preparation(error.to_string())
}
fn selected_sources(
    snapshot: &ProjectSnapshot,
    options: &NativeJobRequest,
) -> std::result::Result<Vec<PlacementSourceRequest>, JobError> {
    let data = snapshot.document().data();
    if data
        .transport
        .loop_region
        .is_some_and(|region| region.enabled)
    {
        return Err(JobError::Preparation(
            "offline transport loops are unsupported".into(),
        ));
    }
    let mut requests = Vec::new();
    for placement in &data.placements {
        let Placement::Pattern(placement) = placement else {
            continue;
        };
        let mut ordinal = 0_u64;
        loop {
            let pass = PlacementPass::new(ordinal);
            let extent = match snapshot
                .document()
                .placement_clock_binding(placement.id, pass)
            {
                Ok(binding) if binding.local_end().get() > 0 => binding
                    .song_tick(binding.local_end())
                    .map_err(preparation)?
                    .as_i128(),
                Err(
                    synth_project_v2::note_placement_clock::PlacementNoteClockError::Unoccupied {
                        ..
                    },
                ) => break,
                _ => {
                    return Err(JobError::Preparation(
                        "offline placement clock is invalid".into(),
                    ));
                }
            };
            if requests.len() == options.limits.passes.get() {
                return Err(JobError::Limit("offline placement passes"));
            }
            requests.push(PlacementSourceRequest::new(
                placement.id,
                pass,
                TransportPass::new(0),
                SongTick::new(
                    options
                        .source_stop
                        .as_u64()
                        .max(u64::try_from(extent.max(0)).map_err(preparation)?),
                ),
            ));
            ordinal = ordinal
                .checked_add(1)
                .ok_or(JobError::Limit("placement pass ordinal"))?;
        }
    }
    Ok(requests)
}
pub fn admit<P>(
    jobs: &mut NativeJobs,
    service: &ApplicationService<P>,
    expected: ExpectedRevision,
    options: NativeJobRequest,
) -> std::result::Result<JobId, JobError> {
    match (options.kind, &options.destination) {
        (AudioJobKind::ExportWav | AudioJobKind::ExportNewWav, Some(_))
        | (AudioJobKind::Render | AudioJobKind::Analyze, None) => {}
        _ => {
            return Err(JobError::Preparation(
                "only WAV export requires an output destination".into(),
            ));
        }
    }
    let frames = usize::try_from(options.shape.frames().as_u64())
        .map_err(|_| JobError::Limit("offline frame address"))?;
    let current = service.read();
    let snapshot = current.snapshot();
    if snapshot.revision().expected() != expected {
        return Err(JobError::Revision);
    }
    let host = options.host.prepare(options.shape)?;
    check_pcm_profile(host, &options.limits).map_err(preparation)?;
    let _requests = selected_sources(snapshot, &options)?;
    let map = sources::tempo(snapshot, host, options.limits.clock).map_err(preparation)?;
    let stop = map
        .position_of(synth_engine_v2::tempo::MusicalTick::new(
            options.source_stop.as_u64(),
        ))
        .map_err(preparation)?;
    if stop.as_u64() < options.shape.frames().as_u64() {
        return Err(JobError::Preparation(
            "offline source stop does not cover requested render".into(),
        ));
    }
    let samples = frames
        .checked_mul(2)
        .ok_or(JobError::Limit("offline samples"))?;
    let pcm_bytes = samples
        .checked_mul(size_of::<f32>())
        .ok_or(JobError::Limit("offline PCM bytes"))?;
    if matches!(
        options.kind,
        AudioJobKind::ExportWav | AudioJobKind::ExportNewWav
    ) {
        let riff_bytes = pcm_bytes
            .checked_add(128)
            .ok_or(JobError::Limit("WAV RIFF bytes"))?;
        u32::try_from(riff_bytes).map_err(|_| JobError::Limit("WAV RIFF bytes"))?;
    }
    let qualifications = options
        .qualifications
        .get()
        .checked_mul(size_of::<Disposition>())
        .ok_or(JobError::Limit("native result qualifications"))?;
    let retained = size_of::<NativeJobResult>()
        .checked_add(size_of::<NativeAudioResult>())
        .ok_or(JobError::Limit("offline result bytes"))?
        .checked_add(qualifications)
        .ok_or(JobError::Limit("offline result bytes"))?
        .checked_add(match options.kind {
            AudioJobKind::Render | AudioJobKind::ExportWav | AudioJobKind::ExportNewWav => {
                pcm_bytes
            }
            AudioJobKind::Analyze => 0,
        })
        .ok_or(JobError::Limit("offline result bytes"))?;
    let outputs = options.destination.iter().cloned().collect();
    jobs.admit_canonical(
        service,
        expected,
        JobRequest {
            options: NativeJobOptions::Audio(Box::new(NativeAudioOptions {
                request: options,
                host,
            })),
            result_reservation: JobBytes::new(retained),
            items: WorkCount::new(0),
            frames: WorkCount::new(frames),
            outputs,
        },
        run,
    )
}

fn run(context: Context) -> std::result::Result<NativeJobResult, JobError> {
    context.checkpoint()?;
    let admitted = context.options()?;
    match admitted.as_ref() {
        NativeJobOptions::Audio(options) => {
            run_audio(&context, &options.request, options.host).map(NativeJobResult::Audio)
        }
        NativeJobOptions::WaveConversion(request) => {
            conversion::run(&context, *request).map(NativeJobResult::WaveConversion)
        }
        #[cfg(not(test))]
        NativeJobOptions::PatternAnalysis(request) => {
            pattern_jobs::run_pattern_analysis(&context, *request)
                .map(NativeJobResult::PatternAnalysis)
        }
        #[cfg(not(test))]
        NativeJobOptions::PatternSvg(request) => {
            pattern_jobs::run_pattern_svg(&context, *request).map(NativeJobResult::PatternSvg)
        }
    }
}

fn start_exact(
    program: &NativeProgram,
    host: HostProfile,
    transfers: SessionTransferLimits,
) -> std::result::Result<(SessionControl, SessionAudio), JobError> {
    let (mut control, mut audio) = SessionControl::prepare_exact(
        std::sync::Arc::clone(program.shared_plan()),
        program.notes().stream().try_copy().map_err(preparation)?,
        host,
        transfers,
    )
    .map_err(preparation)?;
    audio
        .enqueue(
            control
                .prepare_play(SampleTime::ZERO)
                .map_err(preparation)?,
        )
        .map_err(|(_, error)| preparation(error))?;
    Ok((control, audio))
}

fn render_block(audio: &mut SessionAudio, block: &mut [f32]) -> std::result::Result<(), JobError> {
    let frames = block.len() / 2;
    block.fill(f32::NAN);
    audio
        .render(
            AudioBlockMut::new(block, frames, ChannelLayout::Stereo).map_err(|error| {
                JobError::Execution {
                    stage: JobStage::Rendering,
                    message: error.to_string(),
                }
            })?,
        )
        .map_err(|error| JobError::Execution {
            stage: JobStage::Rendering,
            message: error.to_string(),
        })?;
    for sample in block.iter().copied() {
        if !sample.is_finite() {
            return Err(JobError::Execution {
                stage: JobStage::Rendering,
                message: "offline renderer produced non-finite audio".into(),
            });
        }
    }
    Ok(())
}

fn run_audio(
    context: &Context,
    options: &NativeJobRequest,
    host: HostProfile,
) -> std::result::Result<NativeAudioResult, JobError> {
    let capture = context.capture()?;
    let JobCapture::Canonical(snapshot) = capture.as_ref() else {
        return Err(JobError::State);
    };
    context.progress(JobProgress {
        stage: JobStage::Preparation,
        unit: WorkUnit::Frames,
        completed: WorkCount::new(0),
        total: Some(WorkCount::new(
            usize::try_from(options.shape.frames().as_u64())
                .map_err(|_| JobError::Limit("offline frame address"))?,
        )),
    })?;
    let requests = selected_sources(snapshot, options)?;
    context.checkpoint()?;
    let program =
        compile(snapshot, &requests, host, options.limits, options.mix).map_err(preparation)?;
    if program.dispositions().len() > options.qualifications.get() {
        return Err(JobError::Limit("native result qualifications"));
    }
    let mut qualifications = Vec::new();
    qualifications
        .try_reserve_exact(program.dispositions().len())
        .map_err(preparation)?;
    if qualifications.capacity() > options.qualifications.get() {
        return Err(JobError::Limit("native result qualifications"));
    }
    qualifications.extend_from_slice(program.dispositions());
    let stop = program
        .notes()
        .projection()
        .tempo_map()
        .position_of(synth_engine_v2::tempo::MusicalTick::new(
            options.source_stop.as_u64(),
        ))
        .map_err(preparation)?;
    if stop.as_u64() < options.shape.frames().as_u64() {
        return Err(JobError::Preparation(
            "offline source stop does not cover requested render".into(),
        ));
    }
    context.checkpoint()?;
    let (control, mut audio) = start_exact(&program, host, options.transfers)?;
    let total = usize::try_from(options.shape.frames().as_u64())
        .map_err(|_| JobError::Limit("offline frame address"))?;
    let mut samples = Vec::new();
    if matches!(
        options.kind,
        AudioJobKind::Render | AudioJobKind::ExportWav | AudioJobKind::ExportNewWav
    ) {
        samples
            .try_reserve_exact(
                total
                    .checked_mul(2)
                    .ok_or(JobError::Limit("offline samples"))?,
            )
            .map_err(preparation)?;
    }
    let mut hash = Sha256::new();
    let mut peak = 0_f64;
    let mut squares = 0_f64;
    let mut sample_count = 0_f64;
    let mut completed = 0;
    let mut buffer = [0_f32; 512];
    context.progress(JobProgress {
        stage: JobStage::Rendering,
        unit: WorkUnit::Frames,
        completed: WorkCount::new(0),
        total: Some(WorkCount::new(total)),
    })?;
    let block_limit = usize::try_from(host.capabilities().maximum_block_size().as_u64())
        .map_err(|_| JobError::Limit("offline block size"))?
        .min(buffer.len() / 2);
    while completed < total {
        context.checkpoint()?;
        let frames = (total - completed).min(block_limit);
        let block = &mut buffer[..frames * 2];
        render_block(&mut audio, block)?;
        for sample in block.iter().copied() {
            hash.update(sample.to_le_bytes());
            let sample = f64::from(sample);
            peak = peak.max(sample.abs());
            squares += sample * sample;
            sample_count += 1.0;
        }
        if matches!(
            options.kind,
            AudioJobKind::Render | AudioJobKind::ExportWav | AudioJobKind::ExportNewWav
        ) {
            samples.extend_from_slice(block);
        }
        completed += frames;
        context.progress(JobProgress {
            stage: JobStage::Rendering,
            unit: WorkUnit::Frames,
            completed: WorkCount::new(completed),
            total: Some(WorkCount::new(total)),
        })?;
        #[cfg(test)]
        if completed == frames && matches!(options.probe, NativeJobProbe::PauseAfterFirstBlock) {
            tests::pause_after_first_block();
        }
    }
    // Cold owners retire outside every DSP call. The registry owns the captured
    // canonical assets independently of this child stream's fresh engine epoch.
    drop(audio);
    drop(control);
    context.checkpoint()?;
    if matches!(options.kind, AudioJobKind::Analyze) {
        context.progress(JobProgress {
            stage: JobStage::Analysis,
            unit: WorkUnit::Frames,
            completed: WorkCount::new(total),
            total: Some(WorkCount::new(total)),
        })?;
    }
    let output = match options.kind {
        AudioJobKind::Render => NativeJobOutput::Render(samples),
        AudioJobKind::ExportWav | AudioJobKind::ExportNewWav => {
            NativeJobOutput::Export(wav::publish(
                context,
                options.shape,
                &samples,
                matches!(options.kind, AudioJobKind::ExportNewWav),
            )?)
        }
        AudioJobKind::Analyze => NativeJobOutput::Analysis {
            peak: SignalMagnitude::new(peak)?,
            rms: SignalMagnitude::new(libm::sqrt(squares / sample_count))?,
        },
    };
    Ok(NativeAudioResult {
        revision: snapshot.revision(),
        renderer: OfflineRenderer::NativeExact,
        shape: options.shape,
        mix: options.mix,
        digest: OutputDigest::from_sha256(hash.finalize().into()),
        qualifications,
        output,
    })
}

#[path = "loop_take.rs"]
pub mod loop_take;
#[path = "offline_export.rs"]
pub(crate) mod offline_export;
#[cfg(not(test))]
pub use offline_export::admit_arrangement_analysis;
pub use offline_export::{ArrangementPreview, admit_wav, arrangement_end, inspect_arrangement};
#[cfg(not(test))]
#[path = "owned_patch_pattern_jobs.rs"]
pub mod pattern_jobs;
#[cfg(not(test))]
pub use pattern_jobs::{
    MAX_PATTERN_JOB_DIAGNOSTICS, MAX_PATTERN_JOB_FRAMES, MAX_SVG_JOB_BYTES, PatternAudioJobRequest,
    PatternAudioJobResult, PatternJobFrameLimit, PatternSvgJobRequest, PatternSvgJobResult,
    PatternVizView, admit_pattern_analysis, admit_pattern_svg,
};
#[path = "live_parameters.rs"]
pub mod live_parameters;
#[cfg(not(test))]
pub use live_parameters::{LiveParameterTarget, ParameterValue, SendParameter};
#[path = "observation.rs"]
pub mod observation;
#[cfg(not(test))]
pub use observation::{ObservationMap, ObservationTarget, ObserverNodeIntent};
#[cfg(not(test))]
#[path = "observation_hub.rs"]
pub mod observation_hub;
#[cfg(not(test))]
pub use observation_hub::{
    LiveObservationHub, MixerSubscriptionReport, ObservationHubError, PlanSyncReport,
    TargetMeterSnapshot, TargetTelemetryStatus,
};
#[cfg(not(test))]
#[path = "arrangement_playback.rs"]
pub mod arrangement_playback;
#[cfg(not(test))]
pub use arrangement_playback::{
    ArrangementPlayback, ArrangementProgress, PreparedArrangementProgram, ReplaceAttempt,
    ReplaceCompiledAttempt, ReplacementStatus,
};
#[cfg(not(test))]
#[path = "loop_record.rs"]
pub mod loop_record;
#[cfg(not(test))]
pub use loop_record::{
    CaptureEventDisposition, CaptureSourceEvent, CaptureSourceInitialState, CapturedInputOutcome,
    LiveHeldNote, LiveTakePreview, LoopRecordConfig, LoopRecordSealReason, RecordingSourceId,
    SealedLoopTake,
};
#[cfg(not(test))]
#[path = "pattern_loop.rs"]
pub mod pattern_loop;
#[cfg(not(test))]
pub use pattern_loop::{
    ArticulationRejectionReason, LoopClock, LoopEventDiagnostic, LoopEventReason, LoopEventSource,
    LoopPassIndex, LoopPosition, LoopWrapCount, MappedInputPosition, MonitorDispatchOutcome,
    MonitorRefusalReason, OverlayNote, OverlayTakeId, OverlayUpdateReport, PatternLoopPlayback,
    PatternLoopProgress, PatternLoopWindow, PatternPlaybackDiagnostic,
    PatternReplaceCompiledAttempt, PatternUpdateClassification, PatternUpdateOutcome,
    PatternUpdateReport, PreparedPatternLoopProgram, RenderDeadlineCheck, classify_pattern_update,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Condvar, Mutex};
    struct RenderProbeState {
        reached: bool,
        released: bool,
    }
    static RENDER_PROBE: (Mutex<RenderProbeState>, Condvar) = (
        Mutex::new(RenderProbeState {
            reached: false,
            released: false,
        }),
        Condvar::new(),
    );
    pub(super) fn pause_after_first_block() {
        let (lock, changed) = &RENDER_PROBE;
        let mut state = lock.lock().unwrap();
        state.reached = true;
        changed.notify_all();
        while !state.released {
            state = changed.wait(state).unwrap();
        }
    }
    struct ReleaseRenderProbe;
    impl Drop for ReleaseRenderProbe {
        fn drop(&mut self) {
            let (lock, changed) = &RENDER_PROBE;
            let mut state = lock.lock().unwrap_or_else(|error| error.into_inner());
            state.released = true;
            changed.notify_all();
        }
    }
    use crate::owned_patch_cases::{fixture, limits, profile};
    use std::time::{Duration, Instant};
    use synth_core_v2::DeviceSampleRate;
    use synth_engine_v2::host::session::{SessionCommandCapacity, SessionLimits};
    use synth_project_v2::{
        assets::{SourceChannelCount, SourceFrameCount, SourceSampleRate},
        authoring::{
            copy::{CopyChoiceCount, CopyEntityCount},
            operations::*,
            revision::{OpenInstanceCount, OpenInstanceRegistry},
        },
    };
    fn audio(result: &RetainedResult<NativeJobResult>) -> &NativeAudioResult {
        let Some(payload) = &result.payload else {
            panic!("missing audio result")
        };
        let NativeJobResult::Audio(result) = payload.as_ref() else {
            panic!("wrong job result kind")
        };
        result
    }

    fn service() -> ApplicationService<()> {
        let (data, assets) = fixture();
        service_from_candidate(data, assets)
    }
    fn service_from_candidate(
        data: synth_project_v2::document::ProjectCandidate,
        assets: synth_project_v2::assets::CanonicalAssets,
    ) -> ApplicationService<()> {
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(data, assets)
            .unwrap();
        ApplicationService::new(
            ApplicationCore::new(
                owner,
                ApplicationLimits {
                    operations: OperationCount::new(8),
                    document_bytes: DocumentByteCount::new(1_000_000),
                    history_units: HistoryUnitCount::new(16),
                    history_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(
                        1 << 30,
                    ),
                    restoration_bytes:
                        synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
                    retained_asset_bytes: RetainedAssetByteCount::new(1_000_000),
                    preparation_bytes: PreparationByteCount::new(4_000_000),
                    copy_entities: CopyEntityCount::new(1024),
                    copy_choices: CopyChoiceCount::new(1024),
                },
            )
            .unwrap(),
        )
    }
    fn registry() -> NativeJobs {
        NativeJobs::new(
            JobLimits {
                records: JobCount::new(4),
                queued: JobCount::new(4),
                workers: JobCount::new(1),
                captured_bytes: JobBytes::new(4_000_000),
                result_bytes: JobBytes::new(4_000_000),
                items_per_job: WorkCount::new(1),
                frames_per_job: WorkCount::new(32768),
                artifacts_per_job: JobCount::new(1),
                path_bytes: JobBytes::new(4096),
            },
            &[],
        )
        .unwrap()
    }
    fn options(kind: AudioJobKind) -> NativeJobRequest {
        NativeJobRequest {
            kind,
            shape: PcmShape::new(
                SourceSampleRate::try_from(DeviceSampleRate::new(44_100).unwrap()).unwrap(),
                SourceChannelCount::try_from(2).unwrap(),
                SourceFrameCount::try_from(8192).unwrap(),
            ),
            source_stop: SongTick::new(1000),
            host: NativeHostSettings {
                maximum_block_size: FrameCount::new(256),
                selection: SelectionLimits::new(
                    SamplerZoneCount::measured(64),
                    SamplerSelectionWork::measured(100_000_000),
                    PreparedBytes::measured(1_000_000),
                    PreparedBytes::measured(8_000_000),
                )
                .unwrap(),
            },
            limits: limits(),
            mix: MixPolicy::FloatHeadroom,
            transfers: SessionTransferLimits {
                session: SessionLimits {
                    commands: SessionCommandCapacity::new(4).unwrap(),
                    command_bytes: PreparedBytes::limit(64_000).unwrap(),
                },
                control_bytes: PreparedBytes::limit(1_000_000).unwrap(),
            },
            qualifications: ResultQualificationCount::new(256),
            destination: None,
            probe: NativeJobProbe::None,
        }
    }
    fn finish(jobs: &mut NativeJobs, id: JobId) -> JobObservation {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            jobs.poll().unwrap();
            let observation = jobs.status(id).unwrap();
            if observation.state.is_terminal() && observation.joined {
                return observation;
            }
            assert!(Instant::now() < deadline, "native audio job did not finish");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn silence(service: &mut ApplicationService<()>) {
        let snapshot = service.read().snapshot().clone();
        let edits = snapshot
            .document()
            .data()
            .patterns
            .iter()
            .flat_map(|pattern| {
                pattern.notes.iter().map(|note| {
                    ProjectOperation::Delete(DeleteEntity::Note {
                        pattern: pattern.id,
                        note: note.id,
                    })
                })
            })
            .collect();
        let result = service
            .execute(snapshot.revision().expected(), AtomicEdit::new(edits))
            .unwrap();
        assert_eq!(result.operation().effect(), OperationEffect::Complete);
    }
    #[test]
    fn arrangement_preview_uses_the_captured_sampler_after_edits() {
        let mut service = service();
        let snapshot = service.read().snapshot().clone();
        silence(&mut service);
        let preview =
            ArrangementPreview::prepare(&snapshot, DeviceSampleRate::CD_QUALITY, || false)
                .unwrap()
                .unwrap();
        assert_eq!(
            preview.position(FrameCount::ZERO).unwrap(),
            SongTick::new(0)
        );
        assert!(
            preview
                .stereo()
                .iter()
                .flatten()
                .any(|sample| *sample != 0.)
        );
    }

    #[test]
    fn actual_render_and_analysis_keep_captured_audio_after_later_edits() {
        let mut service = service();
        let snapshot = service.read().snapshot().clone();
        let mut jobs = registry();
        let render = admit(
            &mut jobs,
            &service,
            snapshot.revision().expected(),
            options(AudioJobKind::Render),
        )
        .unwrap();
        let analysis = admit(
            &mut jobs,
            &service,
            snapshot.revision().expected(),
            options(AudioJobKind::Analyze),
        )
        .unwrap();
        silence(&mut service);
        let edited = service.read().snapshot().clone();
        assert_ne!(snapshot.revision(), edited.revision());
        jobs.dispatch().unwrap();
        let first = finish(&mut jobs, render);
        assert_eq!(first.state, JobState::Succeeded, "{:?}", first.diagnostics);
        jobs.dispatch().unwrap();
        assert_eq!(finish(&mut jobs, analysis).state, JobState::Succeeded);
        let rendered = jobs.result(render).unwrap();
        let analyzed = jobs.result(analysis).unwrap();
        let result = audio(&rendered);
        let analysis_result = audio(&analyzed);
        assert_eq!(result.revision, snapshot.revision());
        assert_eq!(result.renderer, OfflineRenderer::NativeExact);
        assert_eq!(result.shape, options(AudioJobKind::Render).shape);
        assert_eq!(result.mix, MixPolicy::FloatHeadroom);
        assert!(
            result
                .qualifications
                .contains(&Disposition::UnqualifiedWholePerformance)
        );
        assert_eq!(result.qualifications, analysis_result.qualifications);
        let NativeJobOutput::Render(samples) = &result.output else {
            panic!()
        };
        assert_eq!(samples.len(), 8192 * 2);
        assert!(samples.iter().any(|sample| *sample != 0.0));
        let Placement::Pattern(first) = &snapshot.document().data().placements[0] else {
            panic!()
        };
        let direct_requests = [PlacementSourceRequest::new(
            first.id,
            PlacementPass::new(0),
            TransportPass::new(0),
            SongTick::new(1000),
        )];
        let original_program = compile(
            &snapshot,
            &direct_requests,
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap();
        assert_eq!(result.qualifications, original_program.dispositions());
        // The older independent scheduler helper explicitly removes its first
        // quantum. A job retains that actual startup silence in its full range.
        let startup = usize::try_from(synth_engine_v2::time::QUANTUM_FRAMES).unwrap() * 2;
        assert!(samples[..startup].iter().all(|sample| *sample == 0.0));
        let reference = crate::owned_patch_cases::render(&original_program, 8192);
        assert!(samples[startup..].iter().eq(reference.iter()));
        let expected_digest = Sha256::digest(
            samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            result.digest,
            OutputDigest::from_sha256(expected_digest.into())
        );
        assert_eq!(result.digest, analysis_result.digest);
        assert_eq!(analysis_result.revision, snapshot.revision());
        let NativeJobOutput::Analysis { peak, rms } = analysis_result.output else {
            panic!()
        };
        assert!(peak.0 > 0.0 && rms.0 > 0.0 && rms.0 <= peak.0);
        let muted = compile(
            &edited,
            &selected_sources(&edited, &options(AudioJobKind::Render)).unwrap(),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap();
        assert!(
            crate::owned_patch_cases::render(&muted, 8192)
                .iter()
                .all(|sample| *sample == 0.0)
        );
        assert_eq!(service.read().snapshot().revision(), edited.revision());
        assert_eq!(service.read().runtime().audible(), None);
        let render_token = rendered.observation.token.unwrap();
        let analysis_token = analyzed.observation.token.unwrap();
        drop(rendered);
        drop(analyzed);
        jobs.forget(render_token).unwrap();
        jobs.forget(analysis_token).unwrap();
        assert!(jobs.list().unwrap().is_empty());
    }
    #[test]
    fn queued_native_render_cancels_without_output_and_stale_start_refuses() {
        let mut service = service();
        let expected = service.read().snapshot().revision().expected();
        let mut jobs = registry();
        let id = admit(&mut jobs, &service, expected, options(AudioJobKind::Render)).unwrap();
        silence(&mut service);
        assert!(matches!(
            admit(&mut jobs, &service, expected, options(AudioJobKind::Render)),
            Err(JobError::Revision)
        ));
        assert_eq!(jobs.cancel(id).unwrap(), CancelOutcome::Requested);
        let observation = finish(&mut jobs, id);
        assert_eq!(observation.state, JobState::Cancelled);
        assert!(jobs.result(id).unwrap().payload.is_none());
        jobs.forget(observation.token.unwrap()).unwrap();
    }
    #[test]
    fn actual_running_render_keeps_its_capture_while_editing_and_cancels_without_pcm() {
        use crate::history_owner_conformance::{collect, large_pcm, remove_sample_references};
        use synth_project_v2::authoring::operations::AssetCollectionStatus;
        let (mut data, mut assets) = fixture();
        let pcm = large_pcm(&mut data, &mut assets);
        let mut service = service_from_candidate(data, assets);
        let original = service.read().snapshot().revision();
        let mut jobs = registry();
        let mut settings = options(AudioJobKind::Render);
        settings.probe = NativeJobProbe::PauseAfterFirstBlock;
        settings.limits.pcm = PreparedBytes::measured(1_000_000);
        let id = admit(&mut jobs, &service, original.expected(), settings).unwrap();
        // Declare release after the registry so unwinding releases the actual
        // worker before registry Drop joins it. This fence is outside DSP.
        let release = ReleaseRenderProbe;
        jobs.dispatch().unwrap();
        let (lock, changed) = &RENDER_PROBE;
        let state = lock.lock().unwrap();
        let (state, timeout) = changed
            .wait_timeout_while(state, Duration::from_secs(5), |state| !state.reached)
            .unwrap();
        assert!(!timeout.timed_out());
        drop(state);
        let running = jobs.status(id).unwrap();
        assert_eq!(running.state, JobState::Running);
        assert_eq!(running.progress.unwrap().completed, WorkCount::new(256));
        remove_sample_references(&mut service);
        collect(&mut service, pcm, AssetCollectionStatus::PinnedOrphan);
        let edited = service.read().snapshot().revision();
        assert_ne!(edited, original);
        let captured = jobs.captured(id).unwrap();
        let JobCapture::Canonical(source) = captured.input.as_ref() else {
            panic!()
        };
        assert_eq!(source.revision(), original);
        assert!(
            source
                .document()
                .data()
                .patterns
                .iter()
                .any(|pattern| !pattern.notes.is_empty())
        );
        assert_eq!(jobs.cancel(id).unwrap(), CancelOutcome::Requested);
        drop(captured);
        drop(release);
        let observation = finish(&mut jobs, id);
        assert_eq!(observation.state, JobState::Cancelled);
        assert_eq!(observation.input, InputIdentity::Canonical(original));
        assert!(jobs.result(id).unwrap().payload.is_none());
        assert_eq!(service.read().snapshot().revision(), edited);
        collect(&mut service, pcm, AssetCollectionStatus::PinnedOrphan);
        jobs.forget(observation.token.unwrap()).unwrap();
        collect(&mut service, pcm, AssetCollectionStatus::Candidate);
    }
    #[test]
    fn occupied_repeat_passes_match_explicit_requests_and_limit_refuses() {
        use synth_project_v2::{
            authoring::AllocationAuthority, notes::TickSpan, timeline::LoopMode,
        };
        let (mut data, assets) = fixture();
        let length = data.patterns[0].length.as_u64();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let Placement::Pattern(first) = &mut data.placements[0] else {
            panic!()
        };
        first.loop_mode = LoopMode::Repeat;
        first.length_override = Some(TickSpan::new(length * 2));
        let first_id = first.id;
        let mut second = first.clone();
        second.id = batch.allocate().unwrap();
        second.start = SongTick::new(length * 3);
        second.loop_mode = LoopMode::Clip;
        second.length_override = None;
        let second_id = second.id;
        data.placements.push(Placement::Pattern(second));
        data.allocation = batch.candidate_snapshot(&authority).unwrap();
        let snapshot = crate::owned_patch_cases::capture(data, assets);
        let mut settings = options(AudioJobKind::Render);
        settings.source_stop = SongTick::new(length * 8);
        let expected = [
            PlacementSourceRequest::new(
                first_id,
                PlacementPass::new(0),
                TransportPass::new(0),
                settings.source_stop,
            ),
            PlacementSourceRequest::new(
                first_id,
                PlacementPass::new(1),
                TransportPass::new(0),
                settings.source_stop,
            ),
            PlacementSourceRequest::new(
                second_id,
                PlacementPass::new(0),
                TransportPass::new(0),
                settings.source_stop,
            ),
        ];
        assert_eq!(selected_sources(&snapshot, &settings).unwrap(), expected);
        settings.limits.passes = SourcePassCount::new(2);
        assert!(matches!(
            selected_sources(&snapshot, &settings),
            Err(JobError::Limit("offline placement passes"))
        ));
    }
    #[test]
    fn invalid_start_options_create_no_job_and_real_compile_failure_keeps_stage() {
        let service = service();
        let expected = service.read().snapshot().revision().expected();
        let mut jobs = registry();
        let mut short = options(AudioJobKind::Render);
        short.source_stop = SongTick::new(1);
        assert!(
            matches!(admit(&mut jobs, &service, expected, short), Err(JobError::Preparation(reason)) if reason == "offline source stop does not cover requested render")
        );
        let mut no_passes = options(AudioJobKind::Render);
        no_passes.limits.passes = SourcePassCount::new(0);
        assert!(matches!(
            admit(&mut jobs, &service, expected, no_passes),
            Err(JobError::Limit("offline placement passes"))
        ));
        for requested in [4_000, 384_000] {
            let mut wrong_rate = options(AudioJobKind::Render);
            wrong_rate.shape = PcmShape::new(
                SourceSampleRate::try_from(DeviceSampleRate::new(requested).unwrap()).unwrap(),
                wrong_rate.shape.channels(),
                wrong_rate.shape.frames(),
            );
            // This profile would also refuse: the rate error must come first.
            wrong_rate.host.maximum_block_size = FrameCount::ZERO;
            let Err(JobError::Preparation(reason)) =
                admit(&mut jobs, &service, expected, wrong_rate)
            else {
                panic!()
            };
            assert!(reason.contains("LIMIT-0004"));
            assert!(reason.contains(&requested.to_string()) && reason.contains("8000..=192000"));
        }
        assert!(jobs.list().unwrap().is_empty());
        let mut mismatched_profile = options(AudioJobKind::Render);
        mismatched_profile.shape = PcmShape::new(
            SourceSampleRate::try_from(DeviceSampleRate::new(48_000).unwrap()).unwrap(),
            mismatched_profile.shape.channels(),
            mismatched_profile.shape.frames(),
        );
        assert!(
            matches!(admit(&mut jobs, &service, expected, mismatched_profile), Err(JobError::Preparation(reason)) if reason.contains("compiler PCM profile mismatch"))
        );
        assert!(jobs.list().unwrap().is_empty());
        let mut too_small = options(AudioJobKind::Render);
        too_small.limits.graph_nodes = NodeCount::measured(1);
        let id = admit(&mut jobs, &service, expected, too_small).unwrap();
        jobs.dispatch().unwrap();
        let failure = finish(&mut jobs, id);
        assert_eq!(failure.state, JobState::Failed);
        assert_eq!(failure.diagnostics[0].stage, Some(JobStage::Preparation));
        assert!(jobs.result(id).unwrap().payload.is_none());
        jobs.forget(failure.token.unwrap()).unwrap();
        let mut no_qualifications = options(AudioJobKind::Render);
        no_qualifications.qualifications = ResultQualificationCount::new(0);
        let id = admit(&mut jobs, &service, expected, no_qualifications).unwrap();
        jobs.dispatch().unwrap();
        let failure = finish(&mut jobs, id);
        assert_eq!(failure.state, JobState::Failed);
        assert_eq!(
            failure.diagnostics[0].code,
            JobDiagnosticCode::ResourceLimit
        );
        assert!(jobs.result(id).unwrap().payload.is_none());
        jobs.forget(failure.token.unwrap()).unwrap();
    }
    #[test]
    fn real_wav_export_keeps_pinned_pcm_and_records_actual_publication_and_sync() {
        for rate in [44_100, 48_000] {
            export_at_rate(
                SourceSampleRate::try_from(DeviceSampleRate::new(rate).unwrap()).unwrap(),
            );
        }
    }
    fn export_at_rate(rate: SourceSampleRate) {
        use synth_project_v2::{
            assets::{CanonicalAsset, CanonicalAssets},
            sampling::{SampleAsset, SamplingData},
        };
        let (mut data, _) = fixture();
        let mut assets = CanonicalAssets::default();
        // One unchanged canonical 44.1-kHz source is rendered/exported at both
        // requested rates. The 48-kHz job derives its own disposable PCM image.
        let pcm = assets
            .insert(
                CanonicalAsset::from_pcm(
                    PcmShape::new(
                        SourceSampleRate::try_from(DeviceSampleRate::CD_QUALITY).unwrap(),
                        SourceChannelCount::try_from(1).unwrap(),
                        SourceFrameCount::try_from(4096).unwrap(),
                    ),
                    &(0..4096)
                        .map(|frame| f32::from(u16::try_from(frame).unwrap()) / 4096.0)
                        .collect::<Vec<_>>(),
                )
                .unwrap(),
            )
            .unwrap();
        let source = &data.sampling.samples()[0];
        let sample = SampleAsset::new(
            source.id(),
            source.name().into(),
            source.description().into(),
            pcm,
            source.defaults(),
            source.source().clone(),
        );
        data.sampling = SamplingData::new(vec![sample], data.sampling.maps().to_vec()).unwrap();
        let mut service = service_from_candidate(data, assets);
        let snapshot = service.read().snapshot().clone();
        let canonical = snapshot
            .assets()
            .get(pcm, synth_project_v2::assets::AssetEncoding::PcmF32LeV1)
            .unwrap()
            .bytes()
            .to_vec();
        let mut jobs = registry();
        let mut token = [0_u8; 16];
        getrandom::fill(&mut token).unwrap();
        let directory = std::env::temp_dir().join(format!(
            "pertylizer-native-wav-{:032x}",
            u128::from_le_bytes(token)
        ));
        std::fs::create_dir(&directory).unwrap();
        let destination = directory.join("render.wav");
        std::fs::write(&destination, b"previous output").unwrap();
        let mut mismatched = options(AudioJobKind::ExportWav);
        mismatched.shape = PcmShape::new(
            SourceSampleRate::try_from(DeviceSampleRate::DVD_QUALITY).unwrap(),
            mismatched.shape.channels(),
            mismatched.shape.frames(),
        );
        mismatched.destination = Some(destination.clone());
        assert!(
            matches!(admit(&mut jobs, &service, snapshot.revision().expected(), mismatched), Err(JobError::Preparation(reason)) if reason.contains("compiler PCM profile mismatch"))
        );
        assert!(jobs.list().unwrap().is_empty());
        assert_eq!(std::fs::read(&destination).unwrap(), b"previous output");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        let mut export_options = options(AudioJobKind::ExportWav);
        export_options.shape = PcmShape::new(
            rate,
            export_options.shape.channels(),
            export_options.shape.frames(),
        );
        export_options.limits.pcm_profile =
            synth_project_v2::assets::PcmPreparationProfile::linear_clamped_v1(
                rate.as_device_rate(),
            )
            .unwrap();
        export_options.destination = Some(destination.clone());
        let export = admit(
            &mut jobs,
            &service,
            snapshot.revision().expected(),
            export_options,
        )
        .unwrap();
        let mut render_options = options(AudioJobKind::Render);
        render_options.shape = PcmShape::new(
            rate,
            render_options.shape.channels(),
            render_options.shape.frames(),
        );
        render_options.limits.pcm_profile =
            synth_project_v2::assets::PcmPreparationProfile::linear_clamped_v1(
                rate.as_device_rate(),
            )
            .unwrap();
        let render = admit(
            &mut jobs,
            &service,
            snapshot.revision().expected(),
            render_options,
        )
        .unwrap();
        silence(&mut service);
        assert_eq!(std::fs::read(&destination).unwrap(), b"previous output");
        jobs.dispatch().unwrap();
        let observation = finish(&mut jobs, export);
        assert_eq!(
            observation.state,
            JobState::Succeeded,
            "{:?}",
            observation.diagnostics
        );
        assert_eq!(
            observation.publications[0].outcome,
            PublicationOutcome::Published
        );
        assert_eq!(
            observation.publications[0].durability,
            Some(PublicationDurability::Synced)
        );
        assert_eq!(
            observation.temporaries[0].outcome,
            TemporaryOutcome::Removed
        );
        jobs.dispatch().unwrap();
        assert_eq!(finish(&mut jobs, render).state, JobState::Succeeded);
        let exported = jobs.result(export).unwrap();
        let rendered = jobs.result(render).unwrap();
        let result = audio(&exported);
        assert_eq!(result.revision, snapshot.revision());
        assert_eq!(result.shape.rate(), rate);
        let NativeJobOutput::Export(artifact) = &result.output else {
            panic!()
        };
        let bytes = std::fs::read(&destination).unwrap();
        assert_eq!(artifact.bytes.get(), bytes.len());
        assert_eq!(
            artifact.digest,
            OutputDigest::from_sha256(Sha256::digest(&bytes).into())
        );
        assert_eq!(
            observation.publications[0].prepared_digest,
            Some(artifact.digest)
        );
        let mut wav = hound::WavReader::open(&destination).unwrap();
        assert_eq!(wav.spec().channels, 2);
        assert_eq!(wav.spec().sample_rate, rate.as_device_rate().as_u32());
        assert_eq!(wav.spec().bits_per_sample, 32);
        assert_eq!(wav.spec().sample_format, hound::SampleFormat::Float);
        let samples = wav
            .samples::<f32>()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(samples.len(), 8192 * 2);
        let NativeJobOutput::Render(reference) = &audio(&rendered).output else {
            panic!()
        };
        assert!(samples.iter().eq(reference.iter()));
        assert!(samples.iter().any(|sample| *sample != 0.0));
        assert_eq!(result.digest, audio(&rendered).digest);
        let original = snapshot
            .assets()
            .get(pcm, synth_project_v2::assets::AssetEncoding::PcmF32LeV1)
            .unwrap();
        assert_eq!(original.id(), pcm);
        assert_eq!(original.bytes(), canonical);
        assert_eq!(
            original.pcm_shape().unwrap().rate().as_device_rate(),
            DeviceSampleRate::CD_QUALITY
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&destination)
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o640
            );
        }
        let export_token = exported.observation.token.unwrap();
        let render_token = rendered.observation.token.unwrap();
        drop(exported);
        drop(rendered);
        jobs.forget(export_token).unwrap();
        jobs.forget(render_token).unwrap();
        let mut cancelled = options(AudioJobKind::ExportNewWav);
        cancelled.shape = PcmShape::new(rate, cancelled.shape.channels(), cancelled.shape.frames());
        cancelled.limits.pcm_profile =
            synth_project_v2::assets::PcmPreparationProfile::linear_clamped_v1(
                rate.as_device_rate(),
            )
            .unwrap();
        cancelled.destination = Some(destination.clone());
        let id = admit(
            &mut jobs,
            &service,
            service.read().snapshot().revision().expected(),
            cancelled,
        )
        .unwrap();
        assert_eq!(jobs.cancel(id).unwrap(), CancelOutcome::Requested);
        let cancelled = finish(&mut jobs, id);
        assert_eq!(cancelled.state, JobState::Cancelled);
        assert_eq!(std::fs::read(&destination).unwrap(), bytes);
        jobs.forget(cancelled.token.unwrap()).unwrap();
        drop(wav);
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn conversion_and_render_share_the_registry_and_keep_original_assets_after_edits() {
        use conversion::WaveEncoding;
        for encoding in [
            WaveEncoding::Float32,
            WaveEncoding::Pcm16,
            WaveEncoding::Pcm24,
        ] {
            convert_wave_encoding(encoding);
        }
    }
    fn convert_wave_encoding(encoding: conversion::WaveEncoding) {
        use conversion::{WaveConversionRequest, WaveEncoding};
        use synth_project_v2::{
            assets::{AssetEncoding, CanonicalAsset},
            sampling::{SampleAsset, SampleOrigin, SampleSource, SamplingData},
        };
        let mut bytes = std::io::Cursor::new(Vec::new());
        let (format, bits) = match encoding {
            WaveEncoding::Float32 => (hound::SampleFormat::Float, 32),
            WaveEncoding::Pcm16 => (hound::SampleFormat::Int, 16),
            WaveEncoding::Pcm24 => (hound::SampleFormat::Int, 24),
        };
        let mut writer = hound::WavWriter::new(
            &mut bytes,
            hound::WavSpec {
                channels: 1,
                sample_rate: 44_100,
                sample_format: format,
                bits_per_sample: bits,
            },
        )
        .unwrap();
        for _ in 0..1024 {
            match encoding {
                WaveEncoding::Float32 => {
                    for value in [0.0_f32, 1.0, -1.0, 0.5] {
                        writer.write_sample(value).unwrap();
                    }
                }
                WaveEncoding::Pcm16 => {
                    for value in [0_i16, i16::MAX, i16::MIN, 16_384] {
                        writer.write_sample(value).unwrap();
                    }
                }
                WaveEncoding::Pcm24 => {
                    for value in [0_i32, 8_388_607, -8_388_608, 4_194_304] {
                        writer.write_sample(value).unwrap();
                    }
                }
            }
        }
        writer.finalize().unwrap();
        let original = bytes.into_inner();
        let values = match encoding {
            WaveEncoding::Float32 => [0.0_f32, 1.0, -1.0, 0.5],
            WaveEncoding::Pcm16 => [0.0, 1.0, -32_768.0 / 32_767.0, 16_384.0 / 32_767.0],
            WaveEncoding::Pcm24 => [
                0.0,
                1.0,
                -8_388_608.0 / 8_388_607.0,
                4_194_304.0 / 8_388_607.0,
            ],
        };
        let expected: Vec<f32> = values.into_iter().cycle().take(4096).collect();
        let (mut data, mut assets) = fixture();
        let shape = PcmShape::new(
            SourceSampleRate::try_from(DeviceSampleRate::new(44_100).unwrap()).unwrap(),
            SourceChannelCount::try_from(1).unwrap(),
            SourceFrameCount::try_from(4096).unwrap(),
        );
        let pcm = assets
            .insert(CanonicalAsset::from_pcm(shape, &expected).unwrap())
            .unwrap();
        let source = assets
            .insert(
                CanonicalAsset::from_bytes(
                    AssetEncoding::SourceBytesV1,
                    original.clone().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let sample = &data.sampling.samples()[0];
        let sample = SampleAsset::new(
            sample.id(),
            sample.name().into(),
            sample.description().into(),
            pcm,
            sample.defaults(),
            SampleSource::new(SampleOrigin::Imported { path_hint: None }, Some(source)),
        );
        data.sampling = SamplingData::new(vec![sample], data.sampling.maps().to_vec()).unwrap();
        let mut service = service_from_candidate(data, assets);
        let snapshot = service.read().snapshot().clone();
        let mut jobs = registry();
        let mut request = WaveConversionRequest {
            source,
            source_bytes: JobBytes::new(100_000),
            pcm_bytes: JobBytes::new(100_000),
        };
        request.source_bytes = JobBytes::new(1);
        assert!(matches!(
            conversion::admit(&mut jobs, &service, snapshot.revision().expected(), request),
            Err(JobError::Limit("conversion source bytes"))
        ));
        assert!(jobs.list().unwrap().is_empty());
        request.source_bytes = JobBytes::new(100_000);
        let converted =
            conversion::admit(&mut jobs, &service, snapshot.revision().expected(), request)
                .unwrap();
        let rendered = admit(
            &mut jobs,
            &service,
            snapshot.revision().expected(),
            options(AudioJobKind::Render),
        )
        .unwrap();
        assert_eq!(jobs.list().unwrap().len(), 2);
        silence(&mut service);
        let editing = service.read().snapshot().revision();
        jobs.dispatch().unwrap();
        assert_eq!(finish(&mut jobs, converted).state, JobState::Succeeded);
        jobs.dispatch().unwrap();
        assert_eq!(finish(&mut jobs, rendered).state, JobState::Succeeded);
        let result = jobs.result(converted).unwrap();
        let NativeJobResult::WaveConversion(payload) = result.payload.as_ref().unwrap().as_ref()
        else {
            panic!()
        };
        assert_eq!(payload.revision, snapshot.revision());
        assert_eq!(payload.original.asset().id(), source);
        assert_eq!(payload.original.asset().bytes(), original);
        assert_eq!(payload.encoding, encoding);
        assert_eq!(payload.shape, shape);
        assert_eq!(payload.pcm.id(), pcm);
        assert_eq!(
            payload.pcm.bytes(),
            snapshot
                .assets()
                .get(pcm, AssetEncoding::PcmF32LeV1)
                .unwrap()
                .bytes()
        );
        let render_result = jobs.result(rendered).unwrap();
        let NativeJobOutput::Render(samples) = &audio(&render_result).output else {
            panic!()
        };
        assert!(samples.iter().any(|sample| *sample != 0.0));
        assert_eq!(audio(&render_result).revision, snapshot.revision());
        assert_eq!(service.read().snapshot().revision(), editing);
        assert_eq!(service.read().runtime().audible(), None);
        let converted_token = result.observation.token.unwrap();
        let render_token = render_result.observation.token.unwrap();
        drop(result);
        drop(render_result);
        jobs.forget(converted_token).unwrap();
        jobs.forget(render_token).unwrap();
        let cancelled =
            conversion::admit(&mut jobs, &service, editing.expected(), request).unwrap();
        assert_eq!(jobs.cancel(cancelled).unwrap(), CancelOutcome::Requested);
        let cancelled = finish(&mut jobs, cancelled);
        assert_eq!(cancelled.state, JobState::Cancelled);
        jobs.forget(cancelled.token.unwrap()).unwrap();
    }
}

#[path = "audition.rs"]
pub mod audition;
