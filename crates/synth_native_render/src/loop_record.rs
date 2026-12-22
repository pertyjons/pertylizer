//! Concurrent multi-source live loop recording, source fences, live take preview,
//! and canonical [`OwnedLoopNoteProjection`] construction for [`super::pattern_loop::PatternLoopPlayback`].
//!
//! Satisfies Tracker T5 prerequisites (`TAKE-INV-001..005`):
//! - Explicit arm intent (`LoopNoteArmContext`), unsnapped raw capture, bounded capacity
//!   with reserved release slots, and rejection of unknown initial key/pedal state.
//! - Multiple concurrent input sources with session-monotonic source generations and
//!   explicit per-source fences (`fence_source`).
//! - Capture-before-monitoring isolation: a monitoring voice or key-range refusal never
//!   erases captured input, and fencing/auto-sealing releases active monitor voices cleanly.
//! - Exact pass boundaries derived from [`LoopClock`]: events at exact wrap belong to the
//!   new pass, releases at exact wrap or in the final half-tick rounding to wrap close the
//!   prior pass cleanly without a phantom carry-in, and held keys continue across wraps with
//!   stable [`RecordedOccurrence`] identity.
//! - Physical key duration stays separate from sustain pedal observations; unclosed keys at
//!   disarm, fence, stop, or panic emit explicit [`LoopSegmentEnding::SyntheticClosure`].

use super::{
    pattern_loop::{LoopClock, LoopPassIndex, MonitorDispatchOutcome},
    preparation,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;
use synth_core_v2::MidiNote;
use synth_engine_v2::time::{FrameCount, SampleTime};
use synth_project_v2::{
    authoring::{
        jobs::JobError,
        recording::{
            LoopNoteArmContext, LoopSegmentEnding, NativeFrameError, OwnedLoopNoteProjection,
            ProjectedLoopSegment, RecordedOccurrence, RecordedOccurrenceOrdinal, RecordedPassId,
            RecordedSourceGeneration, RecordingLimits, RecordingQuantization,
        },
    },
    automation::SongTick,
    notes::NoteVelocity,
};

/// Stable identity for one bound concurrent input source within a loop recording session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct RecordingSourceId(NonZeroU64);

impl RecordingSourceId {
    pub fn try_new(value: u64) -> Result<Self, JobError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or_else(|| preparation("Recording source ID must be nonzero"))
    }

    pub const fn as_u64(self) -> u64 {
        self.0.get()
    }
}

/// Explicit initial controller state supplied when binding a live recording source.
///
/// Unknown held-key or pedal state is refused at bind time so a take can never silently
/// misattribute pre-existing held keys or fabricate pedal state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub enum CaptureSourceInitialState {
    /// Known physical state at bind time.
    Known {
        held_keys: BTreeSet<MidiNote>,
        sustain_pressed: bool,
    },
    /// Physical state could not be established; always refused on bind.
    Unknown,
}

impl CaptureSourceInitialState {
    /// Convenience constructor for a known clean source with no keys or sustain held.
    pub const fn all_released() -> Self {
        Self::Known {
            held_keys: BTreeSet::new(),
            sustain_pressed: false,
        }
    }

    /// Construct a known initial state carrying caller-observed held keys and sustain state.
    pub const fn known(held_keys: BTreeSet<MidiNote>, sustain_pressed: bool) -> Self {
        Self::Known {
            held_keys,
            sustain_pressed,
        }
    }
}

/// Typed live input event offered to an armed loop recording session.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub enum CaptureSourceEvent {
    NoteOn {
        key: MidiNote,
        velocity: NoteVelocity,
    },
    NoteOff {
        key: MidiNote,
    },
    /// Sustain pedal (MIDI CC 64). Recorded as raw pedal observation; never extends key-off.
    SustainPedal {
        pressed: bool,
    },
    /// Unsupported MIDI message (e.g. arbitrary CC/expression/aftertouch): refused explicitly
    /// while keeping all other captured notes and passes intact.
    UnsupportedMidi {
        status: u8,
        data1: u8,
        data2: u8,
    },
}

/// Configuration for arming a multi-pass live loop recording on [`super::pattern_loop::PatternLoopPlayback`].
#[derive(Debug, Clone)]
#[must_use]
pub struct LoopRecordConfig {
    pub arm: LoopNoteArmContext,
    pub limits: RecordingLimits,
    /// Maximum accepted age behind the active frontier (audible frontier once device
    /// consumption is reported, otherwise producer frontier) for concurrent delayed inputs.
    pub lateness_allowance: FrameCount,
    /// When `true`, valid key onsets/releases also audition through the player's monitor lane.
    pub monitor_input: bool,
    /// Optional count-in frames before pass 1 begins capturing (monitored if enabled, not recorded).
    pub count_in_frames: FrameCount,
}

/// Per-event capture outcome, independent of monitoring voice admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum CaptureEventDisposition {
    /// Event was captured into the bounded raw take log.
    Recorded {
        pass: RecordedPassId,
        occurrence: Option<RecordedOccurrence>,
    },
    /// Event arrived during count-in before recording opened (not captured into take).
    CountInIgnored,
    /// Source was not bound to the active recording session.
    RefusedUnknownSource,
    /// Source was already fenced at or before the event's timestamp.
    RefusedSourceFenced,
    /// Event timestamp precedes the armed capture origin.
    RefusedBeforeWindow,
    /// Event timestamp falls behind the producer frontier by more than `lateness_allowance`.
    RefusedLateInput { late_by: FrameCount },
    /// Event timestamp lies beyond the armed `max_passes` window.
    RefusedPassLimitReached,
    /// Event timestamp could not be mapped by the loop clock (e.g. across a seek/stop gap).
    RefusedUnmappableTimestamp,
    /// Zero/silent velocity note-on refused without erasing prior capture.
    RefusedSilentVelocity,
    /// Note-off without a matching active or pre-held key on this source.
    RefusedUnmatchedRelease,
    /// Unsupported expression/CC data refused while preserving the take.
    RefusedUnsupportedData { status: u8, data1: u8, data2: u8 },
    /// Bounded raw capture event budget reached; already-captured notes still retain reserved
    /// release slots so their `NoteOff` events project cleanly.
    RefusedCapacityExhausted,
}

