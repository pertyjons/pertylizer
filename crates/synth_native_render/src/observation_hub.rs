//! Off-thread multi-target live observation and mixer metering hub (`ADR-0027`, `HOST-INV-019`).
//!
//! Wraps a lock-free [`TelemetryConsumer`] together with an [`ObservationMap`] so callers
//! (Mixer per-track/return/master meters, Analyze views, or headless telemetry tools) can
//! subscribe by stable authored [`ObservationTarget`] rather than compiled [`TapSlot`] indices.
//!
//! Key guarantees:
//! - **Tap-slot deduplication:** Multiple targets aliased to the same compiled [`TapSlot`]
//!   (e.g. two instrument tracks bound to one instrument channel) share a single underlying
//!   [`TelemetryHandle`] so transport slots are never wasted and every alias receives the
//!   exact same rendered frames.
//! - **Transactional plan-swap reconciliation (`sync_plan`):** Verifies the transport has
//!   handed off to `new_plan`, preserves surviving tap handles across structural live
//!   replacements, deduplicates any merged tap slots without leaking handles, reports ended
//!   and capacity-skipped targets distinctly, and can subscribe newly added mixer buses.
//! - **Explicit loss accounting (`HOST-INV-019`):** Accumulates every dropped frame reported
//!   by [`TelemetryRead::dropped`] per target alongside latest backlog (`behind_frames`).
//! - **Zero audio impact (`P05-R002`):** Runs strictly off the audio thread and never mutates
//!   project documents or rendered audio samples.

use super::observation::{ObservationMap, ObservationTarget};
use crate::analysis::{AnalysisError, LevelMeterAnalyzer, LevelMeterConfig, LevelReading};
use std::collections::BTreeMap;
use synth_engine_v2::{
    observe::{
        Decimation, ObservationGeneration, TapMetadata, TelemetryConsumer, TelemetryHandle,
        TelemetryRead, TelemetryRefused,
    },
    plan::{CompiledPlan, PlanId, TapSlot},
    quantities::ChannelLayout,
    time::FrameCount,
};
use thiserror::Error;

/// Failure returned when configuring or updating a [`LiveObservationHub`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ObservationHubError {
    /// Requested authored target does not exist in the current compiled plan's [`ObservationMap`].
    #[error("observation target is unavailable in the active plan: {0:?}")]
    TargetUnavailable(ObservationTarget),
    /// Requested authored target is already subscribed on this hub.
    #[error("observation target is already subscribed: {0:?}")]
    AlreadySubscribed(ObservationTarget),
    /// Supplied [`ObservationMap`] or [`TelemetryConsumer`] does not match the supplied [`CompiledPlan`].
    #[error("observation plan mismatch: expected {expected}, actual {actual}")]
    PlanMismatch { expected: PlanId, actual: PlanId },
    /// Transport ring frame count cannot be represented as a stereo scratch buffer in memory.
    #[error("telemetry ring size {frames:?} is not representable as a scratch buffer")]
    RingUnrepresentable { frames: FrameCount },
    /// Underlying lock-free telemetry transport refused the subscription.
    #[error(transparent)]
    Telemetry(#[from] TelemetryRefused),
    /// Invalid off-thread level meter configuration.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
}

/// Cumulative transport status and loss accounting for one subscribed [`ObservationTarget`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct TargetTelemetryStatus {
    pub plan: PlanId,
    pub generation: ObservationGeneration,
    pub metadata: TapMetadata,
    pub decimation: Decimation,
    pub ended: bool,
    pub frames_read: FrameCount,
    pub dropped_frames: FrameCount,
    pub behind_frames: FrameCount,
}

/// Point-in-time stereo level reading and telemetry status for one [`ObservationTarget`].
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct TargetMeterSnapshot {
    pub target: ObservationTarget,
    pub reading: LevelReading,
    pub status: TargetTelemetryStatus,
}

/// Outcome of subscribing to all mixer track, return, and master buses in an [`ObservationMap`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[must_use]
pub struct MixerSubscriptionReport {
    pub subscribed: Vec<ObservationTarget>,
    pub skipped_capacity: Vec<ObservationTarget>,
}

/// Outcome of reconciling a [`LiveObservationHub`] after a running structural plan replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct PlanSyncReport {
    pub plan: PlanId,
    pub retained: Vec<ObservationTarget>,
    pub ended: Vec<ObservationTarget>,
    pub subscribed: Vec<ObservationTarget>,
    pub skipped_capacity: Vec<ObservationTarget>,
}

/// Canonical `Ord` wrapper around [`TapSlot`] so slot maps stay strictly typed by `(plan, index)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TapSlotKey(TapSlot);

