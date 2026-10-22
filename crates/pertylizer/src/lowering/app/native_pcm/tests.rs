use super::*;
use std::sync::mpsc;
use synth_core::audio::{ChannelCount, StreamInfo};

enum Step {
    Float(Vec<f32>),
    Signed(Vec<i16>),
    Signed24(Vec<cpal::I24>),
    Error(cpal::ErrorKind),
    Panic,
    Exit,
    Stop,
}
struct Driver {
    steps: mpsc::Sender<Step>,
    done: mpsc::Receiver<()>,
    joined: Arc<AtomicBool>,
}
impl Driver {
    fn send(&self, step: Step) {
        self.steps.send(step).unwrap();
        self.done.recv().unwrap();
    }
}
struct FakeStream {
    steps: mpsc::Sender<Step>,
    worker: Option<std::thread::JoinHandle<()>>,
    joined: Arc<AtomicBool>,
    period: cpal::FrameCount,
    play_fails: bool,
}
impl BackendStream for FakeStream {
    fn play(&self) -> Result<(), NativePcmError> {
        if self.play_fails {
            Err(error("injected play refusal"))
        } else {
            Ok(())
        }
    }
    fn period(&self) -> Result<cpal::FrameCount, NativePcmError> {
        Ok(self.period)
    }
}
impl Drop for FakeStream {
    fn drop(&mut self) {
        // The worker may already have unwound. A disconnected sender is harmless here.
        // Receiver destruction can precede thread termination. Join below still
        // fences it; disconnection itself needs no second stop message.
        self.steps.send(Step::Stop).unwrap_or(());
        let _panic_observed = self.worker.take().unwrap().join();
        self.joined.store(true, Ordering::Release);
    }
}
fn stamp() -> cpal::InputStreamTimestamp {
    cpal::InputStreamTimestamp {
        callback: cpal::StreamInstant::from_millis(10),
        capture: cpal::StreamInstant::from_millis(7),
    }
}
fn no_heap(action: impl FnOnce()) {
    let measured = allocation_counter::measure(action);
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
}
/// Deliver host data to the production data closure as CPAL's typed adapter does:
/// a format that differs from the stream's sample type panics on the worker.
fn host<T: NativeSample>(
    data: &mut impl FnMut(&[T], &cpal::InputCallbackInfo),
    samples: &dyn std::any::Any,
) {
    let typed = samples
        .downcast_ref::<Vec<T>>()
        .expect("host supplied incorrect sample type");
    let info = cpal::InputCallbackInfo::new(stamp());
    no_heap(|| data(typed, &info));
}
struct FakeOpener {
    callback: Callback,
    signals: Arc<Signals>,
    period: cpal::FrameCount,
    play_fails: bool,
}
impl SampleOpener for FakeOpener {
    type Output = (Box<dyn BackendStream>, Driver);
    fn open<T: NativeSample>(self) -> Self::Output {
        let Self {
            callback,
            signals,
            period,
            play_fails,
        } = self;
        let (steps, receive) = mpsc::channel();
        let (done, completed) = mpsc::channel();
        let joined = Arc::new(AtomicBool::new(false));
        let worker = std::thread::spawn(move || {
            let mut data = callback.into_data::<T>();
            while let Ok(step) = receive.recv() {
                match step {
                    Step::Float(samples) => host(&mut data, &samples),
                    Step::Signed(samples) => host(&mut data, &samples),
                    Step::Signed24(samples) => host(&mut data, &samples),
                    Step::Error(kind) => {
                        no_heap(|| signals.backend_error(kind));
                        if kind == cpal::ErrorKind::DeviceNotAvailable {
                            done.send(()).unwrap();
                            break;
                        }
                    }
                    Step::Panic => panic!("injected native worker unwind"),
                    Step::Exit => break,
                    Step::Stop => break,
                }
                done.send(()).unwrap();
            }
            // Dropping the closure is the callback's only destruction path.
            no_heap(|| drop(data));
        });
        (
            Box::new(FakeStream {
                steps: steps.clone(),
                worker: Some(worker),
                joined: Arc::clone(&joined),
                period,
                play_fails,
            }),
            Driver {
                steps,
                done: completed,
                joined,
            },
        )
    }
}
fn fake(
    callback: Callback,
    signals: Arc<Signals>,
    kind: SampleKind,
    period: cpal::FrameCount,
    play_fails: bool,
) -> (Box<dyn BackendStream>, Driver) {
    kind.open(FakeOpener {
        callback,
        signals,
        period,
        play_fails,
    })
}
struct V1;
impl AudioProcessor for V1 {
    fn process(&mut self, output: &mut [f32], _: &AudioCallbackContext) {
        output.fill(0.25);
    }
}
fn fixture() -> (
    SongSwitch,
    EngineSwitch<V1>,
    crate::project::ProjectFile,
    MixedPcmConfig,
) {
    fixture_with(ChannelCount::Stereo)
}
/// The mixed PCM source requires the input layout to match the output profile.
fn fixture_with(
    channels: ChannelCount,
) -> (
    SongSwitch,
    EngineSwitch<V1>,
    crate::project::ProjectFile,
    MixedPcmConfig,
) {
    let (mut control, audio) = wrap(V1);
    control.set_stream(&StreamInfo {
        sample_rate: DeviceSampleRate::DVD_QUALITY,
        buffer_size: BufferSize::MEDIUM,
        channels,
        output_latency: std::time::Duration::ZERO,
        input_latency: None,
    });
    let project = crate::project::ProjectFile::load(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus/v2-reference/projects/subtractive-voice.ptz"),
    )
    .unwrap();
    let config = MixedPcmConfig::new(
        DeviceSampleRate::DVD_QUALITY,
        ChannelLayout::Stereo,
        FrameCount::new(1024),
    )
    .unwrap();
    (control, audio, project, config)
}
fn install(
    control: &mut SongSwitch,
    project: &crate::project::ProjectFile,
    config: MixedPcmConfig,
    kind: SampleKind,
) -> Driver {
    let mut driver = None;
    control
        .enable_native_using(
            project,
            project.instruments[0].id,
            config,
            |input, capture| {
                NativePcmOwner::build_with(input, capture, |callback, signals| {
                    let (stream, handle) = fake(callback, signals, kind, 128, false);
                    driver = Some(handle);
                    Ok(stream)
                })
            },
        )
        .unwrap();
    driver.unwrap()
}
fn samples(control: &SongSwitch) -> Vec<f32> {
    control
        .mixed_pcm()
        .unwrap()
        .take()
        .unwrap()
        .samples()
        .collect()
}

