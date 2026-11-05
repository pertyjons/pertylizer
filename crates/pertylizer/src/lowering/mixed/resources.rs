//! One application-level capacity and advisory-cost assessment for the mixed route.
//!
//! Every owner reachable while new bounded work is admitted is charged once, against a
//! share of a budget that partitions existing provisional grants and the switch's owner
//! registry. No production capacity is selected and no measured resident memory is claimed.
use super::admission::{CONTINUATION_BYTES, RECORDING_BYTES, SUPPLEMENT_LIMIT, transfer_depth};
use super::*;
use synth_engine_v2::{
    profile::CapabilitySource,
    quantities::{CostRatio, PreparedBytes},
    report::{ResourceAmount, ResourceField, ResourceReport, ResourceRow},
};

#[cfg(test)]
mod tests;

/// A number of application owners: live, retiring or retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct MixedOwnerCount(usize);
impl MixedOwnerCount {
    pub(crate) const fn new(count: usize) -> Self {
        Self(count)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
impl std::fmt::Display for MixedOwnerCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} owners", self.0)
    }
}

/// One sound plan's compiler-reported memory rows and advisory cost prediction.
/// These rows are the compiler's own classes, not every host allocation of its owner.
#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct MixedSoundCharge {
    immutable: PreparedBytes,
    mutable: PreparedBytes,
    scratch: PreparedBytes,
    predicted: CostRatio,
}
impl MixedSoundCharge {
    pub(super) fn from_report(report: &ResourceReport) -> Result<Self, MixedPlaybackError> {
        if report.arena_is_estimated() {
            return Err(preparation(
                "the compiler report carries an estimated arena, not an admitted plan",
            ));
        }
        let bytes = |field| match report.row(field).map(ResourceRow::requested) {
            Some(ResourceAmount::Bytes(bytes)) => Ok(bytes),
            _ => Err(preparation(format!(
                "the compiler report has no {field} byte row"
            ))),
        };
        let predicted = match report
            .row(ResourceField::PredictedQuantumCostRatio)
            .map(ResourceRow::requested)
        {
            Some(ResourceAmount::Ratio(ratio)) => ratio,
            _ => {
                return Err(preparation(
                    "the compiler report has no predicted quantum cost row",
                ));
            }
        };
        Ok(Self {
            immutable: bytes(ResourceField::PreparedImmutableBytes)?,
            mutable: bytes(ResourceField::MutableStateBytes)?,
            scratch: bytes(ResourceField::BufferScratchBytes)?,
            predicted,
        })
    }
    pub const fn immutable(self) -> PreparedBytes {
        self.immutable
    }
    pub const fn mutable(self) -> PreparedBytes {
        self.mutable
    }
    pub const fn scratch(self) -> PreparedBytes {
        self.scratch
    }
    /// The advisory model's prediction (`HOST-INV-015`); it may warn, never decide.
    pub const fn predicted(self) -> CostRatio {
        self.predicted
    }
    fn total(self) -> Option<PreparedBytes> {
        add(add(self.immutable, self.mutable)?, self.scratch)
    }
}

/// Why an assessment was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedAssessmentOccasion {
    /// A new owner, before its bridge, recorder, observers or PCM are allocated.
    Preparation,
    /// A continuation successor, before its renderer and metadata are prepared.
    Continuation,
    /// A whole-owner reset successor, before its stream, bridge and rings are armed.
    Reset,
}

