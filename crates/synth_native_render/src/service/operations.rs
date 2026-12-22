//! Windowless V2 service operations: bounded cursor pagination, canonical symbolic &
//! Note Grid analysis, revision-pinned atomic edits, offline audio analysis, and
//! deterministic 2D SVG visualization (`ADR-0109`, `MCP-INV-002..003`).

use super::{
    DocumentHandle, MAX_ERROR_MESSAGE_BYTES, MAX_SERVICE_JOB_DIAGNOSTICS,
    MAX_SERVICE_JOB_QUALIFICATIONS, PageSize, RenderFrameLimit, ServiceError, bounded_error_text,
    grants::ServiceGrants,
};
pub use crate::owned_patch::jobs::PatternVizView;
use crate::{
    analysis::{LevelReading, StereoMetrics},
    owned_patch::{
        Disposition, MixPolicy,
        jobs::{
            AudioJobKind, MAX_PATTERN_JOB_DIAGNOSTICS, MAX_SVG_JOB_BYTES, NativeJobOptions,
            NativeJobOutput, NativeJobResult, NativeJobs, OfflineRenderer, PatternAudioJobRequest,
            PatternJobFrameLimit, PatternSvgJobRequest, SignalMagnitude,
            admit_arrangement_analysis, admit_pattern_analysis, admit_pattern_svg, admit_wav,
            offline_export, pattern_jobs,
            pattern_loop::{PatternLoopPlayback, PatternLoopWindow, PatternPlaybackDiagnostic},
        },
    },
};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::PathBuf;
use synth_core_v2::{DeviceSampleRate, Hertz};
use synth_engine_v2::time::FrameCount;
use synth_project_v2::{
    authoring::{
        application::{ApplicationOperationResult, ApplicationReservation, ApplicationService},
        jobs::{
            CancelOutcome as JobCancelOutcome, InputIdentity, JobBytes, JobDiagnosticCode,
            JobError, JobId, JobObservation, JobProgress, JobStage, JobState, OutputDigest,
            PublicationDurability, PublicationOutcome, ResultToken, TemporaryOutcome,
        },
        operations::{
            AtomicEdit, DiagnosticCode, HistoryDirection, OperationAdmissionError, OperationEffect,
            OperationOrigin, ProjectOperation,
        },
        revision::{ExpectedRevision, ProjectRevision, ProjectSnapshot},
        save::SavePath,
        symbolic::{
            AuthoredNoteCount, ChordCandidate, PatternSymbolicAnalysis, ScaleCandidate,
            SymbolicLimits, analyze_pattern,
        },
    },
    automation::SongTick,
    identity::{GraphId, InstrumentId, PatternId, PlacementId},
    note_grid::PitchClass,
    occurrence::TransportPass,
    pattern_source::PatternSourceRequest,
    timeline::Placement,
    transport::TempoBpm,
};

/// Maximum project edits permitted in one atomic batch (`MCP-INV-002`).
pub const MAX_BATCH_OPERATIONS: usize = 32;

/// Maximum authored notes inspected per symbolic pattern analysis call (`MCP-06` parity).
pub const MAX_SYMBOLIC_NOTES: usize = 4_096;

/// Typed non-negative entity / item count returned by discovery and analysis summaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[must_use]
pub struct EntityCount(usize);

impl EntityCount {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: usize) -> Self {
        Self(value)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Stateless revision-pinned pagination cursor carrying only `(revision, entity_id)`
/// (`MCP-INV-003`: never retains an old snapshot across pages).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PageCursor<Id> {
    revision: ProjectRevision,
    after: Id,
}

impl<Id: Copy> PageCursor<Id> {
    pub const fn new(revision: ProjectRevision, after: Id) -> Self {
        Self { revision, after }
    }

    pub const fn revision(self) -> ProjectRevision {
        self.revision
    }

    pub const fn after(self) -> Id {
        self.after
    }
}

/// Bounded page of entity IDs with an optional stateless cursor for the next page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct IdPage<Id> {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub total: EntityCount,
    pub items: Vec<Id>,
    pub next: Option<PageCursor<Id>>,
}

/// Read-only overview of the currently open V2 document.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct ProjectOverview {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub default_tempo: TempoBpm,
    pub tracks: EntityCount,
    pub instruments: EntityCount,
    pub patterns: EntityCount,
    pub placements: EntityCount,
    pub note_graphs: EntityCount,
    pub mod_grids: EntityCount,
}

/// Combined canonical symbolic + Note Grid / ornament / expression analysis for one pattern.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternAnalysisReport {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub symbolic: PatternSymbolicAnalysis,
    pub realized_interval_count: EntityCount,
    pub suppressed_count: EntityCount,
    pub stream_rejection_count: EntityCount,
    pub script_rejection_count: EntityCount,
    pub script_diagnostic_count: EntityCount,
}

/// Summary of revision-pinned offline pattern audio rendering and multi-analyzer measurements.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternAudioMeasurement {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub requested_frames: FrameCount,
    pub rendered_frames: FrameCount,
    pub pcm_digest: OutputDigest,
    pub level: LevelReading,
    pub stereo: StereoMetrics,
    pub dominant_frequency: Option<Hertz>,
    pub estimated_pitch: Option<Hertz>,
    pub playback_diagnostics: Vec<PatternPlaybackDiagnostic>,
    /// Count of runtime render-loop event diagnostics (e.g. `StreamCapacity` or
    /// `SameFrameQuotaReached`) observed during rendering.
    pub render_event_diagnostic_count: EntityCount,
}

/// Deterministic SVG artifact produced from revision-pinned offline pattern audio.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternSvgArtifact {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub view: PatternVizView,
    pub requested_frames: FrameCount,
    pub rendered_frames: FrameCount,
    pub pcm_digest: OutputDigest,
    pub svg: String,
}

/// Closed family identifier carried on [`JobStatusSummary`] so [`ServiceRequest::ListJobs`],
/// failed reports, and cancelled reports always identify what kind of job each record owns
/// (`JOB-INV-012`, `JOB-INV-015`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKindSummary {
    PatternAnalysis,
    PatternSvg,
    ArrangementAnalysis,
    ArrangementWavExport,
}

/// Receipt returned immediately when a revision-pinned background job is admitted (`ADR-0028`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobSubmissionReceipt {
    pub document: DocumentHandle,
    pub job_id: JobId,
    pub pinned_revision: ProjectRevision,
    pub state: JobState,
    /// Surfaced non-fatal worker dispatch or status-read failure after admission (`GEMINI.md`).
    pub dispatch_warning: Option<String>,
}

/// Bounded status observation of a retained async job, explicitly labelling staleness against
/// the document's live revision (`JOB-INV-012`, `MCP-05`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobStatusSummary {
    pub document: DocumentHandle,
    pub job_id: JobId,
    pub kind: JobKindSummary,
    pub pinned_revision: ProjectRevision,
    pub current_revision: ProjectRevision,
    pub stale: bool,
    pub state: JobState,
    pub cancel_requested: bool,
    pub progress: Option<JobProgress>,
    pub joined: bool,
    pub token: Option<ResultToken>,
    pub diagnostic_count: EntityCount,
    pub first_diagnostic: Option<String>,
    /// Number of declared outputs with observed [`PublicationOutcome::Published`].
    pub published_count: EntityCount,
    /// Number of declared outputs with failed or uncertain publication or durability outcome.
    pub failed_or_unknown_publication_count: EntityCount,
    /// Number of job-owned temporary paths not known to be removed or uncreated.
    pub remaining_temporary_count: EntityCount,
    pub unresolved_custody: bool,
}

impl JobStatusSummary {
    fn estimated_heap_bytes(&self) -> usize {
        self.first_diagnostic.as_ref().map_or(0, String::len)
    }
}

/// Bounded list of all retained async jobs visible under the caller's current grants (`JOB-INV-015`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobListReport {
    pub document: DocumentHandle,
    pub current_revision: ProjectRevision,
    pub jobs: Vec<JobStatusSummary>,
}

/// Bounded single diagnostic summary carried in a terminal job report (`JOB-INV-019`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobDiagnosticSummary {
    pub code: JobDiagnosticCode,
    pub stage: Option<JobStage>,
    pub message: String,
}

/// Bounded observed publication and durability fact for one declared destination (`JOB-INV-009/010`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobPublicationSummary {
    pub path: PathBuf,
    pub outcome: PublicationOutcome,
    pub prepared_digest: Option<OutputDigest>,
    pub prepared_bytes: Option<JobBytes>,
    pub durability: Option<PublicationDurability>,
}

impl JobPublicationSummary {
    fn estimated_heap_bytes(&self) -> usize {
        let outcome_bytes = match &self.outcome {
            PublicationOutcome::Failed(msg) => msg.len(),
            PublicationOutcome::Prepared
            | PublicationOutcome::InFlight
            | PublicationOutcome::Published => 0,
        };
        let durability_bytes = match &self.durability {
            Some(PublicationDurability::Failed(msg)) => msg.len(),
            Some(PublicationDurability::InFlight | PublicationDurability::Synced) | None => 0,
        };
        self.path
            .as_os_str()
            .len()
            .saturating_add(outcome_bytes)
            .saturating_add(durability_bytes)
    }
}