#[test]
fn signed_input_preserves_original_samples_stamps_and_clean_stop_without_heap() {
    let (mut control, _audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Signed16);
    let original = [-32768, -16384, 0, 32767, 8192, -8192];
    driver.send(Step::Signed(original.to_vec()));
    control.stop_native_pcm();
    assert!(driver.joined.load(Ordering::Acquire));
    assert!(control.is_active());
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Complete
    );
    assert_eq!(
        samples(&control),
        original.map(|value| f32::from(value) / 32768.0)
    );
    let stamps = control
        .mixed_pcm()
        .unwrap()
        .take()
        .unwrap()
        .source_stamps()
        .collect::<Vec<_>>();
    assert_eq!(stamps.len(), 3);
    assert_eq!(stamps[0].1, Some(stamp()));
    assert_eq!(stamps[1].1, None);
    assert_eq!(stamps[2].1, None);
    assert!(control.native_pcm_status().unwrap().callback_closed);
}

#[test]
fn realtime_denial_is_diagnostic_but_xrun_and_device_loss_stop_admission() {
    for (kind, interruption) in [
        (cpal::ErrorKind::Xrun, MixedPcmInterruption::SourceFault),
        (
            cpal::ErrorKind::DeviceNotAvailable,
            MixedPcmInterruption::DeviceLost,
        ),
    ] {
        let (mut control, _audio, project, config) = fixture();
        let driver = install(&mut control, &project, config, SampleKind::Float);
        driver.send(Step::Error(cpal::ErrorKind::RealtimeDenied));
        driver.send(Step::Float(vec![0.5; 64]));
        assert!(!control.native_pcm_status().unwrap().source_fault);
        driver.send(Step::Error(kind));
        if kind == cpal::ErrorKind::DeviceNotAvailable {
            assert!(driver.done.recv().is_err());
        } else {
            driver.send(Step::Float(vec![0.75; 64]));
        }
        control.poll_native_pcm();
        assert!(driver.joined.load(Ordering::Acquire));
        assert!(control.native_pcm_status().unwrap().realtime_denied);
        assert_eq!(
            control.mixed_pcm().unwrap().status(),
            MixedPcmStatus::Interrupted(interruption)
        );
        assert_eq!(samples(&control), vec![0.5; 64]);
    }
}

