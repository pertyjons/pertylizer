//! Cold program/native storage entitlements. This ledger is not an allocation
//! inspector or native-source proof: the private host must establish every heap
//! quote before constructing its buffers. Never use these locks or drop these
//! reservations on the real-time path.
use std::{
    marker::PhantomData,
    sync::{Arc, Mutex, MutexGuard},
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct RuntimeBytes(u64);
impl RuntimeBytes {
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeProgramLimit(u8);
impl RuntimeProgramLimit {
    pub fn try_new(programs: u8) -> Result<Self, RuntimeStorageError> {
        if (1..=3).contains(&programs) {
            Ok(Self(programs))
        } else {
            Err(RuntimeStorageError::ProgramLimit)
        }
    }
    pub const fn get(self) -> u8 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeStorageLimits {
    pub bytes: RuntimeBytes,
    pub programs: RuntimeProgramLimit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeProgramStage {
    Pending,
    Live,
    Retiring,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeStorageHealth {
    Healthy,
    Poisoned,
    Inconsistent,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeDiagnosticLoanCount(usize);
impl RuntimeDiagnosticLoanCount {
    pub const fn get(self) -> usize {
        self.0
    }
}
/// Number of immutable confirmation bodies whose byte loans remain live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeConfirmationLoanCount(usize);
impl RuntimeConfirmationLoanCount {
    pub const fn get(self) -> usize {
        self.0
    }
}
/// Independently retained runtime owners, without a program-slot lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeBackingLoanCount(usize);
impl RuntimeBackingLoanCount {
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct RuntimeStorageSnapshot {
    pub charged: RuntimeBytes,
    pub diagnostics: RuntimeBytes,
    pub diagnostic_loans: RuntimeDiagnosticLoanCount,
    pub confirmations: RuntimeBytes,
    pub confirmation_loans: RuntimeConfirmationLoanCount,
    pub backing: RuntimeBytes,
    pub backing_loans: RuntimeBackingLoanCount,
    pub pending: bool,
    pub live: bool,
    pub retiring: bool,
    pub health: RuntimeStorageHealth,
}
impl RuntimeStorageSnapshot {
    pub const fn is_empty(self) -> bool {
        !self.pending
            && !self.live
            && !self.retiring
            && self.charged.0 == 0
            && self.diagnostic_loans.0 == 0
            && self.confirmation_loans.0 == 0
            && self.backing.0 == 0
            && self.backing_loans.0 == 0
            && matches!(self.health, RuntimeStorageHealth::Healthy)
    }
    /// Program and independent runtime backing ownership is gone. Diagnostic
    /// payloads and immutable confirmation observations may remain in readers
    /// and stay charged. This observes the entire ledger; a host sharing it with
    /// unrelated runtime owners must observe its own custody for local closure.
    pub const fn programs_released(self) -> bool {
        !self.pending
            && !self.live
            && !self.retiring
            && self.backing.0 == 0
            && self.backing_loans.0 == 0
            && match self.diagnostics.0.checked_add(self.confirmations.0) {
                Some(read_bytes) => self.charged.0 == read_bytes,
                None => false,
            }
            && matches!(self.health, RuntimeStorageHealth::Healthy)
    }
}
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RuntimeStorageError {
    #[error("runtime program limit must be between one and three")]
    ProgramLimit,
    #[error("runtime storage layout arithmetic overflow")]
    Overflow,
    #[error("runtime byte requirement {required:?} exceeds available {available:?}")]
    Bytes {
        required: RuntimeBytes,
        available: RuntimeBytes,
    },
    #[error("runtime program role {0:?} is still retained")]
    RoleBusy(RuntimeProgramStage),
    #[error("runtime program count limit is exhausted")]
    Programs,
    #[error("runtime storage ledger is poisoned")]
    Poisoned,
    #[error("runtime storage ledger is inconsistent")]
    Inconsistent,
    #[error("runtime reservation does not belong to the current pending program")]
    NotPending,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
struct SlotToken {
    index: usize,
    generation: u64,
}
#[derive(Debug, Clone, Copy)]
struct Slot {
    generation: u64,
    stage: Option<RuntimeProgramStage>,
    members: usize,
    bytes: u64,
}
impl Slot {
    const EMPTY: Self = Self {
        generation: 0,
        stage: None,
        members: 0,
        bytes: 0,
    };
}
struct State {
    slots: [Slot; 3],
    bytes: u64,
    diagnostic_bytes: u64,
    diagnostic_members: RuntimeDiagnosticLoanCount,
    confirmation_bytes: u64,
    confirmation_members: RuntimeConfirmationLoanCount,
    backing_bytes: u64,
    backing_members: RuntimeBackingLoanCount,
    inconsistent: bool,
}
struct Shared {
    limits: RuntimeStorageLimits,
    state: Mutex<State>,
}
impl Shared {
    fn lock(&self) -> Result<MutexGuard<'_, State>, RuntimeStorageError> {
        let state = self
            .state
            .lock()
            .map_err(|_| RuntimeStorageError::Poisoned)?;
        if state.inconsistent
            || ((state.diagnostic_members.0 == 0) != (state.diagnostic_bytes == 0))
            || ((state.confirmation_members.0 == 0) != (state.confirmation_bytes == 0))
            || ((state.backing_members.0 == 0) != (state.backing_bytes == 0))
        {
            Err(RuntimeStorageError::Inconsistent)
        } else {
            Ok(state)
        }
    }
    fn add_bytes(&self, state: &State, bytes: u64) -> Result<u64, RuntimeStorageError> {
        let total = state
            .bytes
            .checked_add(bytes)
            .ok_or(RuntimeStorageError::Overflow)?;
        if total > self.limits.bytes.0 {
            return Err(RuntimeStorageError::Bytes {
                required: RuntimeBytes(bytes),
                available: RuntimeBytes(self.limits.bytes.0 - state.bytes),
            });
        }
        Ok(total)
    }
    fn supplement(
        self: &Arc<Self>,
        token: SlotToken,
        payload: RuntimeBytes,
    ) -> Result<RuntimeMemoryReservation, RuntimeStorageError> {
        let bytes = payload
            .0
            .checked_add(header::<RuntimeMemoryReservation>()?)
            .ok_or(RuntimeStorageError::Overflow)?;
        let mut state = self.lock()?;
        let slot = state
            .slots
            .get(token.index)
            .filter(|s| s.generation == token.generation && s.stage.is_some())
            .ok_or(RuntimeStorageError::Inconsistent)?;
        let members = slot
            .members
            .checked_add(1)
            .ok_or(RuntimeStorageError::Overflow)?;
        let slot_bytes = slot
            .bytes
            .checked_add(bytes)
            .ok_or(RuntimeStorageError::Overflow)?;
        let total = self.add_bytes(&state, bytes)?;
        state.slots[token.index].members = members;
        state.slots[token.index].bytes = slot_bytes;
        state.bytes = total;
        drop(state);
        Ok(RuntimeMemoryReservation {
            lease: Lease {
                shared: Arc::clone(self),
                token,
                bytes,
            },
        })
    }
}
fn header<T>() -> Result<u64, RuntimeStorageError> {
    u64::try_from(size_of::<T>()).map_err(|_| RuntimeStorageError::Overflow)
}
/// Cloneable access to one immutable aggregate limit. Cloning never duplicates
/// a program reservation or creates a new budget.
#[derive(Clone)]
#[must_use]
pub struct RuntimeStorage {
    shared: Arc<Shared>,
}
impl RuntimeStorage {
    pub fn new(limits: RuntimeStorageLimits) -> Self {
        Self {
            shared: Arc::new(Shared {
                limits,
                state: Mutex::new(State {
                    slots: [Slot::EMPTY; 3],
                    bytes: 0,
                    diagnostic_bytes: 0,
                    diagnostic_members: RuntimeDiagnosticLoanCount(0),
                    confirmation_bytes: 0,
                    confirmation_members: RuntimeConfirmationLoanCount(0),
                    backing_bytes: 0,
                    backing_members: RuntimeBackingLoanCount(0),
                    inconsistent: false,
                }),
            }),
        }
    }
    pub fn limits(&self) -> RuntimeStorageLimits {
        self.shared.limits
    }
    /// Ledger identity, independent of equal numeric limits or current balances.
    #[must_use]
    pub fn shares_ledger(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }
    pub fn owns_reservation<T>(&self, reservation: &ProgramStorageReservation<T>) -> bool {
        Arc::ptr_eq(&self.shared, &reservation.lease.shared)
    }
    pub fn owns_program<T>(&self, program: &RetainedRuntimeProgram<T>) -> bool {
        self.owns_reservation(&program.reservation)
    }
    /// Fixed Rust storage to include in the recording backend's base charge.
    /// Allocator bookkeeping is outside this payload/capacity accounting.
    pub fn fixed_bytes() -> Result<RuntimeBytes, RuntimeStorageError> {
        // Shared payload, two shared-ownership words and the public handle.
        // This is conservative Rust storage, not an allocator/RSS measurement.
        let ownership = header::<Arc<Shared>>()?
            .checked_mul(2)
            .ok_or(RuntimeStorageError::Overflow)?;
        let shared = header::<Shared>()?;
        let handle = header::<Self>()?;
        Ok(RuntimeBytes(
            shared
                .checked_add(ownership)
                .and_then(|n| n.checked_add(handle))
                .ok_or(RuntimeStorageError::Overflow)?,
        ))
    }
    /// Reserve before invoking the builder. The builder runs cold, outside the
    /// ledger lock, and must keep every heap capacity within its quote. A
    /// fallible compiler can use a Result payload: its error storage then stays
    /// charged until the retained result is destroyed too.
    pub fn build_program<T, F>(
        &self,
        heap: RuntimeBytes,
        build: F,
    ) -> Result<RetainedRuntimeProgram<T>, RuntimeStorageError>
    where
        F: FnOnce(&mut ProgramStorageReservation<T>) -> T,
    {
        let mut reservation = self.reserve_program::<T>(heap)?;
        let payload = build(&mut reservation);
        Ok(reservation.retain(payload))
    }
    pub fn snapshot(&self) -> RuntimeStorageSnapshot {
        // Poison remains visible. Observation never repairs or empties the state.
        let (state, poisoned) = match self.shared.state.lock() {
            Ok(s) => (s, false),
            Err(e) => (e.into_inner(), true),
        };
        let has = |stage| state.slots.iter().any(|s| s.stage == Some(stage));
        RuntimeStorageSnapshot {
            charged: RuntimeBytes(state.bytes),
            diagnostics: RuntimeBytes(state.diagnostic_bytes),
            diagnostic_loans: state.diagnostic_members,
            confirmations: RuntimeBytes(state.confirmation_bytes),
            confirmation_loans: state.confirmation_members,
            backing: RuntimeBytes(state.backing_bytes),
            backing_loans: state.backing_members,
            pending: has(RuntimeProgramStage::Pending),
            live: has(RuntimeProgramStage::Live),
            retiring: has(RuntimeProgramStage::Retiring),
            health: if state.inconsistent
                || ((state.diagnostic_members.0 == 0) != (state.diagnostic_bytes == 0))
                || ((state.confirmation_members.0 == 0) != (state.confirmation_bytes == 0))
                || ((state.backing_members.0 == 0) != (state.backing_bytes == 0))
            {
                RuntimeStorageHealth::Inconsistent
            } else if poisoned {
                RuntimeStorageHealth::Poisoned
            } else {
                RuntimeStorageHealth::Healthy
            },
        }
    }
    /// Cold diagnostic storage uses the same total byte limit without retaining
    /// a program role. This low-level loan alone certifies no payload or source;
    /// a trusted constructor must establish the complete backing before use.
    pub fn reserve_diagnostic(
        &self,
        payload: RuntimeBytes,
    ) -> Result<RuntimeDiagnosticReservation, RuntimeStorageError> {
        let bytes = payload
            .0
            .checked_add(header::<RuntimeDiagnosticReservation>()?)
            .ok_or(RuntimeStorageError::Overflow)?;
        let mut state = self.shared.lock()?;
        let members = state
            .diagnostic_members
            .0
            .checked_add(1)
            .ok_or(RuntimeStorageError::Overflow)?;
        let diagnostic_bytes = state
            .diagnostic_bytes
            .checked_add(bytes)
            .ok_or(RuntimeStorageError::Overflow)?;
        let total = self.shared.add_bytes(&state, bytes)?;
        state.diagnostic_members = RuntimeDiagnosticLoanCount(members);
        state.diagnostic_bytes = diagnostic_bytes;
        state.bytes = total;
        drop(state);
        Ok(RuntimeDiagnosticReservation {
            shared: Arc::clone(&self.shared),
            bytes,
        })
    }
    /// Cold byte-only loan for one immutable confirmation observation. This
    /// establishes accounting only; it never certifies a native acknowledgement.
    pub fn reserve_confirmation(
        &self,
        payload: RuntimeBytes,
    ) -> Result<RuntimeConfirmationReservation, RuntimeStorageError> {
        let bytes = payload
            .0
            .checked_add(header::<RuntimeConfirmationReservation>()?)
            .ok_or(RuntimeStorageError::Overflow)?;
        let mut state = self.shared.lock()?;
        let members = state
            .confirmation_members
            .0
            .checked_add(1)
            .ok_or(RuntimeStorageError::Overflow)?;
        let confirmation_bytes = state
            .confirmation_bytes
            .checked_add(bytes)
            .ok_or(RuntimeStorageError::Overflow)?;
        let total = self.shared.add_bytes(&state, bytes)?;
        state.confirmation_members = RuntimeConfirmationLoanCount(members);
        state.confirmation_bytes = confirmation_bytes;
        state.bytes = total;
        drop(state);
        Ok(RuntimeConfirmationReservation {
            shared: Arc::clone(&self.shared),
            bytes,
        })
    }
    pub fn owns_confirmation(&self, reservation: &RuntimeConfirmationReservation) -> bool {
        Arc::ptr_eq(&self.shared, &reservation.shared)
    }
    /// Reserve cold backing independently of program roles, before creating or
    /// taking its actual owners. The trusted host must keep those owners within
    /// the payload bound and destroy them before this loan. This is accounting,
    /// not an owner, admission proof, or permission to allocate on audio.
    pub fn reserve_backing(
        &self,
        payload: RuntimeBytes,
    ) -> Result<RuntimeBackingReservation, RuntimeStorageError> {
        let bytes = RuntimeBackingReservation::required_bytes(payload)?.0;
        let mut state = self.shared.lock()?;
        let members = state
            .backing_members
            .0
            .checked_add(1)
            .ok_or(RuntimeStorageError::Overflow)?;
        let backing = state
            .backing_bytes
            .checked_add(bytes)
            .ok_or(RuntimeStorageError::Overflow)?;
        let total = self.shared.add_bytes(&state, bytes)?;
        state.backing_members = RuntimeBackingLoanCount(members);
        state.backing_bytes = backing;
        state.bytes = total;
        drop(state);
        Ok(RuntimeBackingReservation {
            shared: Arc::clone(&self.shared),
            bytes,
            payload,
        })
    }
    pub fn owns_backing(&self, reservation: &RuntimeBackingReservation) -> bool {
        Arc::ptr_eq(&self.shared, &reservation.shared)
    }
    /// Reserve the full inline wrapper header plus an independently justified
    /// heap quote BEFORE constructing T's heap storage. Allocator bookkeeping is
    /// excluded. A qualified private host keeps RetainedRuntimeProgram inline;
    /// any external box/container needs its own retained charge.
    pub fn reserve_program<T>(
        &self,
        heap: RuntimeBytes,
    ) -> Result<ProgramStorageReservation<T>, RuntimeStorageError> {
        let bytes = heap
            .0
            .checked_add(header::<RetainedRuntimeProgram<T>>()?)
            .ok_or(RuntimeStorageError::Overflow)?;
        let mut state = self.shared.lock()?;
        if state
            .slots
            .iter()
            .any(|s| s.stage == Some(RuntimeProgramStage::Pending))
        {
            return Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Pending));
        }
        let occupied = state.slots.iter().filter(|s| s.stage.is_some()).count();
        if occupied >= usize::from(self.shared.limits.programs.0) {
            return Err(RuntimeStorageError::Programs);
        }
        let index = state
            .slots
            .iter()
            .position(|s| s.stage.is_none())
            .ok_or(RuntimeStorageError::Programs)?;
        let generation = state.slots[index]
            .generation
            .checked_add(1)
            .ok_or(RuntimeStorageError::Overflow)?;
        let total = self.shared.add_bytes(&state, bytes)?;
        state.slots[index] = Slot {
            generation,
            stage: Some(RuntimeProgramStage::Pending),
            members: 1,
            bytes,
        };
        state.bytes = total;
        drop(state);
        Ok(ProgramStorageReservation {
            lease: Lease {
                shared: Arc::clone(&self.shared),
                token: SlotToken { index, generation },
                bytes,
            },
            payload: PhantomData,
        })
    }
}
struct Lease {
    shared: Arc<Shared>,
    token: SlotToken,
    bytes: u64,
}
impl Lease {
    fn grow(&mut self, bytes: RuntimeBytes) -> Result<(), RuntimeStorageError> {
        let mut state = self.shared.lock()?;
        let slot = state
            .slots
            .get(self.token.index)
            .filter(|s| s.generation == self.token.generation && s.stage.is_some())
            .ok_or(RuntimeStorageError::Inconsistent)?;
        let slot_bytes = slot
            .bytes
            .checked_add(bytes.0)
            .ok_or(RuntimeStorageError::Overflow)?;
        let own_bytes = self
            .bytes
            .checked_add(bytes.0)
            .ok_or(RuntimeStorageError::Overflow)?;
        let total = self.shared.add_bytes(&state, bytes.0)?;
        state.slots[self.token.index].bytes = slot_bytes;
        state.bytes = total;
        self.bytes = own_bytes;
        Ok(())
    }
    fn check_pending(&self, state: &State) -> Result<(), RuntimeStorageError> {
        let pending = state.slots.get(self.token.index).is_some_and(|s| {
            s.generation == self.token.generation && s.stage == Some(RuntimeProgramStage::Pending)
        });
        if !pending {
            return Err(RuntimeStorageError::NotPending);
        }
        if state
            .slots
            .iter()
            .any(|s| s.stage == Some(RuntimeProgramStage::Retiring))
        {
            return Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Retiring));
        }
        Ok(())
    }
    fn preflight(&self) -> Result<(), RuntimeStorageError> {
        let state = self.shared.lock()?;
        self.check_pending(&state)
    }
    fn promote(&mut self) -> Result<(), RuntimeStorageError> {
        let mut state = self.shared.lock()?;
        self.check_pending(&state)?;
        for slot in &mut state.slots {
            if slot.stage == Some(RuntimeProgramStage::Live) {
                slot.stage = Some(RuntimeProgramStage::Retiring);
            }
        }
        state.slots[self.token.index].stage = Some(RuntimeProgramStage::Live);
        Ok(())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        // No user code runs under this lock. All normal mutations commit only
        // after checked arithmetic; poison stays reported and blocks admission.
        let mut state = match self.shared.state.lock() {
            Ok(s) => s,
            Err(e) => e.into_inner(),
        };
        let Some(slot) = state
            .slots
            .get(self.token.index)
            .filter(|s| s.generation == self.token.generation && s.stage.is_some())
        else {
            state.inconsistent = true;
            return;
        };
        let Some(members) = slot.members.checked_sub(1) else {
            state.inconsistent = true;
            return;
        };
        let Some(slot_bytes) = slot.bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        let Some(total) = state.bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        if members == 0 && slot_bytes != 0 {
            state.inconsistent = true;
            return;
        }
        state.slots[self.token.index].members = members;
        state.slots[self.token.index].bytes = slot_bytes;
        if members == 0 {
            state.slots[self.token.index].stage = None;
        }
        state.bytes = total;
    }
}
/// Typed, non-cloneable pre-compilation entitlement. Not native-source evidence.
#[must_use]
pub struct ProgramStorageReservation<T> {
    lease: Lease,
    payload: PhantomData<fn() -> T>,
}
impl<T> ProgramStorageReservation<T> {
    pub fn reserve_more_heap(&mut self, bytes: RuntimeBytes) -> Result<(), RuntimeStorageError> {
        self.lease.grow(bytes)
    }
    pub fn charged_bytes(&self) -> RuntimeBytes {
        RuntimeBytes(self.lease.bytes)
    }
    /// Call only after every owned payload/capacity fits the reserved quote.
    #[must_use = "retain the payload together with its storage entitlement"]
    pub fn retain(self, payload: T) -> RetainedRuntimeProgram<T> {
        RetainedRuntimeProgram {
            payload,
            reservation: self,
        }
    }
}
/// Payload is destroyed before its credit. No owned extraction or mutable T
/// access is exposed; the selected host's compiler and wrappers remain private.
#[must_use]
pub struct RetainedRuntimeProgram<T> {
    payload: T,
    reservation: ProgramStorageReservation<T>,
}
impl<T> RetainedRuntimeProgram<T> {
    pub const fn payload(&self) -> &T {
        &self.payload
    }
    pub fn charged_bytes(&self) -> RuntimeBytes {
        self.reservation.charged_bytes()
    }
    pub fn reserve_native(
        &self,
        owned_bytes: RuntimeBytes,
    ) -> Result<RuntimeMemoryReservation, RuntimeStorageError> {
        self.reservation
            .lease
            .shared
            .supplement(self.reservation.lease.token, owned_bytes)
    }
    /// Cold accounting preflight before taking an activation token or preparing
    /// native owners. Actual native eligibility and adoption are separate laws.
    pub fn check_activation_slot(&self) -> Result<(), RuntimeStorageError> {
        self.reservation.lease.preflight()
    }
    /// Cold accounting transition after actual adoption. Preflight Retiring
    /// readiness BEFORE native preparation; this method is not an adoption proof.
    pub fn promote_live(&mut self) -> Result<(), RuntimeStorageError> {
        self.reservation.lease.promote()
    }
}
/// Native storage remains charged even if the corresponding program is dropped.
/// The private host must destroy its actual native owners before this reservation.
#[must_use]
pub struct RuntimeMemoryReservation {
    lease: Lease,
}
impl RuntimeMemoryReservation {
    pub fn charged_bytes(&self) -> RuntimeBytes {
        RuntimeBytes(self.lease.bytes)
    }
    pub fn reserve_more(&mut self, bytes: RuntimeBytes) -> Result<(), RuntimeStorageError> {
        self.lease.grow(bytes)
    }
}

/// Cold byte-only entitlement for one diagnostic payload. It never owns or
/// promotes a program slot. Owners must destroy their data before this value.
#[must_use]
pub struct RuntimeDiagnosticReservation {
    shared: Arc<Shared>,
    bytes: u64,
}
impl RuntimeDiagnosticReservation {
    pub const fn charged_bytes(&self) -> RuntimeBytes {
        RuntimeBytes(self.bytes)
    }
}
impl std::fmt::Debug for RuntimeDiagnosticReservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeDiagnosticReservation")
            .field("bytes", &self.charged_bytes())
            .finish()
    }
}
impl Drop for RuntimeDiagnosticReservation {
    fn drop(&mut self) {
        let mut state = match self.shared.state.lock() {
            Ok(state) => state,
            Err(error) => error.into_inner(),
        };
        let Some(members) = state.diagnostic_members.0.checked_sub(1) else {
            state.inconsistent = true;
            return;
        };
        let Some(diagnostic_bytes) = state.diagnostic_bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        let Some(total) = state.bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        if (members == 0) != (diagnostic_bytes == 0) {
            state.inconsistent = true;
            return;
        }
        state.diagnostic_members = RuntimeDiagnosticLoanCount(members);
        state.diagnostic_bytes = diagnostic_bytes;
        state.bytes = total;
    }
}

/// A non-duplicable byte loan, held inside one shared immutable read body.
/// It retains no program role; the data must be destroyed before this loan.
#[must_use]
pub struct RuntimeConfirmationReservation {
    shared: Arc<Shared>,
    bytes: u64,
}
impl RuntimeConfirmationReservation {
    pub const fn charged_bytes(&self) -> RuntimeBytes {
        RuntimeBytes(self.bytes)
    }
}
impl std::fmt::Debug for RuntimeConfirmationReservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeConfirmationReservation")
            .field("bytes", &self.charged_bytes())
            .finish()
    }
}
impl Drop for RuntimeConfirmationReservation {
    fn drop(&mut self) {
        let mut state = match self.shared.state.lock() {
            Ok(state) => state,
            Err(error) => error.into_inner(),
        };
        let Some(members) = state.confirmation_members.0.checked_sub(1) else {
            state.inconsistent = true;
            return;
        };
        let Some(bytes) = state.confirmation_bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        let Some(total) = state.bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        if (members == 0) != (bytes == 0) {
            state.inconsistent = true;
            return;
        }
        state.confirmation_members = RuntimeConfirmationLoanCount(members);
        state.confirmation_bytes = bytes;
        state.bytes = total;
    }
}

