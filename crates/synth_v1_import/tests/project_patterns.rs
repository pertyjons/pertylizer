//! Reserved native pattern/note construction and final-candidate evidence.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
#[path = "support/project_note_limits.rs"]
mod note_limits;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::document::ProjectDocument;
use synth_v1_import::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::{
        LegacyLocalNoteKey, LegacyNoteCount, LegacyPatternKey, LegacyScopedNoteKey,
    },
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn pattern_limits(fields: SourceRecordFieldCount) -> ProjectPatternLimits {
    use synth_v1_import::authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount,
        saved_note_config::LegacyNoteConfigEntries,
    };
    ProjectPatternLimits {
        graphs: note_limits::limits(fields),
        automation: SourceAutomationLimits {
            fields,
            lanes: SourceAutomationLaneCount::new(100),
            lanes_per_pattern: SourceAutomationLaneCount::new(100),
            points: SourceAutomationPointCount::new(1000),
            points_per_lane: SourceAutomationPointCount::new(1000),
        },
        fields,
        racks: ProjectRackLimits {
            stages: LegacyRetiredStageCount::new(100),
            stages_per_pattern: LegacyRetiredStageCount::new(100),
            array_entries: LegacyNoteConfigEntries::new(100),
        },
    }
}
fn note(id: u64) -> Value {
    json!({"id":id,"start":0,"duration":null,"pitch":60,"velocity":0.5,"track":null,"legato":false,"glide":null,"expression":null,"ornament":null,"lane":0,"note_graph":null})
}
fn pattern(id: u32, notes: Value) -> Value {
    json!({"id":id,"name":"Pattern","description":"Intent","length":960,"notes":notes,"automation":[],"processors":[],"note_graph":null,"next_note_id":100})
}
fn input(patterns: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"patterns":patterns,"tracks":[],"return_busses":[{"id":7}]}})
}
fn setup(data: Value) -> Fixture {
    let mut f = Fixture::new(data, &[], &[7]);
    let (owners, allocation) = reserve_project_note_owners(
        f.owners,
        f.allocation,
        &f.authority,
        ProjectNoteOwnerLimits {
            fields: SourceRecordFieldCount::new(100),
            notes: LegacyNoteCount::new(100),
            notes_per_pattern: LegacyNoteCount::new(100),
        },
    )
    .unwrap();
    f.owners = owners;
    f.allocation = allocation;
    f
}
fn prepare(f: &mut Fixture) -> PreparedProjectPatterns {
    prepare_project_patterns(
        &f.owners,
        &mut f.allocation,
        &f.authority,
        pattern_limits(SourceRecordFieldCount::new(100)),
    )
    .unwrap()
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(2000),
        encoded_bytes: ReportBytes::new(5_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn install(f: &mut Fixture) -> ProjectPatternsTrace {
    let PreparedProjectPatterns {
        patterns,
        note_lanes,
        trace,
        note_graphs,
        graph_layouts,
        automation,
    } = prepare(f);
    assert!(automation.is_empty());
    f.candidate.patterns = patterns;
    f.candidate.editor.note_lanes = note_lanes;
    f.candidate.note_graphs.extend(note_graphs);
    f.candidate.editor.layouts.extend(graph_layouts);
    trace
}
fn emit(f: &Fixture, native: &ProjectDocument, trace: ProjectPatternsTrace) -> ConversionReport {
    assert_eq!(native.data().returns[0].id, f.bus(7));
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
fn positional(value: &Value, fields: &[&str]) -> Value {
    Value::Array(fields.iter().map(|key| value[*key].clone()).collect())
}
#[test]
fn both_versions_and_record_shapes_preserve_note_values_tie_order_and_hidden_zero_duration() {
    for version in ["1.0", "1.1"] {
        for sequence in [false, true] {
            let mut a = note(42);
            a["glide"] = json!({"from":{"Semitones":-7.5},"time":25.5,"interp":"Stepped"});
            a["expression"] = json!({"vibrato":{"depth":0.25,"rate":4.5,"delay":10.0,"shape":"Triangle"},"accent":1.5,"gate":0.75,"ghost":true,"probability":0.5});
            a["ornament"] = json!({});
            a["lane"] = json!(3);
            a["legato"] = json!(true);
            let mut b = note(2);
            b["pitch"] = json!(67);
            b["lane"] = json!(255);
            let mut c = note(7);
            c["start"] = json!(2000);
            c["duration"] = json!(0);
            if sequence {
                a["glide"] = positional(&a["glide"], &["from", "time", "interp"]);
                a["expression"]["vibrato"] = positional(
                    &a["expression"]["vibrato"],
                    &["depth", "rate", "delay", "shape"],
                );
                a["expression"] = positional(
                    &a["expression"],
                    &["vibrato", "accent", "gate", "ghost", "probability"],
                );
                for n in [&mut a, &mut b, &mut c] {
                    *n = positional(
                        n,
                        &[
                            "id",
                            "start",
                            "duration",
                            "pitch",
                            "velocity",
                            "track",
                            "legato",
                            "glide",
                            "expression",
                            "ornament",
                            "lane",
                            "note_graph",
                        ],
                    );
                }
            }
            let mut p = pattern(9, json!([a, b, c]));
            if sequence {
                p = positional(
                    &p,
                    &[
                        "id",
                        "name",
                        "description",
                        "length",
                        "notes",
                        "automation",
                        "processors",
                        "note_graph",
                        "next_note_id",
                    ],
                );
            }
            let actual: synth_sequencer::Pattern = serde_json::from_str(&p.to_string()).unwrap();
            let mut data = input(json!([p]));
            data["version"] = json!(version);
            let mut f = setup(data);
            let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
            let trace = install(&mut f);
            let native = f.native();
            let p = &native.data().patterns[0];
            assert_eq!(p.notes.len(), 3);
            assert_eq!(
                p.note_order,
                p.notes.iter().map(|n| n.id).collect::<Vec<_>>()
            );
            for (index, key) in [42, 2, 7].into_iter().enumerate() {
                let ProjectNoteOwnerResolution::Reserved { note, .. } = f
                    .owners
                    .note_owners()
                    .unwrap()
                    .resolve(
                        &f.owners,
                        &f.allocation,
                        &f.authority,
                        LegacyScopedNoteKey {
                            pattern: LegacyPatternKey::new(9),
                            note: LegacyLocalNoteKey::new(key),
                        },
                    )
                    .unwrap()
                else {
                    panic!("reserved");
                };
                assert_eq!(p.note_order[index], note);
            }
            let n = &p.notes[0];
            assert!(n.legato);
            assert_eq!(
                n.glide.as_ref().unwrap().time.as_milliseconds().as_f32(),
                25.5
            );
            assert_eq!(
                n.expression
                    .as_ref()
                    .unwrap()
                    .accent
                    .unwrap()
                    .as_gain()
                    .as_f32(),
                1.5
            );
            assert_eq!(
                n.ornament.as_ref().unwrap().count.as_u32(),
                u32::from(actual.notes()[0].ornament.unwrap().count)
            );
            assert_eq!(
                serde_json::to_value(n.ornament.as_ref().unwrap().dynamics).unwrap(),
                json!("flat")
            );
            assert_eq!(
                format!("{:?}", actual.notes()[0].ornament.unwrap().dynamics),
                "Flat"
            );
            assert_eq!(p.notes[2].start.as_u64(), 2000);
            assert_eq!(p.notes[2].duration.unwrap().as_u64(), 0);
            assert_eq!(
                native
                    .data()
                    .editor
                    .note_lanes
                    .iter()
                    .map(|x| x.lane.as_u8())
                    .collect::<Vec<_>>(),
                [3, 255, 0]
            );
            assert_eq!(
                f.allocation.candidate_snapshot(&f.authority).unwrap(),
                before
            );
            let report = emit(&f, &native, trace);
            assert!(
                report
                    .entries()
                    .any(|row| matches!(row.action(), ReportAction::Unqualified { .. }))
            );
        }
    }
}
#[test]
fn invalid_leaves_keep_valid_siblings_and_wider_native_requests_have_explicit_wire_repairs() {
    let mut n = note(0);
    n["pitch"] = json!(128);
    n["velocity"] = json!(2.0);
    n["duration"] = json!("bad");
    n["glide"] = json!({"from":{"Semitones":-5.0},"time":-1.0,"interp":"Stepped"});
    n["expression"] = json!({"vibrato":{"depth":0.4,"rate":-1.0,"delay":25,"shape":"Saw"},"accent":-1,"gate":99,"ghost":true,"probability":"bad"});
    n["ornament"] = json!({"count":300,"spacing":0,"dynamics":"Decrescendo","unknown":17});
    assert!(serde_json::from_str::<synth_sequencer::Note>(&n.to_string()).is_err());
    let mut f = setup(input(json!([pattern(1, json!([n]))])));
    let trace = install(&mut f);
    let native = f.native();
    let n = &native.data().patterns[0].notes[0];
    assert_eq!(n.pitch.as_u8(), 60);
    assert_eq!(n.velocity.as_unit().as_normalized().as_f32(), 1.0);
    assert!(n.duration.is_none());
    assert_eq!(
        n.glide.as_ref().unwrap().time.as_milliseconds().as_f32(),
        0.0
    );
    let e = n.expression.as_ref().unwrap();
    assert!(e.ghost);
    assert!(e.accent.is_none());
    assert!(e.probability.is_none());
    assert_eq!(e.gate.unwrap().as_normalized().as_f32(), 1.0);
    assert_eq!(
        e.vibrato.as_ref().unwrap().delay.as_milliseconds().as_f32(),
        25.0
    );
    assert_eq!(e.vibrato.as_ref().unwrap().rate.as_hertz().as_f32(), 0.0);
    assert_eq!(n.ornament.as_ref().unwrap().count.as_u32(), 300);
    assert_eq!(n.ornament.as_ref().unwrap().spacing.as_u64(), 0);
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str().ends_with("/ornament/count")
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceRepair,
                        ..
                    }
                ))
    );
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str().ends_with("/ornament/unknown")
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                ))
    );
}
#[test]
fn empty_expressions_and_overflowing_optional_structures_emit_only_existing_destinations() {
    let mut a = note(1);
    a["expression"] = json!({});
    let mut b = note(2);
    b["start"] = json!(u64::MAX);
    b["duration"] = json!(1);
    b["expression"] = json!({"probability":"bad"});
    b["glide"] = json!({"from":{"Unknown":2},"extra":17,"time":25,"interp":"Continuous"});
    b["ornament"] = json!({"count":3,"spacing":u64::MAX});
    let mut f = setup(input(json!([pattern(1, json!([a, b]))])));
    let trace = install(&mut f);
    let native = f.native();
    let ns = &native.data().patterns[0].notes;
    assert!(ns[0].expression.is_none());
    assert!(ns[1].expression.is_none());
    assert!(ns[1].glide.is_none());
    assert!(ns[1].ornament.is_none());
    assert!(ns[1].duration.is_none());
    assert_eq!(ns[1].start.as_u64(), u64::MAX);
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/patterns/0/notes/1/glide/extra"
        && matches!(
            row.action(),
            ReportAction::Omitted {
                reason: Omission::UnknownField
            }
        )));
    assert!(report.entries().any(|row|row.path().as_str()=="/song/patterns/0/notes/1/duration"&&matches!(row.action(),ReportAction::Normalized {policy,..} if policy.as_str()=="native_note_end_overflow_absence_v1")));
    assert_eq!(
        report
            .entries()
            .filter(|row| row.path().as_str() == "/song/patterns/0/notes/1/duration")
            .count(),
        1
    );
}
#[test]
fn colliding_and_invalid_owners_have_no_winner_while_unavailable_notes_get_an_explicit_empty_pool()
{
    let mut empty = pattern(3, json!([]));
    empty.as_object_mut().unwrap().remove("notes");
    let mut f = setup(input(
        json!([pattern(1,json!([note(1),note(1),note(2),{},false])),pattern(2,json!([note(1)])),pattern(2,json!([note(2)])),empty,{"id":4,"length":0,"notes":[note(1)]}]),
    ));
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().patterns.len(), 2);
    assert_eq!(native.data().patterns[0].notes.len(), 1);
    assert!(native.data().patterns[1].notes.is_empty());
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/patterns/3/notes"
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::NativeDefault,
                        ..
                    }
                ))
    );
}
#[test]
fn nested_record_limits_apply_before_parent_and_note_owner_filtering() {
    let huge = Value::Object((0..14).map(|i| (format!("field_{i}"), json!(i))).collect());
    let data = input(json!([{"id":"bad","notes":[{"id":1,"expression":{"vibrato":huge}}]}]));
    let mut f = setup(data);
    assert!(matches!(
        prepare_project_patterns(
            &f.owners,
            &mut f.allocation,
            &f.authority,
            pattern_limits(SourceRecordFieldCount::new(12))
        ),
        Err(ProjectPatternsError::Record(SourceRecordError::Limit))
    ));
    let prepared = prepare_project_patterns(
        &f.owners,
        &mut f.allocation,
        &f.authority,
        pattern_limits(SourceRecordFieldCount::new(14)),
    )
    .unwrap();
    assert!(prepared.patterns.is_empty());
}
#[test]
fn final_note_order_values_lanes_source_version_and_budget_changes_poison_reports() {
    for change in 0..6 {
        let data = input(json!([pattern(1, json!([note(1), note(2)]))]));
        let mut f = setup(data.clone());
        let trace = install(&mut f);
        match change {
            0 => f.candidate.patterns[0].note_order.reverse(),
            1 => f.candidate.patterns[0].notes[0].legato = true,
            2 => {
                f.candidate.editor.note_lanes[0].lane =
                    synth_project_v2::editor::VoiceLaneIndex::new(255)
            }
            _ => {}
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if change == 5 {
            limits.entries = ReportEntries::new(0);
        }
        let capture = if change == 3 {
            setup(data).capture
        } else {
            f.capture.clone()
        };
        let mut builder = if change == 4 {
            ReportBuilder::new_v2(capture.primary().clone(), &native, &catalogue, limits).unwrap()
        } else {
            ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap()
        };
        assert!(trace.emit_report(&mut builder).is_err(), "change {change}");
        assert!(builder.finish().is_err());
    }
}
#[test]
fn invalid_automation_lanes_are_omitted_without_fabricated_point_defaults() {
    let mut p = pattern(1, json!([note(1)]));
    p["automation"] = json!([false, {}]);
    let mut f = setup(input(json!([p])));
    let trace = install(&mut f);
    let native = f.native();
    assert!(native.data().patterns[0].automation.is_empty());
    let report = emit(&f, &native, trace);
    for index in 0..2 {
        let path = format!("/song/patterns/0/automation/{index}");
        assert!(report.entries().any(|row| row.path().as_str() == path
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidValue
                }
            )));
        assert!(!report.entries().any(|row| row.path().as_str().starts_with(&path) && matches!(row.action(), ReportAction::Normalized { policy, .. } if policy.as_str() == "v1_automation_native_empty_points_v1")));
    }
}

