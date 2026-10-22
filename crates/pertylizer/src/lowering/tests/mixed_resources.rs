//! Combined resource admission through the actual switch, recorder, observers and PCM owner.
use super::*;
use crate::lowering::app::{
    EngineSwitch, MixedPcmConfig, MixedPcmInput, MixedPcmStop, SoftwareSource,
    mixed_resources::{
        MixedAssessmentOccasion, MixedCpuComponent, MixedResourceAssessment, MixedResourceOwner,
        MixedResourceRefusal,
    },
};
use crate::lowering::mixed::{with_test_budget, with_test_continuation_allowance};
use synth_engine_v2::{
    quantities::{ChannelLayout, PreparedBytes},
    recording::notes::Midi1Input,
    time::FrameCount,
};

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
fn key(control: &mut SongSwitch, down: bool) {
    control.mixed_input(
        SoftwareSource::ComputerKeyboard,
        Midi1Input::from_bytes([
            if down { 0x90 } else { 0x80 },
            62,
            if down { 100 } else { 0 },
        ])
        .unwrap(),
    );
}
fn pcm_config() -> MixedPcmConfig {
    MixedPcmConfig::new(
        DeviceSampleRate::DVD_QUALITY,
        ChannelLayout::Stereo,
        FrameCount::new(48_000),
    )
    .unwrap()
}
fn feed(input: &mut MixedPcmInput) {
    // 64 stereo frames.
    assert!(input.process(&[0.25; 128], None).unwrap().gap.is_none());
}
fn owners(report: &MixedResourceAssessment) -> Vec<MixedResourceOwner> {
    report.lines().iter().map(|line| line.owner()).collect()
}
fn count(report: &MixedResourceAssessment, owner: MixedResourceOwner) -> usize {
    report
        .lines()
        .iter()
        .filter(|line| line.owner() == owner)
        .count()
}
fn edited(project: &crate::project::ProjectFile) -> crate::project::ProjectFile {
    // The compatible master edit takes the continuation path when it is affordable.
    let mut edited = project.clone();
    edited.global.master_volume = synth_core::Gain::new(0.37);
    edited
}

#[test]
fn recording_monitoring_and_pcm_are_charged_together_and_stay_unqualified() {
    use MixedResourceOwner as Owner;
    let project = corpus_project("subtractive-voice");
    let (mut control, mut processor, _) = switch();
    let mut input = control
        .enable_mixed_with_pcm(&project, project.instruments[0].id, pcm_config())
        .unwrap();
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    key(&mut control, true);
    feed(&mut input);
    advance(&mut control, &mut processor, &project, 6);
    assert!(control.mixed_recording().unwrap().is_recording());
    assert!(control.mixed_monitoring_enabled());
    assert!(control.mixed_monitor().is_some());

    let report = control.mixed_resources().unwrap().clone();
    assert!(report.admitted());
    assert_eq!(report.occasion(), MixedAssessmentOccasion::Preparation);
    assert_eq!(
        owners(&report),
        [
            Owner::ActiveSound,
            Owner::ActiveTransfer,
            Owner::CaptureMonitor,
            Owner::PcmCapture
        ]
    );
    let supplement = report.line(Owner::CaptureMonitor).unwrap().charged();
    assert_eq!(Some(supplement), control.mixed_capture_monitor_bytes());
    assert!(control.mixed_recording().unwrap().bytes_reserved() <= supplement);
    let pcm = control.mixed_pcm().unwrap();
    assert_eq!(
        report.line(Owner::PcmCapture).unwrap().charged(),
        pcm.bytes_reserved()
    );
    assert!(pcm.prepared_bytes() <= pcm.bytes_reserved());
    let sum: u64 = report.lines().iter().map(|line| line.charged().get()).sum();
    assert_eq!(report.charged().get(), sum);
    assert!(report.charged() <= report.budget());
    assert!(!report.exclusions().is_empty());
    for component in [
        MixedCpuComponent::SourceTransfer,
        MixedCpuComponent::NoteCapture,
        MixedCpuComponent::ObserverTaps,
        MixedCpuComponent::PcmMonitor,
        MixedCpuComponent::PcmInput,
    ] {
        assert!(
            report
                .cost()
                .unmodelled()
                .any(|unmodelled| unmodelled == component)
        );
    }
    assert!(!report.production().is_qualified());

    key(&mut control, false);
    advance(&mut control, &mut processor, &project, 4);
    assert!(control.mixed_stop_recording());
    assert!(
        control
            .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
            .is_ok()
    );
    advance(&mut control, &mut processor, &project, 2);
    close(&mut control, &mut processor, &project);
    // The take and PCM keep the closed owner retained; no owner is live to report.
    assert_eq!(control.retired_mixed_recordings().len(), 1);
    assert!(control.mixed_resources().is_none());
}

