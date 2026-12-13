//! Complete compiler product reservation. Native preparation needs its own
//! additional grant from this same ledger before taking an activation request.
use super::*;
#[cfg(all(test, feature = "mixed-source-rehearsal"))]
use synth_project_v2::authoring::compilation::{
    ActivationToken, CompilationSequence, CompilationTicket, ConfirmedActivation,
    RuntimeCompilationInput, RuntimeObservation, RuntimeOwnerIdentity, RuntimePreparedInput,
    RuntimeSessionId,
};
#[cfg(test)]
use synth_project_v2::authoring::compilation::{
    RuntimeDiagnosticBuffer, RuntimeDiagnosticCode, RuntimeDiagnostics,
};
use synth_project_v2::authoring::recording::{
    ProgramStorageReservation, RetainedRuntimeProgram, RuntimeBytes, RuntimeStorage,
    RuntimeStorageError,
};

#[cfg(test)]
use synth_project_v2::authoring::recording::RuntimeMemoryReservation;

#[derive(Debug, Error)]
pub enum ProgramStorageError {
    #[error(transparent)]
    Snapshot(#[from] synth_project_v2::snapshot_storage::SnapshotStorageError),
    #[error(transparent)]
    Layout(#[from] source_storage::SourceStorageError),
    #[error(transparent)]
    Sampler(#[from] sampler_core_bridge::BridgeError),
    #[error(transparent)]
    Reservation(#[from] RuntimeStorageError),
}
fn add(a: RuntimeBytes, b: RuntimeBytes) -> StorageResult<RuntimeBytes> {
    a.as_u64()
        .checked_add(b.as_u64())
        .map(RuntimeBytes::new)
        .ok_or_else(|| source_storage::SourceStorageError::Layout("managed program sum").into())
}
fn bytes<T>(count: SourceStorageEntries, name: &'static str) -> StorageResult<RuntimeBytes> {
    let layout = std::alloc::Layout::array::<T>(count.get())
        .map_err(|_| source_storage::SourceStorageError::Layout(name))?;
    u64::try_from(layout.size())
        .map(RuntimeBytes::new)
        .map_err(|_| source_storage::SourceStorageError::Layout(name).into())
}
// Same supported-build Arc layout model as captured source storage. The inline
// CompiledPlan moves to this body; its nested arrays/PCM are already composed.
fn plan_header() -> StorageResult<RuntimeBytes> {
    let layout = std::alloc::Layout::new::<[std::sync::atomic::AtomicUsize; 2]>()
        .extend(std::alloc::Layout::new::<CompiledPlan>())
        .map_err(|_| source_storage::SourceStorageError::Layout("shared plan header"))?
        .0
        .pad_to_align();
    u64::try_from(layout.size())
        .map(RuntimeBytes::new)
        .map_err(|_| source_storage::SourceStorageError::Layout("shared plan header").into())
}
type StorageResult<T> = std::result::Result<T, ProgramStorageError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct NativeProgramStorageQuote {
    construction: RuntimeBytes,
    retained: RuntimeBytes,
    plan_view: RuntimeBytes,
    input_view: RuntimeBytes,
}
impl NativeProgramStorageQuote {
    /// Borrowed, allocation-free price of the same exclusive compiler input.
    /// Ordinary prefix failures are still compilation results, not grant errors.
    pub fn for_input(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        policy: MixPolicy,
    ) -> StorageResult<Self> {
        Ok(price(
            snapshot,
            requests,
            limits,
            policy,
            VoiceOwnership::Exclusive,
        )?
        .quote)
    }
    pub const fn construction_backing_bound(self) -> RuntimeBytes {
        self.construction
    }
    pub const fn retained_backing_bound(self) -> RuntimeBytes {
        self.retained
    }
    fn check_views(self, program: &NativeProgram) -> Result<()> {
        let required = RuntimeBytes::new(program.plan().retained_view_backing_bytes()?.get());
        if required.as_u64() > self.plan_view.as_u64() {
            return Err(Fault::PlanViewUnderquoted {
                required,
                reserved: self.plan_view,
            });
        }
        let required = RuntimeBytes::new(program.notes().stream().retained_backing_bytes()?.get());
        if required.as_u64() > self.input_view.as_u64() {
            return Err(Fault::InputViewUnderquoted {
                required,
                reserved: self.input_view,
            });
        }
        Ok(())
    }
    /// Includes the actual inline Result, metadata, reservation and wrapper.
    pub fn reservation_bytes(self) -> StorageResult<RuntimeBytes> {
        add(
            self.construction,
            bytes::<RetainedRuntimeProgram<NativeCompilePayload>>(
                SourceStorageEntries::new(1),
                "managed program header",
            )?,
        )
    }
}
struct Priced {
    quote: NativeProgramStorageQuote,
    refused: Option<Fault>,
}

enum CompilerStorage {
    Single(
        SourceAssemblyStorageQuote,
        NativeGraphArrayStorageQuote,
        NativeCoreStorageQuote,
    ),
    Project(SourceAssemblyStorageQuote, project_graph::ProjectGraphQuote),
}

// Preserve the single-instrument allocation-free prefix order. The project
// branch adds borrowed aggregate pricing, never source preparation or settings
// execution. Both pricing and compilation use the same typed binding selection.
fn prefix(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    limits: &NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> Result<CompilerStorage> {
    let bindings = compiler_bindings(snapshot, requests, limits)?;
    let timing = TimingSiteStorageQuote::for_requests(snapshot, requests, limits)?;
    let binding = match bindings {
        CompilerBindings::Single(binding) => binding,
        CompilerBindings::Project(input) => {
            let graph =
                project_graph::ProjectGraphQuote::for_compiler(input, limits, policy, ownership)?;
            let sources =
                SourceAssemblyStorageQuote::for_project(snapshot, requests, limits, timing, graph)?;
            return Ok(CompilerStorage::Project(sources, graph));
        }
    };
    let sources = SourceAssemblyStorageQuote::for_binding(
        snapshot, &binding, requests, limits, timing, ownership,
    )?;
    let _ = BindingTableQuote::for_binding(snapshot, &binding, limits, policy)?;
    let _ = GraphAuxiliaryStorageQuote::for_binding(snapshot, &binding)?;
    let graph = NativeGraphArrayStorageQuote::for_binding(snapshot, &binding, policy, ownership)?;
    let core = NativeCoreStorageQuote::for_binding(snapshot, &binding, graph, ownership)?;
    Ok(CompilerStorage::Single(sources, graph, core))
}
fn price(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    limits: NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> StorageResult<Priced> {
    // These copied graph records must never acquire unpriced owned descendants.
    fn copy_record<T: Copy>() {}
    copy_record::<IrNode>();
    copy_record::<IrNodeKind>();
    copy_record::<LoweredModulation>();
    let pin = RuntimeBytes::new(snapshot.retained_storage_bytes()?.as_u64());
    let request_bytes = bytes::<PlacementSourceRequest>(
        SourceStorageEntries::new(requests.len()),
        "managed requests",
    )?;
    // Two permanent pins: compiler output and management capture. The bank
    // temporarily adds a third. Per-request context pins are in the source quote.
    let retained = add(add(pin, pin)?, request_bytes)?;
    let construction = add(
        add(retained, pin)?,
        bytes::<NativeCompilerGrant>(SourceStorageEntries::new(1), "compiler grant header")?,
    )?;
    let mut quote = NativeProgramStorageQuote {
        construction,
        retained,
        plan_view: RuntimeBytes::new(0),
        input_view: RuntimeBytes::new(0),
    };
    let (sources, graph, core) = match prefix(snapshot, requests, &limits, policy, ownership) {
        Ok(CompilerStorage::Single(sources, graph, core)) => (sources, graph, core),
        Ok(CompilerStorage::Project(sources, graph)) => {
            let edges = sources
                .input_entries()
                .get()
                .min(limits.projection.inputs.get())
                .checked_mul(2)
                .ok_or(source_storage::SourceStorageError::Layout(
                    "native exact input edges",
                ))?;
            quote.input_view = bytes::<synth_engine_v2::schedule::exact::ExactPlanEvent>(
                SourceStorageEntries::new(edges),
                "native exact input view",
            )?;
            quote.plan_view = add(
                add(
                    RuntimeBytes::new(graph.core.retained_backing_bound().get()),
                    graph.pcm,
                )?,
                plan_header()?,
            )?;
            // The legacy base already includes a temporary bank pin. The complete
            // project quote includes its own full pin too; retaining both is a
            // conservative sum, with no sharing discount or late credit.
            for term in [
                sources.construction_backing_bound(),
                graph.construction,
                plan_header()?,
                bytes::<GraphProduct<sources::InstrumentTargets>>(
                    SourceStorageEntries::new(1),
                    "project source graph header",
                )?,
            ] {
                quote.construction = add(quote.construction, term)?;
            }
            for term in [
                sources.retained_backing_bound(),
                graph.retained,
                plan_header()?,
            ] {
                quote.retained = add(quote.retained, term)?;
            }
            return Ok(Priced {
                quote,
                refused: None,
            });
        }
        Err(refused) => {
            return Ok(Priced {
                quote,
                refused: Some(refused),
            });
        }
    };
    // Binding was successfully established by the prefix. Reborrowing it does
    // not construct a resource bank or mint an identity.
    let binding = binding(snapshot, requests, &limits)
        .map_err(|_| source_storage::SourceStorageError::Layout("changed native binding"))?;
    let bank = sampler_core_bridge::SamplerProgramStorageQuote::for_nodes(
        snapshot,
        &binding.instance.patch.graph.nodes,
        limits.pcm_profile,
    )?;
    let pcm = RuntimeBytes::new(bank.pcm_backing_bound().get());
    // The projected-note builder emits at most two exact edges per input,
    // using this same min(material, projection inputs) pre-plan capacity.
    let edges = sources
        .input_entries()
        .get()
        .min(limits.projection.inputs.get())
        .checked_mul(2)
        .ok_or(source_storage::SourceStorageError::Layout(
            "native exact input edges",
        ))?;
    quote.input_view = bytes::<synth_engine_v2::schedule::exact::ExactPlanEvent>(
        SourceStorageEntries::new(edges),
        "native exact input view",
    )?;

    quote.plan_view = add(
        add(RuntimeBytes::new(core.retained_backing_bound().get()), pcm)?,
        plan_header()?,
    )?;
    for term in [
        sources.construction_backing_bound(),
        graph.construction_backing_bound(),
        RuntimeBytes::new(core.construction_backing_bound().get()),
        RuntimeBytes::new(bank.construction_backing_bound().get()),
        plan_header()?,
        pcm,
        pcm, // IR and compiled plan handles, independently charged.
    ] {
        quote.construction = add(quote.construction, term)?;
    }
    for term in [
        sources.retained_backing_bound(),
        graph.returned_backing_bound(),
        RuntimeBytes::new(core.retained_backing_bound().get()),
        plan_header()?,
        pcm,
    ] {
        quote.retained = add(quote.retained, term)?;
    }
    Ok(Priced {
        quote,
        refused: None,
    })
}

// The payload, including failures and all pins, drops before its entitlement.
struct NativeCompilePayload {
    outcome: Result<NativeProgram>,
    capture: ProjectSnapshot,
    requests: Vec<PlacementSourceRequest>,
    quote: NativeProgramStorageQuote,
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    seal: Option<NativeCompilationSeal>,
}

#[cfg(all(test, feature = "mixed-source-rehearsal"))]
struct NativeCompilationSeal {
    owner: RuntimeOwnerIdentity,
    session: RuntimeSessionId,
    sequence: CompilationSequence,
}

#[derive(Clone, Copy)]
struct CompilerConfiguration {
    host: HostProfile,
    limits: NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
}

/// Cold input captured under the pending grant before a coordinator ticket.
/// Every owned field is destroyed before the last field returns its credit.
#[must_use]
pub(super) struct NativeCompilerGrant {
    capture: ProjectSnapshot,
    requests: Vec<PlacementSourceRequest>,
    failure: Option<Fault>,
    configuration: CompilerConfiguration,
    quote: NativeProgramStorageQuote,
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    seal: Option<NativeCompilationSeal>,
    reservation: ProgramStorageReservation<NativeCompilePayload>,
}
impl NativeCompilerGrant {
    pub(super) fn reserve(
        storage: &RuntimeStorage,
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        host: HostProfile,
        limits: NativeLimits,
        policy: MixPolicy,
        ownership: VoiceOwnership,
    ) -> StorageResult<Self> {
        if sampler_core_bridge::preparation_profile(host)? != limits.pcm_profile {
            return Err(sampler_core_bridge::BridgeError::Unsupported(
                "compiler PCM profile mismatch",
            )
            .into());
        }
        let priced = price(snapshot, requests, limits, policy, ownership)?;
        let reservation = storage.reserve_program(priced.quote.construction)?;
        // This is the first owned input copy. A failed copy is still a bounded
        // compiler result, retained through the eventual managed result's Drop.
        let mut selected = Vec::new();
        let copied = (|| {
            selected = source_storage::reserve(
                SourceStorageEntries::new(requests.len()),
                "managed requests",
            )?;
            for request in requests {
                source_storage::push(&mut selected, *request, "managed requests")?;
            }
            Ok(())
        })();
        Ok(Self {
            capture: snapshot.clone(),
            requests: selected,
            failure: copied.err().or(priced.refused),
            configuration: CompilerConfiguration {
                host,
                limits,
                policy,
                ownership,
            },
            quote: priced.quote,
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            seal: None,
            reservation,
        })
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub(super) fn reserve_runtime(
        storage: &RuntimeStorage,
        input: RuntimeCompilationInput<'_>,
        requests: &[PlacementSourceRequest],
        host: HostProfile,
        limits: NativeLimits,
        policy: MixPolicy,
        ownership: VoiceOwnership,
    ) -> StorageResult<Self> {
        let mut grant = Self::reserve(
            storage,
            input.snapshot(),
            requests,
            host,
            limits,
            policy,
            ownership,
        )?;
        // Both inline seal headers are already included in the real grant and
        // retained-payload layouts. Charge its shared identity body before clone.
        grant
            .reservation
            .reserve_more_heap(RuntimeOwnerIdentity::backing_bytes()?)?;
        grant.seal = Some(NativeCompilationSeal {
            owner: input.owner_identity(),
            session: input.session(),
            sequence: input.sequence(),
        });
        Ok(grant)
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub(super) fn reserve_wrapper(
        &mut self,
        bytes: RuntimeBytes,
    ) -> std::result::Result<(), RuntimeStorageError> {
        self.reservation.reserve_more_heap(bytes)
    }
    fn run(&mut self) -> Result<NativeProgram> {
        // Keep the grant intact across every fallible compiler call. In
        // particular, do not destructure it into locals with reversed Drop order.
        if let Some(failure) = self.failure.take() {
            Err(failure)
        } else {
            let config = self.configuration;
            let program = sources::compile(
                &self.capture,
                &self.requests,
                config.host,
                config.limits,
                config.policy,
                config.ownership,
            )?;
            // The original Pending grant remains alive through inspection and
            // through dropping any underpriced artifact. Never acquire late credit.
            self.quote.check_views(&program)?;
            Ok(program)
        }
    }
    fn retain(self, outcome: Result<NativeProgram>) -> ManagedNativeProgram {
        let payload = NativeCompilePayload {
            outcome,
            capture: self.capture,
            requests: self.requests,
            quote: self.quote,
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            seal: self.seal,
        };
        ManagedNativeProgram(self.reservation.retain(payload))
    }
    pub(super) fn compile(mut self) -> ManagedNativeProgram {
        let outcome = self.run();
        self.retain(outcome)
    }
    /// The selected managed host reserves diagnostics before taking its ticket.
    /// An actual Fault is formatted while the original compiler grant still
    /// owns it; failed compilation never becomes a prepared program payload.
    #[cfg(test)]
    pub(super) fn compile_runtime(
        mut self,
        diagnostics: RuntimeDiagnosticBuffer,
    ) -> std::result::Result<ManagedNativeProgram, RuntimeDiagnostics> {
        match self.run() {
            Ok(program) => {
                drop(diagnostics);
                Ok(self.retain(Ok(program)))
            }
            Err(failure) => {
                let diagnostics =
                    diagnostics.finish(RuntimeDiagnosticCode::CompilationFailed, &failure);
                drop(failure);
                // All captured/request/input owners precede the reservation in
                // self, so the Pending credit is returned only after cold Drop.
                drop(self);
                Err(diagnostics)
            }
        }
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub(super) fn compile_checked(
        self,
        ticket: &CompilationTicket,
        diagnostics: RuntimeDiagnosticBuffer,
    ) -> std::result::Result<ManagedNativeProgram, RuntimeDiagnostics> {
        let valid = self.seal.as_ref().is_some_and(|seal| {
            ticket.is_owned_by(&seal.owner)
                && seal.session == ticket.session()
                && seal.sequence == ticket.sequence()
                && self.capture.revision() == ticket.snapshot().revision()
        });
        if !valid {
            let diagnostics = diagnostics.finish(
                RuntimeDiagnosticCode::AdmissionRefused,
                &"Native compiler grant does not match the actual compilation ticket",
            );
            drop(self);
            return Err(diagnostics);
        }
        self.compile_runtime(diagnostics)
    }
}
/// Non-cloneable cold compiler owner. It is not an adoption or PCM certificate.
#[repr(transparent)]
#[must_use]
pub struct ManagedNativeProgram(RetainedRuntimeProgram<NativeCompilePayload>);
impl ManagedNativeProgram {
    pub fn compile(
        storage: &RuntimeStorage,
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        host: HostProfile,
        limits: NativeLimits,
        policy: MixPolicy,
    ) -> StorageResult<Self> {
        Self::compile_with_ownership(
            storage,
            snapshot,
            requests,
            host,
            limits,
            policy,
            VoiceOwnership::Exclusive,
        )
    }
    pub(super) fn compile_with_ownership(
        storage: &RuntimeStorage,
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        host: HostProfile,
        limits: NativeLimits,
        policy: MixPolicy,
        ownership: VoiceOwnership,
    ) -> StorageResult<Self> {
        Ok(NativeCompilerGrant::reserve(
            storage, snapshot, requests, host, limits, policy, ownership,
        )?
        .compile())
    }
    pub fn charged_bytes(&self) -> RuntimeBytes {
        self.0.charged_bytes()
    }
    pub fn outcome(&self) -> &Result<NativeProgram> {
        &self.0.payload().outcome
    }
    pub fn capture(&self) -> &ProjectSnapshot {
        &self.0.payload().capture
    }
    pub fn requests(&self) -> &[PlacementSourceRequest] {
        &self.0.payload().requests
    }
    pub fn plan_view_backing_bound(&self) -> RuntimeBytes {
        self.0.payload().quote.plan_view
    }
    #[cfg(test)]
    pub(super) fn reserve_native(
        &self,
        bytes: RuntimeBytes,
    ) -> std::result::Result<RuntimeMemoryReservation, RuntimeStorageError> {
        self.0.reserve_native(bytes)
    }
    #[cfg(test)]
    pub(super) fn check_activation_slot(&self) -> std::result::Result<(), RuntimeStorageError> {
        self.0.check_activation_slot()
    }
    #[cfg(test)]
    pub(super) fn promote_live(&mut self) -> std::result::Result<(), RuntimeStorageError> {
        self.0.promote_live()
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub(super) fn matches_runtime(
        &self,
        token: &ActivationToken,
        current: &RuntimeObservation,
    ) -> bool {
        self.0.payload().seal.as_ref().is_some_and(|seal| {
            &seal.owner == current.owner_identity()
                && seal.session == current.session()
                && seal.session == token.session()
                && seal.sequence == token.sequence()
                && self.capture().revision() == token.revision()
                && self.outcome().is_ok()
        })
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub(super) fn matches_prepared(
        input: &RuntimePreparedInput<'_, Self>,
        current: &RuntimeObservation,
    ) -> bool {
        let program = input.program();
        program.0.payload().seal.as_ref().is_some_and(|seal| {
            &seal.owner == current.owner_identity()
                && seal.session == current.session()
                && seal.sequence == input.sequence()
                && program.capture().revision() == input.revision()
                && program.outcome().is_ok()
        })
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub(super) fn matches_confirmation(&self, notice: &ConfirmedActivation) -> bool {
        self.0.payload().seal.as_ref().is_some_and(|seal| {
            &seal.owner == notice.owner_identity()
                && seal.session == notice.session()
                && seal.sequence == notice.sequence()
                && self.capture().revision() == notice.revision()
                && self.outcome().is_ok()
        })
    }
}

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_program_storage_tests.rs"]
mod tests;