/// A non-duplicable cold loan for a retained runtime owner or returned report.
/// It keeps no program slot alive. It must live inside the trusted host's
/// ownership wrapper, after its data fields, and must never be dropped on audio.
#[must_use]
pub struct RuntimeBackingReservation {
    shared: Arc<Shared>,
    bytes: u64,
    payload: RuntimeBytes,
}
impl RuntimeBackingReservation {
    /// The payload bound plus this inline reservation header, before allocation.
    pub fn required_bytes(payload: RuntimeBytes) -> Result<RuntimeBytes, RuntimeStorageError> {
        payload
            .0
            .checked_add(header::<Self>()?)
            .map(RuntimeBytes)
            .ok_or(RuntimeStorageError::Overflow)
    }
    pub const fn charged_bytes(&self) -> RuntimeBytes {
        RuntimeBytes(self.bytes)
    }
    /// The caller's backing allowance, excluding this reservation's own header.
    pub const fn payload_bytes(&self) -> RuntimeBytes {
        self.payload
    }
}
impl std::fmt::Debug for RuntimeBackingReservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeBackingReservation")
            .field("bytes", &self.charged_bytes())
            .finish()
    }
}
impl Drop for RuntimeBackingReservation {
    fn drop(&mut self) {
        let mut state = match self.shared.state.lock() {
            Ok(state) => state,
            Err(error) => error.into_inner(),
        };
        let Some(members) = state.backing_members.0.checked_sub(1) else {
            state.inconsistent = true;
            return;
        };
        let Some(backing) = state.backing_bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        let Some(total) = state.bytes.checked_sub(self.bytes) else {
            state.inconsistent = true;
            return;
        };
        if (members == 0) != (backing == 0) {
            state.inconsistent = true;
            return;
        }
        state.backing_members = RuntimeBackingLoanCount(members);
        state.backing_bytes = backing;
        state.bytes = total;
    }
}

#[cfg(test)]
mod tests;
