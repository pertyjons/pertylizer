//! Unequal nominal rates must affect only the monitor, never the original take.
use super::*;

fn reference(input_hz: u32, output_hz: u32, layout: ChannelLayout) -> SimulatedAudioInput {
    // Independently calculated from the admitted callback/feedback bounds.
    let window = if input_hz > output_hz {
        (4096 * u64::from(input_hz) * 1001).div_ceil(u64::from(output_hz) * 1000) + 16
    } else {
        4096
    };
    let target = if input_hz > output_hz {
        2 * window
    } else {
        4096
    };
    SimulatedAudioInput::prepare(AudioInputConfig {
        input: OutputFormat {
            rate: SampleRate::new(DeviceSampleRate::new(input_hz).as_f32()).unwrap(),
            layout,
        },
        output: OutputFormat {
            rate: SampleRate::new(DeviceSampleRate::new(output_hz).as_f32()).unwrap(),
            layout,
        },
        clock: SimulatedInputClock::new(
            issue_epoch().unwrap(),
            SampleTime::ZERO,
            InputTick::new(0),
            InputRate::new(FrameCount::new(1), InputTickSpan::new(1)).unwrap(),
            InputTickSpan::new(0),
        ),
        first: InputFrame::new(0),
        chunk_frames: FrameCount::new(window),
        chunk_cells: EventCount::measured(1),
        take_frames: FrameCount::new(1),
        monitor_frames: FrameCount::new(32768.max(target + 2 * window + 4096 + 16)),
        target_frames: FrameCount::new(target),
        bytes: PreparedBytes::measured(16 * 1024 * 1024),
    })
    .unwrap()
}

#[test]
fn all_nominal_pcm_rate_pairs_match_the_monitor_and_preserve_original_samples() {
    for input_hz in [44_100, 48_000, 96_000, 192_000] {
        for output_hz in [44_100, 48_000, 96_000, 192_000] {
            for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
                let project = corpus_project("subtractive-voice");
                let (mut control, mut audio) = setup(output_hz, layout);
                let (mut plain, mut dry) = setup(output_hz, layout);
                let mut input = control
                    .enable_mixed_with_pcm(
                        &project,
                        project.instruments[0].id,
                        config(input_hz, layout),
                    )
                    .unwrap();
                assert!(plain.enable_mixed(&project, project.instruments[0].id));
                let mut monitor = reference(input_hz, output_hz, layout);
                let mut original = Vec::new();
                let mut stamps = Vec::new();
                let mut remainder = 0_u64;
                let mut sounded = false;
                for index in 0..24 {
                    let frames = [4096, 1, 63, 64, 511, 1024, 255, 2048][index % 8];
                    remainder += u64::try_from(frames).unwrap() * u64::from(input_hz);
                    let source_frames = usize::try_from(remainder / u64::from(output_hz)).unwrap();
                    remainder %= u64::from(output_hz);
                    let first = original.len() / layout.channels();
                    let samples = varying_pcm(first, source_frames, layout);
                    for chunk in samples.chunks(4096 * layout.channels()) {
                        let timing = cpal::InputStreamTimestamp {
                            callback: cpal::StreamInstant::from_millis(17),
                            capture: cpal::StreamInstant::from_millis(11),
                        };
                        let measured = allocation_counter::measure(|| {
                            assert!(input.process(chunk, Some(timing)).unwrap().gap.is_none());
                        });
                        assert_eq!((measured.count_total, measured.count_current), (0, 0));
                        stamps.push(Some(timing));
                        stamps.extend(std::iter::repeat_n(
                            None,
                            chunk.len() / layout.channels() - 1,
                        ));
                        // The independently bounded recorder is serviced between input blocks.
                        control.poll(|| project.clone());
                    }
                    if !samples.is_empty() {
                        monitor
                            .input(InputFrame::new(u64::try_from(first).unwrap()), &samples)
                            .unwrap();
                    }
                    original.extend_from_slice(&samples);
                    let mut actual = vec![0.0; frames * layout.channels()];
                    let mut expected = actual.clone();
                    let mut wet = actual.clone();
                    monitor
                        .monitor(AudioBlockMut::new(&mut wet, frames, layout).unwrap())
                        .unwrap();
                    render(&mut audio, &mut actual, frames, output_hz, layout);
                    render(&mut dry, &mut expected, frames, output_hz, layout);
                    for ((actual, dry), wet) in actual.iter().zip(&expected).zip(&wet) {
                        #[allow(
                            clippy::cast_possible_truncation,
                            reason = "finite-range reference sum"
                        )]
                        let expected = if *wet == 0.0 {
                            *dry
                        } else {
                            (f64::from(*dry) + f64::from(*wet) * f64::from(0.1_f32))
                                .clamp(-f64::from(f32::MAX), f64::from(f32::MAX))
                                as f32
                        };
                        assert_eq!(
                            actual.to_bits(),
                            expected.to_bits(),
                            "{input_hz}/{output_hz} {layout:?} callback {index}"
                        );
                        sounded |= *wet != 0.0;
                    }
                    plain.poll(|| project.clone());
                    assert!(!control.needs_disable(), "{:?}", control.take_notices());
                }
                assert!(
                    sounded,
                    "{input_hz}/{output_hz} {layout:?} never left priming"
                );
                assert_eq!(
                    control.mixed_pcm().unwrap().monitor_counters().dropped,
                    FrameCount::ZERO
                );
                assert!(
                    control
                        .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                        .is_ok()
                );
                let capture = control.mixed_pcm().unwrap();
                assert_eq!(capture.status(), MixedPcmStatus::Complete);
                let take = capture.take().unwrap();
                assert_eq!(
                    take.input.rate.as_f32(),
                    DeviceSampleRate::new(input_hz).as_f32()
                );
                assert_eq!(take.input.layout, layout);
                assert!(
                    take.samples()
                        .map(f32::to_bits)
                        .eq(original.iter().map(|s| s.to_bits()))
                );
                assert_eq!(
                    take.report.next.as_u64(),
                    u64::try_from(original.len() / layout.channels()).unwrap()
                );
                for (index, (first, stamp)) in take.source_stamps().enumerate() {
                    assert_eq!(first.as_u64(), u64::try_from(index).unwrap());
                    assert_eq!(stamp, stamps[index]);
                }
            }
        }
    }
}