/// Combined result of pushing one live event into an armed recording session.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct CapturedInputOutcome {
    pub capture: CaptureEventDisposition,
    /// Monitoring outcome when `monitor_input` is enabled and the event is a key onset/release.
    /// A monitoring refusal never invalidates or erases `capture`.
    pub monitor: Option<MonitorDispatchOutcome>,
}

/// Reason a loop recording session transitioned into [`SealedLoopTake`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopRecordSealReason {
    /// Caller explicitly disarmed recording while leaving playback running.
    Disarmed,
    /// Sequenced playback was stopped while armed.
    TransportStopped,
    /// Panic was triggered while armed.
    Panic,
    /// Playback's audible frontier reached the end of the final admitted pass (`arm.max_passes`).
    MaxPassesReached,
    /// All bound input sources were explicitly fenced.
    AllSourcesFenced,
}

/// Currently held live note exposed in [`LiveTakePreview`] before key release, fence, or seal.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LiveHeldNote {
    pub source: RecordingSourceId,
    pub occurrence: RecordedOccurrence,
    pub start_pass: RecordedPassId,
    pub start_tick: SongTick,
    pub pitch: MidiNote,
    pub velocity: NoteVelocity,
}

/// Real-time preview of completed segments and currently held notes in an armed take.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct LiveTakePreview {
    pub passes: Vec<RecordedPassId>,
    pub completed_segments: Vec<ProjectedLoopSegment>,
    pub held_notes: Vec<LiveHeldNote>,
    pub unsupported_events_refused: u64,
    pub capacity_exhausted: bool,
}

/// Immutable sealed multi-pass loop take retained after disarm, stop, panic, fence, or pass limit.
#[derive(Debug, Clone)]
#[must_use]
pub struct SealedLoopTake {
    arm: LoopNoteArmContext,
    passes: Vec<RecordedPassId>,
    segments: Vec<ProjectedLoopSegment>,
    unsupported_events_refused: u64,
    capacity_exhausted: bool,
    sealed_by: LoopRecordSealReason,
}

impl SealedLoopTake {
    pub const fn arm(&self) -> &LoopNoteArmContext {
        &self.arm
    }

    pub fn passes(&self) -> &[RecordedPassId] {
        &self.passes
    }

    pub fn segments(&self) -> &[ProjectedLoopSegment] {
        &self.segments
    }

    pub const fn unsupported_events_refused(&self) -> u64 {
        self.unsupported_events_refused
    }

    pub const fn capacity_exhausted(&self) -> bool {
        self.capacity_exhausted
    }

    pub const fn sealed_by(&self) -> LoopRecordSealReason {
        self.sealed_by
    }

    /// Produce the canonical unsnapped [`OwnedLoopNoteProjection`] under `limits` for
    /// [`synth_project_v2::authoring::recording::preview_loop_commit`],
    /// [`super::pattern_loop::PatternLoopPlayback::preview_overdub`], and atomic commit.
    pub fn project(&self, limits: RecordingLimits) -> Result<OwnedLoopNoteProjection, JobError> {
        let count = self.segments.len();
        let pass_count = self.passes.len();
        let bytes = count
            .checked_mul(size_of::<ProjectedLoopSegment>())
            .and_then(|b| b.checked_add(pass_count.checked_mul(size_of::<RecordedPassId>())?))
            .and_then(|b| u64::try_from(b).ok());
        if count > limits.projection_notes.get()
            || bytes.is_none_or(|b| b > limits.projection_bytes.as_u64())
        {
            return Err(preparation("Sealed loop take projection exceeds budget"));
        }
        let mut passes = Vec::new();
        passes
            .try_reserve_exact(pass_count)
            .map_err(|_| preparation("Loop projection pass allocation failed"))?;
        passes.extend_from_slice(&self.passes);

        let mut segments = Vec::new();
        segments
            .try_reserve_exact(count)
            .map_err(|_| preparation("Loop projection segment allocation failed"))?;
        segments.extend_from_slice(&self.segments);

        Ok(OwnedLoopNoteProjection { passes, segments })
    }
}

pub(crate) struct FenceOutcome {
    pub(crate) all_fenced: bool,
    pub(crate) monitor_release_keys: Vec<MidiNote>,
}

#[derive(Debug, Clone, Copy)]
struct SourceFence {
    at: SampleTime,
    /// `None` when fenced before `capture_origin` (closes before pass 0 with no notes captured).
    pass_offset: Option<usize>,
    tick: SongTick,
}

#[derive(Debug, Clone)]
struct BoundSource {
    generation: RecordedSourceGeneration,
    initial_held_keys: BTreeSet<MidiNote>,
    initial_sustain: bool,
    fence: Option<SourceFence>,
    latest_event_at: Option<SampleTime>,
    next_serial: u64,
    /// Live capture-occurrence tracking (`key -> (occurrence, start_pass_offset)`); preserved
    /// across `fence` so delayed in-window `NoteOff` events (`at < fence`) still match and
    /// close their recorded notes accurately while reclaiming unused pass-segment reservations.
    live_held: BTreeMap<MidiNote, (RecordedOccurrence, usize)>,
    live_pre_held: BTreeSet<MidiNote>,
    /// Keys currently auditioning on the player's monitor lane from this source, drained
    /// immediately on fence or auto-seal so no monitor voice is ever stranded.
    monitored_held: BTreeMap<MidiNote, usize>,
}

#[derive(Debug, Clone, Copy)]
enum RawEventKind {
    NoteOn {
        key: MidiNote,
        velocity: NoteVelocity,
        occurrence: RecordedOccurrence,
    },
    NoteOff {
        key: MidiNote,
    },
    SustainPedal {
        pressed: bool,
    },
}

#[derive(Debug, Clone, Copy)]
struct RawCapturedEvent {
    at: SampleTime,
    source: RecordingSourceId,
    serial: u64,
    /// 0-based pass index relative to `base_loop_pass`.
    pass_offset: usize,
    /// Musical tick relative to `arm.source` (`[source.start(), source.end())`).
    song_tick: SongTick,
    frame_error: NativeFrameError,
    /// `true` when the event landed at exact wrap frame (`frame_in_pass == 0`) OR in the
    /// final half-tick rounding onto the wrap boundary (`projected_pass > capture_pass`).
    closes_prior_pass_at_end: bool,
    kind: RawEventKind,
}

