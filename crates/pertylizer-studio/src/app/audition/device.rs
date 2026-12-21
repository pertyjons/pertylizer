//! Cold ALSA stream owner. CPAL 0.18.2 joins its ALSA worker in Stream::drop.
use super::output::{Frame, Gate, Generation};
use cpal::{
    SampleFormat, SupportedStreamConfigRange,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Observer, Producer, Split},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::{quantities::EventCount, time::FrameCount};
use synth_project_v2::authoring::jobs::{JobError, JobStage};

const BLOCK_FRAMES: FrameCount = FrameCount::new(256);
pub(super) const BLOCK: usize = match BLOCK_FRAMES.as_usize() {
    Some(size) => size,
    None => 0,
};
const CAPACITY: FrameCount = FrameCount::new(8192);
const REQUESTED_PERIOD: FrameCount = FrameCount::new(256);
const MAX_PERIOD: FrameCount = FrameCount::new(2048);
const MIN_AHEAD: FrameCount = FrameCount::new(768);
const FAULTS: EventCount = EventCount::measured(256);
const HEALTHY_STEP_DOWN_BLOCKS: u32 = 64;
const MAX_AHEAD_PERIODS: u64 = 8;
const _: () = {
    assert!(BLOCK_FRAMES.as_u64().is_multiple_of(64));
    assert!(CAPACITY.as_u64() >= 3 * MAX_PERIOD.as_u64() + BLOCK_FRAMES.as_u64());
    assert!(CAPACITY.as_u64() >= MIN_AHEAD.as_u64() + BLOCK_FRAMES.as_u64());
};
pub(super) const WORKER_FAILED: &str = "Preview worker failed. The voice was discarded.";
const DISABLED: &str =
    "Audio disabled after unconfirmed shutdown or fault queue overflow. Restart Studio.";
static QUARANTINED: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

pub(super) fn shutdown_warning() -> Option<&'static str> {
    QUARANTINED.load(Ordering::Acquire).then_some(DISABLED)
}

fn error(reason: impl std::fmt::Display) -> JobError {
    JobError::Preparation(format!("Audio output: {reason}"))
}

fn playback_error(reason: impl std::fmt::Display) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: format!("Audio output: {reason}"),
    }
}

fn preload(period: FrameCount) -> Result<FrameCount, JobError> {
    if period == FrameCount::ZERO || period > MAX_PERIOD {
        return Err(error(format!(
            "Unsupported period of {} frames",
            period.as_u64()
        )));
    }
    Ok(period
        .checked_add(period)
        .and_then(|two| two.checked_add(period))
        .ok_or(JobError::Limit("audio render ahead"))?
        .max(MIN_AHEAD))
}

/// Adaptive render-ahead controller separating fast startup preload from steady-state
/// headroom. Bounded strictly within `[startup_target, max_target]` where
/// `max_target <= CAPACITY - BLOCK_FRAMES` so a single published block never overflows.
#[derive(Debug, Clone, Copy)]
pub(super) struct RenderAheadPolicy {
    period: FrameCount,
    startup_target: FrameCount,
    steady_target: FrameCount,
    max_target: FrameCount,
    low_water_events: EventCount,
    healthy_streak: u32,
    last_missing: FrameCount,
}

impl RenderAheadPolicy {
    fn for_period(period: FrameCount) -> Result<Self, JobError> {
        let startup_target = preload(period)?;
        let cap = FrameCount::new(CAPACITY.as_u64().saturating_sub(BLOCK_FRAMES.as_u64()));
        let desired_max = FrameCount::new(
            period
                .as_u64()
                .saturating_mul(MAX_AHEAD_PERIODS)
                .max(startup_target.as_u64()),
        );
        let max_target = desired_max.min(cap).max(startup_target);
        Ok(Self {
            period,
            startup_target,
            steady_target: startup_target,
            max_target,
            low_water_events: EventCount::NONE,
            healthy_streak: 0,
            last_missing: FrameCount::ZERO,
        })
    }

    const fn startup_target(self) -> FrameCount {
        self.startup_target
    }

    const fn steady_target(self) -> FrameCount {
        self.steady_target
    }

    #[cfg(test)]
    const fn low_water_events(self) -> EventCount {
        self.low_water_events
    }

