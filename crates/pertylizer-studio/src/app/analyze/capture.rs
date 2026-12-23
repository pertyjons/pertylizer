mod transport;
use super::*;
use synth_project_v2::identity::ChannelId;
pub(in crate::app) use transport::Replacement;

#[derive(Default)]
struct Timing {
    consumed: AtomicU64,
    submitted: AtomicU64,
    reset: AtomicBool,
    successor: Mutex<Option<Box<transport::Replacement>>>,
    finished: AtomicBool,
    limited: AtomicBool,
    released: AtomicBool,
    ended: AtomicBool,
}

pub(in crate::app) struct Clock(Arc<Timing>, FrameCount, FrameCount);

impl Clock {
    pub(in crate::app) fn advance(
        &mut self,
        rendered: FrameCount,
        queued: FrameCount,
        released: bool,
    ) {
        self.1 = FrameCount::new(self.1.as_u64().saturating_add(rendered.as_u64()));
        self.0.submitted.store(self.1.as_u64(), Ordering::Release);
        self.0.consumed.store(
            self.1
                .as_u64()
                .saturating_sub(queued.as_u64())
                .saturating_sub(self.2.as_u64()),
            Ordering::Release,
        );
        self.0.released.store(released, Ordering::Release);
    }
    pub(in crate::app) fn limit(&self) {
        self.0.limited.store(true, Ordering::Release);
        self.finish();
    }
    pub(in crate::app) fn finish(&self) {
        self.0.finished.store(true, Ordering::Release);
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        self.0.ended.store(true, Ordering::Release);
    }
}

pub(super) struct Feed {
    pub(super) label: String,
    rate: DeviceSampleRate,
    hub: LiveObservationHub,
    pub(super) lost: Option<String>,
    route: Option<transport::Route>,
    target: ObservationTarget,
    timing: Arc<Timing>,
    key: Option<synth_core_v2::MidiNote>,
    received: FrameCount,
    capacity: FrameCount,
    history: VecDeque<[f32; 2]>,
    missed: FrameCount,
    silence: FrameCount,
    truncated: bool,
    scratch: Vec<f32>,
}

