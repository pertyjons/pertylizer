//! Canonical windowless V2 service facade and in-process single-client local delivery
//! state machine (`ADR-0109`, `plans/v2/specs/spec-mcp-delivery.md`, `MCP-INV-001..004`).
//!
//! Composes [`synth_project_v2::authoring::application::ApplicationService`],
//! [`crate::owned_patch`], [`crate::analysis`], and [`crate::viz`] with zero GUI
//! dependencies and no broadcast hub. Transport framing, inherited stdio pipe I/O, and
//! JSON wire parsing remain the responsibility of the outer host transport adapter.

pub mod grants;
pub mod host;
pub mod operations;

pub use grants::{EffectGrants, RouteGrants, ServiceGrants};
pub use host::{
    CancelOutcome, DEFAULT_STALL_EXPIRY_MS, DeliveredReply, HeadlessCustodyMode,
    HostDeliveryLimits, LocalServiceHost, ReconciliationSnapshot, ServiceCounters, SubmitOutcome,
};
pub use operations::{
    EditReceipt, EntityCount, IdPage, JobCancellationReceipt, JobDiagnosticSummary, JobKindSummary,
    JobListReport, JobPublicationSummary, JobResultPayload, JobResultReport, JobStatusSummary,
    JobSubmissionReceipt, JobTemporarySummary, MAX_BATCH_OPERATIONS, MAX_SYMBOLIC_NOTES,
    PageCursor, PatternAnalysisReport, PatternAudioMeasurement, PatternSvgArtifact, PatternVizView,
    ProjectOverview, ServiceRequest, ServiceResponse,
};

use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use synth_project_v2::authoring::{
    jobs::{JobBytes, JobCount, JobLimits, WorkCount},
    revision::{ExpectedRevision, OpenInstanceId, ProjectRevision},
};
use thiserror::Error;

/// Maximum bounded FIFO slots per local host (`MCP-INV-003`).
pub const MAX_FIFO_SLOTS: usize = 32;
/// Maximum page size for bounded discovery (`MCP-INV-003`).
pub const MAX_PAGE_SIZE: usize = 32;
/// Hard request staging/slot byte ceiling (64 KiB, `MCP-INV-003`).
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// Hard reply custody byte ceiling (16 KiB, `MCP-INV-003`).
pub const MAX_REPLY_BYTES: usize = 16 * 1024;
/// Maximum fixed stalled-writer expiry duration (5 seconds, `MCP-INV-003`).
pub const MAX_STALL_EXPIRY_MS: u64 = 5_000;
/// Maximum offline frames rendered in a single headless audio analysis or SVG request
/// (10 seconds at 48 kHz) so one request cannot exhaust process memory.
pub const MAX_HEADLESS_RENDER_FRAMES: usize = 480_000;
/// Maximum retained async job records in a local service host so [`ServiceRequest::ListJobs`]
/// always fits within the 16 KiB reply custody ceiling (`MCP-INV-003`, `JOB-INV-019`).
pub const MAX_SERVICE_JOB_RECORDS: usize = 16;
/// Maximum concurrent background worker threads in a local service host (`JOB-INV-019`).
pub const MAX_SERVICE_JOB_WORKERS: usize = 4;
/// Maximum retained capture byte ceiling configurable on [`ServiceJobLimits`] (512 MiB).
pub const MAX_SERVICE_JOB_CAPTURED_BYTES: usize = 512 << 20;
/// Maximum retained result byte ceiling configurable on [`ServiceJobLimits`] (256 MiB).
pub const MAX_SERVICE_JOB_RESULT_BYTES: usize = 256 << 20;
/// Maximum diagnostics returned per [`JobResultReport`] so terminal replies stay bounded.
pub const MAX_SERVICE_JOB_DIAGNOSTICS: usize = 8;
/// Maximum deduplicated compiler qualifications included inline in an arrangement job result
/// so large multi-pass arrangements always fit inside the 16 KiB reply budget (`JOB-INV-012`,
/// `MCP-INV-003`). Exact totals remain reported via `total_qualifications` and
/// `qualifications_truncated`.
pub const MAX_SERVICE_JOB_QUALIFICATIONS: usize = 64;
/// Explicit truncation marker appended whenever bounded diagnostic text is shortened (`JOB-INV-019`).
pub const TRUNCATED_TEXT_SUFFIX: &str = " [truncated]";
/// Hard byte cap on bounded diagnostic error summaries carried in replies.
pub const MAX_ERROR_MESSAGE_BYTES: usize = 256;
/// Minimum reply byte ceiling guaranteed large enough to represent any bounded error outcome.
pub const MIN_REPLY_BYTES: usize = size_of::<ServiceError>() + MAX_ERROR_MESSAGE_BYTES;

