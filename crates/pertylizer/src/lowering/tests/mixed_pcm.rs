//! Actual mixed application PCM attachment, independent from raw note capture and taps.
use super::*;
use crate::lowering::app::{
    EngineSwitch, MixedPcmConfig, MixedPcmInput, MixedPcmInterruption, MixedPcmStatus,
    MixedPcmStop, SoftwareSource,
};
use synth_engine_v2::{
    host::{
        OutputFormat,
        audio_input::{AudioInputConfig, InputFrame, SimulatedAudioInput},
        input::{InputRate, InputTick, InputTickSpan, SimulatedInputClock},
    },
    quantities::{ChannelLayout, EventCount, PreparedBytes, SampleRate},
    recording::{CaptureOutcome, notes::Midi1Input},
    render::AudioBlockMut,
    time::{FrameCount, SampleTime, issue_epoch},
};
fn setup(hz: u32, layout: ChannelLayout) -> (SongSwitch, EngineSwitch<FakeV1>) {
    let (mut control, audio, _) = switch();
    let mut info = stream(if layout == ChannelLayout::Mono {
        ChannelCount::Mono
    } else {
        ChannelCount::Stereo
    });
    info.sample_rate = DeviceSampleRate::new(hz);
    control.set_stream(&info);
    (control, audio)
}
fn config(hz: u32, layout: ChannelLayout) -> MixedPcmConfig {
    MixedPcmConfig::new(
        DeviceSampleRate::new(hz),
        layout,
        FrameCount::new(u64::from(hz)),
    )
    .unwrap()
}
fn render(
    audio: &mut EngineSwitch<FakeV1>,
    out: &mut [f32],
    frames: usize,
    hz: u32,
    layout: ChannelLayout,
) {
    let mut ctx = context();
    ctx.frames = frames;
    ctx.channels = if layout == ChannelLayout::Mono { 1 } else { 2 };
    ctx.sample_rate = DeviceSampleRate::new(hz);
    let measured = allocation_counter::measure(|| audio.process(out, &ctx));
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
}
fn source(input: &mut MixedPcmInput, samples: &[f32]) {
    let measured = allocation_counter::measure(|| {
        assert!(input.process(samples, None).unwrap().gap.is_none())
    });
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
}
fn note(control: &mut SongSwitch, down: bool) {
    for (source, key) in [
        (SoftwareSource::ComputerKeyboard, 62),
        (SoftwareSource::OnScreenKeyboard, 69),
    ] {
        control.mixed_input(
            source,
            Midi1Input::from_bytes([
                if down { 0x90 } else { 0x80 },
                key,
                if down { 100 } else { 0 },
            ])
            .unwrap(),
        );
    }
}
fn oracle(hz: u32, layout: ChannelLayout) -> SimulatedAudioInput {
    let format = OutputFormat {
        rate: SampleRate::new(DeviceSampleRate::new(hz).as_f32()).unwrap(),
        layout,
    };
    SimulatedAudioInput::prepare(AudioInputConfig {
        input: format,
        output: format,
        clock: SimulatedInputClock::new(
            issue_epoch().unwrap(),
            SampleTime::ZERO,
            InputTick::new(0),
            InputRate::new(FrameCount::new(1), InputTickSpan::new(1)).unwrap(),
            InputTickSpan::new(0),
        ),
        first: InputFrame::new(0),
        chunk_frames: FrameCount::new(4096),
        chunk_cells: EventCount::measured(1),
        take_frames: FrameCount::new(1),
        monitor_frames: FrameCount::new(32768),
        target_frames: FrameCount::new(4096),
        bytes: PreparedBytes::measured(16 * 1024 * 1024),
    })
    .unwrap()
}
fn varying_pcm(first: usize, frames: usize, layout: ChannelLayout) -> Vec<f32> {
    let mut samples = Vec::with_capacity(frames * layout.channels());
    for frame in first..first + frames {
        let value = f32::from(u16::try_from(frame % 257).unwrap()) / 1024.0 - 0.125;
        samples.push(if frame % 17 == 0 { -0.0 } else { value });
        if layout == ChannelLayout::Stereo {
            samples.push(-value * 0.5 + 0.03125);
        }
    }
    samples
}
#[test]
fn pcm_mixed_output_matches_independent_monitor_plus_dry_at_four_rates_both_layouts() {
    for hz in [44_100, 48_000, 96_000, 192_000] {
        for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
            let project = corpus_project("subtractive-voice");
            let (mut control, mut audio) = setup(hz, layout);
            let (mut plain, mut dry) = setup(hz, layout);
            let mut input = control
                .enable_mixed_with_pcm(&project, project.instruments[0].id, config(hz, layout))
                .unwrap();
            assert!(plain.enable_mixed(&project, project.instruments[0].id));
            let mut reference = oracle(hz, layout);
            let mut original = Vec::new();
            let mut wet_sounded = false;
            for index in 0..32 {
                for owner in [&mut control, &mut plain] {
                    if index == 2 {
                        assert!(owner.mixed_start_recording());
                    }
                    if index == 8 || index == 16 {
                        note(owner, index == 8);
                    }
                    if index == 24 {
                        owner.mixed_stop_recording();
                    }
                    owner.poll(|| project.clone());
                }
                let frames = [1, 63, 64, 255, 256, 511, 1024, 4096][index % 8];
                let samples = varying_pcm(original.len() / layout.channels(), frames, layout);
                source(&mut input, &samples);
                let first =
                    InputFrame::new(u64::try_from(original.len() / layout.channels()).unwrap());
                reference.input(first, &samples).unwrap();
                original.extend_from_slice(&samples);
                let mut actual = vec![9.0; samples.len()];
                let mut expected = vec![9.0; samples.len()];
                let mut wet = vec![9.0; samples.len()];
                reference
                    .monitor(AudioBlockMut::new(&mut wet, frames, layout).unwrap())
                    .unwrap();
                render(&mut audio, &mut actual, frames, hz, layout);
                render(&mut dry, &mut expected, frames, hz, layout);
                for ((a, b), wet) in actual.iter().zip(&expected).zip(&wet) {
                    #[allow(
                        clippy::cast_possible_truncation,
                        reason = "reference sum is explicitly bounded to finite f32 range"
                    )]
                    let mixed = if *wet == 0.0 {
                        *b
                    } else {
                        (f64::from(*b) + f64::from(*wet) * f64::from(0.1_f32))
                            .clamp(-f64::from(f32::MAX), f64::from(f32::MAX))
                            as f32
                    };
                    assert_eq!(a.to_bits(), mixed.to_bits());
                    wet_sounded |= *wet != 0.0;
                }
            }
            assert!(
                wet_sounded,
                "the independent monitor must actually leave priming"
            );
            assert!(
                control
                    .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                    .is_ok()
            );
            assert_eq!(
                control.mixed_pcm().unwrap().status(),
                MixedPcmStatus::Complete
            );
            let take = control.mixed_pcm().unwrap().take().unwrap();
            assert!(
                take.samples()
                    .map(f32::to_bits)
                    .eq(original.iter().map(|sample| sample.to_bits()))
            );
            for (index, (first, stamp)) in take.source_stamps().enumerate() {
                assert_eq!(first.as_u64(), u64::try_from(index).unwrap());
                assert!(stamp.is_none());
            }
            control.poll(|| project.clone());
            let recorder = control.mixed_recording().unwrap();
            let ticket = recorder.retained_results().next().unwrap();
            assert_eq!(
                recorder.result(ticket).unwrap().effective_outcome(),
                CaptureOutcome::Complete
            );
            assert_eq!(recorder.result(ticket).unwrap().records().count(), 4);
        }
    }
}
#[test]
fn pcm_source_closure_survives_missing_final_callback_and_refuses_foreign_tokens() {
    let project = corpus_project("subtractive-voice");
    let (mut control, audio) = setup(48_000, ChannelLayout::Stereo);
    let mut input = control
        .enable_mixed_with_pcm(
            &project,
            project.instruments[0].id,
            config(48_000, ChannelLayout::Stereo),
        )
        .unwrap();
    source(&mut input, &[0.25; 128]);
    // No audio callback ever adopts the queued owner. Destruction is not a native fence.
    drop(audio);
    control.poll(|| project.clone());
    assert_eq!(control.retired_mixed_recordings().len(), 1);
    assert!(control.retired_mixed_recordings()[0].retirement().is_err());
    control.discard_retired_mixed_recordings();
    assert_eq!(control.retired_mixed_recordings().len(), 1);
    let pending = control.retired_mixed_recordings()[0].recording().session();
    assert!(control.take_retired_mixed_recording(pending).is_none());
    assert!(
        control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("transfer refused"))
    );
    assert!(input.process(&[0.0; 128], None).is_err());
    let (mut other, audio) = setup(48_000, ChannelLayout::Stereo);
    let other_input = other
        .enable_mixed_with_pcm(
            &project,
            project.instruments[0].id,
            config(48_000, ChannelLayout::Stereo),
        )
        .unwrap();
    let token = input.stop(MixedPcmStop::DeviceLost);
    let token = match other.complete_mixed_pcm(token) {
        Err(token) => token,
        Ok(()) => panic!("foreign source token accepted"),
    };
    assert!(control.complete_mixed_pcm(token).is_ok());
    let pcm = control.retired_mixed_recordings()[0].pcm().unwrap();
    assert_eq!(
        pcm.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::DeviceLost)
    );
    assert_eq!(
        pcm.take().unwrap().samples().collect::<Vec<_>>(),
        vec![0.25; 128]
    );
    assert!(
        other
            .complete_mixed_pcm(other_input.stop(MixedPcmStop::Finished))
            .is_ok()
    );
    drop(audio);
    control.discard_retired_mixed_recordings();
    assert!(control.retired_mixed_recordings().is_empty());
}
#[test]
fn pcm_source_drop_and_control_stall_keep_the_exact_original_prefix() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut audio) = setup(192_000, ChannelLayout::Mono);
    let mut input = control
        .enable_mixed_with_pcm(
            &project,
            project.instruments[0].id,
            config(192_000, ChannelLayout::Mono),
        )
        .unwrap();
    let block = [0.5; 4096];
    source(&mut input, &block);
    source(&mut input, &block);
    assert_eq!(
        input.process(&block, None).unwrap().gap,
        Some(InputFrame::new(8192))
    );
    control.disable();
    assert!(
        input.process(&block, None).is_err(),
        "closure cannot wait for an audio callback"
    );
    render(&mut audio, &mut [0.0; 64], 64, 192_000, ChannelLayout::Mono);
    control.poll(|| project.clone());
    assert_eq!(control.retired_mixed_recordings().len(), 1);
    control.discard_retired_mixed_recordings();
    assert_eq!(control.retired_mixed_recordings().len(), 1);
    let measured = allocation_counter::measure(|| drop(input));
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
    control.poll(|| project.clone());
    let pcm = control.retired_mixed_recordings()[0].pcm().unwrap();
    assert_eq!(
        pcm.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceDestroyed)
    );
    let take = pcm.take().unwrap();
    assert_eq!(take.frames(), FrameCount::new(8192));
    assert_eq!(take.report.gap, Some(InputFrame::new(8192)));
    assert!(take.samples().all(|sample| sample == 0.5));
}
#[test]
fn pcm_only_results_hold_all_four_places_and_layout_mismatches_refuse() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut audio) = setup(48_000, ChannelLayout::Mono);
    assert!(
        control
            .enable_mixed_with_pcm(
                &project,
                project.instruments[0].id,
                config(48_000, ChannelLayout::Stereo)
            )
            .is_err()
    );
    for _ in 0..4 {
        let mut input = control
            .enable_mixed_with_pcm(
                &project,
                project.instruments[0].id,
                config(48_000, ChannelLayout::Mono),
            )
            .unwrap();
        source(&mut input, &[0.25; 64]);
        assert!(
            control
                .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                .is_ok()
        );
        control.disable();
        render(&mut audio, &mut [0.0; 64], 64, 48_000, ChannelLayout::Mono);
        control.poll(|| project.clone());
    }
    assert_eq!(control.retired_mixed_recordings().len(), 4);
    assert!(
        control
            .enable_mixed_with_pcm(
                &project,
                project.instruments[0].id,
                config(48_000, ChannelLayout::Mono)
            )
            .is_err()
    );
    let session = control.retired_mixed_recordings()[0].recording().session();
    let moved = control.take_retired_mixed_recording(session).unwrap();
    assert_eq!(
        moved.pcm().unwrap().take().unwrap().frames(),
        FrameCount::new(64)
    );
    assert!(
        control
            .enable_mixed_with_pcm(
                &project,
                project.instruments[0].id,
                config(48_000, ChannelLayout::Mono)
            )
            .is_ok()
    );
}