    fn observe_block(
        &mut self,
        playing: bool,
        render_elapsed: Duration,
        block_period: Duration,
        queued_before_publish: FrameCount,
        total_missing: FrameCount,
    ) {
        let underran = total_missing > self.last_missing;
        self.last_missing = total_missing;
        let low_water = playing && queued_before_publish < self.period;
        let budget_ns = block_period.as_nanos();
        let elapsed_ns = render_elapsed.as_nanos();
        let slow_block =
            budget_ns > 0 && elapsed_ns.saturating_mul(10) >= budget_ns.saturating_mul(7);

        if underran || low_water || slow_block {
            if underran || low_water {
                self.low_water_events =
                    EventCount::measured(self.low_water_events.get().saturating_add(1));
            }
            self.healthy_streak = 0;
            let step = if underran {
                BLOCK_FRAMES.as_u64().saturating_mul(2)
            } else {
                BLOCK_FRAMES.as_u64()
            };
            let raised = self
                .steady_target
                .as_u64()
                .saturating_add(step)
                .min(self.max_target.as_u64());
            self.steady_target = FrameCount::new(raised);
            return;
        }

        let comfortable = budget_ns > 0 && elapsed_ns.saturating_mul(2) < budget_ns;
        // Allow up to two nominal periods of callback-size jitter below `steady_target`
        // (while never dropping below one period) so variable-size audio callbacks can
        // recover back to low startup latency once production is sustained and healthy.
        let floor = FrameCount::new(
            self.steady_target
                .as_u64()
                .saturating_sub(self.period.as_u64().saturating_mul(2))
                .max(self.period.as_u64()),
        );
        if playing && comfortable && queued_before_publish >= floor {
            self.healthy_streak = self.healthy_streak.saturating_add(1);
            if self.healthy_streak >= HEALTHY_STEP_DOWN_BLOCKS
                && self.steady_target > self.startup_target
            {
                let lowered = self
                    .steady_target
                    .as_u64()
                    .saturating_sub(BLOCK_FRAMES.as_u64())
                    .max(self.startup_target.as_u64());
                self.steady_target = FrameCount::new(lowered);
                self.healthy_streak = 0;
            }
        } else {
            self.healthy_streak = 0;
        }
    }
}

fn candidates(ranges: &[SupportedStreamConfigRange]) -> Result<Vec<cpal::StreamConfig>, JobError> {
    let requested = u32::try_from(REQUESTED_PERIOD.as_u64()).map_err(error)?;
    let mut configs = Vec::new();
    for rate in [
        DeviceSampleRate::DVD_QUALITY,
        DeviceSampleRate::CD_QUALITY,
        DeviceSampleRate::STUDIO_QUALITY,
    ] {
        for range in ranges {
            if range.channels() != 2 || range.sample_format() != SampleFormat::F32 {
                continue;
            }
            if let Some(config) = range.try_with_sample_rate(rate.as_u32()) {
                use cpal::BufferSize::{Default, Fixed};
                let sizes = match *range.buffer_size() {
                    cpal::SupportedBufferSize::Range { min, max } => {
                        if min > max || max == 0 || u64::from(min) > MAX_PERIOD.as_u64() {
                            continue;
                        }
                        [Fixed(requested.clamp(min, max)), Default]
                    }
                    cpal::SupportedBufferSize::Unknown => [Default, Fixed(requested)],
                };
                for buffer_size in sizes {
                    let selected = cpal::StreamConfig {
                        buffer_size,
                        ..config.config()
                    };
                    if !configs.contains(&selected) {
                        configs.push(selected);
                    }
                }
            }
        }
    }
    if configs.is_empty() {
        return Err(error(
            "Need stereo float32 at 44.1, 48 or 96 kHz with a supported period",
        ));
    }
    Ok(configs)
}

