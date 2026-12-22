//! Shared project-tempo pattern loop playback, authoritative audible clock,
//! mid-pass schedule splicing, live monitoring, and temporary take overlay handoff.
//!
//! Designed as the canonical Core runtime for Tracker T4–T5 and Piano Roll so both
//! views share one tempo-exact clock, one full-pattern reader, and one audio session
//! without artificial gate shortening or double playback across take commits.
//!
//! **Threading contract:** [`PatternLoopPlayback`] is a **cold producer-thread owner**
//! (like [`super::arrangement_playback::ArrangementPlayback`] and [`super::audition::Audition`]).
//! It is never called on the real-time hardware audio callback thread; the producer thread
//! renders blocks into a lock-free ring buffer drained by the device callback.

use super::{
    audition::CutoffControls,
    live_parameters::{LiveParameterTable, LiveParameterTarget, ParameterValue},
    observation::ObservationMap,
    offline_export, preparation,
};
use crate::owned_patch::{GraphRoute, MixPolicy, VoiceOwnership, compile_route, sources};
use std::collections::BTreeMap;
use std::num::NonZeroU64;
use synth_core_v2::{DeviceSampleRate, MidiNote, Semitones};
use synth_engine_v2::{
    host::{
        ConnectionGeneration, EndpointId,
        input::{InputCapacity, InputLimits, SimulatedNoteInput},
        live::{AuditionId, AuditionOutcome, LiveInputError, LiveInputStream, UpdateVersion},
    },
    observe::{ObservationSubscriptions, TelemetryConsumer, TelemetryTransport},
    plan::CompiledPlan,
    profile::HostProfile,
    quantities::{
        ChannelLayout, EventCount, PreparedBytes, ProjectionTickCount, SampleRate, TapCount,
        VoiceCount,
    },
    recording::{notes::Midi1Input, projection::ProjectionTable},
    render::AudioBlockMut,
    tempo::{MusicalTick, TempoMap},
    time::{FrameCount, FrameDelta, PlanPosition, QUANTUM_FRAMES, SampleTime},
};
use synth_project_v2::{
    authoring::{
        jobs::{JobError, JobStage},
        operations::NoteCommitMode,
        recording::{
            LoopCommitDraft, LoopCommitPreview, OwnedLoopNoteProjection, RecordingLimits,
            preview_loop_commit,
        },
        revision::{ProjectRevision, ProjectSnapshot},
    },
    automation::SongTick,
    identity::{InstrumentId, NoteId, PatternId},
    notes::{ClipTick, NoteVelocity, TickSpan},
    patterns::ClipLength,
    sampling::KeyRange,
};

const HOST_BYTES: PreparedBytes = PreparedBytes::measured(128 << 20);
const LIVE_EVENT_QUOTA: EventCount = EventCount::measured(128);
const MAX_PROJECTION_TICKS: ProjectionTickCount = ProjectionTickCount::measured(1_048_576);
const PROJECTION_TABLE_BYTES: PreparedBytes = PreparedBytes::measured(16 << 20);

fn rendering(reason: impl std::fmt::Display) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: reason.to_string(),
    }
}

/// Zero-based count of completed loop wraps since playback start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct LoopPassIndex(u64);

impl LoopPassIndex {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Result<Self, JobError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(JobError::Limit("loop pass index overflow"))
    }
}

/// Count of loop wrap boundaries crossed during a render call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[must_use]
pub struct LoopWrapCount(u64);

impl LoopWrapCount {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, JobError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(JobError::Limit("loop wrap count overflow"))
    }
}

/// Stable identifier for a temporary take overlay layered over pattern playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct OverlayTakeId(NonZeroU64);

impl OverlayTakeId {
    pub fn try_new(value: u64) -> Result<Self, JobError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or_else(|| preparation("Overlay take ID must be nonzero"))
    }

    pub const fn as_u64(self) -> u64 {
        self.0.get()
    }
}

/// Validated half-open musical loop window `[start, end)` relative to pattern origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PatternLoopWindow {
    start: ClipTick,
    end: ClipTick,
}

impl PatternLoopWindow {
    pub fn new(start: ClipTick, end: ClipTick) -> Result<Self, JobError> {
        if start >= end {
            return Err(preparation(
                "Pattern loop window must have end strictly greater than start",
            ));
        }
        Ok(Self { start, end })
    }

    pub const fn full_pattern(length: ClipLength) -> Self {
        Self {
            start: ClipTick::new(0),
            end: ClipTick::new(length.as_u64()),
        }
    }

    pub const fn start(self) -> ClipTick {
        self.start
    }

    pub const fn end(self) -> ClipTick {
        self.end
    }

    pub const fn length(self) -> TickSpan {
        TickSpan::new(self.end.as_u64() - self.start.as_u64())
    }
}

/// Validated non-zero MIDI 1 7-bit velocity byte (`1..=127`).
///
/// MIDI 1 reserves velocity byte `0` for `NoteOff`. Normalized authored velocities
/// strictly above `0.0` are explicitly quantized to `1..=127` with floor `1` so very
/// soft authored notes remain audible rather than turning into synthetic note-offs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
struct MidiVelocityByte(u8);

impl MidiVelocityByte {
    fn from_note_velocity(velocity: NoteVelocity) -> Option<Self> {
        let normalized = velocity.as_unit().as_normalized().as_f32();
        if normalized <= 0.0 || !normalized.is_finite() {
            return None;
        }
        // Proven in 1.0..=127.0 after `.round().clamp(1.0, 127.0)`.
        #[allow(clippy::cast_possible_truncation)]
        let byte = (normalized * 127.0).round().clamp(1.0, 127.0) as u8;
        Some(Self(byte))
    }

    const fn as_u8(self) -> u8 {
        self.0
    }
}

/// Checked monotonic per-source event serial for [`AuditionId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[must_use]
struct EventSerial(u64);

impl EventSerial {
    fn next(self) -> Result<Self, JobError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(JobError::Limit("pattern loop event serial overflow"))
    }

    const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Exact loop position derived from consumed or rendered audio frames.
/// Private fields enforce that `tick` always lies strictly within `[window.start, window.end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LoopPosition {
    pass: LoopPassIndex,
    frame_in_pass: FrameCount,
    tick: ClipTick,
}

impl LoopPosition {
    pub const fn pass(self) -> LoopPassIndex {
        self.pass
    }

    pub const fn frame_in_pass(self) -> FrameCount {
        self.frame_in_pass
    }

    pub const fn tick(self) -> ClipTick {
        self.tick
    }
}

/// Exact musical mapping of a captured engine-time input event under [`LoopClock`].
///
/// Private fields enforce the half-open window invariant:
/// - `(capture_pass, frame_in_pass)` identifies the captured pass and frame within the
///   current continuous (non-seeked) playback segment.
/// - `(projected_pass, tick)` identifies the nearest certified tick strictly inside
///   `[window.start, window.end)` (when a frame in the final half-tick of `capture_pass`
///   rounds to `window.end`, `projected_pass = capture_pass + 1` and `tick = window.start`).
/// - `frame_error` is the exact signed distance from the captured frame to
///   `(projected_pass, tick)`'s forward frame (`TAKE-INV-004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct MappedInputPosition {
    capture_pass: LoopPassIndex,
    frame_in_pass: FrameCount,
    projected_pass: LoopPassIndex,
    tick: ClipTick,
    frame_error: FrameDelta,
    applied_offset: FrameDelta,
}

impl MappedInputPosition {
    pub const fn capture_pass(self) -> LoopPassIndex {
        self.capture_pass
    }

    pub const fn frame_in_pass(self) -> FrameCount {
        self.frame_in_pass
    }

    pub const fn projected_pass(self) -> LoopPassIndex {
        self.projected_pass
    }

    pub const fn tick(self) -> ClipTick {
        self.tick
    }

    pub const fn frame_error(self) -> FrameDelta {
        self.frame_error
    }

    pub const fn applied_offset(self) -> FrameDelta {
        self.applied_offset
    }
}

/// Explicit render-deadline status for an onset injected or updated mid-pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum RenderDeadlineCheck {
    /// Onset lies at or after the current producer position and is scheduled in `pass`.
    ReachableInCurrentPass {
        pass: LoopPassIndex,
        onset_frame: FrameCount,
        margin_frames: FrameCount,
    },
    /// Note was already sounding through the temporary take overlay being replaced and was
    /// seamlessly adopted by the committed revision without re-triggering or dropping.
    AdoptedFromOverlay {
        pass: LoopPassIndex,
        onset_frame: FrameCount,
    },
    /// Onset precedes the current producer position (already rendered for `missed_pass`);
    /// retained and scheduled for `next_pass`.
    MissedCurrentPass {
        missed_pass: LoopPassIndex,
        next_pass: LoopPassIndex,
        onset_frame: FrameCount,
        producer_frame: FrameCount,
        late_by_frames: FrameCount,
    },
}

#[derive(Debug, Clone, Copy)]
enum ClockSegmentKind {
    Playing {
        loop_start_frame: FrameCount,
        pass_base: LoopPassIndex,
    },
    Stopped {
        held_pass: LoopPassIndex,
        held_frame_in_pass: FrameCount,
    },
}

#[derive(Debug, Clone, Copy)]
struct ClockSegment {
    rendered_origin: FrameCount,
    kind: ClockSegmentKind,
}

#[derive(Debug, Clone, Copy)]
struct LocatedFrame {
    pass: LoopPassIndex,
    frame_in_pass: FrameCount,
    playing: bool,
}

/// Single authoritative project-tempo loop clock and input timestamp mapper.
///
/// Separates continuous stream frames (`rendered_frames`), device-consumed frames
/// (`consumed_frames`), and loop transport segments (playing, seeked, or stopped), and owns
/// one explicit calibrated latency offset (`FrameDelta`) recorded on every mapped input
/// (`TAKE-INV-004`).
#[must_use]
pub struct LoopClock {
    tempo: TempoMap,
    rate: DeviceSampleRate,
    anchor: SongTick,
    window: PatternLoopWindow,
    base_frame: FrameCount,
    loop_frames: FrameCount,
    table: ProjectionTable,
    rendered_frames: FrameCount,
    consumed_frames: FrameCount,
    calibrated_offset: FrameDelta,
    segments: Vec<ClockSegment>,
}

impl LoopClock {
    /// Prepare a certified project-tempo loop clock over `[anchor + window.start, anchor + window.end]`.
    pub fn prepare(
        snapshot: &ProjectSnapshot,
        rate: DeviceSampleRate,
        anchor: SongTick,
        window: PatternLoopWindow,
    ) -> Result<Self, JobError> {
        let (_, host, limits) = offline_export::audition_settings(rate)?;
        let tempo = sources::tempo(snapshot, host, limits.clock).map_err(preparation)?;
        Self::from_tempo_map(tempo, rate, anchor, window)
    }

