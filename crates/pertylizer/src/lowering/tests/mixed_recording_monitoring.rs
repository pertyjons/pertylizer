//! Actual application integration, with independent audible and raw-capture outcomes.
use super::*;
use crate::lowering::app::{EngineSwitch, SoftwareSource};
use synth_engine_v2::{
    recording::notes::{AuditionTrace, CaptureInputOrigin, Midi1Input, NoteMapping},
    recording::{CaptureOutcome, TakeReservation},
    stream::MixedBridgeOutcome,
    time::TimeSource,
};

fn input(control: &mut SongSwitch, source: SoftwareSource, key: u8, down: bool) {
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
fn advance(
    control: &mut SongSwitch,
    processor: &mut EngineSwitch<FakeV1>,
    project: &crate::project::ProjectFile,
    count: usize,
) {
    for _ in 0..count {
        callback(processor);
        control.poll(|| project.clone());
    }
}
fn take(control: &SongSwitch) -> TakeReservation {
    control
        .mixed_recording()
        .unwrap()
        .retained_results()
        .next()
        .unwrap()
}
fn close(
    control: &mut SongSwitch,
    processor: &mut EngineSwitch<FakeV1>,
    project: &crate::project::ProjectFile,
) {
    control.disable();
    callback(processor);
    control.poll(|| project.clone());
    assert!(control.is_released());
}

#[test]
fn both_keyboards_record_arrival_input_even_when_sound_refuses_a_voice() {
    let project = corpus_project("subtractive-voice");
    let digest = LoweredProjectDigest::of(&project).unwrap();
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    for key in 60..65 {
        input(&mut control, SoftwareSource::ComputerKeyboard, key, true);
    }
    for key in 72..76 {
        input(&mut control, SoftwareSource::OnScreenKeyboard, key, true);
    }
    advance(&mut control, &mut processor, &project, 6);
    for key in 60..65 {
        input(&mut control, SoftwareSource::ComputerKeyboard, key, false);
    }
    for key in 72..76 {
        input(&mut control, SoftwareSource::OnScreenKeyboard, key, false);
    }
    advance(&mut control, &mut processor, &project, 6);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    let ticket = take(&control);
    let capture = control.mixed_recording().unwrap();
    let result = capture.result(ticket).unwrap();
    assert_eq!(result.effective_outcome(), CaptureOutcome::Complete);
    assert_eq!(result.records().count(), 18);
    assert_eq!(result.selected_records().count(), 18);
    assert_eq!(result.context().mapping(), NoteMapping::SessionPerformance);
    assert_eq!(result.context().target(), None);
    assert_eq!(result.context().expected_revision(), None);
    assert_eq!(result.context().interval(), None);
    assert!(result.context().tempo().is_none());
    assert_eq!(
        result.context().session_instrument(),
        Some(synth_engine_v2::recording::notes::SessionInstrumentId::new(
            project.instruments[0].id.as_u64()
        ))
    );
    let sources: std::collections::BTreeSet<_> = result
        .records()
        .map(|record| record.source().as_u64())
        .collect();
    assert_eq!(sources.len(), 2);
    let mut sound_refusal = false;
    for record in result.records() {
        assert_eq!(record.stamp().provenance(), TimeSource::Arrival);
        assert_eq!(record.stamp().origin(), CaptureInputOrigin::Performed);
        if let AuditionTrace::SoftwareResolved(packet) = record.audition()
            && let Some(report) = result.software_outcome(packet).unwrap().report()
        {
            assert!(
                report.nominal_at() > record.stamp().nominal(),
                "sound scheduling lead must not rewrite original dispatch time"
            );
            assert!(report.executed_at() >= report.nominal_at());
            sound_refusal |= matches!(report.outcome(), MixedBridgeOutcome::NoteOn(Err(_)));
        }
        assert!(!matches!(
            record.audition(),
            AuditionTrace::SoftwarePending(_)
        ));
    }
    assert!(
        sound_refusal,
        "this control must actually exhaust the live voice partition"
    );
    assert_eq!(LoweredProjectDigest::of(&project).unwrap(), digest);
    close(&mut control, &mut processor, &project);
    let retired = &control.retired_mixed_recordings()[0];
    assert!(retired.retirement().is_ok());
    assert_eq!(
        retired
            .recording()
            .result(ticket)
            .unwrap()
            .records()
            .count(),
        18
    );
}

#[test]
fn master_taps_and_note_recording_leave_samples_identical_at_four_rates() {
    for hz in [44_100, 48_000, 96_000, 192_000] {
        let project = corpus_project("subtractive-voice");
        let (mut observed, mut audio, _) = switch();
        let (mut plain, mut reference, _) = switch();
        let rate = DeviceSampleRate::new(hz);
        let mut info = stream(ChannelCount::Stereo);
        info.sample_rate = rate;
        observed.set_stream(&info);
        plain.set_stream(&info);
        assert!(observed.enable_mixed(&project, project.instruments[0].id));
        assert!(plain.enable_mixed(&project, project.instruments[0].id));
        plain.mixed_set_monitoring(false);
        assert!(observed.mixed_start_recording());
        let mut saw_level = false;
        for index in 0..120 {
            if index == 4 {
                input(&mut observed, SoftwareSource::ComputerKeyboard, 62, true);
                input(&mut plain, SoftwareSource::ComputerKeyboard, 62, true);
            }
            if index == 80 {
                input(&mut observed, SoftwareSource::ComputerKeyboard, 62, false);
                input(&mut plain, SoftwareSource::ComputerKeyboard, 62, false);
            }
            observed.poll(|| project.clone());
            plain.poll(|| project.clone());
            let frames = [1, 63, 64, 255, 256, 511, 1024][index % 7];
            assert_eq!(
                callback_of_with_rate(&mut audio, frames, rate),
                callback_of_with_rate(&mut reference, frames, rate)
            );
            if let Some(read) = observed.mixed_monitor() {
                assert!(!read.observation.ended);
                assert_eq!(Some(read.observation.plan), observed.rendered_plan_id());
                saw_level |= read.peak.as_f32() > 0.0;
            }
        }
        assert!(saw_level);
        assert!(observed.mixed_stop_recording());
        for _ in 0..4 {
            observed.poll(|| project.clone());
            plain.poll(|| project.clone());
            assert_eq!(
                callback_of_with_rate(&mut audio, 256, rate),
                callback_of_with_rate(&mut reference, 256, rate)
            );
        }
        assert_eq!(
            observed
                .mixed_recording()
                .unwrap()
                .result(take(&observed))
                .unwrap()
                .records()
                .count(),
            2
        );
        assert!(observed.take_notices().is_empty());
        assert!(plain.take_notices().is_empty());
    }
}

#[test]
fn mixed_compile_refusal_preserves_confirmed_audio_capture_and_monitoring() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    let (mut plain, mut reference, _) = switch();
    for owner in [&mut control, &mut plain] {
        assert!(owner.enable_mixed(&project, project.instruments[0].id));
    }
    for _ in 0..8 {
        callback(&mut processor);
        callback(&mut reference);
        control.poll(|| project.clone());
        plain.poll(|| project.clone());
    }
    assert!(control.mixed_start_recording());
    // Capture starts at its adopted boundary, before this control's first onset.
    for _ in 0..2 {
        callback(&mut processor);
        callback(&mut reference);
        control.poll(|| project.clone());
        plain.poll(|| project.clone());
    }
    for owner in [&mut control, &mut plain] {
        input(owner, SoftwareSource::ComputerKeyboard, 62, true);
    }
    for _ in 0..8 {
        callback(&mut processor);
        callback(&mut reference);
        control.poll(|| project.clone());
        plain.poll(|| project.clone());
    }
    let audible = control.playback_view().rendered;
    let plan = control.rendered_plan_id().unwrap();
    let session = control.mixed_recording().unwrap().session();
    let mut refused = project.clone();
    refused.global.master_volume = synth_core::Gain::new(99.0);
    control.project_changed(|| refused.clone());
    assert!(control.playback_view().edit_pending);
    assert!(control.take_notices().iter().any(|notice| {
        notice.contains("Mixed edit remains pending") && notice.contains("master")
    }));
    let mut heard = false;
    for _ in 0..48 {
        let actual = callback(&mut processor);
        let expected = callback(&mut reference);
        assert_eq!(actual.len(), expected.len());
        assert!(
            actual
                .iter()
                .zip(&expected)
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
        heard |= actual.iter().any(|sample| sample.abs() > 0.0001);
        control.poll(|| panic!("a declined compile must not retry during passive polling"));
        plain.poll(|| project.clone());
    }
    assert!(heard);
    assert!(control.mixed_active());
    assert!(!control.needs_disable());
    assert!(!control.mixed_reset_pending_for_test());
    assert_eq!(control.playback_view().rendered, audible);
    assert_eq!(control.mixed_monitor().unwrap().observation.plan, plan);
    assert_eq!(control.mixed_recording().unwrap().session(), session);
    assert!(control.mixed_recording().unwrap().is_recording());
    for owner in [&mut control, &mut plain] {
        input(owner, SoftwareSource::ComputerKeyboard, 62, false);
    }
    advance(&mut control, &mut processor, &project, 4);
    advance(&mut plain, &mut reference, &project, 4);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    assert_eq!(
        control
            .mixed_recording()
            .unwrap()
            .result(take(&control))
            .unwrap()
            .records()
            .count(),
        2
    );
    assert!(control.take_notices().is_empty());
    close(&mut control, &mut processor, &project);
    close(&mut plain, &mut reference, &project);
}

#[test]
fn compatible_edits_handoff_the_master_tap_and_keep_one_raw_capture_session() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 6);
    let before = control.mixed_monitor().unwrap().observation;
    let session = control.mixed_recording().unwrap().session();
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    advance(&mut control, &mut processor, &project, 4);
    project.global.master_volume = synth_core::Gain::new(0.37);
    control.project_changed(|| project.clone());
    advance(&mut control, &mut processor, &project, 48);
    let after = control.mixed_monitor().unwrap().observation;
    assert_ne!(after.plan, before.plan);
    assert!(after.generation.as_u64() > before.generation.as_u64());
    assert_eq!(control.mixed_recording().unwrap().session(), session);
    assert!(control.mixed_recording().unwrap().is_recording());
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, false);
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    assert_eq!(
        control
            .mixed_recording()
            .unwrap()
            .result(take(&control))
            .unwrap()
            .records()
            .count(),
        2
    );
    assert!(control.take_notices().is_empty());
}