/// One charged owner class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedResourceOwner {
    ActiveSound,
    /// Both transfer rings, the operation rings and one boxed owning request.
    ActiveTransfer,
    SuccessorSound,
    /// The continuation packet's metadata grant; it excludes the renderer.
    ContinuationMetadata,
    /// The reset successor's own transfer rings and retired-owner slot.
    ResetTransfer,
    CaptureMonitor,
    PcmCapture,
    RetiringOwner,
    RetainedRecording,
    RetainedObservers,
    RetainedPcm,
}
impl MixedResourceOwner {
    /// Retiring and retained owners are held by the switch, not by the assessed live owner.
    pub const fn is_held(self) -> bool {
        matches!(
            self,
            Self::RetiringOwner
                | Self::RetainedRecording
                | Self::RetainedObservers
                | Self::RetainedPcm
        )
    }
    const fn remedy(self) -> &'static str {
        match self {
            Self::ActiveSound | Self::SuccessorSound => "reduce the project's prepared plan memory",
            Self::ActiveTransfer | Self::ResetTransfer => {
                "the profile's ingress capacity outgrew its transfer layout"
            }
            Self::ContinuationMetadata => "the continuation grant changed without its share",
            Self::CaptureMonitor => "the capture/monitor layout outgrew its supplement",
            Self::PcmCapture | Self::RetainedPcm => "omit PCM capture or reduce its take",
            Self::RetiringOwner => "wait for the previous owner to retire",
            Self::RetainedRecording | Self::RetainedObservers => {
                "take or discard retained recordings"
            }
        }
    }
}
impl std::fmt::Display for MixedResourceOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ActiveSound => "active sound plan memory",
            Self::ActiveTransfer => "active transfer and operation rings",
            Self::SuccessorSound => "successor sound plan memory",
            Self::ContinuationMetadata => "continuation metadata",
            Self::ResetTransfer => "reset successor transfer rings",
            Self::CaptureMonitor => "note capture and monitoring supplement",
            Self::PcmCapture => "PCM capture and monitoring",
            Self::RetiringOwner => "retiring owner",
            Self::RetainedRecording => "retained note recording",
            Self::RetainedObservers => "retained observation stores",
            Self::RetainedPcm => "retained PCM capture",
        })
    }
}

/// Where a charged amount comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedChargeBasis {
    /// The compiler's three prepared-memory rows for one plan.
    CompilerReported,
    /// Checked Rust layout arithmetic for fixed rings and descriptors.
    Layout,
    /// An enforced ceiling the owner may grow to without another assessment.
    Grant,
    /// The owner's own prepared-byte accounting.
    Measured,
    /// The live charge admitted at the owner's latest assessment.
    Admitted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct MixedResourceLine {
    owner: MixedResourceOwner,
    basis: MixedChargeBasis,
    charged: PreparedBytes,
    share: PreparedBytes,
}
impl MixedResourceLine {
    pub const fn owner(&self) -> MixedResourceOwner {
        self.owner
    }
    pub const fn basis(&self) -> MixedChargeBasis {
        self.basis
    }
    pub const fn charged(&self) -> PreparedBytes {
        self.charged
    }
    /// This owner's share of the provisional budget.
    pub const fn share(&self) -> PreparedBytes {
        self.share
    }
}

/// An actionable reason the assessment refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedResourceRefusal {
    Share {
        owner: MixedResourceOwner,
        charged: PreparedBytes,
        share: PreparedBytes,
    },
    Owners {
        requested: MixedOwnerCount,
        available: MixedOwnerCount,
    },
    Budget {
        charged: PreparedBytes,
        budget: PreparedBytes,
    },
}
impl std::fmt::Display for MixedResourceRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Share {
                owner,
                charged,
                share,
            } => write!(
                f,
                "{owner} charges {charged}, over its {share} share; {}",
                owner.remedy()
            ),
            Self::Owners {
                requested,
                available,
            } => write!(
                f,
                "{requested} exceed the switch's {available}; take or discard a retained \
                 result, or wait for the previous owner to retire"
            ),
            Self::Budget { charged, budget } => write!(
                f,
                "the combined charge {charged} exceeds the provisional {budget} budget; take or \
                 discard retained results, omit PCM capture or reduce the project's plan memory"
            ),
        }
    }
}

/// Known owners whose bytes no line charges. Their presence keeps memory unqualified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedMemoryExclusion {
    /// Renderer queues, voice tables and minters outside the compiler's three rows.
    RendererInternals,
    /// Bridge staging cells, held onsets, tombstones and pedal scopes.
    BridgeInternals,
    /// Joined compiled streams and target admission metadata outside a continuation grant.
    CompiledStreams,
    /// An in-flight activation's candidate event list, bounded by the active compiled stream.
    TransportCandidates,
    /// Transient compilation, lowering and project snapshot heap.
    CompilerHeap,
    AllocatorOverhead,
    /// Switch rings, V1 scratch and retained software-controller state owned by the switch.
    SwitchInfrastructure,
    /// Bounded omission and notice text of unmeasured length.
    DiagnosticText,
    /// Host and native device buffers outside the PCM grant.
    DeviceBuffers,
}

