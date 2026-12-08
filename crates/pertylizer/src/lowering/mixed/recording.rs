//! Cold-owned raw software performances. No project target or musical projection is inferred.
use super::*;
use synth_engine_v2::{
    profile::{CaptureLimits, CaptureLimitsInput, RecordingLimits},
    quantities::{
        CapturePassCount, CaptureResultCount, CaptureSourceCount, PreparedBytes,
        ProjectionTickCount, TrackedInputNoteCount,
    },
    recording::notes::{
        AuditionTrace, CaptureDisposition, CaptureInputOrigin, CaptureStopReason, NoteArmContext,
        NoteCaptureError, NoteCaptureResult, SimulatedNoteRecorder, SoftwareSoundOutcome,
    },
    recording::{CaptureWindow, TakeReservation},
    time::StreamEpoch,
};

use super::admission::{RAW_HELD, RAW_TRACKED, RECORDING_BYTES};

/// Owns every retained raw take, including after sound and source publication have retired.
/// The recording epoch is independent of a later sound reset; a new application owner
/// always creates a fresh recorder and new source generations.
#[must_use]
pub struct MixedRecording {
    recorder: SimulatedNoteRecorder,
    epoch: StreamEpoch,
    sources: [ConnectionGeneration; 2],
    instrument: InstrumentId,
    sample_rate: synth_engine_v2::quantities::SampleRate,
    pending_start: Option<(TakeReservation, SampleTime)>,
    current: Option<TakeReservation>,
    end: Option<SampleTime>,
    selected: bool,
    interrupted: bool,
}

impl MixedRecording {
    pub(super) fn prepare(
        epoch: StreamEpoch,
        connections: &SoftwareInputPair,
        instrument: InstrumentId,
        sample_rate: synth_engine_v2::quantities::SampleRate,
    ) -> Result<Self, MixedPlaybackError> {
        // Two 16-key physical ledgers plus the take's 64 protected held slots fit
        // the 256-slot raw tracker. Renderer voice capacity never sizes raw capture.
        let limits = RecordingLimits::new(
            HeldNoteCount::limit(RAW_HELD).map_err(preparation)?,
            EventCount::limit(4096).map_err(preparation)?,
        )
        .map_err(preparation)?
        .with_capture(
            CaptureLimits::new(CaptureLimitsInput {
                max_tracked_input_notes: TrackedInputNoteCount::limit(RAW_TRACKED)
                    .map_err(preparation)?,
                max_capture_sources: CaptureSourceCount::limit(2).map_err(preparation)?,
                max_capture_passes: CapturePassCount::limit(1).map_err(preparation)?,
                max_pending_capture_results: CaptureResultCount::limit(2).map_err(preparation)?,
                max_capture_bytes: RECORDING_BYTES,
                max_audio_capture_frames: FrameCount::new(1),
                max_projection_ticks: ProjectionTickCount::limit(1).map_err(preparation)?,
                capture_lateness_allowance: FrameCount::ZERO,
            })
            .map_err(preparation)?,
        )
        .map_err(preparation)?;
        let recorder =
            SimulatedNoteRecorder::prepare_software(epoch, limits, connections, sample_rate)
                .map_err(preparation)?;
        Ok(Self {
            recorder,
            epoch,
            sources: [
                connections.sources().first(),
                connections.sources().second(),
            ],
            instrument,
            sample_rate,
            pending_start: None,
            current: None,
            end: None,
            selected: false,
            interrupted: false,
        })
    }

    pub const fn is_recording(&self) -> bool {
        self.selected
    }