#[test]
fn native_failures_never_publish_a_prepared_install() {
    for mode in 0..4 {
        let (mut control, _audio, project, config) = fixture();
        let mut driver = None;
        let result = control.enable_native_using(
            &project,
            project.instruments[0].id,
            config,
            |input, capture| {
                NativePcmOwner::build_with(input, capture, |callback, signals| {
                    if mode == 0 {
                        drop(callback);
                        return Err(error("build failed"));
                    }
                    if mode == 1 {
                        panic!("injected builder panic");
                    }
                    let (stream, handle) = fake(
                        callback,
                        signals,
                        SampleKind::Float,
                        if mode == 2 { 4097 } else { 128 },
                        mode == 3,
                    );
                    driver = Some(handle);
                    Ok(stream)
                })
            },
        );
        assert!(result.is_err());
        assert!(control.latest_plan.is_none());
        assert!(!control.is_active());
        assert!(control.commands.is_empty());
        assert!(control.native_pcm.is_none());
        if let Some(driver) = driver {
            assert!(driver.joined.load(Ordering::Acquire));
        }
    }
}

#[test]
fn native_snapshot_lineage_cannot_be_relabelled_during_build() {
    for change_at in 0..3 {
        let (mut control, _audio, project, config) = fixture();
        let source = synth_engine::EngineState::new();
        control.track_identity_source(Arc::clone(&source));
        let original = source.shared_graph.identity_lineage();
        let mut driver = None;
        control
            .enable_native_from_using(
                || {
                    if change_at == 1 {
                        source.shared_graph.clear();
                    }
                    project.clone()
                },
                project.instruments[0].id,
                config,
                |input, capture| {
                    if change_at == 2 {
                        source.shared_graph.clear();
                    }
                    NativePcmOwner::build_with(input, capture, |callback, signals| {
                        let (stream, handle) =
                            fake(callback, signals, SampleKind::Float, 128, false);
                        driver = Some(handle);
                        Ok(stream)
                    })
                },
            )
            .unwrap();
        assert_eq!(
            control.identity_lineage,
            if change_at == 1 { None } else { original }
        );
        assert_eq!(
            control.lineage_allows(source.shared_graph.identity_lineage()),
            change_at == 0
        );
        assert!(!control.native_pcm_available());
        assert!(control.native_pcm_owned());
        assert!(
            control
                .native_pcm_start_refusal()
                .unwrap()
                .contains("Stop the current input")
        );
        control.stop_native_pcm();
        assert!(driver.unwrap().joined.load(Ordering::Acquire));
        assert!(!control.native_pcm_owned());
        // Playback still owns its installed session after the independent input stop.
        assert!(control.mixed_active());
        assert!(!control.native_pcm_available());
    }
}

#[test]
fn released_switch_with_an_unmatched_native_token_cannot_start_another_input() {
    let (mut control, _audio, project, config) = fixture();
    assert!(control.native_pcm_available());
    let (mut other, _other_audio, _, _) = fixture();
    let input = other
        .enable_mixed_with_pcm(&project, project.instruments[0].id, config)
        .unwrap();
    control.native_pcm_token = Some(input.stop(MixedPcmStop::Finished));
    assert!(control.is_released());
    assert!(control.native_pcm_owned());
    assert!(!control.native_pcm_available());
    assert!(
        control
            .native_pcm_start_refusal()
            .unwrap()
            .contains("capture return")
    );
    let token = control.native_pcm_token.take().unwrap();
    assert!(other.complete_mixed_pcm(token).is_ok());
    assert!(control.native_pcm_available());
}

/// A signed 24-bit code in CPAL's 32-bit I24 container. ALSA S24 leaves the high
/// byte unspecified, so a host may deliver it sign-extended or zero-extended.
fn signed24(code: i32, sign_extended: bool) -> cpal::I24 {
    cpal::I24::new_unchecked(if sign_extended {
        code
    } else {
        code & 0x00FF_FFFF
    })
}

