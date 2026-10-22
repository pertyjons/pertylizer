//! Optional original-PCM capture and host monitoring, separate from synth taps.
use super::*;
#[path = "../../pcm.rs"]
mod transport;
use std::sync::atomic::AtomicU8;
use synth_core::audio::DeviceSampleRate;
use synth_engine_v2::{
    host::{
        OutputFormat,
        audio_input::{AudioInputConfig, InputFrame, MonitorCounters},
        input::{InputRate, InputTick, InputTickSpan, SimulatedInputClock},
    },
    quantities::{ChannelLayout, EventCount, PreparedBytes},
    time::issue_epoch,
};
pub use transport::{
    InputReport as MixedPcmInputReport, PcmError as MixedPcmError, PcmTake as MixedPcmTake,
};
use transport::{InputReport, PcmError, PcmTake};

pub(super) const BYTES: PreparedBytes = PreparedBytes::measured(16 * 1024 * 1024);
const MAXIMUM: usize = super::super::app::MAX_CALLBACK_FRAMES;
const LIVE: u8 = 0;
const STOPPED: u8 = 1;
const DESTROYED: u8 = 2;
const GAIN: synth_core::Gain = synth_core::Gain::new(0.1);

/// One finite source take. No engine-time or latency compensation is inferred.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct MixedPcmConfig {
    rate: DeviceSampleRate,
    layout: ChannelLayout,
    frames: FrameCount,
}
impl MixedPcmConfig {
    #[cfg(target_os = "linux")]
    pub(crate) const fn native_format(self) -> (DeviceSampleRate, ChannelLayout) {
        (self.rate, self.layout)
    }
    pub fn new(
        rate: DeviceSampleRate,
        layout: ChannelLayout,
        frames: FrameCount,
    ) -> Result<Self, PcmError> {
        if ![44_100, 48_000, 96_000, 192_000].contains(&rate.as_u32())
            || frames == FrameCount::ZERO
            || frames.as_u64() > u64::from(rate.as_u32())
        {
            return Err(PcmError::Configuration);
        }
        Ok(Self {
            rate,
            layout,
            frames,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedPcmStop {
    Finished,
    DeviceLost,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedPcmInterruption {
    CaptureGap,
    SourceFault,
    SessionEnded,
    DeviceLost,
    SourceDestroyed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedPcmStatus {
    Capturing,
    AwaitingSource,
    Complete,
    Interrupted(MixedPcmInterruption),
}

struct Runtime {
    close: AtomicBool,
    failed: AtomicBool,
    host_fault: Arc<AtomicBool>,
    ended: AtomicBool,
    dropped: AtomicU64,
    silent: AtomicU64,
    buffered: AtomicU64,
}
impl Runtime {
    fn stopping(&self) -> bool {
        self.close.load(Ordering::Acquire) || self.host_fault.load(Ordering::Acquire)
    }
}
// Input, control and an optional cold native lease hold this Arc. A marker authorizes reading
// the report, never freeing roots: control must additionally win try_unwrap.
struct SourceLife {
    runtime: Arc<Runtime>,
    state: AtomicU8,
    stop_interrupted: AtomicBool,
    stop_requested: AtomicBool,
    next: AtomicU64,
    has_gap: AtomicBool,
    gap: AtomicU64,
    monitor_dropped: AtomicU64,
    lost: AtomicBool,
}
impl SourceLife {
    fn publish(&self, report: InputReport, state: u8) {
        self.next.store(report.next.as_u64(), Ordering::Relaxed);
        self.has_gap.store(report.gap.is_some(), Ordering::Relaxed);
        self.gap
            .store(report.gap.map_or(0, InputFrame::as_u64), Ordering::Relaxed);
        self.monitor_dropped
            .store(report.monitor_dropped.as_u64(), Ordering::Relaxed);
        self.lost.store(report.lost, Ordering::Relaxed);
        self.runtime.ended.store(true, Ordering::Release);
        self.state.store(state, Ordering::Release);
    }
    fn report(&self) -> InputReport {
        InputReport {
            next: InputFrame::new(self.next.load(Ordering::Relaxed)),
            gap: self
                .has_gap
                .load(Ordering::Relaxed)
                .then(|| InputFrame::new(self.gap.load(Ordering::Relaxed))),
            monitor_dropped: FrameCount::new(self.monitor_dropped.load(Ordering::Relaxed)),
            lost: self.lost.load(Ordering::Relaxed),
        }
    }
}
#[must_use]
pub struct MixedPcmInput {
    inner: Option<transport::PcmInput>,
    life: Arc<SourceLife>,
}
#[must_use]
pub struct StoppedMixedPcmInput {
    input: MixedPcmInput,
}
/// Retained by the cold native owner until its callback has been fenced.
#[must_use]
#[cfg(target_os = "linux")]
pub(crate) struct MixedPcmLease {
    life: Arc<SourceLife>,
    _storage: transport::PcmStorageLease,
}
#[cfg(target_os = "linux")]
impl MixedPcmLease {
    pub(crate) fn stopping(&self) -> bool {
        self.life.runtime.stopping() || self.life.runtime.ended.load(Ordering::Acquire)
    }
}
impl MixedPcmInput {
    #[cfg(target_os = "linux")]
    pub(crate) fn mark_native_fault(&self) {
        self.life.runtime.failed.store(true, Ordering::Release);
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn session_stopping(&self) -> bool {
        self.life.runtime.stopping()
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn process_i16(
        &mut self,
        samples: &[i16],
        stamp: Option<cpal::InputStreamTimestamp>,
    ) -> Result<InputReport, PcmError> {
        if self.life.runtime.stopping() || self.life.runtime.failed.load(Ordering::Acquire) {
            return Err(PcmError::Closed);
        }
        let input = self.inner.as_mut().ok_or(PcmError::Closed)?;
        if !samples.is_empty()
            && let Err(error) = input.process_i16(samples, stamp)
        {
            self.life.runtime.failed.store(true, Ordering::Release);
            return Err(error);
        }
        Ok(input.report())
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn process_i24(
        &mut self,
        samples: &[cpal::I24],
        stamp: Option<cpal::InputStreamTimestamp>,
    ) -> Result<InputReport, PcmError> {
        if self.life.runtime.stopping() || self.life.runtime.failed.load(Ordering::Acquire) {
            return Err(PcmError::Closed);
        }
        let input = self.inner.as_mut().ok_or(PcmError::Closed)?;
        if !samples.is_empty()
            && let Err(error) = input.process_i24(samples, stamp)
        {
            self.life.runtime.failed.store(true, Ordering::Release);
            return Err(error);
        }
        Ok(input.report())
    }
    /// The host owns timestamp provenance. Raw backend metadata is never mapped here.
    pub fn process(
        &mut self,
        samples: &[f32],
        stamp: Option<cpal::InputStreamTimestamp>,
    ) -> Result<InputReport, PcmError> {
        if self.life.runtime.stopping() || self.life.runtime.failed.load(Ordering::Acquire) {
            return Err(PcmError::Closed);
        }
        let input = self.inner.as_mut().ok_or(PcmError::Closed)?;
        if samples.is_empty() {
            return Ok(input.report());
        }
        if let Err(error) = input.process(samples, stamp) {
            self.life.runtime.failed.store(true, Ordering::Release);
            return Err(error);
        }
        Ok(input.report())
    }
    /// Consume after the host has quiesced its input callback. This is not a native fence.
    /// Dropping the token instead retains the take as explicitly source-destroyed.
    pub fn stop(mut self, reason: MixedPcmStop) -> StoppedMixedPcmInput {
        self.life
            .stop_interrupted
            .store(self.life.runtime.stopping(), Ordering::Relaxed);
        if let Some(input) = &mut self.inner {
            // The terminal report remains in the unique producer until control takes it.
            let _terminal_report = input.stop(reason == MixedPcmStop::DeviceLost);
        }
        self.life.stop_requested.store(true, Ordering::Release);
        StoppedMixedPcmInput { input: self }
    }
}
impl Drop for MixedPcmInput {
    fn drop(&mut self) {
        if let Some(mut input) = self.inner.take() {
            let report = input.stop(false);
            drop(input);
            self.life.publish(report, DESTROYED);
        }
    }
}
#[must_use]
pub struct MixedPcmCapture {
    worker: Option<transport::PcmWorker>,
    source: Option<Arc<SourceLife>>,
    runtime: Arc<Runtime>,
    take: Option<PcmTake>,
    interruption: Option<MixedPcmInterruption>,
    prepared_bytes: PreparedBytes,
}
impl MixedPcmCapture {
    #[cfg(target_os = "linux")]
    pub(crate) fn native_lease(
        &mut self,
        input: &MixedPcmInput,
        overhead: PreparedBytes,
    ) -> Result<MixedPcmLease, PcmError> {
        let life = self.source.as_ref().ok_or(PcmError::Closed)?;
        if !Arc::ptr_eq(life, &input.life) {
            return Err(PcmError::Configuration);
        }
        let charge = self
            .prepared_bytes
            .get()
            .checked_add(overhead.get())
            .ok_or(PcmError::Bytes)?;
        if charge > BYTES.get() {
            return Err(PcmError::Bytes);
        }
        let worker = self.worker.as_ref().ok_or(PcmError::Closed)?;
        let lease = MixedPcmLease {
            life: Arc::clone(life),
            _storage: worker.storage_lease(),
        };
        self.prepared_bytes = PreparedBytes::measured(charge);
        Ok(lease)
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn native_limit_reached(&mut self, lease: &MixedPcmLease) -> bool {
        if !self
            .source
            .as_ref()
            .is_some_and(|source| Arc::ptr_eq(source, &lease.life))
        {
            return false;
        }
        if let Some(worker) = &mut self.worker {
            worker.drain();
            return worker.reached_limit();
        }
        true
    }
    pub const fn take(&self) -> Option<&PcmTake> {
        self.take.as_ref()
    }
    pub const fn bytes_reserved(&self) -> PreparedBytes {
        BYTES
    }
    pub const fn prepared_bytes(&self) -> PreparedBytes {
        self.prepared_bytes
    }
    pub fn status(&self) -> MixedPcmStatus {
        if self.take.is_some() {
            return self
                .interruption
                .map_or(MixedPcmStatus::Complete, MixedPcmStatus::Interrupted);
        }
        if self.runtime.stopping()
            || self.runtime.failed.load(Ordering::Acquire)
            || self.source.as_ref().is_some_and(|source| {
                source.stop_requested.load(Ordering::Acquire)
                    || source.state.load(Ordering::Acquire) != LIVE
            })
        {
            MixedPcmStatus::AwaitingSource
        } else {
            MixedPcmStatus::Capturing
        }
    }
    /// Counts are sampled diagnostics, not a calibrated latency bound or all-ring high water.
    pub fn monitor_counters(&self) -> MonitorCounters {
        MonitorCounters {
            dropped: FrameCount::new(self.runtime.dropped.load(Ordering::Relaxed)),
            silent: FrameCount::new(self.runtime.silent.load(Ordering::Relaxed)),
        }
    }
    pub fn buffered_monitor_frames(&self) -> FrameCount {
        FrameCount::new(self.runtime.buffered.load(Ordering::Relaxed))
    }
    pub fn first_gap(&self) -> Option<InputFrame> {
        self.take
            .as_ref()
            .and_then(|take| take.report.gap)
            .or_else(|| {
                self.worker
                    .as_ref()
                    .and_then(transport::PcmWorker::first_gap)
            })
    }
    pub(crate) fn can_dispose(&self) -> bool {
        self.worker.is_none()
    }
    pub(super) fn request_close(&self) {
        self.runtime.close.store(true, Ordering::Release);
    }
    pub(super) fn matches(&self, token: &StoppedMixedPcmInput) -> bool {
        self.source
            .as_ref()
            .is_some_and(|source| Arc::ptr_eq(source, &token.input.life))
    }
    pub(super) fn complete(
        &mut self,
        token: StoppedMixedPcmInput,
    ) -> Result<(), StoppedMixedPcmInput> {
        if !self.matches(&token) {
            return Err(token);
        }
        let StoppedMixedPcmInput { mut input } = token;
        let report = input
            .inner
            .as_ref()
            .map_or_else(|| input.life.report(), transport::PcmInput::report);
        drop(input.inner.take());
        input.life.publish(report, STOPPED);
        drop(input);
        self.poll();
        Ok(())
    }
    pub(super) fn poll(&mut self) {
        if let Some(worker) = &mut self.worker {
            worker.drain();
        }
        let Some(source) = &self.source else {
            return;
        };
        if source.state.load(Ordering::Acquire) == LIVE {
            return;
        }
        let Some(source) = self.source.take() else {
            return;
        };
        let source = match Arc::try_unwrap(source) {
            Ok(source) => source,
            Err(source) => {
                self.source = Some(source);
                return;
            }
        };
        let report = source.report();
        self.interruption = if source.state.load(Ordering::Relaxed) == DESTROYED {
            Some(MixedPcmInterruption::SourceDestroyed)
        } else if report.lost {
            Some(MixedPcmInterruption::DeviceLost)
        } else if self.runtime.failed.load(Ordering::Acquire) {
            Some(MixedPcmInterruption::SourceFault)
        } else if source.stop_interrupted.load(Ordering::Relaxed) {
            Some(MixedPcmInterruption::SessionEnded)
        } else {
            None
        };
        if let Some(worker) = self.worker.take() {
            let take = worker.finish(report);
            if self.interruption.is_none() && take.report.gap.is_some() {
                self.interruption = Some(MixedPcmInterruption::CaptureGap);
            }
            self.take = Some(take);
        }
    }
}

pub(super) struct PcmAudio {
    monitor: transport::PcmOutput,
    runtime: Arc<Runtime>,
    scratch: Box<[f32]>,
    layout: ChannelLayout,
    #[cfg(test)]
    fail_next_preflight: bool,
}
impl PcmAudio {
    #[cfg(test)]
    pub(super) fn fail_preflight_for_test(&mut self) {
        self.fail_next_preflight = true;
    }
    pub(super) fn request_close(&self) {
        self.runtime.close.store(true, Ordering::Release);
    }
    /// All fallible monitor work precedes the plan's clock, taps and edit receipts.
    pub(super) fn prepare_callback(
        &mut self,
        frames: usize,
        layout: ChannelLayout,
    ) -> Result<(), PcmError> {
        #[cfg(test)]
        if self.fail_next_preflight {
            self.fail_next_preflight = false;
            return Err(PcmError::Configuration);
        }
        if layout != self.layout || frames > MAXIMUM {
            return Err(PcmError::Configuration);
        }
        if frames == 0 {
            return Ok(());
        }
        let samples = frames
            .checked_mul(layout.channels())
            .ok_or(PcmError::Configuration)?;
        let scratch = self
            .scratch
            .get_mut(..samples)
            .ok_or(PcmError::Configuration)?;
        scratch.fill(0.0);
        if !self.runtime.stopping()
            && !self.runtime.failed.load(Ordering::Acquire)
            && !self.runtime.ended.load(Ordering::Acquire)
        {
            let block =
                AudioBlockMut::new(scratch, frames, layout).map_err(|_| PcmError::Configuration)?;
            self.monitor.render(block)?;
        }
        let counts = self.monitor.counters();
        self.runtime
            .dropped
            .store(counts.dropped.as_u64(), Ordering::Relaxed);
        self.runtime
            .silent
            .store(counts.silent.as_u64(), Ordering::Relaxed);
        self.runtime
            .buffered
            .store(self.monitor.buffered().as_u64(), Ordering::Relaxed);
        Ok(())
    }
    /// Total for admitted finite plan samples: saturate only at finite f32 range,
    /// not full scale. Zero wet samples preserve the dry sample's bits.
    pub(super) fn mix(&self, output: &mut AudioBlockMut<'_>) {
        for (dry, wet) in output.samples_mut().iter_mut().zip(self.scratch.iter()) {
            if *wet != 0.0 {
                let value = (f64::from(*dry) + f64::from(*wet) * f64::from(GAIN.as_f32()))
                    .clamp(-f64::from(f32::MAX), f64::from(f32::MAX));
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "the finite sum is clamped to the finite f32 range"
                )]
                {
                    *dry = value as f32;
                }
            }
        }
    }
}

pub(super) fn prepare(
    config: MixedPcmConfig,
    profile: &HostProfile,
    host_fault: Arc<AtomicBool>,
) -> Result<(MixedPcmInput, PcmAudio, MixedPcmCapture), PcmError> {
    if config.layout != profile.capabilities().channel_layout() {
        return Err(PcmError::Configuration);
    }
    let format = OutputFormat {
        rate: profile.capabilities().sample_rate(),
        layout: config.layout,
    };
    let input_format = OutputFormat {
        rate: synth_engine_v2::quantities::SampleRate::new(config.rate.as_f32())
            .map_err(|_| PcmError::Configuration)?,
        layout: config.layout,
    };
    // Cold, checked integer arithmetic covers maximum output consumption, the
    // existing +/-0.1% feedback correction and interpolation history. Source
    // callback admission remains MAXIMUM independently of this transfer window.
    let (window, target, capacity) = monitor_extents(config.rate, format.rate)?;
    let transport_config = AudioInputConfig {
        input: input_format,
        output: format,
        clock: SimulatedInputClock::new(
            issue_epoch().map_err(|_| PcmError::Configuration)?,
            SampleTime::ZERO,
            InputTick::new(0),
            InputRate::new(FrameCount::new(1), InputTickSpan::new(1))
                .map_err(|_| PcmError::Configuration)?,
            InputTickSpan::new(0),
        ),
        first: InputFrame::new(0),
        chunk_frames: FrameCount::new(MAXIMUM as u64),
        chunk_cells: EventCount::measured(1),
        take_frames: config.frames,
        monitor_frames: capacity,
        target_frames: target,
        bytes: BYTES,
    };
    let queue = FrameCount::new(8192);
    let (input, monitor, worker, bytes) = if input_format.rate == format.rate {
        transport::prepare(transport_config, queue)?
    } else {
        let retained = FrameCount::new(
            window
                .as_u64()
                .checked_mul(2)
                .ok_or(PcmError::Bytes)?
                .max(queue.as_u64()),
        );
        transport::prepare_with_monitor_window(transport_config, queue, window, retained)?
    };
    let samples = MAXIMUM * config.layout.channels();
    let charge = bytes
        .get()
        .checked_add(
            u64::try_from(
                samples * size_of::<f32>()
                    + size_of::<Runtime>()
                    + size_of::<SourceLife>()
                    + size_of::<MixedPcmInput>()
                    + size_of::<PcmAudio>()
                    + size_of::<MixedPcmCapture>()
                    + 1024,
            )
            .map_err(|_| PcmError::Bytes)?,
        )
        .ok_or(PcmError::Bytes)?;
    if charge > BYTES.get() {
        return Err(PcmError::Bytes);
    }
    let runtime = Arc::new(Runtime {
        close: AtomicBool::new(false),
        failed: AtomicBool::new(false),
        host_fault,
        ended: AtomicBool::new(false),
        dropped: AtomicU64::new(0),
        silent: AtomicU64::new(0),
        buffered: AtomicU64::new(0),
    });
    let life = Arc::new(SourceLife {
        runtime: Arc::clone(&runtime),
        state: AtomicU8::new(LIVE),
        stop_interrupted: AtomicBool::new(false),
        stop_requested: AtomicBool::new(false),
        next: AtomicU64::new(0),
        has_gap: AtomicBool::new(false),
        gap: AtomicU64::new(0),
        monitor_dropped: AtomicU64::new(0),
        lost: AtomicBool::new(false),
    });
    Ok((
        MixedPcmInput {
            inner: Some(input),
            life: Arc::clone(&life),
        },
        PcmAudio {
            monitor,
            runtime: Arc::clone(&runtime),
            scratch: vec![0.0; samples].into_boxed_slice(),
            layout: config.layout,
            #[cfg(test)]
            fail_next_preflight: false,
        },
        MixedPcmCapture {
            worker: Some(worker),
            source: Some(life),
            runtime,
            take: None,
            interruption: None,
            prepared_bytes: PreparedBytes::measured(charge),
        },
    ))
}

fn monitor_extents(
    input: DeviceSampleRate,
    output: synth_engine_v2::quantities::SampleRate,
) -> Result<(FrameCount, FrameCount, FrameCount), PcmError> {
    let output_hz = [44_100_u32, 48_000, 96_000, 192_000]
        .into_iter()
        .find(|hz| DeviceSampleRate::new(*hz).as_f32() == output.as_f32())
        .ok_or(PcmError::Configuration)?;
    let maximum = u64::try_from(MAXIMUM).map_err(|_| PcmError::Bytes)?;
    let window = if input.as_u32() > output_hz {
        maximum
            .checked_mul(u64::from(input.as_u32()))
            .and_then(|n| n.checked_mul(1001))
            .and_then(|n| n.div_ceil(u64::from(output_hz) * 1000).checked_add(16))
            .ok_or(PcmError::Bytes)?
    } else {
        maximum
    };
    let target = if input.as_u32() > output_hz {
        window.checked_mul(2).ok_or(PcmError::Bytes)?
    } else {
        maximum
    };
    // A full transfer may overshoot priming. Also reserve one further transfer
    // and one source callback for independent input/output phase offsets.
    let capacity = target
        .checked_add(window.checked_mul(2).ok_or(PcmError::Bytes)?)
        .and_then(|n| n.checked_add(maximum))
        .and_then(|n| n.checked_add(16))
        .ok_or(PcmError::Bytes)?
        .max(32768);
    Ok((
        FrameCount::new(window),
        FrameCount::new(target),
        FrameCount::new(capacity),
    ))
}

#[cfg(test)]
mod tests;