/// Bounded observed temporary-file custody fact (`JOB-INV-009/010/016`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobTemporarySummary {
    pub path: PathBuf,
    pub outcome: TemporaryOutcome,
}

impl JobTemporarySummary {
    fn estimated_heap_bytes(&self) -> usize {
        let outcome_bytes = match &self.outcome {
            TemporaryOutcome::CleanupFailed(msg) | TemporaryOutcome::CreationUnknown(msg) => {
                msg.len()
            }
            TemporaryOutcome::Owned | TemporaryOutcome::NotCreated | TemporaryOutcome::Removed => 0,
        };
        self.path.as_os_str().len().saturating_add(outcome_bytes)
    }
}

/// Closed bounded payload carried by [`JobResultReport`] (`JOB-INV-012`, `MCP-INV-003`).
/// Raw multi-megabyte PCM buffers are intentionally excluded from bounded service replies.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub enum JobResultPayload {
    ArrangementAnalysis {
        renderer: OfflineRenderer,
        mix: MixPolicy,
        sample_rate: DeviceSampleRate,
        requested_end: SongTick,
        rendered_frames: FrameCount,
        pcm_digest: OutputDigest,
        peak: SignalMagnitude,
        rms: SignalMagnitude,
        /// Deduplicated compiler qualifications (capped at [`MAX_SERVICE_JOB_QUALIFICATIONS`]).
        qualifications: Vec<Disposition>,
        /// Total raw compiler qualification entries emitted before deduplication/capping.
        total_qualifications: EntityCount,
        /// True when distinct compiler qualifications exceeded [`MAX_SERVICE_JOB_QUALIFICATIONS`].
        qualifications_truncated: bool,
    },
    ArrangementWavExport {
        renderer: OfflineRenderer,
        mix: MixPolicy,
        sample_rate: DeviceSampleRate,
        requested_end: SongTick,
        rendered_frames: FrameCount,
        pcm_digest: OutputDigest,
        wav_digest: OutputDigest,
        wav_bytes: JobBytes,
        path: PathBuf,
        /// Deduplicated compiler qualifications (capped at [`MAX_SERVICE_JOB_QUALIFICATIONS`]).
        qualifications: Vec<Disposition>,
        /// Total raw compiler qualification entries emitted before deduplication/capping.
        total_qualifications: EntityCount,
        /// True when distinct compiler qualifications exceeded [`MAX_SERVICE_JOB_QUALIFICATIONS`].
        qualifications_truncated: bool,
    },
    PatternAnalysis(PatternAudioMeasurement),
    PatternSvg(PatternSvgArtifact),
}

impl JobResultPayload {
    fn estimated_heap_bytes(&self) -> usize {
        match self {
            Self::ArrangementAnalysis { qualifications, .. } => qualifications
                .len()
                .saturating_mul(size_of::<Disposition>()),
            Self::ArrangementWavExport {
                path,
                qualifications,
                ..
            } => path.as_os_str().len().saturating_add(
                qualifications
                    .len()
                    .saturating_mul(size_of::<Disposition>()),
            ),
            Self::PatternAnalysis(m) => pattern_measurement_heap_bytes(m),
            Self::PatternSvg(artifact) => artifact.svg.len(),
        }
    }
}

/// Terminal retained job report with explicit revision staleness labelling, bounded
/// diagnostics, publication/temporary custody facts, and optional typed payload
/// (`JOB-INV-009/010/012`, `MCP-05`).
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct JobResultReport {
    pub summary: JobStatusSummary,
    pub diagnostics: Vec<JobDiagnosticSummary>,
    pub publications: Vec<JobPublicationSummary>,
    pub temporaries: Vec<JobTemporarySummary>,
    pub payload: Option<JobResultPayload>,
}

fn pattern_measurement_heap_bytes(m: &PatternAudioMeasurement) -> usize {
    m.playback_diagnostics.iter().fold(
        m.playback_diagnostics
            .len()
            .saturating_mul(size_of::<PatternPlaybackDiagnostic>()),
        |acc, diag| acc.saturating_add(pattern_jobs::playback_diagnostic_text_len(diag)),
    )
}

/// Receipt returned when cooperative cancellation is requested on an admitted job (`JOB-INV-007`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct JobCancellationReceipt {
    pub job_id: JobId,
    pub outcome: JobCancelOutcome,
    pub summary: JobStatusSummary,
    /// Surfaced non-fatal follow-up dispatch or status-read failure after cancellation took effect.
    pub warning: Option<String>,
}

/// Outcome of a revision-pinned direct, batch, or history mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct EditReceipt {
    pub document: DocumentHandle,
    pub before: ProjectRevision,
    pub after: ProjectRevision,
    pub operations_applied: EntityCount,
    pub created_count: EntityCount,
    /// Surfaced non-fatal runtime compilation scheduling failure, if any (`GEMINI.md`).
    pub runtime_scheduling_warning: Option<String>,
}

/// Closed inventory of windowless V2 service requests (`MCP-INV-002..003`).
/// UI-only actions are absent by construction on a music-only host.
#[derive(Debug, Clone, PartialEq)]
pub enum ServiceRequest {
    ProjectOverview,
    ListPatterns {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<PatternId>>,
        page_size: PageSize,
    },
    ListInstruments {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<InstrumentId>>,
        page_size: PageSize,
    },
    ListNoteGrids {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<GraphId>>,
        page_size: PageSize,
    },
    ListPlacements {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<PlacementId>>,
        page_size: PageSize,
    },
    AnalyzePattern {
        expected: ExpectedRevision,
        pattern: PatternId,
    },
    InspectArrangement {
        expected: ExpectedRevision,
        sample_rate: DeviceSampleRate,
    },
    AnalyzePatternAudio {
        expected: ExpectedRevision,
        pattern: PatternId,
        instrument: InstrumentId,
        sample_rate: DeviceSampleRate,
        frames: RenderFrameLimit,
    },
    RenderPatternSvg {
        expected: ExpectedRevision,
        pattern: PatternId,
        instrument: InstrumentId,
        sample_rate: DeviceSampleRate,
        frames: RenderFrameLimit,
        view: PatternVizView,
    },
    SubmitPatternAnalysisJob {
        expected: ExpectedRevision,
        pattern: PatternId,
        instrument: InstrumentId,
        sample_rate: DeviceSampleRate,
        frames: RenderFrameLimit,
    },
    SubmitPatternSvgJob {
        expected: ExpectedRevision,
        pattern: PatternId,
        instrument: InstrumentId,
        sample_rate: DeviceSampleRate,
        frames: RenderFrameLimit,
        view: PatternVizView,
    },
    SubmitArrangementAnalysisJob {
        expected: ExpectedRevision,
        sample_rate: DeviceSampleRate,
        end: SongTick,
    },
    SubmitArrangementWavJob {
        expected: ExpectedRevision,
        destination: PathBuf,
        sample_rate: DeviceSampleRate,
        end: SongTick,
    },
    ListJobs,
    GetJobStatus {
        job_id: JobId,
    },
    GetJobResult {
        job_id: JobId,
    },
    CancelJob {
        job_id: JobId,
    },
    ForgetJob {
        token: ResultToken,
    },
    ExecuteEdit {
        expected: ExpectedRevision,
        operation: ProjectOperation,
    },
    ExecuteBatch {
        expected: ExpectedRevision,
        operations: Vec<ProjectOperation>,
    },
    Undo {
        expected: ExpectedRevision,
    },
    Redo {
        expected: ExpectedRevision,
    },
}

/// Closed inventory of bounded replies produced by [`ServiceRequest`].
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub enum ServiceResponse {
    ProjectOverview(ProjectOverview),
    Patterns(IdPage<PatternId>),
    Instruments(IdPage<InstrumentId>),
    NoteGrids(IdPage<GraphId>),
    Placements(IdPage<PlacementId>),
    PatternAnalysis(PatternAnalysisReport),
    ArrangementInspected {
        document: DocumentHandle,
        revision: ProjectRevision,
        sample_rate: DeviceSampleRate,
    },
    PatternAudioMeasurement(PatternAudioMeasurement),
    PatternSvg(PatternSvgArtifact),
    JobSubmitted(JobSubmissionReceipt),
    Jobs(JobListReport),
    JobStatus(JobStatusSummary),
    JobResult(Box<JobResultReport>),
    JobCancelled(JobCancellationReceipt),
    JobForgotten {
        job_id: JobId,
    },
    Edited(EditReceipt),
}

/// Zero-allocation writer that counts bytes up to `limit` and short-circuits immediately
/// on overflow so arbitrarily large nested `String`/`Vec` payloads are rejected in O(limit)
/// time without retaining or allocating them (`MCP-INV-003`).
struct BoundedByteCounter {
    count: usize,
    limit: usize,
}