#[test]
fn signed24_input_normalizes_endpoints_midpoints_and_sign_extension_without_heap() {
    let (mut control, _audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Signed24);
    // Expected values are independent of the conversion: f32::EPSILON is 2^-23.
    let cases = [
        (signed24(-8_388_608, true), -1.0),
        (signed24(-8_388_608, false), -1.0),
        (signed24(8_388_607, true), 1.0 - f32::EPSILON),
        (signed24(0, true), 0.0),
        (signed24(1, true), f32::EPSILON),
        (signed24(-1, true), -f32::EPSILON),
        (signed24(-1, false), -f32::EPSILON),
        (signed24(4_194_304, true), 0.5),
        (signed24(-4_194_304, true), -0.5),
        (signed24(-4_194_304, false), -0.5),
        // Unspecified high bytes that disagree with bit 23 are ignored.
        (cpal::I24::new_unchecked(0x7F00_0001), f32::EPSILON),
        (cpal::I24::new_unchecked(0x5AFF_FFFF), -f32::EPSILON),
    ];
    driver.send(Step::Signed24(cases.map(|(raw, _)| raw).to_vec()));
    control.stop_native_pcm();
    assert!(driver.joined.load(Ordering::Acquire));
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Complete
    );
    let status = control.native_pcm_status().unwrap();
    assert!(status.callback_closed && !status.return_failed && !status.source_fault);
    assert_eq!(
        samples(&control)
            .iter()
            .map(|sample| sample.to_bits())
            .collect::<Vec<_>>(),
        cases.map(|(_, expected)| expected.to_bits()).to_vec()
    );
    let stamps = control
        .mixed_pcm()
        .unwrap()
        .take()
        .unwrap()
        .source_stamps()
        .collect::<Vec<_>>();
    assert_eq!(stamps.len(), cases.len() / 2);
    assert_eq!(stamps[0].1, Some(stamp()));
    assert!(stamps[1..].iter().all(|stamp| stamp.1.is_none()));
}

#[test]
fn each_accepted_kind_opens_the_stream_with_the_queried_sample_type() {
    struct FormatOf;
    impl SampleOpener for FormatOf {
        type Output = cpal::SampleFormat;
        fn open<T: NativeSample>(self) -> Self::Output {
            <T as cpal::SizedSample>::FORMAT
        }
    }
    for format in [
        cpal::SampleFormat::F32,
        cpal::SampleFormat::I16,
        cpal::SampleFormat::I24,
    ] {
        assert_eq!(
            SampleKind::from_format(format).unwrap().open(FormatOf),
            format
        );
    }
}

#[test]
fn host_data_in_another_format_is_a_visible_callback_fault() {
    // Controls the fake host: a stream opened as i16 cannot receive I24 data.
    let (mut control, _audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Signed16);
    driver.send(Step::Signed(vec![8192; 64]));
    driver
        .steps
        .send(Step::Signed24(vec![signed24(0, true); 64]))
        .unwrap();
    assert!(driver.done.recv().is_err());
    control.poll_native_pcm();
    assert!(driver.joined.load(Ordering::Acquire));
    assert!(control.native_pcm_status().unwrap().callback_panicked);
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceFault)
    );
    assert_eq!(samples(&control), vec![0.25; 64]);
}

/// Deterministic host data covering the full code range, with its expected PCM.
fn host_samples(format: cpal::SampleFormat, first: usize, count: usize) -> (Step, Vec<f32>) {
    let indices = first..first + count;
    match format {
        cpal::SampleFormat::I24 => {
            let codes = indices
                .clone()
                .map(|n| i32::try_from((n as i64 * 2_654_435) % 16_777_216 - 8_388_608).unwrap());
            (
                Step::Signed24(
                    codes
                        .clone()
                        .zip(indices)
                        .map(|(code, n)| signed24(code, n % 2 == 0))
                        .collect(),
                ),
                codes
                    .map(|code| (f64::from(code) / 8_388_608.0) as f32)
                    .collect(),
            )
        }
        _ => {
            let codes = indices
                .map(|n| i16::try_from((n as i64 * 40_503) % 65_536 - 32_768).unwrap())
                .collect::<Vec<_>>();
            let expected = codes
                .iter()
                .map(|&code| (f64::from(code) / 32_768.0) as f32)
                .collect::<Vec<_>>();
            if format == cpal::SampleFormat::I16 {
                (Step::Signed(codes), expected)
            } else {
                (Step::Float(expected.clone()), expected)
            }
        }
    }
}

