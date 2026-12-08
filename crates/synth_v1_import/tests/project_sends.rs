//! Complete-set send preparation uses source identities and unpublished owners.
#[path = "support/project_mixer_fixture.rs"]
mod mixer_fixture;
use mixer_fixture::{Fixture, metadata};
use serde_json::{Value, json};
use synth_project_v2::{document::Track, sampling::UnitValue};
use synth_v1_import::{
    authoring::copy::legacy_modules::library::instruments::mixer::{
        LegacyReturnKey, LegacySendCount, LegacyTrackKey,
    },
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn input(tracks: Value, returns: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":tracks,"patterns":[],"return_busses":returns}})
}
fn track(id: u16, sends: Value) -> Value {
    json!({"id":id,"name":"Track","description":"","instrument":0,"volume":1.0,"pan":0.0,"mute":false,"solo":false,"color":{"r":1,"g":2,"b":3},"mode":"Polyphonic","sends":sends})
}
fn bus(id: u16, sends: Value) -> Value {
    json!({"id":id,"name":"Return","volume":1.0,"pan":0.0,"sends":sends})
}
impl Fixture {
    fn limits() -> ProjectSendLimits {
        ProjectSendLimits {
            fields: SourceRecordFieldCount::new(100),
            sends: LegacySendCount::new(100),
        }
    }
    fn prepare(
        &self,
        limits: ProjectSendLimits,
    ) -> Result<ConvertedProjectSends, ProjectSendError> {
        prepare_project_sends(ProjectSendContext {
            owners: &self.owners,
            allocation: &self.allocation,
            authority: &self.authority,
            tracks: &self.candidate.tracks,
            returns: &self.candidate.returns,
            limits,
        })
    }
    fn apply(&mut self, sends: &ConvertedProjectSends) {
        sends
            .apply_to(&mut self.candidate.tracks, &mut self.candidate.returns)
            .unwrap();
    }
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(5_000),
        encoded_bytes: ReportBytes::new(2_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn report(f: &Fixture, sends: ConvertedProjectSends) -> ConversionReport {
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    sends.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    report
}
fn assert_optional_flag_defaults(report: &ConversionReport, positional: bool) {
    let track = if positional {
        "/song/5/0/10/0"
    } else {
        "/song/tracks/0/sends/0"
    };
    let bus = if positional {
        "/song/15/1/8/0"
    } else {
        "/song/return_busses/1/sends/0"
    };
    for (source, destination) in [
        (
            if positional {
                track.to_owned()
            } else {
                format!("{track}/pre_fader")
            },
            "/tracks/0/instrument/sends/0/pre_fader",
        ),
        (
            if positional {
                track.to_owned()
            } else {
                format!("{track}/enabled")
            },
            "/tracks/0/instrument/sends/0/enabled",
        ),
        (
            if positional {
                bus.to_owned()
            } else {
                format!("{bus}/enabled")
            },
            "/returns/1/sends/0/enabled",
        ),
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==source
            && matches!(entry.action(),ReportAction::Normalized {reason:Normalization::SourceDefault,destination:ReportDestination::SnapshotField {field},..} if field.as_str()==destination)));
    }
}
#[test]
fn object_and_positional_sends_match_real_v1_defaults_clamps_and_zero_target_identity() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            for full in [false, true] {
                let track_send = match (positional, full) {
                    (true, true) => json!([0, 1.5, true, false]),
                    (true, false) => json!([0, 1.5]),
                    (false, true) => {
                        json!({"target":0,"level":1.5,"pre_fader":true,"enabled":false})
                    }
                    (false, false) => json!({"target":0,"level":1.5}),
                };
                let return_send = match (positional, full) {
                    (true, true) => json!([2, -1.0, false]),
                    (true, false) => json!([2, -1.0]),
                    (false, true) => json!({"target":2,"level":-1.0,"enabled":false}),
                    (false, false) => json!({"target":2,"level":-1.0}),
                };
                let source_track: synth_sequencer::TrackSend =
                    serde_json::from_str(&track_send.to_string()).unwrap();
                let source_return: synth_sequencer::ReturnSend =
                    serde_json::from_str(&return_send.to_string()).unwrap();
                let mut data = input(
                    json!([track(5, json!([track_send]))]),
                    json!([bus(2, json!([])), bus(0, json!([return_send]))]),
                );
                data["version"] = json!(version);
                if positional {
                    data["song"] = json!(["Song","","",[],0,[[5,"Track","",0,1.0,0.0,false,false,[1,2,3],"Polyphonic",[track_send]]],0,[],[],0,[],[],120,{"numerator":4,"denominator":4},4,[[2,"Return",1.0,0.0,false,false,[1,2,3],"",[]],[0,"Return",1.0,0.0,false,false,[1,2,3],"",[return_send]]]]);
                }
                let mut f = Fixture::new(data, &[5], &[2, 0]);
                let sends = f.prepare(Fixture::limits()).unwrap();
                f.apply(&sends);
                let Track::Instrument(track) = &f.candidate.tracks[0] else {
                    panic!("track")
                };
                assert_eq!(track.sends[0].target, f.bus(0));
                assert_eq!(
                    track.sends[0].level.as_normalized().as_f32(),
                    source_track.level.as_f32()
                );
                assert_eq!(track.sends[0].pre_fader, source_track.pre_fader);
                assert_eq!(track.sends[0].enabled, source_track.enabled);
                let return_bus = f
                    .candidate
                    .returns
                    .iter()
                    .find(|bus| bus.id == f.bus(0))
                    .unwrap();
                assert_eq!(return_bus.sends[0].target, f.bus(2));
                assert_eq!(
                    return_bus.sends[0].level.as_normalized().as_f32(),
                    source_return.level.as_f32()
                );
                assert_eq!(return_bus.sends[0].enabled, source_return.enabled);
                let report = report(&f, sends);
                let path = if positional {
                    "/song/5/0/10/0/1"
                } else {
                    "/song/tracks/0/sends/0/level"
                };
                assert!(report.entries().any(|entry| entry.path().as_str() == path
                    && matches!(
                        entry.action(),
                        ReportAction::Normalized {
                            reason: Normalization::SourceType,
                            ..
                        }
                    )));
                if !full {
                    assert_optional_flag_defaults(&report, positional);
                }
                if positional {
                    assert!(!report.export_json().contains("/song/5/0/sends"));
                    if !full {
                        assert!(!report.export_json().contains("/song/5/0/10/0/3"));
                    }
                }
            }
        }
    }
}
#[test]
fn all_duplicate_targets_are_omitted_before_level_validation_and_valid_siblings_keep_source_order()
{
    let sends = json!([{"target":0,"level":0.5},{"target":7,"level":0.25},{"target":0,"level":"bad"},{"target":1,"level":0.75},{"target":9,"level":0.5},{"target":42,"level":0.5},{"target":3,"level":0.5},false,{"level":0.5},{"target":null,"level":0.5},{"target":"bad","level":0.5},{"target":65536,"level":0.5}]);
    let data = input(
        json!([track(5, sends)]),
        json!([bus(0,json!([])),bus(1,json!([])),bus(7,json!([])),bus(9,json!([])),bus(3,json!([])),{"id":3}]),
    );
    let mut f = Fixture::new(data, &[5], &[0, 1, 7]);
    let sends = f.prepare(Fixture::limits()).unwrap();
    f.apply(&sends);
    let Track::Instrument(track) = &f.candidate.tracks[0] else {
        panic!("track")
    };
    assert_eq!(
        track
            .sends
            .iter()
            .map(|send| send.target)
            .collect::<Vec<_>>(),
        [f.bus(7), f.bus(1)]
    );
    let report = report(&f, sends);
    for index in [0, 2] {
        let prefix = format!("/song/tracks/0/sends/{index}/");
        assert!(
            !report
                .entries()
                .any(|entry| entry.path().as_str().starts_with(&prefix))
        );
    }
    for (source, destination) in [
        (
            "/song/tracks/0/sends/1/level",
            "/tracks/0/instrument/sends/0/level",
        ),
        (
            "/song/tracks/0/sends/3/level",
            "/tracks/0/instrument/sends/1/level",
        ),
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==source
            && matches!(entry.action(),ReportAction::Exact {destination:ReportDestination::SnapshotField {field}} if field.as_str()==destination)));
    }
    for (index, reason) in [
        (0, Omission::InvalidIdentity),
        (2, Omission::InvalidIdentity),
        (4, Omission::DependentOmission),
        (5, Omission::InvalidIdentity),
        (6, Omission::InvalidIdentity),
        (7, Omission::InvalidTopology),
        (8, Omission::InvalidValue),
        (9, Omission::InvalidValue),
        (10, Omission::InvalidValue),
        (11, Omission::InvalidValue),
    ] {
        let path = format!("/song/tracks/0/sends/{index}");
        assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Omitted {reason:actual} if std::mem::discriminant(actual)==std::mem::discriminant(&reason))));
    }
}
#[test]
fn active_return_cycles_survive_native_validation_with_diagnostics_and_inactive_cycles_stay_inactive()
 {
    let data = input(
        json!([]),
        json!([
            bus(0, json!([{"target":1,"level":1.0}])),
            bus(1, json!([{"target":0,"level":1.0}])),
            bus(2, json!([{"target":2,"level":1.0,"enabled":false}]))
        ]),
    );
    let mut f = Fixture::new(data, &[], &[0, 1, 2]);
    let sends = f.prepare(Fixture::limits()).unwrap();
    f.apply(&sends);
    assert!(f.candidate.returns.iter().all(|bus| bus.sends.len() == 1));
    let report = report(&f, sends);
    for id in [0, 1, 2] {
        let owner = ReportOwner::entity(f.bus(id));
        let expected = if id == 2 {
            "v1_return_send_execution_unqualified"
        } else {
            "v1_return_send_cycle_execution_unqualified"
        };
        assert!(report.entries().any(|entry|matches!(entry.action(),ReportAction::Unqualified {owner:actual,capability} if *actual==owner && capability.as_str()==expected)));
    }
}
#[test]
fn absent_empty_and_malformed_lists_and_bad_flags_have_explicit_field_dispositions() {
    let mut missing = track(5, json!([]));
    missing.as_object_mut().unwrap().remove("sends");
    let data = input(
        json!([
            missing,
            track(2, json!([])),
            track(9, Value::Null),
            track(
                7,
                json!([{"target":0,"level":"bad","enabled":null,"pre_fader":125,"extra":"reported"}])
            )
        ]),
        json!([bus(0, json!([]))]),
    );
    let mut f = Fixture::new(data, &[5, 2, 9, 7], &[0]);
    let sends = f.prepare(Fixture::limits()).unwrap();
    f.apply(&sends);
    let report = report(&f, sends);
    for (path, reason) in [
        ("/song/tracks/0/sends", Normalization::SourceDefault),
        ("/song/tracks/2/sends", Normalization::NativeDefault),
        ("/song/tracks/3/sends/0/level", Normalization::NativeDefault),
        (
            "/song/tracks/3/sends/0/enabled",
            Normalization::NativeDefault,
        ),
        (
            "/song/tracks/3/sends/0/pre_fader",
            Normalization::NativeDefault,
        ),
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Normalized {reason:actual,..} if *actual==reason)),"{path}");
    }
    assert!(
        report
            .entries()
            .any(|entry| entry.path().as_str() == "/song/tracks/1/sends"
                && matches!(entry.action(), ReportAction::Exact { .. }))
    );
    assert!(report.entries().any(
        |entry| entry.path().as_str() == "/song/tracks/3/sends/0/extra"
            && matches!(
                entry.action(),
                ReportAction::Omitted {
                    reason: Omission::UnknownField
                }
            )
    ));
}
#[test]
fn raw_limits_fresh_batches_and_apply_preflight_refuse_before_any_send_mutation() {
    let data = input(
        json!([track(5, json!([false, false]))]),
        json!([bus(0, json!([]))]),
    );
    let mut f = Fixture::new(data, &[5], &[0]);
    let mut limits = Fixture::limits();
    limits.sends = LegacySendCount::new(1);
    assert!(matches!(f.prepare(limits), Err(ProjectSendError::Limit)));
    let mut duplicate = f.candidate.tracks.clone();
    duplicate.push(duplicate[0].clone());
    assert!(matches!(
        prepare_project_sends(ProjectSendContext {
            owners: &f.owners,
            allocation: &f.allocation,
            authority: &f.authority,
            tracks: &duplicate,
            returns: &f.candidate.returns,
            limits: Fixture::limits(),
        }),
        Err(ProjectSendError::Context)
    ));
    let foreign = f.authority.begin();
    assert!(matches!(
        prepare_project_sends(ProjectSendContext {
            owners: &f.owners,
            allocation: &foreign,
            authority: &f.authority,
            tracks: &[],
            returns: &[],
            limits: Fixture::limits()
        }),
        Err(ProjectSendError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let sends = f.prepare(Fixture::limits()).unwrap();
    f.candidate.returns[0].effects.id = f.allocation.allocate().unwrap();
    let before = f.candidate.clone();
    assert!(matches!(
        sends.apply_to(&mut f.candidate.tracks, &mut f.candidate.returns),
        Err(ProjectSendError::Context)
    ));
    assert_eq!(f.candidate, before);
    let mut wide = json!({"target":0,"level":0.5});
    for index in 0..11 {
        wide.as_object_mut()
            .unwrap()
            .insert(format!("extra{index}"), json!(true));
    }
    let f = Fixture::new(
        input(
            json!([track(5, json!([{"target":0,"level":0.5},wide]))]),
            json!([bus(0, json!([]))]),
        ),
        &[5],
        &[0],
    );
    let mut limits = Fixture::limits();
    limits.fields = SourceRecordFieldCount::new(12);
    assert!(matches!(
        f.prepare(limits),
        Err(ProjectSendError::Record(SourceRecordError::Limit))
    ));
}
#[test]
fn final_value_roles_retained_set_and_budget_changes_poison_send_reporting() {
    for case in 0..5 {
        let data = input(
            json!([track(
                5,
                json!([{"target":0,"level":0.5},{"target":9,"level":0.5}])
            )]),
            json!([bus(0, json!([])), bus(9, json!([]))]),
        );
        let mut f = Fixture::new(data.clone(), &[5], &[0]);
        let sends = f.prepare(Fixture::limits()).unwrap();
        f.apply(&sends);
        if case == 0 {
            let Track::Instrument(track) = &mut f.candidate.tracks[0] else {
                panic!("track")
            };
            track.sends[0].enabled = false;
        }
        if case == 1 {
            f.candidate.returns[0].effects.id = f.allocation.allocate().unwrap();
        }
        if case == 2 {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(owner)) = f
                .owners
                .resolve(
                    f.capture.primary(),
                    &f.allocation,
                    &f.authority,
                    ProjectOwnerKey::ReturnBus(LegacyReturnKey::new(9)),
                )
                .unwrap()
            else {
                panic!("bus")
            };
            let mut bus = f.candidate.returns[0].clone();
            bus.id = owner.bus();
            bus.effects.id = owner.effects();
            f.candidate.returns.push(bus);
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 3 {
            limits.entries = ReportEntries::new(0);
        }
        let capture = if case == 4 {
            Fixture::new(data, &[5], &[0]).capture
        } else {
            f.capture.clone()
        };
        let mut report = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(sends.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}

#[test]
fn authored_send_lists_beyond_v1_runtime_capacity_are_kept_without_truncation() {
    let sends: Vec<_> = (0..20).map(|id| json!({"target":id,"level":0.5})).collect();
    let returns: Vec<_> = (0..20).map(|id| bus(id, json!([]))).collect();
    let ids: Vec<_> = (0..20).collect();
    let mut f = Fixture::new(
        input(json!([track(5, json!(sends))]), json!(returns)),
        &[5],
        &ids,
    );
    let mut limits = Fixture::limits();
    limits.sends = LegacySendCount::new(19);
    assert!(matches!(f.prepare(limits), Err(ProjectSendError::Limit)));
    limits.sends = LegacySendCount::new(20);
    let sends = f.prepare(limits).unwrap();
    f.apply(&sends);
    let Track::Instrument(track) = &f.candidate.tracks[0] else {
        panic!("track")
    };
    assert_eq!(track.sends.len(), 20);
    let report = report(&f, sends);
    assert!(report.entries().any(|entry|matches!(entry.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_track_send_channel_resolution_unqualified")));
}

fn assert_level_rows(
    f: &Fixture,
    sends: ConvertedProjectSends,
    expected: &[(Normalization, &str)],
) {
    let report = report(f, sends);
    let rows: Vec<_> = report
        .entries()
        .filter(|entry| entry.path().as_str() == "/song/tracks/0/sends/0/level")
        .map(|entry| match entry.action() {
            ReportAction::Normalized { reason, policy, .. } => {
                (*reason, policy.as_str().to_owned())
            }
            _ => panic!("unexpected non-normalized level row"),
        })
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(reason, policy)| (*reason, (*policy).to_owned()))
        .collect();
    assert_eq!(rows, expected);
}
#[test]
fn level_normalizations_are_exact_per_path_for_rounding_clamps_native_zero_and_invalid_values() {
    use Normalization::{NativeDefault, SourceNumeric, SourceType};
    let policy = "v1_project_send_binding_v1";
    for (level, expected) in [
        (
            json!(-0.0),
            vec![(SourceType, "native_zero_canonicalization_v1")],
        ),
        (json!(0.1), vec![(SourceNumeric, policy)]),
        (
            json!(1e38),
            vec![(SourceNumeric, policy), (SourceType, policy)],
        ),
        (json!(-2.0), vec![(SourceType, policy)]),
        (json!(2.0), vec![(SourceType, policy)]),
        (json!("bad"), vec![(NativeDefault, policy)]),
        (json!(true), vec![(NativeDefault, policy)]),
        (json!({"sample_id":1}), vec![(NativeDefault, policy)]),
    ] {
        let row = json!({"target":0,"level":level});
        let source = serde_json::from_str::<synth_sequencer::TrackSend>(&row.to_string());
        let mut f = Fixture::new(
            input(json!([track(5, json!([row]))]), json!([bus(0, json!([]))])),
            &[5],
            &[0],
        );
        let sends = f.prepare(Fixture::limits()).unwrap();
        f.apply(&sends);
        let Track::Instrument(track) = &f.candidate.tracks[0] else {
            panic!("track")
        };
        match source {
            Ok(source) => assert_eq!(
                track.sends[0].level.as_normalized().as_f32(),
                source.level.as_f32()
            ),
            Err(_) => {
                assert_eq!(expected[0].0, NativeDefault);
                assert_eq!(track.sends[0].level, UnitValue::MIN);
            }
        }
        assert_level_rows(&f, sends, &expected);
    }
    assert!(
        serde_json::from_str::<synth_sequencer::TrackSend>(r#"{"target":0,"level":1e9999}"#)
            .is_err()
    );
    let data = input(
        json!([track(5, json!([{"target":0,"level":"EXTREME_NUMBER"}]))]),
        json!([bus(0, json!([]))]),
    );
    let text = data.to_string().replace("\"EXTREME_NUMBER\"", "1e9999");
    let mut f = Fixture::from_text(&text, &[5], &[0]);
    let sends = f.prepare(Fixture::limits()).unwrap();
    f.apply(&sends);
    let Track::Instrument(track) = &f.candidate.tracks[0] else {
        panic!("track")
    };
    assert_eq!(track.sends[0].level, UnitValue::MIN);
    assert_level_rows(&f, sends, &[(NativeDefault, policy)]);
}

#[test]
fn derived_automation_tracks_can_precede_or_follow_send_preparation_without_becoming_send_owners() {
    use synth_project_v2::document::AutomationTrack;
    for before in [false, true] {
        let data = input(
            json!([
                track(5, json!([{"target":0,"level":0.5}])),
                track(9, json!([]))
            ]),
            json!([bus(0, json!([]))]),
        );
        let mut f = Fixture::new(data, &[5], &[0]);
        let automation = Track::Automation(AutomationTrack {
            id: f.allocation.allocate().unwrap(),
            metadata: metadata(),
            enabled: true,
            target: None,
            automation: Vec::new(),
        });
        if before {
            f.candidate.tracks.insert(0, automation.clone());
        }
        let sends = f.prepare(Fixture::limits()).unwrap();
        if !before {
            f.candidate.tracks.insert(0, automation);
        }
        let automation = f.candidate.tracks[0].clone();
        f.apply(&sends);
        assert_eq!(f.candidate.tracks[0], automation);
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut builder =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        sends.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        report.verify_candidate(&native).unwrap();
        assert!(report.entries().any(|entry|entry.path().as_str()=="/song/tracks/0/sends/0/level"
            && matches!(entry.action(),ReportAction::Exact {destination:ReportDestination::SnapshotField {field}} if field.as_str()=="/tracks/1/instrument/sends/0/level")));
        let guard = f.prepare(Fixture::limits()).unwrap();
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id)) = f
            .owners
            .resolve(
                f.capture.primary(),
                &f.allocation,
                &f.authority,
                ProjectOwnerKey::Track(LegacyTrackKey::new(9)),
            )
            .unwrap()
        else {
            panic!("source track")
        };
        let Track::Automation(automation) = &mut f.candidate.tracks[0] else {
            panic!("automation")
        };
        automation.id = *id;
        assert!(matches!(
            f.prepare(Fixture::limits()),
            Err(ProjectSendError::Context)
        ));
        let before = f.candidate.clone();
        assert!(matches!(
            guard.apply_to(&mut f.candidate.tracks, &mut f.candidate.returns),
            Err(ProjectSendError::Context)
        ));
        assert_eq!(f.candidate, before);
        let native = f.native();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(matches!(
            guard.emit_report(&mut report),
            Err(ReportError::Destination)
        ));
        assert!(report.finish().is_err());
    }
}