static NEXT_HOST_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque process-unique host identifier preventing cross-host session handle reuse.
/// Fails closed on `u64::MAX` exhaustion rather than wrapping (`MCP-INV-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub(crate) struct HostId(u64);

impl HostId {
    pub(crate) fn try_mint() -> Result<Self, ServiceError> {
        let mut current = NEXT_HOST_ID.load(Ordering::Relaxed);
        loop {
            if current == 0 {
                return Err(ServiceError::IdentityExhausted);
            }
            let next = current.checked_add(1).unwrap_or(0);
            match NEXT_HOST_ID.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(Self(current)),
                Err(observed) => current = observed,
            }
        }
    }
}

/// Opaque, non-serializable local session handle bound to one host instance (`MCP-INV-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct SessionHandle {
    host: HostId,
    ordinal: u64,
}

impl SessionHandle {
    pub(crate) const fn new(host: HostId, ordinal: u64) -> Self {
        Self { host, ordinal }
    }
}

/// Monotonic non-zero request identifier scoped to one session (`MCP-INV-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct RequestId(NonZeroU64);

impl RequestId {
    pub fn try_new(value: u64) -> Result<Self, ServiceError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(ServiceError::InvalidRequest("request ID must be nonzero"))
    }

    pub const fn as_u64(self) -> u64 {
        self.0.get()
    }
}

/// Typed document handle distinct from session and request handles (`MCP-INV-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct DocumentHandle(OpenInstanceId);

impl DocumentHandle {
    pub const fn from_revision(revision: ProjectRevision) -> Self {
        Self(revision.instance())
    }

    pub const fn instance(self) -> OpenInstanceId {
        self.0
    }
}

/// Validated discovery page size in `1..=MAX_PAGE_SIZE` (`MCP-INV-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct PageSize(usize);

impl PageSize {
    pub const DEFAULT: Self = Self(MAX_PAGE_SIZE);