#[test]
fn one_second_default_configuration_retains_exactly_the_queried_rate() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        for (channels, layout, output) in [
            (1, ChannelLayout::Mono, ChannelCount::Mono),
            (2, ChannelLayout::Stereo, ChannelCount::Stereo),
        ] {
            for (format, kind) in [
                (cpal::SampleFormat::I16, SampleKind::Signed16),
                (cpal::SampleFormat::F32, SampleKind::Float),
                (cpal::SampleFormat::I24, SampleKind::Signed24),
            ] {
                let default = cpal::SupportedStreamConfig::new(
                    channels,
                    rate,
                    cpal::SupportedBufferSize::Unknown,
                    format,
                );
                let config =
                    NativePcmDevice::prepare_one_second_configuration(&default, BufferSize::MEDIUM)
                        .unwrap();
                assert_eq!(config.kind, kind);
                assert_eq!(
                    config.pcm().native_format(),
                    (DeviceSampleRate::new(rate), layout)
                );
                let (mut control, _audio, project, _) = fixture_with(output);
                let driver = install(&mut control, &project, config.pcm(), config.kind);
                let width = usize::from(channels);
                let total = usize::try_from(rate).unwrap() + 1;
                let mut expected = Vec::with_capacity(total * width);
                let mut sent = 0;
                while sent != total {
                    let frames = (total - sent).min(1024);
                    let (step, values) = host_samples(format, sent * width, frames * width);
                    driver.send(step);
                    expected.extend(values);
                    control.poll_native_pcm();
                    sent += frames;
                }
                assert!(
                    control.native_pcm.is_none(),
                    "the one-second limit must stop input without a manual stop"
                );
                assert!(driver.joined.load(Ordering::Acquire));
                let status = control.native_pcm_status().unwrap();
                assert!(status.callback_closed);
                assert!(!status.return_failed && !status.source_fault && !status.callback_panicked);
                let capture = control.mixed_pcm().unwrap();
                assert_eq!(
                    capture.status(),
                    MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap)
                );
                assert_eq!(capture.first_gap().unwrap().as_u64(), u64::from(rate));
                let take = capture.take().unwrap();
                assert_eq!(take.frames(), FrameCount::new(u64::from(rate)));
                expected.truncate(usize::try_from(rate).unwrap() * width);
                assert!(
                    take.samples()
                        .map(f32::to_bits)
                        .eq(expected.iter().map(|value| value.to_bits())),
                    "{rate} Hz, {channels} channel(s), {format}: raw PCM changed"
                );
            }
        }
    }
}

#[test]
fn unsupported_default_configurations_are_refused_without_substitution() {
    for format in [
        cpal::SampleFormat::I8,
        cpal::SampleFormat::I32,
        cpal::SampleFormat::I64,
        cpal::SampleFormat::U8,
        cpal::SampleFormat::U16,
        cpal::SampleFormat::U24,
        cpal::SampleFormat::U32,
        cpal::SampleFormat::U64,
        cpal::SampleFormat::F64,
        cpal::SampleFormat::DsdU8,
        cpal::SampleFormat::DsdU16,
        cpal::SampleFormat::DsdU32,
    ] {
        let default =
            cpal::SupportedStreamConfig::new(2, 48_000, cpal::SupportedBufferSize::Unknown, format);
        let Err(refusal) =
            NativePcmDevice::prepare_one_second_configuration(&default, BufferSize::MEDIUM)
        else {
            panic!("{format} must not be accepted");
        };
        assert!(
            refusal
                .to_string()
                .contains(&format!("default input format {format} is unsupported")),
            "{refusal}"
        );
    }
    for (channels, rate, format) in [
        (3, 48_000, cpal::SampleFormat::F32),
        (3, 48_000, cpal::SampleFormat::I24),
        (2, 22_050, cpal::SampleFormat::F32),
        (2, 22_050, cpal::SampleFormat::I24),
    ] {
        let default = cpal::SupportedStreamConfig::new(
            channels,
            rate,
            cpal::SupportedBufferSize::Unknown,
            format,
        );
        assert!(
            NativePcmDevice::prepare_one_second_configuration(&default, BufferSize::MEDIUM)
                .is_err()
        );
    }
}

#[test]
fn retained_session_limit_and_destroyed_processor_have_actionable_start_refusals() {
    let (mut control, mut audio, project, config) = fixture();
    for _ in 0..SLOTS {
        assert!(control.native_pcm_available());
        let driver = install(&mut control, &project, config, SampleKind::Float);
        driver.send(Step::Float(vec![0.25; 64]));
        output(&mut audio);
        control.disable();
        control.poll(|| project.clone());
        output(&mut audio);
        control.poll(|| project.clone());
        assert!(control.is_released());
    }
    assert_eq!(control.retired_mixed_recordings().len(), SLOTS);
    assert!(!control.native_pcm_available());
    assert!(
        control
            .native_pcm_start_refusal()
            .unwrap()
            .contains("Discard retained sessions")
    );
    control.discard_retired_mixed_recordings();
    assert!(control.native_pcm_available());
    drop(audio);
    assert!(!control.native_pcm_available());
    assert!(
        control
            .native_pcm_start_refusal()
            .unwrap()
            .contains("output processor was destroyed")
    );
}

