//! P00B-T005: non-default sentinels for historically omitted project data.
//!
//! These tests exercise file and recovery persistence, not GUI reconstruction
//! or V2 conversion. The mutation control ensures every named sentinel matters.

use std::sync::Arc;
use std::time::{Duration as WallDuration, SystemTime};

use pertylizer::bundle::{load_bundle, save_bundle};
use pertylizer::patch::{ModuleBuilder, Patch};
use pertylizer::project::{GlobalProjectState, ProjectFile};
use pertylizer::recovery::RecoveryStore;
use serde_json::{Value, json};
use synth_core::audio::DeviceSampleRate;
use synth_core::{
    ChannelCount, InstrumentId, MidiNote, ModuleType, NormalizedValue, SampleCount, SampleId,
};
use synth_sampler::{
    CropRegion, FrameIndex, LoopRegion, Sample, SampleLibrary, SampleMeta, SampleSource,
};
use synth_sequencer::{
    AutomationPoint, AutomationTarget, Duration, GlobalParam, PatternTick, Song, Tick,
};

fn fixture() -> ProjectFile {
    let mut patch = Patch::new("Omission sentinels");
    patch.add_module(ModuleBuilder::new(1, ModuleType::Oscillator).build());
    patch.add_module(ModuleBuilder::new(1, ModuleType::Oscilloscope).build());
    patch.add_module(ModuleBuilder::new(1, ModuleType::Delay).build());
    patch.add_module(ModuleBuilder::new(1, ModuleType::Reverb).build());
    let mut patch = serde_json::to_value(patch).expect("encode fixture patch");
    patch["modules"][0]["position"] = json!({"x": 137.5, "y": -29.25});
    patch["settings"]["canvas_size"] = json!({"width": 1837.0, "height": 947.0});
    patch["settings"]["effect_chain_order"] = json!(["rev-1", "dly-1"]);
    patch["groups"] = json!([{
        "id": 17, "name": "Authored grouping", "color": "#123456FF",
        "members": ["osc-1"], "collapsed": true,
        "position": {"x": 37.0, "y": 91.0},
        "exposed_inputs": [],
        "exposed_outputs": [{"label": "Voice", "module_id": "osc-1", "port": "out"}]
    }]);
    let instrument = serde_json::from_value(json!({
        "id": 7, "name": "Sentinel instrument", "channel": 3,
        "volume": 0.625, "pan": -0.25, "muted": false, "solo": false,
        "patch": patch
    }))
    .expect("decode fixture instrument");
    let mut song = Song::new("Phase 0B omission fixture");
    let pattern_id = song.create_pattern(Duration(1920));
    let track_id = song.create_track("Sentinel track");
    song.track_mut(track_id).expect("fixture track").instrument = InstrumentId::new(7);
    assert!(song.place_pattern(pattern_id, track_id, Tick(480)));
    song.pattern_mut(pattern_id)
        .expect("fixture pattern")
        .get_or_create_automation(AutomationTarget::Global(GlobalParam::MasterVolume))
        .add_point(AutomationPoint::new(
            PatternTick(120),
            NormalizedValue::new(0.375),
        ));
    song.set_transport_loop(Some(synth_sequencer::LoopRegion {
        start: Tick(480),
        end: Tick(1920),
        enabled: true,
    }));
    let return_id = song.create_return_bus("Sentinel return");
    let global = GlobalProjectState {
        master_effects: vec![
            ModuleBuilder::new(9, ModuleType::Reverb)
                .param_f("mix", 0.375)
                .build(),
        ],
        return_bus_effects: vec![pertylizer::project::ReturnBusEffectsState {
            id: return_id.0,
            effects: vec![
                ModuleBuilder::new(8, ModuleType::Delay)
                    .param_f("mix", 0.625)
                    .build(),
            ],
        }],
        ..GlobalProjectState::default()
    };
    ProjectFile::new(
        vec![instrument],
        7,
        Some("Sentinel composer".into()),
        song,
        global,
    )
}

