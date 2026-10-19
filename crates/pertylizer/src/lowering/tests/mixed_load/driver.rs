//! Stepped real-thread ownership. Queue waits and test work are outside callbacks.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Checked,
    CheckedSolo,
    Timed,
}
struct Reply {
    elapsed: Option<u64>,
    nonzero: bool,
    silent: bool,
}
pub(super) struct Run {
    pub(super) durations: BTreeMap<usize, Vec<u64>>,
    pub(super) callbacks: usize,
    pub(super) frames: u64,
    pub(super) nonzero: bool,
    pub(super) samples_sha256: String,
}
pub(super) struct Driver {
    pub(super) control: SongSwitch,
    pub(super) reference: Option<SongSwitch>,
    send: mpsc::SyncSender<Option<usize>>,
    receive: mpsc::Receiver<Reply>,
    worker: thread::JoinHandle<String>,
    run: Run,
    pub(super) last_silent: bool,
}
fn process(
    audio: &mut EngineSwitch<FakeV1>,
    output: &mut [f32],
    context: &AudioCallbackContext,
    mode: Mode,
) -> Option<u64> {
    match mode {
        Mode::Checked | Mode::CheckedSolo => {
            let measured = allocation_counter::measure(|| audio.process(output, context));
            assert_eq!((measured.count_total, measured.count_current), (0, 0));
            None
        }
        Mode::Timed => {
            let start = Instant::now();
            audio.process(output, context);
            Some(u64::try_from(start.elapsed().as_nanos()).unwrap())
        }
    }
}
fn worker(
    mut audio: EngineSwitch<FakeV1>,
    mut reference: Option<EngineSwitch<FakeV1>>,
    rate: DeviceSampleRate,
    mode: Mode,
    commands: mpsc::Receiver<Option<usize>>,
    replies: mpsc::SyncSender<Reply>,
) -> String {
    let mut output = vec![0.0; MAX_CALLBACK_FRAMES * 2];
    let mut plain = vec![0.0; MAX_CALLBACK_FRAMES * 2];
    let mut digest = Sha256::new();
    while let Some(frames) = commands.recv().unwrap() {
        let mut context = context();
        context.frames = frames;
        context.sample_rate = rate;
        let output = &mut output[..frames * 2];
        output.fill(9.0);
        let elapsed = process(&mut audio, output, &context, mode);
        if let Some(reference) = &mut reference {
            let plain = &mut plain[..frames * 2];
            plain.fill(9.0);
            let measured = process(reference, plain, &context, Mode::Checked);
            assert!(measured.is_none());
            assert!(
                output
                    .iter()
                    .zip(plain.iter())
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "combined recording/monitoring changed samples"
            );
        }
        assert!(output.iter().all(|value| value.is_finite()));
        for value in output.iter() {
            digest.update(value.to_bits().to_le_bytes());
        }
        replies
            .send(Reply {
                elapsed,
                nonzero: output.iter().any(|value| *value != 0.0),
                silent: output.iter().all(|value| *value == 0.0),
            })
            .unwrap();
    }
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
impl Driver {
    pub(super) fn new(rate: DeviceSampleRate, mode: Mode) -> Self {
        let mut info = stream(ChannelCount::Stereo);
        info.sample_rate = rate;
        let (mut control, audio, _) = switch();
        control.set_stream(&info);
        let (reference, plain) = if mode == Mode::Checked {
            let (mut reference, plain, _) = switch();
            reference.set_stream(&info);
            reference.mixed_set_monitoring(false);
            (Some(reference), Some(plain))
        } else {
            (None, None)
        };
        let (send, commands) = mpsc::sync_channel(1);
        let (replies, receive) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || worker(audio, plain, rate, mode, commands, replies));
        Self {
            control,
            reference,
            send,
            receive,
            worker,
            last_silent: true,
            run: Run {
                durations: BTreeMap::new(),
                callbacks: 0,
                frames: 0,
                nonzero: false,
                samples_sha256: String::new(),
            },
        }
    }
    pub(super) fn start_take(
        &mut self,
        project: &crate::project::ProjectFile,
        coverage: &mut Coverage,
    ) {
        let before = self.control.mixed_load_pressure().unwrap().dispatch;
        assert!(self.control.mixed_start_recording());
        // Buffered subquantum callbacks need not advance the observed engine clock.
        // Same-frame input precedes the arm; wait for actual capture-start progress.
        for _ in 0..8 {
            self.step(project, true, coverage);
            if self.control.mixed_load_pressure().unwrap().dispatch > before {
                return;
            }
        }
        panic!("the real callback failed to reach the armed capture window");
    }
    pub(super) fn each(&mut self, mut action: impl FnMut(&mut SongSwitch)) {
        action(&mut self.control);
        if let Some(reference) = &mut self.reference {
            action(reference);
            // Enablement creates a fresh default-on monitor. Always disable its
            // consumer before any reference callback is allowed to render.
            reference.mixed_set_monitoring(false);
        }
    }
    pub(super) fn callback(&mut self) {
        let frames = PARTITIONS[self.run.callbacks % PARTITIONS.len()];
        self.send.send(Some(frames)).unwrap();
        let reply = self.receive.recv().unwrap();
        self.run.callbacks += 1;
        self.run.frames += u64::try_from(frames).unwrap();
        self.run.nonzero |= reply.nonzero && self.control.mixed_active();
        self.last_silent = reply.silent;
        if let Some(elapsed) = reply.elapsed {
            self.run.durations.entry(frames).or_default().push(elapsed);
        }
    }
    pub(super) fn step(
        &mut self,
        project: &crate::project::ProjectFile,
        poll: bool,
        coverage: &mut Coverage,
    ) {
        if poll {
            self.each(|control| control.poll(|| project.clone()));
            sample(&self.control, coverage);
        }
        self.callback();
        assert!(
            !self.control.needs_disable(),
            "{:?}",
            self.control.take_notices()
        );
    }
    pub(super) fn finish(mut self) -> Run {
        self.send.send(None).unwrap();
        self.run.samples_sha256 = self.worker.join().unwrap();
        self.run
    }
}
