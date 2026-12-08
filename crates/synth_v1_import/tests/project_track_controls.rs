//! Track controls are component evidence, not a whole-project converter.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod root;
#[path = "support/project_instrument_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use std::sync::Arc;
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{AllocationAuthority, AllocationBatch},
    document::{InstrumentTrack, ProjectCandidate, ProjectDocument, Track},
    format::FormatReadLimits,
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyTrackCount, LegacyTrackKey,
                song::{LegacySectionCount, timeline::LegacyPatternCount},
            },
        },
        saved_mod_pool::LegacyModGraphCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
struct Fixture {
    capture: Arc<SourceCapture>,
    authority: AllocationAuthority,
    allocation: AllocationBatch,
    owners: ReservedProjectOwners,
    candidate: ProjectCandidate,
    assets: CanonicalAssets,
}
impl Fixture {
    fn new(version: &str, tracks: &str, instruments: Value, retained: &[u64]) -> Self {
        let text = format!(
            r#"{{"file_type":"project","version":"{version}","instruments":{instruments},"song":{{"tracks":{tracks},"patterns":[]}}}}"#
        );
        let capture = Arc::new(
            SourceCapture::plain(
                text.as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(2_000_000),
                    values: JsonValueCount::new(10_000),
                    pointers: JsonPointerBytes::new(1_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let (mut candidate, assets) = root::fixture();
        candidate.tracks.clear();
        candidate.placements.clear();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let census = ProjectOwnerCensus::capture(
            capture.primary().clone(),
            ProjectCensusLimits {
                instruments: LegacyInstrumentCount::new(100),
                tracks: LegacyTrackCount::new(100),
                patterns: LegacyPatternCount::new(100),
                returns: LegacyReturnCount::new(100),
                sections: LegacySectionCount::new(100),
                note_graphs: LegacyNotePoolGraphCount::new(100),
                mod_graphs: LegacyModGraphCount::new(100),
                total: ProjectOwnerCount::new(100),
            },
        )
        .unwrap();
        let (owners, allocation) = reserve_project_owners(census, authority.begin(), &authority)
            .unwrap()
            .into_parts();
        let metadata = serde_json::from_value(json!({"name":"Patch","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]})).unwrap();
        for id in retained {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = owners
                .resolve(
                    capture.primary(),
                    &allocation,
                    &authority,
                    ProjectOwnerKey::Instrument(LegacyInstrumentId::new(*id)),
                )
                .unwrap()
            else {
                panic!("reserved instrument");
            };
            candidate
                .instruments
                .push(shared::instrument(*owner, &metadata));
        }
        Self {
            capture,
            authority,
            allocation,
            owners,
            candidate,
            assets,
        }
    }
    fn convert(&self, id: u16) -> Result<ConvertedProjectTrackControls, ProjectTrackControlsError> {
        convert_project_track_controls(ProjectTrackControlsContext {
            owners: &self.owners,
            allocation: &self.allocation,
            authority: &self.authority,
            source_id: LegacyTrackKey::new(id),
            instruments: &self.candidate.instruments,
            fields: SourceRecordFieldCount::new(100),
        })
    }
    fn append(&mut self, converted: &ConvertedProjectTrackControls) {
        let values = converted.values();
        self.candidate
            .tracks
            .push(Track::Instrument(InstrumentTrack {
                id: converted.track(),
                metadata: values.metadata.clone(),
                mix: values.mix.clone(),
                instrument: values.instrument,
                sends: Vec::new(),
                automation: Vec::new(),
            }));
    }
    fn native(&self) -> ProjectDocument {
        let mut candidate = self.candidate.clone();
        candidate.allocation = self.allocation.candidate_snapshot(&self.authority).unwrap();
        candidate.validate(&self.assets).unwrap()
    }
}
fn instruments() -> Value {
    json!([{"id":0,"patch":{"modules":[],"connections":[]}}])
}
fn track(id: u16) -> Value {
    json!({"id":id,"name":"Track","description":"Notes","instrument":0,"volume":0.75,"pan":-0.25,"mute":false,"solo":true,"color":{"r":12,"g":34,"b":56},"mode":"Polyphonic","sends":[]})
}
fn numeric_track(volume: &str, pan: &str) -> String {
    let mut row = track(0);
    row.as_object_mut().unwrap().remove("volume");
    row.as_object_mut().unwrap().remove("pan");
    let text = row.to_string();
    format!(
        "{},\"volume\":{volume},\"pan\":{pan}}}",
        text.strip_suffix('}').unwrap()
    )
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1_000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn report(
    f: &Fixture,
    converted: ConvertedProjectTrackControls,
    native: &ProjectDocument,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    converted.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
#[test]
fn track_controls_match_actual_v1_object_and_positional_decoders_without_changing_instance_policy()
{
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let row = if positional {
                json!([0,"Track","Notes",0,0.75,-0.25,false,true,[12,34,56],{"Polyphonic":null},[]])
            } else {
                track(0)
            };
            let source: synth_sequencer::SequencerTrack =
                serde_json::from_str(&row.to_string()).unwrap();
            let mut f = Fixture::new(version, &json!([row]).to_string(), instruments(), &[0]);
            let original = f.candidate.instruments[0].performance.clone();
            let converted = f.convert(0).unwrap();
            let values = converted.values();
            assert_eq!(values.metadata.name, source.name);
            assert_eq!(values.metadata.description, source.description);
            assert_eq!(
                serde_json::to_value(values.metadata.color).unwrap(),
                json!([12, 34, 56, 255])
            );
            assert_eq!(
                values.mix.volume.as_normalized().as_f32().to_bits(),
                source.volume.as_f32().to_bits()
            );
            assert_eq!(
                values.mix.pan.as_f32().to_bits(),
                source.pan.as_f32().to_bits()
            );
            assert_eq!(values.mix.mute, source.mute);
            assert_eq!(values.instrument, Some(f.candidate.instruments[0].id));
            f.append(&converted);
            let native = f.native();
            let report = report(&f, converted, &native);
            assert_eq!(f.candidate.instruments[0].performance, original);
            let mode = if positional {
                "/song/tracks/0/9"
            } else {
                "/song/tracks/0/mode"
            };
            assert!(report.entries().any(|entry| entry.path().as_str() == mode
                && matches!(
                    entry.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceType,
                        ..
                    }
                )));
            assert!(report.entries().any(|entry| matches!(
                entry.action(),
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored
                }
            )));
            if positional {
                assert!(!report.export_json().contains("/song/tracks/0/name"));
            }
        }
    }
}
fn assert_scalar_rows(report: &ConversionReport, path: &str, expected: &[(Normalization, &str)]) {
    let actual: Vec<_> = report
        .entries()
        .filter(|entry| entry.path().as_str() == path)
        .map(|entry| match entry.action() {
            ReportAction::Normalized { reason, policy, .. } => {
                (*reason, policy.as_str().to_owned())
            }
            _ => panic!("unexpected non-normalized scalar row at {path}"),
        })
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(reason, policy)| (*reason, (*policy).to_owned()))
        .collect();
    assert_eq!(actual, expected, "{path}");
}
#[test]
fn source_numeric_clamps_rounding_and_native_zero_are_reported_against_real_v1_values() {
    use Normalization::{NativeDefault, SourceNumeric, SourceType};
    let policy = "v1_project_track_controls_v1";
    for (volume, pan, expected) in [
        ("-2.0", "2.0", vec![(SourceType, policy)]),
        (
            "1e38",
            "-1e38",
            vec![(SourceNumeric, policy), (SourceType, policy)],
        ),
        (
            "-0.0",
            "-0.0",
            vec![(SourceType, "native_zero_canonicalization_v1")],
        ),
        ("1e-9999", "1e-9999", vec![(SourceNumeric, policy)]),
        (
            "0.10000000000000001",
            "-0.10000000000000001",
            vec![(SourceNumeric, policy)],
        ),
    ] {
        let text = numeric_track(volume, pan);
        let source: synth_sequencer::SequencerTrack = serde_json::from_str(&text).unwrap();
        let mut f = Fixture::new("1.1", &format!("[{text}]"), instruments(), &[0]);
        let converted = f.convert(0).unwrap();
        assert_eq!(
            converted.values().mix.volume.as_normalized().as_f32(),
            source.volume.as_f32()
        );
        assert_eq!(converted.values().mix.pan.as_f32(), source.pan.as_f32());
        f.append(&converted);
        let native = f.native();
        let report = report(&f, converted, &native);
        for path in ["/song/tracks/0/volume", "/song/tracks/0/pan"] {
            assert_scalar_rows(&report, path, &expected);
        }
    }
    let text = numeric_track("1e9999", "-1e9999");
    assert!(serde_json::from_str::<synth_sequencer::SequencerTrack>(&text).is_err());
    let mut f = Fixture::new("1.1", &format!("[{text}]"), instruments(), &[0]);
    let converted = f.convert(0).unwrap();
    assert_eq!(converted.values().mix.volume.as_normalized().as_f32(), 1.0);
    assert_eq!(converted.values().mix.pan.as_f32(), 0.0);
    f.append(&converted);
    let native = f.native();
    let report = report(&f, converted, &native);
    for path in ["/song/tracks/0/volume", "/song/tracks/0/pan"] {
        assert_scalar_rows(&report, path, &[(NativeDefault, policy)]);
    }
}
#[test]
fn shared_instance_bindings_keep_different_track_mix_values_and_reordering_preserves_report_targets()
 {
    let mut second = track(2);
    second["volume"] = json!(0.25);
    second["pan"] = json!(0.5);
    second["mute"] = json!(true);
    let mut f = Fixture::new(
        "1.1",
        &json!([track(5), second]).to_string(),
        instruments(),
        &[0],
    );
    let a = f.convert(5).unwrap();
    let b = f.convert(2).unwrap();
    assert_eq!(a.values().instrument, b.values().instrument);
    assert_ne!(a.values().mix, b.values().mix);
    f.append(&a);
    f.append(&b);
    let Track::Instrument(first) = &mut f.candidate.tracks[0] else {
        panic!("track")
    };
    first.metadata.name = "Changed before apply".into();
    first.instrument = None;
    a.apply_to(first).unwrap();
    assert_eq!(first.metadata, a.values().metadata);
    assert_eq!(first.mix, a.values().mix);
    assert_eq!(first.instrument, a.values().instrument);
    let Track::Instrument(second) = &mut f.candidate.tracks[1] else {
        panic!("track")
    };
    let before = second.clone();
    assert!(matches!(
        a.apply_to(second),
        Err(ProjectTrackControlsError::Context)
    ));
    assert_eq!(*second, before);
    f.candidate.tracks.reverse();
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    a.emit_report(&mut report).unwrap();
    b.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    for (source, destination, value) in [
        (
            "/song/tracks/0/volume",
            "/tracks/1/instrument/mix/volume",
            "0.75",
        ),
        (
            "/song/tracks/1/volume",
            "/tracks/0/instrument/mix/volume",
            "0.25",
        ),
    ] {
        assert!(report.entries().any(|entry| entry.path().as_str() == source
            && matches!(entry.action(), ReportAction::Exact { destination: ReportDestination::SnapshotField { field } }
                if field.as_str() == destination) && entry.native_json() == Some(value)));
    }
}
#[test]
fn instrument_reference_defaults_invalid_identity_and_omitted_owner_dispositions_are_reported() {
    for case in 0..5 {
        let mut row = track(0);
        let (instruments, retained) = match case {
            0 => {
                row.as_object_mut().unwrap().remove("instrument");
                (instruments(), vec![0])
            }
            1 => {
                row["instrument"] = Value::Null;
                (instruments(), vec![0])
            }
            2 => {
                row["instrument"] = json!(99);
                (instruments(), vec![0])
            }
            3 => (json!([{"id":0},{"id":0}]), vec![]),
            _ => (instruments(), vec![]),
        };
        if case == 0 {
            let source: synth_sequencer::SequencerTrack =
                serde_json::from_str(&row.to_string()).unwrap();
            assert_eq!(source.instrument, LegacyInstrumentId::new(0));
        }
        let mut f = Fixture::new("1.1", &json!([row]).to_string(), instruments, &retained);
        let converted = f.convert(0).unwrap();
        assert_eq!(converted.values().instrument.is_some(), case == 0);
        f.append(&converted);
        let native = f.native();
        let report = report(&f, converted, &native);
        let path = "/song/tracks/0/instrument";
        assert!(report.entries().any(|entry| entry.path().as_str() == path
            && matches!(
                (case, entry.action()),
                (
                    0,
                    ReportAction::Normalized {
                        reason: Normalization::SourceDefault,
                        ..
                    },
                ) | (
                    1,
                    ReportAction::Omitted {
                        reason: Omission::InvalidValue,
                    },
                ) | (
                    2 | 3,
                    ReportAction::Omitted {
                        reason: Omission::InvalidIdentity,
                    },
                ) | (
                    4,
                    ReportAction::Omitted {
                        reason: Omission::DependentOmission,
                    },
                )
            )));
    }
}
#[test]
fn invalid_required_mode_never_becomes_instance_allocation_and_bad_leaves_have_explicit_defaults() {
    for mode in [None, Some(json!("Mono")), Some(json!({"Polyphonic":125}))] {
        let mut row = track(0);
        row.as_object_mut().unwrap().remove("mode");
        if let Some(mode) = mode {
            row["mode"] = mode;
        }
        let f = Fixture::new("1.1", &json!([row]).to_string(), instruments(), &[0]);
        assert!(matches!(
            f.convert(0),
            Err(ProjectTrackControlsError::InvalidMode)
        ));
        let mut duplicate = f.candidate.instruments.clone();
        duplicate.push(duplicate[0].clone());
        assert!(matches!(
            convert_project_track_controls(ProjectTrackControlsContext {
                owners: &f.owners,
                allocation: &f.allocation,
                authority: &f.authority,
                source_id: LegacyTrackKey::new(0),
                instruments: &duplicate,
                fields: SourceRecordFieldCount::new(100),
            }),
            Err(ProjectTrackControlsError::Context)
        ));
    }
    {
        let mut row = track(0);
        for key in ["color", "mute"] {
            row.as_object_mut().unwrap().remove(key);
        }
        assert!(serde_json::from_str::<synth_sequencer::SequencerTrack>(&row.to_string()).is_err());
        let mut f = Fixture::new("1.1", &json!([row]).to_string(), instruments(), &[0]);
        let converted = f.convert(0).unwrap();
        f.append(&converted);
        let native = f.native();
        let result = report(&f, converted, &native);
        for key in ["color", "mute"] {
            let path = format!("/song/tracks/0/{key}");
            let rows: Vec<_> = result
                .entries()
                .filter(|entry| entry.path().as_str() == path)
                .collect();
            assert_eq!(rows.len(), 1);
            assert!(matches!(
                rows[0].action(),
                ReportAction::Normalized {
                    reason: Normalization::NativeDefault,
                    ..
                }
            ));
        }
    }
    let mut row = track(0);
    row["name"] = json!(false);
    row["description"] = Value::Null;
    row["volume"] = json!("bad");
    row["pan"] = json!([]);
    row["mute"] = json!(125);
    row["color"] = json!({"r":256,"g":0,"b":0,"extra":125});
    row["unknown"] = json!("raw");
    let mut f = Fixture::new("1.1", &json!([row]).to_string(), instruments(), &[0]);
    let converted = f.convert(0).unwrap();
    assert_eq!(converted.values().metadata.name, "");
    assert_eq!(converted.values().mix.volume.as_normalized().as_f32(), 1.0);
    assert_eq!(converted.values().mix.pan.as_f32(), 0.0);
    assert!(!converted.values().mix.mute);
    f.append(&converted);
    let native = f.native();
    let report = report(&f, converted, &native);
    for path in [
        "/song/tracks/0/name",
        "/song/tracks/0/description",
        "/song/tracks/0/color",
        "/song/tracks/0/volume",
        "/song/tracks/0/pan",
        "/song/tracks/0/mute",
    ] {
        assert!(
            report.entries().any(|entry| entry.path().as_str() == path
                && matches!(
                    entry.action(),
                    ReportAction::Normalized {
                        reason: Normalization::NativeDefault,
                        ..
                    }
                )),
            "{path}"
        );
    }
    for path in ["/song/tracks/0/unknown", "/song/tracks/0/color/extra"] {
        assert!(
            report.entries().any(|entry| entry.path().as_str() == path
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                )),
            "{path}"
        );
    }
}
#[test]
fn foreign_batches_retained_roles_final_values_and_report_budget_fail_closed() {
    let mut f = Fixture::new("1.1", &json!([track(0)]).to_string(), instruments(), &[0]);
    let foreign = f.authority.begin();
    assert!(matches!(
        convert_project_track_controls(ProjectTrackControlsContext {
            owners: &f.owners,
            allocation: &foreign,
            authority: &f.authority,
            source_id: LegacyTrackKey::new(0),
            instruments: &f.candidate.instruments,
            fields: SourceRecordFieldCount::new(100)
        }),
        Err(ProjectTrackControlsError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let mut bad = f.candidate.instruments.clone();
    bad[0].channel.id = f.allocation.allocate().unwrap();
    assert!(matches!(
        convert_project_track_controls(ProjectTrackControlsContext {
            owners: &f.owners,
            allocation: &f.allocation,
            authority: &f.authority,
            source_id: LegacyTrackKey::new(0),
            instruments: &bad,
            fields: SourceRecordFieldCount::new(100)
        }),
        Err(ProjectTrackControlsError::Context)
    ));
    for case in 0..3 {
        let converted = f.convert(0).unwrap();
        f.candidate.tracks.clear();
        f.append(&converted);
        if case == 0 {
            let Track::Instrument(track) = &mut f.candidate.tracks[0] else {
                panic!("track")
            };
            track.metadata.name = "Changed".into();
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 1 {
            limits.entries = ReportEntries::new(1);
        }
        let capture = if case == 2 {
            Fixture::new("1.1", &json!([track(0)]).to_string(), instruments(), &[0]).capture
        } else {
            f.capture.clone()
        };
        let mut report = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(converted.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}

#[test]
fn omitted_instrument_resurrection_and_changed_retained_roles_poison_track_reporting() {
    for resurrect in [false, true] {
        let mut row = track(0);
        row["instrument"] = json!(8);
        let declarations =
            json!([{"id":0,"patch":{"modules":[],"connections":[]}},{"id":8,"patch":false}]);
        let mut f = Fixture::new("1.1", &json!([row]).to_string(), declarations, &[0]);
        let converted = f.convert(0).unwrap();
        assert!(converted.values().instrument.is_none());
        f.append(&converted);
        if resurrect {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = f
                .owners
                .resolve(
                    f.capture.primary(),
                    &f.allocation,
                    &f.authority,
                    ProjectOwnerKey::Instrument(LegacyInstrumentId::new(8)),
                )
                .unwrap()
            else {
                panic!("reserved omitted owner")
            };
            let metadata = f.candidate.instruments[0].patch.metadata.clone();
            f.candidate
                .instruments
                .push(shared::instrument(*owner, &metadata));
        } else {
            f.candidate.instruments[0].channel.id = f.allocation.allocate().unwrap();
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(matches!(
            converted.emit_report(&mut report),
            Err(ReportError::Destination)
        ));
        assert!(report.finish().is_err());
    }
}