impl std::fmt::Write for BoundedByteCounter {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.count = self.count.saturating_add(s.len());
        if self.count > self.limit {
            Err(std::fmt::Error)
        } else {
            Ok(())
        }
    }
}

impl ServiceRequest {
    /// Whether this request mutates the owner's document or history.
    pub const fn is_mutating(&self) -> bool {
        matches!(
            self,
            Self::ExecuteEdit { .. }
                | Self::ExecuteBatch { .. }
                | Self::Undo { .. }
                | Self::Redo { .. }
        )
    }

    /// Whether this request touches the host's async job registry.
    pub const fn is_job_request(&self) -> bool {
        matches!(
            self,
            Self::SubmitPatternAnalysisJob { .. }
                | Self::SubmitPatternSvgJob { .. }
                | Self::SubmitArrangementAnalysisJob { .. }
                | Self::SubmitArrangementWavJob { .. }
                | Self::ListJobs
                | Self::GetJobStatus { .. }
                | Self::GetJobResult { .. }
                | Self::CancelJob { .. }
                | Self::ForgetJob { .. }
        )
    }

    /// Whether executing this request produces irreversible document, worker, filesystem, or
    /// custody side effects whose receipt MUST be known to fit in the reply budget beforehand
    /// (`MCP-INV-003`).
    pub const fn has_side_effects(&self) -> bool {
        self.is_mutating()
            || matches!(
                self,
                Self::SubmitPatternAnalysisJob { .. }
                    | Self::SubmitPatternSvgJob { .. }
                    | Self::SubmitArrangementAnalysisJob { .. }
                    | Self::SubmitArrangementWavJob { .. }
                    | Self::CancelJob { .. }
                    | Self::ForgetJob { .. }
            )
    }

    /// Worst-case reply byte size for a side-effectful receipt (`MCP-INV-003`). Checked BEFORE
    /// running side effects so a committed edit, spawned worker, export, or forget never fails
    /// after execution with `ReplyTooLarge`.
    pub const fn worst_case_reply_bytes(&self) -> usize {
        let base = size_of::<ServiceResponse>();
        match self {
            Self::ExecuteEdit { .. }
            | Self::ExecuteBatch { .. }
            | Self::Undo { .. }
            | Self::Redo { .. }
            | Self::SubmitPatternAnalysisJob { .. }
            | Self::SubmitPatternSvgJob { .. }
            | Self::SubmitArrangementAnalysisJob { .. }
            | Self::SubmitArrangementWavJob { .. } => base.saturating_add(MAX_ERROR_MESSAGE_BYTES),
            Self::CancelJob { .. } => {
                base.saturating_add(MAX_ERROR_MESSAGE_BYTES.saturating_mul(2))
            }
            Self::ForgetJob { .. } => base,
            _ => base,
        }
    }

    /// Worst-case byte size of the later [`ServiceRequest::GetJobResult`] reply for any job
    /// submission (`JOB-INV-012`, `MCP-INV-003`). Checked BEFORE admission so an admitted job
    /// can never finish with a terminal report that fails `GetJobResult` with `ReplyTooLarge`.
    pub fn worst_case_result_reply_bytes(&self) -> usize {
        let fixed = size_of::<ServiceResponse>()
            .saturating_add(size_of::<JobResultReport>())
            .saturating_add(MAX_ERROR_MESSAGE_BYTES);
        let max_diags = MAX_SERVICE_JOB_DIAGNOSTICS.saturating_mul(
            size_of::<JobDiagnosticSummary>().saturating_add(MAX_ERROR_MESSAGE_BYTES),
        );
        match self {
            Self::SubmitPatternAnalysisJob { .. } => {
                let max_payload = MAX_PATTERN_JOB_DIAGNOSTICS
                    .saturating_mul(size_of::<PatternPlaybackDiagnostic>())
                    .saturating_add(pattern_jobs::MAX_PATTERN_JOB_DIAGNOSTIC_TEXT_BYTES);
                fixed.saturating_add(max_diags.max(max_payload))
            }
            Self::SubmitPatternSvgJob { .. } => {
                fixed.saturating_add(max_diags.max(MAX_SVG_JOB_BYTES))
            }
            Self::SubmitArrangementAnalysisJob { .. } => {
                let max_payload =
                    MAX_SERVICE_JOB_QUALIFICATIONS.saturating_mul(size_of::<Disposition>());
                fixed.saturating_add(max_diags.max(max_payload))
            }
            Self::SubmitArrangementWavJob { destination, .. } => {
                let path_len = std::path::absolute(destination).map_or_else(
                    |_| destination.as_os_str().len(),
                    |abs| abs.as_os_str().len(),
                );
                wav_result_reply_upper_bound(path_len)
            }
            _ => 0,
        }
    }

    /// Whether this request requires [`super::HeadlessCustodyMode::QualifiedMutable`]
    /// (document mutations OR filesystem output export under `MCP-INV-002`).
    pub const fn requires_qualified_custody(&self) -> bool {
        self.is_mutating() || matches!(self, Self::SubmitArrangementWavJob { .. })
    }

    /// Enforce `limit` across inline storage AND all nested owned heap allocations in
    /// O(`limit`) time with zero heap allocation (`MCP-INV-003`).
    pub fn check_within_bytes(&self, limit: usize) -> Result<usize, ServiceError> {
        let base = size_of::<Self>();
        if base > limit {
            return Err(ServiceError::RequestTooLarge { bytes: base, limit });
        }
        let mut counter = BoundedByteCounter { count: base, limit };
        if write!(&mut counter, "{self:?}").is_err() {
            return Err(ServiceError::RequestTooLarge {
                bytes: counter.count,
                limit,
            });
        }
        Ok(counter.count)
    }

    /// Verify both route AND effect grants for this request (`MCP-INV-002`).
    /// For batches, verifies `direct_edit`, `batch_edit`, `1..=MAX_BATCH_OPERATIONS`
    /// cardinality, and EVERY member's effect before any execution.
    pub(crate) fn authorize(&self, grants: ServiceGrants) -> Result<(), ServiceError> {
        match self {
            Self::ProjectOverview => {
                if !grants.routes.discover {
                    return Err(ServiceError::Denied("discover route grant required"));
                }
            }
            Self::ListPatterns { .. }
            | Self::ListInstruments { .. }
            | Self::ListNoteGrids { .. }
            | Self::ListPlacements { .. } => {
                if !grants.routes.discover || !grants.routes.read {
                    return Err(ServiceError::Denied(
                        "discover and read route grants required",
                    ));
                }
            }
            Self::AnalyzePattern { .. } => {
                if !grants.routes.analyze {
                    return Err(ServiceError::Denied("analyze route grant required"));
                }
            }
            Self::InspectArrangement { .. } => {
                if !grants.routes.read || !grants.routes.render_offline {
                    return Err(ServiceError::Denied(
                        "read and render_offline route grants required",
                    ));
                }
            }
            Self::AnalyzePatternAudio { .. } => {
                if !grants.routes.render_offline || !grants.effects.measure_audio {
                    return Err(ServiceError::Denied(
                        "render_offline route and measure_audio effect grants required",
                    ));
                }
            }
            Self::RenderPatternSvg { .. } => {
                if !grants.routes.render_offline
                    || !grants.routes.visualize
                    || !grants.effects.render_svg
                {
                    return Err(ServiceError::Denied(
                        "render_offline, visualize routes and render_svg effect grants required",
                    ));
                }
            }
            Self::SubmitPatternAnalysisJob { .. } | Self::SubmitArrangementAnalysisJob { .. } => {
                if !grants.routes.jobs
                    || !grants.routes.render_offline
                    || !grants.effects.measure_audio
                {
                    return Err(ServiceError::Denied(
                        "jobs, render_offline routes and measure_audio effect grants required",
                    ));
                }
            }
            Self::SubmitPatternSvgJob { .. } => {
                if !grants.routes.jobs
                    || !grants.routes.render_offline
                    || !grants.routes.visualize
                    || !grants.effects.render_svg
                {
                    return Err(ServiceError::Denied(
                        "jobs, render_offline, visualize routes and render_svg effect grants required",
                    ));
                }
            }
            Self::SubmitArrangementWavJob { .. } => {
                if !grants.routes.jobs
                    || !grants.routes.render_offline
                    || !grants.effects.export_wav
                {
                    return Err(ServiceError::Denied(
                        "jobs, render_offline routes and export_wav effect grants required",
                    ));
                }
            }
            Self::ListJobs | Self::GetJobStatus { .. } => {
                if !grants.routes.jobs {
                    return Err(ServiceError::Denied("jobs route grant required"));
                }
            }
            Self::GetJobResult { .. } => {
                if !grants.routes.jobs || !grants.effects.read_job_results {
                    return Err(ServiceError::Denied(
                        "jobs route and read_job_results effect grants required",
                    ));
                }
            }
            Self::CancelJob { .. } | Self::ForgetJob { .. } => {
                if !grants.routes.jobs || !grants.effects.manage_jobs {
                    return Err(ServiceError::Denied(
                        "jobs route and manage_jobs effect grants required",
                    ));
                }
            }
            Self::ExecuteEdit { operation, .. } => {
                if !grants.routes.direct_edit {
                    return Err(ServiceError::Denied("direct_edit route grant required"));
                }
                grants.check_operation(operation)?;
            }
            Self::ExecuteBatch { operations, .. } => {
                if !grants.routes.direct_edit || !grants.routes.batch_edit {
                    return Err(ServiceError::Denied(
                        "direct_edit and batch_edit route grants required",
                    ));
                }
                if operations.is_empty() || operations.len() > MAX_BATCH_OPERATIONS {
                    return Err(ServiceError::InvalidRequest(
                        "atomic batch must contain 1..=32 operations",
                    ));
                }
                for op in operations {
                    grants.check_operation(op)?;
                }
            }
            Self::Undo { .. } | Self::Redo { .. } => {
                if !grants.routes.direct_edit || !grants.effects.undo_redo {
                    return Err(ServiceError::Denied(
                        "direct_edit route and undo_redo effect grants required",
                    ));
                }
            }
        }
        Ok(())
    }
}