#[test]
fn preparation_admits_its_exact_budget_and_refuses_one_byte_less() {
    let project = corpus_project("subtractive-voice");
    let instrument = project.instruments[0].id;
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, instrument));
    let charged = control.mixed_resources().unwrap().charged();
    // Without takes the closed owner is not retained, so every assessment below is alike.
    close(&mut control, &mut processor, &project);
    assert!(control.retired_mixed_recordings().is_empty());

    assert!(with_test_budget(charged, || control.enable_mixed(&project, instrument)));
    assert_eq!(control.mixed_resources().unwrap().charged(), charged);
    close(&mut control, &mut processor, &project);

    let below = PreparedBytes::measured(charged.get() - 1);
    assert!(!with_test_budget(below, || control.enable_mixed(&project, instrument)));
    assert!(!control.mixed_active());
    assert!(control.is_released());
    let refused = control.mixed_resources().unwrap();
    assert_eq!(
        refused.refusals(),
        [MixedResourceRefusal::Budget {
            charged,
            budget: below
        }]
    );
    assert!(
        control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("mixed resources refused"))
    );
    callback(&mut processor);
    assert_eq!(control.rendered_plan_id(), None);

    assert!(control.enable_mixed(&project, instrument));
    assert!(control.mixed_resources().unwrap().admitted());
    close(&mut control, &mut processor, &project);
}

#[test]
fn four_retained_recording_and_pcm_owners_fill_the_places_and_a_fifth_refuses() {
    use MixedResourceOwner as Owner;
    let project = corpus_project("subtractive-voice");
    let instrument = project.instruments[0].id;
    let (mut control, mut processor, _) = switch();
    let mut sessions = Vec::new();
    for retained in 0..4 {
        let mut input = control
            .enable_mixed_with_pcm(&project, instrument, pcm_config())
            .unwrap();
        let report = control.mixed_resources().unwrap();
        assert!(report.admitted());
        assert_eq!(report.owners().get(), retained + 1);
        assert_eq!(count(report, Owner::RetainedRecording), retained);
        assert_eq!(count(report, Owner::RetainedObservers), retained);
        assert_eq!(count(report, Owner::RetainedPcm), retained);
        assert_eq!(count(report, Owner::CaptureMonitor), 1);
        assert!(report.charged() <= report.budget());
        sessions.push(control.mixed_recording().unwrap().session());
        advance(&mut control, &mut processor, &project, 2);
        assert!(control.mixed_start_recording());
        advance(&mut control, &mut processor, &project, 2);
        assert!(control.mixed_stop_recording());
        feed(&mut input);
        advance(&mut control, &mut processor, &project, 2);
        assert!(
            control
                .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
                .is_ok()
        );
        close(&mut control, &mut processor, &project);
    }
    assert_eq!(control.retired_mixed_recordings().len(), 4);

    let error = control
        .enable_mixed_with_pcm(&project, instrument, pcm_config())
        .err()
        .unwrap();
    assert!(
        error.contains("take or discard a retained result"),
        "{error}"
    );
    let refused = control.mixed_resources().unwrap();
    assert_eq!(refused.owners().get(), 5);
    assert!(refused.refusals().iter().any(|refusal| matches!(
        refusal,
        MixedResourceRefusal::Owners { requested, available }
            if requested.get() == 5 && available.get() == 4
    )));
    assert!(
        !refused
            .refusals()
            .iter()
            .any(|refusal| matches!(refusal, MixedResourceRefusal::Share { .. }))
    );
    assert_eq!(count(refused, Owner::RetainedPcm), 4);
    // Refusal leaves every retained owner and its data in place.
    let retained = control.retired_mixed_recordings();
    assert_eq!(retained.len(), 4);
    for (closed, session) in retained.iter().zip(&sessions) {
        assert_eq!(closed.recording().session(), *session);
        assert_eq!(closed.recording().retained_results().count(), 1);
        assert_eq!(
            closed.pcm().unwrap().take().unwrap().frames(),
            FrameCount::new(64)
        );
    }

    let moved = control.take_retired_mixed_recording(sessions[0]).unwrap();
    let input = control
        .enable_mixed_with_pcm(&project, instrument, pcm_config())
        .unwrap();
    let report = control.mixed_resources().unwrap();
    assert!(report.admitted());
    assert_eq!(report.owners().get(), 4);
    assert_eq!(moved.recording().retained_results().count(), 1);
    assert!(
        control
            .complete_mixed_pcm(input.stop(MixedPcmStop::Finished))
            .is_ok()
    );
    close(&mut control, &mut processor, &project);
}

