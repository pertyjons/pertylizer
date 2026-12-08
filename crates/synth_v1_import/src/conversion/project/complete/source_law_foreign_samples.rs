//! Falsifier: an explicitly ignored foreign sample identity refuses the whole
//! project instead of reporting its actual payload leaf as lost.
use super::*;
use serde_json::{Value, json};
use synth_core::ModuleType;

fn patch_input(version: &str, kind: ModuleType, key: &str, value: Value) -> Value {
    let mut input = single_instrument_input(version);
    input["instruments"][0]["patch"]["modules"].as_array_mut().unwrap().push(json!({
        "id":format!("{}-8",kind.prefix()),"type":kind,"position":{"x":0.0,"y":0.0},"parameters":{key:value}
    }));
    input
}
fn check(input: Value, parent: &str) {
    let converted = prepare_text(&input.to_string()).validate().unwrap();
    let leaf = format!("{parent}/sample_id");
    assert!(
        converted
            .report()
            .entries()
            .any(|row| row.path().as_str() == leaf
                && row.original() == Some("3")
                && row.native_json().is_none()
                && matches!(row.action(), ReportAction::Omitted { .. })),
        "unreported foreign identity: {leaf}"
    );
}
#[test]
fn foreign_sample_identity_on_filter_cutoff_is_reported_without_a_project_refusal() {
    for version in ["1.0", "1.1"] {
        let _baseline = prepare_text(
            &patch_input(version, ModuleType::Filter, "cutoff", json!(1000.0)).to_string(),
        )
        .validate()
        .unwrap();
        check(
            patch_input(
                version,
                ModuleType::Filter,
                "cutoff",
                json!({"sample_id":3}),
            ),
            "/instruments/0/patch/modules/4/parameters/cutoff",
        );
    }
}
#[test]
fn foreign_sample_identity_on_master_delay_mix_is_reported_without_a_project_refusal() {
    for version in ["1.0", "1.1"] {
        let mut input = json!({"file_type":"project","version":version,"global":{"master_effects":[{
            "id":format!("{}-8",ModuleType::Delay.prefix()),"type":"delay","position":{"x":0.0,"y":0.0},"parameters":{"mix":0.25}
        }]}});
        let _baseline = prepare_text(&input.to_string()).validate().unwrap();
        input["global"]["master_effects"][0]["parameters"]["mix"] = json!({"sample_id":3});
        check(input, "/global/master_effects/0/parameters/mix");
    }
}
#[test]
fn foreign_sample_identity_on_matrix_amount_is_reported_without_a_project_refusal() {
    for version in ["1.0", "1.1"] {
        let _baseline = prepare_text(
            &patch_input(version, ModuleType::ModMatrix, "slot_1_amount", json!(0.25)).to_string(),
        )
        .validate()
        .unwrap();
        check(
            patch_input(
                version,
                ModuleType::ModMatrix,
                "slot_1_amount",
                json!({"sample_id":3}),
            ),
            "/instruments/0/patch/modules/4/parameters/slot_1_amount",
        );
    }
}
#[test]
fn unknown_matrix_sample_identity_is_reported_without_a_project_refusal() {
    for version in ["1.0", "1.1"] {
        let _baseline = prepare_text(
            &patch_input(version, ModuleType::ModMatrix, "future", json!(0.25)).to_string(),
        )
        .validate()
        .unwrap();
        check(
            patch_input(
                version,
                ModuleType::ModMatrix,
                "future",
                json!({"sample_id":3}),
            ),
            "/instruments/0/patch/modules/4/parameters/future",
        );
    }
}
#[test]
fn foreign_sample_identity_on_script_knob_is_reported_without_a_project_refusal() {
    for version in ["1.0", "1.1"] {
        let _baseline = prepare_text(
            &patch_input(version, ModuleType::Script, "Amount", json!(0.25)).to_string(),
        )
        .validate()
        .unwrap();
        check(
            patch_input(
                version,
                ModuleType::Script,
                "Amount",
                json!({"sample_id":3}),
            ),
            "/instruments/0/patch/modules/4/parameters/Amount",
        );
    }
}

#[test]
fn ignored_filter_identity_preserves_constructor_data_and_assets() {
    for version in ["1.0", "1.1"] {
        let mut baseline = patch_input(
            version,
            ModuleType::Filter,
            "cutoff",
            json!({"sample_id":3}),
        );
        baseline["instruments"][0]["patch"]["modules"][4]["parameters"] = json!({});
        let expected = prepare_text(&baseline.to_string()).validate().unwrap();
        let converted = prepare_text(
            &patch_input(
                version,
                ModuleType::Filter,
                "cutoff",
                json!({"sample_id":3}),
            )
            .to_string(),
        )
        .validate()
        .unwrap();
        assert_eq!(converted.document(), expected.document());
        assert_same_assets(converted.assets(), expected.assets());
    }
}

#[test]
fn matrix_unknown_and_invalid_compounds_report_each_actual_child() {
    for version in ["1.0", "1.1"] {
        for (key, value, leaves) in [
            (
                "future",
                json!({"nested":{"x":1},"items":[true,2]}),
                vec!["nested/x", "items/0", "items/1"],
            ),
            ("slot_1_amount", json!({"sample_id":-1}), vec!["sample_id"]),
        ] {
            let converted =
                prepare_text(&patch_input(version, ModuleType::ModMatrix, key, value).to_string())
                    .validate()
                    .unwrap();
            for suffix in leaves {
                let path = format!("/instruments/0/patch/modules/4/parameters/{key}/{suffix}");
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|row| row.path().as_str() == path
                            && row.original().is_some()
                            && row.native_json().is_none()
                            && matches!(
                                row.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            ))
                );
            }
        }
    }
}

