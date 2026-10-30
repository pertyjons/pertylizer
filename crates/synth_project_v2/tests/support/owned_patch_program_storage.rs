//! Complete compiler product reservation. Native preparation needs its own
//! additional grant from this same ledger before taking an activation request.
use super::*;
use synth_project_v2::authoring::recording::{
    RetainedRuntimeProgram, RuntimeBytes, RuntimeMemoryReservation, RuntimeStorage,
    RuntimeStorageError,
};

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
type StorageResult<T> = std::result::Result<T, ProgramStorageError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct NativeProgramStorageQuote {
    construction: RuntimeBytes,
    retained: RuntimeBytes,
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

// Keep the compiler's allocation-free prefix in its original order. In
// particular, do not run source preparation or settings validation here.
fn prefix(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    limits: &NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> Result<(
    SourceAssemblyStorageQuote,
    NativeGraphArrayStorageQuote,
    NativeCoreStorageQuote,
)> {
    let binding = binding(snapshot, requests, limits)?;
    let timing = TimingSiteStorageQuote::for_requests(snapshot, requests, limits)?;
    let sources = SourceAssemblyStorageQuote::for_binding(
        snapshot, &binding, requests, limits, timing, ownership,
    )?;
    let _ = BindingTableQuote::for_binding(snapshot, &binding, limits, policy)?;
    let _ = GraphAuxiliaryStorageQuote::for_binding(snapshot, &binding)?;
    let graph = NativeGraphArrayStorageQuote::for_binding(snapshot, &binding, policy, ownership)?;
    let core = NativeCoreStorageQuote::for_binding(snapshot, &binding, graph, ownership)?;
    Ok((sources, graph, core))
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
    let construction = add(retained, pin)?;
    let mut quote = NativeProgramStorageQuote {
        construction,
        retained,
    };
    let (sources, graph, core) = match prefix(snapshot, requests, &limits, policy, ownership) {
        Ok(quotes) => quotes,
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
    )?;
    let pcm = RuntimeBytes::new(bank.pcm_backing_bound().get());
    for term in [
        sources.construction_backing_bound(),
        graph.construction_backing_bound(),
        RuntimeBytes::new(core.construction_backing_bound().get()),
        RuntimeBytes::new(bank.construction_backing_bound().get()),
        pcm,
        pcm, // IR and compiled plan handles, independently charged.
    ] {
        quote.construction = add(quote.construction, term)?;
    }
    for term in [
        sources.retained_backing_bound(),
        graph.returned_backing_bound(),
        RuntimeBytes::new(core.retained_backing_bound().get()),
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
        let priced = price(snapshot, requests, limits, policy, ownership)?;
        let retained = storage.build_program(priced.quote.construction, |_| {
            let mut selected = Vec::new();
            let outcome = (|| {
                selected = source_storage::reserve(
                    SourceStorageEntries::new(requests.len()),
                    "managed requests",
                )?;
                for request in requests {
                    source_storage::push(&mut selected, *request, "managed requests")?;
                }
                if let Some(refused) = priced.refused {
                    return Err(refused);
                }
                sources::compile(snapshot, &selected, host, limits, policy, ownership)
            })();
            NativeCompilePayload {
                outcome,
                capture: snapshot.clone(),
                requests: selected,
            }
        })?;
        Ok(Self(retained))
    }
    pub fn charged_bytes(&self) -> RuntimeBytes {
        self.0.charged_bytes()
    }
    pub(super) fn outcome(&self) -> &Result<NativeProgram> {
        &self.0.payload().outcome
    }
    pub(super) fn capture(&self) -> &ProjectSnapshot {
        &self.0.payload().capture
    }
    pub(super) fn requests(&self) -> &[PlacementSourceRequest] {
        &self.0.payload().requests
    }
    pub(super) fn reserve_native(
        &self,
        bytes: RuntimeBytes,
    ) -> std::result::Result<RuntimeMemoryReservation, RuntimeStorageError> {
        self.0.reserve_native(bytes)
    }
    pub(super) fn check_activation_slot(&self) -> std::result::Result<(), RuntimeStorageError> {
        self.0.check_activation_slot()
    }
    pub(super) fn promote_live(&mut self) -> std::result::Result<(), RuntimeStorageError> {
        self.0.promote_live()
    }
}

#[cfg(test)]
#[path = "owned_patch_program_storage_tests.rs"]
mod tests;
