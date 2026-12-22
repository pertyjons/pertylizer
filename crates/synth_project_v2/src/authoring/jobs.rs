//! Cold application-owned jobs. One host owns one registry across its adapters.
//!
//! Host material implementations describe logical retained bytes, not allocator
//! RSS. Hosts supply closed immutable legacy/options/result families and actual
//! sink observations; this module does not import a V1 engine, frontend or sink.
//! Normal close is nonblocking and retains NotReady custody. Drop is a misuse
//! backstop: it cancels and joins off audio rather than detaching a live worker;
//! hosts must retain a NotReady registry instead of dropping it on their UI.
use super::{
    application::ApplicationService,
    revision::{ExpectedRevision, ProjectRevision, ProjectSnapshot},
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};
use thiserror::Error;

mod worker;
pub use worker::WorkerContext;

macro_rules! count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        #[must_use]
        pub struct $name(usize);
        impl $name {
            pub const fn new(value: usize) -> Self {
                Self(value)
            }
            pub const fn get(self) -> usize {
                self.0
            }
        }
    };
}
count!(JobBytes);
count!(JobCount);
count!(WorkCount);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct JobRegistryInstanceId([u8; 16]);
impl JobRegistryInstanceId {
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}
macro_rules! ordinal {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        #[must_use]
        pub struct $name(u64);
        impl $name {
            pub const fn as_u64(self) -> u64 {
                self.0
            }
            fn next(self) -> Option<Self> {
                self.0.checked_add(1).map(Self)
            }
        }
    };
}
ordinal!(JobOrdinal);
ordinal!(ResolutionOrdinal);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct JobId {
    registry: JobRegistryInstanceId,
    ordinal: JobOrdinal,
}
impl JobId {
    pub const fn ordinal(self) -> JobOrdinal {
        self.ordinal
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyCaptureId(JobId);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputIdentity {
    Canonical(ProjectRevision),
    Legacy(LegacyCaptureId),
}
pub enum JobCapture<L> {
    Canonical(ProjectSnapshot),
    Legacy(L),
}
/// Trusted host implementation: include all retained variable-sized payloads.
pub trait JobMaterial: Send + Sync + 'static {
    fn retained_bytes(&self) -> Result<JobBytes, JobError>;
}
impl JobMaterial for () {
    fn retained_bytes(&self) -> Result<JobBytes, JobError> {
        Ok(JobBytes::new(0))
    }
}
#[derive(Debug, Clone, Copy)]
pub struct JobLimits {
    pub records: JobCount,
    pub queued: JobCount,
    pub workers: JobCount,
    pub captured_bytes: JobBytes,
    pub result_bytes: JobBytes,
    pub items_per_job: WorkCount,
    pub frames_per_job: WorkCount,
    pub artifacts_per_job: JobCount,
    pub path_bytes: JobBytes,
}
#[derive(Debug, Clone)]
pub struct JobRequest<O> {
    pub options: O,
    pub result_reservation: JobBytes,
    pub items: WorkCount,
    pub frames: WorkCount,
    pub outputs: Vec<PathBuf>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Discarding,
    Publishing,
    Succeeded,
    Failed,
    Cancelled,
}
impl JobState {
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkUnit {
    Items,
    Frames,
    Bytes,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStage {
    Preparation,
    Rendering,
    Analysis,
    Conversion,
    Finalization,
    Publication,
    Cleanup,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobProgress {
    pub stage: JobStage,
    pub unit: WorkUnit,
    pub completed: WorkCount,
    pub total: Option<WorkCount>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcome {
    Requested,
    TooLate,
    AlreadyTerminal,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    KnownPresent,
    KnownAbsent,
    PresenceUnknown,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemporaryOutcome {
    Owned,
    NotCreated,
    Removed,
    CleanupFailed(String),
    CreationUnknown(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemporaryFact {
    pub path: PathBuf,
    pub outcome: TemporaryOutcome,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublicationOutcome {
    Prepared,
    InFlight,
    Published,
    Failed(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublicationDurability {
    InFlight,
    Synced,
    Failed(String),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct OutputDigest([u8; 32]);
impl OutputDigest {
    pub const fn from_sha256(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationFact {
    pub path: PathBuf,
    pub outcome: PublicationOutcome,
    pub prepared_digest: Option<OutputDigest>,
    pub prepared_bytes: Option<JobBytes>,
    pub durability: Option<PublicationDurability>,
}
impl PublicationFact {
    pub fn has_unknown_outcome(&self) -> bool {
        self.outcome == PublicationOutcome::InFlight
            || self.durability == Some(PublicationDurability::InFlight)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct CustodyOwner(String);
impl CustodyOwner {
    pub fn try_new(value: String) -> Result<Self, JobError> {
        if value.is_empty() || value.len() > 512 {
            Err(JobError::Limit("custody owner label"))
        } else {
            Ok(Self(value))
        }
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustodyDisposition {
    Removed,
    Transferred {
        owner: CustodyOwner,
        presence: Presence,
        acknowledged_outcome: TemporaryOutcome,
    },
    Abandoned {
        presence: Presence,
        acknowledged_outcome: TemporaryOutcome,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    pub temporary: PathBuf,
    pub disposition: CustodyDisposition,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ResultToken {
    job: JobId,
    resolution: ResolutionOrdinal,
}
impl ResultToken {
    pub const fn job(self) -> JobId {
        self.job
    }
    pub const fn resolution(self) -> ResolutionOrdinal {
        self.resolution
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobDiagnosticCode {
    WorkerFailure,
    WorkerPanic,
    SpawnFailure,
    ResourceLimit,
    Io,
    OwnershipFailure,
    IncompletePublication,
    Cancellation,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobDiagnostic {
    pub code: JobDiagnosticCode,
    pub stage: Option<JobStage>,
    pub message: String,
}
#[derive(Debug, Clone)]
pub struct JobObservation {
    pub id: JobId,
    pub input: InputIdentity,
    pub state: JobState,
    pub cancel_requested: bool,
    pub progress: Option<JobProgress>,
    pub diagnostics: Vec<JobDiagnostic>,
    pub temporaries: Vec<TemporaryFact>,
    pub publications: Vec<PublicationFact>,
    pub resolutions: Vec<Resolution>,
    pub token: Option<ResultToken>,
    pub joined: bool,
    pub publication_unknown_acknowledged: bool,
}
pub struct CapturedJob<L, O> {
    pub input: Arc<JobCapture<L>>,
    pub options: Arc<O>,
}
pub struct RetainedResult<R> {
    pub observation: JobObservation,
    pub payload: Option<Arc<R>>,
}
pub enum CloseResult {
    Ready,
    NotReady(Vec<JobObservation>),
}
#[derive(Debug, Error)]
pub enum JobError {
    #[error("job service resource limit: {0}")]
    Limit(&'static str),
    #[error("job belongs to another registry or has never been admitted")]
    Foreign,
    #[error("job has already been released")]
    AlreadyReleased,
    #[error("job capture precondition is stale or foreign")]
    Revision,
    #[error("job service is closing")]
    Closing,
    #[error("job record lock is poisoned")]
    Poisoned,
    #[error("job operation is invalid in its current state")]
    State,
    #[error("job cancellation requested")]
    Cancelled,
    #[error("job result/custody is not resolved or worker is not joined")]
    NotReady,
    #[error("job result acknowledgement is stale")]
    StaleAcknowledgement,
    #[error("job I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("supervised job worker panicked")]
    WorkerPanic,
    #[error("job preparation: {0}")]
    Preparation(String),
    #[error("job {stage:?}: {message}")]
    Execution { stage: JobStage, message: String },
}
/// Function pointer prevents uncharged captures hidden in queued closures.
pub type JobWorker<L, O, R> = fn(WorkerContext<L, O, R>) -> Result<R, JobError>;
type Task<L, O, R> = JobWorker<L, O, R>;
struct Record<L, O, R> {
    observation: JobObservation,
    capture: Arc<JobCapture<L>>,
    options: Arc<O>,
    result: Option<Arc<R>>,
    capture_bytes: JobBytes,
    result_bytes: JobBytes,
    payload_limit: JobBytes,
    items: WorkCount,
    frames: WorkCount,
    outputs: Vec<PathBuf>,
    directories: Vec<PathBuf>,
    artifact_limit: JobCount,
    path_limit: JobBytes,
    prepared: bool,
    pending_terminal: Option<JobState>,
    resolution: ResolutionOrdinal,
}
struct Entry<L, O, R> {
    record: Arc<Mutex<Record<L, O, R>>>,
    task: Option<Task<L, O, R>>,
    worker: Option<JoinHandle<()>>,
}
#[must_use]
pub struct JobRegistry<L: JobMaterial, O: JobMaterial, R: JobMaterial> {
    identity: JobRegistryInstanceId,
    next: Option<JobOrdinal>,
    limits: JobLimits,
    closing: bool,
    captured: JobBytes,
    results: JobBytes,
    entries: BTreeMap<JobId, Entry<L, O, R>>,
}
impl<L: JobMaterial, O: JobMaterial, R: JobMaterial> JobRegistry<L, O, R> {
    /// The serialized host owns the single registry. `excluded` includes retained
    /// registry identities; construction never creates a worker.
    pub fn new(limits: JobLimits, excluded: &[JobRegistryInstanceId]) -> Result<Self, JobError> {
        Self::new_with(limits, excluded, getrandom::fill)
    }
    /// Trusted entropy injection for deterministic host controls.
    pub fn new_with(
        limits: JobLimits,
        excluded: &[JobRegistryInstanceId],
        mut fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<Self, JobError> {
        if limits.records.get() == 0 || limits.workers.get() == 0 {
            return Err(JobError::Limit("zero records/workers"));
        }
        for _ in 0..8 {
            let mut identity = [0; 16];
            fill(&mut identity).map_err(|e| JobError::Preparation(e.to_string()))?;
            let identity = JobRegistryInstanceId(identity);
            if !excluded.contains(&identity) {
                return Ok(Self {
                    identity,
                    next: None,
                    limits,
                    closing: false,
                    captured: JobBytes::new(0),
                    results: JobBytes::new(0),
                    entries: BTreeMap::new(),
                });
            }
        }
        Err(JobError::Limit("registry identity attempts"))
    }
    pub const fn instance_id(&self) -> JobRegistryInstanceId {
        self.identity
    }
    /// Whether normal shutdown (`close`) has been initiated on this registry.
    pub const fn is_closing(&self) -> bool {
        self.closing
    }
    /// Number of retained job records currently owned by this registry (non-blocking,
    /// independent of per-record locks).
    pub fn retained_count(&self) -> usize {
        self.entries.len()
    }
    pub fn admit_canonical<P>(
        &mut self,
        service: &ApplicationService<P>,
        expected: ExpectedRevision,
        request: JobRequest<O>,
        task: JobWorker<L, O, R>,
    ) -> Result<JobId, JobError> {
        let snapshot = service.read().snapshot().clone();
        if snapshot.revision().expected() != expected {
            return Err(JobError::Revision);
        }
        let bytes = JobBytes::new(capture_bytes(&snapshot)?);
        self.admit(JobCapture::Canonical(snapshot), bytes, request, task)
    }
    /// Caller has already validated/copied the entire immutable V1 closure.
    pub fn admit_legacy(
        &mut self,
        input: L,
        request: JobRequest<O>,
        task: JobWorker<L, O, R>,
    ) -> Result<JobId, JobError> {
        let bytes = input.retained_bytes()?;
        self.admit(JobCapture::Legacy(input), bytes, request, task)
    }
    fn admit(
        &mut self,
        capture: JobCapture<L>,
        bytes: JobBytes,
        request: JobRequest<O>,
        task: Task<L, O, R>,
    ) -> Result<JobId, JobError> {
        if self.closing {
            return Err(JobError::Closing);
        }
        let queued = self.entries.values().filter(|e| e.task.is_some()).count();
        if self.entries.len() >= self.limits.records.get() || queued >= self.limits.queued.get() {
            return Err(JobError::Limit("records/queue"));
        }
        if request.items > self.limits.items_per_job || request.frames > self.limits.frames_per_job
        {
            return Err(JobError::Limit("aggregate work"));
        }
        if request.outputs.len() > self.limits.artifacts_per_job.get() {
            return Err(JobError::Limit("outputs"));
        }
        let bytes = bytes
            .get()
            .checked_add(request.options.retained_bytes()?.get())
            .ok_or(JobError::Limit("capture bytes"))?;
        let captured = self
            .captured
            .get()
            .checked_add(bytes)
            .filter(|v| *v <= self.limits.captured_bytes.get())
            .ok_or(JobError::Limit("capture bytes"))?;
        let custody_bytes = self
            .limits
            .artifacts_per_job
            .get()
            .checked_mul(
                self.limits
                    .path_bytes
                    .get()
                    .checked_mul(16)
                    .and_then(|v| v.checked_add(2048))
                    .ok_or(JobError::Limit("custody bytes"))?,
            )
            .and_then(|v| v.checked_add(4096))
            .ok_or(JobError::Limit("custody bytes"))?;
        let result_bytes = request
            .result_reservation
            .get()
            .checked_add(custody_bytes)
            .ok_or(JobError::Limit("result bytes"))?;
        let results = self
            .results
            .get()
            .checked_add(result_bytes)
            .filter(|v| *v <= self.limits.result_bytes.get())
            .ok_or(JobError::Limit("result bytes"))?;
        let mut directories = Vec::new();
        let mut outputs = Vec::new();
        for output in request.outputs {
            if output.as_os_str().len() > self.limits.path_bytes.get() {
                return Err(JobError::Limit("path bytes"));
            }
            let parent = output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."));
            let parent = std::fs::canonicalize(parent)?;
            let name = output.file_name().ok_or(JobError::State)?;
            let target = parent.join(name);
            if outputs.contains(&target) {
                return Err(JobError::State);
            }
            outputs.push(target);
            if !directories.contains(&parent) {
                directories.push(parent);
            }
        }
        // Selected conservative fallback: all output-producing jobs conflict,
        // including aliases. A platform-specific finer key is not asserted here.
        if !outputs.is_empty()
            && self
                .entries
                .values()
                .any(|e| e.record.lock().map_or(true, |r| !r.outputs.is_empty()))
        {
            return Err(JobError::Limit("global destination lease"));
        }
        let ordinal = self
            .next
            .map_or(Some(JobOrdinal(1)), JobOrdinal::next)
            .ok_or(JobError::Limit("job ordinal"))?;
        let id = JobId {
            registry: self.identity,
            ordinal,
        };
        let input = match &capture {
            JobCapture::Canonical(s) => InputIdentity::Canonical(s.revision()),
            JobCapture::Legacy(_) => InputIdentity::Legacy(LegacyCaptureId(id)),
        };
        let observation = JobObservation {
            id,
            input,
            state: JobState::Queued,
            cancel_requested: false,
            progress: None,
            diagnostics: Vec::new(),
            temporaries: Vec::new(),
            publications: Vec::new(),
            resolutions: Vec::new(),
            token: None,
            joined: false,
            publication_unknown_acknowledged: false,
        };
        let record = Record {
            observation,
            capture: Arc::new(capture),
            options: Arc::new(request.options),
            result: None,
            capture_bytes: JobBytes::new(bytes),
            result_bytes: JobBytes::new(result_bytes),
            payload_limit: request.result_reservation,
            items: request.items,
            frames: request.frames,
            outputs,
            directories,
            artifact_limit: self.limits.artifacts_per_job,
            path_limit: self.limits.path_bytes,
            prepared: false,
            pending_terminal: None,
            resolution: ResolutionOrdinal(0),
        };
        self.entries.insert(
            id,
            Entry {
                record: Arc::new(Mutex::new(record)),
                task: Some(task),
                worker: None,
            },
        );
        self.next = Some(ordinal);
        self.captured = JobBytes::new(captured);
        self.results = JobBytes::new(results);
        Ok(id)
    }
    fn entry(&self, id: JobId) -> Result<&Entry<L, O, R>, JobError> {
        if id.registry != self.identity
            || id.ordinal.as_u64() == 0
            || self.next.is_none_or(|last| id.ordinal > last)
        {
            return Err(JobError::Foreign);
        }
        self.entries.get(&id).ok_or(JobError::AlreadyReleased)
    }
    pub fn captured(&self, id: JobId) -> Result<CapturedJob<L, O>, JobError> {
        let r = self
            .entry(id)?
            .record
            .lock()
            .map_err(|_| JobError::Poisoned)?;
        Ok(CapturedJob {
            input: Arc::clone(&r.capture),
            options: Arc::clone(&r.options),
        })
    }
    pub fn outputs(&self, id: JobId) -> Result<Vec<PathBuf>, JobError> {
        Ok(self
            .entry(id)?
            .record
            .lock()
            .map_err(|_| JobError::Poisoned)?
            .outputs
            .clone())
    }
    pub fn status(&self, id: JobId) -> Result<JobObservation, JobError> {
        Ok(self
            .entry(id)?
            .record
            .lock()
            .map_err(|_| JobError::Poisoned)?
            .observation
            .clone())
    }
    pub fn list(&self) -> Result<Vec<JobObservation>, JobError> {
        self.entries.keys().map(|id| self.status(*id)).collect()
    }
    pub fn result(&self, id: JobId) -> Result<RetainedResult<R>, JobError> {
        let record = self
            .entry(id)?
            .record
            .lock()
            .map_err(|_| JobError::Poisoned)?;
        if !record.observation.state.is_terminal() {
            return Err(JobError::NotReady);
        }
        Ok(RetainedResult {
            observation: record.observation.clone(),
            payload: record.result.clone(),
        })
    }
    pub fn cancel(&mut self, id: JobId) -> Result<CancelOutcome, JobError> {
        let entry = self.entries.get_mut(&id).ok_or_else(|| {
            if id.registry != self.identity || self.next.is_none_or(|last| id.ordinal > last) {
                JobError::Foreign
            } else {
                JobError::AlreadyReleased
            }
        })?;
        let mut r = entry.record.lock().map_err(|_| JobError::Poisoned)?;
        if r.observation.state == JobState::Publishing {
            return Ok(CancelOutcome::TooLate);
        }
        if r.observation.state.is_terminal() {
            return Ok(CancelOutcome::AlreadyTerminal);
        }
        // The supervised worker has fixed its outcome and released its source
        // work. Join may still be pending, but cancellation can no longer change
        // the payload classification or run its destructor on the host thread.
        if r.pending_terminal.is_some() {
            return Ok(CancelOutcome::TooLate);
        }
        r.observation.cancel_requested = true;
        if entry.task.take().is_some() {
            r.observation.state = JobState::Cancelled;
            r.observation.joined = true;
            terminal_token(&mut r);
        }
        Ok(CancelOutcome::Requested)
    }
    /// Spawn at most the admitted worker limit. Pending work remains owned here.
    pub fn dispatch(&mut self) -> Result<(), JobError> {
        self.dispatch_with(|run| {
            std::thread::Builder::new()
                .name("project-job".into())
                .spawn(run)
        })
    }
    fn dispatch_with(
        &mut self,
        mut spawn: impl FnMut(Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>>,
    ) -> Result<(), JobError> {
        self.poll()?;
        if self.closing {
            return Err(JobError::Closing);
        }
        let mut active = self.entries.values().filter(|e| e.worker.is_some()).count();
        for entry in self.entries.values_mut() {
            if active >= self.limits.workers.get() {
                break;
            }
            let Some(task) = entry.task.take() else {
                continue;
            };
            let record = Arc::clone(&entry.record);
            {
                record
                    .lock()
                    .map_err(|_| JobError::Poisoned)?
                    .observation
                    .state = JobState::Running;
            }
            let context = WorkerContext {
                record: Arc::clone(&record),
            };
            match spawn(Box::new(move || worker::run(context, task))) {
                Ok(handle) => {
                    entry.worker = Some(handle);
                    active += 1;
                }
                Err(error) => {
                    let mut r = record.lock().map_err(|_| JobError::Poisoned)?;
                    r.observation.state = JobState::Failed;
                    r.observation.joined = true;
                    push_diagnostic(
                        &mut r,
                        JobDiagnosticCode::SpawnFailure,
                        &format!("worker spawn failed: {error}"),
                    );
                    terminal_token(&mut r);
                }
            }
        }
        Ok(())
    }
    /// Never join an unobserved-running thread. All result/lease custody remains.
    pub fn poll(&mut self) -> Result<(), JobError> {
        for entry in self.entries.values_mut() {
            if entry.worker.as_ref().is_some_and(JoinHandle::is_finished) {
                let Some(handle) = entry.worker.take() else {
                    continue;
                };
                let outcome = handle.join();
                let mut poisoned = false;
                let mut r = match entry.record.lock() {
                    Ok(r) => r,
                    Err(error) => {
                        poisoned = true;
                        let mut r = error.into_inner();
                        if r.observation.state == JobState::Publishing {
                            for fact in &mut r.observation.publications {
                                if fact.outcome != PublicationOutcome::Published {
                                    fact.outcome = PublicationOutcome::InFlight;
                                }
                            }
                        }
                        push_diagnostic(
                            &mut r,
                            JobDiagnosticCode::OwnershipFailure,
                            "joined worker left a poisoned record; publication requires explicit resolution",
                        );
                        r
                    }
                };
                r.observation.joined = true;
                let state = if outcome.is_err() || poisoned {
                    JobState::Failed
                } else {
                    r.pending_terminal.take().unwrap_or(JobState::Failed)
                };
                if outcome.is_err() {
                    push_diagnostic(
                        &mut r,
                        JobDiagnosticCode::WorkerPanic,
                        "supervisor observed worker failure",
                    );
                }
                // This cold owner publishes the only terminal result *after*
                // actual join, including failure of a host result destructor.
                r.observation.state = state;
                terminal_token(&mut r);
                drop(r);
                if poisoned {
                    entry.record.clear_poison();
                }
            }
        }
        Ok(())
    }
    pub fn close(&mut self) -> Result<CloseResult, JobError> {
        self.closing = true;
        let ids: Vec<_> = self.entries.keys().copied().collect();
        for id in ids {
            self.cancel(id)?;
        }
        self.poll()?;
        if self.entries.is_empty() {
            Ok(CloseResult::Ready)
        } else {
            Ok(CloseResult::NotReady(self.list()?))
        }
    }
    /// Append exact owner disposition after the worker has really been joined.
    pub fn resolve(
        &mut self,
        token: ResultToken,
        resolutions: Vec<Resolution>,
        acknowledge_unknown_publication: bool,
    ) -> Result<ResultToken, JobError> {
        let record = Arc::clone(&self.entry(token.job)?.record);
        let (observation, artifact_limit, path_limit) = {
            let r = record.lock().map_err(|_| JobError::Poisoned)?;
            if r.observation.token != Some(token) {
                return Err(JobError::StaleAcknowledgement);
            }
            if !r.observation.joined {
                return Err(JobError::NotReady);
            }
            (r.observation.clone(), r.artifact_limit, r.path_limit)
        };
        if observation
            .resolutions
            .len()
            .checked_add(resolutions.len())
            .is_none_or(|n| n > artifact_limit.get())
        {
            return Err(JobError::Limit("resolutions"));
        }
        let mut paths = std::collections::BTreeSet::new();
        for fact in &resolutions {
            if !paths.insert(&fact.temporary)
                || observation
                    .resolutions
                    .iter()
                    .any(|v| v.temporary == fact.temporary)
            {
                return Err(JobError::State);
            }
            let temp = observation
                .temporaries
                .iter()
                .find(|t| t.path == fact.temporary)
                .ok_or(JobError::State)?;
            let presence = match &fact.disposition {
                CustodyDisposition::Removed => Some(Presence::KnownAbsent),
                CustodyDisposition::Transferred {
                    owner,
                    presence,
                    acknowledged_outcome,
                } => {
                    if owner.as_str().is_empty()
                        || owner.as_str().len() > path_limit.get()
                        || *acknowledged_outcome != temp.outcome
                    {
                        return Err(JobError::State);
                    }
                    Some(*presence)
                }
                CustodyDisposition::Abandoned {
                    presence,
                    acknowledged_outcome,
                } => {
                    if *acknowledged_outcome != temp.outcome {
                        return Err(JobError::State);
                    }
                    Some(*presence)
                }
            };
            // The worker is already joined; perform inspection outside its
            // cold record lock, then compare the exact token again before append.
            if matches!(
                presence,
                Some(Presence::KnownAbsent | Presence::KnownPresent)
            ) {
                let exists = match std::fs::symlink_metadata(&fact.temporary) {
                    Ok(_) => true,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
                    Err(error) => return Err(error.into()),
                };
                match (presence, exists) {
                    (Some(Presence::KnownAbsent), true) => return Err(JobError::NotReady),
                    (Some(Presence::KnownPresent), false) => return Err(JobError::State),
                    _ => {}
                }
            }
        }
        let mut r = record.lock().map_err(|_| JobError::Poisoned)?;
        if r.observation.token != Some(token) {
            return Err(JobError::StaleAcknowledgement);
        }
        let has_unknown = r
            .observation
            .publications
            .iter()
            .any(PublicationFact::has_unknown_outcome);
        if acknowledge_unknown_publication && !has_unknown {
            return Err(JobError::State);
        }
        if resolutions.is_empty()
            && (!acknowledge_unknown_publication || r.observation.publication_unknown_acknowledged)
        {
            return Ok(token);
        }
        r.resolution = r
            .resolution
            .next()
            .ok_or(JobError::Limit("resolution ordinal"))?;
        r.observation.resolutions.extend(resolutions);
        r.observation.publication_unknown_acknowledged |= acknowledge_unknown_publication;
        terminal_token(&mut r);
        Ok(ResultToken {
            job: token.job,
            resolution: r.resolution,
        })
    }
    /// Presenting the exact token explicitly acknowledges the immutable terminal
    /// result and latest resolution, then releases that resolved record atomically.
    pub fn forget(&mut self, token: ResultToken) -> Result<(), JobError> {
        {
            let mut r = self
                .entry(token.job)?
                .record
                .lock()
                .map_err(|_| JobError::Poisoned)?;
            if r.observation.token != Some(token) {
                return Err(JobError::StaleAcknowledgement);
            }
            if !r.observation.joined || !r.observation.state.is_terminal() {
                return Err(JobError::NotReady);
            }
            // Exported payload/capture handles are custody too. Keep the row
            // and its byte charges until all such readers have released them.
            // get_mut atomically excludes both strong and weak readers. Separate
            // count loads would race a weak upgrade on another host thread.
            if Arc::get_mut(&mut r.capture).is_none()
                || Arc::get_mut(&mut r.options).is_none()
                || r.result
                    .as_mut()
                    .is_some_and(|value| Arc::get_mut(value).is_none())
            {
                return Err(JobError::NotReady);
            }
            let unresolved = r.observation.temporaries.iter().any(|t| {
                !matches!(
                    t.outcome,
                    TemporaryOutcome::Removed | TemporaryOutcome::NotCreated
                ) && !r
                    .observation
                    .resolutions
                    .iter()
                    .any(|v| v.temporary == t.path)
            });
            let unknown = r
                .observation
                .publications
                .iter()
                .any(PublicationFact::has_unknown_outcome);
            if unresolved || (unknown && !r.observation.publication_unknown_acknowledged) {
                return Err(JobError::NotReady);
            }
        }
        let entry = self
            .entries
            .remove(&token.job)
            .ok_or(JobError::AlreadyReleased)?;
        let r = entry.record.lock().map_err(|_| JobError::Poisoned)?;
        self.captured = JobBytes::new(
            self.captured
                .get()
                .checked_sub(r.capture_bytes.get())
                .ok_or(JobError::State)?,
        );
        self.results = JobBytes::new(
            self.results
                .get()
                .checked_sub(r.result_bytes.get())
                .ok_or(JobError::State)?,
        );
        Ok(())
    }
}
fn terminal_token<L, O, R>(r: &mut Record<L, O, R>) {
    r.observation.token = Some(ResultToken {
        job: r.observation.id,
        resolution: r.resolution,
    });
}
fn capture_bytes(snapshot: &ProjectSnapshot) -> Result<usize, JobError> {
    struct Counter(usize);
    impl std::io::Write for Counter {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_add(b.len())
                .ok_or_else(|| std::io::Error::other("capture byte overflow"))?;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter(0);
    serde_json::to_writer(&mut counter, snapshot.document())
        .map_err(|e| JobError::Preparation(e.to_string()))?;
    for asset in snapshot.assets().iter() {
        counter.0 = counter
            .0
            .checked_add(asset.bytes().len())
            .ok_or(JobError::Limit("capture bytes"))?;
    }
    Ok(counter.0)
}
impl<L: JobMaterial, O: JobMaterial, R: JobMaterial> Drop for JobRegistry<L, O, R> {
    fn drop(&mut self) {
        // Fail closed on host misuse: dropping a NotReady owner must not detach
        // its worker. Normal host shutdown must use close/poll/resolve/forget.
        for entry in self.entries.values_mut() {
            if let Ok(mut r) = entry.record.lock() {
                r.observation.cancel_requested = true;
            }
            if let Some(handle) = entry.worker.take()
                && handle.join().is_err()
            {
                eprintln!("project job supervisor failed during owner drop");
            }
        }
    }
}

fn bounded_message(value: &str) -> String {
    if value.len() <= 512 {
        return value.to_owned();
    }
    let mut end = 480;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} [message truncated]", &value[..end])
}
fn push_diagnostic<L, O, R>(r: &mut Record<L, O, R>, code: JobDiagnosticCode, message: &str) {
    // At most the worker outcome plus its supervisor join outcome; per-artifact
    // failures remain in the bounded custody/publication journal.
    r.observation.diagnostics.push(JobDiagnostic {
        code,
        stage: r
            .observation
            .progress
            .as_ref()
            .map(|progress| progress.stage),
        message: bounded_message(message),
    });
}
fn push_worker_error<L, O, R>(r: &mut Record<L, O, R>, error: &JobError) {
    let stage = match error {
        JobError::Execution { stage, .. } => Some(*stage),
        _ => r
            .observation
            .progress
            .as_ref()
            .map(|progress| progress.stage),
    };
    r.observation.diagnostics.push(JobDiagnostic {
        code: error_code(error),
        stage,
        message: bounded_message(&error.to_string()),
    });
}
fn error_code(error: &JobError) -> JobDiagnosticCode {
    match error {
        JobError::Limit(_) => JobDiagnosticCode::ResourceLimit,
        JobError::Io(_) => JobDiagnosticCode::Io,
        JobError::Poisoned => JobDiagnosticCode::OwnershipFailure,
        JobError::WorkerPanic => JobDiagnosticCode::WorkerPanic,
        JobError::Cancelled => JobDiagnosticCode::Cancellation,
        _ => JobDiagnosticCode::WorkerFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn work(_: WorkerContext<(), (), ()>) -> Result<(), JobError> {
        Ok(())
    }
    fn request() -> JobRequest<()> {
        JobRequest {
            options: (),
            result_reservation: JobBytes::new(1),
            items: WorkCount::new(0),
            frames: WorkCount::new(0),
            outputs: Vec::new(),
        }
    }
    #[test]
    fn cancellation_after_worker_outcome_is_fixed_is_too_late_before_join() {
        let limits = JobLimits {
            records: JobCount::new(1),
            queued: JobCount::new(1),
            workers: JobCount::new(1),
            captured_bytes: JobBytes::new(1024),
            result_bytes: JobBytes::new(1_000_000),
            items_per_job: WorkCount::new(0),
            frames_per_job: WorkCount::new(0),
            artifacts_per_job: JobCount::new(0),
            path_bytes: JobBytes::new(64),
        };
        let mut registry = JobRegistry::<(), (), ()>::new(limits, &[]).unwrap();
        let id = registry.admit_legacy((), request(), work).unwrap();
        registry.dispatch().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !registry
            .entry(id)
            .unwrap()
            .worker
            .as_ref()
            .unwrap()
            .is_finished()
        {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(!registry.status(id).unwrap().state.is_terminal());
        assert_eq!(registry.cancel(id).unwrap(), CancelOutcome::TooLate);
        registry.poll().unwrap();
        let result = registry.result(id).unwrap();
        assert_eq!(result.observation.state, JobState::Succeeded);
        assert!(result.payload.is_some());
        let token = result.observation.token.unwrap();
        drop(result);
        registry.forget(token).unwrap();
    }
    #[test]
    fn failed_spawn_retains_terminal_result_and_releases_worker_permit_for_healthy_retry() {
        let limits = JobLimits {
            records: JobCount::new(1),
            queued: JobCount::new(1),
            workers: JobCount::new(1),
            captured_bytes: JobBytes::new(1024),
            result_bytes: JobBytes::new(1_000_000),
            items_per_job: WorkCount::new(0),
            frames_per_job: WorkCount::new(0),
            artifacts_per_job: JobCount::new(0),
            path_bytes: JobBytes::new(64),
        };
        let mut registry = JobRegistry::<(), (), ()>::new(limits, &[]).unwrap();
        let failed = registry.admit_legacy((), request(), work).unwrap();
        registry
            .dispatch_with(|_| Err(std::io::Error::other("injected spawn refusal")))
            .unwrap();
        let observation = registry.status(failed).unwrap();
        assert_eq!(observation.state, JobState::Failed);
        assert!(observation.joined);
        assert_eq!(
            observation.diagnostics[0].code,
            JobDiagnosticCode::SpawnFailure
        );
        registry.forget(observation.token.unwrap()).unwrap();
        let next = registry.admit_legacy((), request(), work).unwrap();
        registry.dispatch().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            registry.poll().unwrap();
            if registry.status(next).unwrap().joined {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let observation = registry.status(next).unwrap();
        assert_eq!(observation.state, JobState::Succeeded);
        registry.forget(observation.token.unwrap()).unwrap();
    }

    struct DropResult {
        panic_on_drop: bool,
    }
    impl JobMaterial for DropResult {
        fn retained_bytes(&self) -> Result<JobBytes, JobError> {
            Ok(JobBytes::new(1))
        }
    }
    impl Drop for DropResult {
        fn drop(&mut self) {
            assert!(!self.panic_on_drop, "actual host payload destructor panic");
        }
    }
    fn late_destructor(ctx: WorkerContext<(), (), DropResult>) -> Result<DropResult, JobError> {
        ctx.retain_failure_result(DropResult {
            panic_on_drop: false,
        })?;
        Ok(DropResult {
            panic_on_drop: true,
        })
    }
    #[test]
    fn only_actual_join_publishes_terminal_including_late_host_destructor_panic() {
        let limits = JobLimits {
            records: JobCount::new(1),
            queued: JobCount::new(1),
            workers: JobCount::new(1),
            captured_bytes: JobBytes::new(1024),
            result_bytes: JobBytes::new(1_000_000),
            items_per_job: WorkCount::new(0),
            frames_per_job: WorkCount::new(0),
            artifacts_per_job: JobCount::new(0),
            path_bytes: JobBytes::new(64),
        };
        let mut registry = JobRegistry::<(), (), DropResult>::new(limits, &[]).unwrap();
        let id = registry
            .admit_legacy((), request(), late_destructor)
            .unwrap();
        registry.dispatch().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if registry
                .entry(id)
                .unwrap()
                .worker
                .as_ref()
                .unwrap()
                .is_finished()
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(!registry.status(id).unwrap().state.is_terminal());
        assert!(registry.status(id).unwrap().token.is_none());
        assert!(matches!(registry.result(id), Err(JobError::NotReady)));
        registry.poll().unwrap();
        let result = registry.status(id).unwrap();
        assert_eq!(result.state, JobState::Failed);
        assert!(result.joined);
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.code == JobDiagnosticCode::WorkerPanic)
        );
        registry.poll().unwrap();
        assert_eq!(registry.status(id).unwrap().diagnostics, result.diagnostics);
        registry.forget(result.token.unwrap()).unwrap();
    }
}