impl Input {
    pub(in crate::app) fn key(
        &self,
        plan: &mut Audition,
        rate: DeviceSampleRate,
        channel: ChannelId,
        key: synth_core_v2::MidiNote,
        fresh: bool,
        label: String,
    ) -> Option<Clock> {
        if !self.enabled.load(Ordering::Acquire) {
            return None;
        }
        let timing = Arc::new(Timing::default());
        let next = (|| -> Result<Feed, Error> {
            let consumer = plan.enable_telemetry(TapCount::limit(1)?)?;
            let target = ObservationTarget::InstrumentChannel { channel };
            let mut hub = LiveObservationHub::new(
                consumer,
                plan.plan(),
                plan.observation().clone(),
                LevelMeterConfig::default_for(rate),
            )?;
            hub.subscribe(plan.plan(), target.clone(), Decimation::Raw)?;
            Ok(Feed {
                label,
                rate,
                hub,
                lost: None,
                route: None,
                target,
                timing: timing.clone(),
                key: Some(key),
                received: FrameCount::ZERO,
                capacity: FrameCount::new(u64::from(rate.as_u32()) * 4),
                history: VecDeque::new(),
                missed: FrameCount::ZERO,
                silence: FrameCount::ZERO,
                truncated: false,
                scratch: vec![0.; 8192],
            })
        })()
        .map_err(|e| format!("Channel unavailable · {e}"));
        self.install(timing, next, fresh)
    }
    fn install(
        &self,
        timing: Arc<Timing>,
        next: Result<Feed, String>,
        fresh: bool,
    ) -> Option<Clock> {
        let armed = next.is_ok();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(next);
        if let Some(thread) = self.thread.get() {
            thread.unpark();
        }
        // A fresh stream renders a silent priming quantum outside the observed plan.
        let prime = if fresh {
            FrameCount::new(u64::from(synth_engine_v2::time::QUANTUM_FRAMES))
        } else {
            FrameCount::ZERO
        };
        armed.then_some(Clock(timing, FrameCount::ZERO, prime))
    }
}
impl Feed {
    pub(super) fn poll(&mut self) -> bool {
        let ended = self.timing.ended.load(Ordering::Acquire);
        if self.lost.is_some() {
            return ended;
        }
        if let Some(read) = self
            .hub
            .poll_target_samples(&self.target, &mut self.scratch)
        {
            if read.plan != self.hub.active_plan() {
                self.history.clear();
                return ended;
            }
            self.received = FrameCount::new(
                self.received
                    .as_u64()
                    .saturating_add(read.frames.as_u64())
                    .saturating_add(read.dropped.as_u64()),
            );
            // The arrangement may discard part of a quantum at each wrap.
            // Anchor to the current submitted frame count instead of accumulating
            // discarded samples as ever-growing device latency.
            if self.route.is_some() {
                let submitted = self.timing.submitted.load(Ordering::Acquire);
                self.received = FrameCount::new(
                    submitted
                        .saturating_sub(u64::from(synth_engine_v2::time::QUANTUM_FRAMES))
                        .saturating_sub(read.behind.as_u64()),
                );
            }
            if read.dropped.as_u64() != 0 {
                self.history.clear();
                self.silence = FrameCount::ZERO;
                self.missed =
                    FrameCount::new(self.missed.as_u64().saturating_add(read.dropped.as_u64()));
            }
            let released = self.timing.released.load(Ordering::Acquire);
            for &sample in self
                .scratch
                .as_chunks::<2>()
                .0
                .iter()
                .take(read.frames.as_usize().unwrap_or(0))
            {
                if released && sample.iter().all(|v| v.abs() <= 1e-6) && !self.history.is_empty() {
                    self.silence = FrameCount::new(self.silence.as_u64().saturating_add(1));
                    continue;
                }
                // Restore an internal pause if the release becomes audible again.
                if self.silence != FrameCount::ZERO {
                    let bound = self.capacity.as_usize().unwrap_or(0) + 8192;
                    self.history.extend(std::iter::repeat_n(
                        [0.; 2],
                        self.silence.as_usize().unwrap_or(bound).min(bound),
                    ));
                    self.silence = FrameCount::ZERO;
                }
                self.history.push_back(sample);
            }
            let limit = self.capacity.as_usize().unwrap_or(0) + 8192;
            if self.history.len() > limit {
                self.truncated = true;
                self.history.drain(..self.history.len() - limit);
            }
        }
        ended
    }
    pub(super) fn clip(&self, ended: bool) -> Option<Arc<Clip>> {
        let complete = ended && self.timing.finished.load(Ordering::Acquire);
        let lag = if complete {
            0
        } else {
            usize::try_from(
                self.received
                    .as_u64()
                    .saturating_sub(self.timing.consumed.load(Ordering::Acquire)),
            )
            .ok()?
        };
        let lag = lag.saturating_sub(self.silence.as_usize().unwrap_or(usize::MAX));
        let end = self.history.len().saturating_sub(lag);
        if end == 0 {
            return None;
        }
        let start = end.saturating_sub(self.capacity.as_usize()?);
        let mut samples: Vec<_> = self.history.range(start..end).copied().collect();
        if complete
            && let Some(last) = samples
                .iter()
                .rposition(|s| s.iter().any(|x| x.abs() > 1e-6))
        {
            samples.truncate(last + 1);
        }
        let state = if self.timing.limited.load(Ordering::Acquire) {
            Phase::Limited
        } else if complete && samples.iter().flatten().all(|v| v.abs() <= 1e-6) {
            Phase::Silent
        } else if complete {
            Phase::Held
        } else if ended {
            Phase::Interrupted
        } else if self.timing.released.load(Ordering::Acquire) {
            Phase::Release
        } else {
            Phase::Live
        };
        Some(Arc::new(Clip {
            sample: None,
            loop_range: None,
            sample_revision: None,
            mono: false,
            receipt: None,
            label: self.label.clone(),
            rate: self.rate,
            samples,
            state,
            source: Some(SourceId {
                target: self.target.clone(),
                key: self.key,
            }),
            missed: self.missed,
            truncated: self.truncated || start != 0,
        }))
    }
}