/// Explicit JSON paths keep the coverage claim independent of a whole-object
/// round trip: deleting a defaulted field from both sides cannot hide it.
fn sentinel_paths(project: &Value) -> [&str; 11] {
    let paths = [
        "/instruments/0/patch/modules/0/position",
        "/instruments/0/patch/modules/1",
        "/instruments/0/patch/groups",
        "/instruments/0/patch/settings/canvas_size",
        "/instruments/0/patch/settings/effect_chain_order",
        "/global/master_effects",
        "/global/return_bus_effects",
        "/active_instrument_id",
        "/author",
        "/song/transport_loop",
        "/song/patterns/0/automation",
    ];
    for path in paths {
        let value = project
            .pointer(path)
            .expect("fixture must emit every named field");
        assert!(!value.is_null(), "populated sentinel {path}");
        if let Some(values) = value.as_array() {
            assert!(!values.is_empty(), "nonempty sentinel {path}");
        }
    }
    assert_eq!(
        project.pointer(paths[0]),
        Some(&json!({"x": 137.5, "y": -29.25}))
    );
    assert_eq!(project.pointer(paths[4]), Some(&json!(["rev-1", "dly-1"])));
    assert_eq!(project.pointer(paths[7]), Some(&json!(7)));
    assert_eq!(
        project.pointer("/instruments/0/patch/modules/1/type"),
        Some(&json!("oscilloscope"))
    );
    assert_eq!(
        project.pointer(paths[2]),
        Some(&json!([{
            "id": 17, "name": "Authored grouping", "color": "#123456FF",
            "members": ["osc-1"], "collapsed": true,
            "position": {"x": 37.0, "y": 91.0},
            "exposed_outputs": [{"label": "Voice", "module_id": "osc-1", "port": "out"}]
        }]))
    );
    assert_eq!(
        project.pointer(paths[3]),
        Some(&json!({"width": 1837.0, "height": 947.0}))
    );
    assert_eq!(
        project.pointer("/global/master_effects/0/parameters/mix"),
        Some(&json!(0.375))
    );
    assert_eq!(
        project.pointer("/global/return_bus_effects/0/effects/0/parameters/mix"),
        Some(&json!(0.625))
    );
    assert_eq!(
        project.pointer("/song/patterns/0/automation/0/points/0/tick"),
        Some(&json!(120))
    );
    assert_eq!(
        project.pointer("/song/patterns/0/automation/0/points/0/value"),
        Some(&json!(0.375))
    );
    assert_eq!(
        project.pointer(paths[9]),
        Some(&json!({"start": 480, "end": 1920, "enabled": true}))
    );
    paths
}

fn assert_sentinels(expected: &Value, actual: &Value) {
    for path in sentinel_paths(expected) {
        let value = expected.pointer(path).expect("populated sentinel");
        assert_eq!(actual.pointer(path), Some(value), "lost sentinel {path}");
    }
    assert_eq!(actual, expected, "complete project payload");
}

#[test]
fn omission_sentinels_survive_plain_file_and_recovery() {
    let project = fixture();
    let expected = serde_json::to_value(&project).expect("encode expected");
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("sentinels.ptz");
    project.save(&path).expect("save");
    let loaded = ProjectFile::load(&path).expect("load");
    assert_sentinels(
        &expected,
        &serde_json::to_value(loaded).expect("encode loaded"),
    );
    let store = RecoveryStore::open_in(dir.path().join("recovery")).expect("store");
    let now = SystemTime::UNIX_EPOCH + WallDuration::from_secs(1_000);
    store
        .write_snapshot(&project, None, None, "Sentinels", now)
        .expect("snapshot");
    let entry = store.find_recoverable(now).expect("recoverable snapshot");
    assert!(!entry.load_is_bundle());
    let recovered = entry.load().expect("recover");
    assert_sentinels(
        &expected,
        &serde_json::to_value(recovered).expect("encode recovered"),
    );
}