impl ServiceResponse {
    /// Estimate the retained reply footprint (inline + owned heap allocations) for
    /// `MCP-INV-003` reply custody checks.
    pub fn estimated_bytes(&self) -> usize {
        let base = size_of::<Self>();
        match self {
            Self::ProjectOverview(_) | Self::ArrangementInspected { .. } => base,
            Self::Edited(receipt) => base.saturating_add(
                receipt
                    .runtime_scheduling_warning
                    .as_ref()
                    .map_or(0, String::len),
            ),
            Self::Patterns(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<PatternId>()))
            }
            Self::Instruments(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<InstrumentId>()))
            }
            Self::NoteGrids(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<GraphId>()))
            }
            Self::Placements(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<PlacementId>()))
            }
            Self::PatternAnalysis(report) => base
                .saturating_add(
                    report
                        .symbolic
                        .pitch_classes()
                        .len()
                        .saturating_mul(size_of::<PitchClass>()),
                )
                .saturating_add(
                    report
                        .symbolic
                        .chord_candidates()
                        .len()
                        .saturating_mul(size_of::<ChordCandidate>()),
                )
                .saturating_add(
                    report
                        .symbolic
                        .scale_candidates()
                        .len()
                        .saturating_mul(size_of::<ScaleCandidate>()),
                ),
            Self::PatternAudioMeasurement(m) => {
                base.saturating_add(pattern_measurement_heap_bytes(m))
            }
            Self::PatternSvg(artifact) => base.saturating_add(artifact.svg.len()),
            Self::JobSubmitted(receipt) => {
                base.saturating_add(receipt.dispatch_warning.as_ref().map_or(0, String::len))
            }
            Self::JobForgotten { .. } => base,
            Self::JobStatus(summary) => base.saturating_add(summary.estimated_heap_bytes()),
            Self::JobCancelled(receipt) => base
                .saturating_add(receipt.summary.estimated_heap_bytes())
                .saturating_add(receipt.warning.as_ref().map_or(0, String::len)),
            Self::Jobs(report) => report.jobs.iter().fold(
                base.saturating_add(
                    report
                        .jobs
                        .len()
                        .saturating_mul(size_of::<JobStatusSummary>()),
                ),
                |acc, item| acc.saturating_add(item.estimated_heap_bytes()),
            ),
            Self::JobResult(report) => {
                let diags = report.diagnostics.iter().fold(
                    report
                        .diagnostics
                        .len()
                        .saturating_mul(size_of::<JobDiagnosticSummary>()),
                    |acc, diag| acc.saturating_add(diag.message.len()),
                );
                let pubs = report.publications.iter().fold(
                    report
                        .publications
                        .len()
                        .saturating_mul(size_of::<JobPublicationSummary>()),
                    |acc, p| acc.saturating_add(p.estimated_heap_bytes()),
                );
                let temps = report.temporaries.iter().fold(
                    report
                        .temporaries
                        .len()
                        .saturating_mul(size_of::<JobTemporarySummary>()),
                    |acc, t| acc.saturating_add(t.estimated_heap_bytes()),
                );
                let payload = report
                    .payload
                    .as_ref()
                    .map_or(0, JobResultPayload::estimated_heap_bytes);
                base.saturating_add(size_of::<JobResultReport>())
                    .saturating_add(report.summary.estimated_heap_bytes())
                    .saturating_add(diags)
                    .saturating_add(pubs)
                    .saturating_add(temps)
                    .saturating_add(payload)
            }
        }
    }
}

fn check_revision(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
) -> Result<ProjectRevision, ServiceError> {
    let actual = snapshot.revision();
    if actual.expected() != expected {
        return Err(ServiceError::StaleRevision { expected, actual });
    }
    Ok(actual)
}

fn paginate_ids<Id: Copy + PartialEq>(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    cursor: Option<PageCursor<Id>>,
    page_size: PageSize,
    all_ids: &[Id],
) -> Result<IdPage<Id>, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let start_index = if let Some(c) = cursor {
        if c.revision() != revision {
            return Err(ServiceError::StaleRevision {
                expected: c.revision().expected(),
                actual: revision,
            });
        }
        let Some(pos) = all_ids.iter().position(|id| *id == c.after()) else {
            return Err(ServiceError::InvalidCursor);
        };
        pos + 1
    } else {
        0
    };
    let limit = page_size.get();
    let remaining = all_ids.get(start_index..).unwrap_or(&[]);
    let take = remaining.len().min(limit);
    let items = remaining[..take].to_vec();
    let next = if remaining.len() > take {
        items
            .last()
            .copied()
            .map(|last| PageCursor::new(revision, last))
    } else {
        None
    };
    Ok(IdPage {
        document: DocumentHandle::from_revision(revision),
        revision,
        total: EntityCount::new(all_ids.len()),
        items,
        next,
    })
}

struct SyncRenderedPatternPcm {
    pcm: Vec<f32>,
    rendered_frames: usize,
    pcm_digest: OutputDigest,
    playback_diagnostics: Vec<PatternPlaybackDiagnostic>,
    render_event_diagnostic_count: usize,
}

fn render_pattern_pcm(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    max_frames: RenderFrameLimit,
) -> Result<SyncRenderedPatternPcm, ServiceError> {
    let mut player =
        PatternLoopPlayback::prepare_pattern(snapshot, pattern, instrument, sample_rate)
            .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
    let mut diagnostics = player.diagnostics().to_vec();
    let loop_frames = usize::try_from(player.clock().loop_frames().as_u64()).map_err(|_| {
        ServiceError::Execution(bounded_error_text("pattern loop frame count exceeds usize"))
    })?;
    let frames = loop_frames.min(max_frames.get());
    let mut pcm = vec![0.0f32; frames * 2];
    let mut offset = 0usize;
    let block_frames = 512usize;
    let mut event_diag_count = 0usize;
    while offset < frames {
        let chunk = (frames - offset).min(block_frames);
        let slice = &mut pcm[offset * 2..(offset + chunk) * 2];
        let progress = player
            .render(slice)
            .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
        event_diag_count = event_diag_count.saturating_add(progress.event_diagnostics.len());
        diagnostics.extend(progress.pass_diagnostics);
        offset += chunk;
    }
    player
        .interrupt()
        .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
    let mut hasher = Sha256::new();
    for sample in &pcm {
        hasher.update(sample.to_le_bytes());
    }
    let digest = OutputDigest::from_sha256(hasher.finalize().into());
    Ok(SyncRenderedPatternPcm {
        pcm,
        rendered_frames: frames,
        pcm_digest: digest,
        playback_diagnostics: diagnostics,
        render_event_diagnostic_count: event_diag_count,
    })
}

fn execute_analyze_pattern(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    pattern: PatternId,
) -> Result<PatternAnalysisReport, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let symbolic = analyze_pattern(
        snapshot,
        pattern,
        SymbolicLimits {
            notes: AuthoredNoteCount::new(MAX_SYMBOLIC_NOTES),
        },
    )
    .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
    let doc = snapshot.document().data();
    let pat = doc
        .patterns
        .iter()
        .find(|p| p.id == pattern)
        .ok_or_else(|| ServiceError::Execution(bounded_error_text("unknown pattern")))?;
    let window = PatternLoopWindow::full_pattern(pat.length);
    let (source_limits, clock_limits) = offline_export::pattern_source_limits()
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let req = PatternSourceRequest::new(
        pattern,
        SongTick::new(0),
        TransportPass::new(0),
        window.start(),
        window.end(),
        window.end(),
    )
    .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let prepared = snapshot
        .prepare_pattern_source(req, source_limits, clock_limits)
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let mut realized_interval_count = 0usize;
    let mut suppressed_count = 0usize;
    for disp in prepared.dispositions() {
        match disp {
            synth_project_v2::note_intervals::NoteIntervalDisposition::Interval(_) => {
                realized_interval_count += 1;
            }
            synth_project_v2::note_intervals::NoteIntervalDisposition::Suppressed(_) => {
                suppressed_count += 1;
            }
        }
    }
    Ok(PatternAnalysisReport {
        document: DocumentHandle::from_revision(revision),
        revision,
        pattern,
        symbolic,
        realized_interval_count: EntityCount::new(realized_interval_count),
        suppressed_count: EntityCount::new(suppressed_count),
        stream_rejection_count: EntityCount::new(prepared.stream_rejections().len()),
        script_rejection_count: EntityCount::new(prepared.script_rejections().get()),
        script_diagnostic_count: EntityCount::new(prepared.diagnostics().len()),
    })
}