impl TapSlotKey {
    const fn slot(self) -> TapSlot {
        self.0
    }
}

impl Ord for TapSlotKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.0.plan().as_u64(), self.0.index()).cmp(&(other.0.plan().as_u64(), other.0.index()))
    }
}

impl PartialOrd for TapSlotKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

struct SharedSlotHandle {
    handle: TelemetryHandle,
    decimation: Decimation,
    ref_count: usize,
}

struct TargetEntry {
    slot: Option<TapSlot>,
    meter: LevelMeterAnalyzer,
    status: TargetTelemetryStatus,
}

/// Off-thread multi-target telemetry consumer and per-track/bus stereo meter bank.
#[must_use]
pub struct LiveObservationHub {
    consumer: TelemetryConsumer,
    plan_id: PlanId,
    map: ObservationMap,
    meter_config: LevelMeterConfig,
    /// One shared `TelemetryHandle` per distinct compiled `TapSlot` in the active plan.
    slot_handles: BTreeMap<TapSlotKey, SharedSlotHandle>,
    /// Per-authored-target meter and loss state in canonical key order.
    targets: BTreeMap<ObservationTarget, TargetEntry>,
    /// Preallocated interleaved read scratch (`ring_frames * 2`), reused across every poll.
    scratch: Vec<f32>,
}

impl LiveObservationHub {
    /// Construct a hub bound to `consumer`, `plan`, and `map` using `meter_config` for all
    /// subscribed target meters.
    pub fn new(
        consumer: TelemetryConsumer,
        plan: &CompiledPlan,
        map: ObservationMap,
        meter_config: LevelMeterConfig,
    ) -> Result<Self, ObservationHubError> {
        if map.plan_id() != plan.id() {
            return Err(ObservationHubError::PlanMismatch {
                expected: plan.id(),
                actual: map.plan_id(),
            });
        }
        let consumer_plan = consumer.active_plan();
        if consumer_plan != plan.id() {
            return Err(ObservationHubError::PlanMismatch {
                expected: plan.id(),
                actual: consumer_plan,
            });
        }
        // Validate meter config up front so later subscriptions cannot fail unexpectedly.
        let _ = LevelMeterAnalyzer::new(meter_config)?;
        let ring_frames_fc = consumer.ring_frames();
        let ring_frames = ring_frames_fc
            .as_usize()
            .filter(|&frames| frames > 0)
            .ok_or(ObservationHubError::RingUnrepresentable {
                frames: ring_frames_fc,
            })?;
        let scratch_len =
            ring_frames
                .checked_mul(2)
                .ok_or(ObservationHubError::RingUnrepresentable {
                    frames: ring_frames_fc,
                })?;
        Ok(Self {
            consumer,
            plan_id: plan.id(),
            map,
            meter_config,
            slot_handles: BTreeMap::new(),
            targets: BTreeMap::new(),
            scratch: vec![0.0_f32; scratch_len],
        })
    }

    pub const fn active_plan(&self) -> PlanId {
        self.plan_id
    }

    pub fn observation_map(&self) -> &ObservationMap {
        &self.map
    }

    /// Number of occupied lock-free transport slots (deduplicated across aliased targets).
    pub fn active_slot_count(&self) -> usize {
        self.consumer.active_count()
    }

    pub fn slot_capacity(&self) -> usize {
        self.consumer.slot_capacity()
    }

    pub fn subscribed_targets(&self) -> impl Iterator<Item = &ObservationTarget> {
        self.targets.keys()
    }