#[test]
fn unequal_rate_monitor_overload_cannot_change_the_recorded_original() {
    for (input_hz, output_hz) in [(192_000, 44_100), (44_100, 192_000)] {
        let layout = ChannelLayout::Stereo;
        let project = corpus_project("subtractive-voice");
        let (mut control, mut audio) = setup(output_hz, layout);
        let mut input = control
            .enable_mixed_with_pcm(
                &project,
                project.instruments[0].id,
                config(input_hz, layout),
            )
            .unwrap();
        let mut original = Vec::new();
        // No output callback: producer monitor overflow, but service recording.
        for _ in 0..10 {
            let samples = varying_pcm(original.len() / layout.channels(), 4096, layout);
            source(&mut input, &samples);
            original.extend_from_slice(&samples);
            control.poll(|| project.clone());
        }
        render(
            &mut audio,
            &mut vec![0.0; 4096 * layout.channels()],
            4096,
            output_hz,
            layout,
        );
        assert!(!control.needs_disable());
        assert_eq!(
            control.mixed_pcm().unwrap().monitor_counters().dropped,
            FrameCount::ZERO
        );
        assert!(
            control
                .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                .is_ok()
        );
        let capture = control.mixed_pcm().unwrap();
        assert_eq!(capture.status(), MixedPcmStatus::Complete);
        let take = capture.take().unwrap();
        assert_eq!(
            take.report.monitor_dropped,
            FrameCount::new(if input_hz > output_hz { 8192 } else { 32768 })
        );
        assert_eq!(take.report.gap, None);
        assert!(
            take.samples()
                .map(f32::to_bits)
                .eq(original.iter().map(|s| s.to_bits()))
        );
    }
}

