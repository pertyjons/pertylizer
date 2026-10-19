//! Independent callbacks with nominally equal rates and deterministic +/-488 ppm source drift.
use super::*;
use std::{sync::mpsc, thread};
const DRIFT_CYCLES: usize = 65_536;

#[test]
fn independent_pcm_threads_bound_drift_and_preserve_the_original_take_prefix() {
    for hz in [48_000, 192_000] {
        for (layout, drift) in [(ChannelLayout::Mono, -1_isize), (ChannelLayout::Stereo, 1)] {
            let project = corpus_project("subtractive-voice");
            let (mut control, mut audio) = setup(hz, layout);
            let mut input = control
                .enable_mixed_with_pcm(&project, project.instruments[0].id, config(hz, layout))
                .unwrap();
            let (input_send, input_commands) = mpsc::sync_channel::<Option<usize>>(1);
            let (source_done, input_receive) = mpsc::sync_channel(1);
            let source_thread = thread::spawn(move || {
                let samples: Vec<_> = (0..257 * layout.channels())
                    .map(|n| {
                        if layout == ChannelLayout::Stereo && n % 2 == 1 {
                            -0.125
                        } else {
                            0.25
                        }
                    })
                    .collect();
                while let Some(frames) = input_commands.recv().unwrap() {
                    source(&mut input, &samples[..frames * layout.channels()]);
                    source_done.send(()).unwrap();
                }
                input.stop(MixedPcmStop::Finished)
            });
            let (output_send, output_commands) = mpsc::sync_channel::<bool>(1);
            let (audio_done, output_receive) = mpsc::sync_channel(1);
            let audio_thread = thread::spawn(move || {
                let mut output = vec![0.0; 256 * layout.channels()];
                while output_commands.recv().unwrap() {
                    render(&mut audio, &mut output, 256, hz, layout);
                    assert!(output.iter().all(|value| value.is_finite()));
                    audio_done.send(()).unwrap();
                }
                audio
            });
            let mut halfway_silence = FrameCount::ZERO;
            // 8192 source frames of cumulative drift exceeds the initial 4096-frame
            // target. A fixed-ratio monitor must starve or break the 8192 bound.
            let mut source_frames = 0_usize;
            for index in 0..DRIFT_CYCLES {
                let frames = if index % 8 == 0 {
                    256_usize.checked_add_signed(drift).unwrap()
                } else {
                    256
                };
                source_frames += frames;
                // Start independently; ordering inside the two bounded callbacks is real.
                input_send.send(Some(frames)).unwrap();
                output_send.send(true).unwrap();
                input_receive.recv().unwrap();
                output_receive.recv().unwrap();
                control.poll(|| project.clone());
                assert!(!control.needs_disable(), "{:?}", control.take_notices());
                let capture = control.mixed_pcm().unwrap();
                assert!(capture.buffered_monitor_frames().as_u64() <= 8192);
                assert_eq!(capture.monitor_counters().dropped, FrameCount::ZERO);
                if index == DRIFT_CYCLES / 2 - 1 {
                    halfway_silence = capture.monitor_counters().silent;
                }
            }
            assert!(
                source_frames.abs_diff(DRIFT_CYCLES * 256) > 4096,
                "actual source drift must exceed the initial monitor target"
            );
            assert_eq!(
                control.mixed_pcm().unwrap().monitor_counters().silent,
                halfway_silence,
                "an admitted equal-nominal-rate drift case must not starve after warmup"
            );
            input_send.send(None).unwrap();
            output_send.send(false).unwrap();
            let token = source_thread.join().unwrap();
            let mut audio = audio_thread.join().unwrap();
            assert!(control.complete_mixed_pcm(token).is_ok());
            let capture = control.mixed_pcm().unwrap();
            assert_eq!(
                capture.status(),
                MixedPcmStatus::Interrupted(MixedPcmInterruption::CaptureGap)
            );
            let take = capture.take().unwrap();
            assert_eq!(
                take.report.next.as_u64(),
                u64::try_from(source_frames).unwrap()
            );
            assert_eq!(take.frames(), FrameCount::new(u64::from(hz)));
            assert_eq!(take.report.gap, Some(InputFrame::new(u64::from(hz))));
            assert_eq!(take.report.monitor_dropped, FrameCount::ZERO);
            for (index, sample) in take.samples().enumerate() {
                assert_eq!(
                    sample,
                    if layout == ChannelLayout::Stereo && index % 2 == 1 {
                        -0.125
                    } else {
                        0.25
                    }
                );
            }
            control.disable();
            render(
                &mut audio,
                &mut vec![0.0; 64 * layout.channels()],
                64,
                hz,
                layout,
            );
            control.poll(|| project.clone());
            assert_eq!(control.retired_mixed_recordings().len(), 1);
            assert_eq!(
                control.retired_mixed_recordings()[0]
                    .pcm()
                    .unwrap()
                    .take()
                    .unwrap()
                    .frames(),
                FrameCount::new(u64::from(hz))
            );
        }
    }
}