    /// Prepare a certified loop clock from an explicit [`TempoMap`].
    /// Refuses if `tempo.sample_rate()` does not match `rate`.
    pub fn from_tempo_map(
        tempo: TempoMap,
        rate: DeviceSampleRate,
        anchor: SongTick,
        window: PatternLoopWindow,
    ) -> Result<Self, JobError> {
        let expected_rate = SampleRate::new(rate.as_f32()).map_err(preparation)?;
        if tempo.sample_rate() != expected_rate {
            return Err(preparation(
                "TempoMap sample rate does not match DeviceSampleRate",
            ));
        }
        let start_tick = anchor
            .as_u64()
            .checked_add(window.start().as_u64())
            .map(MusicalTick::new)
            .ok_or_else(|| preparation("Loop anchor + start overflows"))?;
        let end_tick = anchor
            .as_u64()
            .checked_add(window.end().as_u64())
            .map(MusicalTick::new)
            .ok_or_else(|| preparation("Loop anchor + end overflows"))?;
        let base_pos = tempo.position_of(start_tick).map_err(preparation)?;
        let end_pos = tempo.position_of(end_tick).map_err(preparation)?;
        let loop_len = end_pos
            .as_u64()
            .checked_sub(base_pos.as_u64())
            .filter(|&frames| frames > 0)
            .ok_or_else(|| preparation("Loop window resolves to zero audio frames"))?;
        let table = ProjectionTable::prepare_bounded(
            &tempo,
            start_tick,
            end_tick,
            MAX_PROJECTION_TICKS,
            PROJECTION_TABLE_BYTES,
        )
        .map_err(preparation)?;
        Ok(Self {
            tempo,
            rate,
            anchor,
            window,
            base_frame: FrameCount::new(base_pos.as_u64()),
            loop_frames: FrameCount::new(loop_len),
            table,
            rendered_frames: FrameCount::ZERO,
            consumed_frames: FrameCount::ZERO,
            calibrated_offset: FrameDelta::ZERO,
            segments: vec![ClockSegment {
                rendered_origin: FrameCount::ZERO,
                kind: ClockSegmentKind::Playing {
                    loop_start_frame: FrameCount::ZERO,
                    pass_base: LoopPassIndex::ZERO,
                },
            }],
        })
    }

    pub const fn tempo(&self) -> &TempoMap {
        &self.tempo
    }

    pub const fn rate(&self) -> DeviceSampleRate {
        self.rate
    }

    pub const fn anchor(&self) -> SongTick {
        self.anchor
    }

    pub const fn window(&self) -> PatternLoopWindow {
        self.window
    }

    pub const fn loop_frames(&self) -> FrameCount {
        self.loop_frames
    }

    /// Total continuous audio stream frames rendered since session start (tracks stream clock
    /// continuously, including across stop/panic/resume).
    pub const fn rendered_frames(&self) -> FrameCount {
        self.rendered_frames
    }

    pub const fn consumed_frames(&self) -> FrameCount {
        self.consumed_frames
    }

    /// Number of rendered frames currently buffered ahead of confirmed device consumption.
    pub const fn queue_delay_frames(&self) -> FrameCount {
        FrameCount::new(
            self.rendered_frames
                .as_u64()
                .saturating_sub(self.consumed_frames.as_u64()),
        )
    }

    pub const fn calibrated_offset(&self) -> FrameDelta {
        self.calibrated_offset
    }

    /// Configure the single calibrated frame offset applied to audible time and input mapping.
    /// Refuses if the resulting audible frame would precede retained clock history.
    pub fn set_calibrated_offset(&mut self, offset: FrameDelta) -> Result<(), JobError> {
        if let Some(audible) = apply_frame_offset_opt(self.consumed_frames, offset)? {
            let earliest = self
                .segments
                .first()
                .ok_or_else(|| rendering("Loop clock segment history is empty"))?
                .rendered_origin;
            if audible < earliest {
                return Err(rendering(
                    "Calibrated offset moves audible time before retained clock history",
                ));
            }
        }
        self.calibrated_offset = offset;
        Ok(())
    }

    /// Advance confirmed audio-device consumption. Must be monotonic and cannot exceed
    /// `rendered_frames()`.
    pub fn record_consumed_frames(&mut self, consumed: FrameCount) -> Result<(), JobError> {
        if consumed < self.consumed_frames {
            return Err(rendering("Consumed audio frames cannot retreat"));
        }
        if consumed > self.rendered_frames {
            return Err(rendering(
                "Consumed audio frames cannot exceed rendered frames",
            ));
        }
        self.consumed_frames = consumed;
        self.prune_segments();
        Ok(())
    }

    /// Forward-law conversion from pattern-local `ClipTick` to exact frame offset within
    /// `[0, loop_frames]`. Refuses out-of-window ticks without clamping (`TAKE-INV-004`).
    pub fn tick_to_frame(&self, tick: ClipTick) -> Result<FrameCount, JobError> {
        if tick < self.window.start() || tick > self.window.end() {
            return Err(preparation("Tick lies outside pattern loop window"));
        }
        let song_tick = self
            .anchor
            .as_u64()
            .checked_add(tick.as_u64())
            .map(MusicalTick::new)
            .ok_or_else(|| preparation("Musical tick overflow"))?;
        let pos = self.tempo.position_of(song_tick).map_err(preparation)?;
        let offset = pos
            .as_u64()
            .checked_sub(self.base_frame.as_u64())
            .ok_or_else(|| preparation("Tick resolved before loop base frame"))?;
        if offset > self.loop_frames.as_u64() {
            return Err(preparation("Tick resolved beyond certified loop end frame"));
        }
        Ok(FrameCount::new(offset))
    }

    /// Producer render position (ahead of audible playback by `queue_delay_frames()`).
    pub fn producer_position(&self) -> Result<LoopPosition, JobError> {
        self.position_at_engine_frame(self.rendered_frames)
    }

    /// Audible engine time derived from confirmed consumed frames plus calibrated offset.
    /// Returns `Ok(None)` only during pre-roll when a negative offset precedes stream frame 0.
    pub fn audible_engine_time(&self) -> Result<Option<SampleTime>, JobError> {
        Ok(
            apply_frame_offset_opt(self.consumed_frames, self.calibrated_offset)?
                .map(|frame| SampleTime::new(frame.as_u64())),
        )
    }

    /// Audible playhead derived strictly from confirmed consumed frames (never UI wall clock
    /// or producer render position). Returns `Ok(None)` only during pre-roll before frame 0.
    pub fn audible_position(&self) -> Result<Option<LoopPosition>, JobError> {
        let Some(frame) = apply_frame_offset_opt(self.consumed_frames, self.calibrated_offset)?
        else {
            return Ok(None);
        };
        self.position_at_engine_frame(frame).map(Some)
    }

    /// Map a captured input timestamp (`engine_time`) to exact pass, frame-in-pass, and
    /// certified `TAKE-INV-004` musical tick strictly inside `[window.start, window.end)`.
    ///
    /// Refuses timestamps that precede retained clock history (e.g., pruned before a seek),
    /// fall during stopped transport, or lie outside the certified projection table.
    pub fn map_input_timestamp(
        &self,
        engine_time: SampleTime,
    ) -> Result<MappedInputPosition, JobError> {
        let adjusted = apply_frame_offset_checked(
            FrameCount::new(engine_time.as_u64()),
            self.calibrated_offset,
        )?;
        let located = self.locate_frame(adjusted)?;
        if !located.playing {
            return Err(rendering(
                "Input timestamp falls during stopped loop transport",
            ));
        }
        let plan_pos = PlanPosition::new(
            self.base_frame
                .as_u64()
                .checked_add(located.frame_in_pass.as_u64())
                .ok_or_else(|| rendering("Plan position overflow"))?,
        );
        let proj = self.table.lookup(plan_pos).map_err(rendering)?;
        let local_tick = proj
            .tick()
            .as_u64()
            .checked_sub(self.anchor.as_u64())
            .ok_or_else(|| rendering("Projected tick precedes loop anchor"))?;
        // A frame in the last half-tick of `capture_pass` whose nearest certified tick is
        // `window.end` maps to `projected_pass = capture_pass + 1` at `window.start`, while
        // `(capture_pass, frame_in_pass)` still identifies the exact captured frame.
        let (projected_pass, tick) = if local_tick == self.window.end().as_u64() {
            (located.pass.next()?, self.window.start())
        } else {
            (located.pass, ClipTick::new(local_tick))
        };
        Ok(MappedInputPosition {
            capture_pass: located.pass,
            frame_in_pass: located.frame_in_pass,
            projected_pass,
            tick,
            frame_error: proj.error(),
            applied_offset: self.calibrated_offset,
        })
    }

    /// Check whether an onset at `onset_tick` can still be scheduled in the currently
    /// rendering pass or has already been passed by the producer render frontier.
    pub fn check_render_deadline(
        &self,
        onset_tick: ClipTick,
    ) -> Result<RenderDeadlineCheck, JobError> {
        if onset_tick < self.window.start() || onset_tick >= self.window.end() {
            return Err(preparation("Onset tick lies outside half-open loop window"));
        }
        let onset_frame = self.tick_to_frame(onset_tick)?;
        self.check_frame_deadline(onset_frame)
    }

    fn check_frame_deadline(
        &self,
        onset_frame: FrameCount,
    ) -> Result<RenderDeadlineCheck, JobError> {
        let producer = self.producer_position()?;
        if onset_frame >= producer.frame_in_pass {
            Ok(RenderDeadlineCheck::ReachableInCurrentPass {
                pass: producer.pass,
                onset_frame,
                margin_frames: FrameCount::new(
                    onset_frame.as_u64() - producer.frame_in_pass.as_u64(),
                ),
            })
        } else {
            Ok(RenderDeadlineCheck::MissedCurrentPass {
                missed_pass: producer.pass,
                next_pass: producer.pass.next()?,
                onset_frame,
                producer_frame: producer.frame_in_pass,
                late_by_frames: FrameCount::new(
                    producer.frame_in_pass.as_u64() - onset_frame.as_u64(),
                ),
            })
        }
    }

    fn advance_rendered(&mut self, frames: FrameCount) -> Result<(), JobError> {
        self.rendered_frames = FrameCount::new(
            self.rendered_frames
                .as_u64()
                .checked_add(frames.as_u64())
                .ok_or(JobError::Limit("rendered frame counter overflow"))?,
        );
        Ok(())
    }

    fn record_seek(&mut self, target_frame: FrameCount, playing: bool) -> Result<(), JobError> {
        let current = self.locate_frame(self.rendered_frames)?;
        let wrapped_target = FrameCount::new(target_frame.as_u64() % self.loop_frames.as_u64());
        let kind = if playing {
            ClockSegmentKind::Playing {
                loop_start_frame: wrapped_target,
                pass_base: current.pass,
            }
        } else {
            ClockSegmentKind::Stopped {
                held_pass: current.pass,
                held_frame_in_pass: wrapped_target,
            }
        };
        self.push_segment(ClockSegment {
            rendered_origin: self.rendered_frames,
            kind,
        });
        Ok(())
    }

    fn record_stop(&mut self) -> Result<(), JobError> {
        let current = self.locate_frame(self.rendered_frames)?;
        if !current.playing {
            return Ok(());
        }
        self.push_segment(ClockSegment {
            rendered_origin: self.rendered_frames,
            kind: ClockSegmentKind::Stopped {
                held_pass: current.pass,
                held_frame_in_pass: current.frame_in_pass,
            },
        });
        Ok(())
    }

    fn record_resume(&mut self) -> Result<(), JobError> {
        let current = self.locate_frame(self.rendered_frames)?;
        if current.playing {
            return Ok(());
        }
        self.push_segment(ClockSegment {
            rendered_origin: self.rendered_frames,
            kind: ClockSegmentKind::Playing {
                loop_start_frame: current.frame_in_pass,
                pass_base: current.pass,
            },
        });
        Ok(())
    }

    fn push_segment(&mut self, segment: ClockSegment) {
        if let Some(last) = self.segments.last_mut()
            && last.rendered_origin == segment.rendered_origin
        {
            *last = segment;
        } else {
            self.segments.push(segment);
        }
        self.prune_segments();
    }

    fn prune_segments(&mut self) {
        let Ok(Some(audible_floor)) =
            apply_frame_offset_opt(self.consumed_frames, self.calibrated_offset)
        else {
            return;
        };
        if let Some(keep_idx) = self
            .segments
            .iter()
            .rposition(|seg| seg.rendered_origin <= audible_floor)
            && keep_idx > 0
        {
            self.segments.drain(0..keep_idx);
        }
    }