/// Work with a CPU cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedCpuComponent {
    ActiveSound,
    SuccessorSound,
    /// Callback command/result service and staged onsets for both software sources.
    SourceTransfer,
    /// Raw publication and capture outcome reconciliation.
    NoteCapture,
    /// Callback tap copies into the owning observation store.
    ObserverTaps,
    /// Activation, Stop, continuation rebinding and reset offers.
    TransportOperations,
    /// Callback PCM monitor rendering, resampling and mixing.
    PcmMonitor,
    /// The PCM source thread, including a retained capture whose source is still live.
    PcmInput,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MixedCpuStanding {
    /// The advisory sound model's prediction over one quantum's real-time budget.
    Modelled(CostRatio),
    /// No CPU model covers this work; it is never reported as zero.
    Unmodelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct MixedCpuLine {
    component: MixedCpuComponent,
    standing: MixedCpuStanding,
}
impl MixedCpuLine {
    pub const fn component(&self) -> MixedCpuComponent {
        self.component
    }
    pub const fn standing(&self) -> MixedCpuStanding {
        self.standing
    }
}

/// Advisory only (`HOST-INV-015`): an excess warns and never refuses.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct MixedCostAssessment {
    lines: Vec<MixedCpuLine>,
    modelled_peak: CostRatio,
    budget: CostRatio,
}
impl MixedCostAssessment {
    pub fn lines(&self) -> &[MixedCpuLine] {
        &self.lines
    }
    /// The modelled sound work in one quantum: a reset's crossfade and discarded quantum
    /// render both owners; a continuation rebinds one owner and never renders both.
    /// Unmodelled lines are excluded, so this is not a total.
    pub const fn modelled_peak(&self) -> CostRatio {
        self.modelled_peak
    }
    pub const fn budget(&self) -> CostRatio {
        self.budget
    }
    pub fn exceeds_advisory(&self) -> bool {
        self.modelled_peak
            .as_f32()
            .total_cmp(&self.budget.as_f32())
            .is_gt()
    }
    pub fn unmodelled(&self) -> impl Iterator<Item = MixedCpuComponent> + '_ {
        self.lines
            .iter()
            .filter(|line| line.standing == MixedCpuStanding::Unmodelled)
            .map(|line| line.component)
    }
}

/// Why the assessment is not a production qualification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedUnqualified {
    /// The budget partitions provisional grants; production capacity is not selected.
    ProvisionalBudget,
    /// The only CPU model is the advisory V1 offline prediction.
    AdvisoryCostModel,
    PhysicalTiming,
    DeclaredCapabilities(CapabilitySource),
    UnmodelledCost(MixedCpuComponent),
    MemoryExclusion(MixedMemoryExclusion),
}

/// No constructor yields an empty reason list.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct MixedProductionStanding {
    reasons: Vec<MixedUnqualified>,
}
impl MixedProductionStanding {
    pub fn is_qualified(&self) -> bool {
        self.reasons.is_empty()
    }
    pub fn reasons(&self) -> &[MixedUnqualified] {
        &self.reasons
    }
}