    pub fn new(size: usize) -> Result<Self, ServiceError> {
        if size == 0 || size > MAX_PAGE_SIZE {
            return Err(ServiceError::InvalidRequest("page size must be 1..=32"));
        }
        Ok(Self(size))
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Validated FIFO reservation slot count in `1..=MAX_FIFO_SLOTS` (`MCP-INV-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SlotCapacity(usize);

impl SlotCapacity {
    pub const DEFAULT: Self = Self(MAX_FIFO_SLOTS);

    pub fn new(slots: usize) -> Result<Self, ServiceError> {
        if slots == 0 || slots > MAX_FIFO_SLOTS {
            return Err(ServiceError::InvalidRequest("slot capacity must be 1..=32"));
        }
        Ok(Self(slots))
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Validated request byte ceiling in `1..=MAX_REQUEST_BYTES` (`MCP-INV-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct RequestByteBudget(usize);

impl RequestByteBudget {
    pub const DEFAULT: Self = Self(MAX_REQUEST_BYTES);

    pub fn new(bytes: usize) -> Result<Self, ServiceError> {
        if bytes == 0 || bytes > MAX_REQUEST_BYTES {
            return Err(ServiceError::InvalidRequest(
                "request byte budget must be 1..=65536",
            ));
        }
        Ok(Self(bytes))
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Validated reply byte ceiling in `1..=MAX_REPLY_BYTES` (`MCP-INV-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct ReplyByteBudget(usize);

impl ReplyByteBudget {
    pub const DEFAULT: Self = Self(MAX_REPLY_BYTES);

    pub fn new(bytes: usize) -> Result<Self, ServiceError> {
        if !(MIN_REPLY_BYTES..=MAX_REPLY_BYTES).contains(&bytes) {
            return Err(ServiceError::InvalidRequest(
                "reply byte budget must be within MIN_REPLY_BYTES..=16384",
            ));
        }
        Ok(Self(bytes))
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Monotonic millisecond clock instant supplied by the host runtime (`MCP-INV-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[must_use]
pub struct MonotonicInstant(u64);

impl MonotonicInstant {
    pub const fn from_millis(ms: u64) -> Self {
        Self(ms)
    }

    pub const fn as_millis(self) -> u64 {
        self.0
    }

    pub const fn saturating_elapsed_ms(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

/// Validated fixed stalled-writer timeout duration in `1..=MAX_STALL_EXPIRY_MS` (`MCP-INV-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct StallTimeout(u64);

impl StallTimeout {
    pub const DEFAULT: Self = Self(MAX_STALL_EXPIRY_MS);

    pub fn from_millis(ms: u64) -> Result<Self, ServiceError> {
        if ms == 0 || ms > MAX_STALL_EXPIRY_MS {
            return Err(ServiceError::InvalidRequest(
                "stall timeout must be 1..=5000 ms",
            ));
        }
        Ok(Self(ms))
    }

    pub const fn as_millis(self) -> u64 {
        self.0
    }
}

/// Bounded offline frame limit for headless pattern audio analysis and SVG visualization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct RenderFrameLimit(usize);

impl RenderFrameLimit {
    pub fn new(frames: usize) -> Result<Self, ServiceError> {
        if frames == 0 || frames > MAX_HEADLESS_RENDER_FRAMES {
            return Err(ServiceError::InvalidRequest(
                "render frame limit must be 1..=480_000",
            ));
        }
        Ok(Self(frames))
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Validated bounded resource limits for a qualified host's single
/// [`crate::owned_patch::jobs::NativeJobs`] registry (`JOB-INV-001`, `JOB-INV-019`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ServiceJobLimits {
    records: JobCount,
    queued: JobCount,
    workers: JobCount,
    captured_bytes: JobBytes,
    result_bytes: JobBytes,
    frames_per_job: WorkCount,
}

impl ServiceJobLimits {
    pub const DEFAULT: Self = Self {
        records: JobCount::new(8),
        queued: JobCount::new(8),
        workers: JobCount::new(2),
        captured_bytes: JobBytes::new(128 << 20),
        result_bytes: JobBytes::new(128 << 20),
        frames_per_job: WorkCount::new(24_000_000),
    };

    /// Construct validated service job limits within the normative host ceilings.
    pub fn new(
        records: JobCount,
        queued: JobCount,
        workers: JobCount,
    ) -> Result<Self, ServiceError> {
        if records.get() == 0 || records.get() > MAX_SERVICE_JOB_RECORDS {
            return Err(ServiceError::InvalidRequest(
                "service job record limit must be 1..=16",
            ));
        }
        if queued.get() == 0 || queued.get() > records.get() {
            return Err(ServiceError::InvalidRequest(
                "service job queue limit must be 1..=records",
            ));
        }
        if workers.get() == 0 || workers.get() > MAX_SERVICE_JOB_WORKERS {
            return Err(ServiceError::InvalidRequest(
                "service job worker limit must be 1..=4",
            ));
        }
        Ok(Self {
            records,
            queued,
            workers,
            ..Self::DEFAULT
        })
    }

    pub const fn with_byte_budgets(
        mut self,
        captured_bytes: JobBytes,
        result_bytes: JobBytes,
    ) -> Result<Self, ServiceError> {
        if captured_bytes.get() == 0 || captured_bytes.get() > MAX_SERVICE_JOB_CAPTURED_BYTES {
            return Err(ServiceError::InvalidRequest(
                "job capture byte budget must be 1..=512 MiB",
            ));
        }
        if result_bytes.get() == 0 || result_bytes.get() > MAX_SERVICE_JOB_RESULT_BYTES {
            return Err(ServiceError::InvalidRequest(
                "job result byte budget must be 1..=256 MiB",
            ));
        }
        self.captured_bytes = captured_bytes;
        self.result_bytes = result_bytes;
        Ok(self)
    }

    pub const fn records(self) -> JobCount {
        self.records
    }

    pub const fn queued(self) -> JobCount {
        self.queued
    }

    pub const fn workers(self) -> JobCount {
        self.workers
    }

    pub const fn into_job_limits(self) -> JobLimits {
        JobLimits {
            records: self.records,
            queued: self.queued,
            workers: self.workers,
            captured_bytes: self.captured_bytes,
            result_bytes: self.result_bytes,
            items_per_job: WorkCount::new(4),
            frames_per_job: self.frames_per_job,
            artifacts_per_job: JobCount::new(1),
            path_bytes: JobBytes::new(4096),
        }
    }
}

impl Default for ServiceJobLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Bound an error or diagnostic description string cleanly to at most [`MAX_ERROR_MESSAGE_BYTES`]
/// UTF-8 bytes with explicit truncation indication whenever shortened (`JOB-INV-019`).
#[must_use]
pub fn bound_diagnostic_text(text: impl AsRef<str>) -> String {
    let raw = text.as_ref();
    if raw.len() <= MAX_ERROR_MESSAGE_BYTES {
        return raw.to_owned();
    }
    let mut end = MAX_ERROR_MESSAGE_BYTES.saturating_sub(TRUNCATED_TEXT_SUFFIX.len());
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{TRUNCATED_TEXT_SUFFIX}", &raw[..end])
}

pub(crate) fn bounded_error_text(text: impl AsRef<str>) -> String {
    bound_diagnostic_text(text)
}

/// Typed refusal and error inventory for the windowless V2 service facade (`MCP-INV-001..004`).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ServiceError {
    #[error("a local client is already attached to this host")]
    ClientAlreadyAttached,
    #[error("this host's single session lifetime has already ended")]
    SessionLifetimeEnded,
    #[error("invalid, foreign, or disconnected session handle")]
    SessionInvalid,
    #[error("session or request identity space exhausted")]
    IdentityExhausted,
    #[error("headless host is in read-only mode; mutations require qualified custody")]
    HeadlessMutationsDisabled,
    #[error("unsupported or disabled operation: {0}")]
    UnsupportedOperation(&'static str),
    #[error("authorization denied: {0}")]
    Denied(&'static str),
    #[error("invalid request: {0}")]
    InvalidRequest(&'static str),
    #[error("invalid pagination cursor")]
    InvalidCursor,
    #[error("stale project revision (expected {expected:?}, actual {actual:?})")]
    StaleRevision {
        expected: ExpectedRevision,
        actual: ProjectRevision,
    },
    #[error("admission paused: FIFO slots occupied or outbound writer stalled")]
    AdmissionPaused,
    #[error("reply acknowledgement does not match front outbound reply")]
    UnexpectedReplyAck,
    #[error("request exceeds byte ceiling ({bytes} > {limit})")]
    RequestTooLarge { bytes: usize, limit: usize },
    #[error("reply exceeds byte ceiling ({bytes} > {limit})")]
    ReplyTooLarge { bytes: usize, limit: usize },
    #[error("session disconnected after stalled output expiry")]
    StallTimeoutDisconnected,
    #[error("request cancelled before dispatch")]
    Cancelled,
    #[error("partial document commit occurred: {0}")]
    PartialCommit(String),
    #[error("service execution failed: {0}")]
    Execution(String),
}

impl ServiceError {
    /// Conservative encoded byte footprint of this error outcome (`MCP-INV-003`).
    pub fn estimated_bytes(&self) -> usize {
        let base = size_of::<Self>();
        match self {
            Self::Execution(msg) | Self::PartialCommit(msg) => base.saturating_add(msg.len()),
            Self::Denied(msg) | Self::InvalidRequest(msg) | Self::UnsupportedOperation(msg) => {
                base.saturating_add(msg.len())
            }
            _ => base,
        }
    }
}
