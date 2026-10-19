//! Real refusal and terminal controls while the common owner is already active.
use super::*;
use synth_engine_v2::{
    ingress::{ExhaustedResource, IngressRefused},
    stream::{MixedBridgeOutcome, MixedSplit},
};

fn active(mode: Mode) -> (Driver, crate::project::ProjectFile, Coverage) {
    let mut driver = Driver::new(DeviceSampleRate::DVD_QUALITY, mode);
    let mut project = corpus_project("subtractive-voice");
    let mut coverage = Coverage::default();
    driver.each(|control| assert!(control.enable_mixed(&project, project.instruments[0].id)));
    settle(&mut driver, &project, &mut coverage);
    driver.start_take(&project, &mut coverage);
    replace(&mut driver, &mut project, false, &mut coverage);
    assert!(coverage.monitor_nonempty_samples > 0);
    (driver, project, coverage)
}
fn keys(driver: &mut Driver, down: bool) {
    driver.each(|control| {
        for source in [
            SoftwareSource::ComputerKeyboard,
            SoftwareSource::OnScreenKeyboard,
        ] {
            for key in 48..64 {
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
    });
}

#[test]
fn combined_sound_overload_keeps_raw_input_and_protected_releases() {
    let (mut driver, project, mut coverage) = active(Mode::Checked);
    keys(&mut driver, true);
    sample(&driver.control, &mut coverage);
    for _ in 0..32 {
        driver.step(&project, true, &mut coverage);
    }
    // Consume expected real voice-refusal diagnostics before staging overload.
    let voice_notices = driver.control.take_notices();
    assert!(
        voice_notices
            .iter()
            .any(|notice| notice.contains("Mixed input result"))
    );
    if let Some(reference) = &mut driver.reference {
        assert!(!reference.take_notices().is_empty());
    }
    for _ in 0..256 {
        driver.each(|control| {
            for source in [
                SoftwareSource::ComputerKeyboard,
                SoftwareSource::OnScreenKeyboard,
            ] {
                control.mixed_input(source, Midi1Input::from_bytes([0xe0, 0, 64]).unwrap());
            }
        });
        sample(&driver.control, &mut coverage);
    }
    let full = driver.control.mixed_load_pressure().unwrap();
    for lane in 0..2 {
        assert_eq!(full.staged[lane].get() + full.protected[lane].get(), 32);
    }
    keys(&mut driver, false);
    for _ in 0..96 {
        driver.step(&project, true, &mut coverage);
    }
    assert!(driver.control.mixed_stop_recording());
    for _ in 0..16 {
        driver.step(&project, true, &mut coverage);
    }
    let recording = driver.control.mixed_recording().unwrap();
    let ticket = recording.retained_results().next().unwrap();
    let result = recording.result(ticket).unwrap();
    assert_eq!(result.effective_outcome(), CaptureOutcome::Complete);
    assert_eq!(result.records().count(), 576);
    let mut stage_refusals = 0;
    let mut voice_refusals = 0;
    for record in result.records() {
        let AuditionTrace::SoftwareResolved(packet) = record.audition() else {
            panic!("lost sound outcome")
        };
        let sound = result.software_outcome(packet).unwrap();
        stage_refusals += usize::from(sound.split_outcome() == Some(MixedSplit::StageFull));
        voice_refusals += usize::from(sound.report().is_some_and(|report| {
            matches!(
                report.outcome(),
                MixedBridgeOutcome::NoteOn(Err(IngressRefused::Dropped {
                    resource: ExhaustedResource::Hold
                }))
            )
        }));
    }
    assert!(stage_refusals > 0 && voice_refusals > 0);
    assert!(coverage.staged_peak.iter().all(|value| *value > 0));
    let pressure = driver.control.mixed_load_pressure().unwrap();
    assert!(
        pressure
            .staged
            .iter()
            .chain(pressure.protected.iter())
            .chain(pressure.tombstones.iter())
            .all(|value| value.get() == 0)
    );
    driver.each(SongSwitch::disable);
    driver.callback();
    driver.each(|control| control.poll(|| project.clone()));
    assert!(driver.control.last_mixed_retirement().is_some());
    assert!(
        driver.control.retired_mixed_recordings()[0]
            .retirement()
            .is_ok()
    );
    let _run = driver.finish();
}

#[test]
fn combined_raw_exhaustion_stays_terminal_after_an_edit_and_monitor_install() {
    let (mut driver, project, _coverage) = active(Mode::CheckedSolo);
    // Keep the reference out of this terminal path: it has no raw recorder to fault.
    // The normal replay and sound-overload control provide sample equivalence.
    assert!(driver.reference.is_none());
    note(&mut driver.control, SoftwareSource::ComputerKeyboard, true);
    let mut sounding = false;
    for _ in 0..8 {
        driver.step(&project, true, &mut Coverage::default());
        sounding |= !driver.last_silent;
    }
    assert!(
        sounding && !driver.last_silent,
        "the terminal fault must silence previously sounding output"
    );
    for _ in 0..4097 {
        driver.control.mixed_input(
            SoftwareSource::ComputerKeyboard,
            Midi1Input::from_bytes([0xe0, 0, 64]).unwrap(),
        );
    }
    driver.callback();
    assert!(driver.last_silent);
    driver.callback();
    assert!(driver.last_silent);
    driver.control.poll(|| project.clone());
    assert!(driver.control.needs_disable());
    driver.control.disable();
    driver.callback();
    driver.control.poll(|| project.clone());
    let result = &driver.control.retired_mixed_recordings()[0];
    assert!(result.retirement().is_err());
    let ticket = result.recording().retained_results().next().unwrap();
    let raw = result.recording().result(ticket).unwrap();
    assert_eq!(raw.records().count(), 4096);
    assert_ne!(raw.effective_outcome(), CaptureOutcome::Complete);
    assert!(
        raw.records()
            .all(|record| !matches!(record.audition(), AuditionTrace::SoftwarePending(_)))
    );
    assert!(
        driver
            .control
            .take_notices()
            .iter()
            .any(|notice| notice.contains("terminal raw capture stop"))
    );

    let _run = driver.finish();
}

#[test]
fn freshness_check_rejects_a_disabled_monitor_and_recovers_after_reopen() {
    let (mut driver, project, mut coverage) = active(Mode::Checked);
    assert!(await_fresh_monitor(&mut driver, &project, &mut coverage));
    driver.control.pause_mixed_monitor_reads_for_test(true);
    // The cached nonempty view stays visible, but at most one old request can complete.
    assert!(driver.control.mixed_monitor().is_some());
    assert!(!await_fresh_monitor(&mut driver, &project, &mut coverage));
    assert!(
        driver
            .control
            .mixed_monitor()
            .is_some_and(|read| !read.observation.ended && read.observation.frames.as_u64() > 0)
    );
    driver.control.pause_mixed_monitor_reads_for_test(false);
    assert!(await_fresh_monitor(&mut driver, &project, &mut coverage));
    driver.control.mixed_set_monitoring(false);
    assert!(!await_fresh_monitor(&mut driver, &project, &mut coverage));
    driver.control.mixed_set_monitoring(true);
    assert!(await_fresh_monitor(&mut driver, &project, &mut coverage));
    driver.each(SongSwitch::disable);
    driver.callback();
    driver.each(|control| control.poll(|| project.clone()));
    let _run = driver.finish();
}