    pub const fn session(&self) -> synth_engine_v2::recording::notes::CaptureSessionId {
        self.recorder.session()
    }
    pub(in crate::lowering) fn has_takes(&self) -> bool {
        self.current.is_some()
    }
    pub fn retained_results(&self) -> impl Iterator<Item = TakeReservation> + '_ {
        self.recorder.retained_results()
    }

    pub fn result(
        &self,
        ticket: TakeReservation,
    ) -> Result<NoteCaptureResult<'_>, NoteCaptureError> {
        self.recorder.result(ticket)
    }

    pub fn bytes_reserved(&self) -> PreparedBytes {
        self.recorder.bytes_reserved()
    }

    pub(super) fn begin(
        &mut self,
        at: SampleTime,
        duration: FrameCount,
    ) -> Result<(), MixedPlaybackError> {
        if self.interrupted || self.recorder.is_active() {
            return Err(preparation("recording is active, settling, or interrupted"));
        }
        // Existing publications at `at` belong before this arm. No artificial
        // future source fence is issued until the actual callback observation reaches it.
        let start = at.checked_add(FrameCount::new(1)).map_err(preparation)?;
        let end = start.checked_add(duration).map_err(preparation)?;
        let context = NoteArmContext::software_performance(
            synth_engine_v2::recording::notes::SessionInstrumentId::new(self.instrument.as_u64()),
            CaptureWindow::new(self.epoch, start, end).map_err(preparation)?,
            self.sample_rate,
        )
        .map_err(preparation)?;
        let ticket = self
            .recorder
            .arm(context, &self.sources)
            .map_err(preparation)?;
        self.pending_start = Some((ticket, start));
        self.current = Some(ticket);
        self.end = Some(end);
        self.selected = true;
        Ok(())
    }

    fn fence(&mut self, at: SampleTime) -> Result<(), MixedPlaybackError> {
        for source in self.sources {
            let through = self.recorder.source_sequence(source).map_err(preparation)?;
            self.recorder
                .fence(source, self.epoch, at, through)
                .map_err(preparation)?;
        }
        Ok(())
    }

    pub(super) fn service(&mut self, at: SampleTime) -> Result<(), MixedPlaybackError> {
        if self.interrupted {
            return Ok(());
        }
        if let Some((ticket, start)) = self.pending_start
            && at >= start
        {
            self.fence(start)?;
            self.recorder.start(ticket).map_err(preparation)?;
            self.pending_start = None;
        }
        self.fence(at)?;
        if self.end.is_some_and(|end| at >= end) || !self.recorder.is_active() {
            self.selected = false;
        }
        Ok(())
    }

    pub(super) fn stop(&mut self, at: SampleTime) -> Result<(), MixedPlaybackError> {
        if self.interrupted {
            return Ok(());
        }
        self.service(at)?;
        if let Some(ticket) = self.current
            && self.recorder.is_active()
        {
            self.recorder
                .stop(ticket, at, CaptureStopReason::Disarm)
                .map_err(preparation)?;
            self.pending_start = None;
            self.fence(at)?;
        }
        self.selected = false;
        Ok(())
    }

    /// This admission precedes voice allocation and every mixed staging/refusal.
    pub(super) fn publish(
        &mut self,
        packet: MixedSourcePacketId,
        at: SampleTime,
        input: Midi1Input,
        origin: CaptureInputOrigin,
    ) -> Result<(), MixedPlaybackError> {
        if self.interrupted {
            // Only a classified late interruption or joined shutdown enters this state.
            return Ok(());
        }
        self.service(at)?;
        let stamp = self
            .recorder
            .software_stamp(at, origin)
            .map_err(preparation)?;
        let receipt = self
            .recorder
            .publish(
                packet.connection(),
                stamp,
                input,
                AuditionTrace::SoftwarePending(packet),
            )
            .map_err(preparation)?;
        match receipt.capture {
            CaptureDisposition::Late => {
                // The actual recorder result is the classification, not an inferred cause.
                self.recorder
                    .interrupt_software(CaptureStopReason::LateInput)
                    .map_err(preparation)?;
                self.pending_start = None;
                self.selected = false;
                self.interrupted = true;
            }
            CaptureDisposition::Stopped(reason) => {
                return Err(preparation(format!(
                    "terminal raw capture stop: {reason:?}"
                )));
            }
            CaptureDisposition::NotRecording
            | CaptureDisposition::OutsideInterval
            | CaptureDisposition::Recorded => {}
        }
        Ok(())
    }

    pub(super) fn resolve(
        &mut self,
        packet: MixedSourcePacketId,
        outcome: SoftwareSoundOutcome,
    ) -> Result<(), MixedPlaybackError> {
        let _resolved_count = self
            .recorder
            .resolve_software_audition(packet, outcome)
            .map_err(preparation)?;
        Ok(())
    }

    pub(super) fn close(&mut self, reason: CaptureStopReason) -> Result<(), MixedPlaybackError> {
        self.recorder.close_software(reason).map_err(preparation)?;
        self.pending_start = None;
        self.selected = false;
        self.interrupted = true;
        Ok(())
    }
}