// A backend may reject an advertised size or choose an unusable default.
// Each failed trial must retire both callbacks before a fresh queue is built.
fn negotiate<T>(
    mut lease: Lease,
    ranges: &[SupportedStreamConfigRange],
    mut build: impl FnMut(Lease, cpal::StreamConfig) -> Result<T, JobError>,
) -> Result<T, JobError> {
    let mut configs = candidates(ranges)?.into_iter().peekable();
    let gate = lease.gate.clone();
    while let Some(config) = configs.next() {
        if gate.cancelled() || gate.failed() {
            return Err(error(gate.reason().unwrap_or("Output stopped")));
        }
        let failure = match build(lease, config) {
            Ok(output) => return Ok(output),
            Err(failure) => failure,
        };
        if let Some(reason) = shutdown_warning() {
            return Err(error(reason));
        }
        if gate.failed() {
            return Err(gate.reason().map_or(failure, error));
        }
        if configs.peek().is_none() || gate.cancelled() {
            return Err(failure);
        }
        lease = Lease::acquire(gate.clone())?;
    }
    Err(JobError::State)
}

// Serialize document replacement across workers. Callback tokens must disappear
// before another stream can start. Keep the reservation on uncertain shutdown.
struct Lease {
    token: Arc<()>,
    frames: Arc<HeapRb<Frame>>,
    faults: Arc<HeapRb<cpal::Error>>,
    gate: Arc<Gate>,
}
impl Lease {
    fn acquire(gate: Arc<Gate>) -> Result<Self, JobError> {
        // Nothing fallible may run between reserving BUSY and installing Drop.
        let token = Arc::new(());
        let frames = Arc::new(HeapRb::new(CAPACITY.as_usize().ok_or(JobError::State)?));
        let faults = Arc::new(HeapRb::new(usize::try_from(FAULTS.get()).map_err(error)?));
        let until = Instant::now() + Duration::from_millis(250);
        while BUSY
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            if let Some(reason) = shutdown_warning() {
                return Err(error(reason));
            }
            if Instant::now() >= until {
                return Err(error("Previous stream has not closed"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(Self {
            token,
            frames,
            faults,
            gate,
        })
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if Arc::strong_count(&self.token) == 1 && !self.gate.overflowed() {
            BUSY.store(false, Ordering::Release);
        } else {
            // Quarantine the backing and prevent further device opens. A late
            // callback must never become the last owner of a shared allocation.
            self.gate.fault();
            QUARANTINED.store(true, Ordering::Release);
            std::mem::forget((
                self.frames.clone(),
                self.faults.clone(),
                self.gate.clone(),
                self.token.clone(),
            ));
            eprintln!("{DISABLED}");
        }
    }
}

// CPAL errors can own strings. Reclaim them on the cold owner.
// During an error storm there is no RT-safe destructor for excess errors.
fn queue_fault(gate: &Gate, faults: &mut HeapProd<cpal::Error>, err: cpal::Error) {
    if let Err(excess) = faults.try_push(err) {
        gate.overflow();
        std::mem::forget(excess);
    }
    gate.fault();
}

pub(super) struct Device {
    stream: Option<cpal::Stream>,
    producer: HeapProd<Frame>,
    errors: HeapCons<cpal::Error>,
    gate: Arc<Gate>,
    generation: Generation,
    pub rate: DeviceSampleRate,
    render_ahead: RenderAheadPolicy,
    playing: bool,
    _lease: Lease,
}

impl Device {
    pub fn open(gate: Arc<Gate>, generation: Generation) -> Result<Self, JobError> {
        if !cfg!(target_os = "linux") {
            return Err(error("Only Linux ALSA has a verified stream shutdown"));
        }
        if let Some(reason) = shutdown_warning() {
            return Err(error(reason));
        }
        if gate.failed() || gate.cancelled() {
            return Err(error(gate.reason().unwrap_or("Output stopped")));
        }
        let lease = Lease::acquire(gate.clone())?;
        let host = cpal::default_host();
        if host.id().name() != "ALSA" {
            return Err(error("Unsupported audio backend"));
        }
        let device = host
            .default_output_device()
            .ok_or_else(|| error("No default device"))?;
        let ranges = device
            .supported_output_configs()
            .map_err(error)?
            .collect::<Vec<_>>();
        negotiate(lease, &ranges, |lease, config| {
            Self::build(&device, lease, config, generation)
        })
    }

    fn build(
        device: &cpal::Device,
        lease: Lease,
        config: cpal::StreamConfig,
        generation: Generation,
    ) -> Result<Self, JobError> {
        let gate = lease.gate.clone();
        let rate = DeviceSampleRate::new(config.sample_rate).map_err(error)?;
        let (producer, mut consumer) = lease.frames.clone().split();
        let (mut faults, mut errors) = lease.faults.clone().split();
        let data = gate.clone();
        let fault = gate.clone();
        let data_token = lease.token.clone();
        let fault_token = lease.token.clone();
        let stream = device
            .build_output_stream(
                config,
                move |samples: &mut [f32], _| {
                    let _lifetime = &data_token;
                    data.fill(samples, || consumer.try_pop());
                },
                move |err| {
                    let _lifetime = &fault_token;
                    queue_fault(&fault, &mut faults, err);
                },
                None,
            )
            .map_err(|err| {
                remember_failure(&gate, &mut errors);
                error(err)
            })?;
        let mut output = Self {
            stream: Some(stream),
            producer,
            errors,
            gate,
            generation,
            rate,
            render_ahead: RenderAheadPolicy::for_period(REQUESTED_PERIOD)?,
            playing: false,
            _lease: lease,
        };
        let period = output
            .stream
            .as_ref()
            .ok_or(JobError::State)?
            .buffer_size()
            .map_err(error)?;
        output.render_ahead = RenderAheadPolicy::for_period(FrameCount::new(u64::from(period)))?;
        Ok(output)
    }

    #[cfg(test)]
    pub(super) fn preloading(gate: Arc<Gate>) -> Result<Self, JobError> {
        let lease = Lease::acquire(gate.clone())?;
        let (producer, _consumer) = lease.frames.clone().split();
        let (_faults, errors) = lease.faults.clone().split();
        Ok(Self {
            stream: None,
            producer,
            errors,
            gate,
            generation: Generation::FIRST,
            rate: DeviceSampleRate::DVD_QUALITY,
            render_ahead: RenderAheadPolicy::for_period(REQUESTED_PERIOD)?,
            playing: false,
            _lease: lease,
        })
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    fn healthy(&mut self) -> Result<(), JobError> {
        if self.gate.failed() {
            remember_failure(&self.gate, &mut self.errors);
            let reason = self.gate.reason().unwrap_or("Device failed");
            return Err(playback_error(reason));
        }
        Ok(())
    }

    fn timeout(&mut self) -> JobError {
        // Join the stream before choosing a fallback so an in-flight backend
        // error takes priority even between queue publication and fault().
        self.gate.fault();
        self.close();
        playback_error(
            self.gate
                .record_failure(|| "Device stopped consuming samples".to_owned()),
        )
    }

    pub fn finish(self) -> Result<(), JobError> {
        let gate = self.gate.clone();
        drop(self);
        if gate.failed() {
            return Err(playback_error(
                shutdown_warning()
                    .or_else(|| gate.reason())
                    .unwrap_or("Device failed"),
            ));
        }
        Ok(())
    }

    fn close(&mut self) {
        drop(self.stream.take());
        remember_failure(&self.gate, &mut self.errors);
    }

    pub(super) fn queued(&self) -> Result<FrameCount, JobError> {
        u64::try_from(self.producer.occupied_len())
            .map(FrameCount::new)
            .map_err(|_| JobError::State)
    }

    // After the last frame leaves the ring, feed silence for the active render-ahead
    // interval so closing the stream does not immediately discard its last period.
    pub(super) fn drain_margin(&self) -> FrameCount {
        self.render_ahead.steady_target()
    }

    /// Update the adaptive steady-state render-ahead target from the latest block's
    /// production timing, queue occupancy, and missing-frame telemetry.
    pub(super) fn observe_block(
        &mut self,
        render_elapsed: Duration,
        block_period: Duration,
        total_missing: FrameCount,
    ) -> Result<(), JobError> {
        let queued = self.queued()?;
        self.render_ahead.observe_block(
            self.playing,
            render_elapsed,
            block_period,
            queued,
            total_missing,
        );
        Ok(())
    }

    pub fn publish(&mut self, pcm: &[f32; BLOCK * 2]) -> Result<(), JobError> {
        self.healthy()?;
        if self.gate.cancelled() {
            return Ok(());
        }
        for &stereo in pcm.as_chunks::<2>().0 {
            self.producer
                .try_push(Frame {
                    generation: self.generation,
                    stereo,
                })
                .map_err(|_| playback_error("Preview queue full"))?;
        }
        let startup = self
            .render_ahead
            .startup_target()
            .as_usize()
            .ok_or(JobError::State)?;
        if !self.playing && self.producer.occupied_len() >= startup {
            self.gate.start(self.generation);
            self.stream
                .as_ref()
                .ok_or(JobError::State)?
                .play()
                .map_err(|err| playback_error(self.gate.record_failure(|| err.to_string())))?;
            self.playing = true;
        }
        let threshold = if self.playing {
            self.render_ahead
                .steady_target()
                .as_usize()
                .ok_or(JobError::State)?
        } else {
            startup
        };
        let timeout = Instant::now() + Duration::from_millis(500);
        while self.producer.occupied_len() >= threshold && !self.gate.cancelled() {
            self.healthy()?;
            if Instant::now() >= timeout {
                return Err(self.timeout());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.healthy()
    }
}

// An older press can lose its UI mailbox slot to a queued retrigger.
// Preserve the first failure even when an incompatible tail is dropped unread.
fn remember_failure(gate: &Gate, errors: &mut HeapCons<cpal::Error>) {
    if let Some(err) = errors.try_pop() {
        gate.record_failure(|| err.to_string());
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.gate.mute();
        if std::thread::panicking() {
            self.gate.record_failure(|| WORKER_FAILED.to_owned());
        }
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "linux")]
    fn queued_retrigger_retains_the_first_backend_error_after_retirement() -> Result<(), JobError> {
        let _guard = super::super::DEVICE_TEST.lock().unwrap();
        enum Failure {
            Playing,
            Closing,
            Timeout,
        }
        for failure in [Failure::Playing, Failure::Closing, Failure::Timeout] {
            let gate = Arc::new(Gate::default());
            let lease = Lease::acquire(gate.clone())?;
            let (producer, _consumer) = lease.frames.clone().split();
            let (mut faults, errors) = lease.faults.clone().split();
            let mut device = Device {
                stream: None,
                producer,
                errors,
                gate: gate.clone(),
                generation: Generation::FIRST,
                rate: DeviceSampleRate::DVD_QUALITY,
                render_ahead: RenderAheadPolicy::for_period(REQUESTED_PERIOD)?,
                playing: true,
                _lease: lease,
            };
            for message in ["device removed", "late shutdown error"] {
                assert!(
                    faults
                        .try_push(cpal::Error::with_message(
                            cpal::ErrorKind::DeviceNotAvailable,
                            message
                        ))
                        .is_ok()
                );
            }
            drop(faults);
            match failure {
                Failure::Playing => {
                    gate.fault();
                    assert!(
                        device
                            .healthy()
                            .unwrap_err()
                            .to_string()
                            .contains("device removed")
                    );
                }
                Failure::Closing => gate.fault(),
                Failure::Timeout => {
                    assert!(device.timeout().to_string().contains("device removed"))
                }
            }
            assert!(
                device
                    .finish()
                    .unwrap_err()
                    .to_string()
                    .contains("device removed")
            );
            assert!(gate.failed());
            let Err(reason) = Device::open(gate, Generation::FIRST) else {
                panic!("reopened a failed output");
            };
            assert!(reason.to_string().contains("device removed"));
        }
        Ok(())
    }

    #[test]
    fn quarantine_blocks_reopen_after_overflow_or_unconfirmed_exit()
    -> Result<(), crate::document::Error> {
        // Quarantine is permanent. Exercise each path in a fresh test process.
        const CASE: &str = "PERTYLIZER_TEST_QUARANTINE";
        let Some(case) = std::env::var_os(CASE) else {
            for mode in ["overflow", "late"] {
                let output = std::process::Command::new(std::env::current_exe()?)
                    .env(CASE, mode)
                    .arg("quarantine_blocks_reopen_after_overflow_or_unconfirmed_exit")
                    .output()?;
                assert!(
                    output.status.success()
                        && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                    "{output:?}"
                );
            }
            return Ok(());
        };
        let gate = Arc::new(Gate::default());
        let lease = Lease::acquire(gate.clone())?;
        let late = (case == "late").then(|| lease.token.clone());
        if late.is_none() {
            let (mut faults, _errors) = lease.faults.clone().split();
            for _ in 0..FAULTS.get() {
                queue_fault(
                    &gate,
                    &mut faults,
                    cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable),
                );
            }
            assert!(!gate.overflowed());
            queue_fault(
                &gate,
                &mut faults,
                cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable),
            );
            assert!(gate.overflowed());
        }
        drop(lease);
        drop(late);
        assert!(gate.failed());
        assert_eq!(shutdown_warning(), Some(DISABLED));
        assert!(
            Lease::acquire(Arc::default())
                .err()
                .ok_or("reopened")?
                .to_string()
                .contains(DISABLED)
        );
        Ok(())
    }

    #[test]
    fn retries_rejected_periods_with_fresh_queues_until_a_supported_rate_opens()
    -> Result<(), JobError> {
        let _guard = super::super::DEVICE_TEST.lock().unwrap();
        let range = SupportedStreamConfigRange::new(
            2,
            44100,
            48000,
            cpal::SupportedBufferSize::Unknown,
            SampleFormat::F32,
        );
        let mut attempts = Vec::new();
        let gate = Arc::new(Gate::default());
        let target = negotiate(
            Lease::acquire(gate.clone())?,
            &[range, range],
            |lease, config| {
                assert!(Arc::ptr_eq(&lease.gate, &gate));
                attempts.push((config.sample_rate, config.buffer_size));
                match config.buffer_size {
                    cpal::BufferSize::Fixed(_) => Err(error("Rejected fixed period")),
                    cpal::BufferSize::Default if config.sample_rate == 48000 => {
                        preload(FrameCount::new(4096))
                    }
                    cpal::BufferSize::Default => preload(FrameCount::new(256)),
                }
            },
        )?;
        assert_eq!(target, FrameCount::new(768));
        assert_eq!(
            attempts,
            [
                (48000, cpal::BufferSize::Default),
                (48000, cpal::BufferSize::Fixed(256)),
                (44100, cpal::BufferSize::Default)
            ]
        );
        let mut tries = 0;
        let result = negotiate(Lease::acquire(gate.clone())?, &[range], |lease, _| {
            tries += 1;
            lease.gate.record_failure(|| "device removed".to_owned());
            Err::<(), _>(error("Build failed"))
        });
        assert!(result.unwrap_err().to_string().contains("device removed"));
        assert_eq!(tries, 1);
        Ok(())
    }

    #[test]
    fn skips_oversized_periods_and_clamps_the_requested_period() -> Result<(), JobError> {
        let config = |rate, min, max| {
            SupportedStreamConfigRange::new(
                2,
                rate,
                rate,
                cpal::SupportedBufferSize::Range { min, max },
                SampleFormat::F32,
            )
        };
        let large = config(48000, 4096, 8192);
        let cases = [large, config(44100, 0, 0), config(96000, 512, 1024)];
        assert!(candidates(&cases[..2]).is_err());
        let selected = candidates(&cases)?[0];
        assert_eq!(selected.sample_rate, 96000);
        assert_eq!(selected.buffer_size, cpal::BufferSize::Fixed(512));
        let selected = candidates(&[large, config(48000, 64, 128)])?[0];
        assert_eq!(selected.buffer_size, cpal::BufferSize::Fixed(128));
        Ok(())
    }

    #[test]
    fn refuses_unsupported_devices_and_prefers_48k() {
        let config = |channels, rate, format| {
            SupportedStreamConfigRange::new(
                channels,
                rate,
                rate,
                cpal::SupportedBufferSize::Unknown,
                format,
            )
        };
        let cases = [
            config(1, 48000, SampleFormat::F32),
            config(2, 48000, SampleFormat::I16),
            config(2, 11025, SampleFormat::F32),
            config(2, 44100, SampleFormat::F32),
            config(2, 48000, SampleFormat::F32),
        ];
        assert!(candidates(&cases[..3]).is_err());
        assert_eq!(candidates(&cases[..4]).unwrap()[0].sample_rate, 44100);
        assert_eq!(candidates(&cases).unwrap()[0].sample_rate, 48000);
    }

    #[test]
    #[ignore = "opens the default stereo output with silent samples"]
    fn silent_device_smoke() -> Result<(), JobError> {
        let _guard = super::super::DEVICE_TEST.lock().unwrap();
        let mut generation = Generation::FIRST;
        for _ in 0..3 {
            let gate = Arc::new(Gate::default());
            let mut device = Device::open(gate.clone(), generation)?;
            let started = Instant::now();
            let mut first = None;
            for _ in 0..200 {
                device.publish(&[0.; BLOCK * 2])?;
                if device.playing && first.is_none() {
                    first = Some(started.elapsed());
                }
            }
            device.healthy()?;
            eprintln!(
                "rate={:?} queue={:?} first drain={first:?} elapsed={:?} missing={:?}",
                device.rate,
                device.drain_margin(),
                started.elapsed(),
                gate.missing()
            );
            assert!(first.is_some());
            gate.cancel();
            drop(device);
            assert!(!BUSY.load(Ordering::Acquire));
            generation = generation.next().ok_or(JobError::State)?;
        }
        let fault = Arc::new(Gate::default());
        let mut device = Device::open(fault.clone(), generation)?;
        for _ in 0..32 {
            device.publish(&[0.; BLOCK * 2])?;
        }
        fault.fault();
        assert!(device.publish(&[0.; BLOCK * 2]).is_err());
        drop(device);
        assert!(!BUSY.load(Ordering::Acquire));
        let crashed = Arc::new(Gate::default());
        let mut device = Device::open(crashed.clone(), generation.next().ok_or(JobError::State)?)?;
        for _ in 0..32 {
            device.publish(&[0.; BLOCK * 2])?;
        }
        let exit = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _output = device;
            panic!("simulated preview worker failure");
        }));
        assert!(exit.is_err());
        assert_eq!(crashed.reason(), Some(WORKER_FAILED));
        assert!(!BUSY.load(Ordering::Acquire));
        Ok(())
    }