    /// Subscribe to a single authored [`ObservationTarget`] on `plan` with `decimation`.
    ///
    /// If another subscribed target already owns the same compiled [`TapSlot`], this target
    /// shares that underlying transport handle without consuming an extra slot.
    pub fn subscribe(
        &mut self,
        plan: &CompiledPlan,
        target: ObservationTarget,
        decimation: Decimation,
    ) -> Result<(), ObservationHubError> {
        if plan.id() != self.plan_id {
            return Err(ObservationHubError::PlanMismatch {
                expected: self.plan_id,
                actual: plan.id(),
            });
        }
        if self.targets.contains_key(&target) {
            return Err(ObservationHubError::AlreadySubscribed(target));
        }
        let slot = self
            .map
            .resolve(&target)
            .ok_or_else(|| ObservationHubError::TargetUnavailable(target.clone()))?;
        let metadata = self
            .map
            .metadata(&target)
            .ok_or_else(|| ObservationHubError::TargetUnavailable(target.clone()))?;
        let meter = LevelMeterAnalyzer::new(self.meter_config)?;

        let slot_key = TapSlotKey(slot);
        if let Some(shared) = self.slot_handles.get_mut(&slot_key) {
            shared.ref_count += 1;
        } else {
            let handle = self.consumer.subscribe(plan, slot, decimation)?;
            self.slot_handles.insert(
                slot_key,
                SharedSlotHandle {
                    handle,
                    decimation,
                    ref_count: 1,
                },
            );
        }

        let effective_decimation = self
            .slot_handles
            .get(&slot_key)
            .map_or(decimation, |s| s.decimation);
        let status = TargetTelemetryStatus {
            plan: self.plan_id,
            generation: self.consumer.generation(),
            metadata,
            decimation: effective_decimation,
            ended: false,
            frames_read: FrameCount::ZERO,
            dropped_frames: FrameCount::ZERO,
            behind_frames: FrameCount::ZERO,
        };
        self.targets.insert(
            target,
            TargetEntry {
                slot: Some(slot),
                meter,
                status,
            },
        );
        Ok(())
    }

    /// Unsubscribe `target`, releasing its underlying transport slot once no aliased target
    /// still references it.
    pub fn unsubscribe(&mut self, target: &ObservationTarget) -> bool {
        let Some(entry) = self.targets.remove(target) else {
            return false;
        };
        if let Some(slot) = entry.slot {
            self.release_slot_ref(TapSlotKey(slot));
        }
        true
    }

    /// Subscribe to every mixer bus target present in the active [`ObservationMap`]:
    /// all `TrackChannel`s, `ReturnBus`es, and `MasterBus` (in canonical order).
    ///
    /// Targets that cannot fit in the remaining transport slot capacity are reported in
    /// [`MixerSubscriptionReport::skipped_capacity`] instead of failing already-subscribed buses.
    pub fn subscribe_mixer_buses(
        &mut self,
        plan: &CompiledPlan,
        decimation: Decimation,
    ) -> Result<MixerSubscriptionReport, ObservationHubError> {
        if plan.id() != self.plan_id {
            return Err(ObservationHubError::PlanMismatch {
                expected: self.plan_id,
                actual: plan.id(),
            });
        }
        let candidates: Vec<ObservationTarget> = self
            .map
            .targets()
            .filter(|&(target, _)| {
                matches!(
                    target,
                    ObservationTarget::TrackChannel { .. }
                        | ObservationTarget::ReturnBus { .. }
                        | ObservationTarget::MasterBus { .. }
                )
            })
            .map(|(target, _)| target.clone())
            .collect();

        let mut report = MixerSubscriptionReport::default();
        for target in candidates {
            if self.targets.contains_key(&target) {
                continue;
            }
            match self.subscribe(plan, target.clone(), decimation) {
                Ok(()) => report.subscribed.push(target),
                Err(ObservationHubError::Telemetry(TelemetryRefused::PoolFull { .. })) => {
                    report.skipped_capacity.push(target);
                }
                Err(err) => return Err(err),
            }
        }
        Ok(report)
    }