#[test]
fn changed_voice_reset_restarts_the_tap_without_retiming_the_raw_take() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 6);
    let old_plan = control.mixed_monitor().unwrap().observation.plan;
    let session = control.mixed_recording().unwrap().session();
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    advance(&mut control, &mut processor, &project, 4);
    project.instruments[0]
        .patch
        .modules
        .iter_mut()
        .find(|module| module.module_type == synth_core::ModuleType::Envelope)
        .unwrap()
        .parameters
        .insert("attack".to_owned(), crate::patch::ParamValue::Float(0.025));
    control.project_changed(|| project.clone());
    advance(&mut control, &mut processor, &project, 48);
    let read = control.mixed_monitor().unwrap();
    assert_ne!(read.observation.plan, old_plan);
    assert!(!read.observation.ended);
    assert_eq!(control.mixed_recording().unwrap().session(), session);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, false);
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    let result = control
        .mixed_recording()
        .unwrap()
        .result(take(&control))
        .unwrap();
    let records: Vec<_> = result.records().collect();
    assert_eq!(records.len(), 2);
    assert!(records[0].stamp().nominal() < records[1].stamp().nominal());
    assert_eq!(records[0].stamp().epoch(), records[1].stamp().epoch());
    assert!(control.take_notices().is_empty());
}

