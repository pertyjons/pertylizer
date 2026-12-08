//! Original-batch arrangement joins and final mixed-array report coordinates.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
#[path = "support/project_note_limits.rs"]
mod note_limits;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::{
    document::{AutomationTrack, ProjectDocument, Track},
    identity::{PersistentId, PlacementId},
    patterns::ClipLength,
    timeline::{AutomationClip, AutomationPlacement, LoopMode, Placement},
};
use synth_v1_import::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount,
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
fn occurrence(start: u64) -> Value {
    json!({"pattern_id":9,"track_id":4,"start":start,"transpose":-1.5,"gain":2.5,"length_override":0,"loop_mode":"repeat"})
}
fn pattern(id: u32) -> Value {
    json!({"id":id,"name":format!("Pattern {id}"),"length":960,"notes":[],"automation":[]})
}
fn input(rows: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"patterns":[pattern(1),pattern(9)],"tracks":[{"id":1},{"id":4}],"return_busses":[{"id":7}],"arrangement":rows}})
}
fn setup(data: Value, tracks: &[u16]) -> Fixture {
    let mut f = Fixture::new(data, tracks, &[7]);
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
    let prepared = prepare_project_patterns(
        &f.owners,
        &mut f.allocation,
        &f.authority,
        pattern_limits(SourceRecordFieldCount::new(100)),
    )
    .unwrap();
    f.candidate.patterns = prepared.patterns;
    f.candidate.editor.note_lanes = prepared.note_lanes;
    f.candidate.note_graphs.extend(prepared.note_graphs);
    f.candidate.editor.layouts.extend(prepared.graph_layouts);
    f
}
fn limits() -> ProjectArrangementLimits {
    ProjectArrangementLimits {fields:SourceRecordFieldCount::new(100),placements:synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyArrangementCount::new(100)}
}
fn install(mut f: Fixture) -> (Fixture, ProjectArrangementTrace) {
    let prepared = prepare_project_arrangement(
        ProjectArrangementContext {
            owners: &f.owners,
            authority: &f.authority,
            patterns: &f.candidate.patterns,
            tracks: &f.candidate.tracks,
            limits: limits(),
        },
        f.allocation,
    )
    .unwrap();
    f.allocation = prepared.allocation;
    f.candidate.placements = prepared.placements;
    (f, prepared.trace)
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
fn emit(f: &Fixture, native: &ProjectDocument, trace: ProjectArrangementTrace) -> ConversionReport {
    assert_eq!(native.data().returns[0].id, f.bus(7));
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
fn add_automation(f: &mut Fixture, id: Option<PlacementId>) {
    let clip = f.allocation.allocate().unwrap();
    let track = f.allocation.allocate().unwrap();
    let id = id.unwrap_or_else(|| f.allocation.allocate().unwrap());
    f.candidate.automation_clips.push(AutomationClip {
        id: clip,
        name: "Derived".into(),
        description: String::new(),
        length: ClipLength::try_from(960).unwrap(),
        node_slots: Vec::new(),
        lanes: Vec::new(),
    });
    f.candidate.tracks.push(Track::Automation(AutomationTrack {
        id: track,
        metadata: fixture::metadata(),
        enabled: true,
        target: None,
        automation: Vec::new(),
    }));
    f.candidate.placements.insert(
        0,
        Placement::Automation(AutomationPlacement {
            id,
            clip,
            track,
            start: synth_project_v2::automation::SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Repeat,
            node_bindings: Vec::new(),
        }),
    );
}
#[test]
fn both_versions_and_record_shapes_keep_second_endpoints_order_multiplicity_and_zero_windows() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let mut rows = vec![occurrence(960), occurrence(0), occurrence(960)];
            if positional {
                for row in &mut rows {
                    *row = json!([
                        row["pattern_id"],
                        row["track_id"],
                        row["start"],
                        row["transpose"],
                        row["gain"],
                        row["length_override"],
                        row["loop_mode"]
                    ]);
                }
            }
            for row in &rows {
                let actual: synth_sequencer::PatternPlacement =
                    serde_json::from_str(&row.to_string()).unwrap();
                assert_eq!(actual.gain.as_f32(), 2.5);
            }
            let mut data = input(json!(rows));
            data["version"] = json!(version);
            let f = setup(data, &[1, 4]);
            let before = f
                .allocation
                .candidate_snapshot(&f.authority)
                .unwrap()
                .high_water()
                .as_u64();
            let (f, trace) = install(f);
            let native = f.native();
            let rows = native
                .data()
                .placements
                .iter()
                .map(|p| match p {
                    Placement::Pattern(p) => p,
                    _ => panic!("pattern"),
                })
                .collect::<Vec<_>>();
            assert_eq!(
                rows.iter().map(|p| p.start.as_u64()).collect::<Vec<_>>(),
                [960, 0, 960]
            );
            assert_eq!(
                rows.iter()
                    .map(|p| p.id)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                3
            );
            for p in rows {
                assert_eq!(p.pattern, native.data().patterns[1].id);
                assert_eq!(p.track, native.data().tracks[1].id());
                assert_eq!(p.length_override.unwrap().as_u64(), 0);
                assert_eq!(p.gain.as_gain().as_f32(), 2.5);
                assert_eq!(p.transpose.as_semitones().as_f32(), -1.5);
            }
            assert_eq!(
                f.allocation
                    .candidate_snapshot(&f.authority)
                    .unwrap()
                    .high_water()
                    .as_u64(),
                before + 3
            );
            let _report = emit(&f, &native, trace);
        }
    }
}
#[test]
fn ambiguous_missing_omitted_and_invalid_endpoints_never_choose_a_replacement() {
    let mut data = input(
        json!([occurrence(0),{"pattern_id":5,"track_id":1}, {"pattern_id":8,"track_id":1}, {"pattern_id":1,"track_id":4}, {"pattern_id":1,"track_id":1},false,{"pattern_id":"bad","track_id":1},{"pattern_id":1,"track_id":8},{"pattern_id":1,"track_id":6}]),
    );
    data["song"]["patterns"] =
        json!([pattern(1),pattern(9),pattern(9),{"id":5,"length":0,"notes":[]}]);
    data["song"]["tracks"]
        .as_array_mut()
        .unwrap()
        .extend([json!({"id":6}), json!({"id":6})]);
    let (f, trace) = install(setup(data, &[1]));
    let native = f.native();
    assert_eq!(native.data().placements.len(), 1);
    let report = emit(&f, &native, trace);
    assert_eq!(
        report
            .entries()
            .filter(|row| matches!(row.action(), ReportAction::Omitted { .. }))
            .count(),
        8
    );
    for (index, reason) in [
        (0, "invalid_identity"),
        (1, "dependent_omission"),
        (2, "invalid_identity"),
        (3, "dependent_omission"),
        (5, "invalid_topology"),
        (6, "invalid_identity"),
        (7, "invalid_identity"),
        (8, "invalid_identity"),
    ] {
        let path = format!("/song/arrangement/{index}");
        assert!(report.entries().any(|row|row.path().as_str()==path&&matches!(row.action(),ReportAction::Omitted { reason:actual } if serde_json::to_value(actual).unwrap()==json!(reason))),"{path}: {reason}");
    }
}
#[test]
fn source_defaults_invalid_leaves_and_numeric_steps_preserve_representable_values() {
    let short = json!([9, 4, 0, 0.5, 1.5]);
    assert!(serde_json::from_str::<synth_sequencer::PatternPlacement>(&short.to_string()).is_ok());
    let mut bad = occurrence(0);
    bad["start"] = json!(-1);
    bad["transpose"] = json!("bad");
    bad["gain"] = json!(-1);
    bad["length_override"] = json!("bad");
    bad["loop_mode"] = json!("bad");
    let mut zero = occurrence(0);
    zero["gain"] = json!(-0.0);
    zero["length_override"] = Value::Null;
    let mut wide = occurrence(0);
    wide["length_override"] = json!(u64::MAX);
    let (f, trace) = install(setup(input(json!([short, bad, zero, wide])), &[1, 4]));
    let native = f.native();
    let rows = native
        .data()
        .placements
        .iter()
        .map(|p| match p {
            Placement::Pattern(p) => p,
            _ => panic!("pattern"),
        })
        .collect::<Vec<_>>();
    assert!(rows[0].length_override.is_none());
    assert_eq!(rows[1].start.as_u64(), 0);
    assert_eq!(rows[1].gain.as_gain().as_f32(), 1.0);
    assert_eq!(rows[1].transpose.as_semitones().as_f32(), 0.0);
    assert!(rows[1].length_override.is_none());
    assert_eq!(rows[3].length_override.unwrap().as_u64(), u64::MAX);
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/arrangement/0/4"
                && matches!(row.action(), ReportAction::Exact { .. }))
    );
    assert!(report.entries().any(|row|row.path().as_str()=="/song/arrangement/2/gain"&&matches!(row.action(),ReportAction::Normalized {policy,..} if policy.as_str()=="native_zero_canonicalization_v1")));
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/arrangement/3/length_override"
        && matches!(
            row.action(),
            ReportAction::Normalized {
                reason: Normalization::SourceRepair,
                ..
            }
        )));
}
#[test]
fn overflowing_ends_are_omitted_but_an_explicit_zero_window_at_maximum_start_survives() {
    let mut bad = occurrence(u64::MAX);
    bad["length_override"] = Value::Null;
    let zero = occurrence(u64::MAX);
    let mut bad_override = occurrence(1);
    bad_override["length_override"] = json!(u64::MAX);
    let f = setup(input(json!([bad, zero, bad_override])), &[1, 4]);
    let before = f
        .allocation
        .candidate_snapshot(&f.authority)
        .unwrap()
        .high_water()
        .as_u64();
    let (f, trace) = install(f);
    let native = f.native();
    assert_eq!(native.data().placements.len(), 1);
    assert_eq!(
        f.allocation
            .candidate_snapshot(&f.authority)
            .unwrap()
            .high_water()
            .as_u64(),
        before + 1
    );
    let report = emit(&f, &native, trace);
    assert_eq!(
        report
            .entries()
            .filter(|row| matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            ))
            .count(),
        2
    );
}
#[test]
fn derived_automation_prefixes_use_final_field_coordinates_and_honest_empty_projection_origins() {
    let (mut f, trace) = install(setup(input(json!([occurrence(960)])), &[1, 4]));
    add_automation(&mut f, None);
    let native = f.native();
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row|row.path().as_str()=="/song/arrangement/0/start"&&matches!(row.action(),ReportAction::Exact {destination:ReportDestination::SnapshotField {field}} if field.as_str()=="/placements/1/pattern/start")));
    for source in [Some(json!([])), None, Some(Value::Null)] {
        for derived in [false, true] {
            let mut data = input(json!([]));
            data["song"].as_object_mut().unwrap().remove("arrangement");
            if let Some(value) = &source {
                data["song"]["arrangement"] = value.clone();
            }
            let (mut f, trace) = install(setup(data, &[1, 4]));
            if derived {
                add_automation(&mut f, None);
            }
            let native = f.native();
            let report = emit(&f, &native, trace);
            let rows = report.entries().collect::<Vec<_>>();
            assert_eq!(rows.len(), 1);
            let expected = match (&source, derived) {
                (Some(value), false) if value.is_array() => None,
                (Some(value), true) if value.is_array() => Some(Normalization::SourceType),
                (_, true) => Some(Normalization::SourceRepair),
                _ => Some(Normalization::NativeDefault),
            };
            match expected {
                None => assert!(matches!(rows[0].action(), ReportAction::Exact { .. })),
                Some(expected) => assert!(
                    matches!(rows[0].action(),ReportAction::Normalized {reason,..} if *reason==expected)
                ),
            }
        }
    }
}
#[test]
fn raw_count_record_limits_and_foreign_or_stale_batches_fail_before_endpoint_filtering() {
    for fields in [false, true] {
        let mut row = occurrence(0);
        row["pattern_id"] = json!(999);
        if fields {
            row["extra_1"] = json!(1);
            row["extra_2"] = json!(2);
        }
        let f = setup(input(json!([row])), &[1, 4]);
        let mut bounded = limits();
        if fields {
            bounded.fields = SourceRecordFieldCount::new(7);
        } else {
            bounded.placements=synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyArrangementCount::new(0);
        }
        let result = prepare_project_arrangement(
            ProjectArrangementContext {
                owners: &f.owners,
                authority: &f.authority,
                patterns: &f.candidate.patterns,
                tracks: &f.candidate.tracks,
                limits: bounded,
            },
            f.allocation,
        );
        assert!(matches!(
            result,
            Err(ProjectArrangementError::Limit
                | ProjectArrangementError::Record(SourceRecordError::Limit))
        ));
    }
    let f = setup(input(json!([])), &[1, 4]);
    let sibling = f.authority.begin();
    assert!(matches!(
        prepare_project_arrangement(
            ProjectArrangementContext {
                owners: &f.owners,
                authority: &f.authority,
                patterns: &f.candidate.patterns,
                tracks: &f.candidate.tracks,
                limits: limits()
            },
            sibling
        ),
        Err(ProjectArrangementError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let mut f = setup(input(json!([])), &[1, 4]);
    f.authority.begin().commit(&mut f.authority).unwrap();
    assert!(matches!(
        prepare_project_arrangement(
            ProjectArrangementContext {
                owners: &f.owners,
                authority: &f.authority,
                patterns: &f.candidate.patterns,
                tracks: &f.candidate.tracks,
                limits: limits()
            },
            f.allocation
        ),
        Err(ProjectArrangementError::Reservation(_))
    ));
}
#[test]
fn final_values_order_endpoints_source_version_and_budget_changes_poison_completion() {
    for change in 0..10 {
        let data = input(json!([occurrence(0), occurrence(960)]));
        let (mut f, trace) = install(setup(data.clone(), &[1, 4]));
        match change {
            0 => f.candidate.placements.reverse(),
            1 => {
                if let Placement::Pattern(p) = &mut f.candidate.placements[0] {
                    p.start = synth_project_v2::automation::SongTick::new(1);
                }
            }
            2 => {
                if let Placement::Pattern(p) = &mut f.candidate.placements[0] {
                    p.pattern = f.candidate.patterns[0].id;
                }
            }
            3 => {
                if let Placement::Pattern(p) = &mut f.candidate.placements[0] {
                    p.track = f.candidate.tracks[0].id();
                }
            }
            4 => f.candidate.patterns[1].length = ClipLength::try_from(1920).unwrap(),
            5 => {
                let mut extra = f.candidate.placements[0].clone();
                if let Placement::Pattern(p) = &mut extra {
                    p.id = f.allocation.allocate().unwrap();
                }
                f.candidate.placements.push(extra);
            }
            _ => {}
        }
        let native = f.native();
        let native = if change == 9 {
            let mut candidate = native.data().clone();
            let mut allocation = serde_json::to_value(&candidate.allocation).unwrap();
            allocation["namespace"] = serde_json::to_value(
                synth_project_v2::identity::ProjectNamespace::from_bytes([99; 16]),
            )
            .unwrap();
            candidate.allocation = serde_json::from_value(allocation).unwrap();
            candidate.validate(&f.assets).unwrap()
        } else {
            native
        };
        let catalogue = Catalogue::builtin().unwrap();
        let capture = if change == 6 {
            setup(data, &[1, 4]).capture
        } else {
            f.capture.clone()
        };
        let mut bounded = budget();
        if change == 8 {
            bounded.entries = ReportEntries::new(0);
        }
        let mut report = if change == 7 {
            ReportBuilder::new_v2(capture.primary().clone(), &native, &catalogue, bounded).unwrap()
        } else {
            ReportBuilder::new_v4(capture, &native, &catalogue, bounded).unwrap()
        };
        assert!(trace.emit_report(&mut report).is_err(), "change {change}");
        assert!(report.finish().is_err());
    }
}

#[test]
fn omitted_source_ordinals_cannot_be_retyped_as_derived_placement_ids_or_track_roles() {
    use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyPatternKey;
    let mut data = input(json!([occurrence(0)]));
    data["song"]["patterns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":5,"length":0,"notes":[]}));
    let f = setup(data, &[1, 4]);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(omitted)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::Pattern(LegacyPatternKey::new(5)),
        )
        .unwrap()
    else {
        panic!("reserved");
    };
    let reused = PlacementId::try_from(omitted.ordinal().as_u64()).unwrap();
    let (mut f, trace) = install(f);
    add_automation(&mut f, Some(reused));
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(trace.emit_report(&mut report).is_err());
    assert!(report.finish().is_err());
    let mut f = setup(input(json!([occurrence(0)])), &[1, 4]);
    let id = f.candidate.tracks[0].id();
    f.candidate.tracks[0] = Track::Automation(AutomationTrack {
        id,
        metadata: fixture::metadata(),
        enabled: true,
        target: None,
        automation: Vec::new(),
    });
    assert!(matches!(
        prepare_project_arrangement(
            ProjectArrangementContext {
                owners: &f.owners,
                authority: &f.authority,
                patterns: &f.candidate.patterns,
                tracks: &f.candidate.tracks,
                limits: limits()
            },
            f.allocation
        ),
        Err(ProjectArrangementError::Context)
    ));
}