/// The combined report. A refusal carries every failed check, not only the first.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct MixedResourceAssessment {
    occasion: MixedAssessmentOccasion,
    lines: Vec<MixedResourceLine>,
    charged: PreparedBytes,
    budget: PreparedBytes,
    owners: MixedOwnerCount,
    owner_slots: MixedOwnerCount,
    exclusions: Vec<MixedMemoryExclusion>,
    cost: MixedCostAssessment,
    refusals: Vec<MixedResourceRefusal>,
    production: MixedProductionStanding,
}
impl MixedResourceAssessment {
    pub const fn occasion(&self) -> MixedAssessmentOccasion {
        self.occasion
    }
    pub fn lines(&self) -> &[MixedResourceLine] {
        &self.lines
    }
    pub fn line(&self, owner: MixedResourceOwner) -> Option<&MixedResourceLine> {
        self.lines.iter().find(|line| line.owner == owner)
    }
    /// The sum of every line.
    pub const fn charged(&self) -> PreparedBytes {
        self.charged
    }
    pub const fn budget(&self) -> PreparedBytes {
        self.budget
    }
    /// The assessed live owner plus every retiring and retained owner.
    pub const fn owners(&self) -> MixedOwnerCount {
        self.owners
    }
    pub const fn owner_slots(&self) -> MixedOwnerCount {
        self.owner_slots
    }
    pub fn exclusions(&self) -> &[MixedMemoryExclusion] {
        &self.exclusions
    }
    pub const fn cost(&self) -> &MixedCostAssessment {
        &self.cost
    }
    pub fn refusals(&self) -> &[MixedResourceRefusal] {
        &self.refusals
    }
    pub const fn production(&self) -> &MixedProductionStanding {
        &self.production
    }
    pub fn admitted(&self) -> bool {
        self.refusals.is_empty()
    }
    pub(super) fn into_admitted(self) -> Result<Self, MixedPlaybackError> {
        if self.admitted() {
            Ok(self)
        } else {
            Err(MixedPlaybackError::Resources(Box::new(self)))
        }
    }
    /// The assessed live owner's lines, which it keeps while it retires.
    pub(super) fn live_charge(&self) -> Option<PreparedBytes> {
        self.lines
            .iter()
            .filter(|line| !line.owner.is_held())
            .try_fold(PreparedBytes::NONE, |sum, line| add(sum, line.charged))
    }
}
impl std::fmt::Display for MixedResourceAssessment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.admitted() {
            return write!(
                f,
                "mixed resources admitted: {} of the provisional {} budget",
                self.charged, self.budget
            );
        }
        f.write_str("mixed resources refused: ")?;
        for (index, refusal) in self.refusals.iter().enumerate() {
            if index > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{refusal}")?;
        }
        Ok(())
    }
}

/// An owner the switch holds outside the assessed live owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MixedHeldOwner {
    /// Its admitted live charge, and whether it still owns a PCM capture.
    Retiring { charge: PreparedBytes, pcm: bool },
    Retained {
        recording: PreparedBytes,
        observers: bool,
        pcm: Option<PreparedBytes>,
        pcm_live: bool,
    },
}

/// Every retiring and retained owner, with the registry's owner places.
pub(crate) struct MixedHeldOwners {
    slots: MixedOwnerCount,
    owners: Vec<MixedHeldOwner>,
}
impl MixedHeldOwners {
    pub(crate) fn new(slots: MixedOwnerCount, owners: Vec<MixedHeldOwner>) -> Self {
        Self { slots, owners }
    }
}

pub(super) enum Successor {
    Continuation(MixedSoundCharge),
    Reset(MixedSoundCharge),
}

pub(super) struct LiveOwner<'a> {
    pub(super) profile: &'a HostProfile,
    pub(super) active: MixedSoundCharge,
    pub(super) successor: Option<Successor>,
    pub(super) capture_monitor: PreparedBytes,
    pub(super) pcm: bool,
}

/// Shares of the derived provisional budget; see the combined resource admission review.
struct Budget {
    sound: PreparedBytes,
    active_transfer: PreparedBytes,
    reset_transfer: PreparedBytes,
    successor_metadata: PreparedBytes,
    retained_observers: PreparedBytes,
    live: PreparedBytes,
    total: PreparedBytes,
}

fn add(a: PreparedBytes, b: PreparedBytes) -> Option<PreparedBytes> {
    a.get().checked_add(b.get()).map(PreparedBytes::measured)
}

fn times(bytes: PreparedBytes, count: usize) -> Option<PreparedBytes> {
    u64::try_from(count)
        .ok()
        .and_then(|count| bytes.get().checked_mul(count))
        .map(PreparedBytes::measured)
}

/// One split heap ring: its places, the ring header and an `Arc` header with one pad.
fn ring<T>(places: usize) -> Option<PreparedBytes> {
    let bytes = places
        .checked_mul(size_of::<T>())?
        .checked_add(size_of::<HeapRb<T>>())?
        .checked_add(2_usize.checked_mul(size_of::<usize>())?)?
        .checked_add(align_of::<HeapRb<T>>())?;
    u64::try_from(bytes).ok().map(PreparedBytes::measured)
}

