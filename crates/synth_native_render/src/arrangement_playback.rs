//! Real-time streaming arrangement playback with live parameter updates and
//! seamless Q-frame crossfade replacement on structural edits.

use super::live_parameters::{LiveParameterTable, LiveParameterTarget, ParameterValue};
use super::observation::ObservationMap;
use super::{offline_export, preparation, selected_sources};
use crate::owned_patch::{MixPolicy, compile, sources};
use std::collections::BTreeMap;
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::{
    host::{
        live::{LiveInputError, UpdateStatus, UpdateVersion},
        session::{
            PlaybackState, SessionCommandCapacity, SessionLimits, SessionOutcome,
            transfer::{
                PreparedSessionCommand, SessionAudio, SessionControl, SessionTransferLimits,
                replacement::{
                    ObservationAdmission, PlanReplacementOutcome, PreparedPlanReplacement,
                    RunningEditMode, RunningReplacementRequest,
                },
            },
        },
    },
    observe::{ObservationSubscriptions, TelemetryConsumer, TelemetryTransport},
    plan::CompiledPlan,
    profile::HostProfile,
    quantities::{ChannelLayout, EventCount, PreparedBytes, TapCount},
    render::AudioBlockMut,
    schedule::exact::AdmittedExactCompiledStream,
    tempo::{MusicalTick, TempoMap},
    time::{FrameCount, PlanPosition, QUANTUM_FRAMES, SampleTime},
};
use synth_project_v2::{
    authoring::{
        jobs::{JobError, JobStage},
        revision::ProjectSnapshot,
    },
    automation::SongTick,
};

const PARAM_BUDGET: PreparedBytes = PreparedBytes::measured(4 << 20);
const OBSERVATION_HANDOFF_BUDGET: PreparedBytes = PreparedBytes::measured(1 << 20);
const REPLACEMENT_TIMELINE_LIMIT: u32 = 131_072;

fn rendering(reason: impl std::fmt::Display) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: reason.to_string(),
    }
}

fn align_up_quantum(frames: u64) -> Result<u64, JobError> {
    let q = u64::from(QUANTUM_FRAMES);
    frames
        .checked_add(q - 1)
        .map(|n| (n / q) * q)
        .ok_or(JobError::Limit("playback quantum alignment"))
}

fn session_transfers() -> Result<SessionTransferLimits, JobError> {
    Ok(SessionTransferLimits {
        session: SessionLimits {
            commands: SessionCommandCapacity::new(8).map_err(preparation)?,
            command_bytes: PreparedBytes::limit(1 << 20).map_err(preparation)?,
        },
        control_bytes: PreparedBytes::limit(128 << 20).map_err(preparation)?,
    })
}

/// Outcome of a single streamed `ArrangementPlayback::render` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ArrangementProgress {
    /// Current musical playhead corresponding to rendered output.
    pub position: SongTick,
    /// `true` once a non-looping arrangement has finished draining its final frames.
    pub finished: bool,
    /// Reports when a queued running replacement finished installing or was refused.
    pub replacement: Option<ReplacementStatus>,
}

/// Result of an in-flight running plan replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplacementStatus {
    Installed,
    Refused,
}

/// Result of attempting to queue a running replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceAttempt {
    /// Candidate compiled and queued for the next quantum boundary fade.
    Queued,
    /// Session currently has an in-flight transport or replacement transition; retry later.
    Busy,
}

/// Off-audio compiled arrangement candidate that can be built on a background thread
/// and handed to [`ArrangementPlayback::replace_running_compiled`] without stalling
/// paced audio production.
#[must_use]
pub struct PreparedArrangementProgram {
    plan: std::sync::Arc<CompiledPlan>,
    stream: AdmittedExactCompiledStream,
    clock: TempoMap,
    end_tick: SongTick,
    end_frame: FrameCount,
    params: LiveParameterTable,
    observation: ObservationMap,
    host: HostProfile,
    rate: DeviceSampleRate,
}

impl PreparedArrangementProgram {
    /// Compile `snapshot` off-audio for `rate` without touching any active playback session.
    pub fn compile(
        snapshot: &ProjectSnapshot,
        rate: DeviceSampleRate,
    ) -> Result<Box<Self>, JobError> {
        let end_tick = offline_export::arrangement_end(snapshot)?;
        let (host, request) = offline_export::request(snapshot, rate, end_tick)?;
        let placements = selected_sources(snapshot, &request)?;
        let program = compile(
            snapshot,
            &placements,
            host,
            request.limits,
            MixPolicy::FloatHeadroom,
        )
        .map_err(preparation)?;
        if program.dispositions().len() > request.qualifications.get() {
            return Err(JobError::Limit("native result qualifications"));
        }
        let clock = sources::tempo(snapshot, host, request.limits.clock).map_err(preparation)?;
        let end_frame = FrameCount::new(
            clock
                .position_of(MusicalTick::new(end_tick.as_u64()))
                .map_err(preparation)?
                .as_u64(),
        );
        if end_frame.as_u64() == 0 {
            return Err(preparation("arrangement has zero frames"));
        }
        let params = LiveParameterTable::for_program(snapshot, &program, rate);
        let observation = ObservationMap::for_program(snapshot, &program);
        let plan = std::sync::Arc::clone(program.shared_plan());
        let stream = program.notes().stream().try_copy().map_err(preparation)?;
        Ok(Box::new(Self {
            plan,
            stream,
            clock,
            end_tick,
            end_frame,
            params,
            observation,
            host,
            rate,
        }))
    }

    /// Compiled Sound Core render plan backing this arrangement program.
    #[must_use]
    pub fn plan(&self) -> &CompiledPlan {
        &self.plan
    }

    /// Resolved observation tap map for this compiled arrangement.
    pub fn observation(&self) -> &ObservationMap {
        &self.observation
    }
}