#[test]
fn focus_closures_are_distinct_from_performed_releases_and_repeat_keys_do_not_leak() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, false); // normalization ignores it
    for _ in 0..40 {
        input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    }
    advance(&mut control, &mut processor, &project, 4);
    control.release_mixed_sources();
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    let result = control
        .mixed_recording()
        .unwrap()
        .result(take(&control))
        .unwrap();
    let records: Vec<_> = result.records().collect();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].stamp().origin(), CaptureInputOrigin::Performed);
    assert_eq!(
        records[1].stamp().origin(),
        CaptureInputOrigin::SoftwareClosure
    );
    assert_eq!(records[0].occurrence(), records[1].occurrence());
    assert!(control.take_notices().is_empty());
}

#[test]
fn interrupted_take_survives_owner_removal_without_a_final_mixed_callback() {
    let project = corpus_project("subtractive-voice");
    for callbacks_after_input in [0, 1, 4] {
        let (mut control, mut processor, _) = switch();
        assert!(control.enable_mixed(&project, project.instruments[0].id));
        advance(&mut control, &mut processor, &project, 2);
        assert!(control.mixed_start_recording());
        advance(&mut control, &mut processor, &project, 1);
        input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
        advance(
            &mut control,
            &mut processor,
            &project,
            callbacks_after_input,
        );
        let session = control.mixed_recording().unwrap().session();
        close(&mut control, &mut processor, &project);
        let owned = control.take_retired_mixed_recording(session).unwrap();
        assert!(control.retired_mixed_recordings().is_empty());
        assert!(owned.retirement().is_ok());
        let ticket = owned.recording().retained_results().next().unwrap();
        let result = owned.recording().result(ticket).unwrap();
        assert_eq!(result.effective_outcome(), CaptureOutcome::Interrupted);
        assert_eq!(result.records().count(), 1);
        assert!(
            !result
                .records()
                .any(|record| matches!(record.audition(), AuditionTrace::SoftwarePending(_)))
        );
        assert!(owned.observations().is_ok());
        assert!(control.take_notices().is_empty());
    }
}

