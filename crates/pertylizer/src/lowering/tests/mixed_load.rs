//! Deterministic combined-owner replay; timing is a separate opt-in observation.
use super::*;
use crate::lowering::app::{EngineSwitch, SoftwareSource};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::mpsc, thread, time::Instant};
use synth_engine_v2::{
    recording::{
        CaptureOutcome,
        notes::{AuditionTrace, Midi1Input, SoftwareSoundKind},
    },
    time::PlanPosition,
};

#[path = "mixed_load/driver.rs"]
mod driver;
use driver::{Driver, Mode};
#[path = "mixed_load/overload.rs"]
mod overload;

const PARTITIONS: [usize; 7] = [1, 63, 64, 255, 256, 511, 1024];
const STEPS: usize = 512;
const STALL: usize = 96;

#[derive(Default, Debug, serde::Serialize)]
struct Coverage {
    sessions: usize,
    pauses: usize,
    plays: usize,
    loops: usize,
    seeks: usize,
    monitor_reopens: usize,
    monitor_checkpoints: usize,
    stalled_callbacks: usize,
    takes: usize,
    raw_records: usize,
    sound_reports: usize,
    sound_splits: usize,
    compatible_installs: usize,
    reset_installs: usize,
    monitor_nonempty_samples: usize,
    max_monitor_drop: u64,
    max_monitor_behind: u64,
    staged_peak: [usize; 2],
    protected_peak: [usize; 2],
    tombstone_peak: [usize; 2],
    max_recording_bytes: u64,
    supplemental_bytes: u64,
}

