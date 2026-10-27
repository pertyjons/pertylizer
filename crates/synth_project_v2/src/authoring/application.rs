//! Serialized application service joining canonical commitment to separately
//! acknowledged runtime preparation. Host methods remain cold and trusted.
use super::{
    compilation::{
        ActivationRequest, ActivationToken, CompilationCompletion, CompilationCoordinator,
        CompilationTicket, CoordinatorError, RuntimeDiagnostics, RuntimeObservation,
        RuntimeSessionId,
    },
    operations::{
        ApplicationCore, AtomicEdit, CommittedChange, OperationAdmissionError, OperationEffect,
        OperationResult,
    },
    revision::{ExpectedRevision, ProjectSnapshot},
};

/// An atomic document outcome plus separately observed runtime state/failure.
/// A failed compile notification never rewrites an actual Complete effect.
#[derive(Debug)]
#[must_use]
pub struct ApplicationOperationResult {
    operation: OperationResult,
    runtime: RuntimeObservation,
    scheduling_failure: Option<CoordinatorError>,
}
impl ApplicationOperationResult {
    pub fn operation(&self) -> &OperationResult {
        &self.operation
    }
    pub fn runtime(&self) -> &RuntimeObservation {
        &self.runtime
    }
    pub fn scheduling_failure(&self) -> Option<&CoordinatorError> {
        self.scheduling_failure.as_ref()
    }
    pub fn into_parts(
        self,
    ) -> (
        OperationResult,
        RuntimeObservation,
        Option<CoordinatorError>,
    ) {
        (self.operation, self.runtime, self.scheduling_failure)
    }
}
#[derive(Debug, Clone)]
#[must_use]
pub struct ApplicationRead {
    snapshot: ProjectSnapshot,
    runtime: RuntimeObservation,
}
impl ApplicationRead {
    pub fn snapshot(&self) -> &ProjectSnapshot {
        &self.snapshot
    }
    pub fn runtime(&self) -> &RuntimeObservation {
        &self.runtime
    }
}

/// One owner serializes frontend mutations and cold host observations. Neither
/// mutable candidate publication nor a mutable revision owner escapes it.
#[must_use]
pub struct ApplicationService<P> {
    core: ApplicationCore,
    compilation: CompilationCoordinator<P>,
}
impl<P> ApplicationService<P> {
    pub fn new(core: ApplicationCore) -> Self {
        let compilation = CompilationCoordinator::new(core.snapshot());
        Self { core, compilation }
    }
    pub fn read(&self) -> ApplicationRead {
        ApplicationRead {
            snapshot: self.core.snapshot(),
            runtime: self.compilation.observation(),
        }
    }
    pub fn history(&self) -> &[CommittedChange] {
        self.core.history()
    }
    pub fn execute(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<ApplicationOperationResult, OperationAdmissionError> {
        let operation = self.core.execute(expected, edit)?;
        let scheduling_failure = if operation.effect() == OperationEffect::Complete {
            self.compilation
                .request(self.core.snapshot(), operation.compile_impact())
                .err()
        } else {
            None
        };
        Ok(ApplicationOperationResult {
            operation,
            runtime: self.compilation.observation(),
            scheduling_failure,
        })
    }
    pub fn begin_compilation(&mut self) -> Result<Option<CompilationTicket>, CoordinatorError> {
        self.compilation.begin_compilation()
    }
    pub fn finish_compilation(
        &mut self,
        ticket: CompilationTicket,
        outcome: Result<P, RuntimeDiagnostics>,
    ) -> Result<CompilationCompletion<P>, CoordinatorError> {
        self.compilation.finish_compilation(ticket, outcome)
    }
    pub fn take_activation(&mut self) -> Result<Option<ActivationRequest<P>>, CoordinatorError> {
        self.compilation.take_activation()
    }
    pub fn confirm_activation(&mut self, token: ActivationToken) -> Result<(), CoordinatorError> {
        self.compilation.confirm_activation(token)
    }
    pub fn refuse_activation(
        &mut self,
        token: ActivationToken,
        diagnostics: RuntimeDiagnostics,
    ) -> Result<(), CoordinatorError> {
        self.compilation.refuse_activation(token, diagnostics)
    }
    pub fn observe_session_ended(&mut self) -> Result<(), CoordinatorError> {
        self.compilation.observe_session_ended()
    }
    pub fn begin_session(&mut self) -> Result<RuntimeSessionId, CoordinatorError> {
        self.compilation.begin_session()
    }
}