/// A fresh owner edited once under an optional budget, after its first plan has rendered.
fn edit_once(budget: Option<PreparedBytes>) -> (MixedResourceAssessment, bool, Vec<String>) {
    let project = corpus_project("subtractive-voice");
    let edited = edited(&project);
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 6);
    let plan = control.rendered_plan_id().unwrap();
    match budget {
        Some(budget) => with_test_budget(budget, || control.project_changed(|| edited.clone())),
        None => control.project_changed(|| edited.clone()),
    }
    let report = control.mixed_resources().unwrap().clone();
    advance(&mut control, &mut processor, &edited, 48);
    let changed = control.rendered_plan_id() != Some(plan);
    let notices = control.take_notices();
    close(&mut control, &mut processor, &edited);
    (report, changed, notices)
}

#[test]
fn a_continuation_is_admitted_at_its_exact_charge_and_budget_refusal_never_cuts_sound() {
    use MixedResourceOwner as Owner;
    let (reference, changed, notices) = edit_once(None);
    assert!(changed);
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(reference.occasion(), MixedAssessmentOccasion::Continuation);
    assert!(reference.admitted());
    assert_eq!(count(&reference, Owner::ContinuationMetadata), 1);
    assert_eq!(count(&reference, Owner::SuccessorSound), 1);
    assert_eq!(count(&reference, Owner::ResetTransfer), 0);
    let continued = reference.charged();

    let (exact, changed, _) = edit_once(Some(continued));
    assert!(changed);
    assert_eq!(exact.occasion(), MixedAssessmentOccasion::Continuation);
    assert!(exact.admitted());
    assert_eq!(exact.charged(), continued);

    let below = PreparedBytes::measured(continued.get() - 1);
    let (refused, changed, notices) = edit_once(Some(below));
    assert!(!changed);
    assert_eq!(refused.occasion(), MixedAssessmentOccasion::Continuation);
    assert!(!refused.admitted());
    assert_eq!(count(&refused, Owner::ResetTransfer), 0);
    assert_eq!(count(&refused, Owner::ContinuationMetadata), 1);
    assert_eq!(refused.charged(), continued);
    assert!(
        notices
            .iter()
            .any(|notice| notice.contains("mixed resources refused"))
    );
}

#[test]
fn engine_continuation_metadata_refusal_is_reported_without_reset_or_plan_publication() {
    let project = corpus_project("subtractive-voice");
    let edited = edited(&project);
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 6);
    // Isolate the held live note: a reset must not pass by restarting the song.
    control.pause();
    advance(&mut control, &mut processor, &project, 48);
    assert!(!control.is_playing());
    key(&mut control, true);
    advance(&mut control, &mut processor, &project, 4);
    let audible = control.playback_view();
    let plan = control.rendered_plan_id();
    with_test_continuation_allowance(PreparedBytes::measured(1), || {
        control.project_changed(|| edited.clone());
    });
    let admitted = control.mixed_resources().unwrap();
    assert!(admitted.admitted());
    assert_eq!(admitted.occasion(), MixedAssessmentOccasion::Continuation);
    assert_eq!(count(admitted, MixedResourceOwner::ResetTransfer), 0);
    assert!(!control.mixed_reset_pending_for_test());
    let notices = control.take_notices();
    assert!(
        notices
            .iter()
            .any(|notice| notice.contains("continuation") && notice.contains("byte")),
        "{notices:?}"
    );
    advance(&mut control, &mut processor, &project, 48);
    assert_eq!(control.rendered_plan_id(), plan);
    assert_eq!(control.playback_view().rendered, audible.rendered);
    assert!(!control.needs_disable());
    control.project_changed(|| edited.clone());
    let admitted = control.mixed_resources().unwrap();
    assert!(admitted.admitted());
    assert_eq!(admitted.occasion(), MixedAssessmentOccasion::Continuation);
    assert_eq!(count(admitted, MixedResourceOwner::ResetTransfer), 0);
    assert!(!control.mixed_reset_pending_for_test());
    advance(&mut control, &mut processor, &edited, 48);
    assert_ne!(control.rendered_plan_id(), plan);
    assert!(control.mixed_active());
    assert!(!control.is_playing());
    assert!(
        callback(&mut processor)
            .iter()
            .any(|sample| sample.abs() > 0.0001)
    );
    key(&mut control, false);
    advance(&mut control, &mut processor, &edited, 4);
    close(&mut control, &mut processor, &edited);
}

