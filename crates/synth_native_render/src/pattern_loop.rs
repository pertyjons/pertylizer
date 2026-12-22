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
    arrangement_playback::{ReplaceAttempt, ReplacementStatus},
    audition::CutoffControls,
    live_parameters::{LiveParameterTable, LiveParameterTarget, ParameterValue},
    loop_record::{
        ActiveLoopRecorder, CaptureEventDisposition, CaptureSourceEvent, CaptureSourceInitialState,
        CapturedInputOutcome, LiveTakePreview, LoopRecordConfig, LoopRecordSealReason,
        RecordingSourceId, SealedLoopTake,
    },
    observation::ObservationMap,
    offline_export, preparation,
};
use crate::owned_patch::{
    GraphRoute, MixPolicy, NativeLimits, VoiceOwnership, compile_route, sources,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;
use synth_core_v2::{DeviceSampleRate, MidiNote, Semitones};
use synth_engine_v2::{
    articulation::{
        ArticulationError, GlideInterpolation, GlideSource, NoteArticulation,
        PreparedVoiceArticulation, VibratoShape,
    },
    host::{
        ConnectionGeneration, EndpointId,
        input::{InputCapacity, InputLimits, SimulatedNoteInput},
        live::{AuditionId, AuditionOutcome, LiveInputError, LiveInputStream, UpdateVersion},
    },
    observe::{
        ObservationHandoff, ObservationSubscriptions, TelemetryConsumer, TelemetryTransport,
    },
    plan::{CompiledPlan, NoteSlot},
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
    identity::{GraphId, InstrumentId, NoteId, PatternId},
    note_grid::NoteGridConfig,
    note_intervals::{NoteIntervalDisposition, NoteIntervalRelease, NoteIntervalSuppression},
    note_script::NoteScriptDiagnostic,
    note_transforms::NoteMaterialCount,
    notes::{ClipTick, NoteVelocity, TickSpan},
    occurrence::{LocalNoteTick, LogicalNoteOccurrence, NoteOrigin, TransportPass},
    pattern_source::PatternSourceRequest,
    patterns::{ClipLength, Pattern},
    placement_source::NoteStreamBoundary,
    sampling::KeyRange,
};

const HOST_BYTES: PreparedBytes = PreparedBytes::measured(128 << 20);
const OBSERVATION_HANDOFF_BUDGET: PreparedBytes = PreparedBytes::measured(1 << 20);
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

    fn retarget_preserving_timeline(
        &self,
        mut next: Self,
        playing: bool,
    ) -> Result<Self, JobError> {
        let current = self.locate_frame(self.rendered_frames)?;
        // Preserve musical position by tick across tempo changes, clamped into the new window.
        let current_tick = self.floor_tick_in_window(current.frame_in_pass)?;
        let target_frame =
            if current_tick >= next.window.start() && current_tick < next.window.end() {
                next.tick_to_frame(current_tick)?
            } else {
                FrameCount::new(current.frame_in_pass.as_u64() % next.loop_frames.as_u64())
            };
        let wrapped = FrameCount::new(target_frame.as_u64() % next.loop_frames.as_u64());
        next.rendered_frames = self.rendered_frames;
        next.consumed_frames = self.consumed_frames;
        next.calibrated_offset = self.calibrated_offset;
        let earliest_needed = apply_frame_offset_opt(self.consumed_frames, self.calibrated_offset)?
            .unwrap_or(self.consumed_frames)
            .min(self.rendered_frames);
        let kind = if playing {
            ClockSegmentKind::Playing {
                loop_start_frame: wrapped,
                pass_base: current.pass,
            }
        } else {
            ClockSegmentKind::Stopped {
                held_pass: current.pass,
                held_frame_in_pass: wrapped,
            }
        };
        let mut segments = Vec::with_capacity(2);
        if earliest_needed < self.rendered_frames {
            let back_delta = self.rendered_frames.as_u64() - earliest_needed.as_u64();
            let pre_kind = if playing {
                let next_len = next.loop_frames.as_u64();
                let pre_frame = if back_delta <= wrapped.as_u64() {
                    wrapped.as_u64() - back_delta
                } else {
                    let rem = (back_delta - wrapped.as_u64()) % next_len;
                    if rem == 0 { 0 } else { next_len - rem }
                };
                let pre_passes_back = if back_delta <= wrapped.as_u64() {
                    0
                } else {
                    (back_delta - wrapped.as_u64()).div_ceil(next_len)
                };
                ClockSegmentKind::Playing {
                    loop_start_frame: FrameCount::new(pre_frame),
                    pass_base: LoopPassIndex::new(
                        current.pass.as_u64().saturating_sub(pre_passes_back),
                    ),
                }
            } else {
                ClockSegmentKind::Stopped {
                    held_pass: current.pass,
                    held_frame_in_pass: wrapped,
                }
            };
            segments.push(ClockSegment {
                rendered_origin: earliest_needed,
                kind: pre_kind,
            });
        }
        segments.push(ClockSegment {
            rendered_origin: self.rendered_frames,
            kind,
        });
        next.segments = segments;
        Ok(next)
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

fn referenced_note_graphs(pattern: &Pattern) -> BTreeSet<GraphId> {
    let mut ids = BTreeSet::new();
    if let Some(id) = pattern.note_graph {
        ids.insert(id);
    }
    for note in &pattern.notes {
        if let Some(id) = note.note_graph {
            ids.insert(id);
        }
    }
    ids
}

fn pattern_is_pass_varying(snapshot: &ProjectSnapshot, pattern_id: PatternId) -> bool {
    let data = snapshot.document().data();
    let Some(pattern) = data.patterns.iter().find(|p| p.id == pattern_id) else {
        return false;
    };
    if pattern.notes.iter().any(|note| {
        note.expression
            .as_ref()
            .is_some_and(|expr| expr.probability.is_some())
    }) {
        return true;
    }
    let graphs = referenced_note_graphs(pattern);
    for graph_id in graphs {
        if let Some(graph) = data.note_graphs.iter().find(|g| g.id == graph_id)
            && graph
                .nodes
                .iter()
                .any(|node| matches!(node.config, NoteGridConfig::Script { .. }))
        {
            return true;
        }
    }
    false
}

/// Classify whether a transition from `before` to `after` is editor-only (no clock reset),
/// a live note/Note Grid edit, or requires recompiling the playing pattern loop.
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
    // Referenced `note_graphs` are checked below so live Note Grid edits hot-update mid-pass
    // without resetting the loop clock. Tracks, return buses, placements, unrelated note
    // graphs, and arrangement automation are outside single-instrument pattern audition.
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
    let length_changed = old_pat.length != new_pat.length;
    if length_changed
        || old_pat.notes != new_pat.notes
        || old_pat.note_order != new_pat.note_order
        || old_pat.note_graph != new_pat.note_graph
    {
        return PatternUpdateClassification::PatternNotesChanged { length_changed };
    }
    let mut referenced = referenced_note_graphs(old_pat);
    referenced.extend(referenced_note_graphs(new_pat));
    for graph_id in referenced {
        let old_graph = old_doc.note_graphs.iter().find(|g| g.id == graph_id);
        let new_graph = new_doc.note_graphs.iter().find(|g| g.id == graph_id);
        if old_graph != new_graph {
            return PatternUpdateClassification::PatternNotesChanged {
                length_changed: false,
            };
        }
    }
    PatternUpdateClassification::EditorOnly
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

/// Typed reason why a note interval's per-note articulation (`glide` or `vibrato`) could
/// not be realized. When this diagnostic is emitted, the affected note interval is omitted
/// from playback rather than silently stripping its authored glide or vibrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArticulationRejectionReason {
    GlideSourcePitchOutOfRange,
    GlideOffsetOutOfRange,
    GlideDurationOutOfRange,
    VibratoDepthOutOfRange,
    VibratoRateOutOfRange,
    VibratoFadeOutOfRange,
    UnpitchedGlideSource,
    InvalidGlideFrequencies,
    DurationFrameOverflow,
    QuantityOutOfDomain,
}

impl ArticulationRejectionReason {
    fn from_mapping_error(error: &sources::ArticulationMappingError) -> Self {
        match error {
            sources::ArticulationMappingError::PlacementGlidePitchOutOfRange
            | sources::ArticulationMappingError::InstrumentGlidePitchOutOfRange => {
                Self::GlideSourcePitchOutOfRange
            }
            sources::ArticulationMappingError::Quantity(_) => Self::QuantityOutOfDomain,
            sources::ArticulationMappingError::Articulation(err) => {
                Self::from_articulation_error(*err)
            }
        }
    }

    fn from_articulation_error(error: ArticulationError) -> Self {
        match error {
            ArticulationError::GlideOffsetOutOfRange { .. } => Self::GlideOffsetOutOfRange,
            ArticulationError::GlideDurationOutOfRange { .. } => Self::GlideDurationOutOfRange,
            ArticulationError::VibratoDepthOutOfRange { .. } => Self::VibratoDepthOutOfRange,
            ArticulationError::VibratoRateOutOfRange { .. } => Self::VibratoRateOutOfRange,
            ArticulationError::VibratoFadeOutOfRange { .. } => Self::VibratoFadeOutOfRange,
            ArticulationError::UnpitchedGlideSource => Self::UnpitchedGlideSource,
            ArticulationError::InvalidGlideFrequencies => Self::InvalidGlideFrequencies,
            ArticulationError::DurationFrameOverflow => Self::DurationFrameOverflow,
        }
    }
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
    /// Authored or generated note had `duration: None`; resolved to the loop release boundary
    /// per canonical `NoteIntervalRelease::UntilBoundary` semantics.
    ImplicitDurationUntilLoopEnd {
        note: Option<NoteId>,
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
    /// A note or ornament hit was rejected at the canonical note-stream domain boundary
    /// (for example, a lead-in grace hit before tick 0 or an onset past pattern end).
    NoteStreamRejected {
        note: Option<NoteId>,
        tick: LocalNoteTick,
        boundary: NoteStreamBoundary,
    },
    /// Diagnostic surfaced by a portable Note Grid Script node during pattern preparation.
    ScriptDiagnostic(NoteScriptDiagnostic),
    /// One or more notes were dropped by a Note Grid Script node during pattern preparation.
    ScriptRejections {
        count: NoteMaterialCount,
    },
    /// Re-preparing a pass-varying pattern schedule at a loop wrap boundary failed; the
    /// pattern portion of that pass was muted while live monitoring and overlays continued.
    PassPreparationFailed {
        pass: LoopPassIndex,
        message: String,
    },
    /// Per-note articulation (`glide` or `vibrato`) could not be realized for this note
    /// (for example, a `GlideFrom::Pitch` source transposed outside MIDI `0..=127`).
    /// The affected note interval is omitted from playback rather than silently dropping
    /// its authored glide or vibrato.
    InvalidArticulation {
        note: Option<NoteId>,
        reason: ArticulationRejectionReason,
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
    /// Non-fatal schedule diagnostics generated during pass-boundary re-preparation.
    pub pass_diagnostics: Vec<PatternPlaybackDiagnostic>,
    /// Reports when a queued structural live replacement finished installing.
    pub replacement: Option<ReplacementStatus>,
}

/// Off-audio compiled pattern loop replacement candidate that can be built on a background
/// thread and handed to [`PatternLoopPlayback::replace_running_compiled`] without stalling
/// paced audio production.
#[must_use]
pub struct PreparedPatternLoopProgram {
    snapshot: ProjectSnapshot,
    pattern: PatternId,
    instrument: InstrumentId,
    rate: DeviceSampleRate,
    anchor: SongTick,
    window: PatternLoopWindow,
    tracks_full_pattern: bool,
    clock: LoopClock,
    plan: CompiledPlan,
    target: NoteSlot,
    host: HostProfile,
    limits: NativeLimits,
    observation: ObservationMap,
    range: KeyRange,
    transpose: Semitones,
    tuning: synth_engine_v2::tuning::PreparedTuning,
    voices: VoiceCount,
    params: LiveParameterTable,
    param_warning: Option<String>,
    controls: CutoffControls,
}

impl PreparedPatternLoopProgram {
    /// Compile `snapshot` off-audio for `pattern` and `instrument` at `rate` without
    /// touching any active playback session.
    pub fn compile(
        snapshot: &ProjectSnapshot,
        pattern: PatternId,
        instrument: InstrumentId,
        rate: DeviceSampleRate,
        anchor: SongTick,
        window: Option<PatternLoopWindow>,
        controls: CutoffControls,
    ) -> Result<Box<Self>, JobError> {
        let pattern_length = pattern_length_of(snapshot, pattern)?;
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

        let max_slots = usize::try_from(
            host.limits()
                .events()
                .shares()
                .session_event_share()
                .get()
                .saturating_sub(1),
        )
        .unwrap_or(0);
        let (params, param_warning) = match controls {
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

        let observation = ObservationMap::for_audition(snapshot, instance, &graph);
        Ok(Box::new(Self {
            snapshot: snapshot.clone(),
            pattern,
            instrument,
            rate,
            anchor,
            window: resolved_window,
            tracks_full_pattern,
            clock,
            plan: graph.plan,
            target: graph.target,
            host,
            limits,
            observation,
            range,
            transpose,
            tuning,
            voices,
            params,
            param_warning,
            controls,
        }))
    }

    #[must_use]
    pub fn plan(&self) -> &CompiledPlan {
        &self.plan
    }

    pub fn observation(&self) -> &ObservationMap {
        &self.observation
    }

    pub const fn pattern(&self) -> PatternId {
        self.pattern
    }

    pub const fn instrument(&self) -> InstrumentId {
        self.instrument
    }

    pub const fn rate(&self) -> DeviceSampleRate {
        self.rate
    }
}

/// Result of attempting to install a pre-compiled candidate on [`PatternLoopPlayback`].
pub enum PatternReplaceCompiledAttempt {
    /// Candidate queued for a seamless one-quantum crossfade.
    Queued,
    /// Player already has a structural replacement in flight; returns the candidate so the
    /// caller can retry on the next block without recompiling.
    Busy(Box<PreparedPatternLoopProgram>),
}

struct PendingPatternReplacement {
    stream: LiveInputStream,
    plan: CompiledPlan,
    host: HostProfile,
    limits: NativeLimits,
    observation: ObservationMap,
    obs_handoff: Option<ObservationHandoff>,
    obs_refused: bool,
    obs_warning: Option<String>,
    snapshot: ProjectSnapshot,
    /// Freshly compiled clock retargeted lazily at fade start against the live `self.clock`
    /// so intervening `record_consumed_frames`, `set_calibrated_offset`, `stop_playback`, or
    /// `panic` calls are never overwritten.
    pending_retarget_clock: Option<LoopClock>,
    tracks_full_pattern: bool,
    pass_varying: bool,
    range: KeyRange,
    transpose: Semitones,
    tuning: synth_engine_v2::tuning::PreparedTuning,
    voices: VoiceCount,
    params: LiveParameterTable,
    param_warning: Option<String>,
    active_overrides: BTreeMap<LiveParameterTarget, ParameterValue>,
    seq_source: ConnectionGeneration,
    monitor_source: ConnectionGeneration,
    seq_serial: EventSerial,
    monitor_serial: EventSerial,
    pending_outcomes: Vec<PendingOutcome>,
    sounding_seq: Vec<SoundingSeqNote>,
    pending_seq_releases: Vec<(MidiNote, AuditionId)>,
    active_monitor: BTreeMap<MidiNote, usize>,
    pending_monitor_releases: Vec<MidiNote>,
    schedule: CompiledSchedule,
    prepared_pass: LoopPassIndex,
    fading: bool,
    fade_position: usize,
    chased_on_fade_start: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct CompiledInterval {
    occurrence: Option<LogicalNoteOccurrence>,
    overlay_id: Option<OverlayTakeId>,
    mapped_key: MidiNote,
    start_frame: FrameCount,
    end_frame: FrameCount,
    velocity: MidiVelocityByte,
    articulation: NoteArticulation,
    tie_order: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ScheduledEdge {
    frame: FrameCount,
    is_note_on: bool,
    mapped_key: MidiNote,
    start_frame: FrameCount,
    end_frame: FrameCount,
    velocity: MidiVelocityByte,
    articulation: NoteArticulation,
    tie_order: usize,
}

/// Canonical bitwise fingerprint of [`NoteArticulation`] for deterministic change comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ArticulationKey {
    legato: bool,
    glide: Option<(u8, u32, u32, u8)>,
    vibrato: Option<(u32, u32, u32, u8)>,
}

impl ArticulationKey {
    fn from_articulation(articulation: NoteArticulation) -> Self {
        let glide = articulation.glide.map(|g| {
            let (kind, from_bits) = match g.from() {
                GlideSource::Relative(st) => (0u8, canonical_f32_bits(st.as_f32())),
                GlideSource::Key(key) => (1u8, u32::from(key.as_u8())),
            };
            let interp = match g.interpolation() {
                GlideInterpolation::Continuous => 0u8,
                GlideInterpolation::Stepped => 1u8,
            };
            (
                kind,
                from_bits,
                canonical_f32_bits(g.duration().as_f32()),
                interp,
            )
        });
        let vibrato = articulation.vibrato.map(|v| {
            let shape = match v.shape() {
                VibratoShape::Sine => 0u8,
                VibratoShape::Triangle => 1u8,
                VibratoShape::Square => 2u8,
                VibratoShape::Saw => 3u8,
            };
            (
                canonical_f32_bits(v.depth().as_f32()),
                canonical_f32_bits(v.rate().as_f32()),
                canonical_f32_bits(v.fade_in().as_f32()),
                shape,
            )
        });
        Self {
            legato: articulation.legato,
            glide,
            vibrato,
        }
    }
}

fn canonical_f32_bits(value: f32) -> u32 {
    if value == 0.0 {
        0.0f32.to_bits()
    } else {
        value.to_bits()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SoundingSeqNote {
    onset_id: AuditionId,
    mapped_key: MidiNote,
    start_frame: FrameCount,
    end_frame: FrameCount,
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
    Queued(AuditionId),
    Capacity,
}

/// Shared project-tempo pattern loop player with live monitoring, mid-pass splicing,
/// temporary take overlays, canonical Note Grid / ornament / expression evaluation,
/// and exact authored retrigger timing.
///
/// Cold producer-thread owner only; never call on the hardware audio callback thread.
#[must_use]
pub struct PatternLoopPlayback {
    stream: LiveInputStream,
    plan: CompiledPlan,
    host: HostProfile,
    limits: NativeLimits,
    observation: ObservationMap,
    observers: Option<ObservationSubscriptions>,
    snapshot: ProjectSnapshot,
    pattern: PatternId,
    instrument: InstrumentId,
    anchor: SongTick,
    controls: CutoffControls,
    clock: LoopClock,
    tracks_full_pattern: bool,
    pass_varying: bool,
    prepared_pass: LoopPassIndex,
    range: KeyRange,
    transpose: Semitones,
    tuning: synth_engine_v2::tuning::PreparedTuning,
    voices: VoiceCount,
    params: LiveParameterTable,
    param_warning: Option<String>,
    observation_warning: Option<String>,
    version: Option<UpdateVersion>,
    active_overrides: BTreeMap<LiveParameterTarget, ParameterValue>,
    pending_replacement: Option<PendingPatternReplacement>,
    active_recording: Option<ActiveLoopRecorder>,
    sealed_recording: Option<SealedLoopTake>,
    next_recording_source_gen: u64,
    seq_source: ConnectionGeneration,
    monitor_source: ConnectionGeneration,
    seq_serial: EventSerial,
    monitor_serial: EventSerial,
    pending_outcomes: Vec<PendingOutcome>,
    pending_seq_releases: Vec<(MidiNote, AuditionId)>,
    pending_monitor_releases: Vec<MidiNote>,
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

fn pattern_length_of(
    snapshot: &ProjectSnapshot,
    pattern_id: PatternId,
) -> Result<ClipLength, JobError> {
    snapshot
        .document()
        .data()
        .patterns
        .iter()
        .find(|p| p.id == pattern_id)
        .map(|p| p.length)
        .ok_or_else(|| preparation(format!("Unknown pattern {}", pattern_id.as_u64())))
}

fn origin_note_id(origin: NoteOrigin) -> Option<NoteId> {
    match origin {
        NoteOrigin::Authored(id) => Some(id),
        NoteOrigin::Generated { .. } => None,
    }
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
        let compiled = PreparedPatternLoopProgram::compile(
            snapshot, pattern, instrument, rate, anchor, window, controls,
        )?;
        Self::prepare_compiled(compiled)
    }

    /// Arm a pattern loop playback session from an off-audio [`PreparedPatternLoopProgram`].
    pub fn prepare_compiled(compiled: Box<PreparedPatternLoopProgram>) -> Result<Self, JobError> {
        let PreparedPatternLoopProgram {
            snapshot,
            pattern,
            instrument,
            anchor,
            tracks_full_pattern,
            clock,
            plan,
            target,
            host,
            limits,
            observation,
            range,
            transpose,
            tuning,
            voices,
            mut params,
            mut param_warning,
            controls,
            ..
        } = *compiled;

        let (seq_source, monitor_source) = mint_loop_sources()?;
        let mut stream = LiveInputStream::prepare(
            plan.clone(),
            host,
            target,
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
        let pass_varying = pattern_is_pass_varying(&snapshot, pattern);
        let mut player = Self {
            stream,
            plan,
            host,
            limits,
            observation,
            observers: None,
            snapshot,
            pattern,
            instrument,
            anchor,
            controls,
            clock,
            tracks_full_pattern,
            pass_varying,
            prepared_pass: LoopPassIndex::ZERO,
            range,
            transpose,
            tuning,
            voices,
            params,
            param_warning,
            observation_warning: None,
            version: None,
            active_overrides: BTreeMap::new(),
            pending_replacement: None,
            active_recording: None,
            sealed_recording: None,
            next_recording_source_gen: 1,
            seq_source,
            monitor_source,
            seq_serial: EventSerial::default(),
            monitor_serial: EventSerial::default(),
            pending_outcomes: Vec::with_capacity(quota_cap),
            pending_seq_releases: Vec::new(),
            pending_monitor_releases: Vec::new(),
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
        let initial =
            player.build_schedule(&player.snapshot, LoopPassIndex::ZERO, &player.overlays)?;
        player.install_schedule(initial);
        Ok(player)
    }

    pub const fn snapshot_revision(&self) -> ProjectRevision {
        self.snapshot.revision()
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
        match &self.pending_replacement {
            Some(pending) if pending.fading => &pending.plan,
            _ => &self.plan,
        }
    }

    pub fn observation(&self) -> &ObservationMap {
        match &self.pending_replacement {
            Some(pending) if pending.fading => &pending.observation,
            _ => &self.observation,
        }
    }

    pub fn diagnostics(&self) -> &[PatternPlaybackDiagnostic] {
        &self.diagnostics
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

    pub fn parameter_warning(&self) -> Option<&str> {
        match &self.pending_replacement {
            Some(pending) if pending.fading => pending.param_warning.as_deref(),
            _ => self.param_warning.as_deref(),
        }
    }

    /// Surfaces any non-fatal observation/telemetry handoff refusal that occurred on the
    /// latest structural replacement (`ADR-0084`).
    pub fn observation_warning(&self) -> Option<&str> {
        match &self.pending_replacement {
            Some(pending) if pending.fading => pending.obs_warning.as_deref(),
            _ => self.observation_warning.as_deref(),
        }
    }

    /// Advance confirmed audio-device consumption and check audible-frontier recording pass
    /// limits (`TAKE-INV-004`). Prefer this over mutating `clock_mut()` directly while armed.
    pub fn record_consumed_frames(&mut self, consumed: FrameCount) -> Result<(), JobError> {
        self.clock.record_consumed_frames(consumed)?;
        self.observe_recording_progress()
    }

    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    pub const fn is_replacing(&self) -> bool {
        self.pending_replacement.is_some()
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
    ///
    /// Survives running structural plan replacements automatically via `ObservationMap::remap_slot`.
    pub fn enable_telemetry(
        &mut self,
        slot_capacity: TapCount,
    ) -> Result<TelemetryConsumer, JobError> {
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot enable telemetry while a structural replacement is in flight",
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

    pub fn set_parameter(
        &mut self,
        target: &LiveParameterTarget,
        value: ParameterValue,
    ) -> Result<UpdateVersion, JobError> {
        if let Some(pending) = self.pending_replacement.as_mut() {
            if pending.fading {
                let (slots, param_value) = pending.params.validate_value(target, value)?;
                let version = next_param_version(self.version)?;
                for &slot in slots {
                    let _superseded = pending
                        .stream
                        .update_parameter(slot, version, param_value)
                        .map_err(rendering)?;
                }
                self.version = Some(version);
                pending.active_overrides.insert(target.clone(), param_value);
                return Ok(version);
            }
            let (incumbent_slots, incumbent_value) = self.params.validate_value(target, value)?;
            let next_validated = if pending.params.entry(target).is_some() {
                Some(pending.params.validate_value(target, value)?)
            } else {
                None
            };
            let version = next_param_version(self.version)?;
            for &slot in incumbent_slots {
                let _superseded = self
                    .stream
                    .update_parameter(slot, version, incumbent_value)
                    .map_err(rendering)?;
            }
            // Advance monotonic version immediately once incumbent accepts the update so a
            // failure on the successor can never cause version reuse.
            self.version = Some(version);
            self.active_overrides
                .insert(target.clone(), incumbent_value);
            if let Some((next_slots, next_value)) = next_validated {
                for &slot in next_slots {
                    let _superseded = pending
                        .stream
                        .update_parameter(slot, version, next_value)
                        .map_err(rendering)?;
                }
                pending.active_overrides.insert(target.clone(), next_value);
            }
            return Ok(version);
        }

        let (slots, param_value) = self.params.validate_value(target, value)?;
        let version = next_param_version(self.version)?;
        for &slot in slots {
            let _superseded = self
                .stream
                .update_parameter(slot, version, param_value)
                .map_err(rendering)?;
        }
        self.version = Some(version);
        self.active_overrides.insert(target.clone(), param_value);
        Ok(version)
    }

    pub fn applied_parameter(&self, target: &LiveParameterTarget) -> Option<UpdateVersion> {
        let (table, stream) = match &self.pending_replacement {
            Some(pending) if pending.fading => (&pending.params, &pending.stream),
            _ => (&self.params, &self.stream),
        };
        let entry = table.entry(target)?;
        let mut earliest: Option<UpdateVersion> = None;
        for &slot in &entry.slots {
            let applied = stream.applied_parameter(slot)?;
            earliest = Some(match earliest {
                Some(current) => current.min(applied),
                None => applied,
            });
        }
        earliest
    }

    /// Compile `snapshot` off-audio and queue a seamless one-quantum crossfade structural
    /// replacement without stopping playback, resetting the loop clock, dropping take
    /// overlays, or breaking live telemetry subscriptions.
    ///
    /// Strict last-valid-plan guarantee: any compile, parameter, or schedule error returns
    /// `Err` and leaves the currently playing session completely untouched.
    pub fn replace_running(
        &mut self,
        snapshot: &ProjectSnapshot,
        overrides: &BTreeMap<LiveParameterTarget, ParameterValue>,
    ) -> Result<ReplaceAttempt, JobError> {
        if self.faulted {
            return Err(rendering(
                "Pattern loop playback faulted; discard and re-prepare",
            ));
        }
        if self.pending_replacement.is_some() {
            return Ok(ReplaceAttempt::Busy);
        }
        let window = (!self.tracks_full_pattern).then_some(self.clock.window());
        let compiled = PreparedPatternLoopProgram::compile(
            snapshot,
            self.pattern,
            self.instrument,
            self.clock.rate(),
            self.anchor,
            window,
            self.controls,
        )?;
        match self.replace_running_compiled(compiled, overrides)? {
            PatternReplaceCompiledAttempt::Queued => Ok(ReplaceAttempt::Queued),
            PatternReplaceCompiledAttempt::Busy(_) => Ok(ReplaceAttempt::Busy),
        }
    }

    /// Queue a [`PreparedPatternLoopProgram`] (whose DSP graph was compiled off-audio) for a
    /// seamless one-quantum crossfade replacement. Prepares the successor stream, schedule, and
    /// observation handoff on this producer thread before queuing; any failure leaves the
    /// incumbent session untouched.
    pub fn replace_running_compiled(
        &mut self,
        compiled: Box<PreparedPatternLoopProgram>,
        overrides: &BTreeMap<LiveParameterTarget, ParameterValue>,
    ) -> Result<PatternReplaceCompiledAttempt, JobError> {
        if self.faulted {
            return Err(rendering(
                "Pattern loop playback faulted; discard and re-prepare",
            ));
        }
        if self.pending_replacement.is_some() {
            return Ok(PatternReplaceCompiledAttempt::Busy(compiled));
        }
        if compiled.rate != self.clock.rate() {
            return Err(preparation("Replacement sample rate mismatch"));
        }
        if compiled.pattern != self.pattern || compiled.instrument != self.instrument {
            return Err(preparation(
                "Replacement pattern or instrument does not match active playback session",
            ));
        }
        if compiled.anchor != self.anchor || compiled.controls != self.controls {
            return Err(preparation(
                "Replacement anchor or cutoff control policy does not match active playback session",
            ));
        }

        let PreparedPatternLoopProgram {
            snapshot,
            window,
            tracks_full_pattern,
            clock: compiled_clock,
            plan,
            target,
            host,
            limits,
            observation,
            range,
            transpose,
            tuning,
            voices,
            mut params,
            mut param_warning,
            controls,
            ..
        } = *compiled;

        // Carry existing live overrides into the successor, with explicit caller `overrides`
        // taking precedence on any shared target, and validate all surviving targets BEFORE
        // allocating stream resources or staging telemetry handoffs.
        let mut merged_overrides = self.active_overrides.clone();
        for (param_target, &value) in overrides {
            merged_overrides.insert(param_target.clone(), value);
        }
        let mut validated_overrides = Vec::new();
        let mut next_active_overrides = BTreeMap::new();
        for (param_target, value) in merged_overrides {
            if params.entry(&param_target).is_none() {
                continue;
            }
            let (_, param_value) = params.validate_value(&param_target, value)?;
            next_active_overrides.insert(param_target.clone(), param_value);
            validated_overrides.push((param_target, param_value));
        }

        // Preserve the existing LoopClock when tempo and window are identical so pass/frame
        // history stays completely unbroken; otherwise keep `compiled_clock` and retarget
        // lazily at fade start against the live `self.clock`.
        let cur_transport = &self.snapshot.document().data().transport;
        let next_transport = &snapshot.document().data().transport;
        let same_timeline = window == self.clock.window()
            && compiled_clock.loop_frames() == self.clock.loop_frames()
            && cur_transport.default_tempo == next_transport.default_tempo
            && cur_transport.tempo_changes == next_transport.tempo_changes;
        if !same_timeline && self.active_recording.is_some() {
            return Err(preparation(
                "Cannot change loop tempo or length while live recording is armed",
            ));
        }
        let pending_retarget_clock = (!same_timeline).then_some(compiled_clock);
        let schedule_clock = pending_retarget_clock.as_ref().unwrap_or(&self.clock);
        let producer = self.clock.producer_position()?;
        let schedule = compile_schedule(
            &ScheduleContext {
                pattern: self.pattern,
                clock: schedule_clock,
                limits: &limits,
                range,
                transpose,
                tuning: &tuning,
                sample_rate: plan.sample_rate(),
            },
            &snapshot,
            producer.pass,
            &self.overlays,
        )?;

        let (seq_source, monitor_source) = mint_loop_sources()?;
        let mut stream = LiveInputStream::prepare(
            plan.clone(),
            host,
            target,
            &[seq_source, monitor_source],
            LIVE_EVENT_QUOTA,
            HOST_BYTES,
        )
        .map_err(preparation)?;

        let mut planned_version = self.version;
        if !params.is_empty() {
            if let Err(error) = stream.prepare_parameters(params.slots(), HOST_BYTES) {
                if controls != CutoffControls::Available {
                    return Err(preparation(error));
                }
                params.clear();
                next_active_overrides.clear();
                param_warning = Some(format!("All live cutoffs unavailable after edit: {error}"));
            } else {
                for (param_target, param_value) in validated_overrides {
                    let Some(entry) = params.entry(&param_target) else {
                        continue;
                    };
                    let version = next_param_version(planned_version)?;
                    for &slot in &entry.slots {
                        let _superseded = stream
                            .update_parameter(slot, version, param_value)
                            .map_err(preparation)?;
                    }
                    planned_version = Some(version);
                }
            }
        }

        // ADR-0084: failed observation handoff never rejects an admitted sound replacement,
        // but we surface the refusal explicitly via `observation_warning()`.
        let mut obs_handoff = None;
        let mut obs_refused = false;
        let mut obs_warning = None;
        if let Some(observers) = self.observers.as_mut() {
            match observers.prepare_handoff(&self.plan, &plan, OBSERVATION_HANDOFF_BUDGET) {
                Ok(handoff) => {
                    obs_handoff = Some(handoff);
                }
                Err(error) => {
                    obs_refused = true;
                    obs_warning = Some(format!(
                        "Observation handoff refused on structural replacement: {error}"
                    ));
                }
            }
            if let Some(telemetry) = observers.telemetry_mut() {
                let _ = telemetry.take_retired_handoff();
                if !obs_refused {
                    match telemetry.prepare_handoff_mapped(
                        &self.plan,
                        &plan,
                        OBSERVATION_HANDOFF_BUDGET,
                        |old_slot| self.observation.remap_slot(old_slot, &observation),
                    ) {
                        Ok(handoff) => {
                            let _ = telemetry.stage_handoff(handoff);
                        }
                        Err(error) => {
                            let _ = telemetry.clear_staged_handoff();
                            obs_handoff = None;
                            obs_refused = true;
                            obs_warning = Some(format!(
                                "Telemetry handoff refused on structural replacement: {error}"
                            ));
                        }
                    }
                } else {
                    let _ = telemetry.clear_staged_handoff();
                }
            }
        }

        let quota_cap =
            usize::try_from(LIVE_EVENT_QUOTA.get()).map_err(|_| JobError::Limit("event quota"))?;
        let pass_varying = pattern_is_pass_varying(&snapshot, self.pattern);
        self.version = planned_version;
        self.pending_replacement = Some(PendingPatternReplacement {
            stream,
            plan,
            host,
            limits,
            observation,
            obs_handoff,
            obs_refused,
            obs_warning,
            snapshot,
            pending_retarget_clock,
            tracks_full_pattern,
            pass_varying,
            range,
            transpose,
            tuning,
            voices,
            params,
            param_warning,
            active_overrides: next_active_overrides,
            seq_source,
            monitor_source,
            seq_serial: EventSerial::default(),
            monitor_serial: EventSerial::default(),
            pending_outcomes: Vec::with_capacity(quota_cap),
            sounding_seq: Vec::new(),
            pending_seq_releases: Vec::new(),
            active_monitor: BTreeMap::new(),
            pending_monitor_releases: Vec::new(),
            schedule,
            prepared_pass: producer.pass,
            fading: false,
            fade_position: 0,
            chased_on_fade_start: false,
        });
        Ok(PatternReplaceCompiledAttempt::Queued)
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
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot apply snapshot update while structural replacement is in flight",
            ));
        }
        if before.revision() != self.snapshot.revision() {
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
                self.snapshot = after.clone();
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
                let producer = self.clock.producer_position()?;
                let schedule = self.build_schedule(after, producer.pass, &self.overlays)?;
                let deadlines =
                    self.compute_added_note_deadlines(producer.pass, &schedule.intervals, false)?;
                self.snapshot = after.clone();
                self.pass_varying = pattern_is_pass_varying(after, self.pattern);
                self.prepared_pass = producer.pass;
                self.install_schedule(schedule);
                self.reconcile_sounding_after_schedule_change(producer.frame_in_pass)?;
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
        if draft.base.revision() != self.snapshot.revision() || draft.pattern != self.pattern {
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
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot update take overlay while structural replacement is in flight",
            ));
        }
        let mut candidate_overlays = self.overlays.clone();
        candidate_overlays.insert(id, notes);
        let producer = self.clock.producer_position()?;
        let schedule = self.build_schedule_preserving_overlay_continuity(
            &self.snapshot,
            producer.pass,
            &candidate_overlays,
        )?;
        let mut deadlines = Vec::new();
        for interval in &schedule.intervals {
            if interval.overlay_id == Some(id) {
                deadlines.push(self.clock.check_frame_deadline(interval.start_frame)?);
            }
        }
        self.overlays = candidate_overlays;
        self.prepared_pass = producer.pass;
        self.install_schedule(schedule);
        self.reconcile_sounding_after_schedule_change(producer.frame_in_pass)?;
        Ok(OverlayUpdateReport {
            deadlines,
            diagnostics: self.diagnostics.clone(),
        })
    }

    /// Remove a temporary take overlay layer without stopping playback. Transactional on error.
    pub fn clear_take_overlay(&mut self, id: OverlayTakeId) -> Result<(), JobError> {
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot clear take overlay while structural replacement is in flight",
            ));
        }
        if !self.overlays.contains_key(&id) {
            return Ok(());
        }
        let mut candidate_overlays = self.overlays.clone();
        candidate_overlays.remove(&id);
        let producer = self.clock.producer_position()?;
        let schedule = self.build_schedule_preserving_overlay_continuity(
            &self.snapshot,
            producer.pass,
            &candidate_overlays,
        )?;
        self.overlays = candidate_overlays;
        self.prepared_pass = producer.pass;
        self.install_schedule(schedule);
        self.reconcile_sounding_after_schedule_change(producer.frame_in_pass)?;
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
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot commit overlay revision while structural replacement is in flight",
            ));
        }
        if before.revision() != self.snapshot.revision() {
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
                let producer = self.clock.producer_position()?;
                let schedule = self.build_schedule_preserving_overlay_continuity(
                    after,
                    producer.pass,
                    &candidate_overlays,
                )?;
                self.snapshot = after.clone();
                self.overlays = candidate_overlays;
                self.prepared_pass = producer.pass;
                self.install_schedule(schedule);
                self.reconcile_sounding_after_schedule_change(producer.frame_in_pass)?;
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
                let mut candidate_overlays = self.overlays.clone();
                candidate_overlays.remove(&removed_overlay);
                let producer = self.clock.producer_position()?;
                let schedule = self.build_schedule(after, producer.pass, &candidate_overlays)?;
                let deadlines =
                    self.compute_added_note_deadlines(producer.pass, &schedule.intervals, true)?;
                self.snapshot = after.clone();
                self.pass_varying = pattern_is_pass_varying(after, self.pattern);
                self.prepared_pass = producer.pass;
                self.overlays = candidate_overlays;
                self.install_schedule(schedule);
                self.reconcile_sounding_after_schedule_change(producer.frame_in_pass)?;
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
    ///
    /// Refused while a structural replacement is in flight or while live recording is armed.
    pub fn seek(&mut self, tick: ClipTick) -> Result<(), JobError> {
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot seek while structural replacement is in flight",
            ));
        }
        if self.active_recording.is_some() {
            return Err(preparation(
                "Cannot seek while live recording is armed; disarm first",
            ));
        }
        if tick < self.clock.window().start() || tick >= self.clock.window().end() {
            return Err(preparation("Seek tick lies outside half-open loop window"));
        }
        let target_frame = self.clock.tick_to_frame(tick)?;
        self.clock.record_seek(target_frame, self.playing)?;
        self.chase_after_seek = true;
        self.queue_all_sequenced_releases(self.stream.clock())
    }

    /// Stop sequenced loop playback and release all active sequenced gates with zero stuck notes
    /// (including across any queued or fading structural replacement).
    /// Live monitoring remains available, and stream consumption continues tracking cleanly.
    /// If live recording is armed, seals and retains the take non-destructively after releasing.
    pub fn stop_playback(&mut self) -> Result<(), JobError> {
        let stop_clock_res = self.clock.record_stop();
        self.playing = false;
        let seq_res = self.queue_all_sequenced_releases(self.stream.clock());
        let pending_res = if let Some(pending) = self.pending_replacement.as_mut() {
            pending.chased_on_fade_start = true;
            pending.queue_all_sequenced_releases(pending.stream.clock())
        } else {
            Ok(())
        };
        let seal_res = if let Some(recorder) = self.active_recording.as_ref() {
            match recorder.seal(LoopRecordSealReason::TransportStopped, &self.clock) {
                Ok(sealed) => {
                    self.active_recording = None;
                    self.sealed_recording = Some(sealed);
                    Ok(())
                }
                Err(error) => Err(error),
            }
        } else {
            Ok(())
        };
        stop_clock_res.and(seq_res).and(pending_res).and(seal_res)
    }

    /// Resume sequenced loop playback from the held loop position without breaking stream sync.
    pub fn resume_playback(&mut self) -> Result<(), JobError> {
        self.clock.record_resume()?;
        self.playing = true;
        Ok(())
    }

    /// Immediately release all active sequenced AND monitored gates with zero stuck notes
    /// (including across any queued or fading structural replacement).
    /// Always attempts every release queue before reporting any error, and seals any armed
    /// recording non-destructively so the take is never lost on error.
    pub fn panic(&mut self) -> Result<(), JobError> {
        let stop_clock_res = self.clock.record_stop();
        self.playing = false;
        let now = self.stream.clock();
        let seq_res = self.queue_all_sequenced_releases(now);
        let mon_res = self.queue_all_monitored_releases(now);
        let (pending_seq_res, pending_mon_res) =
            if let Some(pending) = self.pending_replacement.as_mut() {
                pending.chased_on_fade_start = true;
                let p_now = pending.stream.clock();
                (
                    pending.queue_all_sequenced_releases(p_now),
                    pending.queue_all_monitored_releases(p_now),
                )
            } else {
                (Ok(()), Ok(()))
            };
        let seal_res = if let Some(recorder) = self.active_recording.as_mut() {
            let _ = recorder.drain_all_monitored_keys();
            match recorder.seal(LoopRecordSealReason::Panic, &self.clock) {
                Ok(sealed) => {
                    self.active_recording = None;
                    self.sealed_recording = Some(sealed);
                    Ok(())
                }
                Err(error) => Err(error),
            }
        } else {
            Ok(())
        };
        stop_clock_res
            .and(seq_res)
            .and(mon_res)
            .and(pending_seq_res)
            .and(pending_mon_res)
            .and(seal_res)
    }

    /// Arm multi-pass live loop recording on this shared playback session (`TAKE-INV-001..005`).
    ///
    /// Validates `config.arm` against the active snapshot revision, pattern, and loop window,
    /// requires unsnapped raw capture (`RecordingQuantization::Off`), refuses double-arming,
    /// and refuses arming while a structural replacement is in flight.
    pub fn arm_recording(&mut self, config: LoopRecordConfig) -> Result<(), JobError> {
        if self.faulted {
            return Err(rendering(
                "Pattern loop playback faulted; discard and re-prepare",
            ));
        }
        if self.pending_replacement.is_some() {
            return Err(preparation(
                "Cannot arm live loop recording while structural replacement is in flight",
            ));
        }
        if self.active_recording.is_some() {
            return Err(preparation("Live loop recording is already armed"));
        }
        if config.arm.base.revision() != self.snapshot.revision() {
            return Err(preparation(
                "Recording arm base revision does not match active playback snapshot",
            ));
        }
        if config.arm.pattern != self.pattern {
            return Err(preparation(
                "Recording arm target pattern does not match active playback pattern",
            ));
        }
        let recorder = ActiveLoopRecorder::arm(config, &self.clock)?;
        self.active_recording = Some(recorder);
        Ok(())
    }

    /// Whether a live loop recording session is currently armed.
    pub const fn is_recording_armed(&self) -> bool {
        self.active_recording.is_some()
    }

    /// Bind an independent concurrent input source (e.g. physical MIDI controller or QWERTY
    /// keyboard) to the armed recording session. Refuses unknown held-key or pedal state.
    pub fn bind_recording_source(
        &mut self,
        initial: CaptureSourceInitialState,
    ) -> Result<RecordingSourceId, JobError> {
        let Some(recorder) = self.active_recording.as_mut() else {
            return Err(preparation(
                "No active loop recording session to bind source",
            ));
        };
        let generation_raw = self.next_recording_source_gen;
        let next_gen = generation_raw
            .checked_add(1)
            .ok_or(JobError::Limit("recording source generation overflow"))?;
        let id = recorder.bind_source(generation_raw, initial)?;
        self.next_recording_source_gen = next_gen;
        Ok(id)
    }

    /// Explicitly fence a bound recording source at engine time `at`.
    ///
    /// Releases any monitor voices currently held on `source` so no voice is stranded,
    /// refuses subsequent events from `source` at `>= at` with `RefusedSourceFenced`, and
    /// non-destructively seals the take once all bound sources are fenced while leaving
    /// sequenced playback running undisturbed.
    pub fn fence_recording_source(
        &mut self,
        source: RecordingSourceId,
        at: SampleTime,
    ) -> Result<bool, JobError> {
        let outcome = {
            let Some(recorder) = self.active_recording.as_mut() else {
                return Err(preparation(
                    "No active loop recording session to fence source",
                ));
            };
            recorder.fence_source(source, at, &self.clock)?
        };
        for key in outcome.monitor_release_keys {
            let _ = self.monitor_note_off(key);
        }
        if outcome.all_fenced {
            let (sealed, remaining_keys) = {
                let Some(recorder) = self.active_recording.as_mut() else {
                    return Ok(true);
                };
                let sealed = recorder.seal(LoopRecordSealReason::AllSourcesFenced, &self.clock)?;
                let keys = recorder.drain_all_monitored_keys();
                (sealed, keys)
            };
            self.active_recording = None;
            self.sealed_recording = Some(sealed);
            for key in remaining_keys {
                let _ = self.monitor_note_off(key);
            }
        }
        Ok(outcome.all_fenced)
    }

    /// Offer a timestamped live input event from `source` to the armed recording session.
    ///
    /// Raw capture always runs BEFORE live monitoring voice admission: a monitoring refusal
    /// (voice limit, key range, or stream capacity) never erases captured input. Delayed
    /// historical events (`at < fence.at`) on an already-fenced source are captured without
    /// spawning new live monitor voices that could never be released after the fence.
    pub fn push_recording_input(
        &mut self,
        source: RecordingSourceId,
        at: SampleTime,
        event: CaptureSourceEvent,
    ) -> Result<CapturedInputOutcome, JobError> {
        let (capture, should_monitor) = {
            let Some(recorder) = self.active_recording.as_mut() else {
                return Err(preparation(
                    "No active loop recording session to receive input",
                ));
            };
            let already_fenced = recorder.is_source_fenced(source);
            let disp = recorder.push_input(source, at, event, &self.clock)?;
            let monitor = recorder.monitor_input()
                && !already_fenced
                && !matches!(
                    disp,
                    CaptureEventDisposition::RefusedUnknownSource
                        | CaptureEventDisposition::RefusedSourceFenced
                );
            (disp, monitor)
        };
        let monitor = if should_monitor {
            match event {
                CaptureSourceEvent::NoteOn { key, velocity } => {
                    let out = self.monitor_note_on(key, velocity);
                    if out == MonitorDispatchOutcome::Queued
                        && let Some(recorder) = self.active_recording.as_mut()
                    {
                        recorder.note_monitor_dispatched(source, key, true);
                    }
                    Some(out)
                }
                CaptureSourceEvent::NoteOff { key } => {
                    let out = self.monitor_note_off(key);
                    // Both `Queued` and `StreamCapacity` decrement `active_monitor` (the latter
                    // enqueues into `pending_monitor_releases`), so decrement `monitored_held`
                    // on both to prevent a later fence from releasing another source's voice.
                    if matches!(
                        out,
                        MonitorDispatchOutcome::Queued
                            | MonitorDispatchOutcome::Refused(MonitorRefusalReason::StreamCapacity)
                    ) && let Some(recorder) = self.active_recording.as_mut()
                    {
                        recorder.note_monitor_dispatched(source, key, false);
                    }
                    Some(out)
                }
                CaptureSourceEvent::SustainPedal { .. }
                | CaptureSourceEvent::UnsupportedMidi { .. } => None,
            }
        } else {
            None
        };
        Ok(CapturedInputOutcome { capture, monitor })
    }

    /// Convenience wrapper over [`Self::push_recording_input`] timestamped at the current
    /// audible engine time (or current producer stream frame before device consumption starts).
    pub fn push_live_recording_input(
        &mut self,
        source: RecordingSourceId,
        event: CaptureSourceEvent,
    ) -> Result<CapturedInputOutcome, JobError> {
        let at = self
            .clock
            .audible_engine_time()?
            .unwrap_or_else(|| SampleTime::new(self.clock.rendered_frames().as_u64()));
        self.push_recording_input(source, at, event)
    }

    /// Inspect live completed segments and currently held notes in the armed recording take.
    pub fn live_recording_preview(&self) -> Result<Option<LiveTakePreview>, JobError> {
        match &self.active_recording {
            Some(recorder) => recorder.live_preview().map(Some),
            None => Ok(None),
        }
    }

    /// Disarm live recording, sealing the take non-destructively with explicit synthetic
    /// closures for any still-held keys while leaving sequenced loop playback running.
    pub fn disarm_recording(&mut self) -> Result<SealedLoopTake, JobError> {
        let sealed = {
            let Some(recorder) = self.active_recording.as_ref() else {
                return Err(preparation("No active loop recording session to disarm"));
            };
            recorder.seal(LoopRecordSealReason::Disarmed, &self.clock)?
        };
        self.active_recording = None;
        self.sealed_recording = Some(sealed.clone());
        Ok(sealed)
    }

    /// Borrow the most recently sealed take (from disarm, stop, panic, source fence, or pass limit).
    pub fn sealed_recording(&self) -> Option<&SealedLoopTake> {
        self.sealed_recording.as_ref()
    }

    /// Take ownership of the most recently sealed take.
    pub fn take_sealed_recording(&mut self) -> Option<SealedLoopTake> {
        self.sealed_recording.take()
    }

    /// Trigger a live monitored key press independently of sequenced pattern gates.
    /// Never fails playback or erases captured input if voice admission or key range refuses.
    pub fn monitor_note_on(
        &mut self,
        key: MidiNote,
        velocity: NoteVelocity,
    ) -> MonitorDispatchOutcome {
        let rate = self.clock.rate();
        if let Some(pending) = self.pending_replacement.as_mut()
            && pending.fading
        {
            return pending.monitor_note_on(key, velocity, rate);
        }
        let mapped =
            match mapped_key_for_note(key, self.range, self.transpose, &self.tuning, rate, None) {
                Ok(mapped) => mapped,
                Err(diag) => {
                    return MonitorDispatchOutcome::Refused(monitor_refusal_from_diag(diag));
                }
            };
        let Some(vel_byte) = MidiVelocityByte::from_note_velocity(velocity) else {
            return MonitorDispatchOutcome::Refused(MonitorRefusalReason::SilentVelocity);
        };
        let at = self.stream.clock();
        match self.try_queue_monitor(at, [0x90, mapped.as_u8(), vel_byte.as_u8()], mapped) {
            Ok(QueueOutcome::Queued(_)) => {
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
        let rate = self.clock.rate();
        if let Some(pending) = self.pending_replacement.as_mut()
            && pending.fading
        {
            return pending.monitor_note_off(key, rate);
        }
        let mapped =
            match mapped_key_for_note(key, self.range, self.transpose, &self.tuning, rate, None) {
                Ok(mapped) => mapped,
                Err(diag) => {
                    return MonitorDispatchOutcome::Refused(monitor_refusal_from_diag(diag));
                }
            };
        if !self.active_monitor.contains_key(&mapped) {
            return MonitorDispatchOutcome::Refused(MonitorRefusalReason::UnmatchedRelease);
        }
        let at = self.stream.clock();
        match self.try_queue_monitor(at, [0x80, mapped.as_u8(), 0], mapped) {
            Ok(QueueOutcome::Queued(_)) => {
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
        let mut pass_diagnostics = Vec::new();
        let mut replacement_event = None;

        while offset < total_frames {
            let remaining = total_frames - offset;
            if self.pending_replacement.is_some() {
                let (chunk, installed) = self.render_replacement_chunk(
                    &mut samples[offset * 2..],
                    remaining,
                    max_block,
                    quota_total,
                    &mut wraps_completed,
                    &mut event_diagnostics,
                    &mut pass_diagnostics,
                )?;
                if installed {
                    replacement_event = Some(ReplacementStatus::Installed);
                }
                offset += chunk;
                continue;
            }
            let loop_len = self.clock.loop_frames();
            let producer = self.clock.producer_position()?;
            if self.playing && self.pass_varying && producer.pass != self.prepared_pass {
                match self.build_schedule(&self.snapshot, producer.pass, &self.overlays) {
                    Ok(next_schedule) => {
                        self.install_schedule(next_schedule);
                        self.prepared_pass = producer.pass;
                    }
                    Err(error) => {
                        let diag = PatternPlaybackDiagnostic::PassPreparationFailed {
                            pass: producer.pass,
                            message: error.to_string(),
                        };
                        let fallback =
                            self.build_overlay_only_schedule(&self.overlays, diag.clone())?;
                        self.install_schedule(fallback);
                        self.prepared_pass = producer.pass;
                        pass_diagnostics.push(diag);
                    }
                }
            }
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
                            edge.articulation,
                        )? {
                            QueueOutcome::Queued(onset_id) => {
                                queued_this_chunk += 1;
                                self.sounding_seq.push(SoundingSeqNote {
                                    onset_id,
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
                        let onset_id = self.sounding_seq[pos].onset_id;
                        if queued_this_chunk >= available_entries {
                            self.sounding_seq.swap_remove(pos);
                            self.pending_seq_releases.push((edge.mapped_key, onset_id));
                            event_diagnostics.push(LoopEventDiagnostic {
                                source: LoopEventSource::Sequencer,
                                key: edge.mapped_key,
                                reason: LoopEventReason::SameFrameQuotaReached,
                            });
                            continue;
                        }
                        match self.try_queue_seq_release(at, edge.mapped_key, onset_id)? {
                            QueueOutcome::Queued(_) => {
                                self.sounding_seq.swap_remove(pos);
                                queued_this_chunk += 1;
                            }
                            QueueOutcome::Capacity => {
                                self.sounding_seq.swap_remove(pos);
                                self.pending_seq_releases.push((edge.mapped_key, onset_id));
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
            self.observe_recording_progress()?;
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
            pass_diagnostics,
            replacement: replacement_event,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn render_replacement_chunk(
        &mut self,
        dest: &mut [f32],
        remaining: usize,
        max_block: usize,
        quota_total: usize,
        wraps_completed: &mut LoopWrapCount,
        event_diagnostics: &mut Vec<LoopEventDiagnostic>,
        pass_diagnostics: &mut Vec<PatternPlaybackDiagnostic>,
    ) -> Result<(usize, bool), JobError> {
        let mut pending = self.pending_replacement.take().ok_or(JobError::State)?;
        let step_result = self.render_replacement_chunk_inner(
            &mut pending,
            dest,
            remaining,
            max_block,
            quota_total,
            wraps_completed,
            event_diagnostics,
            pass_diagnostics,
        );
        match step_result {
            Ok((chunk, true)) => {
                self.finish_replacement(pending)?;
                self.observe_recording_progress()?;
                Ok((chunk, true))
            }
            Ok((chunk, false)) => {
                self.pending_replacement = Some(pending);
                self.observe_recording_progress()?;
                Ok((chunk, false))
            }
            Err(error) => {
                // Always restore `pending` on any error so `interrupt()` / `Drop` can collect
                // its cancellation receipts cleanly rather than dropping an uncancelled stream.
                self.pending_replacement = Some(pending);
                Err(error)
            }
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn render_replacement_chunk_inner(
        &mut self,
        pending: &mut PendingPatternReplacement,
        dest: &mut [f32],
        remaining: usize,
        max_block: usize,
        quota_total: usize,
        wraps_completed: &mut LoopWrapCount,
        event_diagnostics: &mut Vec<LoopEventDiagnostic>,
        pass_diagnostics: &mut Vec<PatternPlaybackDiagnostic>,
    ) -> Result<(usize, bool), JobError> {
        if !pending.fading {
            // Lazily retarget `self.clock` at fade start against the LIVE `self.clock` so any
            // intervening `record_consumed_frames`, `set_calibrated_offset`, `stop_playback`,
            // or `panic` is preserved intact.
            if let Some(compiled_clock) = pending.pending_retarget_clock.take() {
                self.clock = self
                    .clock
                    .retarget_preserving_timeline(compiled_clock, self.playing)?;
            }
            if let Some(observers) = self.observers.as_mut() {
                if pending.obs_refused {
                    observers.end();
                } else if let Some(handoff) = pending.obs_handoff.take()
                    && let Err(error) = observers.handoff(&handoff)
                {
                    observers.end();
                    pending.obs_refused = true;
                    pending.obs_warning =
                        Some(format!("Observation handoff failed at fade start: {error}"));
                }
            }
            pending.fading = true;
            pending.fade_position = 0;
        }

        let loop_len = self.clock.loop_frames();
        let producer = self.clock.producer_position()?;
        if self.playing && pending.pass_varying && producer.pass != pending.prepared_pass {
            match compile_schedule(
                &ScheduleContext {
                    pattern: self.pattern,
                    clock: &self.clock,
                    limits: &pending.limits,
                    range: pending.range,
                    transpose: pending.transpose,
                    tuning: &pending.tuning,
                    sample_rate: pending.plan.sample_rate(),
                },
                &pending.snapshot,
                producer.pass,
                &self.overlays,
            ) {
                Ok(next_schedule) => {
                    pending.schedule = next_schedule;
                    pending.prepared_pass = producer.pass;
                }
                Err(error) => {
                    let diag = PatternPlaybackDiagnostic::PassPreparationFailed {
                        pass: producer.pass,
                        message: error.to_string(),
                    };
                    let fallback = compile_overlay_only_schedule(
                        &self.clock,
                        pending.range,
                        pending.transpose,
                        &pending.tuning,
                        &self.overlays,
                        diag.clone(),
                    )?;
                    pending.schedule = fallback;
                    pending.prepared_pass = producer.pass;
                    pass_diagnostics.push(diag);
                }
            }
        }

        let fade_total = QUANTUM_FRAMES as usize;
        let fade_left = fade_total.saturating_sub(pending.fade_position).max(1);
        let frame_in_pass = producer.frame_in_pass;
        let until_wrap = usize::try_from(loop_len.as_u64().saturating_sub(frame_in_pass.as_u64()))
            .unwrap_or(remaining)
            .max(1);
        let mut chunk = remaining.min(max_block).min(fade_left);
        if self.playing {
            chunk = chunk.min(until_wrap);
        }

        // Flush any pending releases on the successor stream before queuing new attacks.
        let pending_now = pending.stream.clock();
        pending.flush_pending_releases(pending_now)?;

        if self.playing {
            let start_idx = pending
                .schedule
                .edges
                .partition_point(|e| e.frame < frame_in_pass);
            let available_entries = quota_total
                .saturating_sub(pending.pending_outcomes.len())
                .min(quota_total / 2);
            let chunk_u64 = u64::try_from(chunk).map_err(|_| JobError::State)?;
            let chunk_end = FrameCount::new(
                frame_in_pass
                    .as_u64()
                    .checked_add(chunk_u64)
                    .ok_or(JobError::Limit("chunk end frame overflow"))?,
            );
            let chase = !pending.chased_on_fade_start;
            let mut scheduled_in_chunk = if chase {
                pending.schedule.edges[..start_idx]
                    .iter()
                    .filter(|e| e.is_note_on && e.end_frame > frame_in_pass)
                    .count()
            } else {
                0
            };
            let mut end_idx = start_idx;
            while end_idx < pending.schedule.edges.len() {
                let edge = pending.schedule.edges[end_idx];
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
            let stream_base = pending.stream.clock().as_u64();
            let mut queued_this_chunk = 0usize;
            let first = if chase {
                pending.chased_on_fade_start = true;
                0
            } else {
                start_idx
            };
            for idx in first..end_idx {
                let mut edge = pending.schedule.edges[idx];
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
                    match pending.try_queue_seq(
                        at,
                        [0x90, edge.mapped_key.as_u8(), edge.velocity.as_u8()],
                        edge.mapped_key,
                        edge.articulation,
                    )? {
                        QueueOutcome::Queued(onset_id) => {
                            queued_this_chunk += 1;
                            pending.sounding_seq.push(SoundingSeqNote {
                                onset_id,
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
                } else if let Some(pos) = pending.sounding_seq.iter().position(|active| {
                    active.mapped_key == edge.mapped_key
                        && active.start_frame == edge.start_frame
                        && active.end_frame == edge.end_frame
                }) {
                    let onset_id = pending.sounding_seq[pos].onset_id;
                    if queued_this_chunk >= available_entries {
                        pending.sounding_seq.swap_remove(pos);
                        pending
                            .pending_seq_releases
                            .push((edge.mapped_key, onset_id));
                        event_diagnostics.push(LoopEventDiagnostic {
                            source: LoopEventSource::Sequencer,
                            key: edge.mapped_key,
                            reason: LoopEventReason::SameFrameQuotaReached,
                        });
                        continue;
                    }
                    match pending.try_queue_seq_release(at, edge.mapped_key, onset_id)? {
                        QueueOutcome::Queued(_) => {
                            pending.sounding_seq.swap_remove(pos);
                            queued_this_chunk += 1;
                        }
                        QueueOutcome::Capacity => {
                            pending.sounding_seq.swap_remove(pos);
                            pending
                                .pending_seq_releases
                                .push((edge.mapped_key, onset_id));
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

        // Render incumbent unobserved into stack scratch and successor observed into dest.
        let mut old_scratch = [0.0_f32; QUANTUM_FRAMES as usize * 2];
        let old_block =
            AudioBlockMut::new(&mut old_scratch[..chunk * 2], chunk, ChannelLayout::Stereo)
                .map_err(rendering)?;
        self.stream.render(old_block).map_err(rendering)?;

        let slice = &mut dest[..chunk * 2];
        let new_block =
            AudioBlockMut::new(slice, chunk, ChannelLayout::Stereo).map_err(rendering)?;
        if let Some(observers) = self.observers.as_mut() {
            pending
                .stream
                .render_observed(new_block, observers)
                .map_err(rendering)?;
        } else {
            pending.stream.render(new_block).map_err(rendering)?;
        }

        // Sample-exact linear Q-frame crossfade from incumbent to successor.
        #[allow(clippy::cast_precision_loss)]
        let denom = fade_total as f32;
        for f in 0..chunk {
            #[allow(clippy::cast_precision_loss)]
            let alpha = (pending.fade_position + f + 1) as f32 / denom;
            let inv = 1.0 - alpha;
            let idx = f * 2;
            slice[idx] = old_scratch[idx] * inv + slice[idx] * alpha;
            slice[idx + 1] = old_scratch[idx + 1] * inv + slice[idx + 1] * alpha;
        }

        let before_pass = self.clock.producer_position()?.pass;
        let chunk_frames = FrameCount::new(u64::try_from(chunk).map_err(|_| JobError::State)?);
        self.clock.advance_rendered(chunk_frames)?;
        self.drain_outcomes(event_diagnostics);
        pending.drain_outcomes(event_diagnostics);

        if slice.iter().any(|s| !s.is_finite()) {
            return Err(rendering(
                "Non-finite audio sample during pattern loop crossfade replacement",
            ));
        }
        if self.playing {
            let after_pass = self.clock.producer_position()?.pass;
            *wraps_completed = wraps_completed.checked_add(LoopWrapCount::new(
                after_pass.as_u64().saturating_sub(before_pass.as_u64()),
            ))?;
        }

        pending.fade_position += chunk;
        Ok((chunk, pending.fade_position >= fade_total))
    }

    fn observe_recording_progress(&mut self) -> Result<(), JobError> {
        let should_seal = match self.active_recording.as_mut() {
            Some(recorder) => recorder.observe_progress(&self.clock)?,
            None => false,
        };
        if should_seal {
            let (sealed, release_keys) = {
                let Some(recorder) = self.active_recording.as_mut() else {
                    return Ok(());
                };
                // Non-destructive seal before dropping the recorder so an error never loses the take.
                let sealed = recorder.seal(LoopRecordSealReason::MaxPassesReached, &self.clock)?;
                let keys = recorder.drain_all_monitored_keys();
                (sealed, keys)
            };
            self.active_recording = None;
            self.sealed_recording = Some(sealed);
            for key in release_keys {
                let _ = self.monitor_note_off(key);
            }
        }
        Ok(())
    }

    fn finish_replacement(&mut self, pending: PendingPatternReplacement) -> Result<(), JobError> {
        // Retire incumbent stream cleanly before installing successor state.
        let retire_result = self.cancel_incumbent_stream();
        if let Some(telemetry) = self.observers.as_mut().and_then(|o| o.telemetry_mut()) {
            let _ = telemetry.take_retired_handoff();
        }
        let PendingPatternReplacement {
            stream,
            plan,
            host,
            limits,
            observation,
            obs_warning,
            snapshot,
            tracks_full_pattern,
            pass_varying,
            range,
            transpose,
            tuning,
            voices,
            params,
            param_warning,
            active_overrides,
            seq_source,
            monitor_source,
            seq_serial,
            monitor_serial,
            pending_outcomes,
            sounding_seq,
            pending_seq_releases,
            active_monitor,
            pending_monitor_releases,
            schedule,
            prepared_pass,
            ..
        } = pending;
        self.stream = stream;
        self.plan = plan;
        self.host = host;
        self.limits = limits;
        self.observation = observation;
        self.observation_warning = obs_warning;
        self.snapshot = snapshot;
        self.tracks_full_pattern = tracks_full_pattern;
        self.pass_varying = pass_varying;
        self.prepared_pass = prepared_pass;
        self.range = range;
        self.transpose = transpose;
        self.tuning = tuning;
        self.voices = voices;
        self.params = params;
        self.param_warning = param_warning;
        self.active_overrides = active_overrides;
        self.seq_source = seq_source;
        self.monitor_source = monitor_source;
        self.seq_serial = seq_serial;
        self.monitor_serial = monitor_serial;
        self.pending_outcomes = pending_outcomes;
        self.sounding_seq = sounding_seq;
        self.pending_seq_releases = pending_seq_releases;
        self.active_monitor = active_monitor;
        self.pending_monitor_releases = pending_monitor_releases;
        self.chase_after_seek = false;
        self.install_schedule(schedule);
        retire_result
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

    fn cancel_incumbent_stream(&mut self) -> Result<(), JobError> {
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

    fn cancel_pending(&mut self) -> Result<(), JobError> {
        let mut first_error = self.cancel_incumbent_stream().err();
        if let Some(mut pending) = self.pending_replacement.take() {
            pending.stream.interrupt();
            let mut complete = true;
            for item in pending.pending_outcomes.drain(..) {
                complete &= matches!(
                    pending.stream.take_outcome(item.id),
                    Some(AuditionOutcome::Cancelled | AuditionOutcome::Executed { .. })
                );
            }
            if !complete && first_error.is_none() {
                first_error = Some(preparation(
                    "Missing or unexpected pending replacement cancellation receipt",
                ));
            }
        }
        if let Some(observers) = self.observers.as_mut() {
            observers.end();
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn try_queue_seq(
        &mut self,
        at: SampleTime,
        bytes: [u8; 3],
        key: MidiNote,
        articulation: NoteArticulation,
    ) -> Result<QueueOutcome, JobError> {
        let next = self.seq_serial.next()?;
        let id = AuditionId::new(self.seq_source, next.as_u64()).map_err(rendering)?;
        let input = Midi1Input::from_bytes(bytes).map_err(rendering)?;
        match self.stream.queue_articulated(id, at, input, articulation) {
            Ok(()) => {
                self.seq_serial = next;
                self.pending_outcomes.push(PendingOutcome {
                    id,
                    source: LoopEventSource::Sequencer,
                    key,
                });
                Ok(QueueOutcome::Queued(id))
            }
            Err(LiveInputError::Capacity) => Ok(QueueOutcome::Capacity),
            Err(error) => Err(rendering(error)),
        }
    }

    fn try_queue_seq_release(
        &mut self,
        at: SampleTime,
        key: MidiNote,
        target_onset: AuditionId,
    ) -> Result<QueueOutcome, JobError> {
        let next = self.seq_serial.next()?;
        let id = AuditionId::new(self.seq_source, next.as_u64()).map_err(rendering)?;
        let input = Midi1Input::from_bytes([0x80, key.as_u8(), 0]).map_err(rendering)?;
        match self.stream.queue_release_for(id, at, input, target_onset) {
            Ok(()) => {
                self.seq_serial = next;
                self.pending_outcomes.push(PendingOutcome {
                    id,
                    source: LoopEventSource::Sequencer,
                    key,
                });
                Ok(QueueOutcome::Queued(id))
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
                Ok(QueueOutcome::Queued(id))
            }
            Err(LiveInputError::Capacity) => Ok(QueueOutcome::Capacity),
            Err(error) => Err(rendering(error)),
        }
    }

    fn flush_pending_releases(&mut self, at: SampleTime) -> Result<(), JobError> {
        let mut seq_error = None;
        while let Some(&(key, onset_id)) = self.pending_seq_releases.last() {
            match self.try_queue_seq_release(at, key, onset_id) {
                Ok(QueueOutcome::Queued(_)) => {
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
                Ok(QueueOutcome::Queued(_)) => {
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
            self.pending_seq_releases
                .push((note.mapped_key, note.onset_id));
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
        pass: LoopPassIndex,
        new_intervals: &[CompiledInterval],
        check_adopted_overlay: bool,
    ) -> Result<Vec<RenderDeadlineCheck>, JobError> {
        // When a pass-varying edit lands right after a wrap before `render` rebuilds the
        // new pass, build the baseline from `self.snapshot` at the SAME `pass` so pass-to-pass
        // random/script differences never masquerade as edit-added onsets. If the old snapshot
        // fails to prepare on `pass`, fall back to an empty baseline so repairing edits succeed.
        let same_pass_baseline = if self.pass_varying && self.prepared_pass != pass {
            Some(
                self.build_schedule(&self.snapshot, pass, &BTreeMap::new())
                    .map(|schedule| schedule.intervals)
                    .unwrap_or_default(),
            )
        } else {
            None
        };
        let baseline_intervals = same_pass_baseline.as_deref().unwrap_or(&self.intervals);
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        struct OnsetKey<'a> {
            identity: Option<(NoteOrigin, &'a [synth_project_v2::occurrence::EmissionStep])>,
            mapped_key: MidiNote,
            start_frame: FrameCount,
            velocity: MidiVelocityByte,
            articulation: ArticulationKey,
        }
        // Key by pass-independent logical identity `(origin, path)` so non-pass-varying hot
        // edits on later passes never treat unchanged notes as newly added just because
        // `LogicalNoteOccurrence::transport_pass` advanced across wraps.
        let mut old_onsets: BTreeMap<OnsetKey<'_>, usize> = BTreeMap::new();
        for interval in baseline_intervals {
            if interval.overlay_id.is_some() {
                continue;
            }
            let identity = interval
                .occurrence
                .as_ref()
                .map(|occ| (occ.origin(), occ.path()));
            *old_onsets
                .entry(OnsetKey {
                    identity,
                    mapped_key: interval.mapped_key,
                    start_frame: interval.start_frame,
                    velocity: interval.velocity,
                    articulation: ArticulationKey::from_articulation(interval.articulation),
                })
                .or_insert(0) += 1;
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
            if interval.overlay_id.is_some() {
                continue;
            }
            let identity = interval
                .occurrence
                .as_ref()
                .map(|occ| (occ.origin(), occ.path()));
            let onset_key = OnsetKey {
                identity,
                mapped_key: interval.mapped_key,
                start_frame: interval.start_frame,
                velocity: interval.velocity,
                articulation: ArticulationKey::from_articulation(interval.articulation),
            };
            if let Some(count) = old_onsets.get_mut(&onset_key)
                && *count > 0
            {
                *count -= 1;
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
                self.pending_seq_releases
                    .push((active.mapped_key, active.onset_id));
            }
        }
        self.sounding_seq = retained;
        self.flush_pending_releases(self.stream.clock())
    }

    fn build_schedule_preserving_overlay_continuity(
        &self,
        snapshot: &ProjectSnapshot,
        pass: LoopPassIndex,
        overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
    ) -> Result<CompiledSchedule, JobError> {
        match self.build_schedule(snapshot, pass, overlays) {
            Ok(schedule) => Ok(schedule),
            Err(error) => self.build_overlay_only_schedule(
                overlays,
                PatternPlaybackDiagnostic::PassPreparationFailed {
                    pass,
                    message: error.to_string(),
                },
            ),
        }
    }

    fn build_overlay_only_schedule(
        &self,
        overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
        pass_error: PatternPlaybackDiagnostic,
    ) -> Result<CompiledSchedule, JobError> {
        compile_overlay_only_schedule(
            &self.clock,
            self.range,
            self.transpose,
            &self.tuning,
            overlays,
            pass_error,
        )
    }

    fn build_schedule(
        &self,
        snapshot: &ProjectSnapshot,
        pass: LoopPassIndex,
        overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
    ) -> Result<CompiledSchedule, JobError> {
        compile_schedule(
            &ScheduleContext {
                pattern: self.pattern,
                clock: &self.clock,
                limits: &self.limits,
                range: self.range,
                transpose: self.transpose,
                tuning: &self.tuning,
                sample_rate: self.plan.sample_rate(),
            },
            snapshot,
            pass,
            overlays,
        )
    }
}

fn mint_loop_sources() -> Result<(ConnectionGeneration, ConnectionGeneration), JobError> {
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
    Ok((seq_source, monitor_source))
}

fn next_param_version(current: Option<UpdateVersion>) -> Result<UpdateVersion, JobError> {
    let next = current
        .map_or(0, UpdateVersion::as_u64)
        .checked_add(1)
        .ok_or(JobError::Limit("pattern loop parameter version"))?;
    UpdateVersion::new(next).map_err(rendering)
}

impl PendingPatternReplacement {
    fn try_queue_seq(
        &mut self,
        at: SampleTime,
        bytes: [u8; 3],
        key: MidiNote,
        articulation: NoteArticulation,
    ) -> Result<QueueOutcome, JobError> {
        let next = self.seq_serial.next()?;
        let id = AuditionId::new(self.seq_source, next.as_u64()).map_err(rendering)?;
        let input = Midi1Input::from_bytes(bytes).map_err(rendering)?;
        match self.stream.queue_articulated(id, at, input, articulation) {
            Ok(()) => {
                self.seq_serial = next;
                self.pending_outcomes.push(PendingOutcome {
                    id,
                    source: LoopEventSource::Sequencer,
                    key,
                });
                Ok(QueueOutcome::Queued(id))
            }
            Err(LiveInputError::Capacity) => Ok(QueueOutcome::Capacity),
            Err(error) => Err(rendering(error)),
        }
    }

    fn try_queue_seq_release(
        &mut self,
        at: SampleTime,
        key: MidiNote,
        target_onset: AuditionId,
    ) -> Result<QueueOutcome, JobError> {
        let next = self.seq_serial.next()?;
        let id = AuditionId::new(self.seq_source, next.as_u64()).map_err(rendering)?;
        let input = Midi1Input::from_bytes([0x80, key.as_u8(), 0]).map_err(rendering)?;
        match self.stream.queue_release_for(id, at, input, target_onset) {
            Ok(()) => {
                self.seq_serial = next;
                self.pending_outcomes.push(PendingOutcome {
                    id,
                    source: LoopEventSource::Sequencer,
                    key,
                });
                Ok(QueueOutcome::Queued(id))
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
                Ok(QueueOutcome::Queued(id))
            }
            Err(LiveInputError::Capacity) => Ok(QueueOutcome::Capacity),
            Err(error) => Err(rendering(error)),
        }
    }

    fn monitor_note_on(
        &mut self,
        key: MidiNote,
        velocity: NoteVelocity,
        rate: DeviceSampleRate,
    ) -> MonitorDispatchOutcome {
        let mapped =
            match mapped_key_for_note(key, self.range, self.transpose, &self.tuning, rate, None) {
                Ok(mapped) => mapped,
                Err(diag) => {
                    return MonitorDispatchOutcome::Refused(monitor_refusal_from_diag(diag));
                }
            };
        let Some(vel_byte) = MidiVelocityByte::from_note_velocity(velocity) else {
            return MonitorDispatchOutcome::Refused(MonitorRefusalReason::SilentVelocity);
        };
        let at = self.stream.clock();
        match self.try_queue_monitor(at, [0x90, mapped.as_u8(), vel_byte.as_u8()], mapped) {
            Ok(QueueOutcome::Queued(_)) => {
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

    fn monitor_note_off(
        &mut self,
        key: MidiNote,
        rate: DeviceSampleRate,
    ) -> MonitorDispatchOutcome {
        let mapped =
            match mapped_key_for_note(key, self.range, self.transpose, &self.tuning, rate, None) {
                Ok(mapped) => mapped,
                Err(diag) => {
                    return MonitorDispatchOutcome::Refused(monitor_refusal_from_diag(diag));
                }
            };
        if !self.active_monitor.contains_key(&mapped) {
            return MonitorDispatchOutcome::Refused(MonitorRefusalReason::UnmatchedRelease);
        }
        let at = self.stream.clock();
        match self.try_queue_monitor(at, [0x80, mapped.as_u8(), 0], mapped) {
            Ok(QueueOutcome::Queued(_)) => {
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

    fn flush_pending_releases(&mut self, at: SampleTime) -> Result<(), JobError> {
        let mut seq_error = None;
        while let Some(&(key, onset_id)) = self.pending_seq_releases.last() {
            match self.try_queue_seq_release(at, key, onset_id) {
                Ok(QueueOutcome::Queued(_)) => {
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
                Ok(QueueOutcome::Queued(_)) => {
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
            self.pending_seq_releases
                .push((note.mapped_key, note.onset_id));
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
}

struct ScheduleContext<'a> {
    pattern: PatternId,
    clock: &'a LoopClock,
    limits: &'a NativeLimits,
    range: KeyRange,
    transpose: Semitones,
    tuning: &'a synth_engine_v2::tuning::PreparedTuning,
    sample_rate: SampleRate,
}

fn compile_overlay_only_schedule(
    clock: &LoopClock,
    range: KeyRange,
    transpose: Semitones,
    tuning: &synth_engine_v2::tuning::PreparedTuning,
    overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
    pass_error: PatternPlaybackDiagnostic,
) -> Result<CompiledSchedule, JobError> {
    let mut intervals = Vec::new();
    let mut diagnostics = vec![pass_error];
    let mut tie_order = 0usize;
    append_overlay_intervals_with(
        clock,
        range,
        transpose,
        tuning,
        overlays,
        &mut intervals,
        &mut diagnostics,
        &mut tie_order,
    )?;
    Ok(finalize_schedule_with(clock, intervals, diagnostics))
}

fn compile_schedule(
    ctx: &ScheduleContext<'_>,
    snapshot: &ProjectSnapshot,
    pass: LoopPassIndex,
    overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
) -> Result<CompiledSchedule, JobError> {
    let mut intervals = Vec::new();
    let mut diagnostics = Vec::new();

    let window = ctx.clock.window();
    let mut tie_order = 0usize;

    let request = PatternSourceRequest::new(
        ctx.pattern,
        ctx.clock.anchor(),
        TransportPass::new(pass.as_u64()),
        window.start(),
        window.end(),
        window.end(),
    )
    .map_err(preparation)?;
    let prepared = snapshot
        .prepare_pattern_source(request, ctx.limits.source, ctx.limits.clock)
        .map_err(preparation)?;

    for diag in prepared.diagnostics() {
        diagnostics.push(PatternPlaybackDiagnostic::ScriptDiagnostic(diag.clone()));
    }
    if prepared.script_rejections().get() > 0 {
        diagnostics.push(PatternPlaybackDiagnostic::ScriptRejections {
            count: prepared.script_rejections(),
        });
    }
    for rejection in prepared.stream_rejections() {
        let note = origin_note_id(rejection.occurrence().origin());
        diagnostics.push(PatternPlaybackDiagnostic::NoteStreamRejected {
            note,
            tick: rejection.onset(),
            boundary: rejection.boundary(),
        });
    }

    let mut reported_invalid_articulation: BTreeSet<(Option<NoteId>, ArticulationRejectionReason)> =
        BTreeSet::new();
    for disposition in prepared.dispositions() {
        match disposition {
            NoteIntervalDisposition::Suppressed(suppressed) => {
                let note = origin_note_id(suppressed.shaped_intent().occurrence().origin());
                match suppressed.reason() {
                    NoteIntervalSuppression::ZeroDuration => {
                        diagnostics.push(PatternPlaybackDiagnostic::ZeroDuration { note });
                    }
                    NoteIntervalSuppression::OutsideSelection => {
                        let onset = suppressed.shaped_intent().onset();
                        if let Ok(tick) = u64::try_from(onset.get()) {
                            diagnostics.push(PatternPlaybackDiagnostic::OutsideLoopWindow {
                                note,
                                start: ClipTick::new(tick),
                            });
                        } else {
                            diagnostics.push(PatternPlaybackDiagnostic::NoteStreamRejected {
                                note,
                                tick: onset,
                                boundary: NoteStreamBoundary::Output,
                            });
                        }
                    }
                }
            }
            NoteIntervalDisposition::Interval(interval) => {
                let note = origin_note_id(interval.occurrence().origin());
                let Some(velocity) =
                    MidiVelocityByte::from_note_velocity(interval.velocity().as_velocity())
                else {
                    diagnostics.push(PatternPlaybackDiagnostic::SilentVelocity { note });
                    continue;
                };
                let mapped = match mapped_key_for_note(
                    interval.pitch(),
                    ctx.range,
                    ctx.transpose,
                    ctx.tuning,
                    ctx.clock.rate(),
                    note,
                ) {
                    Ok(mapped) => mapped,
                    Err(diag) => {
                        diagnostics.push(diag);
                        continue;
                    }
                };
                let articulation =
                    match sources::build_note_articulation(interval, None, ctx.transpose) {
                        Ok(articulation) => {
                            if let Err(err) = PreparedVoiceArticulation::prepare(
                                articulation,
                                mapped,
                                Some(ctx.tuning),
                                ctx.sample_rate,
                            ) {
                                let reason =
                                    ArticulationRejectionReason::from_articulation_error(err);
                                if reported_invalid_articulation.insert((note, reason)) {
                                    diagnostics.push(
                                        PatternPlaybackDiagnostic::InvalidArticulation {
                                            note,
                                            reason,
                                        },
                                    );
                                }
                                continue;
                            }
                            articulation
                        }
                        Err(err) => {
                            let reason = ArticulationRejectionReason::from_mapping_error(&err);
                            if reported_invalid_articulation.insert((note, reason)) {
                                diagnostics.push(PatternPlaybackDiagnostic::InvalidArticulation {
                                    note,
                                    reason,
                                });
                            }
                            continue;
                        }
                    };
                let start_u64 = u64::try_from(interval.start().as_local_tick().get())
                    .map_err(|_| preparation("Prepared interval start lies outside u64"))?;
                let end_u64 = u64::try_from(interval.end().as_local_tick().get())
                    .map_err(|_| preparation("Prepared interval end lies outside u64"))?;
                let start_tick = ClipTick::new(start_u64);
                let end_tick = ClipTick::new(end_u64);
                match interval.release() {
                    NoteIntervalRelease::Natural => {}
                    NoteIntervalRelease::ReleaseBoundary => {
                        let authored_end = interval
                            .shaped_intent()
                            .duration()
                            .as_optional_span()
                            .map_or(end_tick, |span| {
                                ClipTick::new(start_u64.saturating_add(span.as_u64()))
                            });
                        diagnostics.push(PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd {
                            note,
                            authored_end,
                            playback_end: end_tick,
                        });
                    }
                    NoteIntervalRelease::UntilBoundary => {
                        diagnostics.push(PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd {
                            note,
                            end: end_tick,
                        });
                    }
                }
                let start_frame = ctx.clock.tick_to_frame(start_tick)?;
                let end_frame = ctx.clock.tick_to_frame(end_tick)?;
                if end_frame <= start_frame {
                    diagnostics.push(PatternPlaybackDiagnostic::CollapsedToZeroFrames {
                        note,
                        start: start_tick,
                        end: end_tick,
                    });
                    continue;
                }
                intervals.push(CompiledInterval {
                    occurrence: Some(interval.occurrence().clone()),
                    overlay_id: None,
                    mapped_key: mapped,
                    start_frame,
                    end_frame,
                    velocity,
                    articulation,
                    tie_order,
                });
                tie_order += 1;
            }
        }
    }

    append_overlay_intervals_with(
        ctx.clock,
        ctx.range,
        ctx.transpose,
        ctx.tuning,
        overlays,
        &mut intervals,
        &mut diagnostics,
        &mut tie_order,
    )?;
    Ok(finalize_schedule_with(ctx.clock, intervals, diagnostics))
}

#[allow(clippy::too_many_arguments)]
fn append_overlay_intervals_with(
    clock: &LoopClock,
    range: KeyRange,
    transpose: Semitones,
    tuning: &synth_engine_v2::tuning::PreparedTuning,
    overlays: &BTreeMap<OverlayTakeId, Vec<OverlayNote>>,
    intervals: &mut Vec<CompiledInterval>,
    diagnostics: &mut Vec<PatternPlaybackDiagnostic>,
    tie_order: &mut usize,
) -> Result<(), JobError> {
    let window = clock.window();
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
            let mapped =
                match mapped_key_for_note(note.pitch, range, transpose, tuning, clock.rate(), None)
                {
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
            let start_frame = clock.tick_to_frame(note.start)?;
            let end_frame = clock.tick_to_frame(clamped_end)?;
            if end_frame <= start_frame {
                diagnostics.push(PatternPlaybackDiagnostic::CollapsedToZeroFrames {
                    note: None,
                    start: note.start,
                    end: clamped_end,
                });
                continue;
            }
            intervals.push(CompiledInterval {
                occurrence: None,
                overlay_id: Some(overlay_id),
                mapped_key: mapped,
                start_frame,
                end_frame,
                velocity,
                articulation: NoteArticulation::NONE,
                tie_order: *tie_order,
            });
            *tie_order += 1;
        }
    }
    Ok(())
}

fn finalize_schedule_with(
    clock: &LoopClock,
    intervals: Vec<CompiledInterval>,
    mut diagnostics: Vec<PatternPlaybackDiagnostic>,
) -> CompiledSchedule {
    let loop_len = clock.loop_frames();
    let mut edges = Vec::new();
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
            articulation: interval.articulation,
            tie_order: interval.tie_order,
        });
        edges.push(ScheduledEdge {
            frame: interval.end_frame,
            is_note_on: false,
            mapped_key: interval.mapped_key,
            start_frame: interval.start_frame,
            end_frame: interval.end_frame,
            velocity: interval.velocity,
            articulation: NoteArticulation::NONE,
            tie_order: interval.tie_order,
        });
    }
    edges.sort_by_key(|edge| {
        let rank = if edge.is_note_on && edge.articulation.legato {
            0u8
        } else if !edge.is_note_on {
            1u8
        } else {
            2u8
        };
        (edge.frame, rank, edge.mapped_key, edge.tie_order)
    });
    CompiledSchedule {
        intervals,
        edges,
        diagnostics,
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
        if (!self.pending_outcomes.is_empty() || self.pending_replacement.is_some())
            && let Err(error) = self.cancel_pending()
        {
            eprintln!("Pattern loop cancellation failed: {error}");
        }
    }
}
