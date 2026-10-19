//! Mono application admission uses the declared terminal node, never callback folding.
use super::*;
use crate::lowering::app::{EngineSwitch, SoftwareSource};
use synth_engine_v2::recording::{
    CaptureOutcome,
    notes::{AuditionTrace, Midi1Input},
};

fn setup(channels: ChannelCount, hz: u32) -> (SongSwitch, EngineSwitch<FakeV1>) {
    let (mut control, audio, _) = switch();
    let mut info = stream(channels);
    info.sample_rate = DeviceSampleRate::new(hz);
    control.set_stream(&info);
    (control, audio)
}
fn render(audio: &mut EngineSwitch<FakeV1>, channels: u16, frames: usize, hz: u32) -> Vec<f32> {
    let mut context = context();
    context.channels = channels;
    context.frames = frames;
    context.sample_rate = DeviceSampleRate::new(hz);
    let mut output = vec![9.0; frames * usize::from(channels)];
    let measured = allocation_counter::measure(|| audio.process(&mut output, &context));
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
    assert!(output.iter().all(|value| value.is_finite()));
    output
}
fn input(control: &mut SongSwitch, source: SoftwareSource, down: bool) {
    control.mixed_input(
        source,
        Midi1Input::from_bytes([
            if down { 0x90 } else { 0x80 },
            62,
            if down { 100 } else { 0 },
        ])
        .unwrap(),
    );
}
fn close(
    control: &mut SongSwitch,
    audio: &mut EngineSwitch<FakeV1>,
    project: &crate::project::ProjectFile,
) {
    control.disable();
    render(audio, 1, 1, 48_000);
    control.poll(|| project.clone());
    assert!(control.is_released());
    assert!(control.last_mixed_retirement().is_some());
    assert!(control.take_notices().is_empty());
}

fn assert_complete_performance(control: &SongSwitch) {
    use synth_engine_v2::stream::MixedBridgeOutcome;
    let recorder = control.mixed_recording().unwrap();
    let ticket = recorder.retained_results().next().unwrap();
    let take = recorder.result(ticket).unwrap();
    assert_eq!(take.effective_outcome(), CaptureOutcome::Complete);
    assert_eq!(take.records().count(), 4);
    let mut onsets = 0;
    let mut releases = 0;
    for record in take.records() {
        let AuditionTrace::SoftwareResolved(packet) = record.audition() else {
            panic!("unsettled raw packet")
        };
        let report = take.software_outcome(packet).unwrap().report().unwrap();
        match report.outcome() {
            MixedBridgeOutcome::NoteOn(Ok(_)) => onsets += 1,
            MixedBridgeOutcome::KeyUp { result: Ok(_), .. } => releases += 1,
            other => panic!("the normal software performance refused sound: {other:?}"),
        }
    }
    assert_eq!((onsets, releases), (2, 2));
}

