//! Falsifiers: equivalent V1 unit encodings change native intent or refuse,
//! or rejected enum payloads receive a false interpreted transfer.
use super::*;
use serde_json::json;

#[test]
fn instrument_unit_enum_forms_preserve_every_authored_allocation_and_stealing_variant() {
    let cases = [
        ("allocation_mode", "Polyphonic", "polyphonic"),
        ("allocation_mode", "Mono", "mono"),
        ("allocation_mode", "Legato", "legato"),
        ("allocation_mode", "Unison", "unison"),
        ("stealing_strategy", "None", "none"),
        ("stealing_strategy", "Oldest", "oldest"),
        ("stealing_strategy", "Quietest", "quietest"),
        ("stealing_strategy", "LowestPriority", "lowest_priority"),
        ("stealing_strategy", "SameNote", "same_note"),
    ];
    for version in ["1.0", "1.1"] {
        for (field, variant, expected) in cases {
            let mut input = single_instrument_input(version);
            input["instruments"][0][field] = json!(variant);
            let baseline = prepare_text(&input.to_string()).validate().unwrap();
            let native = serde_json::to_value(baseline.document()).unwrap();
            let target = format!("/instruments/0/performance/{field}");
            assert_eq!(native.pointer(&target), Some(&json!(expected)));
            input["instruments"][0][field] = json!({variant:null});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert_eq!(converted.document(), baseline.document());
            let path = format!("/instruments/0/{field}/{variant}");
            let expected = json!(expected).to_string();
            let transferred = converted.report().entries().any(|entry| {
                entry.path().as_str() == path && entry.original() == Some("null")
                    && entry.native_json() == Some(expected.as_str())
                    && matches!(entry.action(), ReportAction::Normalized {
                        reason: Normalization::SourceType,
                        destination: crate::conversion::report::ReportDestination::SnapshotField { field }, ..
                    } if field.as_str() == target)
            });
            assert!(transferred);
            let false_loss = converted.report().entries().any(|entry| {
                entry
                    .path()
                    .as_str()
                    .starts_with(&format!("/instruments/0/{field}"))
                    && matches!(entry.action(), ReportAction::Omitted { .. })
            });
            assert!(!false_loss);
        }
    }
}

#[test]
fn invalid_enum_and_numeric_unit_objects_never_get_valid_unit_payload_transfers() {
    for version in ["1.0", "1.1"] {
        for (field, raw, expected, child) in [
            ("allocation_mode", json!({"Mono":1}), "polyphonic", "Mono"),
            (
                "allocation_mode",
                json!({"Future":null}),
                "polyphonic",
                "Future",
            ),
            (
                "stealing_strategy",
                json!({"Quietest":1}),
                "oldest",
                "Quietest",
            ),
            (
                "stealing_strategy",
                json!({"Future":null}),
                "oldest",
                "Future",
            ),
            ("oversampling", json!({"Two":null}), "one", "Two"),
        ] {
            let mut input = single_instrument_input(version);
            input["instruments"][0][field] = raw.clone();
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let native = serde_json::to_value(converted.document()).unwrap();
            let target = format!("/instruments/0/performance/{field}");
            assert_eq!(native.pointer(&target), Some(&json!(expected)));
            let parent = format!("/instruments/0/{field}");
            let original = raw.to_string();
            let rejected = converted.report().entries().any(|entry| {
                entry.path().as_str() == parent
                    && entry.original() == Some(original.as_str())
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    )
            });
            assert!(rejected);
            let path = format!("{parent}/{child}");
            let dependent = converted.report().entries().any(|entry| {
                entry.path().as_str() == path
                    && entry.original() == Some(raw[child].to_string().as_str())
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    )
            });
            assert!(dependent);
            let false_transfer = converted.report().entries().any(|entry| {
                entry.path().as_str() == path
                    && matches!(
                        entry.action(),
                        ReportAction::Exact { .. } | ReportAction::Normalized { .. }
                    )
            });
            assert!(!false_transfer);
        }
    }
}

#[test]
fn escaped_unit_tags_bind_the_decoded_source_coordinate() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["instruments"][0]["allocation_mode"] = json!({"Mono":null});
        let baseline = prepare_text(&input.to_string()).validate().unwrap();
        let text = input
            .to_string()
            .replace(r#""Mono":null"#, r#""Mon\u006f":null"#);
        assert!(text.contains(r#"Mon\u006f"#));
        let converted = prepare_text(&text).validate().unwrap();
        assert_eq!(converted.document(), baseline.document());
        let projected = converted.report().entries().any(|entry| {
            entry.path().as_str() == "/instruments/0/allocation_mode/Mono"
                && entry.original() == Some("null")
                && entry.native_json() == Some("\"mono\"")
                && matches!(
                    entry.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceType,
                        ..
                    }
                )
        });
        assert!(projected);
    }
}