#[test]
fn controller_destruction_fences_native_worker_before_other_owners_drop() {
    let (mut control, audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Signed16);
    driver.send(Step::Signed(vec![8192; 128]));
    drop(control);
    assert!(driver.joined.load(Ordering::Acquire));
    drop(audio);
}

#[test]
fn worker_unwind_is_a_visible_source_fault() {
    let (mut control, _audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Float);
    driver.send(Step::Float(vec![0.5; 64]));
    driver.steps.send(Step::Panic).unwrap();
    assert!(driver.done.recv().is_err());
    control.poll_native_pcm();
    assert!(driver.joined.load(Ordering::Acquire));
    assert!(control.native_pcm_status().unwrap().callback_panicked);
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceFault)
    );
    assert_eq!(samples(&control), vec![0.5; 64]);
}

#[test]
fn capacity_stop_preserves_the_first_excluded_frame() {
    let (mut control, _audio, project, _) = fixture();
    let config = MixedPcmConfig::new(
        DeviceSampleRate::DVD_QUALITY,
        ChannelLayout::Stereo,
        FrameCount::new(96),
    )
    .unwrap();
    let driver = install(&mut control, &project, config, SampleKind::Signed16);
    driver.send(Step::Signed(vec![8192; 256]));
    control.poll_native_pcm();
    assert!(driver.joined.load(Ordering::Acquire));
    let capture = control.mixed_pcm().unwrap();
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap)
    );
    assert_eq!(capture.first_gap().unwrap().as_u64(), 96);
    assert_eq!(capture.take().unwrap().frames(), FrameCount::new(96));
}

#[test]
fn recording_ring_overflow_stops_even_before_the_take_limit() {
    let (mut control, _audio, project, _) = fixture();
    let config = MixedPcmConfig::new(
        DeviceSampleRate::DVD_QUALITY,
        ChannelLayout::Stereo,
        FrameCount::new(48_000),
    )
    .unwrap();
    let driver = install(&mut control, &project, config, SampleKind::Signed16);
    // The original-recording ring holds 8192 frames. Withhold cold service.
    for _ in 0..3 {
        driver.send(Step::Signed(vec![8192; 4096 * 2]));
    }
    driver.send(Step::Signed(vec![16384; 64]));
    control.poll_native_pcm();
    assert!(driver.joined.load(Ordering::Acquire));
    let capture = control.mixed_pcm().unwrap();
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap)
    );
    assert_eq!(capture.first_gap().unwrap().as_u64(), 8192);
    assert_eq!(capture.take().unwrap().frames(), FrameCount::new(8192));
    assert!(
        capture
            .take()
            .unwrap()
            .samples()
            .all(|sample| sample == 0.25)
    );
}

#[test]
fn processor_destruction_drives_native_shutdown_on_poll() {
    let (mut control, audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Float);
    driver.send(Step::Float(vec![0.5; 64]));
    drop(audio);
    control.poll(|| project.clone());
    assert!(driver.joined.load(Ordering::Acquire));
    assert!(control.native_pcm.is_none());
}

#[test]
fn native_lease_prevents_callback_reclamation_after_both_session_owners_disappear() {
    let (mut control, audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Float);
    let mut native = control.native_pcm.take().unwrap();
    drop(control);
    drop(audio);
    // Callback admission and callback Drop are measured by the fake worker even
    // though neither application control nor output owner still retains storage.
    driver.send(Step::Float(vec![0.5; 64]));
    let (token, status) = native.finish().unwrap();
    assert!(driver.joined.load(Ordering::Acquire));
    assert!(status.callback_closed);
    drop(token);
}

fn output(audio: &mut EngineSwitch<V1>) {
    let mut samples = [0.0; 128];
    no_heap(|| {
        audio.process(
            &mut samples,
            &AudioCallbackContext {
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                frames: 64,
                channels: 2,
                stream_time: 0.0,
                sample_position: 0,
                output_latency: synth_core::Seconds::ZERO,
            },
        )
    });
}

#[test]
fn disable_joins_input_and_a_later_session_can_install() {
    let (mut control, mut audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Float);
    driver.send(Step::Float(vec![0.5; 64]));
    output(&mut audio);
    control.disable();
    control.poll(|| project.clone());
    assert!(driver.joined.load(Ordering::Acquire));
    output(&mut audio);
    control.poll(|| project.clone());
    assert!(control.is_released());
    let next = install(&mut control, &project, config, SampleKind::Float);
    control.stop_native_pcm();
    assert!(next.joined.load(Ordering::Acquire));
}