#[test]
fn mono_mixed_output_equals_terminal_half_sum_with_live_capture_and_stereo_taps() {
    // Copying either channel, changing gain, a stale tap or capture loss falsifies
    // admission. These functional controls make no mono capacity/timing selection.
    for hz in [44_100, 48_000, 96_000, 192_000] {
        let mut project = corpus_project("subtractive-voice");
        project.instruments[0].pan = synth_core::BipolarValue::new(-0.73);
        let (mut mono, mut audio) = setup(ChannelCount::Mono, hz);
        let (mut stereo, mut reference) = setup(ChannelCount::Stereo, hz);
        for control in [&mut mono, &mut stereo] {
            assert!(control.enable_mixed(&project, project.instruments[0].id));
        }
        assert!(
            mono.omissions()
                .iter()
                .any(|notice| notice.contains("MonoOutputFold"))
        );
        assert!(
            !stereo
                .omissions()
                .iter()
                .any(|notice| notice.contains("MonoOutputFold"))
        );
        let mut sounded = false;
        let mut narrowing_differs = false;
        let mut nonzero_stereo_peak = false;
        let mut fresh_reads = 0;
        let mut last_read = None;
        for index in 0..160 {
            for control in [&mut mono, &mut stereo] {
                if index == 8 {
                    assert!(control.mixed_start_recording());
                }
                if index == 16 || index == 48 {
                    for source in [
                        SoftwareSource::ComputerKeyboard,
                        SoftwareSource::OnScreenKeyboard,
                    ] {
                        input(control, source, index == 16);
                    }
                }
                if index == 64 {
                    control.mixed_stop_recording();
                }
                control.poll(|| project.clone());
            }
            let frames = [1, 63, 64, 255, 256, 511, 1024, MAX_CALLBACK_FRAMES][index % 8];
            let actual = render(&mut audio, 1, frames, hz);
            let expected = render(&mut reference, 2, frames, hz);
            let (stereo_frames, remainder) = expected.as_chunks::<2>();
            assert!(remainder.is_empty());
            assert_eq!(actual.len(), stereo_frames.len());
            for (actual, stereo) in actual.iter().zip(stereo_frames) {
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "ADR-0080 rounds the finite half-sum once"
                )]
                let folded = ((f64::from(stereo[0]) + f64::from(stereo[1])) * 0.5) as f32;
                narrowing_differs |= stereo[0].to_bits() != stereo[1].to_bits()
                    && folded.to_bits() != stereo[0].to_bits()
                    && folded.to_bits() != stereo[1].to_bits();
                assert_eq!(actual.to_bits(), folded.to_bits());
            }
            sounded |= actual.iter().any(|value| *value != 0.0);
            let read_id = mono.mixed_load_pressure().unwrap().monitor_read;
            if read_id != last_read {
                last_read = read_id;
                if let Some(read) = mono
                    .mixed_monitor()
                    .filter(|read| read.observation.frames.as_u64() > 0)
                {
                    assert_eq!(Some(read.observation.plan), mono.rendered_plan_id());
                    assert!(!read.observation.ended);
                    assert!(read.observation.frames.as_u64() > 0);
                    let other = stereo.mixed_monitor().expect("paired stereo tap read");
                    assert_eq!(read.peak, other.peak, "the meter remains pre-fold stereo");
                    nonzero_stereo_peak |= read.peak.as_f32() > 0.0;
                    fresh_reads += 1;
                }
            }
        }
        assert!(sounded);
        assert!(
            narrowing_differs,
            "the fixture must distinguish the mean from either channel"
        );
        assert!(nonzero_stereo_peak);
        assert!(fresh_reads > 8);
        assert_complete_performance(&mono);
        for (control, audio, channels) in
            [(&mut mono, &mut audio, 1), (&mut stereo, &mut reference, 2)]
        {
            control.disable();
            render(audio, channels, 1, hz);
            control.poll(|| project.clone());
            assert!(control.is_released());
            assert!(control.retired_mixed_recordings()[0].retirement().is_ok());
        }
    }
}