#[derive(Debug, Clone, Copy)]
struct ActiveNote {
    source: RecordingSourceId,
    occurrence: RecordedOccurrence,
    pitch: MidiNote,
    velocity: NoteVelocity,
    start_pass_offset: usize,
    seg_start_tick: SongTick,
    seg_attack: bool,
    onset_error: NativeFrameError,
}

struct ProjectedTakeParts {
    passes: Vec<RecordedPassId>,
    segments: Vec<ProjectedLoopSegment>,
    held: Vec<ActiveNote>,
}

/// Active loop recording state owned by [`super::pattern_loop::PatternLoopPlayback`].
pub(crate) struct ActiveLoopRecorder {
    config: LoopRecordConfig,
    /// Continuous stream frame when recording actually opens (after count-in).
    capture_origin: FrameCount,
    /// First loop pass index belonging to pass 1 of this take once count-in finishes.
    base_loop_pass: Option<LoopPassIndex>,
    /// Number of passes observed so far (`1..=max_passes` once capture opens).
    captured_pass_count: usize,
    next_event_serial: u64,
    sources: BTreeMap<RecordingSourceId, BoundSource>,
    events: Vec<RawCapturedEvent>,
    /// Hard ceiling on raw events (`<= projection_notes * 2`); `NoteOn` reserves its own
    /// `NoteOff` slot so capacity exhaustion can never orphan an already-captured note.
    max_raw_events: usize,
    /// Completed segment count plus worst-case remaining-pass segment reservations for every
    /// currently held note, strictly bounded by `projection_notes` so a sealed take can never
    /// fail `SealedLoopTake::project(limits)` due to multi-pass held-note expansion.
    completed_segments: usize,
    reserved_held_segments: usize,
    unsupported_events_refused: u64,
    capacity_exhausted: bool,
}

impl ActiveLoopRecorder {
    pub(crate) fn arm(config: LoopRecordConfig, clock: &LoopClock) -> Result<Self, JobError> {
        let _window = config.arm.validate().map_err(preparation)?;
        if config.arm.quantization != RecordingQuantization::Off {
            return Err(preparation(
                "Live loop recording requires unsnapped raw capture (RecordingQuantization::Off)",
            ));
        }
        let expected_start = SongTick::new(
            clock
                .anchor()
                .as_u64()
                .checked_add(clock.window().start().as_u64())
                .ok_or_else(|| preparation("Loop arm anchor + start overflow"))?,
        );
        let expected_end = SongTick::new(
            clock
                .anchor()
                .as_u64()
                .checked_add(clock.window().end().as_u64())
                .ok_or_else(|| preparation("Loop arm anchor + end overflow"))?,
        );
        if config.arm.source.start() != expected_start || config.arm.source.end() != expected_end {
            return Err(preparation(
                "Loop recording source interval does not match active playback loop window",
            ));
        }

        let now = clock.rendered_frames();
        let capture_origin = FrameCount::new(
            now.as_u64()
                .checked_add(config.count_in_frames.as_u64())
                .ok_or(JobError::Limit("recording capture origin overflow"))?,
        );
        let base_loop_pass = if config.count_in_frames.as_u64() == 0 {
            Some(clock.producer_position()?.pass())
        } else {
            None
        };
        let captured_pass_count = usize::from(base_loop_pass.is_some());

        // Strictly honor `projection_notes`: at most 2 raw events (NoteOn + reserved NoteOff)
        // per note, preallocated at arm time so capture never allocates unexpectedly.
        let note_budget = config.limits.projection_notes.get();
        let max_raw_events = note_budget
            .checked_mul(2)
            .ok_or(JobError::Limit("recording event budget overflow"))?;
        let mut events = Vec::new();
        events
            .try_reserve_exact(max_raw_events)
            .map_err(|_| preparation("Failed to preallocate bounded loop recording buffer"))?;

        Ok(Self {
            config,
            capture_origin,
            base_loop_pass,
            captured_pass_count,
            next_event_serial: 1,
            sources: BTreeMap::new(),
            events,
            max_raw_events,
            completed_segments: 0,
            reserved_held_segments: 0,
            unsupported_events_refused: 0,
            capacity_exhausted: false,
        })
    }

    pub(crate) const fn monitor_input(&self) -> bool {
        self.config.monitor_input
    }

    pub(crate) fn is_source_fenced(&self, source_id: RecordingSourceId) -> bool {
        self.sources
            .get(&source_id)
            .is_some_and(|s| s.fence.is_some())
    }

    /// Bind an independent source with a session-unique `generation_raw` so successive takes
    /// on the same playback session never mint colliding `RecordedOccurrence` identities.
    pub(crate) fn bind_source(
        &mut self,
        generation_raw: u64,
        initial: CaptureSourceInitialState,
    ) -> Result<RecordingSourceId, JobError> {
        let (held_keys, sustain_pressed) = match initial {
            CaptureSourceInitialState::Known {
                held_keys,
                sustain_pressed,
            } => (held_keys, sustain_pressed),
            CaptureSourceInitialState::Unknown => {
                return Err(preparation(
                    "Cannot bind recording source with unknown held-key or pedal state",
                ));
            }
        };
        let id = RecordingSourceId::try_new(generation_raw)?;
        let generation = RecordedSourceGeneration::try_new(generation_raw).map_err(preparation)?;
        if self.sources.contains_key(&id) {
            return Err(preparation("Duplicate recording source identity"));
        }
        self.sources.insert(
            id,
            BoundSource {
                generation,
                initial_held_keys: held_keys.clone(),
                initial_sustain: sustain_pressed,
                fence: None,
                latest_event_at: None,
                next_serial: 1,
                live_held: BTreeMap::new(),
                live_pre_held: held_keys,
                monitored_held: BTreeMap::new(),
            },
        );
        Ok(id)
    }