    fn locate_frame(&self, engine_frame: FrameCount) -> Result<LocatedFrame, JobError> {
        let Some(seg) = self
            .segments
            .iter()
            .rev()
            .find(|seg| seg.rendered_origin <= engine_frame)
            .copied()
        else {
            return Err(rendering(
                "Timestamp precedes retained loop clock segment history",
            ));
        };
        match seg.kind {
            ClockSegmentKind::Stopped {
                held_pass,
                held_frame_in_pass,
            } => Ok(LocatedFrame {
                pass: held_pass,
                frame_in_pass: held_frame_in_pass,
                playing: false,
            }),
            ClockSegmentKind::Playing {
                loop_start_frame,
                pass_base,
            } => {
                let loop_len = self.loop_frames.as_u64();
                let elapsed = engine_frame
                    .as_u64()
                    .checked_sub(seg.rendered_origin.as_u64())
                    .and_then(|d| d.checked_add(loop_start_frame.as_u64()))
                    .ok_or_else(|| rendering("Loop clock frame arithmetic overflow"))?;
                let pass = pass_base
                    .as_u64()
                    .checked_add(elapsed / loop_len)
                    .map(LoopPassIndex::new)
                    .ok_or(JobError::Limit("loop pass index overflow"))?;
                let frame_in_pass = FrameCount::new(elapsed % loop_len);
                Ok(LocatedFrame {
                    pass,
                    frame_in_pass,
                    playing: true,
                })
            }
        }
    }

    /// Compute the floor musical tick in `[window.start, window.end)` for `frame_in_pass < loop_frames`.
    /// Because `frame_in_pass < loop_frames` and `position_of(window.end) == base_frame + loop_frames`,
    /// the floor tick is strictly `< window.end`, monotonically nondecreasing, and valid for `seek`.
    fn floor_tick_in_window(&self, frame_in_pass: FrameCount) -> Result<ClipTick, JobError> {
        let plan_pos = PlanPosition::new(
            self.base_frame
                .as_u64()
                .checked_add(frame_in_pass.as_u64())
                .ok_or_else(|| rendering("Plan position overflow"))?,
        );
        let proj = self.table.lookup(plan_pos).map_err(rendering)?;
        let mut tick = proj
            .tick()
            .as_u64()
            .checked_sub(self.anchor.as_u64())
            .ok_or_else(|| rendering("Projected tick precedes loop anchor"))?;
        // If nearest tick rounded ahead of `frame_in_pass` (including to `window.end`),
        // step back one tick to obtain the exact floor tick within `[window.start, window.end)`.
        if (proj.error().as_i64() > 0 || tick >= self.window.end().as_u64())
            && tick > self.window.start().as_u64()
        {
            tick -= 1;
        }
        Ok(ClipTick::new(tick))
    }

    fn position_at_engine_frame(&self, engine_frame: FrameCount) -> Result<LoopPosition, JobError> {
        let located = self.locate_frame(engine_frame)?;
        let tick = self.floor_tick_in_window(located.frame_in_pass)?;
        Ok(LoopPosition {
            pass: located.pass,
            frame_in_pass: located.frame_in_pass,
            tick,
        })
    }
}

fn apply_frame_offset_opt(
    frame: FrameCount,
    offset: FrameDelta,
) -> Result<Option<FrameCount>, JobError> {
    let raw = offset.as_i64();
    if raw >= 0 {
        frame
            .as_u64()
            .checked_add(raw.unsigned_abs())
            .map(|v| Some(FrameCount::new(v)))
            .ok_or_else(|| rendering("Calibrated frame timestamp overflows"))
    } else {
        Ok(frame
            .as_u64()
            .checked_sub(raw.unsigned_abs())
            .map(FrameCount::new))
    }
}

fn apply_frame_offset_checked(
    frame: FrameCount,
    offset: FrameDelta,
) -> Result<FrameCount, JobError> {
    apply_frame_offset_opt(frame, offset)?
        .ok_or_else(|| rendering("Calibrated input timestamp precedes playback epoch"))
}

/// Classification of a snapshot edit relative to an active pattern loop session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternUpdateClassification {
    /// Only editor metadata (e.g., `SetNoteLane`, `row_grid`) or unrelated project entities
    /// changed. Clock and playback continue untouched.
    EditorOnly,
    /// Notes, order, or length of the playing pattern changed while tempo and instrument
    /// remained identical.
    PatternNotesChanged { length_changed: bool },
    /// Transport tempo, instrument patch, assets, document instance, or pattern existence
    /// changed; requires full recompilation.
    RequiresRecompile { reason: &'static str },
}

/// Classify whether a transition from `before` to `after` is editor-only (no clock reset),
/// a live note edit, or requires recompiling the playing pattern loop.
#[must_use]
pub fn classify_pattern_update(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    pattern_id: PatternId,
    instrument_id: InstrumentId,
) -> PatternUpdateClassification {
    classify_update(
        before,
        after,
        pattern_id,
        instrument_id,
        InstrumentUpdates::Snapshot,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InstrumentUpdates {
    Snapshot,
    LiveLane,
}

// The host checks target availability and submits live values. Independently
// require all graph structure, performance settings and non-live fields to match.
fn live_instrument_change(
    before: &synth_project_v2::document::InstrumentInstance,
    after: &synth_project_v2::document::InstrumentInstance,
    snapshot: &ProjectSnapshot,
) -> bool {
    use synth_project_v2::graph::NodeDefinition::*;
    let mut candidate = before.clone();
    candidate.name.clone_from(&after.name);
    candidate.description.clone_from(&after.description);
    candidate.category = after.category;
    candidate.color = after.color;
    candidate.trim = after.trim;
    candidate.patch.metadata.clone_from(&after.patch.metadata);
    candidate.patch.output_trim = after.patch.output_trim;
    candidate.channel.mix.volume = after.channel.mix.volume;
    candidate.channel.mix.pan = after.channel.mix.pan;
    for (old, new) in [
        (&mut candidate.patch.graph, &after.patch.graph),
        (&mut candidate.channel.inserts, &after.channel.inserts),
    ] {
        for (old, new) in old.nodes.iter_mut().zip(&new.nodes) {
            old.description.clone_from(&new.description);
            match (&mut old.definition, &new.definition) {
                (Filter(l), Filter(r)) => {
                    l.cutoff = r.cutoff;
                    l.resonance = r.resonance;
                }
                (Oscillator(l), Oscillator(r)) => {
                    l.level = r.level;
                }
                (Amplifier(l), Amplifier(r)) => {
                    l.level = r.level;
                    l.pan = r.pan;
                }
                (Lfo(l), Lfo(r)) => {
                    l.rate = r.rate;
                    l.depth = r.depth;
                }
                (Envelope(l), Envelope(r)) => {
                    l.attack = r.attack;
                    l.decay = r.decay;
                    l.sustain = r.sustain;
                    l.release = r.release;
                    l.velocity_sensitivity = r.velocity_sensitivity;
                }
                (Sampler(l), Sampler(r)) => {
                    l.level = r.level;
                    l.velocity_sensitivity = r.velocity_sensitivity;
                }
                (Distortion(l), Distortion(r)) => {
                    l.drive = r.drive;
                    l.tone = r.tone;
                    l.mix = r.mix;
                }
                (Delay(l), Delay(r)) => {
                    l.time_left = r.time_left;
                    l.time_right = r.time_right;
                    l.feedback = r.feedback;
                    l.mix = r.mix;
                    l.high_cut_position = r.high_cut_position;
                }
                (SpectralBlur(l), SpectralBlur(r)) => {
                    l.freeze = r.freeze;
                }
                (GranularFx(l), GranularFx(r)) => {
                    l.freeze = r.freeze;
                }
                (Script(l), Script(r)) if l != r => {
                    if l.parameter_state()
                        .values()
                        .iter()
                        .any(|entry| r.parameter_state().value(entry.id).is_none())
                    {
                        return false;
                    }
                    let Some((_, _, owner)) =
                        synth_project_v2::authoring::parameter_fields::nodes(snapshot.document())
                            .find(|(_, id, _)| *id == old.id)
                    else {
                        return false;
                    };
                    let Ok(fields) = owner.descriptors() else {
                        return false;
                    };
                    for entry in r.parameter_state().values() {
                        if l.parameter_state().value(entry.id) == Some(entry.value) {
                            continue;
                        }
                        let path = format!("/parameters/{}", entry.id.as_u16());
                        if !fields.iter().any(|d| {
                            d["path"].as_str() == Some(path.as_str())
                                && d["playback_diagnostic"].is_null()
                        }) {
                            return false;
                        }
                    }
                    if let Ok(updated) = l.with_values(r.parameter_state().values().to_vec()) {
                        *l = updated;
                    }
                }
                _ => {}
            }
        }
    }
    &candidate == after
}

fn classify_update(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    pattern_id: PatternId,
    instrument_id: InstrumentId,
    instrument_updates: InstrumentUpdates,
) -> PatternUpdateClassification {
    if before.revision().instance() != after.revision().instance() {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "document instance changed",
        };
    }
    if !before
        .assets()
        .iter()
        .map(|a| (a.id(), a.encoding()))
        .eq(after.assets().iter().map(|a| (a.id(), a.encoding())))
    {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "project assets changed",
        };
    }
    let old_doc = before.document().data();
    let new_doc = after.document().data();
    if old_doc.transport != new_doc.transport {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "project transport or tempo changed",
        };
    }
    let Some(old_inst) = old_doc.instruments.iter().find(|i| i.id == instrument_id) else {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "playing instrument missing in base snapshot",
        };
    };
    let Some(new_inst) = new_doc.instruments.iter().find(|i| i.id == instrument_id) else {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "playing instrument removed",
        };
    };
    if old_inst != new_inst
        && (instrument_updates == InstrumentUpdates::Snapshot
            || !live_instrument_change(old_inst, new_inst, after))
    {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "playing instrument definition changed",
        };
    }
    // Compare every document field consumed by `GraphRoute::Audition` compilation,
    // including the master bus (`master.volume`, `master.effects`, `master.effect_order`).
    // Tracks, return buses, placements, note_graphs, and arrangement automation are outside
    // single-instrument pattern audition and are excluded from this check.
    if old_doc.seed != new_doc.seed
        || old_doc.default_glide != new_doc.default_glide
        || old_doc.default_tuning != new_doc.default_tuning
        || old_doc.tunings != new_doc.tunings
        || old_doc.sampling != new_doc.sampling
        || old_doc.mod_grids != new_doc.mod_grids
        || old_doc.master != new_doc.master
    {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "seed, master bus, tuning, sampling, default glide, or mod grids changed",
        };
    }
    let Some(old_pat) = old_doc.patterns.iter().find(|p| p.id == pattern_id) else {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "playing pattern missing in base snapshot",
        };
    };
    let Some(new_pat) = new_doc.patterns.iter().find(|p| p.id == pattern_id) else {
        return PatternUpdateClassification::RequiresRecompile {
            reason: "playing pattern removed",
        };
    };
    if old_pat.length == new_pat.length
        && old_pat.notes == new_pat.notes
        && old_pat.note_order == new_pat.note_order
    {
        return PatternUpdateClassification::EditorOnly;
    }
    PatternUpdateClassification::PatternNotesChanged {
        length_changed: old_pat.length != new_pat.length,
    }
}

/// Temporary note overlay layered over pattern playback before atomic project commit.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct OverlayNote {
    pub start: ClipTick,
    pub duration: TickSpan,
    pub pitch: MidiNote,
    pub velocity: NoteVelocity,
}