#[test]
fn command_ring_refusal_joins_native_without_changing_publication() {
    let (mut control, _audio, project, config) = fixture();
    // Occupy the actual bounded command ring without publishing controller metadata.
    while !control.commands.is_full() {
        let mut prepared = control
            .prepare_mixed_owner(&project, project.instruments[0].id, None)
            .unwrap();
        control
            .commands
            .try_push(SwitchCommand::InstallMixed(
                prepared.publication.install,
                prepared.audio,
            ))
            .ok()
            .unwrap();
        drop(prepared.input.take());
    }
    let mut driver = None;
    assert!(
        control
            .enable_native_using(
                &project,
                project.instruments[0].id,
                config,
                |input, capture| {
                    NativePcmOwner::build_with(input, capture, |callback, signals| {
                        let (stream, handle) =
                            fake(callback, signals, SampleKind::Float, 128, false);
                        driver = Some(handle);
                        Ok(stream)
                    })
                }
            )
            .is_err()
    );
    assert!(driver.unwrap().joined.load(Ordering::Acquire));
    assert!(control.latest_plan.is_none());
    assert!(!control.is_active());
    assert!(control.native_pcm.is_none());
}

#[test]
fn adapter_allocation_fits_its_charge_inside_the_pcm_grant() {
    struct InlineStream {
        _callback: Callback,
    }
    impl BackendStream for InlineStream {
        fn play(&self) -> Result<(), NativePcmError> {
            Ok(())
        }
        fn period(&self) -> Result<cpal::FrameCount, NativePcmError> {
            Ok(128)
        }
    }
    let (control, _audio, project, config) = fixture();
    let mut prepared = control
        .prepare_mixed_owner(&project, project.instruments[0].id, Some(config))
        .unwrap();
    let input = prepared.input.take().unwrap();
    let capture = prepared.control.pcm_mut().unwrap();
    let before = capture.prepared_bytes().get();
    let mut native = None;
    let allocated = allocation_counter::measure(|| {
        native = Some(
            NativePcmOwner::build_with(input, capture, |callback, _| {
                Ok(Box::new(InlineStream {
                    _callback: callback,
                }))
            })
            .unwrap(),
        );
    });
    // This includes the adapter's return-ring allocation, Signals Arc and an
    // inline callback holder larger than CPAL's outer stream box. Native backend
    // internal/system allocations are explicitly host-owned, not this charge.
    assert!(std::mem::size_of::<cpal::Stream>() <= std::mem::size_of::<InlineStream>());
    assert!(allocated.bytes_total <= OVERHEAD.get());
    assert_eq!(capture.prepared_bytes().get() - before, OVERHEAD.get());
    assert!(capture.prepared_bytes().get() <= capture.bytes_reserved().get());
    let (token, _) = native.as_mut().unwrap().finish().unwrap();
    assert!(prepared.control.complete_pcm(token.unwrap()).is_ok());
}

#[test]
fn unsolicited_normal_exit_is_a_fault_and_lost_keeps_earlier_fault_diagnostics() {
    for lost in [false, true] {
        let (mut control, _audio, project, config) = fixture();
        let driver = install(&mut control, &project, config, SampleKind::Float);
        driver.send(Step::Float(vec![0.5; 64]));
        if lost {
            driver.send(Step::Error(cpal::ErrorKind::Xrun));
            driver.send(Step::Error(cpal::ErrorKind::DeviceNotAvailable));
        } else {
            driver.steps.send(Step::Exit).unwrap();
        }
        assert!(driver.done.recv().is_err());
        control.poll_native_pcm();
        let status = control.native_pcm_status().unwrap();
        assert!(status.source_fault);
        assert_eq!(status.device_lost, lost);
        assert_eq!(
            control.mixed_pcm().unwrap().status(),
            MixedPcmStatus::Interrupted(if lost {
                MixedPcmInterruption::DeviceLost
            } else {
                MixedPcmInterruption::SourceFault
            })
        );
    }
}

#[test]
fn unmatched_terminal_token_is_retained_retried_and_blocks_a_new_install() {
    let (mut control, _audio, project, config) = fixture();
    let driver = install(&mut control, &project, config, SampleKind::Float);
    driver.send(Step::Float(vec![0.5; 64]));
    let matching = control.mixed.take().unwrap();
    control.stop_native_pcm();
    assert!(control.native_pcm_token.is_some());
    control.poll_native_pcm();
    assert!(control.native_pcm_token.is_some());
    let refusal = control
        .enable_native_using(&project, project.instruments[0].id, config, |_, _| {
            panic!("pending terminal token must refuse before native construction")
        })
        .unwrap_err();
    assert!(refusal.contains("previous native input"));
    control.mixed = Some(matching);
    control.poll_native_pcm();
    assert!(control.native_pcm_token.is_none());
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Complete
    );
    assert_eq!(samples(&control), vec![0.5; 64]);
}