fn host_lane(param: &str) -> Value {
    json!({"target":{"Track":{"param":param}},"points":[[0,0.25,"Step"],[1920,0.75,{"Exponential":-128}]]})
}
#[test]
fn unique_host_automation_is_inline_relative_and_round_trips_with_final_field_reports() {
    use synth_project_v2::timeline::{MixParameter, RelativeTarget};
    for version in ["1.0", "1.1"] {
        let mut p = pattern(1, json!([]));
        p["automation"] = json!([
            host_lane("Volume"),
            host_lane("Pan"),
            host_lane("Mute"),
            host_lane("Pitch")
        ]);
        let mut data = input(json!([p]));
        data["version"] = json!(version);
        let mut f = setup(data);
        let trace = install(&mut f);
        let native = f.native();
        let lanes = &native.data().patterns[0].automation;
        assert_eq!(lanes.len(), 4);
        assert_eq!(
            lanes[0].target,
            RelativeTarget::ThisTrackPerformanceMix(MixParameter::Volume)
        );
        assert_eq!(lanes[3].target, RelativeTarget::ThisTrackPitch);
        assert!(lanes.iter().all(|lane| lane.points[1].at.as_u64() == 1920));
        let decoded: synth_project_v2::document::ProjectCandidate =
            serde_json::from_str(&serde_json::to_string(native.data()).unwrap()).unwrap();
        let decoded = decoded.validate(&f.assets).unwrap();
        assert_eq!(decoded.data().patterns, native.data().patterns);
        let report = emit(&f, &decoded, trace);
        assert!(report.entries().any(|row| row.path().as_str() == "/song/patterns/0/automation/0/points/1/2/Exponential" && matches!(row.action(), ReportAction::Normalized { reason: Normalization::NativeDefault, destination: ReportDestination::SnapshotField { field }, .. } if field.as_str() == "/patterns/0/automation/0/points/1/curve/exponential")));
    }
}
#[test]
fn duplicate_host_and_fixed_automation_leave_sealed_separate_plans_in_the_original_batch() {
    for version in ["1.0", "1.1"] {
        let mut p = pattern(1, json!([]));
        p["automation"] = json!([host_lane("Volume"),host_lane("Volume"),host_lane("Pan"),{"target":{"Global":"MasterVolume"},"points":[[0,0.5,"Linear"]]}]);
        let mut data = input(json!([p]));
        data["version"] = json!(version);
        let mut f = setup(data);
        let prepared = prepare(&mut f);
        assert_eq!(prepared.patterns[0].automation.len(), 1);
        assert_eq!(prepared.automation.lanes().len(), 3);
        assert!(prepared.automation.binds_allocation(&f.allocation));
        assert!(!prepared.automation.binds_allocation(&f.authority.begin()));
        assert!(std::sync::Arc::ptr_eq(
            prepared.automation.source(),
            f.owners.census().source()
        ));
        for plan in prepared.automation.lanes() {
            assert_eq!(plan.pattern(), prepared.patterns[0].id);
            assert_eq!(plan.length(), prepared.patterns[0].length);
            assert!(!plan.points().points().is_empty());
        }
        assert!(prepared.automation.lanes()[0].relative().is_some());
        assert!(prepared.automation.lanes()[2].relative().is_none());
        let ids = prepared
            .automation
            .lanes()
            .iter()
            .map(ExtractedProjectAutomationLane::id)
            .chain(prepared.patterns[0].automation.iter().map(|lane| lane.id))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), 4);
        f.candidate.patterns = prepared.patterns;
        f.candidate.editor.note_lanes = prepared.note_lanes;
        f.candidate.note_graphs.extend(prepared.note_graphs);
        f.candidate.editor.layouts.extend(prepared.graph_layouts);
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(prepared.trace.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}
#[test]
fn raw_automation_bounds_precede_invalid_pattern_filtering_and_native_allocations() {
    for mode in 0..4 {
        let mut p = pattern(1, json!([]));
        p["id"] = json!("bad");
        p["automation"] = json!([host_lane("Volume")]);
        let mut f = setup(input(json!([p])));
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        let mut limits = pattern_limits(SourceRecordFieldCount::new(100));
        match mode {
            0 => limits.automation.lanes = SourceAutomationLaneCount::new(0),
            1 => limits.automation.lanes_per_pattern = SourceAutomationLaneCount::new(0),
            2 => limits.automation.points = SourceAutomationPointCount::new(0),
            _ => limits.automation.points_per_lane = SourceAutomationPointCount::new(0),
        }
        assert!(matches!(
            prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, limits),
            Err(ProjectPatternsError::Automation(
                SourceAutomationError::Limit
            ))
        ));
        assert_eq!(
            before,
            f.allocation.candidate_snapshot(&f.authority).unwrap()
        );
    }
}
#[test]
fn inline_automation_final_value_target_and_late_budget_changes_poison_reports() {
    use synth_project_v2::{sampling::UnitValue, timeline::RelativeTarget};
    for mode in 0..3 {
        let mut p = pattern(1, json!([]));
        p["automation"] = json!([host_lane("Volume")]);
        let mut f = setup(input(json!([p])));
        let trace = install(&mut f);
        match mode {
            0 => f.candidate.patterns[0].automation[0].points[0].value = UnitValue::MAX,
            1 => f.candidate.patterns[0].automation[0].target = RelativeTarget::ThisTrackPitch,
            _ => {}
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if mode == 2 {
            limits.entries = ReportEntries::new(1);
        }
        let mut builder =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}

#[test]
fn host_target_shapes_unknown_fields_and_omitted_prefixes_keep_final_inline_coordinates() {
    for fixed in [false, true] {
        let mut p = pattern(1, json!([]));
        p["automation"] = json!([
            false,
            {"target":{"Track":{"track":null,"param":{"Volume":null},"extra/body":true}},"points":[[0,0.25,{"Step":null}]],"extra/lane":5},
            {"target":{"Track":[null,"Pan"]},"points":[]},
            {"target":{"Track":{"param":"bad"}},"points":[]},
            {"target":{"Unknown":{}},"points":[]},
            {"target":{"Track":{},"Global":"MasterVolume"},"points":[]}
        ]);
        if fixed {
            p["automation"]
                .as_array_mut()
                .unwrap()
                .push(json!({"target":{"Track":{"track":2,"param":"Pitch"}},"points":[]}));
        }
        let mut f = setup(input(json!([p])));
        let prepared = prepare(&mut f);
        assert_eq!(prepared.patterns[0].automation.len(), 2);
        assert_eq!(prepared.automation.lanes().len(), usize::from(fixed));
        if fixed {
            assert!(prepared.automation.lanes()[0].relative().is_none());
            continue;
        }
        f.candidate.patterns = prepared.patterns;
        f.candidate.editor.note_lanes = prepared.note_lanes;
        f.candidate.note_graphs.extend(prepared.note_graphs);
        f.candidate.editor.layouts.extend(prepared.graph_layouts);
        let native = f.native();
        let report = emit(&f, &native, prepared.trace);
        for (suffix, destination) in [
            ("", "/id"),
            ("/target", "/target"),
            ("/points", "/points"),
            ("/points/0/0", "/points/0/at"),
            ("/points/0/1", "/points/0/value"),
            ("/points/0/2", "/points/0/curve"),
        ] {
            let source = format!("/song/patterns/0/automation/1{suffix}");
            let destination = format!("/patterns/0/automation/0{destination}");
            assert!(report.entries().any(|row| row.path().as_str() == source
                && matches!(row.action(),
                ReportAction::Normalized {destination: ReportDestination::SnapshotField {field},..}
                | ReportAction::Exact {destination: ReportDestination::SnapshotField {field}}
                if field.as_str() == destination)));
        }
        for path in [
            "/song/patterns/0/automation/1/extra~1lane",
            "/song/patterns/0/automation/1/target/Track/extra~1body",
        ] {
            assert!(report.entries().any(|row| row.path().as_str() == path
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                )));
        }
        for (index, reason) in [
            (3, Omission::InvalidValue),
            (4, Omission::UnsupportedKind),
            (5, Omission::InvalidValue),
        ] {
            assert!(report.entries().any(|row| row.path().as_str() == format!("/song/patterns/0/automation/{index}") && matches!(row.action(),ReportAction::Omitted {reason: actual} if std::mem::discriminant(actual) == std::mem::discriminant(&reason))));
        }
        for capability in [
            "v1_automation_parameter_denormalization_not_qualified",
            "v1_automation_endpoint_hold_not_qualified",
        ] {
            assert!(report.entries().any(|row|matches!(row.action(), ReportAction::Unqualified {capability: actual,..} if actual.as_str() == capability)));
        }
    }
}

#[test]
fn actual_v1_float_underflow_and_saturating_overflow_precede_native_note_selection() {
    for request in [1e-50, 1e100, -1e100] {
        let mut n = note(1);
        n["velocity"] = json!(request);
        n["glide"] = json!({"from":{"Semitones":1e-50},"time":-1e-50,"interp":"Continuous"});
        n["expression"] = json!({"gate":request});
        // Qualify each actual source field separately: one rejected field must
        // not hide a sibling's feature-dependent decoder/constructor result.
        let source_velocity =
            serde_json::from_str::<synth_core::Velocity>(&n["velocity"].to_string());
        let source_gate = serde_json::from_str::<synth_core::NormalizedValue>(
            &n["expression"]["gate"].to_string(),
        );
        let source_time =
            serde_json::from_str::<synth_core::Milliseconds>(&n["glide"]["time"].to_string());
        let source_from = serde_json::from_str::<synth_core::Semitones>(
            &n["glide"]["from"]["Semitones"].to_string(),
        );
        let expected_velocity = source_velocity.map_or(100.0 / 127.0, |value| value.as_f32());
        let expected_gate = source_gate.ok().map(|value| value.as_f32());
        let mut f = setup(input(json!([pattern(1, json!([n]))])));
        let trace = install(&mut f);
        let native = f.native();
        let n = &native.data().patterns[0].notes[0];
        assert_eq!(
            n.velocity.as_unit().as_normalized().as_f32(),
            expected_velocity
        );
        assert_eq!(
            n.expression
                .as_ref()
                .and_then(|expression| expression.gate)
                .map(|gate| gate.as_normalized().as_f32()),
            expected_gate
        );
        let report = emit(&f, &native, trace);
        for (suffix, admitted) in [
            ("/glide/from/Semitones", source_from.is_ok()),
            ("/glide/time", source_time.is_ok()),
        ] {
            let expected = if admitted {
                Normalization::SourceNumeric
            } else {
                Normalization::NativeDefault
            };
            assert!(report.entries().any(|row|row.path().as_str().ends_with(suffix)&&matches!(row.action(),ReportAction::Normalized { reason,.. } if *reason==expected)));
        }
    }
}

#[test]
fn reviewed_defaults_and_each_numeric_step_have_distinct_policies_and_exact_transfers() {
    let mut exact = note(1);
    exact["glide"] = json!({"from":{"Pitch":60},"time":25.5,"interp":"Continuous"});
    exact["expression"] = json!({"accent":1.5,"gate":0.5});
    let mut zero = note(2);
    zero["velocity"] = json!(-0.0);
    zero["expression"] = json!({"gate":-0.0});
    let mut overflow = note(3);
    overflow["velocity"] = json!(1e100);
    let mut bad_glide = note(4);
    bad_glide["glide"] = json!({"from":{"Pitch":200},"time":25.5,"interp":"Continuous"});
    let mut tiny = note(7);
    tiny["velocity"] = json!(-1e-50);
    let mut object_missing = note(5);
    object_missing.as_object_mut().unwrap().remove("duration");
    assert!(serde_json::from_str::<synth_sequencer::Note>(&object_missing.to_string()).is_ok());
    assert!(serde_json::from_str::<synth_sequencer::Note>("[6,0]").is_err());
    let mut f = setup(input(json!([pattern(
        1,
        json!([
            exact,
            zero,
            overflow,
            bad_glide,
            object_missing,
            [6, 0],
            tiny
        ])
    )])));
    let trace = install(&mut f);
    let native = f.native();
    assert!(native.data().patterns[0].notes[3].glide.is_none());
    let report = emit(&f, &native, trace);
    for path in [
        "/song/patterns/0/notes/0/velocity",
        "/song/patterns/0/notes/0/glide/time",
        "/song/patterns/0/notes/0/expression/accent",
        "/song/patterns/0/notes/0/expression/gate",
    ] {
        let rows = report
            .entries()
            .filter(|row| row.path().as_str() == path)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        assert!(matches!(rows[0].action(), ReportAction::Exact { .. }));
    }
    for path in [
        "/song/patterns/0/notes/1/velocity",
        "/song/patterns/0/notes/1/expression/gate",
    ] {
        let rows = report
            .entries()
            .filter(|row| row.path().as_str() == path)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        assert!(
            matches!(rows[0].action(),ReportAction::Normalized { reason:Normalization::SourceType,policy,.. } if policy.as_str()=="native_zero_canonicalization_v1")
        );
    }
    let tiny_rows = report
        .entries()
        .filter(|row| row.path().as_str() == "/song/patterns/0/notes/6/velocity")
        .collect::<Vec<_>>();
    if serde_json::from_str::<synth_core::Velocity>("-1e-50").is_ok() {
        assert_eq!(tiny_rows.len(), 2);
        assert!(matches!(
            tiny_rows[0].action(),
            ReportAction::Normalized {
                reason: Normalization::SourceNumeric,
                ..
            }
        ));
        assert!(
            matches!(tiny_rows[1].action(),ReportAction::Normalized {reason:Normalization::SourceType,policy,..} if policy.as_str()=="native_zero_canonicalization_v1")
        );
    } else {
        assert_eq!(tiny_rows.len(), 1);
        assert!(matches!(
            tiny_rows[0].action(),
            ReportAction::Normalized {
                reason: Normalization::NativeDefault,
                ..
            }
        ));
    }
    let collection_policies = report
        .entries()
        .filter_map(|row| {
            if row.path().as_str() == "/song/patterns/0/notes" {
                if let ReportAction::Normalized { policy, .. } = row.action() {
                    Some(policy.as_str().to_owned())
                } else {
                    None
                }
            } else {
                None
            }
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(collection_policies.len(), 2);
    let overflow_source = serde_json::from_str::<synth_core::Velocity>("1e100");
    let rows = report
        .entries()
        .filter(|row| row.path().as_str() == "/song/patterns/0/notes/2/velocity")
        .collect::<Vec<_>>();
    if overflow_source.is_ok() {
        assert_eq!(rows.len(), 2);
        assert!(matches!(
            rows[0].action(),
            ReportAction::Normalized {
                reason: Normalization::SourceNumeric,
                ..
            }
        ));
        assert!(matches!(
            rows[1].action(),
            ReportAction::Normalized {
                reason: Normalization::SourceSetter,
                ..
            }
        ));
    } else {
        assert!(rows.iter().any(|row| matches!(
            row.action(),
            ReportAction::Normalized {
                reason: Normalization::NativeDefault,
                ..
            }
        )));
    }
    assert!(report.entries().any(
        |row| row.path().as_str() == "/song/patterns/0/notes/4/duration"
            && matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceDefault,
                    ..
                }
            )
    ));
    assert!(report.entries().any(|row|row.path().as_str()=="/song/patterns/0/notes/5"&&matches!(row.action(),ReportAction::Normalized { reason:Normalization::NativeAbsence,destination:ReportDestination::SnapshotField { field },.. } if field.as_str().ends_with("/duration"))));
    let policies = report
        .entries()
        .filter_map(|row| {
            if let ReportAction::Normalized {
                reason: Normalization::NativeDefault,
                policy,
                ..
            } = row.action()
            {
                Some(policy.as_str().to_owned())
            } else {
                None
            }
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert!(policies.contains("v1_import_note_pitch_native_default_v1"));
    assert!(policies.contains("v1_import_note_velocity_native_default_v1"));
}