fn transfer_rings(profile: &HostProfile) -> Result<PreparedBytes, MixedPlaybackError> {
    let places = MixedTransferPlaces::new(transfer_depth(profile).ok_or_else(overflow)?);
    let commands = queue::quote::<MixedTransferCommand>(places)?.construction_backing_bound();
    let results = queue::quote::<MixedTransferResult>(places)?.construction_backing_bound();
    add(commands, results).ok_or_else(overflow)
}

impl Budget {
    fn derive(profile: &HostProfile, slots: MixedOwnerCount) -> Result<Self, MixedPlaybackError> {
        let memory = profile.limits().memory();
        let sound = add(
            add(
                memory.prepared_immutable_bytes(),
                memory.mutable_state_bytes(),
            )
            .ok_or_else(overflow)?,
            memory.buffer_scratch_bytes(),
        )
        .ok_or_else(overflow)?;
        let rings = transfer_rings(profile)?;
        Self::finish(sound, rings, slots).ok_or_else(overflow)
    }
    fn finish(sound: PreparedBytes, rings: PreparedBytes, slots: MixedOwnerCount) -> Option<Self> {
        let operation = add(
            times(ring::<Box<Request>>(1)?, 2)?,
            PreparedBytes::measured(u64::try_from(size_of::<Request>()).ok()?),
        )?;
        let active_transfer = add(rings, operation)?;
        let reset_transfer = add(
            rings,
            PreparedBytes::measured(u64::try_from(size_of::<Option<RetiredOwner>>()).ok()?),
        )?;
        let successor_metadata = CONTINUATION_BYTES.max(reset_transfer);
        let owner = super::super::live::observation::OWNER_BYTES;
        let retained_observers = times(owner, super::super::observation::CREDITS.checked_add(1)?)?;
        let live = [
            active_transfer,
            sound,
            successor_metadata,
            SUPPLEMENT_LIMIT,
            pcm::BYTES,
        ]
        .into_iter()
        .try_fold(sound, add)?;
        let retained = add(add(RECORDING_BYTES, retained_observers)?, pcm::BYTES)?;
        let total = add(live, times(retained, slots.0.checked_sub(1)?)?)?;
        Some(Self {
            sound,
            active_transfer,
            reset_transfer,
            successor_metadata,
            retained_observers,
            live,
            total,
        })
    }
}

#[cfg(test)]
thread_local! {
    static TEST_BUDGET: std::cell::Cell<Option<PreparedBytes>> = const { std::cell::Cell::new(None) };
}