#[test]
fn failed_terminal_send_keeps_an_explicit_source_destroyed_prefix() {
    let (mut control, _audio, project, config) = fixture();
    let mut foreign = control
        .prepare_mixed_owner(&project, project.instruments[0].id, Some(config))
        .unwrap();
    let foreign_token = foreign.input.take().unwrap().stop(MixedPcmStop::Finished);
    let mut driver = None;
    control
        .enable_native_using(
            &project,
            project.instruments[0].id,
            config,
            |input, capture| {
                NativePcmOwner::build_with(input, capture, |mut callback, signals| {
                    callback.returned.try_push(foreign_token).ok().unwrap();
                    let (stream, handle) = fake(callback, signals, SampleKind::Float, 128, false);
                    driver = Some(handle);
                    Ok(stream)
                })
            },
        )
        .unwrap();
    driver.unwrap().send(Step::Float(vec![0.5; 64]));
    control.stop_native_pcm();
    control.poll(|| project.clone());
    assert!(control.native_pcm_status().unwrap().return_failed);
    assert!(control.native_pcm_token.is_some());
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceDestroyed)
    );
    assert_eq!(samples(&control), vec![0.5; 64]);
    // Even the injected foreign token was kept intact rather than discarded.
    assert!(
        foreign
            .control
            .complete_pcm(control.native_pcm_token.take().unwrap())
            .is_ok()
    );
}

fn detached(
    control: &mut SongSwitch,
    project: &crate::project::ProjectFile,
    config: MixedPcmConfig,
) -> Arc<std::sync::Mutex<Option<Callback>>> {
    struct BrokenBackend;
    impl BackendStream for BrokenBackend {
        fn play(&self) -> Result<(), NativePcmError> {
            Ok(())
        }
        fn period(&self) -> Result<cpal::FrameCount, NativePcmError> {
            Ok(128)
        }
    }
    let retained = Arc::new(std::sync::Mutex::new(None));
    control
        .enable_native_using(
            project,
            project.instruments[0].id,
            config,
            |input, capture| {
                NativePcmOwner::build_with(input, capture, |callback, _| {
                    *retained.lock().unwrap() = Some(callback);
                    Ok(Box::new(BrokenBackend))
                })
            },
        )
        .unwrap();
    retained
}

#[test]
fn missing_acknowledgement_is_visible_retained_and_retried_without_duplicate_notices() {
    let (mut control, _audio, project, config) = fixture();
    let retained = detached(&mut control, &project, config);
    retained
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .deliver(&[0.5_f32; 64], stamp());
    control.stop_native_pcm();
    assert!(control.native_pcm_status().unwrap().shutdown_pending);
    assert!(control.native_pcm.is_some());
    assert_eq!(
        control
            .take_notices()
            .iter()
            .filter(|notice| notice.contains("shutdown is pending"))
            .count(),
        1
    );
    control.poll_native_pcm();
    assert!(control.take_notices().is_empty());
    let mut callback = retained.lock().unwrap().take().unwrap();
    no_heap(|| callback.deliver(&[0.75_f32; 64], stamp()));
    no_heap(|| drop(callback));
    control.poll_native_pcm();
    assert!(control.native_pcm.is_none());
    assert!(!control.native_pcm_status().unwrap().shutdown_pending);
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Complete
    );
    assert_eq!(samples(&control), vec![0.5; 64]);
}

#[test]
fn violated_destruction_contract_quarantines_roots_even_when_the_controller_drops() {
    let (mut control, audio, project, config) = fixture();
    let retained = detached(&mut control, &project, config);
    let signals = Arc::downgrade(
        &control
            .native_pcm
            .as_ref()
            .unwrap()
            .roots
            .as_ref()
            .unwrap()
            .signals,
    );
    drop(control);
    drop(audio);
    let callback = retained.lock().unwrap().take().unwrap();
    no_heap(|| drop(callback));
    // Intentional bounded quarantine under a violated host contract lasts for
    // this test process. The forgotten Roots keep both storage Arcs, SourceLife,
    // diagnostics and the return ring, rather than inventing a native fence.
    assert!(signals.upgrade().is_some());
}
