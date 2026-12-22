//! Candidates from the compiler thread and its shutdown.
use super::*;

pub(super) struct CompiledCandidate {
    pub(super) snapshot: ProjectSnapshot,
    pub(super) outcome: Result<Box<PreparedArrangementProgram>, String>,
}

/// Ensures the scoped background compiler thread exits even if the producer unwinds.
pub(super) struct CompilerShutdown<'a> {
    pub(super) stop: &'a AtomicBool,
    pub(super) updates: &'a ArrangementUpdates,
}

impl Drop for CompilerShutdown<'_> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.updates.wake();
    }
}