/// Result of attempting to install a pre-compiled candidate on [`ArrangementPlayback`].
pub enum ReplaceCompiledAttempt {
    /// Candidate queued for the next quantum boundary fade.
    Queued,
    /// Session currently has an in-flight transport or replacement transition; returns the
    /// compiled candidate so the caller can retry on the next block without recompiling.
    Busy(Box<PreparedArrangementProgram>),
}

enum DeferredOverride {
    /// Override from `replace_running` that could not fit quantum 1; allocates a monotonic
    /// version when published right after installation.
    Unversioned(ParameterValue),
    /// Intervening live edit accepted via `set_parameter` while the replacement was queued
    /// (before fade start); keeps the exact `UpdateVersion` returned to the caller.
    Versioned {
        version: UpdateVersion,
        value: ParameterValue,
    },
}

#[derive(Clone, Copy)]
struct ActiveOverride {
    value: ParameterValue,
    /// Latest version returned to the caller by `set_parameter`, distinct from internal
    /// replay versions published during seek/loop wrap.
    caller_version: Option<UpdateVersion>,
    /// Prior caller version already confirmed or superseded, so `applied_parameter` never
    /// exposes an unrequested internal replay version.
    prev_caller_version: Option<UpdateVersion>,
}

impl ActiveOverride {
    const fn seeded(value: ParameterValue) -> Self {
        Self {
            value,
            caller_version: None,
            prev_caller_version: None,
        }
    }

    fn record_caller(
        existing: Option<Self>,
        value: ParameterValue,
        version: UpdateVersion,
        already_confirmed: Option<UpdateVersion>,
    ) -> Self {
        let prev = existing.and_then(|prior| {
            prior
                .caller_version
                .filter(|v| already_confirmed.is_some_and(|raw| raw >= *v))
                .or(prior.prev_caller_version)
        });
        Self {
            value,
            caller_version: Some(version),
            prev_caller_version: prev,
        }
    }
}

struct PendingReplacement {
    candidate: Box<PreparedPlanReplacement>,
    fading: bool,
    fade_remaining: usize,
    fade_musical_pos: u64,
    plan: std::sync::Arc<CompiledPlan>,
    clock: TempoMap,
    end_tick: SongTick,
    end_frame: FrameCount,
    params: LiveParameterTable,
    observation: ObservationMap,
    param_warning: Option<String>,
    /// Active overrides that must persist across future seeks/loops once installed.
    active_overrides: BTreeMap<LiveParameterTarget, ActiveOverride>,
    /// Overrides to publish on the successor immediately upon installation.
    deferred_overrides: BTreeMap<LiveParameterTarget, DeferredOverride>,
}

/// Live, streaming arrangement owner driven block-by-block on a single cold worker thread.
/// Unlike [`super::ArrangementPreview`], this renders on demand with zero full-song PCM buffer,
/// supports live quantum-rate parameter edits without recompilation, and swaps in compiled
/// structural edits with a one-quantum crossfade while retaining the incumbent plan on error.
#[must_use]
pub struct ArrangementPlayback {
    control: SessionControl,
    audio: SessionAudio,
    plan: std::sync::Arc<CompiledPlan>,
    clock: TempoMap,
    end_tick: SongTick,
    end_frame: FrameCount,
    rate: DeviceSampleRate,
    host: HostProfile,
    transfers: SessionTransferLimits,
    params: LiveParameterTable,
    observation: ObservationMap,
    observers: Option<ObservationSubscriptions>,
    param_warning: Option<String>,
    version: Option<UpdateVersion>,
    /// Live overrides currently active on the playing session, republished after any
    /// `prepare_play_at` activation (seek or loop wrap) so `catch_up` cannot clobber them.
    active_overrides: BTreeMap<LiveParameterTarget, ActiveOverride>,
    pending_replacement: Option<PendingReplacement>,
    /// Total audio frames pulled from `self.audio` (including discarded loop-overshoot carry).
    /// Satisfies `audio_frames_pulled + carry_frames == audio.clock() + QUANTUM_FRAMES`.
    audio_frames_pulled: u64,
    /// Value of `audio_frames_pulled` where `active_start_frame` begins.
    active_origin_output: u64,
    active_start_frame: u64,
    /// Latest seek requested while transport was busy; coalesces rapid scrubs and dispatches
    /// at the next eligible quantum boundary.
    requested_seek: Option<SongTick>,
    /// Pending jump (seek) scheduled for a future quantum boundary.
    pending_jump: Option<(u64, u64)>,
    finished: bool,
    retired: bool,
}

fn next_version(current: Option<UpdateVersion>) -> Result<UpdateVersion, JobError> {
    let next = current
        .map_or(0, UpdateVersion::as_u64)
        .checked_add(1)
        .ok_or(JobError::Limit("arrangement parameter version"))?;
    UpdateVersion::new(next).map_err(rendering)
}

impl ArrangementPlayback {
    /// Compile and arm a live streaming arrangement starting at bar 1 (`SongTick::new(0)`).
    pub fn prepare(snapshot: &ProjectSnapshot, rate: DeviceSampleRate) -> Result<Self, JobError> {
        let compiled = PreparedArrangementProgram::compile(snapshot, rate)?;
        Self::prepare_compiled(compiled)
    }

    /// Arm a live streaming arrangement from an off-thread [`PreparedArrangementProgram`].
    pub fn prepare_compiled(compiled: Box<PreparedArrangementProgram>) -> Result<Self, JobError> {
        let PreparedArrangementProgram {
            plan,
            stream,
            clock,
            end_tick,
            end_frame,
            mut params,
            observation,
            host,
            rate,
        } = *compiled;
        let transfers = session_transfers()?;
        let active_plan = std::sync::Arc::clone(&plan);
        let (mut control, mut audio) =
            SessionControl::prepare_exact(plan, stream, host, transfers).map_err(preparation)?;

        let mut param_warning = None;
        if !params.is_empty()
            && let Err(error) = audio.prepare_parameters(params.slots(), PARAM_BUDGET)
        {
            params.clear();
            param_warning = Some(format!("Live arrangement parameters unavailable: {error}"));
        }

        let play = control
            .prepare_play(SampleTime::ZERO)
            .map_err(preparation)?;
        audio
            .enqueue(play)
            .map_err(|(_, error)| preparation(error))?;

        Ok(Self {
            control,
            audio,
            plan: active_plan,
            clock,
            end_tick,
            end_frame,
            rate,
            host,
            transfers,
            params,
            observation,
            observers: None,
            param_warning,
            version: None,
            active_overrides: BTreeMap::new(),
            pending_replacement: None,
            audio_frames_pulled: 0,
            active_origin_output: u64::from(QUANTUM_FRAMES),
            active_start_frame: 0,
            requested_seek: None,
            pending_jump: None,
            finished: false,
            retired: false,
        })
    }