#[test]
fn a_refused_transition_keeps_the_audible_plan_capture_and_monitor_until_an_admitted_retry() {
    let project = corpus_project("subtractive-voice");
    let edited = edited(&project);
    let (mut control, mut processor, _) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    advance(&mut control, &mut processor, &project, 6);
    assert!(control.mixed_start_recording());
    advance(&mut control, &mut processor, &project, 1);
    key(&mut control, true);
    advance(&mut control, &mut processor, &project, 4);
    let plan = control.rendered_plan_id().unwrap();
    let omissions = control.omissions().to_vec();
    let session = control.mixed_recording().unwrap().session();
    let preparation = control.mixed_resources().unwrap().clone();

    // A resource refusal cannot authorize a reset that would cut the held live note.
    with_test_budget(PreparedBytes::measured(1), || {
        control.project_changed(|| edited.clone());
    });
    let refused = control.mixed_resources().unwrap().clone();
    assert_eq!(refused.occasion(), MixedAssessmentOccasion::Continuation);
    assert!(!refused.admitted());
    let transition = refused.charged();
    assert!(transition > preparation.charged());
    let notices = control.take_notices();
    assert!(
        notices
            .iter()
            .any(|notice| notice.contains("Mixed edit remains pending")
                && notice.contains("mixed resources refused")),
        "{notices:?}"
    );

    let below = PreparedBytes::measured(transition.get() - 1);
    with_test_budget(below, || control.project_changed(|| edited.clone()));
    let refused = control.mixed_resources().unwrap();
    assert_eq!(
        refused.refusals(),
        [MixedResourceRefusal::Budget {
            charged: transition,
            budget: below
        }]
    );
    let notices = control.take_notices();
    assert!(
        notices
            .iter()
            .any(|notice| notice.contains("mixed resources refused")),
        "{notices:?}"
    );
    // A declined edit is not retried by polling; the last valid plan keeps sounding.
    advance(&mut control, &mut processor, &project, 48);
    assert_eq!(control.rendered_plan_id(), Some(plan));
    assert_eq!(control.mixed_monitor().unwrap().observation.plan, plan);
    assert_eq!(control.omissions(), omissions.as_slice());
    assert!(!control.needs_disable());
    assert_eq!(control.mixed_recording().unwrap().session(), session);
    assert!(control.mixed_recording().unwrap().is_recording());
    // Passive polling does not retry or repeat the declined edit's notice.
    let notices = control.take_notices();
    assert!(notices.is_empty(), "{notices:?}");

    // Retry at the exact continuation charge without cutting the existing live note.
    with_test_budget(transition, || control.project_changed(|| edited.clone()));
    let admitted = control.mixed_resources().unwrap();
    assert_eq!(admitted.occasion(), MixedAssessmentOccasion::Continuation);
    assert!(admitted.admitted());
    assert_eq!(admitted.charged(), transition);
    advance(&mut control, &mut processor, &edited, 48);
    assert_ne!(control.rendered_plan_id(), Some(plan));
    assert_eq!(control.mixed_recording().unwrap().session(), session);
    key(&mut control, false);
    advance(&mut control, &mut processor, &edited, 4);
    assert!(control.mixed_stop_recording());
    advance(&mut control, &mut processor, &edited, 4);
    let take = control
        .mixed_recording()
        .unwrap()
        .retained_results()
        .next()
        .unwrap();
    assert_eq!(
        control
            .mixed_recording()
            .unwrap()
            .result(take)
            .unwrap()
            .records()
            .count(),
        2
    );
    assert!(!control.needs_disable());
    close(&mut control, &mut processor, &edited);
}