#[test]
fn invalid_script_parameter_name_discards_its_whole_compound_without_a_false_value() {
    for version in ["1.0", "1.1"] {
        let converted = prepare_text(
            &patch_input(version, ModuleType::Script, "", json!({"nested":{"x":1}})).to_string(),
        )
        .validate()
        .unwrap();
        let path = "/instruments/0/patch/modules/4/parameters//nested/x";
        assert!(
            converted
                .report()
                .entries()
                .any(|row| row.path().as_str() == path
                    && row.original() == Some("1")
                    && row.native_json().is_none()
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    ))
        );
    }
}

#[test]
fn ignored_script_identity_preserves_carried_program_defaults() {
    for version in ["1.0", "1.1"] {
        let mut input = patch_input(version, ModuleType::Script, "drive", json!({"sample_id":3}));
        input["instruments"][0]["patch"]["modules"][4]["scripts"] = json!({
            "01":"param drive = 2\nout = drive", "1":"param drive = 7\nout = drive"
        });
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        input["instruments"][0]["patch"]["modules"][4]["parameters"] = json!({});
        let expected = prepare_text(&input.to_string()).validate().unwrap();
        assert_eq!(converted.document(), expected.document());
        assert_same_assets(converted.assets(), expected.assets());
    }
}

#[test]
fn partial_v4_preserves_the_existing_parent_only_foreign_identity_reports() {
    for version in ["1.0", "1.1"] {
        for (kind, key) in [
            (ModuleType::Filter, "cutoff"),
            (ModuleType::ModMatrix, "slot_1_amount"),
            (ModuleType::ModMatrix, "future"),
            (ModuleType::Script, "Amount"),
        ] {
            let mut prepared =
                prepare_text(&patch_input(version, kind, key, json!({"sample_id":3})).to_string());
            prepared.candidate.allocation = prepared
                .allocation
                .candidate_snapshot(&prepared.authority)
                .unwrap();
            let document = prepared.candidate.validate(&prepared.assets).unwrap();
            let mut report = ReportBuilder::new_v4(
                prepared.capture,
                &document,
                &prepared.catalogue,
                prepared.report_limits,
            )
            .unwrap();
            let _outputs = prepared
                .traces
                .instruments
                .emit_report(&mut report)
                .unwrap();
            let report = report.finish().unwrap();
            report.verify_candidate(&document).unwrap();
            let parent = format!("/instruments/0/patch/modules/4/parameters/{key}");
            let child = format!("{parent}/sample_id");
            assert!(report.entries().any(|row| row.path().as_str() == parent
                && matches!(row.action(), ReportAction::Omitted { .. })));
            assert!(!report.entries().any(|row| row.path().as_str() == child));
        }
    }
}

fn assert_same_assets(
    actual: &synth_project_v2::assets::CanonicalAssets,
    expected: &synth_project_v2::assets::CanonicalAssets,
) {
    assert_eq!(actual.iter().count(), expected.iter().count());
    for asset in expected.iter() {
        assert_eq!(
            actual.get(asset.id(), asset.encoding()).unwrap().bytes(),
            asset.bytes()
        );
    }
}

#[test]
fn shadowed_invalid_compounds_report_loss_and_keep_the_actual_last_writer() {
    for version in ["1.0", "1.1"] {
        for (kind, alias, canonical, value) in [
            (
                ModuleType::ModMatrix,
                "SLOT_1_AMOUNT",
                "slot_1_amount",
                0.75,
            ),
            (ModuleType::Script, "DRIVE", "drive", 9.0),
        ] {
            let mut input = patch_input(version, kind, canonical, json!(value));
            if kind == ModuleType::Script {
                input["instruments"][0]["patch"]["modules"][4]["scripts"] =
                    json!({"1":"param drive = 2\nout = drive"});
            }
            input["instruments"][0]["patch"]["modules"][4]["parameters"][alias] = json!(0.25);
            let expected = prepare_text(&input.to_string()).validate().unwrap();
            input["instruments"][0]["patch"]["modules"][4]["parameters"][alias] =
                json!({"sample_id":-1});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert_eq!(converted.document(), expected.document());
            assert_same_assets(converted.assets(), expected.assets());
            let parent = format!("/instruments/0/patch/modules/4/parameters/{alias}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == parent
                        && matches!(
                            row.action(),
                            ReportAction::Omitted {
                                reason: Omission::SourceShadowed
                            }
                        ))
            );
            let child = format!("{parent}/sample_id");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == child
                        && row.original() == Some("-1")
                        && row.native_json().is_none()
                        && matches!(
                            row.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
    }
}

#[test]
fn invalid_final_script_compounds_report_active_and_inactive_payloads() {
    for version in ["1.0", "1.1"] {
        for active in [false, true] {
            for value in [json!({"sample_id":-1}), json!({"x":1})] {
                let mut input = patch_input(version, ModuleType::Script, "drive", value.clone());
                if active {
                    input["instruments"][0]["patch"]["modules"][4]["scripts"] =
                        json!({"1":"param drive = 2\nout = drive"});
                }
                let converted = prepare_text(&input.to_string()).validate().unwrap();
                for (key, raw) in value.as_object().unwrap() {
                    let path = format!("/instruments/0/patch/modules/4/parameters/drive/{key}");
                    let original = raw.to_string();
                    assert!(
                        converted
                            .report()
                            .entries()
                            .any(|row| row.path().as_str() == path
                                && row.original() == Some(original.as_str())
                                && matches!(
                                    row.action(),
                                    ReportAction::Omitted {
                                        reason: Omission::DependentOmission
                                    }
                                ))
                    );
                }
            }
        }
    }
}