fn execute_analyze_pattern_audio(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    frames: RenderFrameLimit,
) -> Result<PatternAudioMeasurement, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let rendered = render_pattern_pcm(snapshot, pattern, instrument, sample_rate, frames)?;
    let measurements = pattern_jobs::measure_pattern_pcm(&rendered.pcm, sample_rate)
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let requested_frames = FrameCount::new(u64::try_from(frames.get()).map_err(|_| {
        ServiceError::Execution(bounded_error_text("requested frame count overflow"))
    })?);
    let rendered_frames =
        FrameCount::new(u64::try_from(rendered.rendered_frames).map_err(|_| {
            ServiceError::Execution(bounded_error_text("rendered frame count overflow"))
        })?);

    Ok(PatternAudioMeasurement {
        document: DocumentHandle::from_revision(revision),
        revision,
        pattern,
        instrument,
        sample_rate,
        requested_frames,
        rendered_frames,
        pcm_digest: rendered.pcm_digest,
        level: measurements.level,
        stereo: measurements.stereo,
        dominant_frequency: measurements.dominant_frequency,
        estimated_pitch: measurements.estimated_pitch,
        playback_diagnostics: rendered.playback_diagnostics,
        render_event_diagnostic_count: EntityCount::new(rendered.render_event_diagnostic_count),
    })
}

fn execute_render_pattern_svg(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    frames: RenderFrameLimit,
    view: PatternVizView,
) -> Result<PatternSvgArtifact, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let rendered = render_pattern_pcm(snapshot, pattern, instrument, sample_rate, frames)?;
    let svg = pattern_jobs::render_pattern_svg_from_pcm(
        &rendered.pcm,
        rendered.rendered_frames,
        sample_rate,
        view,
    )
    .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let requested_frames = FrameCount::new(u64::try_from(frames.get()).map_err(|_| {
        ServiceError::Execution(bounded_error_text("requested frame count overflow"))
    })?);
    let rendered_frames =
        FrameCount::new(u64::try_from(rendered.rendered_frames).map_err(|_| {
            ServiceError::Execution(bounded_error_text("rendered frame count overflow"))
        })?);
    Ok(PatternSvgArtifact {
        document: DocumentHandle::from_revision(revision),
        revision,
        pattern,
        instrument,
        sample_rate,
        view,
        requested_frames,
        rendered_frames,
        pcm_digest: rendered.pcm_digest,
        svg,
    })
}

const fn wav_result_reply_upper_bound(path_len: usize) -> usize {
    let fixed = size_of::<ServiceResponse>()
        .saturating_add(size_of::<JobResultReport>())
        .saturating_add(MAX_ERROR_MESSAGE_BYTES);
    let pub_entry = size_of::<JobPublicationSummary>()
        .saturating_add(path_len)
        .saturating_add(MAX_ERROR_MESSAGE_BYTES.saturating_mul(2));
    // Job-owned temporary lives in the same parent directory with a 59-byte generated name.
    let temp_entry = size_of::<JobTemporarySummary>()
        .saturating_add(path_len.saturating_add(64))
        .saturating_add(MAX_ERROR_MESSAGE_BYTES);
    let max_diags = MAX_SERVICE_JOB_DIAGNOSTICS
        .saturating_mul(size_of::<JobDiagnosticSummary>().saturating_add(MAX_ERROR_MESSAGE_BYTES));
    let max_payload = path_len
        .saturating_add(MAX_SERVICE_JOB_QUALIFICATIONS.saturating_mul(size_of::<Disposition>()));
    let max_body = if max_diags >= max_payload {
        max_diags
    } else {
        max_payload
    };
    fixed
        .saturating_add(pub_entry)
        .saturating_add(temp_entry)
        .saturating_add(max_body)
}

fn deduplicate_and_bound_qualifications(
    raw: &[Disposition],
) -> (Vec<Disposition>, EntityCount, bool) {
    let total = EntityCount::new(raw.len());
    let mut bounded = Vec::new();
    let mut truncated = false;
    for disp in raw {
        if bounded.contains(disp) {
            continue;
        }
        if bounded.len() >= MAX_SERVICE_JOB_QUALIFICATIONS {
            truncated = true;
            break;
        }
        bounded.push(disp.clone());
    }
    (bounded, total, truncated)
}

fn map_job_error(
    error: JobError,
    current: ProjectRevision,
    expected: Option<ExpectedRevision>,
) -> ServiceError {
    match (error, expected) {
        (JobError::Revision, Some(expected)) => ServiceError::StaleRevision {
            expected,
            actual: current,
        },
        (other, _) => ServiceError::Execution(bounded_error_text(other.to_string())),
    }
}

/// Verify that `grants` authorizes observing, retrieving, cancelling, or releasing the job
/// family represented by `options` (`MCP-INV-002`, `JOB-INV-021`), returning its closed
/// [`JobKindSummary`].
fn authorize_job_options(
    options: &NativeJobOptions,
    grants: ServiceGrants,
) -> Result<JobKindSummary, ServiceError> {
    match options {
        NativeJobOptions::PatternAnalysis(_) => {
            if grants.effects.measure_audio {
                Ok(JobKindSummary::PatternAnalysis)
            } else {
                Err(ServiceError::Denied(
                    "measure_audio effect grant required for pattern analysis job",
                ))
            }
        }
        NativeJobOptions::PatternSvg(_) => {
            if grants.routes.visualize && grants.effects.render_svg {
                Ok(JobKindSummary::PatternSvg)
            } else {
                Err(ServiceError::Denied(
                    "visualize route and render_svg effect grants required for SVG job",
                ))
            }
        }
        NativeJobOptions::Audio(audio) => match audio.kind() {
            AudioJobKind::Analyze => {
                if grants.effects.measure_audio {
                    Ok(JobKindSummary::ArrangementAnalysis)
                } else {
                    Err(ServiceError::Denied(
                        "measure_audio effect grant required for arrangement analysis job",
                    ))
                }
            }
            AudioJobKind::ExportWav | AudioJobKind::ExportNewWav => {
                if grants.effects.export_wav {
                    Ok(JobKindSummary::ArrangementWavExport)
                } else {
                    Err(ServiceError::Denied(
                        "export_wav effect grant required for WAV export job",
                    ))
                }
            }
            AudioJobKind::Render => Err(ServiceError::UnsupportedOperation(
                "raw PCM render jobs are unsupported in bounded service sessions",
            )),
        },
        NativeJobOptions::WaveConversion(_) => Err(ServiceError::UnsupportedOperation(
            "wave conversion jobs are unsupported in bounded service sessions",
        )),
    }
}

/// Check domain family authorization for `job_id` and immediately drop the captured `Arc`
/// handles so subsequent `forget` operations never see lingering readers (`JOB-INV-016/021`).
fn authorize_job_access(
    jobs: &NativeJobs,
    job_id: JobId,
    current_revision: ProjectRevision,
    grants: ServiceGrants,
) -> Result<(JobKindSummary, Option<SongTick>), ServiceError> {
    let captured = jobs
        .captured(job_id)
        .map_err(|err| map_job_error(err, current_revision, None))?;
    let kind = authorize_job_options(&captured.options, grants)?;
    let requested_end = match captured.options.as_ref() {
        NativeJobOptions::Audio(audio) => Some(audio.source_stop()),
        _ => None,
    };
    drop(captured);
    Ok((kind, requested_end))
}