#[test]
fn paused_input_loops_and_seek_keep_raw_performance_without_inventing_song_positions() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    for mode in 0..3 {
        match mode {
            0 => control.mixed_pause(false),
            1 => {
                control.mixed_play();
                control.mixed_loop(true);
            }
            _ => control.mixed_seek(synth_engine_v2::time::PlanPosition::new(1234)),
        }
        advance(&mut control, &mut processor, &project, 40);
        input(&mut control, SoftwareSource::OnScreenKeyboard, 65, true);
        advance(&mut control, &mut processor, &project, 3);
        input(&mut control, SoftwareSource::OnScreenKeyboard, 65, false);
        advance(&mut control, &mut processor, &project, 3);
    }
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    let result = control
        .mixed_recording()
        .unwrap()
        .result(take(&control))
        .unwrap();
    assert_eq!(result.records().count(), 6);
    assert_eq!(result.context().anchor(), None);
    assert_eq!(result.context().mapping(), NoteMapping::SessionPerformance);
    let mut previous = None;
    for record in result.records() {
        assert!(previous.is_none_or(|at| record.stamp().nominal() >= at));
        previous = Some(record.stamp().nominal());
    }
    assert!(control.take_notices().is_empty());
}

#[test]
fn stalled_monitor_readers_count_loss_and_fresh_handles_can_be_disabled_and_reopened() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 8);
    for _ in 0..160 {
        callback(&mut processor);
    }
    let mut lost = false;
    for _ in 0..4 {
        advance(&mut control, &mut processor, &project, 1);
        lost |= control
            .mixed_monitor()
            .is_some_and(|read| read.observation.dropped.as_u64() > 0);
    }
    assert!(lost);
    control.mixed_set_monitoring(false);
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_monitor().is_none());
    control.mixed_set_monitoring(true);
    advance(&mut control, &mut processor, &project, 6);
    assert!(
        control
            .mixed_monitor()
            .is_some_and(|read| !read.observation.ended)
    );
    assert!(control.take_notices().is_empty());
}