fn note(control: &mut SongSwitch, source: SoftwareSource, down: bool) {
    let key = match source {
        SoftwareSource::ComputerKeyboard => 62,
        SoftwareSource::OnScreenKeyboard => 69,
    };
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
fn sample(control: &SongSwitch, coverage: &mut Coverage) {
    let pressure = control.mixed_load_pressure().unwrap();
    for lane in 0..2 {
        let staged = pressure.staged[lane].get();
        let protected = pressure.protected[lane].get();
        assert!(
            staged + protected <= 32,
            "source lane exceeded its declared cells"
        );
        coverage.staged_peak[lane] = coverage.staged_peak[lane].max(staged);
        coverage.protected_peak[lane] = coverage.protected_peak[lane].max(protected);
        coverage.tombstone_peak[lane] =
            coverage.tombstone_peak[lane].max(pressure.tombstones[lane].get());
    }
    let bytes = control.mixed_recording().unwrap().bytes_reserved().get();
    assert!(bytes <= 8 * 1024 * 1024);
    coverage.max_recording_bytes = coverage.max_recording_bytes.max(bytes);
    let supplement = control.mixed_capture_monitor_bytes().unwrap().get();
    assert_eq!(supplement, 37 * 1024 * 1024);
    coverage.supplemental_bytes = supplement;
    assert!(control.retired_mixed_recordings().is_empty());
    if let Some(read) = control.mixed_monitor() {
        assert_eq!(Some(read.observation.plan), control.rendered_plan_id());
        if !read.observation.ended && read.observation.frames.as_u64() > 0 {
            coverage.monitor_nonempty_samples += 1;
        }
        coverage.max_monitor_drop = coverage
            .max_monitor_drop
            .max(read.observation.dropped.as_u64());
        coverage.max_monitor_behind = coverage
            .max_monitor_behind
            .max(read.observation.behind.as_u64());
    }
}
fn settle(driver: &mut Driver, project: &crate::project::ProjectFile, coverage: &mut Coverage) {
    for _ in 0..48 {
        driver.step(project, true, coverage);
    }
    assert!(!driver.control.mixed_reset_pending_for_test());
    assert!(driver.control.rendered_plan_id().is_some());
}
fn replace(
    driver: &mut Driver,
    project: &mut crate::project::ProjectFile,
    reset: bool,
    coverage: &mut Coverage,
) {
    let before = driver.control.rendered_plan_id().unwrap();
    let sound_epoch = driver.control.mixed_load_pressure().unwrap().sound_epoch;
    let epoch = driver.control.mixed_recording().unwrap().session();
    if reset {
        let module = project.instruments[0]
            .patch
            .modules
            .iter_mut()
            .find(|m| m.module_type == synth_core::ModuleType::Envelope)
            .unwrap();
        module.parameters.insert(
            "attack".to_owned(),
            crate::patch::ParamValue::Float(if coverage.reset_installs.is_multiple_of(2) {
                0.025
            } else {
                0.04
            }),
        );
    } else {
        project.global.master_volume =
            synth_core::Gain::new(if project.global.master_volume.as_f32() > 0.5 {
                0.37
            } else {
                0.8
            });
    }
    driver.each(|control| control.project_changed(|| project.clone()));
    settle(driver, project, coverage);
    assert_ne!(driver.control.rendered_plan_id().unwrap(), before);
    require_monitor(driver, project, coverage);
    let after = driver.control.mixed_load_pressure().unwrap().sound_epoch;
    if reset {
        assert_ne!(after, sound_epoch);
    } else {
        assert_eq!(after, sound_epoch);
    }
    assert_eq!(driver.control.mixed_recording().unwrap().session(), epoch);
    if reset {
        coverage.reset_installs += 1;
    } else {
        coverage.compatible_installs += 1;
    }
}
fn validate_take(control: &SongSwitch, expected: usize, coverage: &mut Coverage) {
    let recording = control.mixed_recording().unwrap();
    let ticket = recording.retained_results().last().unwrap();
    let result = recording.result(ticket).unwrap();
    assert_eq!(result.effective_outcome(), CaptureOutcome::Complete);
    assert_eq!(
        result.records().count(),
        expected,
        "context={:?} records={:?}",
        result.context().window(),
        result.records().collect::<Vec<_>>()
    );
    let mut previous = None;
    for record in result.records() {
        assert!(previous.is_none_or(|at| record.stamp().nominal() >= at));
        previous = Some(record.stamp().nominal());
        let AuditionTrace::SoftwareResolved(packet) = record.audition() else {
            panic!("unresolved raw packet")
        };
        match result.software_outcome(packet).unwrap().kind() {
            SoftwareSoundKind::Report => coverage.sound_reports += 1,
            SoftwareSoundKind::Split => coverage.sound_splits += 1,
            other => panic!("unexpected sound result in normal replay: {other:?}"),
        }
    }
    coverage.raw_records += expected;
    coverage.takes += 1;
}
fn await_fresh_monitor(
    driver: &mut Driver,
    project: &crate::project::ProjectFile,
    coverage: &mut Coverage,
) -> bool {
    let mut before = driver.control.mixed_load_pressure().unwrap().monitor_read;
    let mut completions = 0;
    for _ in 0..14 {
        driver.step(project, true, coverage);
        let after = driver.control.mixed_load_pressure().unwrap().monitor_read;
        if after != before {
            completions += 1;
            before = after;
        }
        // At most one read can predate this check. Require a second real read
        // completion and nonempty current-plan frames; a cached view cannot pass.
        if completions >= 2
            && driver
                .control
                .mixed_monitor()
                .is_some_and(|read| !read.observation.ended && read.observation.frames.as_u64() > 0)
        {
            return true;
        }
    }
    false
}
fn require_monitor(
    driver: &mut Driver,
    project: &crate::project::ProjectFile,
    coverage: &mut Coverage,
) {
    assert!(
        await_fresh_monitor(driver, project, coverage),
        "monitor failed to deliver fresh nonempty current-plan frames"
    );
    coverage.monitor_checkpoints += 1;
}
fn session(driver: &mut Driver, coverage: &mut Coverage) {
    let mut project = corpus_project("subtractive-voice");
    driver.each(|control| assert!(control.enable_mixed(&project, project.instruments[0].id)));
    let mut compiled_sound = false;
    for index in 0..8 {
        driver.step(&project, true, coverage);
        if index >= 4 {
            assert!(driver.control.rendered_plan_id().is_some());
            compiled_sound |= !driver.last_silent;
        }
    }
    assert!(
        compiled_sound,
        "compiled-only warmup must sound before any live publication"
    );
    let session = driver.control.mixed_recording().unwrap().session();
    driver.start_take(&project, coverage);
    for index in 0..STEPS {
        if index % 64 == 0 || index % 64 == 32 {
            driver.each(|control| {
                for source in [
                    SoftwareSource::ComputerKeyboard,
                    SoftwareSource::OnScreenKeyboard,
                ] {
                    note(control, source, index % 64 == 0);
                }
            });
            sample(&driver.control, coverage);
        }
        if index % 64 == 16 {
            replace(driver, &mut project, index == 144 || index == 400, coverage);
        }
        match index {
            96 => {
                for _ in 0..STALL {
                    driver.step(&project, false, coverage);
                }
                coverage.stalled_callbacks += STALL;
                require_monitor(driver, &project, coverage);
            }
            200 => {
                driver.each(|control| control.mixed_pause(false));
                settle(driver, &project, coverage);
                assert!(!driver.control.is_playing());
                coverage.pauses += 1;
            }
            216 => {
                driver.each(SongSwitch::mixed_play);
                settle(driver, &project, coverage);
                assert!(driver.control.is_playing());
                coverage.plays += 1;
            }
            264 => {
                driver.each(|control| control.mixed_loop(true));
                settle(driver, &project, coverage);
                assert!(driver.control.mixed_looping());
                coverage.loops += 1;
            }
            328 => {
                driver.each(|control| control.mixed_seek(PlanPosition::new(1234)));
                settle(driver, &project, coverage);
                assert!(!driver.control.mixed_looping());
                assert_eq!(
                    driver.control.mixed_anchor_position_for_test(),
                    Some(PlanPosition::new(1234))
                );
                coverage.seeks += 1;
            }
            416 => driver.control.mixed_set_monitoring(false),
            447 => assert!(driver.control.mixed_monitor().is_none()),
            448 => {
                driver.control.mixed_set_monitoring(true);
                coverage.monitor_reopens += 1;
            }
            _ => {}
        }
        driver.step(&project, true, coverage);
    }
    require_monitor(driver, &project, coverage);
    assert!(driver.control.mixed_stop_recording());
    settle(driver, &project, coverage);
    validate_take(&driver.control, 32, coverage);
    // Re-arm without releasing the first result. The third arm must refuse later.
    driver.start_take(&project, coverage);
    driver.each(|control| note(control, SoftwareSource::ComputerKeyboard, true));
    for _ in 0..8 {
        driver.step(&project, true, coverage);
    }
    driver.each(|control| note(control, SoftwareSource::ComputerKeyboard, false));
    for _ in 0..8 {
        driver.step(&project, true, coverage);
    }
    assert!(driver.control.mixed_stop_recording());
    settle(driver, &project, coverage);
    validate_take(&driver.control, 2, coverage);
    assert!(!driver.control.mixed_start_recording());
    let expected_refusal = driver.control.take_notices();
    assert_eq!(expected_refusal.len(), 1, "{expected_refusal:?}");
    assert!(expected_refusal[0].contains("Note capture refused"));
    driver.each(SongSwitch::disable);
    driver.callback();
    driver.each(|control| control.poll(|| project.clone()));
    assert!(driver.control.is_released());
    let closed = driver
        .control
        .take_retired_mixed_recording(session)
        .unwrap();
    assert!(closed.retirement().is_ok(), "{:?}", closed.retirement());
    assert!(closed.observations().is_ok());
    assert_eq!(closed.recording().retained_results().count(), 2);
    assert!(driver.control.retired_mixed_recordings().is_empty());
    driver.each(|control| assert!(control.take_notices().is_empty()));
    coverage.sessions += 1;
}
fn replay(rate: DeviceSampleRate, rounds: usize, mode: Mode) -> (Coverage, driver::Run) {
    let mut driver = Driver::new(rate, mode);
    let mut coverage = Coverage::default();
    for _ in 0..rounds {
        session(&mut driver, &mut coverage);
    }
    assert_eq!(coverage.sessions, rounds);
    for count in [
        coverage.pauses,
        coverage.plays,
        coverage.loops,
        coverage.seeks,
        coverage.monitor_reopens,
    ] {
        assert_eq!(count, rounds);
    }
    assert_eq!(coverage.stalled_callbacks, rounds * STALL);
    assert_eq!(coverage.monitor_checkpoints, rounds * 10);
    assert_eq!(coverage.takes, rounds * 2);
    assert_eq!(coverage.raw_records, rounds * 34);
    assert_eq!(coverage.compatible_installs, rounds * 6);
    assert_eq!(coverage.reset_installs, rounds * 2);
    assert!(coverage.monitor_nonempty_samples > 0 && coverage.max_monitor_drop > 0);
    assert!(coverage.staged_peak.iter().all(|count| *count > 0));
    assert!(coverage.protected_peak.iter().all(|count| *count > 0));
    let run = driver.finish();
    assert!(run.nonzero);
    (coverage, run)
}

#[test]
fn combined_mixed_application_replay_preserves_samples_raw_input_and_bounded_owners() {
    for hz in [44_100, 48_000, 96_000, 192_000] {
        let (_coverage, _run) = replay(DeviceSampleRate::new(hz), 2, Mode::Checked);
    }
}

fn source_fingerprint() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let listed = std::process::Command::new("git")
        .current_dir(&root)
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "crates",
            "Cargo.toml",
            "Cargo.lock",
            ".cargo",
            "rust-toolchain.toml",
        ])
        .output()
        .unwrap();
    assert!(listed.status.success());
    let mut names: Vec<_> = String::from_utf8(listed.stdout)
        .unwrap()
        .lines()
        .filter(|name| name.ends_with(".rs") || name.ends_with(".toml") || name.ends_with(".lock"))
        .map(str::to_owned)
        .collect();
    names.push("corpus/v2-reference/projects/subtractive-voice.ptz".to_owned());
    names.sort();
    names.dedup();
    let mut hash = Sha256::new();
    for name in names {
        hash.update(u64::try_from(name.len()).unwrap().to_le_bytes());
        hash.update(name.as_bytes());
        let bytes = std::fs::read(root.join(name)).unwrap();
        hash.update(u64::try_from(bytes.len()).unwrap().to_le_bytes());
        hash.update(bytes);
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
#[test]
#[ignore = "explicit release replay; synthetic callback observations do not select production limits"]
fn calibrate_combined_mixed_application_load() {
    let build_mode = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    assert_eq!(
        build_mode, "release",
        "use --release for elapsed observations"
    );
    let compiler = std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .unwrap();
    assert!(compiler.status.success());
    let fingerprint = source_fingerprint();
    let executable = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let executable_sha256: String = Sha256::digest(&executable)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    drop(executable);
    println!(
        "mixed_application_environment {}",
        serde_json::json!({
            "schema_version": 1, "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "parallelism": thread::available_parallelism().unwrap().get(),
            "executable_sha256": executable_sha256,
            "features": {"gui_egui": cfg!(feature = "gui-egui"), "mcp": cfg!(feature = "mcp"), "osc": cfg!(feature = "osc"), "rt_profiling": cfg!(feature = "rt-profiling")},
            "rustflags": std::env::var_os("RUSTFLAGS"),
            "cargo_encoded_rustflags": std::env::var_os("CARGO_ENCODED_RUSTFLAGS"),
            "runtime_rustc": String::from_utf8(compiler.stdout).unwrap().trim(),
            "source_sha256": fingerprint, "build": build_mode, "rounds_per_rate": 32,
            "partitions": PARTITIONS, "timing_scope": "all switch callbacks including setup and removal",
            "qualification": "synthetic-software-only", "allocation_counter_in_timed_arm": false,
            "reference_renderer_in_timed_arm": false,
        })
    );
    for hz in [44_100, 48_000, 96_000, 192_000] {
        let (checked_coverage, checked) = replay(DeviceSampleRate::new(hz), 32, Mode::Checked);
        let (coverage, mut run) = replay(DeviceSampleRate::new(hz), 32, Mode::Timed);
        assert_eq!(run.samples_sha256, checked.samples_sha256);
        assert_eq!(run.callbacks, checked.callbacks);
        assert_eq!(run.frames, checked.frames);
        let mut timings = Vec::new();
        for (frames, observations) in &mut run.durations {
            observations.sort_unstable();
            let count = observations.len();
            timings.push(serde_json::json!({"frames": frames, "callbacks": count,
                "ns_p50": observations[(count - 1) / 2],
                "ns_p99": observations[(count * 99).div_ceil(100) - 1],
                "ns_max": observations[count - 1]}));
        }
        println!(
            "mixed_application_load {}",
            serde_json::json!({
                "schema_version": 1, "rate_hz": hz, "source_sha256": fingerprint,
                "callbacks": run.callbacks, "rendered_frames": run.frames,
                "samples_sha256": run.samples_sha256, "coverage": coverage,
                "allocation_checked_callbacks": checked.callbacks, "checked_coverage": checked_coverage,
                "callback_observations": timings,
            })
        );
    }
    assert_eq!(
        source_fingerprint(),
        fingerprint,
        "source snapshot changed during collection"
    );
}