/// Replace the derived total budget for assessments made on this thread inside `run`.
#[cfg(test)]
pub(crate) fn with_test_budget<R>(budget: PreparedBytes, run: impl FnOnce() -> R) -> R {
    struct Restore(Option<PreparedBytes>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_BUDGET.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(TEST_BUDGET.with(|cell| cell.replace(Some(budget))));
    run()
}

fn overflow() -> MixedPlaybackError {
    preparation("combined resource arithmetic overflow")
}

/// Cold and allocation-bounded. Arithmetic overflow refuses as a preparation error.
pub(super) fn assess(
    occasion: MixedAssessmentOccasion,
    live: &LiveOwner<'_>,
    held: &MixedHeldOwners,
) -> Result<MixedResourceAssessment, MixedPlaybackError> {
    let budget = Budget::derive(live.profile, held.slots)?;
    #[cfg(test)]
    let budget = Budget {
        total: TEST_BUDGET
            .with(std::cell::Cell::get)
            .unwrap_or(budget.total),
        ..budget
    };
    let mut lines = Vec::with_capacity(7 + 3 * held.owners.len());
    let mut push = |owner, basis, charged, share| {
        lines.push(MixedResourceLine {
            owner,
            basis,
            charged,
            share,
        });
    };
    use MixedChargeBasis as Basis;
    use MixedResourceOwner as Owner;
    push(
        Owner::ActiveSound,
        Basis::CompilerReported,
        live.active.total().ok_or_else(overflow)?,
        budget.sound,
    );
    push(
        Owner::ActiveTransfer,
        Basis::Layout,
        budget.active_transfer,
        budget.active_transfer,
    );
    let successor = match live.successor {
        None => None,
        Some(Successor::Continuation(charge)) => {
            push(
                Owner::ContinuationMetadata,
                Basis::Grant,
                CONTINUATION_BYTES,
                budget.successor_metadata,
            );
            Some(charge)
        }
        Some(Successor::Reset(charge)) => {
            push(
                Owner::ResetTransfer,
                Basis::Layout,
                budget.reset_transfer,
                budget.successor_metadata,
            );
            Some(charge)
        }
    };
    if let Some(charge) = successor {
        push(
            Owner::SuccessorSound,
            Basis::CompilerReported,
            charge.total().ok_or_else(overflow)?,
            budget.sound,
        );
    }
    push(
        Owner::CaptureMonitor,
        Basis::Grant,
        live.capture_monitor,
        SUPPLEMENT_LIMIT,
    );
    if live.pcm {
        // The native lease overhead is charged inside this grant by the capture itself.
        push(Owner::PcmCapture, Basis::Grant, pcm::BYTES, pcm::BYTES);
    }
    let mut held_pcm = false;
    let mut live_pcm_source = live.pcm;
    for owner in &held.owners {
        match *owner {
            MixedHeldOwner::Retiring { charge, pcm } => {
                push(Owner::RetiringOwner, Basis::Admitted, charge, budget.live);
                held_pcm |= pcm;
                live_pcm_source |= pcm;
            }
            MixedHeldOwner::Retained {
                recording,
                observers,
                pcm,
                pcm_live,
            } => {
                push(
                    Owner::RetainedRecording,
                    Basis::Measured,
                    recording,
                    RECORDING_BYTES,
                );
                // A failed observer return was destroyed with the processor; nothing is held.
                if observers {
                    push(
                        Owner::RetainedObservers,
                        Basis::Grant,
                        budget.retained_observers,
                        budget.retained_observers,
                    );
                }
                if let Some(bytes) = pcm {
                    push(Owner::RetainedPcm, Basis::Measured, bytes, pcm::BYTES);
                    held_pcm = true;
                }
                live_pcm_source |= pcm_live;
            }
        }
    }
    let charged = lines
        .iter()
        .try_fold(PreparedBytes::NONE, |sum, line| add(sum, line.charged))
        .ok_or_else(overflow)?;
    let owners = MixedOwnerCount(held.owners.len().checked_add(1).ok_or_else(overflow)?);

    let mut refusals: Vec<_> = lines
        .iter()
        .filter(|line| line.charged > line.share)
        .map(|line| MixedResourceRefusal::Share {
            owner: line.owner,
            charged: line.charged,
            share: line.share,
        })
        .collect();
    if owners > held.slots {
        refusals.push(MixedResourceRefusal::Owners {
            requested: owners,
            available: held.slots,
        });
    }
    if charged > budget.total {
        refusals.push(MixedResourceRefusal::Budget {
            charged,
            budget: budget.total,
        });
    }

    let mut exclusions = vec![
        MixedMemoryExclusion::RendererInternals,
        MixedMemoryExclusion::BridgeInternals,
        MixedMemoryExclusion::CompiledStreams,
        MixedMemoryExclusion::TransportCandidates,
        MixedMemoryExclusion::CompilerHeap,
        MixedMemoryExclusion::AllocatorOverhead,
        MixedMemoryExclusion::SwitchInfrastructure,
        MixedMemoryExclusion::DiagnosticText,
    ];
    if live.pcm || held_pcm {
        exclusions.push(MixedMemoryExclusion::DeviceBuffers);
    }

    let cost = cost(live, successor, live_pcm_source)?;
    let mut reasons = vec![
        MixedUnqualified::ProvisionalBudget,
        MixedUnqualified::AdvisoryCostModel,
        MixedUnqualified::PhysicalTiming,
    ];
    let source = live.profile.capabilities().source();
    if !matches!(source, CapabilitySource::Device) {
        reasons.push(MixedUnqualified::DeclaredCapabilities(source));
    }
    reasons.extend(cost.unmodelled().map(MixedUnqualified::UnmodelledCost));
    reasons.extend(
        exclusions
            .iter()
            .copied()
            .map(MixedUnqualified::MemoryExclusion),
    );
    Ok(MixedResourceAssessment {
        occasion,
        lines,
        charged,
        budget: budget.total,
        owners,
        owner_slots: held.slots,
        exclusions,
        cost,
        refusals,
        production: MixedProductionStanding { reasons },
    })
}

fn cost(
    live: &LiveOwner<'_>,
    successor: Option<MixedSoundCharge>,
    pcm_source: bool,
) -> Result<MixedCostAssessment, MixedPlaybackError> {
    let active = live.active.predicted;
    let mut lines = vec![MixedCpuLine {
        component: MixedCpuComponent::ActiveSound,
        standing: MixedCpuStanding::Modelled(active),
    }];
    let modelled_peak = match (&live.successor, successor) {
        (Some(successor), Some(charge)) => {
            lines.push(MixedCpuLine {
                component: MixedCpuComponent::SuccessorSound,
                standing: MixedCpuStanding::Modelled(charge.predicted),
            });
            match successor {
                Successor::Continuation(_) => {
                    if charge
                        .predicted
                        .as_f32()
                        .total_cmp(&active.as_f32())
                        .is_gt()
                    {
                        charge.predicted
                    } else {
                        active
                    }
                }
                Successor::Reset(_) => {
                    CostRatio::measured(active.as_f32() + charge.predicted.as_f32())
                        .map_err(preparation)?
                }
            }
        }
        _ => active,
    };
    let mut unmodelled = vec![
        MixedCpuComponent::SourceTransfer,
        MixedCpuComponent::NoteCapture,
        MixedCpuComponent::ObserverTaps,
        MixedCpuComponent::TransportOperations,
    ];
    if live.pcm {
        unmodelled.push(MixedCpuComponent::PcmMonitor);
    }
    if pcm_source {
        unmodelled.push(MixedCpuComponent::PcmInput);
    }
    lines.extend(unmodelled.into_iter().map(|component| MixedCpuLine {
        component,
        standing: MixedCpuStanding::Unmodelled,
    }));
    Ok(MixedCostAssessment {
        lines,
        modelled_peak,
        budget: live.profile.limits().cost().predicted_quantum_cost_ratio(),
    })
}

impl MixedPlayback {
    /// The latest assessment: preparation, or the latest admitted or refused transition.
    /// Admission does not publish; later preparation, such as an active loop, may decline.
    pub(crate) const fn resources(&self) -> &MixedResourceAssessment {
        &self.resources
    }
    /// A retiring owner keeps what its latest admitted assessment charged its live lines.
    pub(crate) const fn held_owner(&self) -> MixedHeldOwner {
        MixedHeldOwner::Retiring {
            charge: self.admitted_live,
            pcm: self.pcm.is_some(),
        }
    }
    /// Assess one successor against the switch's held owners. Only an arithmetic
    /// overflow is an error; a refused assessment is stored and returned as `false`.
    pub(super) fn assess_transition(
        &mut self,
        successor: Successor,
        held: &MixedHeldOwners,
    ) -> Result<bool, MixedPlaybackError> {
        let occasion = match successor {
            Successor::Continuation(_) => MixedAssessmentOccasion::Continuation,
            Successor::Reset(_) => MixedAssessmentOccasion::Reset,
        };
        let assessment = assess(
            occasion,
            &LiveOwner {
                profile: &self.profile,
                active: self.sound,
                successor: Some(successor),
                capture_monitor: self.capture_monitor_admission.reserved(),
                pcm: self.pcm.is_some(),
            },
            held,
        )?;
        let admitted = assessment.admitted();
        if admitted {
            self.admitted_live = assessment.live_charge().ok_or_else(overflow)?;
        }
        self.resources = assessment;
        Ok(admitted)
    }
    pub(super) fn refused_transition(&self) -> MixedPlaybackError {
        MixedPlaybackError::Resources(Box::new(self.resources.clone()))
    }
}

impl MixedSessionResult {
    pub(crate) fn held_owner(&self) -> MixedHeldOwner {
        MixedHeldOwner::Retained {
            recording: self.recording.bytes_reserved(),
            observers: self.observers.is_ok(),
            pcm: self.pcm.as_ref().map(MixedPcmCapture::prepared_bytes),
            pcm_live: self.pcm.as_ref().is_some_and(|pcm| !pcm.can_dispose()),
        }
    }
}