#[test]
fn real_raw_storage_exhaustion_latches_the_whole_host_and_retains_the_accepted_payload() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    for _ in 0..4097 {
        control.mixed_input(
            SoftwareSource::ComputerKeyboard,
            Midi1Input::from_bytes([0xe0, 0, 64]).unwrap(),
        );
    }
    assert!(callback(&mut processor).iter().all(|sample| *sample == 0.0));
    assert!(callback(&mut processor).iter().all(|sample| *sample == 0.0));
    close(&mut control, &mut processor, &project);
    let closed = &control.retired_mixed_recordings()[0];
    assert!(
        closed.retirement().is_err(),
        "a faulted owner cannot claim successful joined custody"
    );
    let ticket = closed.recording().retained_results().next().unwrap();
    let result = closed.recording().result(ticket).unwrap();
    assert_ne!(result.effective_outcome(), CaptureOutcome::Complete);
    assert_eq!(result.records().count(), 4096);
    assert!(
        !result
            .records()
            .any(|record| matches!(record.audition(), AuditionTrace::SoftwarePending(_)))
    );
    assert!(
        control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("terminal raw capture stop"))
    );
}

#[test]
fn retained_take_and_session_owner_limits_refuse_without_replacing_existing_results() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    let mut sessions = Vec::new();
    for _ in 0..4 {
        assert!(control.enable_mixed(&project, project.instruments[0].id));
        advance(&mut control, &mut processor, &project, 2);
        let session = control.mixed_recording().unwrap().session();
        sessions.push(session);
        for _ in 0..2 {
            assert!(control.mixed_start_recording());
            advance(&mut control, &mut processor, &project, 2);
            assert!(control.mixed_stop_recording());
            advance(&mut control, &mut processor, &project, 2);
        }
        assert!(!control.mixed_start_recording());
        assert_eq!(
            control
                .mixed_recording()
                .unwrap()
                .retained_results()
                .count(),
            2
        );
        assert!(!control.needs_disable());
        close(&mut control, &mut processor, &project);
    }
    assert_eq!(control.retired_mixed_recordings().len(), 4);
    assert!(!control.enable_mixed(&project, project.instruments[0].id));
    let first = control.take_retired_mixed_recording(sessions[0]).unwrap();
    assert_eq!(first.recording().retained_results().count(), 2);
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    let new = control.mixed_recording().unwrap().session();
    assert!(!sessions.contains(&new));
    assert_eq!(first.recording().retained_results().count(), 2);
}