    #[test]
    fn render_ahead_adapts_up_on_low_water_and_slow_blocks_and_recovers_on_healthy_streak()
    -> Result<(), JobError> {
        assert_eq!(BLOCK_FRAMES.as_u64(), 256);
        assert_eq!(BLOCK_FRAMES.as_u64() % 64, 0);

        let block_period = Duration::from_secs_f64(256.0 / 48_000.0);
        let mut policy = RenderAheadPolicy::for_period(FrameCount::new(256))?;
        assert_eq!(policy.startup_target(), FrameCount::new(768));
        assert_eq!(policy.steady_target(), FrameCount::new(768));
        assert_eq!(policy.low_water_events(), EventCount::NONE);

        // Slow block (>= 70% of budget) steps steady target up by one block.
        policy.observe_block(
            true,
            Duration::from_micros(4_200),
            block_period,
            FrameCount::new(512),
            FrameCount::ZERO,
        );
        assert_eq!(policy.steady_target(), FrameCount::new(1024));
        assert_eq!(policy.low_water_events(), EventCount::NONE);

        // Low-water dip (< period) steps up again and counts a low-water event.
        policy.observe_block(
            true,
            Duration::from_micros(1_500),
            block_period,
            FrameCount::new(128),
            FrameCount::ZERO,
        );
        assert_eq!(policy.steady_target(), FrameCount::new(1280));
        assert_eq!(policy.low_water_events(), EventCount::measured(1));

        // Underrun jumps by two blocks and stays capped below CAPACITY - BLOCK_FRAMES.
        let mut missing = 256_u64;
        for _ in 0..8 {
            policy.observe_block(
                true,
                Duration::from_micros(6_000),
                block_period,
                FrameCount::ZERO,
                FrameCount::new(missing),
            );
            missing += 256;
        }
        assert_eq!(policy.steady_target(), FrameCount::new(2048));
        assert!(
            policy.steady_target().as_u64() + BLOCK_FRAMES.as_u64() <= CAPACITY.as_u64(),
            "adapted target must never risk overflowing ring capacity"
        );

        // Sustained healthy blocks gradually step back down to startup_target and stop there.
        for _ in 0..(HEALTHY_STEP_DOWN_BLOCKS * 10) {
            policy.observe_block(
                true,
                Duration::from_micros(1_000),
                block_period,
                policy.steady_target(),
                FrameCount::new(missing),
            );
        }
        assert_eq!(policy.steady_target(), policy.startup_target());
        Ok(())
    }