#[path = "mixed_pcm_threads.rs"]
mod threaded;

fn feed(
    control: &mut SongSwitch,
    audio: &mut EngineSwitch<FakeV1>,
    input: &mut MixedPcmInput,
    project: &crate::project::ProjectFile,
    value: f32,
    original: &mut Vec<f32>,
) {
    for _ in 0..48 {
        let samples = [value; 256];
        source(input, &samples);
        original.extend_from_slice(&samples);
        render(audio, &mut [0.0; 256], 256, 48_000, ChannelLayout::Mono);
        control.poll(|| project.clone());
        assert!(!control.needs_disable(), "{:?}", control.take_notices());
    }
}
#[test]
fn pcm_source_identity_and_original_samples_survive_compatible_and_reset_edits() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut audio) = setup(48_000, ChannelLayout::Mono);
    let mut input = control
        .enable_mixed_with_pcm(
            &project,
            project.instruments[0].id,
            config(48_000, ChannelLayout::Mono),
        )
        .unwrap();
    let mut original = Vec::new();
    feed(
        &mut control,
        &mut audio,
        &mut input,
        &project,
        0.125,
        &mut original,
    );
    let epoch = control.mixed_load_pressure().unwrap().sound_epoch;
    let first_plan = control.rendered_plan_id().unwrap();
    project.global.master_volume = synth_core::Gain::new(0.37);
    control.project_changed(|| project.clone());
    feed(
        &mut control,
        &mut audio,
        &mut input,
        &project,
        0.25,
        &mut original,
    );
    assert_eq!(control.mixed_load_pressure().unwrap().sound_epoch, epoch);
    assert_ne!(control.rendered_plan_id(), Some(first_plan));
    let second_plan = control.rendered_plan_id().unwrap();
    project.instruments[0]
        .patch
        .modules
        .iter_mut()
        .find(|module| module.module_type == synth_core::ModuleType::Envelope)
        .unwrap()
        .parameters
        .insert("attack".to_owned(), crate::patch::ParamValue::Float(0.025));
    control.project_changed(|| project.clone());
    feed(
        &mut control,
        &mut audio,
        &mut input,
        &project,
        0.5,
        &mut original,
    );
    assert_ne!(control.mixed_load_pressure().unwrap().sound_epoch, epoch);
    assert_ne!(control.rendered_plan_id(), Some(second_plan));
    assert!(
        control
            .mixed_monitor()
            .is_some_and(|read| !read.observation.ended)
    );
    assert!(
        control
            .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
            .is_ok()
    );
    let capture = control.mixed_pcm().unwrap();
    assert_eq!(capture.status(), MixedPcmStatus::Complete);
    assert_eq!(
        capture.take().unwrap().samples().collect::<Vec<_>>(),
        original
    );
    for (index, (first, _)) in capture.take().unwrap().source_stamps().enumerate() {
        assert_eq!(first.as_u64(), u64::try_from(index).unwrap());
    }
}
#[test]
fn pcm_preflight_failure_silences_output_without_advancing_the_plan_or_edit() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut audio) = setup(48_000, ChannelLayout::Mono);
    let mut input = control
        .enable_mixed_with_pcm(
            &project,
            project.instruments[0].id,
            config(48_000, ChannelLayout::Mono),
        )
        .unwrap();
    source(&mut input, &[0.25; 64]);
    render(&mut audio, &mut [0.0; 64], 64, 48_000, ChannelLayout::Mono);
    control.poll(|| project.clone());
    let clock = control.mixed_load_pressure().unwrap().dispatch;
    project.global.master_volume = synth_core::Gain::new(0.37);
    control.project_changed(|| project.clone());
    let pending = audio.mixed_pending_operation_for_test().unwrap();
    assert!(
        !pending.0 && pending.1 > 0,
        "the edit must really be queued"
    );
    assert!(audio.pcm_fault_for_test());
    let mut malformed = [9.0; 64];
    render(&mut audio, &mut malformed, 64, 48_000, ChannelLayout::Mono);
    assert_eq!(
        audio.mixed_pending_operation_for_test(),
        Some(pending),
        "PCM failure must leave the owning edit untouched"
    );
    assert!(malformed.iter().all(|sample| *sample == 0.0));
    assert_eq!(control.rendered_plan_id(), None);
    assert_eq!(control.mixed_load_pressure().unwrap().dispatch, clock);
    assert!(input.process(&[0.0; 64], None).is_err());
    assert!(
        control
            .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
            .is_ok()
    );
    assert_eq!(
        control.mixed_pcm().unwrap().status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SessionEnded)
    );
}