#[test]
fn capture_and_tap_owners_cross_real_threads_through_edit_and_control_stall() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    let (send, commands) = std::sync::mpsc::sync_channel::<Option<usize>>(1);
    let (replies, receive) = std::sync::mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        while let Some(frames) = commands.recv().unwrap() {
            replies.send(callback_of(&mut processor, frames)).unwrap();
        }
        processor
    });
    let step = |frames| {
        send.send(Some(frames)).unwrap();
        receive.recv().unwrap()
    };
    for _ in 0..4 {
        step(256);
        control.poll(|| project.clone());
    }
    assert!(control.mixed_start_recording());
    step(256);
    control.poll(|| project.clone());
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    for _ in 0..4 {
        control.poll(|| project.clone());
        step(255);
    }
    project.global.master_volume = synth_core::Gain::new(0.4);
    control.project_changed(|| project.clone());
    for _ in 0..60 {
        step(255);
    }
    for _ in 0..8 {
        control.poll(|| project.clone());
        step(256);
    }
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, false);
    for _ in 0..4 {
        control.poll(|| project.clone());
        step(256);
    }
    assert!(control.mixed_stop_recording());
    for _ in 0..4 {
        control.poll(|| project.clone());
        step(256);
    }
    let ticket = take(&control);
    assert_eq!(
        control
            .mixed_recording()
            .unwrap()
            .result(ticket)
            .unwrap()
            .records()
            .count(),
        2
    );
    assert_eq!(
        control.mixed_monitor().unwrap().observation.plan,
        control.rendered_plan_id().unwrap()
    );
    assert!(control.take_notices().is_empty());
    control.disable();
    step(1);
    control.poll(|| project.clone());
    assert!(control.retired_mixed_recordings()[0].retirement().is_ok());
    send.send(None).unwrap();
    let _returned_processor = worker.join().unwrap();
}

#[test]
fn backend_field_destruction_retains_raw_input_without_fabricating_an_audio_return() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    let session = control.mixed_recording().unwrap().session();
    std::thread::spawn(move || drop(processor)).join().unwrap();
    control.poll(|| project.clone());
    let closed = control.take_retired_mixed_recording(session).unwrap();
    assert!(closed.retirement().is_err());
    assert!(closed.observations().is_err());
    let ticket = closed.recording().retained_results().next().unwrap();
    let raw = closed.recording().result(ticket).unwrap();
    assert_eq!(raw.effective_outcome(), CaptureOutcome::Interrupted);
    assert_eq!(raw.records().count(), 1);
    assert!(
        !raw.records()
            .any(|record| matches!(record.audition(), AuditionTrace::SoftwarePending(_)))
    );
    assert!(!control.enable_mixed(&project, project.instruments[0].id));
    assert!(
        control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("no joined return"))
    );
}

#[test]
fn a_refused_reset_keeps_the_old_tap_and_raw_take_until_a_real_retry_installs() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 6);
    let old = control.mixed_monitor().unwrap().observation;
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 64, true);
    control.poll(|| project.clone()); // Keep one real source command unserved.
    project.instruments[0]
        .patch
        .modules
        .iter_mut()
        .find(|module| module.module_type == synth_core::ModuleType::Envelope)
        .unwrap()
        .parameters
        .insert("attack".to_owned(), crate::patch::ParamValue::Float(0.025));
    control.project_changed(|| project.clone());
    for _ in 0..100 {
        callback(&mut processor);
    }
    advance(&mut control, &mut processor, &project, 5);
    assert!(control.playback_view().edit_pending);
    assert!(!control.needs_disable());
    let retained_tap = control.mixed_monitor().unwrap().observation;
    assert_eq!(retained_tap.plan, old.plan);
    assert_eq!(retained_tap.generation, old.generation);
    assert!(
        !retained_tap.ended,
        "refused sound cannot end the still-audible tap"
    );
    assert!(control.mixed_recording().unwrap().is_recording());
    assert_eq!(control.rendered_plan().unwrap().plan_id(), old.plan);
    assert!(
        control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("reset refused"))
    );
    control.pause();
    advance(&mut control, &mut processor, &project, 100);
    let next = control.mixed_monitor().unwrap().observation;
    assert_ne!(next.plan, old.plan);
    assert!(!next.ended);
    input(&mut control, SoftwareSource::ComputerKeyboard, 64, false);
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &project, 4);
    assert_eq!(
        control
            .mixed_recording()
            .unwrap()
            .result(take(&control))
            .unwrap()
            .records()
            .count(),
        2
    );
    assert!(control.take_notices().is_empty());
}