#[test]
fn referenced_pattern_slots_refuse_unjoined_bindings_but_unplaced_slots_remain_authored() {
    for referenced in [false, true] {
        let mut f = setup(
            input(if referenced {
                json!([occurrence(0)])
            } else {
                json!([])
            }),
            &[1, 4],
        );
        let pattern = f.candidate.patterns[1].id;
        let slot = f.allocation.allocate().unwrap();
        f.candidate.patterns[1]
            .node_slots
            .push(synth_project_v2::timeline::NodeBindingSlot {
                id: slot,
                name: "Pending binding".into(),
            });
        let result = prepare_project_arrangement(
            ProjectArrangementContext {
                owners: &f.owners,
                authority: &f.authority,
                patterns: &f.candidate.patterns,
                tracks: &f.candidate.tracks,
                limits: limits(),
            },
            f.allocation,
        );
        if referenced {
            assert!(
                matches!(result,Err(ProjectArrangementError::BindingsPending(id)) if id==pattern)
            );
        } else {
            assert!(result.unwrap().placements.is_empty());
        }
    }
}

#[test]
fn actual_v1_unit_modes_preserve_component_report_parent_only_behavior() {
    for (mode, expected) in [("clip", LoopMode::Clip), ("repeat", LoopMode::Repeat)] {
        for positional in [false, true] {
            let row = if positional {
                json!([9, 4, 0, -1.5, 2.5, 0, {mode: null}])
            } else {
                let mut row = occurrence(0);
                row["loop_mode"] = json!({mode: null});
                row
            };
            let legacy: synth_sequencer::PatternPlacement =
                serde_json::from_value(row.clone()).unwrap();
            assert_eq!(serde_json::to_value(legacy.loop_mode).unwrap(), json!(mode));
            let (f, trace) = install(setup(input(json!([row])), &[1, 4]));
            let native = f.native();
            let Placement::Pattern(placement) = &native.data().placements[0] else {
                panic!("expected pattern placement");
            };
            assert_eq!(placement.loop_mode, expected);
            let report = emit(&f, &native, trace);
            let parent = if positional {
                "/song/arrangement/0/6"
            } else {
                "/song/arrangement/0/loop_mode"
            };
            assert!(report.entries().any(|row| row.path().as_str() == parent
                && matches!(row.action(), ReportAction::Exact { .. })));
            let child = format!("{parent}/{mode}");
            assert!(!report.entries().any(|row| row.path().as_str() == child));
        }
        for rejected in [
            json!({mode: 1}),
            json!({"future": null}),
            json!({"clip": null, "repeat": null}),
        ] {
            assert!(
                serde_json::from_value::<synth_sequencer::PlacementLoopMode>(rejected).is_err()
            );
        }
    }
}