#[test]
fn empty_pcm_output_callbacks_preserve_source_and_subsequent_playback() {
    let project = corpus_project("subtractive-voice");
    for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
        let (mut control, mut audio) = setup(48_000, layout);
        let mut input = control
            .enable_mixed_with_pcm(&project, project.instruments[0].id, config(48_000, layout))
            .unwrap();
        let mut out = vec![0.0; 64 * layout.channels()];
        source(&mut input, &out);
        render(&mut audio, &mut out, 64, 48_000, layout);
        control.poll(|| project.clone());
        let before = control.mixed_load_pressure().unwrap().dispatch;
        render(&mut audio, &mut [], 0, 48_000, layout);
        assert_eq!(control.mixed_load_pressure().unwrap().dispatch, before);
        source(&mut input, &out);
        render(&mut audio, &mut out, 64, 48_000, layout);
        control.poll(|| project.clone());
        assert!(!control.needs_disable());
        assert!(control.rendered_plan_id().is_some());
        assert!(
            control
                .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                .is_ok()
        );
        assert_eq!(
            control.mixed_pcm().unwrap().status(),
            MixedPcmStatus::Complete
        );
    }
}
#[test]
fn explicit_source_stop_before_session_closure_remains_complete_after_retirement() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut audio) = setup(48_000, ChannelLayout::Mono);
    let mut input = control
        .enable_mixed_with_pcm(
            &project,
            project.instruments[0].id,
            config(48_000, ChannelLayout::Mono),
        )
        .unwrap();
    source(&mut input, &[0.25; 64]);
    let token = input.stop(MixedPcmStop::Finished);
    control.disable();
    assert!(
        control.complete_mixed_pcm(token).is_ok(),
        "retiring control must accept its source token without another callback"
    );
    render(&mut audio, &mut [0.0; 64], 64, 48_000, ChannelLayout::Mono);
    control.poll(|| project.clone());
    assert_eq!(
        control.retired_mixed_recordings()[0]
            .pcm()
            .unwrap()
            .status(),
        MixedPcmStatus::Complete
    );
}

#[path = "mixed_pcm_rates.rs"]
mod rates;

#[path = "mixed_pcm_recovery.rs"]
mod recovery;