#[test]
fn an_unacknowledged_monitor_install_cannot_park_an_audible_plan_edit() {
    let mut project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    callback(&mut processor);
    let old = control.rendered_plan_id().unwrap();
    control.poll(|| project.clone()); // Queue the first subscription; audio has not seen it.
    project.global.master_volume = synth_core::Gain::new(0.37);
    control.project_changed(|| project.clone());
    advance(&mut control, &mut processor, &project, 48);
    assert_ne!(control.rendered_plan_id().unwrap(), old);
    assert!(!control.playback_view().edit_pending);
    assert!(!control.needs_disable());
    assert_eq!(
        control.mixed_monitor().unwrap().observation.plan,
        control.rendered_plan_id().unwrap()
    );
    assert!(control.take_notices().is_empty());
}

#[test]
fn retirement_recovers_real_reports_without_a_final_gui_poll() {
    for (stopped, callbacks) in [(false, 4), (true, 4), (true, 0)] {
        let project = corpus_project("subtractive-voice");
        let (mut control, mut processor, _) = switch();
        assert!(control.enable_mixed(&project, project.instruments[0].id));
        advance(&mut control, &mut processor, &project, 2);
        assert!(control.mixed_start_recording());
        advance(&mut control, &mut processor, &project, 1);
        input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
        control.poll(|| project.clone()); // forward the sound command
        if stopped {
            assert!(control.mixed_stop_recording());
        }
        for _ in 0..callbacks {
            callback(&mut processor);
        } // sound results, no GUI collection
        let session = control.mixed_recording().unwrap().session();
        close(&mut control, &mut processor, &project);
        let closed = control.take_retired_mixed_recording(session).unwrap();
        assert!(closed.retirement().is_ok());
        let ticket = closed.recording().retained_results().next().unwrap();
        let result = closed.recording().result(ticket).unwrap();
        assert_eq!(
            result.effective_outcome(),
            if stopped {
                CaptureOutcome::Complete
            } else {
                CaptureOutcome::Interrupted
            }
        );
        let AuditionTrace::SoftwareResolved(packet) = result.records().next().unwrap().audition()
        else {
            panic!("sound metadata must settle")
        };
        let sound = result.software_outcome(packet).unwrap();
        if callbacks == 0 {
            assert_eq!(
                sound.kind(),
                synth_engine_v2::recording::notes::SoftwareSoundKind::UnresolvedAtShutdown
            );
        } else {
            assert!(matches!(
                sound.report().unwrap().outcome(),
                MixedBridgeOutcome::NoteOn(Ok(_))
            ));
        }
    }
}

#[test]
fn a_return_after_the_first_drain_is_joined_before_backend_destruction_recovery() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    control.poll(|| project.clone());
    for _ in 0..4 {
        callback(&mut processor);
    }
    let session = control.mixed_recording().unwrap().session();
    control.disable();
    control.mixed_retirement_race_for_test(move || {
        callback(&mut processor); // return arrives after the initial GUI drain
        drop(processor); // publishes the Acquire-observed destruction marker
    });
    let closed = control.take_retired_mixed_recording(session).unwrap();
    assert!(closed.retirement().is_ok());
    assert!(closed.observations().is_ok());
    control.poll(|| project.clone());
    assert!(
        !control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("no joined return") || notice.contains("no matching"))
    );
}

#[test]
fn closed_raw_take_keeps_its_original_engine_frame_rate_after_a_device_change() {
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 2);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    input(&mut control, SoftwareSource::ComputerKeyboard, 62, true);
    advance(&mut control, &mut processor, &project, 4);
    let session = control.mixed_recording().unwrap().session();
    close(&mut control, &mut processor, &project);
    let mut next = stream(ChannelCount::Stereo);
    next.sample_rate = DeviceSampleRate::new(96_000);
    control.set_stream(&next);
    let closed = control.take_retired_mixed_recording(session).unwrap();
    let ticket = closed.recording().retained_results().next().unwrap();
    assert_eq!(
        closed
            .recording()
            .result(ticket)
            .unwrap()
            .context()
            .sample_rate()
            .as_f32(),
        48_000.0
    );
}