fn summarize_observation(
    observation: &JobObservation,
    kind: JobKindSummary,
    current_revision: ProjectRevision,
) -> Result<JobStatusSummary, ServiceError> {
    let InputIdentity::Canonical(pinned_revision) = observation.input else {
        return Err(ServiceError::Execution(bounded_error_text(
            "unexpected non-canonical job in native service registry",
        )));
    };
    let published_count = observation
        .publications
        .iter()
        .filter(|p| p.outcome == PublicationOutcome::Published)
        .count();
    let failed_or_unknown_publication_count = observation
        .publications
        .iter()
        .filter(|p| {
            matches!(
                p.outcome,
                PublicationOutcome::Failed(_) | PublicationOutcome::InFlight
            ) || matches!(
                p.durability,
                Some(PublicationDurability::Failed(_) | PublicationDurability::InFlight)
            )
        })
        .count();
    let remaining_temporary_count = observation
        .temporaries
        .iter()
        .filter(|t| {
            !matches!(
                t.outcome,
                TemporaryOutcome::Removed | TemporaryOutcome::NotCreated
            )
        })
        .count();
    let unresolved_temporaries = observation.temporaries.iter().any(|t| {
        !matches!(
            t.outcome,
            TemporaryOutcome::Removed | TemporaryOutcome::NotCreated
        ) && !observation
            .resolutions
            .iter()
            .any(|res| res.temporary == t.path)
    });
    let unresolved_publications = observation
        .publications
        .iter()
        .any(|p| p.has_unknown_outcome())
        && !observation.publication_unknown_acknowledged;
    Ok(JobStatusSummary {
        document: DocumentHandle::from_revision(pinned_revision),
        job_id: observation.id,
        kind,
        pinned_revision,
        current_revision,
        stale: pinned_revision != current_revision,
        state: observation.state,
        cancel_requested: observation.cancel_requested,
        progress: observation.progress.clone(),
        joined: observation.joined,
        token: observation.token,
        diagnostic_count: EntityCount::new(observation.diagnostics.len()),
        first_diagnostic: observation
            .diagnostics
            .first()
            .map(|d| bounded_error_text(&d.message)),
        published_count: EntityCount::new(published_count),
        failed_or_unknown_publication_count: EntityCount::new(failed_or_unknown_publication_count),
        remaining_temporary_count: EntityCount::new(remaining_temporary_count),
        unresolved_custody: unresolved_temporaries || unresolved_publications,
    })
}

fn summarize_publications(observation: &JobObservation) -> Vec<JobPublicationSummary> {
    observation
        .publications
        .iter()
        .map(|fact| JobPublicationSummary {
            path: fact.path.clone(),
            outcome: match &fact.outcome {
                PublicationOutcome::Failed(msg) => {
                    PublicationOutcome::Failed(bounded_error_text(msg))
                }
                other => other.clone(),
            },
            prepared_digest: fact.prepared_digest,
            prepared_bytes: fact.prepared_bytes,
            durability: fact.durability.as_ref().map(|d| match d {
                PublicationDurability::Failed(msg) => {
                    PublicationDurability::Failed(bounded_error_text(msg))
                }
                other => other.clone(),
            }),
        })
        .collect()
}

fn summarize_temporaries(observation: &JobObservation) -> Vec<JobTemporarySummary> {
    observation
        .temporaries
        .iter()
        .map(|fact| JobTemporarySummary {
            path: fact.path.clone(),
            outcome: match &fact.outcome {
                TemporaryOutcome::CleanupFailed(msg) => {
                    TemporaryOutcome::CleanupFailed(bounded_error_text(msg))
                }
                TemporaryOutcome::CreationUnknown(msg) => {
                    TemporaryOutcome::CreationUnknown(bounded_error_text(msg))
                }
                other => other.clone(),
            },
        })
        .collect()
}

fn build_job_result_report(
    jobs: &NativeJobs,
    job_id: JobId,
    current_revision: ProjectRevision,
    grants: ServiceGrants,
) -> Result<JobResultReport, ServiceError> {
    let (kind, requested_end) = authorize_job_access(jobs, job_id, current_revision, grants)?;
    let retained = jobs
        .result(job_id)
        .map_err(|err| map_job_error(err, current_revision, None))?;
    let summary = summarize_observation(&retained.observation, kind, current_revision)?;
    let publications = summarize_publications(&retained.observation);
    let temporaries = summarize_temporaries(&retained.observation);
    let diagnostics = retained
        .observation
        .diagnostics
        .iter()
        .take(MAX_SERVICE_JOB_DIAGNOSTICS)
        .map(|d| JobDiagnosticSummary {
            code: d.code,
            stage: d.stage,
            message: bounded_error_text(&d.message),
        })
        .collect();
    let payload = match retained.payload.as_deref() {
        None => None,
        Some(NativeJobResult::PatternAnalysis(res)) => {
            Some(JobResultPayload::PatternAnalysis(PatternAudioMeasurement {
                document: DocumentHandle::from_revision(res.revision),
                revision: res.revision,
                pattern: res.pattern,
                instrument: res.instrument,
                sample_rate: res.sample_rate,
                requested_frames: res.requested_frames,
                rendered_frames: res.rendered_frames,
                pcm_digest: res.pcm_digest,
                level: res.level,
                stereo: res.stereo,
                dominant_frequency: res.dominant_frequency,
                estimated_pitch: res.estimated_pitch,
                playback_diagnostics: res.playback_diagnostics.clone(),
                render_event_diagnostic_count: EntityCount::new(
                    res.render_event_diagnostic_count.get(),
                ),
            }))
        }
        Some(NativeJobResult::PatternSvg(res)) => {
            Some(JobResultPayload::PatternSvg(PatternSvgArtifact {
                document: DocumentHandle::from_revision(res.revision),
                revision: res.revision,
                pattern: res.pattern,
                instrument: res.instrument,
                sample_rate: res.sample_rate,
                view: res.view,
                requested_frames: res.requested_frames,
                rendered_frames: res.rendered_frames,
                pcm_digest: res.pcm_digest,
                svg: res.svg.clone(),
            }))
        }
        Some(NativeJobResult::Audio(audio)) => {
            let requested_end = requested_end.ok_or_else(|| {
                ServiceError::Execution(bounded_error_text(
                    "arrangement job missing captured source stop",
                ))
            })?;
            let (qualifications, total_qualifications, qualifications_truncated) =
                deduplicate_and_bound_qualifications(&audio.qualifications);
            match &audio.output {
                NativeJobOutput::Analysis { peak, rms } => {
                    Some(JobResultPayload::ArrangementAnalysis {
                        renderer: audio.renderer,
                        mix: audio.mix,
                        sample_rate: audio.shape.rate().as_device_rate(),
                        requested_end,
                        rendered_frames: FrameCount::new(audio.shape.frames().as_u64()),
                        pcm_digest: audio.digest,
                        peak: *peak,
                        rms: *rms,
                        qualifications,
                        total_qualifications,
                        qualifications_truncated,
                    })
                }
                NativeJobOutput::Export(wav) => {
                    let path = retained
                        .observation
                        .publications
                        .iter()
                        .find(|p| p.outcome == PublicationOutcome::Published)
                        .map(|p| p.path.clone())
                        .ok_or_else(|| {
                            ServiceError::Execution(bounded_error_text(
                                "WAV export result missing published destination path",
                            ))
                        })?;
                    Some(JobResultPayload::ArrangementWavExport {
                        renderer: audio.renderer,
                        mix: audio.mix,
                        sample_rate: audio.shape.rate().as_device_rate(),
                        requested_end,
                        rendered_frames: FrameCount::new(audio.shape.frames().as_u64()),
                        pcm_digest: audio.digest,
                        wav_digest: wav.digest,
                        wav_bytes: wav.bytes,
                        path,
                        qualifications,
                        total_qualifications,
                        qualifications_truncated,
                    })
                }
                NativeJobOutput::Render(_) => {
                    return Err(ServiceError::Execution(bounded_error_text(
                        "raw PCM render payloads are excluded from bounded service replies",
                    )));
                }
            }
        }
        Some(NativeJobResult::WaveConversion(_)) => {
            return Err(ServiceError::Execution(bounded_error_text(
                "wave conversion payloads are unsupported in service job replies",
            )));
        }
    };
    // Explicitly release our Arc<NativeJobResult> clone before returning so a subsequent
    // ForgetJob call sees no lingering external payload readers (`JOB-INV-016`).
    drop(retained);
    Ok(JobResultReport {
        summary,
        diagnostics,
        publications,
        temporaries,
        payload,
    })
}

fn poll_and_optionally_dispatch(
    jobs: &mut NativeJobs,
    current_revision: ProjectRevision,
) -> Result<(), ServiceError> {
    if jobs.is_closing() {
        jobs.poll()
            .map_err(|err| map_job_error(err, current_revision, None))
    } else {
        jobs.dispatch()
            .map_err(|err| map_job_error(err, current_revision, None))
    }
}

/// Complete a job submission after admission has already committed `job_id`.
/// Never drops the admitted `JobId` if post-admit `dispatch()` or `status()` fails (`GEMINI.md`).
fn finish_job_submission(
    jobs: &mut NativeJobs,
    job_id: JobId,
    pinned_revision: ProjectRevision,
) -> OwnerExecutionOutcome {
    let mut warning = None;
    if let Err(err) = jobs.dispatch() {
        warning = Some(bounded_error_text(err.to_string()));
    }
    let state = match jobs.status(job_id) {
        Ok(obs) => obs.state,
        Err(err) => {
            if warning.is_none() {
                warning = Some(bounded_error_text(err.to_string()));
            }
            JobState::Queued
        }
    };
    OwnerExecutionOutcome {
        outcome: Ok(ServiceResponse::JobSubmitted(JobSubmissionReceipt {
            document: DocumentHandle::from_revision(pinned_revision),
            job_id,
            pinned_revision,
            state,
            dispatch_warning: warning,
        })),
        committed: true,
    }
}

pub(crate) struct OwnerExecutionOutcome {
    pub outcome: Result<ServiceResponse, ServiceError>,
    pub committed: bool,
}