    #[test]
    fn simulated_consumer_with_variable_callbacks_and_stall_recovers_without_overflow()
    -> Result<(), JobError> {
        // Discrete-event simulation at 48 kHz where variable-sized audio callbacks fire
        // independently on their own real-time clock while the producer renders blocks
        // with realistic elapsed durations and one transient 20 ms stall (e.g. a
        // structural replacement crossfade). Compares fixed startup buffering against
        // adaptive render-ahead on the exact same workload.
        fn run_workload(
            adaptive: bool,
        ) -> Result<(FrameCount, FrameCount, FrameCount, EventCount), JobError> {
            const RATE_HZ: u64 = 48_000;
            let block_period = Duration::from_secs_f64(BLOCK as f64 / RATE_HZ as f64);
            let mut policy = RenderAheadPolicy::for_period(FrameCount::new(256))?;
            let gate = Arc::new(Gate::default());
            let ring = Arc::new(HeapRb::<Frame>::new(
                CAPACITY.as_usize().ok_or(JobError::State)?,
            ));
            let (mut producer, mut consumer) = ring.split();
            let callback_sizes = [128_usize, 256, 320, 192];
            let mut cb_index = 0_usize;
            let mut playing = false;
            let mut peak_target = policy.steady_target();
            let mut producer_us = 0_u64;
            let mut next_cb_us = 0_u64;

            for block_idx in 0..420_usize {
                // Blocks 6..=10 simulate heavy load (~80% budget) that primes adaptive
                // headroom; block 15 injects a 20 ms stall; blocks 16..420 are steady
                // ~37% budget so adaptation recovers back to startup latency.
                let render_us = match block_idx {
                    6..=10 => 4_300,
                    15 => 20_000,
                    _ => 2_000,
                };
                producer_us += render_us;

                // Drain every independent audio callback due while the producer rendered.
                while playing && next_cb_us <= producer_us {
                    let frames = callback_sizes[cb_index % callback_sizes.len()];
                    cb_index += 1;
                    let mut out = vec![0.0_f32; frames * 2];
                    gate.fill(&mut out, || consumer.try_pop());
                    next_cb_us += (frames as u64 * 1_000_000) / RATE_HZ;
                }

                let queued_before =
                    FrameCount::new(u64::try_from(producer.occupied_len()).unwrap_or(0));
                if adaptive {
                    policy.observe_block(
                        playing,
                        Duration::from_micros(render_us),
                        block_period,
                        queued_before,
                        gate.missing(),
                    );
                    peak_target = peak_target.max(policy.steady_target());
                }

                for _ in 0..BLOCK {
                    producer
                        .try_push(Frame {
                            generation: Generation::FIRST,
                            stereo: [0.25, -0.25],
                        })
                        .map_err(|_| playback_error("ring overflow"))?;
                }

                let startup = policy.startup_target().as_usize().ok_or(JobError::State)?;
                if !playing && producer.occupied_len() >= startup {
                    gate.start(Generation::FIRST);
                    playing = true;
                    next_cb_us = producer_us;
                }

                let threshold = if adaptive && playing {
                    policy.steady_target().as_usize().ok_or(JobError::State)?
                } else {
                    startup
                };
                // Pace producer until independent callbacks drain below the active target.
                while playing && producer.occupied_len() >= threshold {
                    producer_us = producer_us.max(next_cb_us);
                    let frames = callback_sizes[cb_index % callback_sizes.len()];
                    cb_index += 1;
                    let mut out = vec![0.0_f32; frames * 2];
                    gate.fill(&mut out, || consumer.try_pop());
                    next_cb_us += (frames as u64 * 1_000_000) / RATE_HZ;
                }
            }
            Ok((
                gate.missing(),
                peak_target,
                policy.steady_target(),
                policy.low_water_events(),
            ))
        }

        let (fixed_missing, _, _, _) = run_workload(false)?;
        assert!(
            fixed_missing > FrameCount::ZERO,
            "control falsifier: fixed 16 ms preload must underrun during the 20 ms stall"
        );

        let (adaptive_missing, peak_target, final_target, _) = run_workload(true)?;
        assert_eq!(
            adaptive_missing,
            FrameCount::ZERO,
            "adaptive render-ahead must absorb the 20 ms stall with zero missing frames"
        );
        assert!(
            peak_target > MIN_AHEAD,
            "heavy load must raise steady_target above startup_target"
        );
        assert_eq!(
            final_target, MIN_AHEAD,
            "sustained healthy variable callbacks must recover back to startup_target"
        );
        Ok(())
    }
}
