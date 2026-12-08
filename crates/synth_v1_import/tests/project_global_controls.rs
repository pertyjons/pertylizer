//! Authored root gain/glide with explicit V1 setter and source-default evidence.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_core::{Gain, Seconds};
use synth_project_v2::{
    document::ProjectDocument,
    values::{GlideTime, LinearGain},
};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn input(global: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":[],"patterns":[],"return_busses":[{"id":7}]},"global":global})
}
fn convert(f: &Fixture) -> ConvertedProjectGlobalControls {
    convert_project_global_controls(
        f.capture.primary().clone(),
        f.candidate.master.id,
        SourceRecordFieldCount::new(100),
    )
    .unwrap()
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(2_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn emit(
    f: &Fixture,
    native: &ProjectDocument,
    converted: ConvertedProjectGlobalControls,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
#[test]
fn global_objects_and_sequences_preserve_seconds_and_gain_in_both_versions_without_touching_other_owners()
 {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let global = if positional {
                json!([0.75, 2, 1.25, [], []])
            } else {
                json!({"master_volume":0.75,"octave_offset":2,"glide_time":1.25})
            };
            let mut data = input(global);
            data["version"] = json!(version);
            let mut f = Fixture::new(data, &[], &[7]);
            let before = f.candidate.returns.clone();
            assert_eq!(before[0].id, f.bus(7));
            let converted = convert(&f);
            assert_eq!(converted.values().master_volume.as_gain().as_f32(), 0.75);
            assert_eq!(converted.values().default_glide.as_seconds().as_f32(), 1.25);
            converted.apply_to(&mut f.candidate).unwrap();
            assert_eq!(f.candidate.returns, before);
            let native = f.native();
            let report = emit(&f, &native, converted);
            for (key, index, destination, value) in [
                ("master_volume", 0, "/master/volume", "0.75"),
                ("glide_time", 2, "/default_glide", "1.25"),
            ] {
                let source = if positional {
                    format!("/global/{index}")
                } else {
                    format!("/global/{key}")
                };
                assert!(report.entries().any(|entry|entry.path().as_str()==source && matches!(entry.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()==destination) && entry.native_json()==Some(value)));
            }
            let octave = if positional {
                "/global/1"
            } else {
                "/global/octave_offset"
            };
            assert!(report.entries().any(|entry| entry.path().as_str() == octave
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
fn missing_optional_globals_and_invalid_present_values_have_distinct_defaults_and_unknown_fields_are_retained()
 {
    for case in 0..5 {
        let mut data = input(json!({}));
        match case {
            0 => {
                data.as_object_mut().unwrap().remove("global");
            }
            1 => (),
            2 => data["global"] = Value::Null,
            3 => {
                data["global"] = json!({"master_volume":false,"glide_time":"bad","octave_offset":null,"extra":true})
            }
            _ => data["global"] = json!([]),
        }
        let mut f = Fixture::new(data, &[], &[]);
        let converted = convert(&f);
        assert_eq!(converted.values().master_volume.as_gain().as_f32(), 0.8);
        assert_eq!(converted.values().default_glide.as_seconds().as_f32(), 0.0);
        converted.apply_to(&mut f.candidate).unwrap();
        let native = f.native();
        let report = emit(&f, &native, converted);
        for (key, destination) in [
            ("master_volume", "/master/volume"),
            ("glide_time", "/default_glide"),
        ] {
            let path = if [0, 2, 4].contains(&case) {
                "/global".into()
            } else {
                format!("/global/{key}")
            };
            assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Normalized{destination:ReportDestination::SnapshotField{field},reason,..} if field.as_str()==destination && if [0,1,4].contains(&case){matches!(reason,Normalization::SourceDefault)}else{matches!(reason,Normalization::NativeDefault)})));
        }
        if case == 3 {
            for (path, expected) in [
                ("/global/extra", Omission::UnknownField),
                ("/global/octave_offset", Omission::InvalidValue),
            ] {
                assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Omitted{reason} if std::mem::discriminant(reason)==std::mem::discriminant(&expected))));
            }
        }
    }
}
#[test]
fn authored_values_survive_runtime_ceilings_and_numeric_setter_zero_and_invalid_policies_are_pinned_per_path()
 {
    use Normalization::{NativeDefault, SourceNumeric, SourceSetter, SourceType};
    for (volume, glide, expected, policy) in [
        ("3.0", "10.0", vec![], "v1_project_global_controls_v1"),
        (
            "-2.0",
            "-3.0",
            vec![SourceSetter],
            "v1_project_global_controls_v1",
        ),
        (
            "-0.0",
            "-0.0",
            vec![SourceType],
            "native_zero_canonicalization_v1",
        ),
        (
            "1e-9999",
            "1e-9999",
            vec![SourceNumeric],
            "v1_project_global_controls_v1",
        ),
        (
            "0.10000000000000001",
            "0.10000000000000001",
            vec![SourceNumeric],
            "v1_project_global_controls_v1",
        ),
        (
            "1e9999",
            "1e9999",
            vec![NativeDefault],
            "v1_project_global_controls_v1",
        ),
    ] {
        let text = format!(
            r#"{{"file_type":"project","version":"1.1","instruments":[],"song":{{"tracks":[],"patterns":[],"return_busses":[]}},"global":{{"master_volume":{volume},"glide_time":{glide}}}}}"#
        );
        let mut f = Fixture::from_text(&text, &[], &[]);
        let converted = convert(&f);
        match (
            serde_json::from_str::<Gain>(volume),
            serde_json::from_str::<Seconds>(glide),
        ) {
            (Ok(volume), Ok(glide)) => {
                assert_eq!(
                    converted.values().master_volume.as_gain().as_f32(),
                    volume.as_f32().max(0.0)
                );
                assert_eq!(
                    converted.values().default_glide.as_seconds().as_f32(),
                    glide.as_f32().max(0.0)
                );
            }
            _ => {
                assert_eq!(converted.values().master_volume.as_gain().as_f32(), 0.8);
                assert_eq!(converted.values().default_glide.as_seconds().as_f32(), 0.0);
            }
        }
        converted.apply_to(&mut f.candidate).unwrap();
        let native = f.native();
        let report = emit(&f, &native, converted);
        for key in ["master_volume", "glide_time"] {
            let path = format!("/global/{key}");
            let rows: Vec<_> = report
                .entries()
                .filter(|entry| {
                    entry.path().as_str() == path
                        && !matches!(entry.action(), ReportAction::Unqualified { .. })
                })
                .collect();
            if expected.is_empty() {
                assert_eq!(rows.len(), 1);
                assert!(matches!(rows[0].action(), ReportAction::Exact { .. }));
                assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Unqualified{capability,..} if capability.as_str()==if key=="master_volume"{"v1_master_volume_setter_ceiling_not_applied"}else{"v1_global_glide_setter_ceiling_not_applied"})));
            } else {
                let actual: Vec<_> = rows
                    .iter()
                    .map(|entry| match entry.action() {
                        ReportAction::Normalized {
                            reason,
                            policy: actual,
                            ..
                        } => {
                            assert_eq!(actual.as_str(), policy);
                            *reason
                        }
                        _ => panic!("unexpected exact/default row at {path}"),
                    })
                    .collect();
                assert_eq!(actual, expected, "{path}");
            }
        }
    }
}
#[test]
fn wrong_master_apply_and_final_owner_values_source_and_budget_mismatches_fail_closed() {
    let data = input(json!({"master_volume":0.75,"glide_time":1.25}));
    {
        let mut f = Fixture::new(data.clone(), &[], &[]);
        let converted = convert(&f);
        f.candidate.master.id = f.allocation.allocate().unwrap();
        let before = f.candidate.clone();
        assert!(matches!(
            converted.apply_to(&mut f.candidate),
            Err(ProjectGlobalControlsError::Context)
        ));
        assert_eq!(f.candidate, before);
    }
    for case in 0..5 {
        let mut f = Fixture::new(data.clone(), &[], &[]);
        let converted = convert(&f);
        converted.apply_to(&mut f.candidate).unwrap();
        match case {
            0 => f.candidate.master.id = f.allocation.allocate().unwrap(),
            1 => {
                f.candidate.master.volume =
                    LinearGain::try_from(synth_core_v2::Gain::new(0.5).unwrap()).unwrap()
            }
            2 => {
                f.candidate.default_glide =
                    GlideTime::try_from(synth_core_v2::Seconds::new(0.5).unwrap()).unwrap()
            }
            _ => (),
        }
        let native = f.native();
        let capture = if case == 3 {
            Fixture::new(data.clone(), &[], &[]).capture
        } else {
            f.capture.clone()
        };
        let mut limits = budget();
        if case == 4 {
            limits.entries = ReportEntries::new(1);
        }
        let catalogue = Catalogue::builtin().unwrap();
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(converted.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}
#[test]
fn field_limits_apply_before_global_unknowns_can_be_ignored() {
    let mut global = json!({"master_volume":0.75,"glide_time":1.25});
    for key in ["a", "b", "c", "d", "e", "f", "g"] {
        global[key] = json!(true);
    }
    let f = Fixture::new(input(global), &[], &[]);
    assert!(matches!(
        convert_project_global_controls(
            f.capture.primary().clone(),
            f.candidate.master.id,
            SourceRecordFieldCount::new(6)
        ),
        Err(ProjectGlobalControlsError::Record(SourceRecordError::Limit))
    ));
}

#[test]
fn accepted_v1_overflow_uses_its_finite_setter_and_rejected_overflow_has_an_explicit_native_default()
 {
    for raw in ["1e39", "-1e39"] {
        let text = format!(
            r#"{{"file_type":"project","version":"1.1","instruments":[],"song":{{"tracks":[],"patterns":[],"return_busses":[]}},"global":{{"master_volume":{raw},"glide_time":{raw}}}}}"#
        );
        let source_volume = serde_json::from_str::<Gain>(raw);
        let source_glide = serde_json::from_str::<Seconds>(raw);
        let mut f = Fixture::from_text(&text, &[], &[]);
        let converted = convert(&f);
        let expected = match (&source_volume, &source_glide) {
            (Ok(volume), Ok(glide)) => {
                assert!(!volume.as_f32().is_finite());
                assert!(!glide.as_f32().is_finite());
                assert_eq!(
                    converted.values().master_volume.as_gain().as_f32(),
                    volume.as_f32().clamp(0.0, 2.0)
                );
                assert_eq!(
                    converted.values().default_glide.as_seconds().as_f32(),
                    glide.as_f32().clamp(0.0, 5.0)
                );
                vec![Normalization::SourceNumeric, Normalization::SourceSetter]
            }
            (Err(_), Err(_)) => {
                assert_eq!(converted.values().master_volume.as_gain().as_f32(), 0.8);
                assert_eq!(converted.values().default_glide.as_seconds().as_f32(), 0.0);
                vec![Normalization::NativeDefault]
            }
            _ => panic!("Gain and Seconds decoder profiles differ"),
        };
        converted.apply_to(&mut f.candidate).unwrap();
        let native = f.native();
        let report = emit(&f, &native, converted);
        for key in ["master_volume", "glide_time"] {
            let path = format!("/global/{key}");
            let rows: Vec<_> = report
                .entries()
                .filter(|entry| entry.path().as_str() == path)
                .map(|entry| match entry.action() {
                    ReportAction::Normalized { reason, policy, .. } => {
                        assert_eq!(policy.as_str(), "v1_project_global_controls_v1");
                        *reason
                    }
                    _ => panic!("unexpected row at {path}"),
                })
                .collect();
            assert_eq!(rows, expected, "{raw} {key}");
        }
    }
}
#[test]
fn negative_underflow_and_rounded_setter_changes_preserve_each_normalization_in_order() {
    for (raw, expected) in [
        (
            "-1e-9999",
            vec![
                (
                    Normalization::SourceNumeric,
                    "v1_project_global_controls_v1",
                ),
                (Normalization::SourceType, "native_zero_canonicalization_v1"),
            ],
        ),
        (
            "-0.10000000000000001",
            vec![
                (
                    Normalization::SourceNumeric,
                    "v1_project_global_controls_v1",
                ),
                (Normalization::SourceSetter, "v1_project_global_controls_v1"),
            ],
        ),
    ] {
        let text = format!(
            r#"{{"file_type":"project","version":"1.1","instruments":[],"song":{{"tracks":[],"patterns":[],"return_busses":[]}},"global":{{"master_volume":{raw},"glide_time":{raw}}}}}"#
        );
        let mut f = Fixture::from_text(&text, &[], &[]);
        let converted = convert(&f);
        converted.apply_to(&mut f.candidate).unwrap();
        let native = f.native();
        let report = emit(&f, &native, converted);
        for key in ["master_volume", "glide_time"] {
            let path = format!("/global/{key}");
            let rows: Vec<_> = report
                .entries()
                .filter(|entry| entry.path().as_str() == path)
                .map(|entry| {
                    assert_eq!(entry.native_json(), Some("0.0"));
                    match entry.action() {
                        ReportAction::Normalized { reason, policy, .. } => {
                            (*reason, policy.as_str().to_owned())
                        }
                        _ => panic!("unexpected row at {path}"),
                    }
                })
                .collect();
            let expected: Vec<_> = expected
                .iter()
                .map(|(reason, policy)| (*reason, (*policy).to_owned()))
                .collect();
            assert_eq!(rows, expected, "{raw} {key}");
        }
    }
}
