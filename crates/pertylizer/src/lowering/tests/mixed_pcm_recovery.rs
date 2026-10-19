//! Functional recovery after bounded delivery interruptions, independent of physical time.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Interruption {
    Output,
    Input,
}
const OLD: [f32; 2] = [0.25, -0.0625];
const FRESH: [f32; 2] = [-0.5, 0.125];

fn samples(frames: usize, layout: ChannelLayout, marker: [f32; 2]) -> Vec<f32> {
    (0..frames * layout.channels())
        .map(|index| marker[index % layout.channels()])
        .collect()
}
fn mixed(dry: f32, wet: f32) -> f32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "reference sum is clamped to finite f32"
    )]
    let value = (f64::from(dry) + f64::from(wet) * f64::from(0.1_f32))
        .clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
    value
}

struct Session {
    project: crate::project::ProjectFile,
    control: SongSwitch,
    audio: EngineSwitch<FakeV1>,
    plain: SongSwitch,
    dry: EngineSwitch<FakeV1>,
    input: MixedPcmInput,
    original: Vec<f32>,
    input_rate: DeviceSampleRate,
    output_rate: DeviceSampleRate,
    layout: ChannelLayout,
    remainder: u64,
    producer_dropped: FrameCount,
}
impl Session {
    fn new(input_hz: u32, output_hz: u32, layout: ChannelLayout) -> Self {
        let project = corpus_project("subtractive-voice");
        let (mut control, audio) = setup(output_hz, layout);
        let (mut plain, dry) = setup(output_hz, layout);
        let input = control
            .enable_mixed_with_pcm(
                &project,
                project.instruments[0].id,
                config(input_hz, layout),
            )
            .unwrap();
        assert!(plain.enable_mixed(&project, project.instruments[0].id));
        Self {
            project,
            control,
            audio,
            plain,
            dry,
            input,
            original: Vec::new(),
            input_rate: DeviceSampleRate::new(input_hz),
            output_rate: DeviceSampleRate::new(output_hz),
            layout,
            remainder: 0,
            producer_dropped: FrameCount::ZERO,
        }
    }
    fn input(&mut self, frames: usize, marker: [f32; 2]) {
        let samples = samples(frames, self.layout, marker);
        for chunk in samples.chunks(4096 * self.layout.channels()) {
            let measured = allocation_counter::measure(|| {
                let report = self.input.process(chunk, None).unwrap();
                assert!(report.gap.is_none());
                self.producer_dropped = report.monitor_dropped;
            });
            assert_eq!((measured.count_total, measured.count_current), (0, 0));
            self.original.extend_from_slice(chunk);
            self.control.poll(|| self.project.clone());
        }
    }
    fn output(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let mut actual = vec![0.0; frames * self.layout.channels()];
        let mut dry = actual.clone();
        render(
            &mut self.audio,
            &mut actual,
            frames,
            self.output_rate.as_u32(),
            self.layout,
        );
        render(
            &mut self.dry,
            &mut dry,
            frames,
            self.output_rate.as_u32(),
            self.layout,
        );
        self.control.poll(|| self.project.clone());
        self.plain.poll(|| self.project.clone());
        assert!(
            !self.control.needs_disable(),
            "{:?}",
            self.control.take_notices()
        );
        (actual, dry)
    }
    fn step(&mut self, marker: [f32; 2]) -> (Vec<f32>, Vec<f32>) {
        self.remainder += 256 * u64::from(self.input_rate.as_u32());
        let frames =
            usize::try_from(self.remainder / u64::from(self.output_rate.as_u32())).unwrap();
        self.remainder %= u64::from(self.output_rate.as_u32());
        self.input(frames, marker);
        self.output(256)
    }
    fn finish(mut self, first_fresh: usize) -> MixedPcmStatus {
        assert!(
            self.control
                .complete_mixed_pcm(self.input.stop(MixedPcmStop::Finished))
                .is_ok()
        );
        let capture = self.control.mixed_pcm().unwrap();
        let take = capture.take().unwrap();
        let retained = self
            .original
            .len()
            .min(usize::try_from(self.input_rate.as_u32()).unwrap() * self.layout.channels());
        assert!(
            retained > first_fresh,
            "fresh source PCM must actually fit in the retained prefix"
        );
        assert!(
            take.samples()
                .map(f32::to_bits)
                .eq(self.original[..retained].iter().map(|s| s.to_bits()))
        );
        assert_eq!(take.input.layout, self.layout);
        assert_eq!(take.input.rate.as_f32(), self.input_rate.as_f32());
        assert_eq!(take.report.monitor_dropped, self.producer_dropped);
        assert_eq!(
            take.report.next.as_u64(),
            u64::try_from(self.original.len() / self.layout.channels()).unwrap()
        );
        for (index, (first, stamp)) in take.source_stamps().enumerate() {
            assert_eq!(first.as_u64(), u64::try_from(index).unwrap());
            assert!(stamp.is_none());
        }
        if retained < self.original.len() {
            assert_eq!(
                capture.status(),
                MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap)
            );
            assert_eq!(
                take.report.gap,
                Some(InputFrame::new(u64::from(self.input_rate.as_u32())))
            );
        } else {
            assert_eq!(capture.status(), MixedPcmStatus::Complete);
            assert_eq!(take.report.gap, None);
        }
        capture.status()
    }
}