    /// Record that a live monitor voice was queued/released for `source_id` so fencing or
    /// auto-sealing can release any still-sounding monitor voices cleanly.
    pub(crate) fn note_monitor_dispatched(
        &mut self,
        source_id: RecordingSourceId,
        key: MidiNote,
        is_note_on: bool,
    ) {
        let Some(source) = self.sources.get_mut(&source_id) else {
            return;
        };
        if is_note_on {
            *source.monitored_held.entry(key).or_insert(0) += 1;
        } else if let Some(count) = source.monitored_held.get_mut(&key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                source.monitored_held.remove(&key);
            }
        }
    }

    /// Drain every still-monitored key across all bound sources (for clean monitor release on
    /// auto-seal or panic).
    pub(crate) fn drain_all_monitored_keys(&mut self) -> Vec<MidiNote> {
        let mut keys = Vec::new();
        for source in self.sources.values_mut() {
            for (key, count) in std::mem::take(&mut source.monitored_held) {
                for _ in 0..count {
                    keys.push(key);
                }
            }
        }
        keys
    }

    pub(crate) fn fence_source(
        &mut self,
        source_id: RecordingSourceId,
        at: SampleTime,
        clock: &LoopClock,
    ) -> Result<FenceOutcome, JobError> {
        let max_passes = u64::try_from(self.config.arm.max_passes.get())
            .map_err(|_| JobError::Limit("max passes conversion"))?;
        let source_start = self.config.arm.source.start();
        let source_end = self.config.arm.source.end();

        // Validate source presence, double-fence, and monotonic fence >= latest captured event
        // BEFORE mutating any state.
        {
            let Some(source) = self.sources.get(&source_id) else {
                return Err(preparation("Unknown recording source ID"));
            };
            if source.fence.is_some() {
                return Err(preparation("Recording source is already fenced"));
            }
            if source.latest_event_at.is_some_and(|last| at < last) {
                return Err(preparation(
                    "Fence timestamp cannot precede an already-captured event on this source",
                ));
            }
        }

        // Map `at` strictly when at or after `capture_origin`; never swallow mapping errors.
        let fence = if at.as_u64() < self.capture_origin.as_u64() {
            SourceFence {
                at,
                pass_offset: None,
                tick: source_start,
            }
        } else {
            let mapped = clock.map_input_timestamp(at)?;
            let base = self.base_loop_pass.unwrap_or_else(|| mapped.capture_pass());
            // Both last-half-tick wrap roundings (`projected_pass > capture_pass`) AND exact
            // frame-0 wraps (`frame_in_pass == 0 && tick == window.start && capture_pass > base`)
            // close held notes cleanly at the prior pass's `source_end` without a phantom
            // one-tick carry-in in the next pass.
            let (raw_pass, tick) = if mapped.projected_pass() > mapped.capture_pass() {
                (mapped.capture_pass(), source_end)
            } else if mapped.frame_in_pass().as_u64() == 0
                && mapped.tick() == clock.window().start()
                && mapped.capture_pass() > base
            {
                (
                    LoopPassIndex::new(mapped.capture_pass().as_u64().saturating_sub(1)),
                    source_end,
                )
            } else {
                let tick = SongTick::new(
                    clock
                        .anchor()
                        .as_u64()
                        .checked_add(mapped.tick().as_u64())
                        .ok_or(JobError::Limit("fence tick overflow"))?,
                );
                (mapped.projected_pass(), tick)
            };
            if raw_pass < base {
                SourceFence {
                    at,
                    pass_offset: None,
                    tick: source_start,
                }
            } else {
                let offset_u64 = raw_pass.as_u64() - base.as_u64();
                let clamped_offset_u64 = offset_u64.min(max_passes.saturating_sub(1));
                let clamped_tick = if offset_u64 >= max_passes {
                    source_end
                } else {
                    tick
                };
                let pass_offset = usize::try_from(clamped_offset_u64)
                    .map_err(|_| JobError::Limit("fence pass offset overflow"))?;
                SourceFence {
                    at,
                    pass_offset: Some(pass_offset),
                    tick: clamped_tick,
                }
            }
        };

        let mut monitor_release_keys = Vec::new();
        if let Some(source) = self.sources.get_mut(&source_id) {
            source.fence = Some(fence);
            for (key, count) in std::mem::take(&mut source.monitored_held) {
                for _ in 0..count {
                    monitor_release_keys.push(key);
                }
            }
        }
        let all_fenced =
            !self.sources.is_empty() && self.sources.values().all(|entry| entry.fence.is_some());
        Ok(FenceOutcome {
            all_fenced,
            monitor_release_keys,
        })
    }

    /// Check render/consumption progress against the active pass limit (`arm.max_passes`).
    ///
    /// When device consumption is active (`consumed_frames > 0`), pass-limit auto-seal follows
    /// the **audible** frontier (`audible_position`) so audible-stamped live inputs and exact
    /// final-wrap releases in the queue-delay tail are never rejected by a premature producer seal.
    /// When no device consumption has been reported (`consumed_frames == 0`), follows the
    /// producer frontier.
    pub(crate) fn observe_progress(&mut self, clock: &LoopClock) -> Result<bool, JobError> {
        let frontier_frame = if clock.consumed_frames().as_u64() > 0 {
            match clock.audible_engine_time()? {
                Some(t) => FrameCount::new(t.as_u64()),
                None => return Ok(false),
            }
        } else {
            clock.rendered_frames()
        };
        if frontier_frame < self.capture_origin {
            return Ok(false);
        }
        let pos = if clock.consumed_frames().as_u64() > 0 {
            match clock.audible_position()? {
                Some(pos) => pos,
                None => return Ok(false),
            }
        } else {
            clock.producer_position()?
        };
        let base = match self.base_loop_pass {
            Some(base) => base,
            None => {
                self.base_loop_pass = Some(pos.pass());
                self.captured_pass_count = 1;
                pos.pass()
            }
        };
        let elapsed_passes = pos.pass().as_u64().saturating_sub(base.as_u64());
        let max_passes = u64::try_from(self.config.arm.max_passes.get())
            .map_err(|_| JobError::Limit("max passes conversion"))?;
        if elapsed_passes >= max_passes {
            self.captured_pass_count = self.config.arm.max_passes.get();
            return Ok(true);
        }
        let observed = usize::try_from(elapsed_passes.saturating_add(1))
            .unwrap_or(self.config.arm.max_passes.get())
            .min(self.config.arm.max_passes.get());
        if observed > self.captured_pass_count {
            self.captured_pass_count = observed;
        }
        Ok(false)
    }

    fn total_live_held_notes(&self) -> usize {
        self.sources.values().map(|s| s.live_held.len()).sum()
    }

    pub(crate) fn push_input(
        &mut self,
        source_id: RecordingSourceId,
        at: SampleTime,
        event: CaptureSourceEvent,
        clock: &LoopClock,
    ) -> Result<CaptureEventDisposition, JobError> {
        // 1. Validate source existence and fence BEFORE any mutation.
        let Some(source) = self.sources.get(&source_id) else {
            return Ok(CaptureEventDisposition::RefusedUnknownSource);
        };
        if source.fence.is_some_and(|fence| at >= fence.at) {
            return Ok(CaptureEventDisposition::RefusedSourceFenced);
        }

        // 2. Count-in: ignore for capture while keeping pre-existing held-key/pedal state clean.
        if at.as_u64() < self.capture_origin.as_u64() {
            if self.config.count_in_frames.as_u64() > 0 {
                if let Some(source) = self.sources.get_mut(&source_id) {
                    match event {
                        CaptureSourceEvent::NoteOn { key, .. } => {
                            source.live_pre_held.insert(key);
                        }
                        CaptureSourceEvent::NoteOff { key } => {
                            source.live_pre_held.remove(&key);
                        }
                        CaptureSourceEvent::SustainPedal { pressed } => {
                            source.initial_sustain = pressed;
                        }
                        CaptureSourceEvent::UnsupportedMidi { .. } => {}
                    }
                }
                return Ok(CaptureEventDisposition::CountInIgnored);
            }
            return Ok(CaptureEventDisposition::RefusedBeforeWindow);
        }

        // 3. Reject unsupported MIDI before touching capacity or pass counters.
        if let CaptureSourceEvent::UnsupportedMidi {
            status,
            data1,
            data2,
        } = event
        {
            self.unsupported_events_refused = self.unsupported_events_refused.saturating_add(1);
            return Ok(CaptureEventDisposition::RefusedUnsupportedData {
                status,
                data1,
                data2,
            });
        }

        // 4. Lateness check against active frontier.
        let frontier_frame = if clock.consumed_frames().as_u64() > 0 {
            clock
                .audible_engine_time()?
                .map_or(clock.rendered_frames().as_u64(), SampleTime::as_u64)
        } else {
            clock.rendered_frames().as_u64()
        };
        let earliest_allowed =
            frontier_frame.saturating_sub(self.config.lateness_allowance.as_u64());
        if at.as_u64() < earliest_allowed {
            let late_by = FrameCount::new(earliest_allowed - at.as_u64());
            return Ok(CaptureEventDisposition::RefusedLateInput { late_by });
        }

        // 5. Map timestamp using the single certified LoopClock WITHOUT mutating pass counters yet.
        let Ok(mapped) = clock.map_input_timestamp(at) else {
            return Ok(CaptureEventDisposition::RefusedUnmappableTimestamp);
        };
        let effective_base = self
            .base_loop_pass
            .unwrap_or_else(|| mapped.projected_pass());
        if mapped.projected_pass() < effective_base {
            return Ok(CaptureEventDisposition::RefusedBeforeWindow);
        }
        let pass_offset_u64 = mapped.projected_pass().as_u64() - effective_base.as_u64();
        let max_passes = u64::try_from(self.config.arm.max_passes.get())
            .map_err(|_| JobError::Limit("max passes conversion"))?;

        // Both exact frame-0 wraps AND last-half-tick roundings onto the next pass's start
        // close a prior pass's held note cleanly at `source_end` without a phantom carry-in.
        let closes_prior_pass_at_end = pass_offset_u64 > 0
            && ((mapped.frame_in_pass().as_u64() == 0 && mapped.tick() == clock.window().start())
                || mapped.projected_pass() > mapped.capture_pass());
        let is_exact_final_wrap_release = matches!(event, CaptureSourceEvent::NoteOff { .. })
            && closes_prior_pass_at_end
            && pass_offset_u64 == max_passes;
        if pass_offset_u64 >= max_passes && !is_exact_final_wrap_release {
            return Ok(CaptureEventDisposition::RefusedPassLimitReached);
        }
        let pass_offset = usize::try_from(pass_offset_u64)
            .map_err(|_| JobError::Limit("pass offset overflow"))?;
        let song_tick = SongTick::new(
            clock
                .anchor()
                .as_u64()
                .checked_add(mapped.tick().as_u64())
                .ok_or(JobError::Limit("captured tick overflow"))?,
        );
        let frame_error = NativeFrameError::new(mapped.frame_error().as_i64());

        // 6. Validate event-specific semantics & reserved-release/segment capacity BEFORE mutating state.
        let total_held = self.total_live_held_notes();
        let max_passes_usize = self.config.arm.max_passes.get();
        let (raw_kind, reported_occurrence, seg_delta, closes_prior_pass_at_end) = match event {
            CaptureSourceEvent::NoteOn { key, velocity } => {
                let norm = velocity.as_unit().as_normalized().as_f32();
                if !norm.is_finite() || norm <= 0.0 {
                    return Ok(CaptureEventDisposition::RefusedSilentVelocity);
                }
                // Reserve 1 raw slot for THIS NoteOn + 1 guaranteed raw slot for its future
                // NoteOff, PLUS worst-case remaining-pass segments (`max_passes - pass_offset`)
                // against `projection_notes` so even notes held across all remaining passes can
                // never exceed `projection_notes` on `SealedLoopTake::project(limits)`.
                let needed_after = self
                    .events
                    .len()
                    .saturating_add(total_held)
                    .saturating_add(2);
                let remaining_passes = max_passes_usize.saturating_sub(pass_offset).max(1);
                let projected_upper_bound = self
                    .completed_segments
                    .saturating_add(self.reserved_held_segments)
                    .saturating_add(remaining_passes);
                if needed_after > self.max_raw_events
                    || projected_upper_bound > self.config.limits.projection_notes.get()
                {
                    self.capacity_exhausted = true;
                    return Ok(CaptureEventDisposition::RefusedCapacityExhausted);
                }
                let Some(source) = self.sources.get_mut(&source_id) else {
                    return Ok(CaptureEventDisposition::RefusedUnknownSource);
                };
                let ordinal_raw = source.next_serial;
                let next_serial = ordinal_raw
                    .checked_add(1)
                    .ok_or(JobError::Limit("occurrence ordinal overflow"))?;
                let ordinal =
                    RecordedOccurrenceOrdinal::try_new(ordinal_raw).map_err(preparation)?;
                let occurrence = RecordedOccurrence::new(source.generation, ordinal);
                source.next_serial = next_serial;
                // If this key was already held on this source, it closes in `pass_offset`
                // (reclaiming its unused future-pass reservations) before opening the new note.
                let mut completed_add = 0usize;
                let mut reserved_sub = 0usize;
                if let Some((_, prev_start_pass)) =
                    source.live_held.insert(key, (occurrence, pass_offset))
                {
                    let prev_reserved = max_passes_usize.saturating_sub(prev_start_pass).max(1);
                    let prev_actual = pass_offset
                        .saturating_sub(prev_start_pass)
                        .saturating_add(1)
                        .min(prev_reserved);
                    completed_add = prev_actual;
                    reserved_sub = prev_reserved;
                }
                (
                    RawEventKind::NoteOn {
                        key,
                        velocity,
                        occurrence,
                    },
                    Some(occurrence),
                    (completed_add, remaining_passes, reserved_sub),
                    false,
                )
            }
            CaptureSourceEvent::NoteOff { key } => {
                let Some(source) = self.sources.get_mut(&source_id) else {
                    return Ok(CaptureEventDisposition::RefusedUnknownSource);
                };
                if let Some((occ, start_pass)) = source.live_held.remove(&key) {
                    // Always admitted: its release slot was reserved when the NoteOn was admitted!
                    // Only redirect a wrap-boundary NoteOff to close the prior pass when its
                    // matching NoteOn actually started in a strictly earlier pass (`start_pass < pass_offset`).
                    // When both onset and release landed on the same wrap boundary (`start_pass == pass_offset`),
                    // keep the NoteOff in `pass_offset` strictly after its own NoteOn.
                    let closes_prior = closes_prior_pass_at_end && start_pass < pass_offset;
                    let release_pass = if closes_prior {
                        pass_offset.saturating_sub(1)
                    } else {
                        pass_offset
                    };
                    let prev_reserved = max_passes_usize.saturating_sub(start_pass).max(1);
                    let actual_segs = release_pass
                        .saturating_sub(start_pass)
                        .saturating_add(1)
                        .min(prev_reserved);
                    (
                        RawEventKind::NoteOff { key },
                        Some(occ),
                        (actual_segs, 0, prev_reserved),
                        closes_prior,
                    )
                } else if source.live_pre_held.contains(&key) {
                    // Check capacity BEFORE mutating `live_pre_held` so a refused retry never
                    // turns into a spurious `RefusedUnmatchedRelease`.
                    if self
                        .events
                        .len()
                        .saturating_add(total_held)
                        .saturating_add(1)
                        > self.max_raw_events
                    {
                        self.capacity_exhausted = true;
                        return Ok(CaptureEventDisposition::RefusedCapacityExhausted);
                    }
                    source.live_pre_held.remove(&key);
                    (
                        RawEventKind::NoteOff { key },
                        None,
                        (0, 0, 0),
                        closes_prior_pass_at_end,
                    )
                } else {
                    return Ok(CaptureEventDisposition::RefusedUnmatchedRelease);
                }
            }
            CaptureSourceEvent::SustainPedal { pressed } => {
                // Never steal reserved release slots from currently held notes.
                if self
                    .events
                    .len()
                    .saturating_add(total_held)
                    .saturating_add(1)
                    > self.max_raw_events
                {
                    self.capacity_exhausted = true;
                    return Ok(CaptureEventDisposition::RefusedCapacityExhausted);
                }
                (
                    RawEventKind::SustainPedal { pressed },
                    None,
                    (0, 0, 0),
                    false,
                )
            }
            CaptureSourceEvent::UnsupportedMidi {
                status,
                data1,
                data2,
            } => {
                self.unsupported_events_refused = self.unsupported_events_refused.saturating_add(1);
                return Ok(CaptureEventDisposition::RefusedUnsupportedData {
                    status,
                    data1,
                    data2,
                });
            }
        };

        // 7. All checks passed: commit pass state, segment reservations, watermark, and event.
        if self.base_loop_pass.is_none() {
            self.base_loop_pass = Some(effective_base);
        }
        if !is_exact_final_wrap_release {
            let needed = pass_offset.saturating_add(1);
            if needed > self.captured_pass_count {
                self.captured_pass_count = needed.min(self.config.arm.max_passes.get());
            }
        }
        let (completed_add, reserved_add, reserved_sub) = seg_delta;
        self.completed_segments = self.completed_segments.saturating_add(completed_add);
        self.reserved_held_segments = self
            .reserved_held_segments
            .saturating_sub(reserved_sub)
            .saturating_add(reserved_add);
        if let Some(source) = self.sources.get_mut(&source_id) {
            source.latest_event_at = Some(match source.latest_event_at {
                Some(prev) if prev > at => prev,
                _ => at,
            });
        }

        let serial = self.next_event_serial;
        self.next_event_serial = serial
            .checked_add(1)
            .ok_or(JobError::Limit("capture event serial overflow"))?;

        self.events.push(RawCapturedEvent {
            at,
            source: source_id,
            serial,
            pass_offset,
            song_tick,
            frame_error,
            closes_prior_pass_at_end,
            kind: raw_kind,
        });

        let reported_pass_idx = if is_exact_final_wrap_release {
            self.config.arm.max_passes.get()
        } else {
            pass_offset + 1
        };
        let reported_pass_u64 = u64::try_from(reported_pass_idx)
            .map_err(|_| JobError::Limit("recorded pass ID overflow"))?;
        let pass_id = RecordedPassId::try_new(reported_pass_u64).map_err(preparation)?;
        Ok(CaptureEventDisposition::Recorded {
            pass: pass_id,
            occurrence: reported_occurrence,
        })
    }

    pub(crate) fn live_preview(&self) -> Result<LiveTakePreview, JobError> {
        let ProjectedTakeParts {
            passes,
            segments,
            held,
        } = self.build_projection(false, None)?;
        let held_notes = held
            .into_iter()
            .map(|note| {
                let pass_u64 = u64::try_from(note.start_pass_offset.saturating_add(1))
                    .map_err(|_| JobError::Limit("pass ID overflow"))?;
                let start_pass = RecordedPassId::try_new(pass_u64).map_err(preparation)?;
                Ok(LiveHeldNote {
                    source: note.source,
                    occurrence: note.occurrence,
                    start_pass,
                    start_tick: note.seg_start_tick,
                    pitch: note.pitch,
                    velocity: note.velocity,
                })
            })
            .collect::<Result<Vec<_>, JobError>>()?;
        Ok(LiveTakePreview {
            passes,
            completed_segments: segments,
            held_notes,
            unsupported_events_refused: self.unsupported_events_refused,
            capacity_exhausted: self.capacity_exhausted,
        })
    }

    /// Non-destructive seal: borrows `&self` so a fallible error never destroys the armed take.
    ///
    /// Computes the closing tick from the **same frontier** that drives pass accounting
    /// (audible position when device consumption is active, otherwise producer position),
    /// closing at `source.end()` whenever the seal frontier has reached or passed the final
    /// captured pass (including `MaxPassesReached`).
    pub(crate) fn seal(
        &self,
        reason: LoopRecordSealReason,
        clock: &LoopClock,
    ) -> Result<SealedLoopTake, JobError> {
        let source_start = self.config.arm.source.start();
        let source_end = self.config.arm.source.end();
        let seal_tick = if reason == LoopRecordSealReason::MaxPassesReached {
            source_end
        } else {
            let frontier_pos = if clock.consumed_frames().as_u64() > 0 {
                match clock.audible_position()? {
                    Some(pos) => pos,
                    None => clock.producer_position()?,
                }
            } else {
                clock.producer_position()?
            };
            let final_pass = self.base_loop_pass.map(|base| {
                LoopPassIndex::new(
                    base.as_u64()
                        .saturating_add(self.captured_pass_count.saturating_sub(1) as u64),
                )
            });
            match final_pass {
                Some(fp) if frontier_pos.pass() > fp => source_end,
                // If a half-tick-rounded NoteOn opened `final_pass` before the frontier itself
                // crossed the wrap, close at `source_start` (1-tick minimum) rather than using
                // the prior pass's near-`source_end` tick as a whole-pass closure.
                Some(fp) if frontier_pos.pass() < fp => source_start,
                _ => SongTick::new(
                    clock
                        .anchor()
                        .as_u64()
                        .checked_add(frontier_pos.tick().as_u64())
                        .ok_or(JobError::Limit("seal tick overflow"))?,
                ),
            }
        };
        let ProjectedTakeParts {
            passes, segments, ..
        } = self.build_projection(true, Some(seal_tick))?;
        Ok(SealedLoopTake {
            arm: self.config.arm.clone(),
            passes,
            segments,
            unsupported_events_refused: self.unsupported_events_refused,
            capacity_exhausted: self.capacity_exhausted,
            sealed_by: reason,
        })
    }

    fn build_projection(
        &self,
        close_held: bool,
        seal_tick: Option<SongTick>,
    ) -> Result<ProjectedTakeParts, JobError> {
        let pass_count = self.captured_pass_count;
        let mut passes = Vec::with_capacity(pass_count);
        for idx in 0..pass_count {
            let pass_u64 = u64::try_from(idx.saturating_add(1))
                .map_err(|_| JobError::Limit("recorded pass ID overflow"))?;
            passes.push(RecordedPassId::try_new(pass_u64).map_err(preparation)?);
        }
        if pass_count == 0 {
            return Ok(ProjectedTakeParts {
                passes,
                segments: Vec::new(),
                held: Vec::new(),
            });
        }

        let source_start = self.config.arm.source.start();
        let source_end = self.config.arm.source.end();

        // Sort raw events canonically by `(effective_pass, wrap_rank, at, source, serial)`:
        // - Ordinary events in pass `p` have `(p, 0, at, ...)`.
        // - Wrap-end `NoteOff`s (exact frame 0 OR last-half-tick rounded onto pass `p+1`)
        //   have `(p, 1, at, ...)`, so they ALWAYS close pass `p` strictly before ANY pass
        //   `p+1` event — even when a rounded `NoteOn` in pass `p+1` had an earlier `at`.
        let mut sorted = self.events.clone();
        sorted.sort_by_key(|ev| {
            let is_wrap_close =
                ev.closes_prior_pass_at_end && matches!(ev.kind, RawEventKind::NoteOff { .. });
            let effective_pass = if is_wrap_close {
                ev.pass_offset.saturating_sub(1)
            } else {
                ev.pass_offset
            };
            let wrap_rank = u8::from(is_wrap_close);
            (effective_pass, wrap_rank, ev.at, ev.source, ev.serial)
        });

        let mut sustain_state: BTreeMap<RecordingSourceId, bool> = self
            .sources
            .iter()
            .map(|(&id, s)| (id, s.initial_sustain))
            .collect();
        let mut pre_held: BTreeMap<RecordingSourceId, BTreeSet<MidiNote>> = self
            .sources
            .iter()
            .map(|(&id, s)| (id, s.initial_held_keys.clone()))
            .collect();
        let mut active: BTreeMap<(RecordingSourceId, MidiNote), ActiveNote> = BTreeMap::new();
        let mut segments: Vec<ProjectedLoopSegment> = Vec::new();

        let mut ev_idx = 0usize;
        for pass_offset in 0..pass_count {
            let pass_id = passes[pass_offset];

            // Process all events belonging to `pass_offset`, plus any NoteOff that landed at
            // the exact wrap boundary (or last half-tick rounding to wrap) starting
            // `pass_offset + 1` so the prior pass closes cleanly at `source_end`.
            while ev_idx < sorted.len() {
                let ev = sorted[ev_idx];
                let closes_at_this_pass_end = ev.pass_offset == pass_offset + 1
                    && ev.closes_prior_pass_at_end
                    && matches!(ev.kind, RawEventKind::NoteOff { .. });
                if ev.pass_offset > pass_offset && !closes_at_this_pass_end {
                    break;
                }
                if ev.pass_offset < pass_offset {
                    ev_idx += 1;
                    continue;
                }
                ev_idx += 1;

                let event_tick = if closes_at_this_pass_end {
                    source_end
                } else {
                    ev.song_tick
                };

                match ev.kind {
                    RawEventKind::SustainPedal { pressed } => {
                        sustain_state.insert(ev.source, pressed);
                    }
                    RawEventKind::NoteOff { key } => {
                        if let Some(note) = active.remove(&(ev.source, key)) {
                            let end_tick =
                                clamp_nonempty_end(note.seg_start_tick, event_tick, source_end);
                            segments.push(ProjectedLoopSegment {
                                pass: pass_id,
                                occurrence: note.occurrence,
                                start: note.seg_start_tick,
                                end: end_tick,
                                pitch: note.pitch,
                                velocity: note.velocity,
                                onset_error: note.onset_error,
                                release_error: ev.frame_error,
                                attack: note.seg_attack,
                                continues: false,
                                ending: LoopSegmentEnding::KeyRelease,
                            });
                        } else if let Some(held_set) = pre_held.get_mut(&ev.source) {
                            held_set.remove(&key);
                        }
                    }
                    RawEventKind::NoteOn {
                        key,
                        velocity,
                        occurrence,
                    } => {
                        if let Some(prev) = active.remove(&(ev.source, key)) {
                            let end_tick =
                                clamp_nonempty_end(prev.seg_start_tick, event_tick, source_end);
                            let pedal = sustain_state.get(&ev.source).copied();
                            segments.push(ProjectedLoopSegment {
                                pass: pass_id,
                                occurrence: prev.occurrence,
                                start: prev.seg_start_tick,
                                end: end_tick,
                                pitch: prev.pitch,
                                velocity: prev.velocity,
                                onset_error: prev.onset_error,
                                release_error: ev.frame_error,
                                attack: prev.seg_attack,
                                continues: false,
                                ending: LoopSegmentEnding::SyntheticClosure {
                                    key_held: true,
                                    pedal_held: pedal,
                                },
                            });
                        }
                        active.insert(
                            (ev.source, key),
                            ActiveNote {
                                source: ev.source,
                                occurrence,
                                pitch: key,
                                velocity,
                                start_pass_offset: pass_offset,
                                seg_start_tick: event_tick,
                                seg_attack: true,
                                onset_error: ev.frame_error,
                            },
                        );
                    }
                }
            }

            // First close any active notes whose source was fenced in or before `pass_offset`
            // (honored in BOTH non-final passes, the final pass, and live_preview!).
            let mut remaining_after_fence = BTreeMap::new();
            for ((src, key), note) in active {
                let fence_here = self
                    .sources
                    .get(&src)
                    .and_then(|s| s.fence)
                    .filter(|f| f.pass_offset.is_none_or(|fp| fp <= pass_offset));
                if let Some(fence) = fence_here {
                    // `fence.tick` belongs to `fence.pass_offset`; if a half-tick-rounded NoteOn
                    // projected into a strictly later pass (`fp < pass_offset`), the fence landed
                    // at the boundary entering this pass (`source_start`), never at `source_end`.
                    let raw_fence_tick = if fence.pass_offset == Some(pass_offset) {
                        fence.tick
                    } else {
                        source_start
                    };
                    let fence_end =
                        clamp_nonempty_end(note.seg_start_tick, raw_fence_tick, source_end);
                    let pedal = sustain_state.get(&src).copied();
                    segments.push(ProjectedLoopSegment {
                        pass: pass_id,
                        occurrence: note.occurrence,
                        start: note.seg_start_tick,
                        end: fence_end,
                        pitch: note.pitch,
                        velocity: note.velocity,
                        onset_error: note.onset_error,
                        release_error: NativeFrameError::new(0),
                        attack: note.seg_attack,
                        continues: false,
                        ending: LoopSegmentEnding::SyntheticClosure {
                            key_held: true,
                            pedal_held: pedal,
                        },
                    });
                } else {
                    remaining_after_fence.insert((src, key), note);
                }
            }
            active = remaining_after_fence;

            // Carry unfenced active notes across non-final passes, or close them on final seal.
            if pass_offset + 1 < pass_count {
                let mut next_active = BTreeMap::new();
                for ((src, key), note) in active {
                    segments.push(ProjectedLoopSegment {
                        pass: pass_id,
                        occurrence: note.occurrence,
                        start: note.seg_start_tick,
                        end: source_end,
                        pitch: note.pitch,
                        velocity: note.velocity,
                        onset_error: note.onset_error,
                        release_error: NativeFrameError::new(0),
                        attack: note.seg_attack,
                        continues: true,
                        ending: LoopSegmentEnding::LoopContinuation,
                    });
                    next_active.insert(
                        (src, key),
                        ActiveNote {
                            source: note.source,
                            occurrence: note.occurrence,
                            pitch: note.pitch,
                            velocity: note.velocity,
                            start_pass_offset: note.start_pass_offset,
                            seg_start_tick: source_start,
                            seg_attack: false,
                            onset_error: NativeFrameError::new(0),
                        },
                    );
                }
                active = next_active;
            } else if close_held {
                let close_target = seal_tick
                    .filter(|&t| t >= source_start && t <= source_end)
                    .unwrap_or(source_end);
                for ((src, _), note) in std::mem::take(&mut active) {
                    let end_tick =
                        clamp_nonempty_end(note.seg_start_tick, close_target, source_end);
                    let pedal = sustain_state.get(&src).copied();
                    segments.push(ProjectedLoopSegment {
                        pass: pass_id,
                        occurrence: note.occurrence,
                        start: note.seg_start_tick,
                        end: end_tick,
                        pitch: note.pitch,
                        velocity: note.velocity,
                        onset_error: note.onset_error,
                        release_error: NativeFrameError::new(0),
                        attack: note.seg_attack,
                        continues: false,
                        ending: LoopSegmentEnding::SyntheticClosure {
                            key_held: true,
                            pedal_held: pedal,
                        },
                    });
                }
            }
        }

        let remaining_held: Vec<ActiveNote> = active.into_values().collect();
        Ok(ProjectedTakeParts {
            passes,
            segments,
            held: remaining_held,
        })
    }
}

fn clamp_nonempty_end(start: SongTick, candidate: SongTick, source_end: SongTick) -> SongTick {
    let clamped = if candidate > source_end {
        source_end
    } else {
        candidate
    };
    if clamped > start {
        clamped
    } else {
        SongTick::new(start.as_u64().saturating_add(1).min(source_end.as_u64()))
    }
}
