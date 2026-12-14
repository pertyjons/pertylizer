//! Bounded stereo output callback. The device and queue owners stay on the worker.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use synth_engine_v2::time::FrameCount;

/// Zero is reserved for silence. Only the cold render owner advances the sequence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[must_use]
pub(super) struct Generation(u64);

impl Generation {
    pub const FIRST: Self = Self(1);
    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub generation: Generation,
    pub stereo: [f32; 2],
}

#[derive(Default)]
pub(super) struct Gate {
    active: AtomicU64,
    failed: AtomicBool,
    // Only the cold worker accesses the diagnostic across queued retriggers.
    reason: std::sync::OnceLock<String>,
    cancelled: AtomicBool,
    overflow: AtomicBool,
    missing: AtomicU64,
}

impl Gate {
    pub fn mute(&self) {
        self.active.store(0, Ordering::Release);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.mute();
    }

    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn reason(&self) -> Option<&str> {
        self.reason.get().map(String::as_str)
    }

    pub fn record_failure(&self, reason: impl FnOnce() -> String) -> &str {
        self.fault();
        self.reason.get_or_init(reason)
    }

    pub fn fault(&self) {
        self.failed.store(true, Ordering::Release);
        self.mute();
    }

    pub fn overflow(&self) {
        self.overflow.store(true, Ordering::Release);
    }

    pub fn overflowed(&self) -> bool {
        self.overflow.load(Ordering::Acquire)
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    pub fn start(&self, generation: Generation) {
        self.active.store(generation.0, Ordering::Release);
    }

    pub fn missing(&self) -> FrameCount {
        FrameCount::new(self.missing.load(Ordering::Relaxed))
    }

    /// The caller supplies a nonblocking, allocation-free pop. Preserve
    /// preload until start. Each stream has its own queue.
    pub fn fill(&self, samples: &mut [f32], mut pop: impl FnMut() -> Option<Frame>) {
        let active = self.active.load(Ordering::Acquire);
        let streaming = active != 0 && !self.failed() && !self.cancelled();
        let mut missing = 0;
        samples.fill(0.);
        if !streaming {
            return;
        }
        let gain = synth_core_v2::Gain::new(0.125).unwrap_or(synth_core_v2::Gain::SILENT);
        for stereo in samples.as_chunks_mut::<2>().0 {
            let frame = pop();
            let Some(frame) = frame else {
                missing += 1;
                continue;
            };
            let [left, right] = frame.stereo;
            if frame.generation.0 == active && left.is_finite() && right.is_finite() {
                // Leave headroom for preview and bound even an overloaded patch.
                stereo[0] = (left * gain.as_f32()).clamp(-1., 1.);
                stereo[1] = (right * gain.as_f32()).clamp(-1., 1.);
            }
        }
        if self.failed() || self.cancelled() || self.active.load(Ordering::Acquire) != active {
            samples.fill(0.);
        } else if missing != 0 {
            self.missing.fetch_add(missing, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn variable_periods_and_stale_or_invalid_frames() {
        let gate = Gate::default();
        let old = Generation::FIRST;
        let new = old.next().unwrap();
        let frame = Frame {
            generation: new,
            stereo: [0.5, -0.5],
        };
        let mut queue = VecDeque::from([
            Frame {
                generation: old,
                ..frame
            },
            Frame {
                stereo: [f32::NAN, 1.],
                ..frame
            },
            frame,
            frame,
        ]);
        gate.start(new);
        for size in [0, 1, 2, 1, 3, 64, 257, 1024] {
            let mut out = vec![1.; size * 2];
            let mut pops = 0;
            gate.fill(&mut out, || {
                pops += 1;
                queue.pop_front()
            });
            assert_eq!(pops, size);
            if size == 2 {
                assert_eq!(out, [0., 0., 0.0625, -0.0625]);
            } else if size == 1 && queue.is_empty() {
                assert_eq!(out, [0.0625, -0.0625]);
            } else {
                assert!(out.iter().all(|v| *v == 0.));
            }
        }
        assert_eq!(gate.missing(), FrameCount::new(3 + 64 + 257 + 1024));
        assert!(Generation(u64::MAX).next().is_none());
    }

    #[test]
    fn mute_generation_change_or_fault_silences_the_entire_callback() {
        for action in [
            Gate::mute,
            |gate: &Gate| gate.start(Generation(2)),
            Gate::fault,
        ] {
            let gate = Gate::default();
            let mut out = [1.; 8];
            gate.fill(&mut out, || panic!("drained preload before start"));
            assert_eq!(out, [0.; 8]);
            gate.start(Generation::FIRST);
            let mut calls = 0;
            gate.fill(&mut out, || {
                calls += 1;
                if calls == 3 {
                    action(&gate);
                }
                Some(Frame {
                    generation: Generation::FIRST,
                    stereo: [1., 1.],
                })
            });
            assert_eq!(out, [0.; 8]);
            gate.fault();
            gate.start(Generation(3));
            gate.fill(&mut out, || None);
            assert_eq!(out, [0.; 8]);
            assert_eq!(gate.missing(), FrameCount::ZERO);
        }
    }

    #[test]
    fn native_stereo_reaches_variable_buffers_and_stops_with_a_full_queue()
    -> Result<(), crate::document::Error> {
        use synth_core_v2::{DeviceSampleRate, MidiNote};
        use synth_native_render::owned_patch::jobs::audition::{Audition, CutoffControls};
        use synth_project_v2::identity::InstrumentId;

        let mut song = crate::song::Song::connection_lab()?;
        let cable = song.case.take().ok_or("cable")?.cable;
        song.connect(cable)?;
        let gate = Gate::default();
        let mut generation = Generation::FIRST;
        let mut queue = VecDeque::with_capacity(1024);
        for rate in [
            DeviceSampleRate::CD_QUALITY,
            DeviceSampleRate::DVD_QUALITY,
            DeviceSampleRate::STUDIO_QUALITY,
        ] {
            let mut plan = Audition::prepare(
                &song.core.snapshot(),
                InstrumentId::try_from(23)?,
                MidiNote::new(69)?,
                rate,
                CutoffControls::Available,
            )?;
            plan.press()?;
            let mut pcm = [0.; 512];
            for _ in 0..4 {
                plan.render(&mut pcm)?;
                for &stereo in pcm.as_chunks::<2>().0 {
                    queue.push_back(Frame { generation, stereo });
                }
            }
            assert_eq!(queue.len(), 1024);
            gate.start(generation);
            let mut audible = false;
            for frames in [17, 127, 240, 128] {
                let mut out = vec![0.; frames * 2];
                gate.fill(&mut out, || queue.pop_front());
                assert!(
                    out.iter()
                        .all(|sample| sample.is_finite() && sample.abs() <= 1.)
                );
                audible |= out.iter().any(|sample| sample.abs() > 0.0001);
            }
            assert!(audible, "no signal at {rate:?}");
            for _ in 0..2 {
                plan.render(&mut pcm)?;
                for &stereo in pcm.as_chunks::<2>().0 {
                    queue.push_back(Frame { generation, stereo });
                }
            }
            assert_eq!(queue.len(), 1024);
            gate.mute();
            plan.interrupt()?;
            generation = generation.next().ok_or("generation exhausted")?;
            gate.start(generation);
            let mut output = [1.; 2048];
            gate.fill(&mut output, || queue.pop_front());
            assert!(output.iter().all(|sample| *sample == 0.));
            assert!(queue.is_empty());
            assert_eq!(gate.missing(), FrameCount::ZERO);
            gate.mute();
        }
        Ok(())
    }
}