    /// Reconcile subscribed targets after a structural live plan replacement
    /// (`ArrangementPlayback::replace_running` or `PatternLoopPlayback::replace_running`).
    ///
    /// Verifies that `new_map` and the underlying [`TelemetryConsumer`] both match `new_plan`
    /// before mutating any state. Surviving tap handles stay attached across the transport's
    /// atomic `ObservationMap::remap_slot` handoff, duplicate remappings are deduplicated
    /// cleanly, removed targets are marked `ended = true`, and capacity-skipped targets are
    /// reported strictly in `skipped_capacity` (never duplicated in `ended`).
    pub fn sync_plan(
        &mut self,
        new_plan: &CompiledPlan,
        new_map: ObservationMap,
        subscribe_new_mixer_buses: Option<Decimation>,
    ) -> Result<PlanSyncReport, ObservationHubError> {
        if new_map.plan_id() != new_plan.id() {
            return Err(ObservationHubError::PlanMismatch {
                expected: new_plan.id(),
                actual: new_map.plan_id(),
            });
        }
        let consumer_plan = self.consumer.active_plan();
        if consumer_plan != new_plan.id() {
            return Err(ObservationHubError::PlanMismatch {
                expected: new_plan.id(),
                actual: consumer_plan,
            });
        }

        // Remap surviving handles according to `ObservationMap::remap_slot` and collect
        // unmapped or collapsed duplicate handles for clean pool release.
        let mut remapped_handles: BTreeMap<TapSlotKey, SharedSlotHandle> = BTreeMap::new();
        let mut stale_handles: Vec<TelemetryHandle> = Vec::new();
        let old_handles = std::mem::take(&mut self.slot_handles);
        for (old_key, shared) in old_handles {
            if let Some(dest) = self.map.remap_slot(old_key.slot(), &new_map) {
                let dest_key = TapSlotKey(dest);
                if let std::collections::btree_map::Entry::Vacant(slot) =
                    remapped_handles.entry(dest_key)
                {
                    slot.insert(SharedSlotHandle {
                        handle: shared.handle,
                        decimation: shared.decimation,
                        ref_count: 0,
                    });
                } else {
                    // Two old slots collapsed onto one destination slot: keep the first handle
                    // and retire the duplicate so no consumer pool slot leaks.
                    stale_handles.push(shared.handle);
                }
            } else {
                stale_handles.push(shared.handle);
            }
        }
        // Release slots that did not survive handoff; `unsubscribe` returning `false` means
        // the transport already retired that slot, which is harmless during cleanup.
        for handle in stale_handles {
            let _already_retired_or_freed = self.consumer.unsubscribe(handle);
        }

        self.map = new_map;
        self.plan_id = new_plan.id();

        let mut retained = Vec::new();
        let mut ended = Vec::new();
        let mut needs_fresh_subscribe: Vec<(ObservationTarget, TapSlot, Decimation)> = Vec::new();

        for (target, entry) in &mut self.targets {
            if let Some(next_slot) = self.map.resolve(target) {
                let next_key = TapSlotKey(next_slot);
                if let Some(shared) = remapped_handles.get_mut(&next_key) {
                    shared.ref_count += 1;
                    entry.slot = Some(next_slot);
                    entry.status.plan = self.plan_id;
                    entry.status.generation = self.consumer.generation();
                    if let Some(meta) = self.map.metadata(target) {
                        entry.status.metadata = meta;
                    }
                    entry.status.ended = false;
                    retained.push(target.clone());
                } else {
                    // Target exists in `new_map` on a slot not carried by handoff (e.g. a
                    // TrackChannel rebound to a different instrument); subscribe it freshly below.
                    let dec = entry.status.decimation;
                    entry.slot = None;
                    needs_fresh_subscribe.push((target.clone(), next_slot, dec));
                }
            } else {
                entry.slot = None;
                entry.status.plan = self.plan_id;
                entry.status.generation = self.consumer.generation();
                entry.status.ended = true;
                ended.push(target.clone());
            }
        }

        // Prune any remapped handle whose ref_count stayed zero (all targets unmapped from it).
        remapped_handles.retain(|_, shared| {
            if shared.ref_count == 0 {
                // Returning `false` only occurs if already unsubscribed; safe during pruning.
                let _already_retired_or_freed = self.consumer.unsubscribe(shared.handle);
                false
            } else {
                true
            }
        });
        self.slot_handles = remapped_handles;

        let mut skipped_capacity = Vec::new();
        for (target, next_slot, decimation) in needs_fresh_subscribe {
            let next_key = TapSlotKey(next_slot);
            let attached = if let Some(shared) = self.slot_handles.get_mut(&next_key) {
                shared.ref_count += 1;
                true
            } else {
                match self.consumer.subscribe(new_plan, next_slot, decimation) {
                    Ok(handle) => {
                        self.slot_handles.insert(
                            next_key,
                            SharedSlotHandle {
                                handle,
                                decimation,
                                ref_count: 1,
                            },
                        );
                        true
                    }
                    Err(TelemetryRefused::PoolFull { .. }) => {
                        skipped_capacity.push(target.clone());
                        false
                    }
                    Err(err) => return Err(ObservationHubError::Telemetry(err)),
                }
            };
            if let Some(entry) = self.targets.get_mut(&target) {
                entry.status.plan = self.plan_id;
                entry.status.generation = self.consumer.generation();
                if attached {
                    entry.slot = Some(next_slot);
                    if let Some(meta) = self.map.metadata(&target) {
                        entry.status.metadata = meta;
                    }
                    entry.status.ended = false;
                    retained.push(target);
                } else {
                    // Reported exclusively in `skipped_capacity` (not `ended`) because the
                    // target still exists in `new_map` but could not obtain a pool slot.
                    entry.slot = None;
                    entry.status.ended = true;
                }
            }
        }

        let mut subscribed = Vec::new();
        if let Some(decimation) = subscribe_new_mixer_buses {
            let mixer_report = self.subscribe_mixer_buses(new_plan, decimation)?;
            subscribed.extend(mixer_report.subscribed);
            skipped_capacity.extend(mixer_report.skipped_capacity);
        }

        Ok(PlanSyncReport {
            plan: self.plan_id,
            retained,
            ended,
            subscribed,
            skipped_capacity,
        })
    }