fn finish_edit_result(
    before: ProjectRevision,
    expected: ExpectedRevision,
    after_snapshot: ProjectRevision,
    result: ApplicationOperationResult,
    operations_applied: usize,
) -> OwnerExecutionOutcome {
    let scheduling_warning = result
        .scheduling_failure()
        .map(|err| bounded_error_text(err.to_string()));
    let op = result.operation();
    match op.effect() {
        OperationEffect::Complete => OwnerExecutionOutcome {
            outcome: Ok(ServiceResponse::Edited(EditReceipt {
                document: DocumentHandle::from_revision(after_snapshot),
                before,
                after: after_snapshot,
                operations_applied: EntityCount::new(operations_applied),
                created_count: EntityCount::new(op.created().len()),
                runtime_scheduling_warning: scheduling_warning,
            })),
            committed: true,
        },
        OperationEffect::Partial => {
            let message = op.diagnostics().first().map_or_else(
                || "partial document commit".to_owned(),
                |d| bounded_error_text(&d.message),
            );
            OwnerExecutionOutcome {
                outcome: Err(ServiceError::PartialCommit(message)),
                committed: true,
            }
        }
        OperationEffect::None => {
            if op
                .diagnostics()
                .iter()
                .any(|d| d.code == DiagnosticCode::StaleRevision)
            {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::StaleRevision {
                        expected,
                        actual: after_snapshot,
                    }),
                    committed: false,
                };
            }
            let message = op.diagnostics().first().map_or_else(
                || "operation refused".to_owned(),
                |d| bounded_error_text(&d.message),
            );
            OwnerExecutionOutcome {
                outcome: Err(ServiceError::Execution(message)),
                committed: false,
            }
        }
    }
}

fn execute_history<P>(
    owner: &mut ApplicationService<P>,
    expected: ExpectedRevision,
    direction: HistoryDirection,
    grants: ServiceGrants,
) -> OwnerExecutionOutcome {
    let before = match check_revision(owner.read().snapshot(), expected) {
        Ok(rev) => rev,
        Err(err) => {
            return OwnerExecutionOutcome {
                outcome: Err(err),
                committed: false,
            };
        }
    };
    let pos = owner.history_position().get();
    let target_entry = match direction {
        HistoryDirection::Undo => pos.checked_sub(1).and_then(|idx| owner.history().get(idx)),
        HistoryDirection::Redo => owner.history().get(pos),
    };
    if let Some(entry) = target_entry
        && let Err(denial) = grants.check_history_entry(entry)
    {
        return OwnerExecutionOutcome {
            outcome: Err(denial),
            committed: false,
        };
    }
    let prepared =
        match owner.prepare_history_with_origin(expected, direction, OperationOrigin::External) {
            Ok(prepared) => prepared,
            Err(err) => {
                return OwnerExecutionOutcome {
                    outcome: Err(map_admission_error(err)),
                    committed: false,
                };
            }
        };
    let result = match owner.reserve(prepared) {
        ApplicationReservation::Ready(reserved) => reserved.publish().schedule(),
        ApplicationReservation::Refused(res) => res,
        ApplicationReservation::Foreign(_) => {
            return OwnerExecutionOutcome {
                outcome: Err(ServiceError::Execution(bounded_error_text(
                    "foreign history preparation",
                ))),
                committed: false,
            };
        }
    };
    let after = owner.read().snapshot().revision();
    finish_edit_result(before, expected, after, result, 1)
}