#[test]
fn extreme_nominal_pairs_run_on_independently_owned_input_and_output_threads() {
    use std::{sync::mpsc, thread};
    for (input_hz, output_hz) in [(192_000, 44_100), (44_100, 192_000)] {
        for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
            let project = corpus_project("subtractive-voice");
            let (mut control, mut audio) = setup(output_hz, layout);
            let mut input = control
                .enable_mixed_with_pcm(
                    &project,
                    project.instruments[0].id,
                    config(input_hz, layout),
                )
                .unwrap();
            let (commands, source_commands) = mpsc::sync_channel(1);
            let (done, source_done) = mpsc::sync_channel(1);
            let source_thread = thread::spawn(move || {
                let samples = vec![0.25; 4096 * layout.channels()];
                while let Some(frames) = source_commands.recv().unwrap() {
                    source(&mut input, &samples[..frames * layout.channels()]);
                    done.send(()).unwrap();
                }
                input.stop(MixedPcmStop::Finished)
            });
            let (outputs, output_commands) = mpsc::sync_channel(1);
            let (done, output_done) = mpsc::sync_channel(1);
            let audio_thread = thread::spawn(move || {
                let mut output = vec![0.0; 4096 * layout.channels()];
                while let Some(frames) = output_commands.recv().unwrap() {
                    render(
                        &mut audio,
                        &mut output[..frames * layout.channels()],
                        frames,
                        output_hz,
                        layout,
                    );
                    assert!(
                        output[..frames * layout.channels()]
                            .iter()
                            .all(|s| s.is_finite())
                    );
                    done.send(()).unwrap();
                }
                audio
            });
            let mut remainder = 0_u64;
            let mut total_input = 0_u64;
            let mut halfway_silence = FrameCount::ZERO;
            for index in 0..2048 {
                let frames = [4096, 1, 63, 255, 1024, 2048, 64, 511][index % 8];
                remainder += u64::try_from(frames).unwrap() * u64::from(input_hz);
                let mut source_frames = usize::try_from(remainder / u64::from(output_hz)).unwrap();
                remainder %= u64::from(output_hz);
                total_input += u64::try_from(source_frames).unwrap();
                // Step the independent owners, servicing control between input blocks.
                // Barriers are outside callbacks; this is nominal-rate replay, not drift evidence.
                while source_frames > 0 {
                    let count = source_frames.min(4096);
                    commands.send(Some(count)).unwrap();
                    source_done.recv().unwrap();
                    control.poll(|| project.clone());
                    source_frames -= count;
                }
                outputs.send(Some(frames)).unwrap();
                output_done.recv().unwrap();
                let capture = control.mixed_pcm().unwrap();
                assert!(capture.buffered_monitor_frames().as_u64() <= 100_000);
                assert_eq!(capture.monitor_counters().dropped, FrameCount::ZERO);
                if index == 1023 {
                    halfway_silence = capture.monitor_counters().silent;
                }
                assert!(!control.needs_disable(), "{:?}", control.take_notices());
            }
            assert_eq!(
                control.mixed_pcm().unwrap().monitor_counters().silent,
                halfway_silence
            );
            commands.send(None).unwrap();
            outputs.send(None).unwrap();
            let token = source_thread.join().unwrap();
            let _audio = audio_thread.join().unwrap();
            assert!(control.complete_mixed_pcm(token).is_ok());
            let capture = control.mixed_pcm().unwrap();
            assert_eq!(
                capture.status(),
                MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap)
            );
            let take = capture.take().unwrap();
            assert_eq!(take.frames().as_u64(), u64::from(input_hz));
            assert_eq!(take.report.gap, Some(InputFrame::new(u64::from(input_hz))));
            assert_eq!(take.report.next.as_u64(), total_input);
            assert_eq!(take.report.monitor_dropped, FrameCount::ZERO);
            assert!(take.samples().all(|sample| sample == 0.25));
        }
    }
}

#[test]
fn fixed_input_chunks_at_two_phases_do_not_drop_or_starve_after_warmup() {
    for (input_hz, output_hz) in [
        (192_000, 44_100),
        (192_000, 48_000),
        (44_100, 192_000),
        (44_100, 48_000),
    ] {
        for source_chunk in [3000_usize, 4096] {
            for phase in [0, source_chunk - 1] {
                let layout = ChannelLayout::Stereo;
                let project = corpus_project("subtractive-voice");
                let (mut control, mut audio) = setup(output_hz, layout);
                let mut input = control
                    .enable_mixed_with_pcm(
                        &project,
                        project.instruments[0].id,
                        config(input_hz, layout),
                    )
                    .unwrap();
                let samples = vec![0.25; source_chunk * layout.channels()];
                let mut remainder = u64::try_from(phase).unwrap() * u64::from(output_hz);
                let mut total = 0_u64;
                let mut halfway_silence = FrameCount::ZERO;
                for index in 0..2048 {
                    let frames = [4096, 1, 63, 255, 1024, 2048, 64, 511][index % 8];
                    remainder += u64::try_from(frames).unwrap() * u64::from(input_hz);
                    let period = u64::try_from(source_chunk).unwrap() * u64::from(output_hz);
                    while remainder >= period {
                        source(&mut input, &samples);
                        control.poll(|| project.clone());
                        total += u64::try_from(source_chunk).unwrap();
                        remainder -= period;
                    }
                    render(
                        &mut audio,
                        &mut vec![0.0; frames * layout.channels()],
                        frames,
                        output_hz,
                        layout,
                    );
                    let capture = control.mixed_pcm().unwrap();
                    assert_eq!(
                        capture.monitor_counters().dropped,
                        FrameCount::ZERO,
                        "{input_hz}/{output_hz}, source {source_chunk}, phase {phase}, callback {index}"
                    );
                    if index == 1023 {
                        halfway_silence = capture.monitor_counters().silent;
                    }
                    assert!(!control.needs_disable(), "{:?}", control.take_notices());
                }
                assert_eq!(
                    control.mixed_pcm().unwrap().monitor_counters().silent,
                    halfway_silence
                );
                assert!(
                    control
                        .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                        .is_ok()
                );
                let take = control.mixed_pcm().unwrap().take().unwrap();
                assert_eq!(take.report.next.as_u64(), total);
                assert_eq!(take.report.monitor_dropped, FrameCount::ZERO);
                assert_eq!(take.report.gap, Some(InputFrame::new(u64::from(input_hz))));
                assert_eq!(take.frames().as_u64(), u64::from(input_hz));
                assert!(take.samples().all(|sample| sample == 0.25));
            }
        }
    }
}