#[test]
fn every_omission_sentinel_detects_a_dropped_field() {
    let expected = serde_json::to_value(fixture()).expect("encode expected");
    for path in sentinel_paths(&expected) {
        let mut damaged = expected.clone();
        let (parent, key) = path.rsplit_once('/').expect("JSON pointer");
        let container = damaged.pointer_mut(parent).expect("parent");
        if let Some(object) = container.as_object_mut() {
            assert!(object.remove(key).is_some());
        } else {
            let index: usize = key.parse().expect("array index");
            container.as_array_mut().expect("array").remove(index);
        }
        assert_ne!(
            damaged.pointer(path),
            expected.pointer(path),
            "undetected omission {path}"
        );
        // Optional V1 fields may decode to defaults; required fields may reject.
        // Either outcome must differ from the original fixture.
        if let Ok(decoded) = serde_json::from_value::<ProjectFile>(damaged) {
            assert_ne!(
                serde_json::to_value(decoded).expect("encode damaged"),
                expected
            );
        }
    }
}

fn sample_library() -> SampleLibrary {
    let mut library = SampleLibrary::new();
    let id = SampleId::new(41);
    let sample = Sample::new(
        SampleMeta {
            id,
            name: "Nonzero PCM".into(),
            description: String::new(),
            sample_rate: DeviceSampleRate::new(48_000),
            channels: ChannelCount::Mono,
            frame_count: SampleCount::new(8),
            root_note: Some(MidiNote::new(57)),
            loop_region: Some(LoopRegion {
                start: FrameIndex::new(2),
                end: FrameIndex::new(6),
                crossfade: SampleCount::new(1),
            }),
            crop: Some(CropRegion {
                start: FrameIndex::new(1),
                end: FrameIndex::new(7),
            }),
            source: SampleSource::Generated,
        },
        Arc::from([0.0, 0.125, -0.25, 0.375, -0.5, 0.625, -0.75, 0.875]),
    );
    assert_eq!(library.add_with_id(sample, id), id);
    library
}

fn assert_sample(expected: &SampleLibrary, actual: &SampleLibrary) {
    assert_eq!(actual.len(), 1);
    let id = SampleId::new(41);
    let expected = expected.get(id).expect("original sample");
    let actual = actual.get(id).expect("retained sample ID");
    assert_eq!(
        actual.data, expected.data,
        "all PCM values, not just buffer length"
    );
    assert_eq!(actual.meta.name, expected.meta.name);
    assert_eq!(actual.meta.sample_rate, expected.meta.sample_rate);
    assert_eq!(actual.meta.channels, expected.meta.channels);
    assert_eq!(actual.meta.frame_count, expected.meta.frame_count);
    assert_eq!(actual.meta.root_note, expected.meta.root_note);
    assert_eq!(actual.meta.loop_region, expected.meta.loop_region);
    assert_eq!(actual.meta.crop, expected.meta.crop);
    // V1 BundleSampleEntry has no source/description fields. This fixture does
    // not claim to preserve them; Phase 0B's decision packet records that gap.
}

#[test]
fn omission_sentinels_and_pcm_survive_bundle_and_recovery() {
    let project = fixture();
    let expected = serde_json::to_value(&project).expect("encode expected");
    let library = sample_library();
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("sentinels.ptz.zip");
    save_bundle(&project, &library, &path).expect("save bundle");
    let mut loaded_library = SampleLibrary::new();
    let loaded = load_bundle(&path, &mut loaded_library).expect("load bundle");
    assert_sentinels(
        &expected,
        &serde_json::to_value(loaded).expect("encode bundle"),
    );
    assert_sample(&library, &loaded_library);
    let store = RecoveryStore::open_in(dir.path().join("recovery")).expect("store");
    let now = SystemTime::UNIX_EPOCH + WallDuration::from_secs(1_000);
    store
        .write_snapshot(&project, Some(&library), None, "Sentinels", now)
        .expect("snapshot");
    let entry = store.find_recoverable(now).expect("recoverable bundle");
    assert!(entry.load_is_bundle());
    let mut recovered_library = SampleLibrary::new();
    let recovered =
        load_bundle(&entry.snapshot_path, &mut recovered_library).expect("recover bundle");
    assert_sentinels(
        &expected,
        &serde_json::to_value(recovered).expect("encode recovery"),
    );
    assert_sample(&library, &recovered_library);
}
