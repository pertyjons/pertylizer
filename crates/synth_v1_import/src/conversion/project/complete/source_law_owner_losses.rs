//! Falsifiers: discarded owners leave unexplained source leaves, a duplicate
//! gains a winner, an unknown additive value refuses, or a valid sibling is lost.
use super::*;
use serde_json::{Value, json};

fn assert_loss(converted: &ValidatedProjectConversion, path: &str, raw: &Value, reason: Omission) {
    let original = raw.to_string();
    let found = converted.report().entries().any(|entry| {
        entry.path().as_str() == path && entry.original() == Some(original.as_str())
            && matches!(entry.action(), ReportAction::Omitted { reason: actual } if std::mem::discriminant(actual) == std::mem::discriminant(&reason))
    });
    assert!(found, "{path}: {reason:?} ({raw})");
}

#[test]
fn discarded_return_owners_report_every_source_leaf_and_keep_the_valid_sibling() {
    for version in ["1.0", "1.1"] {
        let input = json!({"file_type":"project","version":version,"instruments":[],"song":{
            "return_busses":[
                {"id":7,"name":"First duplicate","volume":0.75,"pan":0.0},
                {"id":7,"name":"Second duplicate","volume":0.25,"pan":0.0},
                125,{"id":null},
                {"id":2,"name":"Retained sibling","volume":0.5,"pan":0.0}
            ]
        }});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let data = converted.document().data();
        assert_eq!(data.returns.len(), 1);
        assert_eq!(data.returns[0].metadata.name, "Retained sibling");
        assert_eq!(data.returns[0].mix.volume.as_normalized().as_f32(), 0.5);
        for (index, reason) in [
            (0, Omission::InvalidIdentity),
            (1, Omission::InvalidIdentity),
            (2, Omission::InvalidTopology),
            (3, Omission::InvalidIdentity),
        ] {
            let path = format!("/song/return_busses/{index}");
            let raw = &input["song"]["return_busses"][index];
            assert_loss(&converted, &path, raw, reason);
            if let Some(object) = raw.as_object() {
                for (field, raw) in object {
                    assert_loss(
                        &converted,
                        &format!("{path}/{field}"),
                        raw,
                        Omission::DependentOmission,
                    );
                }
            }
        }
        let false_loss = converted.report().entries().any(|entry| {
            entry.path().as_str().starts_with("/song/return_busses/4")
                && matches!(entry.action(), ReportAction::Omitted { .. })
        });
        assert!(!false_loss);
    }
}

#[test]
fn unknown_instrument_and_patch_values_are_reported_without_discarding_native_content() {
    for version in ["1.0", "1.1"] {
        let baseline_input = single_instrument_input(version);
        let baseline = prepare_text(&baseline_input.to_string())
            .validate()
            .unwrap();
        for parent in ["/instruments/0", "/instruments/0/patch"] {
            let mut input = baseline_input.clone();
            let raw = json!({"nested":[17,{"empty":[]}],"other":null});
            input
                .pointer_mut(parent)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert("future_field".into(), raw.clone());
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert_eq!(converted.document(), baseline.document());
            let path = format!("{parent}/future_field");
            assert_loss(&converted, &path, &raw, Omission::UnknownField);
            for (suffix, raw) in [
                ("nested/0", json!(17)),
                ("nested/1/empty", json!([])),
                ("other", Value::Null),
            ] {
                assert_loss(
                    &converted,
                    &format!("{path}/{suffix}"),
                    &raw,
                    Omission::DependentOmission,
                );
            }
        }
    }
}