#[test]
fn pcm_recovers_fresh_monitoring_after_output_overrun_and_input_starvation() {
    let mut complete_takes = 0;
    let mut full_takes = 0;
    for input_hz in [44_100, 48_000, 96_000, 192_000] {
        for output_hz in [44_100, 48_000, 96_000, 192_000] {
            for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
                for interruption in [Interruption::Output, Interruption::Input] {
                    let mut session = Session::new(input_hz, output_hz, layout);
                    let mut sounded = false;
                    for _ in 0..96 {
                        let (actual, dry) = session.step(OLD);
                        sounded |= actual
                            .iter()
                            .zip(&dry)
                            .any(|(a, b)| a.to_bits() != b.to_bits());
                    }
                    assert!(sounded, "warmup must produce actual monitor sound");
                    assert_eq!(session.producer_dropped, FrameCount::ZERO);
                    let counters = session.control.mixed_pcm().unwrap().monitor_counters();
                    match interruption {
                        Interruption::Output => {
                            let window = if input_hz > output_hz {
                                (4096 * u64::from(input_hz) * 1001)
                                    .div_ceil(u64::from(output_hz) * 1000)
                                    + 16
                            } else {
                                4096
                            };
                            let ring = if input_hz == output_hz {
                                8192
                            } else {
                                8192.max(2 * window)
                            };
                            for _ in 0..ring.div_ceil(4096) + 2 {
                                session.input(4096, OLD);
                            }
                            assert!(session.producer_dropped > FrameCount::ZERO);
                        }
                        Interruption::Input => {
                            for index in 0..96 {
                                let (actual, dry) = session.output(4096);
                                if index == 95 {
                                    assert!(
                                        actual
                                            .iter()
                                            .map(|s| s.to_bits())
                                            .eq(dry.iter().map(|s| s.to_bits()))
                                    );
                                }
                            }
                            assert!(
                                session
                                    .control
                                    .mixed_pcm()
                                    .unwrap()
                                    .monitor_counters()
                                    .silent
                                    > counters.silent
                            );
                            assert_eq!(session.producer_dropped, FrameCount::ZERO);
                        }
                    }
                    assert!(session.control.mixed_pcm().unwrap().first_gap().is_none());
                    let first_fresh = session.original.len();
                    let mut stable = None;
                    for index in 0..160 {
                        let (actual, dry) = session.step(FRESH);
                        let current = (
                            session.control.mixed_pcm().unwrap().monitor_counters(),
                            session.producer_dropped,
                        );
                        if index == 127 {
                            stable = Some(current);
                        }
                        if index >= 128 {
                            for (sample, (actual, dry)) in actual.iter().zip(&dry).enumerate() {
                                assert_eq!(
                                    actual.to_bits(),
                                    mixed(*dry, FRESH[sample % layout.channels()]).to_bits(),
                                    "{input_hz}/{output_hz} {layout:?} {interruption:?} recovery callback {index} sample {sample}"
                                );
                            }
                            assert_eq!(Some(current), stable);
                        }
                    }
                    match session.finish(first_fresh) {
                        MixedPcmStatus::Complete => complete_takes += 1,
                        MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap) => {
                            full_takes += 1
                        }
                        other => panic!("unexpected take outcome: {other:?}"),
                    }
                }
            }
        }
    }
    assert!(
        complete_takes > 0,
        "at least one take must finish without exhausting its storage"
    );
    assert!(
        full_takes > 0,
        "at least one take must exhaust its exact one-second grant"
    );
    assert_eq!(complete_takes + full_takes, 64);
}