    /// Drain all active transport handles into the preallocated scratch buffer, update every
    /// subscribed target's [`LevelMeterAnalyzer`] and loss counters, and return snapshots in
    /// canonical [`ObservationTarget`] order.
    pub fn poll_meters(&mut self) -> Vec<TargetMeterSnapshot> {
        let slot_keys: Vec<(TapSlot, TelemetryHandle)> = self
            .slot_handles
            .iter()
            .map(|(key, shared)| (key.slot(), shared.handle))
            .collect();

        for (slot, handle) in slot_keys {
            let Some(read) = self.consumer.read(handle, &mut self.scratch) else {
                continue;
            };
            let sample_count = read_sample_count(read, self.scratch.len());
            // Split borrow: copy slice length and update every aliased target from `scratch`.
            let scratch_ptr = &self.scratch[..sample_count];
            apply_read_to_targets(&mut self.targets, slot, read, scratch_ptr);
        }

        self.targets
            .iter()
            .map(|(target, entry)| TargetMeterSnapshot {
                target: target.clone(),
                reading: entry.meter.reading(),
                status: entry.status,
            })
            .collect()
    }

    /// Drain raw or decimated samples for `target` directly into `into` (for off-thread
    /// oscilloscope, spectrum, spectrogram, vectorscope, or tuner analyzers) while keeping
    /// all targets aliased to that tap slot's level meters and loss counters up to date.
    pub fn poll_target_samples(
        &mut self,
        target: &ObservationTarget,
        into: &mut [f32],
    ) -> Option<TelemetryRead> {
        let slot = self.targets.get(target)?.slot?;
        let handle = self.slot_handles.get(&TapSlotKey(slot))?.handle;
        let read = self.consumer.read(handle, into)?;
        let sample_count = read_sample_count(read, into.len());
        apply_read_to_targets(&mut self.targets, slot, read, &into[..sample_count]);
        Some(read)
    }

    /// Borrow the latest metered snapshot for `target` without polling the transport.
    #[must_use]
    pub fn meter(&self, target: &ObservationTarget) -> Option<TargetMeterSnapshot> {
        let entry = self.targets.get(target)?;
        Some(TargetMeterSnapshot {
            target: target.clone(),
            reading: entry.meter.reading(),
            status: entry.status,
        })
    }

    /// Clear clip flags and peak-hold values across all subscribed meters.
    pub fn clear_peaks_and_clips(&mut self) {
        for entry in self.targets.values_mut() {
            entry.meter.clear_peaks_and_clips();
        }
    }

    fn release_slot_ref(&mut self, slot_key: TapSlotKey) {
        if let Some(shared) = self.slot_handles.get_mut(&slot_key) {
            shared.ref_count = shared.ref_count.saturating_sub(1);
            if shared.ref_count == 0
                && let Some(removed) = self.slot_handles.remove(&slot_key)
            {
                // Returning `false` only occurs if already retired/unsubscribed; safe on release.
                let _already_retired_or_freed = self.consumer.unsubscribe(removed.handle);
            }
        }
    }
}

fn read_sample_count(read: TelemetryRead, buf_len: usize) -> usize {
    let frames = read.frames.as_usize().unwrap_or(0);
    let channels = read.metadata.layout.channels();
    frames.saturating_mul(channels).min(buf_len)
}

fn apply_read_to_targets(
    targets: &mut BTreeMap<ObservationTarget, TargetEntry>,
    slot: TapSlot,
    read: TelemetryRead,
    samples: &[f32],
) {
    for entry in targets.values_mut() {
        if entry.slot != Some(slot) {
            continue;
        }
        if !samples.is_empty() {
            match read.metadata.layout {
                ChannelLayout::Mono => entry.meter.push_mono(samples),
                ChannelLayout::Stereo => entry.meter.push_interleaved_stereo(samples),
            }
        }
        entry.status.plan = read.plan;
        entry.status.generation = read.generation;
        entry.status.metadata = read.metadata;
        entry.status.decimation = read.decimation;
        entry.status.ended = read.ended;
        entry.status.frames_read = FrameCount::new(
            entry
                .status
                .frames_read
                .as_u64()
                .saturating_add(read.frames.as_u64()),
        );
        entry.status.dropped_frames = FrameCount::new(
            entry
                .status
                .dropped_frames
                .as_u64()
                .saturating_add(read.dropped.as_u64()),
        );
        entry.status.behind_frames = read.behind;
    }
}