/// Non-fatal playback diagnostic surfaced without mutating authored project notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternPlaybackDiagnostic {
    SilentVelocity {
        note: Option<NoteId>,
    },
    ZeroDuration {
        note: Option<NoteId>,
    },
    CollapsedToZeroFrames {
        note: Option<NoteId>,
        start: ClipTick,
        end: ClipTick,
    },
    /// Authored note had `duration: None`; resolved to the loop release boundary per
    /// canonical `NoteIntervalRelease::UntilBoundary` semantics.
    ImplicitDurationUntilLoopEnd {
        note: NoteId,
        end: ClipTick,
    },
    OutsideLoopWindow {
        note: Option<NoteId>,
        start: ClipTick,
    },
    KeyOutsideInstrumentRange {
        note: Option<NoteId>,
        pitch: MidiNote,
    },
    TransposedKeyOutOfRange {
        note: Option<NoteId>,
        pitch: MidiNote,
    },
    PitchReachesNyquist {
        note: Option<NoteId>,
        pitch: MidiNote,
    },
    OverhangClippedAtLoopEnd {
        note: Option<NoteId>,
        authored_end: ClipTick,
        playback_end: ClipTick,
    },
    /// Authored same-pitch release-to-onset gap is smaller than one engine quantum (64 frames).
    /// Authored timing is preserved verbatim without silent gate shortening.
    RetriggerWithinQuantum {
        pitch: MidiNote,
        gap_frames: FrameCount,
        across_wrap: bool,
    },
    UnsupportedRichField {
        note: NoteId,
        field: &'static str,
    },
}

/// Result of attempting to hot-apply a project snapshot update to a running pattern loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternUpdateOutcome {
    EditorOnlyNoOp,
    AppliedMidPass,
    RequiresRecompile { reason: &'static str },
}

/// Report returned from `apply_snapshot_update` or `commit_overlay_revision`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct PatternUpdateReport {
    pub outcome: PatternUpdateOutcome,
    /// Deadline status for each newly added or moved playable note onset in the updated schedule.
    pub deadlines: Vec<RenderDeadlineCheck>,
    pub diagnostics: Vec<PatternPlaybackDiagnostic>,
}

/// Report returned from `set_take_overlay`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct OverlayUpdateReport {
    pub deadlines: Vec<RenderDeadlineCheck>,
    pub diagnostics: Vec<PatternPlaybackDiagnostic>,
}

/// Typed refusal reason for live monitor key dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorRefusalReason {
    KeyOutsideInstrumentRange(MidiNote),
    TransposedKeyOutOfRange(MidiNote),
    PitchReachesNyquist(MidiNote),
    SilentVelocity,
    UnmatchedRelease,
    StreamCapacity,
    EngineError(String),
}

/// Non-fatal outcome of dispatching a live monitoring key event while looping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorDispatchOutcome {
    Queued,
    Refused(MonitorRefusalReason),
}

/// Origin of a loop event diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopEventSource {
    Sequencer,
    Monitor,
}

/// Typed reason for an engine-reported or quota-reported loop event diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopEventReason {
    EngineRefused(String),
    UnsupportedMidi,
    UnmatchedRelease,
    VoiceLimitNotSounded,
    Cancelled,
    SameFrameQuotaReached,
    StreamCapacity,
}

/// Engine-reported refusal or non-sounding outcome observed during a render block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopEventDiagnostic {
    pub source: LoopEventSource,
    pub key: MidiNote,
    pub reason: LoopEventReason,
}