    pub const fn rate(&self) -> DeviceSampleRate {
        self.rate
    }

    pub const fn end_tick(&self) -> SongTick {
        self.end_tick
    }

    pub const fn end_frame(&self) -> FrameCount {
        self.end_frame
    }

    pub fn parameter_warning(&self) -> Option<&str> {
        self.param_warning.as_deref()
    }

    /// Compiled Sound Core plan currently active on this arrangement playback session.
    ///
    /// While a running replacement crossfade is active, returns the incoming successor plan
    /// so new telemetry subscriptions align with the already-switched producer.
    #[must_use]
    pub fn plan(&self) -> &CompiledPlan {
        match &self.pending_replacement {
            Some(pending) if pending.fading => &pending.plan,
            _ => &self.plan,
        }
    }

    /// Resolved authored-to-tap map for the currently active arrangement plan.
    ///
    /// While a running replacement crossfade is active, returns the incoming successor map.
    pub fn observation(&self) -> &ObservationMap {
        match &self.pending_replacement {
            Some(pending) if pending.fading => &pending.observation,
            _ => &self.observation,
        }
    }

    /// Arm lock-free cross-thread telemetry streaming over this session's declared taps.
    ///
    /// Returns the non-real-time [`TelemetryConsumer`] that can subscribe, unsubscribe, and
    /// read decimated tap frames concurrently while [`Self::render`] runs. Survives running
    /// structural plan replacements automatically.
    pub fn enable_telemetry(
        &mut self,
        slot_capacity: TapCount,
    ) -> Result<TelemetryConsumer, JobError> {
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot enable telemetry while a plan replacement is in flight",
            ));
        }
        let mut store =
            ObservationSubscriptions::prepare(&self.host, &self.plan).map_err(preparation)?;
        let (producer, consumer) =
            TelemetryTransport::prepare(&self.host, &self.plan, slot_capacity)
                .map_err(preparation)?;
        store.attach_telemetry(producer);
        self.observers = Some(store);
        Ok(consumer)
    }

    fn active_params(&self) -> &LiveParameterTable {
        match &self.pending_replacement {
            Some(pending) if pending.fading => &pending.params,
            _ => &self.params,
        }
    }

    pub fn live_targets(&self) -> impl Iterator<Item = &LiveParameterTarget> {
        self.active_params().targets()
    }

    pub fn has_live_target(&self, target: &LiveParameterTarget) -> bool {
        self.active_params().entry(target).is_some()
    }

    fn raw_applied_parameter(&self, target: &LiveParameterTarget) -> Option<UpdateVersion> {
        let entry = self.active_params().entry(target)?;
        let mut earliest: Option<UpdateVersion> = None;
        for &slot in &entry.slots {
            let applied = self.audio.applied_parameter(slot)?;
            earliest = Some(match earliest {
                Some(current) => current.min(applied),
                None => applied,
            });
        }
        earliest
    }

    /// Publish a live quantum-rate parameter edit without recompiling the arrangement.
    /// Edits made while a running replacement is queued or fading are preserved across
    /// installation with strictly monotonic acknowledgement versions.
    pub fn set_parameter(
        &mut self,
        target: &LiveParameterTarget,
        value: ParameterValue,
    ) -> Result<UpdateVersion, JobError> {
        let already_confirmed = self.raw_applied_parameter(target);
        if let Some(pending) = self.pending_replacement.as_mut() {
            if pending.fading {
                let (slots, param_value) = pending.params.validate_value(target, value)?;
                let version = next_version(self.version)?;
                for &slot in slots {
                    let _superseded = self
                        .audio
                        .update_parameter(slot, version, param_value)
                        .map_err(rendering)?;
                }
                self.version = Some(version);
                let existing = pending.active_overrides.get(target).copied();
                pending.active_overrides.insert(
                    target.clone(),
                    ActiveOverride::record_caller(
                        existing,
                        param_value,
                        version,
                        already_confirmed,
                    ),
                );
                pending.deferred_overrides.remove(target);
                return Ok(version);
            }
            let (incumbent_slots, incumbent_value) = self.params.validate_value(target, value)?;
            // Reject edits whose target was removed by the queued replacement (or whose
            // successor parameter table could not be prepared) instead of returning a
            // version that can neither affect audio nor confirm after swap.
            let (_, next_value) = pending.params.validate_value(target, value)?;
            let version = next_version(self.version)?;
            for &slot in incumbent_slots {
                let _superseded = self
                    .audio
                    .update_parameter(slot, version, incumbent_value)
                    .map_err(rendering)?;
            }
            self.version = Some(version);
            let existing_incumbent = self.active_overrides.get(target).copied();
            self.active_overrides.insert(
                target.clone(),
                ActiveOverride::record_caller(
                    existing_incumbent,
                    incumbent_value,
                    version,
                    already_confirmed,
                ),
            );
            let existing_pending = pending.active_overrides.get(target).copied();
            pending.active_overrides.insert(
                target.clone(),
                ActiveOverride::record_caller(
                    existing_pending,
                    next_value,
                    version,
                    already_confirmed,
                ),
            );
            pending.deferred_overrides.insert(
                target.clone(),
                DeferredOverride::Versioned {
                    version,
                    value: next_value,
                },
            );
            return Ok(version);
        }

        let (slots, param_value) = self.params.validate_value(target, value)?;
        let version = next_version(self.version)?;
        for &slot in slots {
            let _superseded = self
                .audio
                .update_parameter(slot, version, param_value)
                .map_err(rendering)?;
        }
        self.version = Some(version);
        let existing = self.active_overrides.get(target).copied();
        self.active_overrides.insert(
            target.clone(),
            ActiveOverride::record_caller(existing, param_value, version, already_confirmed),
        );
        Ok(version)
    }

    /// Returns `Some(version)` when every slot belonging to `target` has confirmed application.
    pub fn applied_parameter(&self, target: &LiveParameterTarget) -> Option<UpdateVersion> {
        let raw_applied = self.raw_applied_parameter(target)?;
        if let Some(pending) = &self.pending_replacement {
            if !pending.fading
                && let Some(DeferredOverride::Versioned { version, .. }) =
                    pending.deferred_overrides.get(target)
                && raw_applied >= *version
            {
                return self
                    .active_overrides
                    .get(target)
                    .and_then(|entry| entry.prev_caller_version);
            }
            if pending.fading {
                return match pending.active_overrides.get(target) {
                    Some(entry) if entry.caller_version.is_some() => {
                        if entry.caller_version.is_some_and(|v| raw_applied >= v) {
                            entry.caller_version
                        } else {
                            entry.prev_caller_version.filter(|p| raw_applied >= *p)
                        }
                    }
                    _ => Some(raw_applied),
                };
            }
        }
        match self.active_overrides.get(target) {
            Some(entry) if entry.caller_version.is_some() => {
                if entry.caller_version.is_some_and(|v| raw_applied >= v) {
                    entry.caller_version
                } else {
                    entry.prev_caller_version.filter(|p| raw_applied >= *p)
                }
            }
            _ => Some(raw_applied),
        }
    }

    fn drain_completed(&mut self) -> Result<(), JobError> {
        while let Some(completed) = self.audio.take_completed() {
            let receipt = self
                .control
                .collect(completed)
                .map_err(|(_, error)| rendering(error))?;
            if let SessionOutcome::Refused(reason) = receipt.outcome {
                return Err(rendering(format!("Session command refused: {reason}")));
            }
        }
        Ok(())
    }

    /// Apply active live overrides to a prepared `Play` activation before enqueueing it:
    /// 1) Updates the activation's `catch_up` entries in place (zero extra `Session` share,
    ///    so overrides take effect on quantum 1 even on full-share arrangements).
    /// 2) Republishes already-applied overrides on the live parameter lane so any compiled
    ///    timeline event at the activation boundary is still overridden, while leaving any
    ///    already-pending caller edit untouched so its `UpdateVersion` can still confirm.
    fn apply_overrides_to_play_command(
        &mut self,
        cmd: &mut PreparedSessionCommand,
    ) -> Result<(), JobError> {
        if self.active_overrides.is_empty() {
            return Ok(());
        }
        let overrides: Vec<(LiveParameterTarget, ParameterValue)> = self
            .active_overrides
            .iter()
            .map(|(target, entry)| (target.clone(), entry.value))
            .collect();
        for (target, value) in overrides {
            if self.params.entry(&target).is_none() {
                continue;
            }
            let (slots, param_value) = self.params.validate_value(&target, value)?;
            for &slot in slots {
                let _ = self
                    .control
                    .override_command_catch_up(cmd, slot, param_value)
                    .map_err(rendering)?;
            }
            let already_pending = slots.iter().all(|&slot| {
                matches!(
                    self.audio.parameter_status(slot),
                    Some(UpdateStatus::Pending(_))
                )
            });
            if !already_pending {
                let version = next_version(self.version)?;
                for &slot in slots {
                    let _superseded = self
                        .audio
                        .update_parameter(slot, version, param_value)
                        .map_err(rendering)?;
                }
                self.version = Some(version);
            }
        }
        Ok(())
    }

    fn try_dispatch_requested_seek(&mut self) -> Result<(), JobError> {
        self.drain_completed()?;
        if self.pending_replacement.is_some() || self.control.has_outstanding() || self.finished {
            return Ok(());
        }
        let Some(target) = self.requested_seek.take() else {
            return Ok(());
        };
        let target_tick = SongTick::new(target.as_u64().min(self.end_tick.as_u64()));
        let mut frame = self
            .clock
            .position_of(MusicalTick::new(target_tick.as_u64()))
            .map_err(rendering)?
            .as_u64();
        if frame >= self.end_frame.as_u64() {
            frame = self.end_frame.as_u64().saturating_sub(1);
        }
        let at = SampleTime::new(align_up_quantum(self.audio.clock().as_u64())?);
        let mut cmd = self
            .control
            .prepare_play_at(at, PlanPosition::new(frame))
            .map_err(rendering)?;
        if let Err(error) = self.apply_overrides_to_play_command(&mut cmd) {
            let _ = self.control.cancel(cmd);
            return Err(error);
        }
        self.audio
            .enqueue(cmd)
            .map_err(|(_, error)| rendering(error))?;
        let jump_output = at.as_u64() + u64::from(QUANTUM_FRAMES);
        if self.audio_frames_pulled >= jump_output {
            self.active_origin_output = jump_output;
            self.active_start_frame = frame;
            self.pending_jump = None;
        } else {
            self.pending_jump = Some((jump_output, frame));
        }
        Ok(())
    }

    /// Schedule a sample-exact seek at the next quantum boundary while keeping playback running.
    /// If transport is currently busy (e.g., initial Play or a replacement is in flight),
    /// the latest requested target is retained and dispatched as soon as the session is ready.
    pub fn seek(&mut self, target: SongTick) -> Result<(), JobError> {
        self.drain_completed()?;
        if self.finished {
            return Err(JobError::State);
        }
        self.requested_seek = Some(target);
        self.try_dispatch_requested_seek()
    }

    fn can_queue_replacement(&self) -> bool {
        if self.pending_replacement.is_some()
            || self.requested_seek.is_some()
            || self.control.has_outstanding()
            || self.finished
            || !matches!(self.control.snapshot().playback, PlaybackState::Playing(_))
        {
            return false;
        }
        // If draining the remaining carry frames to the replacement boundary would cross
        // the incumbent arrangement end, let the pass finish or wrap sample-accurately first.
        let carry = self
            .audio
            .clock()
            .as_u64()
            .saturating_add(u64::from(QUANTUM_FRAMES))
            .saturating_sub(self.audio_frames_pulled);
        let current_musical = if self.audio_frames_pulled >= self.active_origin_output {
            self.current_musical_frame(self.audio_frames_pulled)
        } else {
            0
        };
        current_musical.saturating_add(carry) < self.end_frame.as_u64()
    }

    /// Compile `snapshot` off-audio and queue a one-quantum crossfade replacement.
    /// If compilation, preparation, or override validation fails, returns `Err` and leaves
    /// the currently playing arrangement completely untouched (last-valid-plan).
    pub fn replace_running(
        &mut self,
        snapshot: &ProjectSnapshot,
        overrides: &BTreeMap<LiveParameterTarget, ParameterValue>,
    ) -> Result<ReplaceAttempt, JobError> {
        self.drain_completed()?;
        if !self.can_queue_replacement() {
            return Ok(ReplaceAttempt::Busy);
        }
        let compiled = PreparedArrangementProgram::compile(snapshot, self.rate)?;
        match self.replace_running_compiled(compiled, overrides)? {
            ReplaceCompiledAttempt::Queued => Ok(ReplaceAttempt::Queued),
            ReplaceCompiledAttempt::Busy(_) => Ok(ReplaceAttempt::Busy),
        }
    }

    /// Queue an already-compiled [`PreparedArrangementProgram`] for one-quantum crossfade
    /// replacement without performing any compilation on the calling audio-producer thread.
    pub fn replace_running_compiled(
        &mut self,
        compiled: Box<PreparedArrangementProgram>,
        overrides: &BTreeMap<LiveParameterTarget, ParameterValue>,
    ) -> Result<ReplaceCompiledAttempt, JobError> {
        self.drain_completed()?;
        if !self.can_queue_replacement() {
            return Ok(ReplaceCompiledAttempt::Busy(compiled));
        }
        if compiled.rate != self.rate {
            return Err(preparation("Replacement sample rate mismatch"));
        }
        let PreparedArrangementProgram {
            plan,
            stream,
            clock: new_clock,
            end_tick: new_end_tick,
            end_frame: new_end_frame,
            params: mut new_params,
            observation: new_observation,
            ..
        } = *compiled;
        let next_plan = std::sync::Arc::clone(&plan);

        // Validate overrides for targets that still exist before consuming a replacement credit.
        let mut validated_overrides = Vec::new();
        let mut next_active_overrides = BTreeMap::new();
        for (target, &value) in overrides {
            if new_params.entry(target).is_none() {
                // Target no longer exists in the structurally edited arrangement.
                continue;
            }
            let (_, param_value) = new_params.validate_value(target, value)?;
            next_active_overrides.insert(target.clone(), ActiveOverride::seeded(param_value));
            validated_overrides.push((target.clone(), param_value));
        }

        let at = SampleTime::new(align_up_quantum(self.audio.clock().as_u64())?);
        let mut candidate = self
            .control
            .prepare_running_exact_replacement(
                plan,
                stream,
                RunningReplacementRequest {
                    profile: self.host,
                    transfer: self.transfers,
                    song_end: None,
                    maximum_timeline_events: EventCount::limit(REPLACEMENT_TIMELINE_LIMIT)
                        .map_err(preparation)?,
                    mode: RunningEditMode::Reset,
                },
                |_| Some(at),
            )
            .map_err(preparation)?;

        let mut param_warning = None;
        let mut planned_version = self.version;
        let mut deferred_overrides = BTreeMap::new();
        if !new_params.is_empty() {
            if let Err(error) = candidate.prepare_parameters(new_params.slots(), PARAM_BUDGET) {
                new_params.clear();
                next_active_overrides.clear();
                param_warning = Some(format!(
                    "Live arrangement parameters unavailable after edit: {error}"
                ));
            } else {
                for (target, param_value) in validated_overrides {
                    let Some(entry) = new_params.entry(&target) else {
                        continue;
                    };
                    let version = match next_version(planned_version) {
                        Ok(version) => version,
                        Err(error) => {
                            let _ = self.control.cancel_replacement(candidate);
                            return Err(error);
                        }
                    };
                    match candidate.seed_parameters(&entry.slots, version, param_value) {
                        Ok(()) => {
                            planned_version = Some(version);
                        }
                        Err(LiveInputError::Capacity) => {
                            deferred_overrides
                                .insert(target, DeferredOverride::Unversioned(param_value));
                        }
                        Err(error) => {
                            let _ = self.control.cancel_replacement(candidate);
                            return Err(preparation(error));
                        }
                    }
                }
            }
        }

        if let Some(observers) = self.observers.as_mut() {
            let mut admission = ObservationAdmission::from(observers.prepare_handoff(
                &self.plan,
                &next_plan,
                OBSERVATION_HANDOFF_BUDGET,
            ));
            if let Some(telemetry) = observers.telemetry_mut() {
                let _ = telemetry.take_retired_handoff();
                match telemetry.prepare_handoff_mapped(
                    &self.plan,
                    &next_plan,
                    OBSERVATION_HANDOFF_BUDGET,
                    |old_slot| self.observation.remap_slot(old_slot, &new_observation),
                ) {
                    Ok(handoff) => {
                        let _ = telemetry.stage_handoff(handoff);
                    }
                    Err(error) => {
                        // ADR-0084: failed observation preparation never rejects an admitted sound
                        // replacement. Carry the refusal into installation so active subscriptions
                        // end cleanly while the sound edit proceeds.
                        let _ = telemetry.clear_staged_handoff();
                        admission = ObservationAdmission::Refused(error);
                    }
                }
            }
            if let Err(error) = candidate.attach_observation(admission) {
                let _ = self.control.cancel_replacement(candidate);
                return Err(preparation(error));
            }
        }

        self.version = planned_version;
        self.pending_replacement = Some(PendingReplacement {
            candidate,
            fading: false,
            fade_remaining: 0,
            fade_musical_pos: 0,
            plan: next_plan,
            clock: new_clock,
            end_tick: new_end_tick,
            end_frame: new_end_frame,
            params: new_params,
            observation: new_observation,
            param_warning,
            active_overrides: next_active_overrides,
            deferred_overrides,
        });
        Ok(ReplaceCompiledAttempt::Queued)
    }

    fn finish_replacement(
        &mut self,
        pending: PendingReplacement,
    ) -> Result<ReplacementStatus, JobError> {
        let PendingReplacement {
            candidate,
            plan,
            clock,
            end_tick,
            end_frame,
            params,
            observation,
            param_warning,
            active_overrides,
            deferred_overrides,
            ..
        } = pending;
        if let Some(telemetry) = self.observers.as_mut().and_then(|o| o.telemetry_mut()) {
            let _ = telemetry.take_retired_handoff();
        }
        let receipt = self
            .control
            .collect_replacement(candidate)
            .map_err(|(_, error)| rendering(error))?;
        match receipt.outcome {
            PlanReplacementOutcome::Installed(snapshot) => {
                self.plan = plan;
                self.clock = clock;
                self.end_tick = end_tick;
                self.end_frame = end_frame;
                self.params = params;
                self.observation = observation;
                self.param_warning = param_warning;
                self.active_overrides = active_overrides;
                if let PlaybackState::Playing(anchor) = snapshot.playback {
                    self.active_origin_output = anchor.time().as_u64() + u64::from(QUANTUM_FRAMES);
                    self.active_start_frame = anchor.position().as_u64();
                    self.pending_jump = None;
                }
                for (target, deferred) in deferred_overrides {
                    let (version, value, advance_owner) = match deferred {
                        DeferredOverride::Versioned { version, value } => (version, value, false),
                        DeferredOverride::Unversioned(value) => {
                            (next_version(self.version)?, value, true)
                        }
                    };
                    let (slots, param_value) = self.params.validate_value(&target, value)?;
                    for &slot in slots {
                        let _superseded = self
                            .audio
                            .update_parameter(slot, version, param_value)
                            .map_err(rendering)?;
                    }
                    if advance_owner {
                        self.version = Some(version);
                    }
                }
                Ok(ReplacementStatus::Installed)
            }
            PlanReplacementOutcome::Refused(_) | PlanReplacementOutcome::Cancelled => {
                Ok(ReplacementStatus::Refused)
            }
            PlanReplacementOutcome::Interrupted(_) => Err(rendering(
                "Running plan replacement interrupted by render fault",
            )),
        }
    }

    fn current_musical_frame(&self, at_output: u64) -> u64 {
        let mut origin = self.active_origin_output;
        let mut start = self.active_start_frame;
        if let Some((jump_output, jump_frame)) = self.pending_jump
            && at_output >= jump_output
        {
            origin = jump_output;
            start = jump_frame;
        }
        start.saturating_add(at_output.saturating_sub(origin))
    }

    /// Invert the active tempo map for a given musical frame offset.
    pub fn position(&self, frame: FrameCount) -> Result<SongTick, JobError> {
        if frame.as_u64() >= self.end_frame.as_u64() {
            return Ok(self.end_tick);
        }
        let mut lower = 0;
        let mut upper = self.end_tick.as_u64();
        while upper.saturating_sub(lower) > 1 {
            let mid = lower + (upper - lower) / 2;
            let at = self
                .clock
                .position_of(MusicalTick::new(mid))
                .map_err(rendering)?;
            if at.as_u64() <= frame.as_u64() {
                lower = mid;
            } else {
                upper = mid;
            }
        }
        Ok(SongTick::new(lower))
    }

    /// Render the next stereo block into an even-length interleaved stereo slice.
    pub fn render(
        &mut self,
        samples: &mut [f32],
        repeat: bool,
    ) -> Result<ArrangementProgress, JobError> {
        if !samples.len().is_multiple_of(2) {
            return Err(rendering(
                "Stereo render buffer must have an even sample count",
            ));
        }
        if self.finished {
            samples.fill(0.0);
            return Ok(ArrangementProgress {
                position: self.end_tick,
                finished: true,
                replacement: None,
            });
        }
        let total_frames = samples.len() / 2;
        let mut offset = 0;
        let mut replacement_event = None;

        while offset < total_frames {
            self.try_dispatch_requested_seek()?;
            let remaining = total_frames - offset;

            // Handle exact arrangement end (sample-accurate non-drifting loop wrap or exact stop)
            // before pulling any samples beyond `self.end_frame`.
            if self.pending_replacement.is_none()
                && self.pending_jump.is_none()
                && self.requested_seek.is_none()
                && self.audio_frames_pulled >= self.active_origin_output
                && self.current_musical_frame(self.audio_frames_pulled) >= self.end_frame.as_u64()
            {
                if !repeat {
                    self.finished = true;
                    samples[offset * 2..].fill(0.0);
                    break;
                }
                // Discard any overshoot frames remaining in the current quantum's output carry
                // so the next loop pass begins at frame 0 immediately after `end_frame - 1`.
                let carry = self
                    .audio
                    .clock()
                    .as_u64()
                    .saturating_add(u64::from(QUANTUM_FRAMES))
                    .saturating_sub(self.audio_frames_pulled);
                if carry > 0 {
                    let carry_usize = usize::try_from(carry).map_err(|_| JobError::State)?;
                    let mut discard = [0.0f32; QUANTUM_FRAMES as usize * 2];
                    let block = AudioBlockMut::new(
                        &mut discard[..carry_usize * 2],
                        carry_usize,
                        ChannelLayout::Stereo,
                    )
                    .map_err(rendering)?;
                    self.audio
                        .render_observed(block, self.observers.as_mut())
                        .map_err(rendering)?;
                    self.audio_frames_pulled = self
                        .audio_frames_pulled
                        .checked_add(carry)
                        .ok_or(JobError::Limit("playback frames"))?;
                    self.drain_completed()?;
                }
                let at = SampleTime::new(align_up_quantum(self.audio.clock().as_u64())?);
                let mut cmd = self
                    .control
                    .prepare_play_at(at, PlanPosition::ZERO)
                    .map_err(rendering)?;
                if let Err(error) = self.apply_overrides_to_play_command(&mut cmd) {
                    let _ = self.control.cancel(cmd);
                    return Err(error);
                }
                self.audio
                    .enqueue(cmd)
                    .map_err(|(_, error)| rendering(error))?;
                self.active_origin_output = self.audio_frames_pulled;
                self.active_start_frame = 0;
                self.pending_jump = None;
                continue;
            }

            // Render either through an active running replacement or the ordinary audio owner.
            let chunk_frames = if let Some(pending) = self.pending_replacement.as_mut() {
                if !pending.fading {
                    match self.audio.frames_until_running_boundary(&pending.candidate) {
                        Ok(wait) if wait.as_u64() > 0 => {
                            let step = usize::try_from(wait.as_u64())
                                .unwrap_or(remaining)
                                .min(remaining);
                            let slice = &mut samples[offset * 2..(offset + step) * 2];
                            let block = AudioBlockMut::new(slice, step, ChannelLayout::Stereo)
                                .map_err(rendering)?;
                            self.audio
                                .render_observed(block, self.observers.as_mut())
                                .map_err(rendering)?;
                            step
                        }
                        Ok(_) | Err(_) => {
                            let fade_start_musical =
                                if self.audio_frames_pulled >= self.active_origin_output {
                                    self.current_musical_frame(self.audio_frames_pulled)
                                } else {
                                    0
                                };
                            let mut pending =
                                self.pending_replacement.take().ok_or(JobError::State)?;
                            let candidate = if let Some(observers) = self.observers.as_mut() {
                                match self.audio.begin_running_replacement_observed(
                                    pending.candidate,
                                    observers,
                                ) {
                                    Ok(cand) => cand,
                                    Err((cand, error)) => {
                                        let _ = self.control.cancel_replacement(cand);
                                        return Err(rendering(error));
                                    }
                                }
                            } else {
                                match self.audio.begin_running_replacement(pending.candidate) {
                                    Ok(cand) => cand,
                                    Err((cand, error)) => {
                                        let _ = self.control.cancel_replacement(cand);
                                        return Err(rendering(error));
                                    }
                                }
                            };
                            pending.candidate = candidate;
                            if pending.candidate.outcome().is_some() {
                                replacement_event = Some(self.finish_replacement(pending)?);
                                0
                            } else {
                                pending.fading = true;
                                pending.fade_remaining = QUANTUM_FRAMES as usize;
                                pending.fade_musical_pos = fade_start_musical;
                                self.pending_replacement = Some(pending);
                                0
                            }
                        }
                    }
                } else {
                    // Render only through fade completion AND never emit samples past the
                    // successor's exclusive `end_frame` (e.g., if the edit shortened the song).
                    let allowed_before_end = pending
                        .end_frame
                        .as_u64()
                        .saturating_sub(pending.fade_musical_pos);
                    let emit_step = if allowed_before_end == 0 {
                        0
                    } else {
                        remaining
                            .min(pending.fade_remaining.max(1))
                            .min(usize::try_from(allowed_before_end).unwrap_or(remaining))
                    };
                    if emit_step > 0 {
                        let slice = &mut samples[offset * 2..(offset + emit_step) * 2];
                        let block = AudioBlockMut::new(slice, emit_step, ChannelLayout::Stereo)
                            .map_err(rendering)?;
                        if let Some(observers) = self.observers.as_mut() {
                            self.audio
                                .render_running_replacement_observed(
                                    &mut pending.candidate,
                                    block,
                                    observers,
                                )
                                .map_err(rendering)?;
                        } else {
                            self.audio
                                .render_running_replacement(&mut pending.candidate, block)
                                .map_err(rendering)?;
                        }
                        pending.fade_remaining = pending.fade_remaining.saturating_sub(emit_step);
                        pending.fade_musical_pos = pending
                            .fade_musical_pos
                            .saturating_add(u64::try_from(emit_step).map_err(|_| JobError::State)?);
                    }
                    // If the fade reached or passed `pending.end_frame`, drain the remaining
                    // overshoot fade frames into stack scratch so installation finishes cleanly
                    // without exposing samples beyond `pending.end_frame`.
                    let mut discarded_fade = 0u64;
                    if pending.fade_remaining > 0
                        && pending.fade_musical_pos >= pending.end_frame.as_u64()
                    {
                        let discard_frames = pending.fade_remaining;
                        let mut discard = [0.0f32; QUANTUM_FRAMES as usize * 2];
                        let block = AudioBlockMut::new(
                            &mut discard[..discard_frames * 2],
                            discard_frames,
                            ChannelLayout::Stereo,
                        )
                        .map_err(rendering)?;
                        if let Some(observers) = self.observers.as_mut() {
                            self.audio
                                .render_running_replacement_observed(
                                    &mut pending.candidate,
                                    block,
                                    observers,
                                )
                                .map_err(rendering)?;
                        } else {
                            self.audio
                                .render_running_replacement(&mut pending.candidate, block)
                                .map_err(rendering)?;
                        }
                        pending.fade_remaining = 0;
                        discarded_fade =
                            u64::try_from(discard_frames).map_err(|_| JobError::State)?;
                    }
                    if pending.candidate.outcome().is_some() {
                        let pending = self.pending_replacement.take().ok_or(JobError::State)?;
                        replacement_event = Some(self.finish_replacement(pending)?);
                    }
                    if discarded_fade > 0 {
                        self.audio_frames_pulled = self
                            .audio_frames_pulled
                            .checked_add(discarded_fade)
                            .ok_or(JobError::Limit("playback frames"))?;
                    }
                    emit_step
                }
            } else {
                // Bound chunk to one quantum, priming boundary, pending seek boundary, or exact end.
                let mut step = remaining.min(QUANTUM_FRAMES as usize);
                if self.audio_frames_pulled < self.active_origin_output {
                    let prime_left = self.active_origin_output - self.audio_frames_pulled;
                    step = step.min(usize::try_from(prime_left).unwrap_or(step));
                } else if let Some((jump_output, jump_frame)) = self.pending_jump
                    && self.audio_frames_pulled < jump_output
                {
                    let jump_left = jump_output - self.audio_frames_pulled;
                    let current = self.current_musical_frame(self.audio_frames_pulled);
                    let frames_left = self.end_frame.as_u64().saturating_sub(current);
                    if frames_left == 0 {
                        // Already at `end_frame`: discard remaining carry into scratch before
                        // taking the jump so we never emit samples past the exclusive song end.
                        let discard_usize =
                            usize::try_from(jump_left).map_err(|_| JobError::State)?;
                        let mut discard = [0.0f32; QUANTUM_FRAMES as usize * 2];
                        let block = AudioBlockMut::new(
                            &mut discard[..discard_usize * 2],
                            discard_usize,
                            ChannelLayout::Stereo,
                        )
                        .map_err(rendering)?;
                        self.audio
                            .render_observed(block, self.observers.as_mut())
                            .map_err(rendering)?;
                        self.audio_frames_pulled = self
                            .audio_frames_pulled
                            .checked_add(jump_left)
                            .ok_or(JobError::Limit("playback frames"))?;
                        self.drain_completed()?;
                        self.active_origin_output = jump_output;
                        self.active_start_frame = jump_frame;
                        self.pending_jump = None;
                        continue;
                    }
                    step = step.min(usize::try_from(jump_left.min(frames_left)).unwrap_or(step));
                } else if self.pending_jump.is_none() && self.requested_seek.is_none() {
                    let current = self.current_musical_frame(self.audio_frames_pulled);
                    let frames_left = self.end_frame.as_u64().saturating_sub(current);
                    if frames_left > 0 {
                        step = step.min(usize::try_from(frames_left).unwrap_or(step));
                    }
                }
                let slice = &mut samples[offset * 2..(offset + step) * 2];
                let block =
                    AudioBlockMut::new(slice, step, ChannelLayout::Stereo).map_err(rendering)?;
                self.audio
                    .render_observed(block, self.observers.as_mut())
                    .map_err(rendering)?;
                step
            };

            offset += chunk_frames;
            self.audio_frames_pulled = self
                .audio_frames_pulled
                .checked_add(u64::try_from(chunk_frames).map_err(|_| JobError::State)?)
                .ok_or(JobError::Limit("playback frames"))?;
            self.drain_completed()?;

            if let Some((jump_output, jump_frame)) = self.pending_jump
                && self.audio_frames_pulled >= jump_output
            {
                self.active_origin_output = jump_output;
                self.active_start_frame = jump_frame;
                self.pending_jump = None;
            }
            if !repeat
                && self.pending_replacement.is_none()
                && self.pending_jump.is_none()
                && self.requested_seek.is_none()
                && self.audio_frames_pulled >= self.active_origin_output
                && self.current_musical_frame(self.audio_frames_pulled) >= self.end_frame.as_u64()
            {
                self.finished = true;
                if offset < total_frames {
                    samples[offset * 2..].fill(0.0);
                }
                break;
            }
        }

        if samples.iter().any(|sample| !sample.is_finite()) {
            return Err(rendering("Streaming arrangement produced non-finite audio"));
        }
        let position = if self.finished {
            self.end_tick
        } else {
            let musical = self
                .current_musical_frame(self.audio_frames_pulled)
                .min(self.end_frame.as_u64());
            self.position(FrameCount::new(musical))?
        };
        Ok(ArrangementProgress {
            position,
            finished: self.finished,
            replacement: replacement_event,
        })
    }

    /// Orderly teardown after rendering stops, reporting any retirement failure.
    pub fn stop(mut self) -> Result<(), JobError> {
        self.retire()
    }

    fn retire(&mut self) -> Result<(), JobError> {
        if self.retired {
            return Ok(());
        }
        self.retired = true;
        let mut first_error: Option<JobError> = None;
        let mut record = |error: JobError| {
            if first_error.is_none() {
                first_error = Some(error);
            }
        };

        if let Some(mut pending) = self.pending_replacement.take() {
            if pending.fading && pending.candidate.outcome().is_none() {
                let interrupt_result = if let Some(observers) = self.observers.as_mut() {
                    self.audio
                        .interrupt_running_reset_observed_after_quiescence(
                            &mut pending.candidate,
                            observers,
                        )
                } else {
                    self.audio
                        .interrupt_running_reset_after_quiescence(&mut pending.candidate)
                };
                if let Err(error) = interrupt_result {
                    record(rendering(error));
                }
                if let Err((_, error)) = self.control.collect_replacement(pending.candidate) {
                    record(rendering(error));
                }
            } else if pending.candidate.outcome().is_some() {
                if let Err((_, error)) = self.control.collect_replacement(pending.candidate) {
                    record(rendering(error));
                }
            } else if let Err((_, error)) = self.control.cancel_replacement(pending.candidate) {
                record(rendering(error));
            }
        }
        if let Some(observers) = self.observers.as_mut() {
            observers.end();
        }
        if let Err(error) = self.audio.close_after_quiescence() {
            record(rendering(error));
        }
        while let Some(completed) = self.audio.take_completed() {
            if let Err((_, error)) = self.control.collect(completed) {
                record(rendering(error));
            }
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl Drop for ArrangementPlayback {
    fn drop(&mut self) {
        let _ = self.retire();
    }
}
