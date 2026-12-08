//! Return scalar evidence is separate from insert/send/project construction.
#[path = "support/project_mixer_fixture.rs"]
mod mixer_fixture;
use mixer_fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::document::ProjectDocument;
use synth_v1_import::{
    authoring::copy::legacy_modules::library::instruments::mixer::LegacyReturnKey,
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn input(returns: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":[],"patterns":[],"return_busses":returns}})
}
fn bus(id: u16) -> Value {
    json!({"id":id,"name":"Bus","volume":0.75,"pan":-0.25,"mute":true,"solo":true,"color":{"r":12,"g":34,"b":56},"description":"Intent","sends":[]})
}
fn convert(
    f: &Fixture,
    id: u16,
) -> Result<ConvertedProjectReturnControls, ProjectReturnControlsError> {
    convert_project_return_controls(ProjectReturnControlsContext {
        owners: &f.owners,
        allocation: &f.allocation,
        authority: &f.authority,
        source_id: LegacyReturnKey::new(id),
        fields: SourceRecordFieldCount::new(100),
    })
}
fn apply(f: &mut Fixture, converted: &ConvertedProjectReturnControls) {
    converted
        .apply_to(
            f.candidate
                .returns
                .iter_mut()
                .find(|bus| bus.id == converted.owner().bus())
                .unwrap(),
        )
        .unwrap();
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn finish_report(
    f: &Fixture,
    converted: ConvertedProjectReturnControls,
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
fn return_controls_match_real_v1_objects_and_sequences_in_both_versions() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let row = if positional {
                json!([
                    7,
                    "Bus",
                    0.75,
                    -0.25,
                    true,
                    true,
                    [12, 34, 56],
                    "Intent",
                    []
                ])
            } else {
                bus(7)
            };
            let source: synth_sequencer::ReturnBus =
                serde_json::from_str(&row.to_string()).unwrap();
            let mut data = input(json!([row]));
            data["version"] = json!(version);
            let mut f = Fixture::new(data, &[], &[7]);
            let converted = convert(&f, 7).unwrap();
            assert_eq!(converted.values().metadata.name, source.name);
            assert_eq!(converted.values().metadata.description, source.description);
            assert_eq!(
                converted.values().metadata.color.as_rgba(),
                [source.color.r, source.color.g, source.color.b, 255]
            );
            assert_eq!(
                converted
                    .values()
                    .mix
                    .volume
                    .as_normalized()
                    .as_f32()
                    .to_bits(),
                source.volume.as_f32().to_bits()
            );
            assert_eq!(
                converted.values().mix.pan.as_f32().to_bits(),
                source.pan.as_f32().to_bits()
            );
            assert_eq!(converted.values().mix.mute, source.mute);
            apply(&mut f, &converted);
            let native = f.native();
            let report = finish_report(&f, converted, &native);
            let source = if positional {
                "/song/return_busses/0/2"
            } else {
                "/song/return_busses/0/volume"
            };
            assert!(report.entries().any(|entry|entry.path().as_str()==source && matches!(entry.action(),ReportAction::Exact {destination:ReportDestination::SnapshotField {field}} if field.as_str()=="/returns/0/mix/volume") && entry.native_json()==Some("0.75")));
            let solo = if positional {
                "/song/return_busses/0/5"
            } else {
                "/song/return_busses/0/solo"
            };
            assert!(report.entries().any(|entry| entry.path().as_str() == solo
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored
                    }
                )));
        }
    }
}
#[test]
fn optional_return_color_mute_and_description_are_source_defaults_while_required_leaves_are_native_defaults()
 {
    let row = json!({"id":0,"name":"Bus","volume":1.0,"pan":0.0});
    let source: synth_sequencer::ReturnBus = serde_json::from_str(&row.to_string()).unwrap();
    let mut f = Fixture::new(input(json!([row])), &[], &[0]);
    let converted = convert(&f, 0).unwrap();
    assert_eq!(
        converted.values().metadata.color.as_rgba(),
        [source.color.r, source.color.g, source.color.b, 255]
    );
    assert_eq!(converted.values().mix.mute, source.mute);
    apply(&mut f, &converted);
    let native = f.native();
    let report = finish_report(&f, converted, &native);
    for key in ["color", "mute", "description"] {
        let path = format!("/song/return_busses/0/{key}");
        assert!(report.entries().any(|entry| entry.path().as_str() == path
            && matches!(
                entry.action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceDefault,
                    ..
                }
            )));
    }
    for key in ["name", "volume", "pan"] {
        let mut row = bus(0);
        row.as_object_mut().unwrap().remove(key);
        assert!(serde_json::from_str::<synth_sequencer::ReturnBus>(&row.to_string()).is_err());
        let mut f = Fixture::new(input(json!([row])), &[], &[0]);
        let converted = convert(&f, 0).unwrap();
        apply(&mut f, &converted);
        let native = f.native();
        let report = finish_report(&f, converted, &native);
        let path = format!("/song/return_busses/0/{key}");
        assert!(report.entries().any(|entry| entry.path().as_str() == path
            && matches!(
                entry.action(),
                ReportAction::Normalized {
                    reason: Normalization::NativeDefault,
                    ..
                }
            )));
    }
}
#[test]
fn return_scalar_goldens_pin_clamps_rounding_native_zero_and_rejected_exponents_per_path() {
    use Normalization::{NativeDefault, SourceNumeric, SourceType};
    let policy = "v1_project_return_controls_v1";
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
        ("1e9999", "-1e9999", vec![(NativeDefault, policy)]),
    ] {
        let row = format!(r#"{{"id":0,"name":"Bus","volume":{volume},"pan":{pan}}}"#);
        let source = serde_json::from_str::<synth_sequencer::ReturnBus>(&row);
        let text = format!(
            r#"{{"file_type":"project","version":"1.1","instruments":[],"song":{{"tracks":[],"patterns":[],"return_busses":[{row}]}}}}"#
        );
        let mut f = Fixture::from_text(&text, &[], &[0]);
        let converted = convert(&f, 0).unwrap();
        match source {
            Ok(source) => {
                assert_eq!(
                    converted.values().mix.volume.as_normalized().as_f32(),
                    source.volume.as_f32()
                );
                assert_eq!(converted.values().mix.pan.as_f32(), source.pan.as_f32());
            }
            Err(_) => {
                assert_eq!(expected[0].0, NativeDefault);
                assert_eq!(converted.values().mix.volume.as_normalized().as_f32(), 1.0);
                assert_eq!(converted.values().mix.pan.as_f32(), 0.0);
            }
        }
        apply(&mut f, &converted);
        let native = f.native();
        let report = finish_report(&f, converted, &native);
        for key in ["volume", "pan"] {
            let path = format!("/song/return_busses/0/{key}");
            let rows: Vec<_> = report
                .entries()
                .filter(|entry| entry.path().as_str() == path)
                .map(|entry| match entry.action() {
                    ReportAction::Normalized { reason, policy, .. } => {
                        (*reason, policy.as_str().to_owned())
                    }
                    _ => panic!("non-normalized scalar"),
                })
                .collect();
            let expected: Vec<_> = expected
                .iter()
                .map(|(reason, policy)| (*reason, (*policy).to_owned()))
                .collect();
            assert_eq!(rows, expected, "{path}");
        }
    }
}
#[test]
fn return_reordering_and_apply_guards_preserve_stable_owners_and_unowned_sends() {
    let mut second = bus(2);
    second["volume"] = json!(0.25);
    let mut f = Fixture::new(input(json!([bus(7), second])), &[], &[7, 2]);
    let a = convert(&f, 7).unwrap();
    let b = convert(&f, 2).unwrap();
    let target = f.bus(2);
    f.candidate.returns[0]
        .sends
        .push(synth_project_v2::document::ReturnSend {
            target,
            level: synth_project_v2::sampling::UnitValue::MAX,
            enabled: true,
        });
    let routes = f.candidate.returns[0].sends.clone();
    apply(&mut f, &a);
    apply(&mut f, &b);
    assert_eq!(f.candidate.returns[0].sends, routes);
    let before = f.candidate.returns[1].clone();
    assert!(matches!(
        a.apply_to(&mut f.candidate.returns[1]),
        Err(ProjectReturnControlsError::Context)
    ));
    assert_eq!(f.candidate.returns[1], before);
    let mut wrong = f.candidate.returns[0].clone();
    wrong.effects.id = f.allocation.allocate().unwrap();
    let before = wrong.clone();
    assert!(matches!(
        a.apply_to(&mut wrong),
        Err(ProjectReturnControlsError::Context)
    ));
    assert_eq!(wrong, before);
    f.candidate.returns.reverse();
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    a.emit_report(&mut builder).unwrap();
    b.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    for (source, destination, value) in [
        (
            "/song/return_busses/0/volume",
            "/returns/1/mix/volume",
            "0.75",
        ),
        (
            "/song/return_busses/1/volume",
            "/returns/0/mix/volume",
            "0.25",
        ),
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==source && matches!(entry.action(),ReportAction::Exact {destination:ReportDestination::SnapshotField {field}} if field.as_str()==destination) && entry.native_json()==Some(value)));
    }
}
#[test]
fn return_controls_reject_ambiguous_owners_foreign_batches_and_trusted_field_overflow() {
    let f = Fixture::new(input(json!([bus(0), bus(0)])), &[], &[]);
    assert!(matches!(
        convert(&f, 0),
        Err(ProjectReturnControlsError::Context)
    ));
    let f = Fixture::new(input(json!([bus(0)])), &[], &[0]);
    let foreign = f.authority.begin();
    assert!(matches!(
        convert_project_return_controls(ProjectReturnControlsContext {
            owners: &f.owners,
            allocation: &foreign,
            authority: &f.authority,
            source_id: LegacyReturnKey::new(0),
            fields: SourceRecordFieldCount::new(100)
        }),
        Err(ProjectReturnControlsError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    assert!(matches!(
        convert_project_return_controls(ProjectReturnControlsContext {
            owners: &f.owners,
            allocation: &f.allocation,
            authority: &f.authority,
            source_id: LegacyReturnKey::new(0),
            fields: SourceRecordFieldCount::new(1)
        }),
        Err(ProjectReturnControlsError::Record(SourceRecordError::Limit))
    ));
}
#[test]
fn return_final_value_role_source_and_budget_failures_poison_completion_and_unknown_fields_are_reported()
 {
    for case in 0..5 {
        let mut row = bus(0);
        row["extra"] = json!("kept in report");
        row["color"]["extra"] = json!(125);
        let data = input(json!([row]));
        let mut f = Fixture::new(data.clone(), &[], &[0]);
        let converted = convert(&f, 0).unwrap();
        apply(&mut f, &converted);
        if case == 0 {
            f.candidate.returns[0].metadata.name = "Changed".into();
        }
        if case == 1 {
            f.candidate.returns[0].effects.id = f.allocation.allocate().unwrap();
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 2 {
            limits.entries = ReportEntries::new(1);
        }
        let capture = if case == 3 {
            Fixture::new(data, &[], &[0]).capture
        } else {
            f.capture.clone()
        };
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        if case < 4 {
            assert!(converted.emit_report(&mut builder).is_err());
            assert!(builder.finish().is_err());
        } else {
            converted.emit_report(&mut builder).unwrap();
            let report = builder.finish().unwrap();
            for path in [
                "/song/return_busses/0/extra",
                "/song/return_busses/0/color/extra",
            ] {
                assert!(report.entries().any(|entry| entry.path().as_str() == path
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::UnknownField
                        }
                    )));
            }
        }
    }
}

#[test]
fn short_positional_return_defaults_and_explicit_invalid_optional_fields_have_distinct_evidence() {
    let row = json!([0, "Bus", 1.0, 0.0]);
    let source: synth_sequencer::ReturnBus = serde_json::from_str(&row.to_string()).unwrap();
    let mut f = Fixture::new(input(json!([row])), &[], &[0]);
    let converted = convert(&f, 0).unwrap();
    assert_eq!(converted.values().metadata.description, source.description);
    assert_eq!(converted.values().mix.mute, source.mute);
    apply(&mut f, &converted);
    let native = f.native();
    let result = finish_report(&f, converted, &native);
    // Missing positional fields are anchored to their existing record, not
    // nonexistent sequence indices; their destinations distinguish the defaults.
    for destination in [
        "/returns/0/mix/mute",
        "/returns/0/metadata/color",
        "/returns/0/metadata/description",
    ] {
        assert!(result.entries().any(|entry| entry.path().as_str() == "/song/return_busses/0" && matches!(entry.action(), ReportAction::Normalized {reason: Normalization::SourceDefault, destination: ReportDestination::SnapshotField {field}, ..} if field.as_str() == destination)));
    }
    for (key, invalid) in [
        ("mute", json!(null)),
        ("color", json!({"r": 256, "g": 0, "b": 0})),
        ("description", json!(false)),
    ] {
        let mut row = bus(0);
        row[key] = invalid;
        assert!(serde_json::from_str::<synth_sequencer::ReturnBus>(&row.to_string()).is_err());
        let mut f = Fixture::new(input(json!([row])), &[], &[0]);
        let converted = convert(&f, 0).unwrap();
        apply(&mut f, &converted);
        let native = f.native();
        let result = finish_report(&f, converted, &native);
        let path = format!("/song/return_busses/0/{key}");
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