/// Progress returned from each [`PatternLoopPlayback::render`] block.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct PatternLoopProgress {
    pub producer: LoopPosition,
    pub audible: Option<LoopPosition>,
    pub wraps_completed: LoopWrapCount,
    pub event_diagnostics: Vec<LoopEventDiagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CompiledInterval {
    note_id: Option<NoteId>,
    overlay_id: Option<OverlayTakeId>,
    mapped_key: MidiNote,
    start_frame: FrameCount,
    end_frame: FrameCount,
    velocity: MidiVelocityByte,
    tie_order: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScheduledEdge {
    frame: FrameCount,
    is_note_on: bool,
    mapped_key: MidiNote,
    start_frame: FrameCount,
    end_frame: FrameCount,
    velocity: MidiVelocityByte,
    tie_order: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SoundingSeqNote {
    mapped_key: MidiNote,
    start_frame: FrameCount,
    end_frame: FrameCount,
}

#[derive(Debug, Clone)]
struct AuthoredPatternNote {
    id: NoteId,
    start: ClipTick,
    duration: Option<TickSpan>,
    pitch: MidiNote,
    velocity: NoteVelocity,
    has_legato: bool,
    has_glide: bool,
    has_vibrato: bool,
    has_note_graph: bool,
    has_ornament: bool,
    has_unsupported_expression: bool,
    order_rank: usize,
}

struct CompiledSchedule {
    intervals: Vec<CompiledInterval>,
    edges: Vec<ScheduledEdge>,
    diagnostics: Vec<PatternPlaybackDiagnostic>,
}

#[derive(Debug, Clone, Copy)]
struct PendingOutcome {
    id: AuditionId,
    source: LoopEventSource,
    key: MidiNote,
}

enum QueueOutcome {
    Queued,
    Capacity,
}

/// Shared project-tempo pattern loop player with live monitoring, mid-pass splicing,
/// temporary take overlays, and exact authored retrigger timing.
///
/// Cold producer-thread owner only; never call on the hardware audio callback thread.
#[must_use]
pub struct PatternLoopPlayback {
    stream: LiveInputStream,
    plan: CompiledPlan,
    host: HostProfile,
    observation: ObservationMap,
    observers: Option<ObservationSubscriptions>,
    snapshot_revision: ProjectRevision,
    pattern: PatternId,
    instrument: InstrumentId,
    clock: LoopClock,
    tracks_full_pattern: bool,
    range: KeyRange,
    transpose: Semitones,
    tuning: synth_engine_v2::tuning::PreparedTuning,
    voices: VoiceCount,
    params: LiveParameterTable,
    param_warning: Option<String>,
    version: Option<UpdateVersion>,
    seq_source: ConnectionGeneration,
    monitor_source: ConnectionGeneration,
    seq_serial: EventSerial,
    monitor_serial: EventSerial,
    pending_outcomes: Vec<PendingOutcome>,
    pending_seq_releases: Vec<MidiNote>,
    pending_monitor_releases: Vec<MidiNote>,
    pattern_notes: Vec<AuthoredPatternNote>,
    overlays: BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
    intervals: Vec<CompiledInterval>,
    edges: Vec<ScheduledEdge>,
    diagnostics: Vec<PatternPlaybackDiagnostic>,
    chase_after_seek: bool,
    sounding_seq: Vec<SoundingSeqNote>,
    active_monitor: BTreeMap<MidiNote, usize>,
    playing: bool,
    faulted: bool,
}

fn mapped_key_for_note(
    key: MidiNote,
    range: KeyRange,
    transpose: Semitones,
    tuning: &synth_engine_v2::tuning::PreparedTuning,
    rate: DeviceSampleRate,
    note_id: Option<NoteId>,
) -> Result<MidiNote, PatternPlaybackDiagnostic> {
    if !range.holds(key) {
        return Err(PatternPlaybackDiagnostic::KeyOutsideInstrumentRange {
            note: note_id,
            pitch: key,
        });
    }
    let Some(mapped) = sources::transpose_note(key, transpose) else {
        return Err(PatternPlaybackDiagnostic::TransposedKeyOutOfRange {
            note: note_id,
            pitch: key,
        });
    };
    if tuning.frequency_of(mapped).as_f32() >= rate.as_f32() / 2.0 {
        return Err(PatternPlaybackDiagnostic::PitchReachesNyquist {
            note: note_id,
            pitch: mapped,
        });
    }
    Ok(mapped)
}

fn extract_pattern_notes(
    snapshot: &ProjectSnapshot,
    pattern_id: PatternId,
) -> Result<(ClipLength, Vec<AuthoredPatternNote>), JobError> {
    let pattern = snapshot
        .document()
        .data()
        .patterns
        .iter()
        .find(|p| p.id == pattern_id)
        .ok_or_else(|| preparation(format!("Unknown pattern {}", pattern_id.as_u64())))?;
    let mut rank_by_id: BTreeMap<NoteId, usize> = BTreeMap::new();
    for (rank, &id) in pattern.note_order.iter().enumerate() {
        rank_by_id.insert(id, rank);
    }
    let mut notes = Vec::with_capacity(pattern.notes.len());
    for note in &pattern.notes {
        let has_vibrato = note
            .expression
            .as_ref()
            .is_some_and(|expr| expr.vibrato.is_some());
        let has_unsupported_expression = note.expression.as_ref().is_some_and(|expr| {
            expr.accent.is_some() || expr.gate.is_some() || expr.ghost || expr.probability.is_some()
        });
        notes.push(AuthoredPatternNote {
            id: note.id,
            start: note.start,
            duration: note.duration,
            pitch: note.pitch,
            velocity: note.velocity,
            has_legato: note.legato,
            has_glide: note.glide.is_some(),
            has_vibrato,
            has_note_graph: note.note_graph.is_some(),
            has_ornament: note.ornament.is_some(),
            has_unsupported_expression,
            order_rank: rank_by_id.get(&note.id).copied().unwrap_or(usize::MAX),
        });
    }
    notes.sort_by_key(|n| (n.start, n.order_rank, n.id));
    Ok((pattern.length, notes))
}

impl PatternLoopPlayback {
    /// Prepare a pattern loop playback session covering the entire pattern at `SongTick::new(0)`.
    pub fn prepare_pattern(
        snapshot: &ProjectSnapshot,
        pattern: PatternId,
        instrument: InstrumentId,
        rate: DeviceSampleRate,
    ) -> Result<Self, JobError> {
        Self::prepare(
            snapshot,
            pattern,
            instrument,
            rate,
            SongTick::new(0),
            None,
            CutoffControls::Available,
        )
    }

    /// Prepare a pattern loop playback session with an explicit song anchor, optional loop
    /// sub-window, and live parameter control policy.
    pub fn prepare(
        snapshot: &ProjectSnapshot,
        pattern: PatternId,
        instrument: InstrumentId,
        rate: DeviceSampleRate,
        anchor: SongTick,
        window: Option<PatternLoopWindow>,
        controls: CutoffControls,
    ) -> Result<Self, JobError> {
        let (pattern_length, pattern_notes) = extract_pattern_notes(snapshot, pattern)?;
        let (resolved_window, tracks_full_pattern) = match window {
            Some(explicit) => (explicit, false),
            None => (PatternLoopWindow::full_pattern(pattern_length), true),
        };
        let clock = LoopClock::prepare(snapshot, rate, anchor, resolved_window)?;

        let instance = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == instrument)
            .ok_or_else(|| preparation(format!("Unknown instrument {}", instrument.as_u64())))?;
        let performance = &instance.performance;
        let route = GraphRoute::Audition(instance);
        let voices = route
            .voices(VoiceOwnership::Exclusive)
            .map_err(preparation)?;
        let range = performance.key_range;
        let transpose = performance.transpose.as_semitones();
        let (_, host, limits) = offline_export::audition_settings(rate)?;
        let host = host
            .with_stealing_release_headroom(voices)
            .map_err(preparation)?;
        let graph = compile_route(
            snapshot,
            route,
            host,
            &limits,
            MixPolicy::FloatHeadroom,
            VoiceOwnership::Exclusive,
        )
        .map_err(preparation)?;
        let tuning = match graph.plan.prepared_tunings() {
            [tuning] => tuning.clone(),
            [] => {
                return Err(preparation(
                    "No tuned voice path. Connect the oscillator to the filter or amplifier and check the patch output.",
                ));
            }
            _ => {
                return Err(preparation(
                    "Multiple prepared tunings are unsupported in pattern loop playback",
                ));
            }
        };

        let seq_source = SimulatedNoteInput::new(
            EndpointId::new("Pattern loop sequencer".into()).map_err(preparation)?,
            InputLimits {
                cells: InputCapacity::new(LIVE_EVENT_QUOTA.get()).map_err(preparation)?,
                bytes: PreparedBytes::measured(256 << 10),
            },
        )
        .map_err(preparation)?
        .begin()
        .map_err(preparation)?;
        let monitor_source = SimulatedNoteInput::new(
            EndpointId::new("Pattern loop monitor".into()).map_err(preparation)?,
            InputLimits {
                cells: InputCapacity::new(LIVE_EVENT_QUOTA.get()).map_err(preparation)?,
                bytes: PreparedBytes::measured(256 << 10),
            },
        )
        .map_err(preparation)?
        .begin()
        .map_err(preparation)?;

        let max_slots = usize::try_from(
            host.limits()
                .events()
                .shares()
                .session_event_share()
                .get()
                .saturating_sub(1),
        )
        .unwrap_or(0);
        let (mut params, mut param_warning) = match controls {
            CutoffControls::Disabled => (LiveParameterTable::empty(rate), None),
            CutoffControls::Available => {
                let (table, mut missing) = LiveParameterTable::for_audition(
                    snapshot,
                    instance,
                    &graph,
                    rate,
                    None,
                    Some(max_slots),
                );
                let warning = (!missing.is_empty()).then(|| {
                    missing.sort_unstable();
                    format!(
                        "Live cutoff unavailable for filter IDs {}",
                        missing
                            .iter()
                            .map(|id| id.as_u64().to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                });
                (table, warning)
            }
            CutoffControls::Required(node) => {
                let (table, missing) = LiveParameterTable::for_audition(
                    snapshot,
                    instance,
                    &graph,
                    rate,
                    Some(node),
                    Some(max_slots),
                );
                if !missing.is_empty() || table.is_empty() {
                    return Err(preparation("Required filter cutoff unavailable in patch"));
                }
                (table, None)
            }
        };

        let plan = graph.plan.clone();
        let observation = ObservationMap::for_audition(snapshot, instance, &graph);
        let mut stream = LiveInputStream::prepare(
            graph.plan,
            host,
            graph.target,
            &[seq_source, monitor_source],
            LIVE_EVENT_QUOTA,
            HOST_BYTES,
        )
        .map_err(preparation)?;
        if !params.is_empty()
            && let Err(error) = stream.prepare_parameters(params.slots(), HOST_BYTES)
        {
            if controls != CutoffControls::Available {
                return Err(preparation(error));
            }
            params.clear();
            param_warning = Some(format!("All live cutoffs unavailable: {error}"));
        }

        let quota_cap =
            usize::try_from(LIVE_EVENT_QUOTA.get()).map_err(|_| JobError::Limit("event quota"))?;
        let mut player = Self {
            stream,
            plan,
            host,
            observation,
            observers: None,
            snapshot_revision: snapshot.revision(),
            pattern,
            instrument,
            clock,
            tracks_full_pattern,
            range,
            transpose,
            tuning,
            voices,
            params,
            param_warning,
            version: None,
            seq_source,
            monitor_source,
            seq_serial: EventSerial::default(),
            monitor_serial: EventSerial::default(),
            pending_outcomes: Vec::with_capacity(quota_cap),
            pending_seq_releases: Vec::new(),
            pending_monitor_releases: Vec::new(),
            pattern_notes,
            overlays: BTreeMap::new(),
            intervals: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
            chase_after_seek: false,
            sounding_seq: Vec::new(),
            active_monitor: BTreeMap::new(),
            playing: true,
            faulted: false,
        };
        let initial = player.build_schedule(&player.pattern_notes, &player.overlays)?;
        player.install_schedule(initial);
        Ok(player)
    }

    pub const fn snapshot_revision(&self) -> ProjectRevision {
        self.snapshot_revision
    }

    pub const fn pattern(&self) -> PatternId {
        self.pattern
    }

    pub const fn instrument(&self) -> InstrumentId {
        self.instrument
    }

    pub const fn voices(&self) -> VoiceCount {
        self.voices
    }

    pub const fn clock(&self) -> &LoopClock {
        &self.clock
    }

    pub fn clock_mut(&mut self) -> &mut LoopClock {
        &mut self.clock
    }

    #[must_use]
    pub fn plan(&self) -> &CompiledPlan {
        &self.plan
    }

    pub fn observation(&self) -> &ObservationMap {
        &self.observation
    }

    pub fn diagnostics(&self) -> &[PatternPlaybackDiagnostic] {
        &self.diagnostics
    }

    pub fn live_targets(&self) -> impl Iterator<Item = &LiveParameterTarget> {
        self.params.targets()
    }

    pub fn parameter_warning(&self) -> Option<&str> {
        self.param_warning.as_deref()
    }

    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn active_sequenced_notes(&self) -> usize {
        self.sounding_seq.len()
    }

    pub fn active_monitored_notes(&self) -> usize {
        self.active_monitor.values().sum()
    }

    pub fn pending_release_count(&self) -> usize {
        self.pending_seq_releases.len() + self.pending_monitor_releases.len()
    }

    /// Arm lock-free cross-thread telemetry streaming over this session's declared taps.
    pub fn enable_telemetry(
        &mut self,
        slot_capacity: TapCount,
    ) -> Result<TelemetryConsumer, JobError> {
        let mut store =
            ObservationSubscriptions::prepare(&self.host, &self.plan).map_err(preparation)?;
        let (producer, consumer) =
            TelemetryTransport::prepare(&self.host, &self.plan, slot_capacity)
                .map_err(preparation)?;
        store.attach_telemetry(producer);
        self.observers = Some(store);
        Ok(consumer)
    }

    pub fn set_parameter(
        &mut self,
        target: &LiveParameterTarget,
        value: ParameterValue,
    ) -> Result<UpdateVersion, JobError> {
        let (slots, param_value) = self.params.validate_value(target, value)?;
        let next = self
            .version
            .map_or(0, UpdateVersion::as_u64)
            .checked_add(1)
            .ok_or(JobError::Limit("pattern loop parameter version"))?;
        let version = UpdateVersion::new(next).map_err(rendering)?;
        for &slot in slots {
            let _superseded = self
                .stream
                .update_parameter(slot, version, param_value)
                .map_err(rendering)?;
        }
        self.version = Some(version);
        Ok(version)
    }

    pub fn applied_parameter(&self, target: &LiveParameterTarget) -> Option<UpdateVersion> {
        let entry = self.params.entry(target)?;
        let mut earliest: Option<UpdateVersion> = None;
        for &slot in &entry.slots {
            let applied = self.stream.applied_parameter(slot)?;
            earliest = Some(match earliest {
                Some(current) => current.min(applied),
                None => applied,
            });
        }
        earliest
    }

    /// Apply a project snapshot change mid-pass without resetting the clock when eligible.
    ///
    /// Verifies that `before` matches the active revision held by this player.
    /// Transactional on error: all fallible work precedes schedule installation, and any
    /// excess sounding voices are moved into `pending_seq_releases` without dropping them.
    pub fn apply_snapshot_update(
        &mut self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
    ) -> Result<PatternUpdateReport, JobError> {
        self.apply_update(before, after, InstrumentUpdates::Snapshot)
    }

    /// Update the sequencer when a separate live parameter lane owns the instrument.
    /// The host must have classified every intervening instrument edit and submitted
    /// eligible changes via set_parameter. Structural edits require a fresh player.
    pub fn apply_sequencer_update(
        &mut self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
    ) -> Result<PatternUpdateReport, JobError> {
        self.apply_update(before, after, InstrumentUpdates::LiveLane)
    }

    fn apply_update(
        &mut self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
        instrument_updates: InstrumentUpdates,
    ) -> Result<PatternUpdateReport, JobError> {
        if before.revision() != self.snapshot_revision {
            return Err(preparation(
                "Base snapshot revision does not match active pattern loop revision",
            ));
        }
        match classify_update(
            before,
            after,
            self.pattern,
            self.instrument,
            instrument_updates,
        ) {
            PatternUpdateClassification::EditorOnly => {
                self.snapshot_revision = after.revision();
                Ok(PatternUpdateReport {
                    outcome: PatternUpdateOutcome::EditorOnlyNoOp,
                    deadlines: Vec::new(),
                    diagnostics: self.diagnostics.clone(),
                })
            }
            PatternUpdateClassification::RequiresRecompile { reason } => Ok(PatternUpdateReport {
                outcome: PatternUpdateOutcome::RequiresRecompile { reason },
                deadlines: Vec::new(),
                diagnostics: self.diagnostics.clone(),
            }),
            PatternUpdateClassification::PatternNotesChanged { length_changed } => {
                if length_changed && self.tracks_full_pattern {
                    return Ok(PatternUpdateReport {
                        outcome: PatternUpdateOutcome::RequiresRecompile {
                            reason: "playing pattern loop length changed",
                        },
                        deadlines: Vec::new(),
                        diagnostics: self.diagnostics.clone(),
                    });
                }
                let (_, new_notes) = extract_pattern_notes(after, self.pattern)?;
                let schedule = self.build_schedule(&new_notes, &self.overlays)?;
                let producer_frame = self.clock.producer_position()?.frame_in_pass;
                let deadlines =
                    self.compute_added_note_deadlines(&new_notes, &schedule.intervals, false)?;
                self.snapshot_revision = after.revision();
                self.pattern_notes = new_notes;
                self.install_schedule(schedule);
                self.reconcile_sounding_after_schedule_change(producer_frame)?;
                Ok(PatternUpdateReport {
                    outcome: PatternUpdateOutcome::AppliedMidPass,
                    deadlines,
                    diagnostics: self.diagnostics.clone(),
                })
            }
        }
    }

    /// Audition selected passes from a completed take using the same joins, trims
    /// and onset quantization as commit. Keep the caller's raw projection intact.
    /// Replace needs muting of authored notes and cannot use an additive overlay.
    pub fn preview_overdub(
        &mut self,
        id: OverlayTakeId,
        draft: &LoopCommitDraft,
        projection: &OwnedLoopNoteProjection,
        limits: RecordingLimits,
    ) -> Result<(LoopCommitPreview, OverlayUpdateReport), JobError> {
        if draft.base.revision() != self.snapshot_revision || draft.pattern != self.pattern {
            return Err(preparation("Take target or base revision changed"));
        }
        if draft.mode != NoteCommitMode::Overdub || draft.recovery.is_some() {
            return Err(preparation(
                "Layered monitoring requires a complete overdub",
            ));
        }
        let preview = preview_loop_commit(draft, projection, limits).map_err(preparation)?;
        if preview.window.start() < self.clock.window().start()
            || preview.window.end() > self.clock.window().end()
        {
            return Err(preparation(
                "Take destination extends beyond playback window",
            ));
        }
        let notes = preview
            .inserted_notes
            .iter()
            .map(|note| OverlayNote {
                start: note.draft.start,
                duration: note.draft.duration,
                pitch: note.draft.pitch,
                velocity: note.draft.velocity,
            })
            .collect();
        let report = self.set_take_overlay(id, notes)?;
        Ok((preview, report))
    }

    /// Install or update a temporary take overlay layer (for live layered monitoring of
    /// selected recorded passes before commit). Transactional on error.
    pub fn set_take_overlay(
        &mut self,
        id: OverlayTakeId,
        notes: Vec<OverlayNote>,
    ) -> Result<OverlayUpdateReport, JobError> {
        let mut candidate_overlays = self.overlays.clone();
        candidate_overlays.insert(id, notes);
        let schedule = self.build_schedule(&self.pattern_notes, &candidate_overlays)?;
        let producer_frame = self.clock.producer_position()?.frame_in_pass;
        let mut deadlines = Vec::new();
        for interval in &schedule.intervals {
            if interval.overlay_id == Some(id) {
                deadlines.push(self.clock.check_frame_deadline(interval.start_frame)?);
            }
        }
        self.overlays = candidate_overlays;
        self.install_schedule(schedule);
        self.reconcile_sounding_after_schedule_change(producer_frame)?;
        Ok(OverlayUpdateReport {
            deadlines,
            diagnostics: self.diagnostics.clone(),
        })
    }

    /// Remove a temporary take overlay layer without stopping playback. Transactional on error.
    pub fn clear_take_overlay(&mut self, id: OverlayTakeId) -> Result<(), JobError> {
        if !self.overlays.contains_key(&id) {
            return Ok(());
        }
        let mut candidate_overlays = self.overlays.clone();
        candidate_overlays.remove(&id);
        let schedule = self.build_schedule(&self.pattern_notes, &candidate_overlays)?;
        let producer_frame = self.clock.producer_position()?.frame_in_pass;
        self.overlays = candidate_overlays;
        self.install_schedule(schedule);
        self.reconcile_sounding_after_schedule_change(producer_frame)?;
        Ok(())
    }

    /// Atomically remove a temporary take overlay AND adopt the committed revision's pattern
    /// notes at the exact same producer frontier, preventing double playback or cut tails
    /// when a committed take replaces its preview overlay. Transactional on error.
    pub fn commit_overlay_revision(
        &mut self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
        removed_overlay: OverlayTakeId,
    ) -> Result<PatternUpdateReport, JobError> {
        if before.revision() != self.snapshot_revision {
            return Err(preparation(
                "Base snapshot revision does not match active pattern loop revision",
            ));
        }
        match classify_pattern_update(before, after, self.pattern, self.instrument) {
            PatternUpdateClassification::RequiresRecompile { reason } => Ok(PatternUpdateReport {
                outcome: PatternUpdateOutcome::RequiresRecompile { reason },
                deadlines: Vec::new(),
                diagnostics: self.diagnostics.clone(),
            }),
            PatternUpdateClassification::EditorOnly => {
                let mut candidate_overlays = self.overlays.clone();
                candidate_overlays.remove(&removed_overlay);
                let schedule = self.build_schedule(&self.pattern_notes, &candidate_overlays)?;
                let producer_frame = self.clock.producer_position()?.frame_in_pass;
                self.snapshot_revision = after.revision();
                self.overlays = candidate_overlays;
                self.install_schedule(schedule);
                self.reconcile_sounding_after_schedule_change(producer_frame)?;
                Ok(PatternUpdateReport {
                    outcome: PatternUpdateOutcome::EditorOnlyNoOp,
                    deadlines: Vec::new(),
                    diagnostics: self.diagnostics.clone(),
                })
            }
            PatternUpdateClassification::PatternNotesChanged { length_changed } => {
                if length_changed && self.tracks_full_pattern {
                    return Ok(PatternUpdateReport {
                        outcome: PatternUpdateOutcome::RequiresRecompile {
                            reason: "playing pattern loop length changed",
                        },
                        deadlines: Vec::new(),
                        diagnostics: self.diagnostics.clone(),
                    });
                }
                let (_, new_notes) = extract_pattern_notes(after, self.pattern)?;
                let mut candidate_overlays = self.overlays.clone();
                candidate_overlays.remove(&removed_overlay);
                let schedule = self.build_schedule(&new_notes, &candidate_overlays)?;
                let producer_frame = self.clock.producer_position()?.frame_in_pass;
                let deadlines =
                    self.compute_added_note_deadlines(&new_notes, &schedule.intervals, true)?;
                self.snapshot_revision = after.revision();
                self.overlays = candidate_overlays;
                self.pattern_notes = new_notes;
                self.install_schedule(schedule);
                self.reconcile_sounding_after_schedule_change(producer_frame)?;
                Ok(PatternUpdateReport {
                    outcome: PatternUpdateOutcome::AppliedMidPass,
                    deadlines,
                    diagnostics: self.diagnostics.clone(),
                })
            }
        }
    }

    /// Seek pattern loop playback to `tick` within the loop window. Releases active sequenced
    /// gates cleanly while leaving live monitored keys untouched.
    pub fn seek(&mut self, tick: ClipTick) -> Result<(), JobError> {
        if tick < self.clock.window().start() || tick >= self.clock.window().end() {
            return Err(preparation("Seek tick lies outside half-open loop window"));
        }
        let target_frame = self.clock.tick_to_frame(tick)?;
        self.clock.record_seek(target_frame, self.playing)?;
        self.chase_after_seek = true;
        self.queue_all_sequenced_releases(self.stream.clock())
    }

    /// Stop sequenced loop playback and release all active sequenced gates with zero stuck notes.
    /// Live monitoring remains available, and stream consumption continues tracking cleanly.
    pub fn stop_playback(&mut self) -> Result<(), JobError> {
        self.clock.record_stop()?;
        self.playing = false;
        self.queue_all_sequenced_releases(self.stream.clock())
    }

    /// Resume sequenced loop playback from the held loop position without breaking stream sync.
    pub fn resume_playback(&mut self) -> Result<(), JobError> {
        self.clock.record_resume()?;
        self.playing = true;
        Ok(())
    }

    /// Immediately release all active sequenced AND monitored gates with zero stuck notes.
    /// Always attempts both sequenced and monitored releases before reporting any non-capacity error.
    pub fn panic(&mut self) -> Result<(), JobError> {
        self.clock.record_stop()?;
        self.playing = false;
        let now = self.stream.clock();
        let seq_res = self.queue_all_sequenced_releases(now);
        let mon_res = self.queue_all_monitored_releases(now);
        seq_res.and(mon_res)
    }

    /// Trigger a live monitored key press independently of sequenced pattern gates.
    /// Never fails playback or erases captured input if voice admission or key range refuses.
    pub fn monitor_note_on(
        &mut self,
        key: MidiNote,
        velocity: NoteVelocity,
    ) -> MonitorDispatchOutcome {
        let mapped = match mapped_key_for_note(
            key,
            self.range,
            self.transpose,
            &self.tuning,
            self.clock.rate(),
            None,
        ) {
            Ok(mapped) => mapped,
            Err(diag) => return MonitorDispatchOutcome::Refused(monitor_refusal_from_diag(diag)),
        };
        let Some(vel_byte) = MidiVelocityByte::from_note_velocity(velocity) else {
            return MonitorDispatchOutcome::Refused(MonitorRefusalReason::SilentVelocity);
        };
        let at = self.stream.clock();
        match self.try_queue_monitor(at, [0x90, mapped.as_u8(), vel_byte.as_u8()], mapped) {
            Ok(QueueOutcome::Queued) => {
                *self.active_monitor.entry(mapped).or_insert(0) += 1;
                MonitorDispatchOutcome::Queued
            }
            Ok(QueueOutcome::Capacity) => {
                MonitorDispatchOutcome::Refused(MonitorRefusalReason::StreamCapacity)
            }
            Err(error) => MonitorDispatchOutcome::Refused(MonitorRefusalReason::EngineError(
                error.to_string(),
            )),
        }
    }

    /// Release a live monitored key press independently of sequenced pattern gates.
    pub fn monitor_note_off(&mut self, key: MidiNote) -> MonitorDispatchOutcome {
        let mapped = match mapped_key_for_note(
            key,
            self.range,
            self.transpose,
            &self.tuning,
            self.clock.rate(),
            None,
        ) {
            Ok(mapped) => mapped,
            Err(diag) => return MonitorDispatchOutcome::Refused(monitor_refusal_from_diag(diag)),
        };
        if !self.active_monitor.contains_key(&mapped) {
            return MonitorDispatchOutcome::Refused(MonitorRefusalReason::UnmatchedRelease);
        }
        let at = self.stream.clock();
        match self.try_queue_monitor(at, [0x80, mapped.as_u8(), 0], mapped) {
            Ok(QueueOutcome::Queued) => {
                if let Some(count) = self.active_monitor.get_mut(&mapped) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        self.active_monitor.remove(&mapped);
                    }
                }
                MonitorDispatchOutcome::Queued
            }
            Ok(QueueOutcome::Capacity) => {
                if let Some(count) = self.active_monitor.get_mut(&mapped)
                    && *count > 0
                {
                    *count -= 1;
                    if *count == 0 {
                        self.active_monitor.remove(&mapped);
                    }
                    self.pending_monitor_releases.push(mapped);
                }
                MonitorDispatchOutcome::Refused(MonitorRefusalReason::StreamCapacity)
            }
            Err(error) => MonitorDispatchOutcome::Refused(MonitorRefusalReason::EngineError(
                error.to_string(),
            )),
        }
    }

    /// Release all currently held live monitored keys without affecting sequenced loop playback.
    pub fn monitor_panic(&mut self) -> Result<(), JobError> {
        self.queue_all_monitored_releases(self.stream.clock())
    }

    /// Render the next interleaved stereo block of arbitrary even length on the producer thread.
    ///
    /// Flushes any deferred releases first, schedules sequenced pattern and overlay edges at
    /// exact sample offsets (never shortening authored gates and turning stream capacity limits
    /// into diagnostics rather than aborting mid-chunk), advances the stream clock continuously
    /// even when stopped, processes loop wraps without drift, and drains engine event outcomes.
    /// If a fatal render or stream error occurs, the player transitions to a faulted state and
    /// refuses subsequent `render` calls rather than re-queuing partially scheduled chunks.
    pub fn render(&mut self, samples: &mut [f32]) -> Result<PatternLoopProgress, JobError> {
        if self.faulted {
            return Err(rendering(
                "Pattern loop playback faulted; discard and re-prepare",
            ));
        }
        if !samples.len().is_multiple_of(2) {
            return Err(rendering(
                "Stereo render buffer must have an even sample count",
            ));
        }
        let result = self.render_inner(samples);
        if result.is_err() {
            self.faulted = true;
        }
        result
    }

    fn render_inner(&mut self, samples: &mut [f32]) -> Result<PatternLoopProgress, JobError> {
        let max_block = usize::try_from(self.host.capabilities().maximum_block_size().as_u64())
            .map_err(|_| JobError::State)?;
        let quota_total =
            usize::try_from(LIVE_EVENT_QUOTA.get()).map_err(|_| JobError::Limit("event quota"))?;
        let total_frames = samples.len() / 2;
        let mut offset = 0usize;
        let mut wraps_completed = LoopWrapCount::ZERO;
        let mut event_diagnostics = Vec::new();
        let loop_len = self.clock.loop_frames();

        while offset < total_frames {
            let remaining = total_frames - offset;
            let producer = self.clock.producer_position()?;
            let frame_in_pass = producer.frame_in_pass;
            let until_wrap =
                usize::try_from(loop_len.as_u64().saturating_sub(frame_in_pass.as_u64()))
                    .unwrap_or(remaining)
                    .max(1);
            let mut chunk = remaining.min(max_block);
            if self.playing {
                chunk = chunk.min(until_wrap);
            }

            // Always flush any previously deferred releases before scheduling new note-ons so
            // freed held cells become available and no release is ever permanently skipped.
            let stream_now = self.stream.clock();
            self.flush_pending_releases(stream_now)?;

            if self.playing {
                let start_idx = self.edges.partition_point(|e| e.frame < frame_in_pass);
                let available_entries = quota_total
                    .saturating_sub(self.pending_outcomes.len())
                    .min(quota_total / 2);
                let chunk_u64 = u64::try_from(chunk).map_err(|_| JobError::State)?;
                let chunk_end = FrameCount::new(
                    frame_in_pass
                        .as_u64()
                        .checked_add(chunk_u64)
                        .ok_or(JobError::Limit("chunk end frame overflow"))?,
                );
                let mut scheduled_in_chunk = if self.chase_after_seek {
                    self.edges[..start_idx]
                        .iter()
                        .filter(|e| e.is_note_on && e.end_frame > frame_in_pass)
                        .count()
                } else {
                    0
                };
                // Chased gates at this frame use ordinary quota diagnostics.
                // Keep later frames out of the chunk until they have their own budget.
                let mut end_idx = start_idx;
                while end_idx < self.edges.len() {
                    let edge = self.edges[end_idx];
                    let hits_end_boundary =
                        edge.frame == loop_len && chunk_end == loop_len && !edge.is_note_on;
                    let inside = edge.frame < chunk_end;
                    if !inside && !hits_end_boundary {
                        break;
                    }
                    if scheduled_in_chunk >= available_entries && edge.frame > frame_in_pass {
                        chunk = usize::try_from(edge.frame.as_u64() - frame_in_pass.as_u64())
                            .unwrap_or(1)
                            .max(1);
                        break;
                    }
                    scheduled_in_chunk += 1;
                    end_idx += 1;
                }

                let final_chunk_u64 = u64::try_from(chunk).map_err(|_| JobError::State)?;
                let final_end = FrameCount::new(
                    frame_in_pass
                        .as_u64()
                        .checked_add(final_chunk_u64)
                        .ok_or(JobError::Limit("final chunk end overflow"))?,
                );
                let stream_base = self.stream.clock().as_u64();
                let mut queued_this_chunk = 0usize;
                // Chase gates spanning a seek once, using the same quota and off-edge
                // identity as ordinary onsets. Edges exactly at the target are scheduled below.
                let first = if std::mem::take(&mut self.chase_after_seek) {
                    0
                } else {
                    start_idx
                };
                for idx in first..end_idx {
                    let mut edge = self.edges[idx];
                    if idx < start_idx {
                        if !edge.is_note_on || edge.end_frame <= frame_in_pass {
                            continue;
                        }
                        edge.frame = frame_in_pass;
                    }
                    let inside = edge.frame < final_end;
                    let hits_end_boundary =
                        final_end == loop_len && edge.frame == loop_len && !edge.is_note_on;
                    if !inside && !hits_end_boundary {
                        break;
                    }
                    let delta = edge.frame.as_u64() - frame_in_pass.as_u64();
                    let at = SampleTime::new(
                        stream_base
                            .checked_add(delta)
                            .ok_or(JobError::Limit("sample clock overflow"))?,
                    );
                    if edge.is_note_on {
                        if queued_this_chunk >= available_entries {
                            event_diagnostics.push(LoopEventDiagnostic {
                                source: LoopEventSource::Sequencer,
                                key: edge.mapped_key,
                                reason: LoopEventReason::SameFrameQuotaReached,
                            });
                            continue;
                        }
                        match self.try_queue_seq(
                            at,
                            [0x90, edge.mapped_key.as_u8(), edge.velocity.as_u8()],
                            edge.mapped_key,
                        )? {
                            QueueOutcome::Queued => {
                                queued_this_chunk += 1;
                                self.sounding_seq.push(SoundingSeqNote {
                                    mapped_key: edge.mapped_key,
                                    start_frame: edge.start_frame,
                                    end_frame: edge.end_frame,
                                });
                            }
                            QueueOutcome::Capacity => {
                                event_diagnostics.push(LoopEventDiagnostic {
                                    source: LoopEventSource::Sequencer,
                                    key: edge.mapped_key,
                                    reason: LoopEventReason::StreamCapacity,
                                });
                            }
                        }
                    } else if let Some(pos) = self.sounding_seq.iter().position(|active| {
                        active.mapped_key == edge.mapped_key
                            && active.start_frame == edge.start_frame
                            && active.end_frame == edge.end_frame
                    }) {
                        if queued_this_chunk >= available_entries {
                            self.sounding_seq.swap_remove(pos);
                            self.pending_seq_releases.push(edge.mapped_key);
                            event_diagnostics.push(LoopEventDiagnostic {
                                source: LoopEventSource::Sequencer,
                                key: edge.mapped_key,
                                reason: LoopEventReason::SameFrameQuotaReached,
                            });
                            continue;
                        }
                        match self.try_queue_seq(
                            at,
                            [0x80, edge.mapped_key.as_u8(), 0],
                            edge.mapped_key,
                        )? {
                            QueueOutcome::Queued => {
                                self.sounding_seq.swap_remove(pos);
                                queued_this_chunk += 1;
                            }
                            QueueOutcome::Capacity => {
                                self.sounding_seq.swap_remove(pos);
                                self.pending_seq_releases.push(edge.mapped_key);
                                event_diagnostics.push(LoopEventDiagnostic {
                                    source: LoopEventSource::Sequencer,
                                    key: edge.mapped_key,
                                    reason: LoopEventReason::StreamCapacity,
                                });
                            }
                        }
                    }
                }
            }

            let slice = &mut samples[offset * 2..(offset + chunk) * 2];
            let block =
                AudioBlockMut::new(slice, chunk, ChannelLayout::Stereo).map_err(rendering)?;
            let before_pass = self.clock.producer_position()?.pass;
            if let Some(observers) = self.observers.as_mut() {
                self.stream
                    .render_observed(block, observers)
                    .map_err(rendering)?;
            } else {
                self.stream.render(block).map_err(rendering)?;
            }
            // Advance loop stream frames immediately once `stream.render` succeeds so
            // `rendered_frames` stays locked to `stream.clock()` even if validation fails.
            let chunk_frames = FrameCount::new(u64::try_from(chunk).map_err(|_| JobError::State)?);
            self.clock.advance_rendered(chunk_frames)?;
            self.drain_outcomes(&mut event_diagnostics);

            if slice.iter().any(|s| !s.is_finite()) {
                return Err(rendering(
                    "Non-finite audio sample in pattern loop playback",
                ));
            }
            if self.playing {
                let after_pass = self.clock.producer_position()?.pass;
                wraps_completed = wraps_completed.checked_add(LoopWrapCount::new(
                    after_pass.as_u64().saturating_sub(before_pass.as_u64()),
                ))?;
            }
            offset += chunk;
        }

        Ok(PatternLoopProgress {
            producer: self.clock.producer_position()?,
            audible: self.clock.audible_position()?,
            wraps_completed,
            event_diagnostics,
        })
    }

    /// Terminal cancellation by the sole render owner after stopping its render loop.
    pub fn interrupt(mut self) -> Result<(), JobError> {
        self.cancel_pending()
    }

    fn install_schedule(&mut self, schedule: CompiledSchedule) {
        self.intervals = schedule.intervals;
        self.edges = schedule.edges;
        self.diagnostics = schedule.diagnostics;
    }

    fn cancel_pending(&mut self) -> Result<(), JobError> {
        self.stream.interrupt();
        let mut complete = true;
        for pending in self.pending_outcomes.drain(..) {
            complete &= matches!(
                self.stream.take_outcome(pending.id),
                Some(AuditionOutcome::Cancelled | AuditionOutcome::Executed { .. })
            );
        }
        self.sounding_seq.clear();
        self.active_monitor.clear();
        self.pending_seq_releases.clear();
        self.pending_monitor_releases.clear();
        if !complete {
            return Err(preparation(
                "Missing or unexpected pattern loop cancellation receipt",
            ));
        }
        Ok(())
    }

    fn try_queue_seq(
        &mut self,
        at: SampleTime,
        bytes: [u8; 3],
        key: MidiNote,
    ) -> Result<QueueOutcome, JobError> {
        let next = self.seq_serial.next()?;
        let id = AuditionId::new(self.seq_source, next.as_u64()).map_err(rendering)?;
        let input = Midi1Input::from_bytes(bytes).map_err(rendering)?;
        match self.stream.queue(id, at, input) {
            Ok(()) => {
                self.seq_serial = next;
                self.pending_outcomes.push(PendingOutcome {
                    id,
                    source: LoopEventSource::Sequencer,
                    key,
                });
                Ok(QueueOutcome::Queued)
            }
            Err(LiveInputError::Capacity) => Ok(QueueOutcome::Capacity),
            Err(error) => Err(rendering(error)),
        }
    }

    fn try_queue_monitor(
        &mut self,
        at: SampleTime,
        bytes: [u8; 3],
        key: MidiNote,
    ) -> Result<QueueOutcome, JobError> {
        let next = self.monitor_serial.next()?;
        let id = AuditionId::new(self.monitor_source, next.as_u64()).map_err(rendering)?;
        let input = Midi1Input::from_bytes(bytes).map_err(rendering)?;
        match self.stream.queue(id, at, input) {
            Ok(()) => {
                self.monitor_serial = next;
                self.pending_outcomes.push(PendingOutcome {
                    id,
                    source: LoopEventSource::Monitor,
                    key,
                });
                Ok(QueueOutcome::Queued)
            }
            Err(LiveInputError::Capacity) => Ok(QueueOutcome::Capacity),
            Err(error) => Err(rendering(error)),
        }
    }

    fn flush_pending_releases(&mut self, at: SampleTime) -> Result<(), JobError> {
        let mut seq_error = None;
        while let Some(&key) = self.pending_seq_releases.last() {
            match self.try_queue_seq(at, [0x80, key.as_u8(), 0], key) {
                Ok(QueueOutcome::Queued) => {
                    let _ = self.pending_seq_releases.pop();
                }
                Ok(QueueOutcome::Capacity) => break,
                Err(error) => {
                    seq_error = Some(error);
                    break;
                }
            }
        }
        let mut mon_error = None;
        while let Some(&key) = self.pending_monitor_releases.last() {
            match self.try_queue_monitor(at, [0x80, key.as_u8(), 0], key) {
                Ok(QueueOutcome::Queued) => {
                    let _ = self.pending_monitor_releases.pop();
                }
                Ok(QueueOutcome::Capacity) => break,
                Err(error) => {
                    mon_error = Some(error);
                    break;
                }
            }
        }
        if let Some(error) = seq_error.or(mon_error) {
            return Err(error);
        }
        Ok(())
    }

    fn queue_all_sequenced_releases(&mut self, at: SampleTime) -> Result<(), JobError> {
        for note in self.sounding_seq.drain(..) {
            self.pending_seq_releases.push(note.mapped_key);
        }
        self.flush_pending_releases(at)
    }

    fn queue_all_monitored_releases(&mut self, at: SampleTime) -> Result<(), JobError> {
        let active = std::mem::take(&mut self.active_monitor);
        for (key, count) in active {
            for _ in 0..count {
                self.pending_monitor_releases.push(key);
            }
        }
        self.flush_pending_releases(at)
    }

    fn drain_outcomes(&mut self, out: &mut Vec<LoopEventDiagnostic>) {
        let mut idx = 0usize;
        while idx < self.pending_outcomes.len() {
            let pending = self.pending_outcomes[idx];
            if let Some(outcome) = self.stream.take_outcome(pending.id) {
                self.pending_outcomes.swap_remove(idx);
                let reason = match outcome {
                    AuditionOutcome::Executed { .. } => continue,
                    AuditionOutcome::Refused(error) => {
                        LoopEventReason::EngineRefused(error.to_string())
                    }
                    AuditionOutcome::Unsupported => LoopEventReason::UnsupportedMidi,
                    AuditionOutcome::UnmatchedRelease => LoopEventReason::UnmatchedRelease,
                    AuditionOutcome::NotSounded => LoopEventReason::VoiceLimitNotSounded,
                    AuditionOutcome::Cancelled => LoopEventReason::Cancelled,
                };
                out.push(LoopEventDiagnostic {
                    source: pending.source,
                    key: pending.key,
                    reason,
                });
            } else {
                idx += 1;
            }
        }
    }

    fn compute_added_note_deadlines(
        &self,
        new_notes: &[AuthoredPatternNote],
        new_intervals: &[CompiledInterval],
        check_adopted_overlay: bool,
    ) -> Result<Vec<RenderDeadlineCheck>, JobError> {
        let mut old_by_id: BTreeMap<NoteId, &AuthoredPatternNote> = BTreeMap::new();
        for note in &self.pattern_notes {
            old_by_id.insert(note.id, note);
        }
        let mut new_by_id: BTreeMap<NoteId, &AuthoredPatternNote> = BTreeMap::new();
        for note in new_notes {
            new_by_id.insert(note.id, note);
        }
        let mut adoptable: BTreeMap<(MidiNote, FrameCount, FrameCount), usize> = BTreeMap::new();
        if check_adopted_overlay {
            for active in &self.sounding_seq {
                *adoptable
                    .entry((active.mapped_key, active.start_frame, active.end_frame))
                    .or_insert(0) += 1;
            }
        }
        let producer = self.clock.producer_position()?;
        let mut deadlines = Vec::new();
        for interval in new_intervals {
            let Some(note_id) = interval.note_id else {
                continue;
            };
            let Some(note) = new_by_id.get(&note_id) else {
                continue;
            };
            let changed_onset = old_by_id.get(&note_id).is_none_or(|old| {
                old.start != note.start || old.pitch != note.pitch || old.velocity != note.velocity
            });
            if !changed_onset {
                continue;
            }
            if check_adopted_overlay
                && let Some(count) = adoptable.get_mut(&(
                    interval.mapped_key,
                    interval.start_frame,
                    interval.end_frame,
                ))
                && *count > 0
            {
                *count -= 1;
                deadlines.push(RenderDeadlineCheck::AdoptedFromOverlay {
                    pass: producer.pass,
                    onset_frame: interval.start_frame,
                });
                continue;
            }
            deadlines.push(self.clock.check_frame_deadline(interval.start_frame)?);
        }
        Ok(deadlines)
    }

    fn reconcile_sounding_after_schedule_change(
        &mut self,
        producer_frame: FrameCount,
    ) -> Result<(), JobError> {
        let mut desired: BTreeMap<(MidiNote, FrameCount, FrameCount), usize> = BTreeMap::new();
        for interval in &self.intervals {
            if interval.start_frame < producer_frame && interval.end_frame > producer_frame {
                *desired
                    .entry((
                        interval.mapped_key,
                        interval.start_frame,
                        interval.end_frame,
                    ))
                    .or_insert(0) += 1;
            }
        }
        let mut retained = Vec::with_capacity(self.sounding_seq.len());
        for active in self.sounding_seq.drain(..) {
            let key = (active.mapped_key, active.start_frame, active.end_frame);
            if let Some(count) = desired.get_mut(&key)
                && *count > 0
            {
                *count -= 1;
                retained.push(active);
            } else {
                self.pending_seq_releases.push(active.mapped_key);
            }
        }
        self.sounding_seq = retained;
        self.flush_pending_releases(self.stream.clock())
    }

    fn build_schedule(
        &self,
        pattern_notes: &[AuthoredPatternNote],
        overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
    ) -> Result<CompiledSchedule, JobError> {
        let mut intervals = Vec::new();
        let mut edges = Vec::new();
        let mut diagnostics = Vec::new();

        let window = self.clock.window();
        let loop_len = self.clock.loop_frames();
        let mut tie_order = 0usize;

        for note in pattern_notes {
            if note.has_legato {
                diagnostics.push(PatternPlaybackDiagnostic::UnsupportedRichField {
                    note: note.id,
                    field: "legato",
                });
            }
            if note.has_glide {
                diagnostics.push(PatternPlaybackDiagnostic::UnsupportedRichField {
                    note: note.id,
                    field: "glide",
                });
            }
            if note.has_vibrato {
                diagnostics.push(PatternPlaybackDiagnostic::UnsupportedRichField {
                    note: note.id,
                    field: "vibrato",
                });
            }
            if note.has_note_graph {
                diagnostics.push(PatternPlaybackDiagnostic::UnsupportedRichField {
                    note: note.id,
                    field: "note_graph",
                });
            }
            if note.has_ornament {
                diagnostics.push(PatternPlaybackDiagnostic::UnsupportedRichField {
                    note: note.id,
                    field: "ornament",
                });
            }
            if note.has_unsupported_expression {
                diagnostics.push(PatternPlaybackDiagnostic::UnsupportedRichField {
                    note: note.id,
                    field: "expression",
                });
            }
            let Some(velocity) = MidiVelocityByte::from_note_velocity(note.velocity) else {
                diagnostics.push(PatternPlaybackDiagnostic::SilentVelocity {
                    note: Some(note.id),
                });
                continue;
            };
            if note.start < window.start() || note.start >= window.end() {
                diagnostics.push(PatternPlaybackDiagnostic::OutsideLoopWindow {
                    note: Some(note.id),
                    start: note.start,
                });
                continue;
            }
            let mapped = match mapped_key_for_note(
                note.pitch,
                self.range,
                self.transpose,
                &self.tuning,
                self.clock.rate(),
                Some(note.id),
            ) {
                Ok(mapped) => mapped,
                Err(diag) => {
                    diagnostics.push(diag);
                    continue;
                }
            };
            let clamped_end = match note.duration {
                Some(span) if span.as_u64() > 0 => {
                    let authored_end =
                        ClipTick::new(note.start.as_u64().saturating_add(span.as_u64()));
                    if authored_end > window.end() {
                        diagnostics.push(PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd {
                            note: Some(note.id),
                            authored_end,
                            playback_end: window.end(),
                        });
                        window.end()
                    } else {
                        authored_end
                    }
                }
                Some(_) => {
                    diagnostics.push(PatternPlaybackDiagnostic::ZeroDuration {
                        note: Some(note.id),
                    });
                    continue;
                }
                None => {
                    // Canonical V2 `NoteIntervalRelease::UntilBoundary`: an absent duration
                    // sustains until the explicit loop release boundary (`window.end()`).
                    diagnostics.push(PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd {
                        note: note.id,
                        end: window.end(),
                    });
                    window.end()
                }
            };
            let start_frame = self.clock.tick_to_frame(note.start)?;
            let end_frame = self.clock.tick_to_frame(clamped_end)?;
            if end_frame <= start_frame {
                diagnostics.push(PatternPlaybackDiagnostic::CollapsedToZeroFrames {
                    note: Some(note.id),
                    start: note.start,
                    end: clamped_end,
                });
                continue;
            }
            intervals.push(CompiledInterval {
                note_id: Some(note.id),
                overlay_id: None,
                mapped_key: mapped,
                start_frame,
                end_frame,
                velocity,
                tie_order,
            });
            tie_order += 1;
        }

        for (&overlay_id, overlay_notes) in overlays {
            for note in overlay_notes {
                let Some(velocity) = MidiVelocityByte::from_note_velocity(note.velocity) else {
                    diagnostics.push(PatternPlaybackDiagnostic::SilentVelocity { note: None });
                    continue;
                };
                if note.start < window.start() || note.start >= window.end() {
                    diagnostics.push(PatternPlaybackDiagnostic::OutsideLoopWindow {
                        note: None,
                        start: note.start,
                    });
                    continue;
                }
                let mapped = match mapped_key_for_note(
                    note.pitch,
                    self.range,
                    self.transpose,
                    &self.tuning,
                    self.clock.rate(),
                    None,
                ) {
                    Ok(mapped) => mapped,
                    Err(diag) => {
                        diagnostics.push(diag);
                        continue;
                    }
                };
                if note.duration.as_u64() == 0 {
                    diagnostics.push(PatternPlaybackDiagnostic::ZeroDuration { note: None });
                    continue;
                }
                let authored_end =
                    ClipTick::new(note.start.as_u64().saturating_add(note.duration.as_u64()));
                let clamped_end = if authored_end > window.end() {
                    diagnostics.push(PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd {
                        note: None,
                        authored_end,
                        playback_end: window.end(),
                    });
                    window.end()
                } else {
                    authored_end
                };
                let start_frame = self.clock.tick_to_frame(note.start)?;
                let end_frame = self.clock.tick_to_frame(clamped_end)?;
                if end_frame <= start_frame {
                    diagnostics.push(PatternPlaybackDiagnostic::CollapsedToZeroFrames {
                        note: None,
                        start: note.start,
                        end: clamped_end,
                    });
                    continue;
                }
                intervals.push(CompiledInterval {
                    note_id: None,
                    overlay_id: Some(overlay_id),
                    mapped_key: mapped,
                    start_frame,
                    end_frame,
                    velocity,
                    tie_order,
                });
                tie_order += 1;
            }
        }

        // Surface sub-quantum retrigger gaps (including across loop wrap) WITHOUT shortening gates.
        let mut by_key: BTreeMap<MidiNote, Vec<(FrameCount, FrameCount)>> = BTreeMap::new();
        for interval in &intervals {
            by_key
                .entry(interval.mapped_key)
                .or_default()
                .push((interval.start_frame, interval.end_frame));
        }
        let quantum = FrameCount::new(u64::from(QUANTUM_FRAMES));
        for (pitch, mut spans) in by_key {
            spans.sort_by_key(|&(start, end)| (start, end));
            for pair in spans.windows(2) {
                let (_, prev_end) = pair[0];
                let (next_start, _) = pair[1];
                if next_start >= prev_end {
                    let gap = FrameCount::new(next_start.as_u64() - prev_end.as_u64());
                    if gap < quantum {
                        diagnostics.push(PatternPlaybackDiagnostic::RetriggerWithinQuantum {
                            pitch,
                            gap_frames: gap,
                            across_wrap: false,
                        });
                    }
                }
            }
            if let (Some(&(first_start, _)), Some(&(_, last_end))) = (spans.first(), spans.last()) {
                let wrap_gap = FrameCount::new(
                    loop_len
                        .as_u64()
                        .saturating_sub(last_end.as_u64())
                        .saturating_add(first_start.as_u64()),
                );
                if wrap_gap < quantum {
                    diagnostics.push(PatternPlaybackDiagnostic::RetriggerWithinQuantum {
                        pitch,
                        gap_frames: wrap_gap,
                        across_wrap: true,
                    });
                }
            }
        }

        for interval in &intervals {
            edges.push(ScheduledEdge {
                frame: interval.start_frame,
                is_note_on: true,
                mapped_key: interval.mapped_key,
                start_frame: interval.start_frame,
                end_frame: interval.end_frame,
                velocity: interval.velocity,
                tie_order: interval.tie_order,
            });
            edges.push(ScheduledEdge {
                frame: interval.end_frame,
                is_note_on: false,
                mapped_key: interval.mapped_key,
                start_frame: interval.start_frame,
                end_frame: interval.end_frame,
                velocity: interval.velocity,
                tie_order: interval.tie_order,
            });
        }
        // NoteOff strictly before NoteOn at identical frame so zero-gap retriggers stay exact.
        edges.sort_by_key(|edge| (edge.frame, edge.is_note_on, edge.mapped_key, edge.tie_order));
        Ok(CompiledSchedule {
            intervals,
            edges,
            diagnostics,
        })
    }
}

fn monitor_refusal_from_diag(diag: PatternPlaybackDiagnostic) -> MonitorRefusalReason {
    match diag {
        PatternPlaybackDiagnostic::KeyOutsideInstrumentRange { pitch, .. } => {
            MonitorRefusalReason::KeyOutsideInstrumentRange(pitch)
        }
        PatternPlaybackDiagnostic::TransposedKeyOutOfRange { pitch, .. } => {
            MonitorRefusalReason::TransposedKeyOutOfRange(pitch)
        }
        PatternPlaybackDiagnostic::PitchReachesNyquist { pitch, .. } => {
            MonitorRefusalReason::PitchReachesNyquist(pitch)
        }
        _ => MonitorRefusalReason::EngineError("unsupported monitor key".to_owned()),
    }
}

impl Drop for PatternLoopPlayback {
    fn drop(&mut self) {
        if !self.pending_outcomes.is_empty()
            && let Err(error) = self.cancel_pending()
        {
            eprintln!("Pattern loop cancellation failed: {error}");
        }
    }
}