#[test]
fn mono_mixed_edits_reopen_taps_and_join_across_reset_boundaries() {
    // Sweep both sides of the prepared boundary with irregular callbacks. Returning
    // a fading owner must finish its mono ownership accounting only on control.
    for callbacks in [0, 1, 8, 32, 33, 34, 40, 80] {
        let mut project = corpus_project("subtractive-voice");
        let (mut control, mut audio) = setup(ChannelCount::Mono, 48_000);
        assert!(control.enable_mixed(&project, project.instruments[0].id));
        for _ in 0..40 {
            render(&mut audio, 1, 256, 48_000);
            control.poll(|| project.clone());
        }
        assert!(control.mixed_start_recording());
        render(&mut audio, 1, 256, 48_000);
        control.poll(|| project.clone());
        input(&mut control, SoftwareSource::ComputerKeyboard, true);
        // Compatible master edit retains the sound epoch and must reopen a fresh tap.
        let epoch = control.mixed_load_pressure().unwrap().sound_epoch;
        let before = control.rendered_plan_id().unwrap();
        project.global.master_volume = synth_core::Gain::new(0.37);
        control.project_changed(|| project.clone());
        for _ in 0..48 {
            render(&mut audio, 1, 256, 48_000);
            control.poll(|| project.clone());
        }
        assert_ne!(control.rendered_plan_id(), Some(before));
        assert_eq!(control.mixed_load_pressure().unwrap().sound_epoch, epoch);
        assert!(control.mixed_monitor().is_some_and(|read| !read.observation.ended && read.observation.frames.as_u64() > 0));
        project.instruments[0]
            .patch
            .modules
            .iter_mut()
            .find(|module| module.module_type == synth_core::ModuleType::Envelope)
            .unwrap()
            .parameters
            .insert("attack".to_owned(), crate::patch::ParamValue::Float(0.025));
        control.project_changed(|| project.clone());
        for _ in 0..callbacks {
            render(&mut audio, 1, 255, 48_000);
            control.poll(|| project.clone());
        }
        if callbacks == 80 {
            assert_ne!(control.mixed_load_pressure().unwrap().sound_epoch, epoch);
            assert!(control.mixed_monitor().is_some_and(
                |read| !read.observation.ended && read.observation.frames.as_u64() > 0
            ));
            input(&mut control, SoftwareSource::ComputerKeyboard, false);
            for _ in 0..48 {
                render(&mut audio, 1, 256, 48_000);
                control.poll(|| project.clone());
            }
            control.mixed_stop_recording();
            for _ in 0..16 {
                render(&mut audio, 1, 256, 48_000);
                control.poll(|| project.clone());
            }
            let recorder = control.mixed_recording().unwrap();
            let take = recorder
                .result(recorder.retained_results().next().unwrap())
                .unwrap();
            assert_eq!(take.effective_outcome(), CaptureOutcome::Complete);
            assert_eq!(take.records().count(), 2);
        }
        close(&mut control, &mut audio, &project);
    }
}

#[test]
fn mono_mixed_join_finishes_an_actually_observed_partial_reset_fade() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut audio) = setup(ChannelCount::Mono, 48_000);
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    render(&mut audio, 1, 256, 48_000);
    control.poll(|| project.clone());
    project.instruments[0]
        .patch
        .modules
        .iter_mut()
        .find(|module| module.module_type == synth_core::ModuleType::Envelope)
        .unwrap()
        .parameters
        .insert("attack".to_owned(), crate::patch::ParamValue::Float(0.025));
    control.project_changed(|| project.clone());
    for _ in 0..1100 {
        render(&mut audio, 1, 8, 48_000);
        control.poll(|| project.clone());
        if audio.mixed_reset_fading_for_test() {
            break;
        }
    }
    assert!(
        audio.mixed_reset_fading_for_test(),
        "control must actually encounter the partial fade"
    );
    close(&mut control, &mut audio, &project);
}

#[test]
fn mono_mixed_layout_mismatch_latches_silence_and_compiled_admission_stays_stereo() {
    let project = corpus_project("subtractive-voice");
    for (prepared, wrong) in [(ChannelCount::Mono, 2), (ChannelCount::Stereo, 1)] {
        let (mut control, mut audio) = setup(prepared, 48_000);
        assert!(control.enable_mixed(&project, project.instruments[0].id));
        let channels = prepared.count();
        render(&mut audio, channels, 256, 48_000);
        assert!(control.rendered_plan_id().is_some());
        assert!(
            render(&mut audio, wrong, 256, 48_000)
                .iter()
                .all(|value| *value == 0.0)
        );
        assert_eq!(control.rendered_plan_id(), None);
        assert!(
            render(&mut audio, channels, 256, 48_000)
                .iter()
                .all(|value| *value == 0.0)
        );
        control.poll(|| project.clone());
        assert!(control.needs_disable());
    }
    for channels in [
        ChannelCount::Multi(0),
        ChannelCount::Multi(3),
        ChannelCount::Multi(8),
    ] {
        let (mut control, mut audio) = setup(channels, 48_000);
        assert!(!control.enable_mixed(&project, project.instruments[0].id));
        assert!(
            control
                .take_notices()
                .iter()
                .any(|notice| notice.contains("mono or stereo"))
        );
        assert_eq!(render(&mut audio, 1, 1, 48_000), [V1_LEVEL]);
        assert!(control.is_released());
    }
    let (mut control, _) = setup(ChannelCount::Mono, 48_000);
    assert!(
        !control.enable(&project),
        "EVD-0025 does not select mono compiled capacity"
    );
    assert!(
        control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("stereo only"))
    );
}