/// Execute an authorized [`ServiceRequest`] against the sole [`ApplicationService`] owner
/// and shared [`NativeJobs`] registry. Callers must have verified session liveness, grants,
/// and headless custody mode immediately before invoking this function (`MCP-INV-002`,
/// `MCP-INV-004`, `JOB-INV-001`).
pub(crate) fn execute_on_owner<P>(
    owner: &mut ApplicationService<P>,
    jobs: Option<&mut NativeJobs>,
    request: ServiceRequest,
    grants: ServiceGrants,
    max_reply_bytes: usize,
) -> OwnerExecutionOutcome {
    match request {
        ServiceRequest::ProjectOverview => {
            let read = owner.read();
            let snap = read.snapshot();
            let rev = snap.revision();
            let doc = snap.document().data();
            OwnerExecutionOutcome {
                outcome: Ok(ServiceResponse::ProjectOverview(ProjectOverview {
                    document: DocumentHandle::from_revision(rev),
                    revision: rev,
                    default_tempo: doc.transport.default_tempo,
                    tracks: EntityCount::new(doc.tracks.len()),
                    instruments: EntityCount::new(doc.instruments.len()),
                    patterns: EntityCount::new(doc.patterns.len()),
                    placements: EntityCount::new(doc.placements.len()),
                    note_graphs: EntityCount::new(doc.note_graphs.len()),
                    mod_grids: EntityCount::new(doc.mod_grids.len()),
                })),
                committed: false,
            }
        }
        ServiceRequest::ListPatterns {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<PatternId> = snap
                .document()
                .data()
                .patterns
                .iter()
                .map(|p| p.id)
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::Patterns),
                committed: false,
            }
        }
        ServiceRequest::ListInstruments {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<InstrumentId> = snap
                .document()
                .data()
                .instruments
                .iter()
                .map(|i| i.id)
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::Instruments),
                committed: false,
            }
        }
        ServiceRequest::ListNoteGrids {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<GraphId> = snap
                .document()
                .data()
                .note_graphs
                .iter()
                .map(|g| g.id)
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::NoteGrids),
                committed: false,
            }
        }
        ServiceRequest::ListPlacements {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<PlacementId> = snap
                .document()
                .data()
                .placements
                .iter()
                .map(|p| match p {
                    Placement::Pattern(pat) => pat.id,
                    Placement::Automation(auto) => auto.id,
                })
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::Placements),
                committed: false,
            }
        }
        ServiceRequest::AnalyzePattern { expected, pattern } => {
            let snap = owner.read().snapshot().clone();
            OwnerExecutionOutcome {
                outcome: execute_analyze_pattern(&snap, expected, pattern)
                    .map(ServiceResponse::PatternAnalysis),
                committed: false,
            }
        }
        ServiceRequest::InspectArrangement {
            expected,
            sample_rate,
        } => {
            let snap = owner.read().snapshot().clone();
            let outcome = check_revision(&snap, expected).and_then(|revision| {
                offline_export::inspect_arrangement(&snap, sample_rate)
                    .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
                Ok(ServiceResponse::ArrangementInspected {
                    document: DocumentHandle::from_revision(revision),
                    revision,
                    sample_rate,
                })
            });
            OwnerExecutionOutcome {
                outcome,
                committed: false,
            }
        }
        ServiceRequest::AnalyzePatternAudio {
            expected,
            pattern,
            instrument,
            sample_rate,
            frames,
        } => {
            let snap = owner.read().snapshot().clone();
            OwnerExecutionOutcome {
                outcome: execute_analyze_pattern_audio(
                    &snap,
                    expected,
                    pattern,
                    instrument,
                    sample_rate,
                    frames,
                )
                .map(ServiceResponse::PatternAudioMeasurement),
                committed: false,
            }
        }
        ServiceRequest::RenderPatternSvg {
            expected,
            pattern,
            instrument,
            sample_rate,
            frames,
            view,
        } => {
            let snap = owner.read().snapshot().clone();
            OwnerExecutionOutcome {
                outcome: execute_render_pattern_svg(
                    &snap,
                    expected,
                    pattern,
                    instrument,
                    sample_rate,
                    frames,
                    view,
                )
                .map(ServiceResponse::PatternSvg),
                committed: false,
            }
        }
        ServiceRequest::SubmitPatternAnalysisJob {
            expected,
            pattern,
            instrument,
            sample_rate,
            frames,
        } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            match poll_and_optionally_dispatch(jobs, current).and_then(|()| {
                let max_frames = PatternJobFrameLimit::new(frames.get())
                    .map_err(|err| map_job_error(err, current, Some(expected)))?;
                admit_pattern_analysis(
                    jobs,
                    owner,
                    expected,
                    PatternAudioJobRequest {
                        pattern,
                        instrument,
                        sample_rate,
                        max_frames,
                    },
                )
                .map_err(|err| map_job_error(err, current, Some(expected)))
            }) {
                Ok(job_id) => finish_job_submission(jobs, job_id, current),
                Err(err) => OwnerExecutionOutcome {
                    outcome: Err(err),
                    committed: false,
                },
            }
        }
        ServiceRequest::SubmitPatternSvgJob {
            expected,
            pattern,
            instrument,
            sample_rate,
            frames,
            view,
        } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            match poll_and_optionally_dispatch(jobs, current).and_then(|()| {
                let max_frames = PatternJobFrameLimit::new(frames.get())
                    .map_err(|err| map_job_error(err, current, Some(expected)))?;
                admit_pattern_svg(
                    jobs,
                    owner,
                    expected,
                    PatternSvgJobRequest {
                        pattern,
                        instrument,
                        sample_rate,
                        max_frames,
                        view,
                    },
                )
                .map_err(|err| map_job_error(err, current, Some(expected)))
            }) {
                Ok(job_id) => finish_job_submission(jobs, job_id, current),
                Err(err) => OwnerExecutionOutcome {
                    outcome: Err(err),
                    committed: false,
                },
            }
        }
        ServiceRequest::SubmitArrangementAnalysisJob {
            expected,
            sample_rate,
            end,
        } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            match poll_and_optionally_dispatch(jobs, current).and_then(|()| {
                admit_arrangement_analysis(jobs, owner, expected, sample_rate, end)
                    .map_err(|err| map_job_error(err, current, Some(expected)))
            }) {
                Ok(job_id) => finish_job_submission(jobs, job_id, current),
                Err(err) => OwnerExecutionOutcome {
                    outcome: Err(err),
                    committed: false,
                },
            }
        }
        ServiceRequest::SubmitArrangementWavJob {
            expected,
            destination,
            sample_rate,
            end,
        } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            match poll_and_optionally_dispatch(jobs, current).and_then(|()| {
                let absolute = std::path::absolute(&destination)
                    .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
                let save_path = SavePath::try_from(absolute)
                    .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
                // Recheck terminal result size against the canonicalized destination path
                // BEFORE admission so symlink expansion cannot cause a later `ReplyTooLarge`
                // on `GetJobResult` (`JOB-INV-012`, `MCP-INV-003`).
                let parent = save_path
                    .as_path()
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(std::path::Path::new("."));
                let canonical_parent = std::fs::canonicalize(parent)
                    .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
                let file_name =
                    save_path
                        .as_path()
                        .file_name()
                        .ok_or(ServiceError::InvalidRequest(
                            "WAV destination must include a file name",
                        ))?;
                let canonical_target = canonical_parent.join(file_name);
                let worst_result_bytes =
                    wav_result_reply_upper_bound(canonical_target.as_os_str().len());
                if worst_result_bytes > max_reply_bytes {
                    return Err(ServiceError::ReplyTooLarge {
                        bytes: worst_result_bytes,
                        limit: max_reply_bytes,
                    });
                }
                admit_wav(jobs, owner, expected, &save_path, sample_rate, end)
                    .map_err(|err| map_job_error(err, current, Some(expected)))
            }) {
                Ok(job_id) => finish_job_submission(jobs, job_id, current),
                Err(err) => OwnerExecutionOutcome {
                    outcome: Err(err),
                    committed: false,
                },
            }
        }
        ServiceRequest::ListJobs => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            let outcome = poll_and_optionally_dispatch(jobs, current)
                .and_then(|()| jobs.list().map_err(|err| map_job_error(err, current, None)))
                .and_then(|observations| {
                    let mut summaries = Vec::new();
                    for obs in &observations {
                        if let Ok((kind, _)) = authorize_job_access(jobs, obs.id, current, grants) {
                            summaries.push(summarize_observation(obs, kind, current)?);
                        }
                    }
                    Ok(ServiceResponse::Jobs(JobListReport {
                        document: DocumentHandle::from_revision(current),
                        current_revision: current,
                        jobs: summaries,
                    }))
                });
            OwnerExecutionOutcome {
                outcome,
                committed: false,
            }
        }
        ServiceRequest::GetJobStatus { job_id } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            let outcome = poll_and_optionally_dispatch(jobs, current)
                .and_then(|()| authorize_job_access(jobs, job_id, current, grants))
                .and_then(|(kind, _)| {
                    let obs = jobs
                        .status(job_id)
                        .map_err(|err| map_job_error(err, current, None))?;
                    summarize_observation(&obs, kind, current)
                })
                .map(ServiceResponse::JobStatus);
            OwnerExecutionOutcome {
                outcome,
                committed: false,
            }
        }
        ServiceRequest::GetJobResult { job_id } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            let outcome = poll_and_optionally_dispatch(jobs, current)
                .and_then(|()| build_job_result_report(jobs, job_id, current, grants))
                .map(|report| ServiceResponse::JobResult(Box::new(report)));
            OwnerExecutionOutcome {
                outcome,
                committed: false,
            }
        }
        ServiceRequest::CancelJob { job_id } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            // Poll first, check authority, snapshot pre-cancel summary, then cancel BEFORE
            // dispatching so queued cancellation always wins against dispatch (`JOB-INV-007`,
            // `JOB-INV-021`). Once `jobs.cancel` succeeds, never drop the cancellation outcome.
            let pre_cancel = jobs
                .poll()
                .map_err(|err| map_job_error(err, current, None))
                .and_then(|()| authorize_job_access(jobs, job_id, current, grants))
                .and_then(|(kind, _)| {
                    let pre_obs = jobs
                        .status(job_id)
                        .map_err(|err| map_job_error(err, current, None))?;
                    let pre_summary = summarize_observation(&pre_obs, kind, current)?;
                    let cancel_outcome = jobs
                        .cancel(job_id)
                        .map_err(|err| map_job_error(err, current, None))?;
                    Ok((kind, pre_summary, cancel_outcome))
                });
            match pre_cancel {
                Ok((kind, mut fallback_summary, cancel_outcome)) => {
                    let mut warning = None;
                    if !jobs.is_closing()
                        && let Err(err) = jobs.dispatch()
                    {
                        warning = Some(bounded_error_text(err.to_string()));
                    }
                    let summary = match jobs.status(job_id) {
                        Ok(obs) => match summarize_observation(&obs, kind, current) {
                            Ok(summary) => summary,
                            Err(err) => {
                                if warning.is_none() {
                                    warning = Some(bounded_error_text(err.to_string()));
                                }
                                fallback_summary.cancel_requested = true;
                                fallback_summary
                            }
                        },
                        Err(err) => {
                            if warning.is_none() {
                                warning = Some(bounded_error_text(err.to_string()));
                            }
                            fallback_summary.cancel_requested = true;
                            fallback_summary
                        }
                    };
                    OwnerExecutionOutcome {
                        outcome: Ok(ServiceResponse::JobCancelled(JobCancellationReceipt {
                            job_id,
                            outcome: cancel_outcome,
                            summary,
                            warning,
                        })),
                        committed: cancel_outcome == JobCancelOutcome::Requested,
                    }
                }
                Err(err) => OwnerExecutionOutcome {
                    outcome: Err(err),
                    committed: false,
                },
            }
        }
        ServiceRequest::ForgetJob { token } => {
            let Some(jobs) = jobs else {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::UnsupportedOperation(
                        "background jobs are disabled on this host until qualified",
                    )),
                    committed: false,
                };
            };
            let current = owner.read().snapshot().revision();
            let outcome = poll_and_optionally_dispatch(jobs, current)
                .and_then(|()| authorize_job_access(jobs, token.job(), current, grants))
                .and_then(|_| {
                    jobs.forget(token)
                        .map_err(|err| map_job_error(err, current, None))
                })
                .map(|()| ServiceResponse::JobForgotten {
                    job_id: token.job(),
                });
            let committed = outcome.is_ok();
            OwnerExecutionOutcome { outcome, committed }
        }
        ServiceRequest::ExecuteEdit {
            expected,
            operation,
        } => {
            let before = match check_revision(owner.read().snapshot(), expected) {
                Ok(rev) => rev,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(err),
                        committed: false,
                    };
                }
            };
            let result = match owner.execute_with_origin(
                expected,
                AtomicEdit::single(operation),
                OperationOrigin::External,
            ) {
                Ok(result) => result,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(map_admission_error(err)),
                        committed: false,
                    };
                }
            };
            let after = owner.read().snapshot().revision();
            finish_edit_result(before, expected, after, result, 1)
        }
        ServiceRequest::ExecuteBatch {
            expected,
            operations,
        } => {
            let before = match check_revision(owner.read().snapshot(), expected) {
                Ok(rev) => rev,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(err),
                        committed: false,
                    };
                }
            };
            let count = operations.len();
            let result = match owner.execute_with_origin(
                expected,
                AtomicEdit::new(operations),
                OperationOrigin::External,
            ) {
                Ok(result) => result,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(map_admission_error(err)),
                        committed: false,
                    };
                }
            };
            let after = owner.read().snapshot().revision();
            finish_edit_result(before, expected, after, result, count)
        }
        ServiceRequest::Undo { expected } => {
            execute_history(owner, expected, HistoryDirection::Undo, grants)
        }
        ServiceRequest::Redo { expected } => {
            execute_history(owner, expected, HistoryDirection::Redo, grants)
        }
    }
}

/// Exhaustively map typed [`OperationAdmissionError`] variants without string matching.
fn map_admission_error(error: OperationAdmissionError) -> ServiceError {
    match error {
        OperationAdmissionError::CounterExhausted => ServiceError::IdentityExhausted,
        OperationAdmissionError::ForeignPreparation(_)
        | OperationAdmissionError::InitialDocumentLimit
        | OperationAdmissionError::InitialAssetLimit
        | OperationAdmissionError::InitialHistoryLimit
        | OperationAdmissionError::HistoryCapacity
        | OperationAdmissionError::InitialStorageQuote(_) => {
            ServiceError::Execution(bounded_error_text(error.to_string()))
        }
    }
}
