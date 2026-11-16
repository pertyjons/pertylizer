//! Falsifiers: accepted source placement modes refuse or change authored data,
//! or malformed unit payloads acquire a transfer instead of explicit loss/default.
use super::*;
use serde_json::{Value, json};

fn input(version: &str, mode: Value, positional: bool) -> Value {
    let mut input = pattern_input(version);
    input["song"]["tracks"] = json!([{"id":0,"name":"Host","instrument":null,"mode":"Polyphonic"}]);
    let placement = if positional {
        json!([4, 0, 0, 0.0, 1.0, 960, mode])
    } else {
        json!({"pattern_id":4,"track_id":0,"start":0,"transpose":0.0,"gain":1.0,
            "length_override":960,"loop_mode":mode})
    };
    input["song"]["arrangement"] = json!([placement]);
    input
}
fn mode_path(positional: bool) -> &'static str {
    if positional {
        "/song/arrangement/0/6"
    } else {
        "/song/arrangement/0/loop_mode"
    }
}

#[test]
fn placement_unit_modes_preserve_string_meaning_and_report_the_actual_payload() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            for mode in ["clip", "repeat"] {
                let baseline = prepare_text(&input(version, json!(mode), positional).to_string())
                    .validate()
                    .unwrap();
                let converted =
                    prepare_text(&input(version, json!({mode:null}), positional).to_string())
                        .validate()
                        .unwrap();
                assert_eq!(converted.document(), baseline.document());
                let native = serde_json::to_value(converted.document()).unwrap();
                let destination = "/placements/0/pattern/loop_mode";
                assert_eq!(native.pointer(destination), Some(&json!(mode)));
                let path = format!("{}/{mode}", mode_path(positional));
                let expected = json!(mode).to_string();
                let payload = converted.report().entries().any(|entry| {
                    entry.path().as_str() == path && entry.original() == Some("null")
                        && entry.native_json() == Some(expected.as_str())
                        && matches!(entry.action(), ReportAction::Normalized {
                            reason: Normalization::SourceType,
                            destination: crate::conversion::report::ReportDestination::SnapshotField { field }, ..
                        } if field.as_str() == destination)
                });
                assert!(payload);
                let false_loss = converted.report().entries().any(|entry| {
                    entry.path().as_str().starts_with(mode_path(positional))
                        && matches!(entry.action(), ReportAction::Omitted { .. })
                });
                assert!(!false_loss);
            }
        }
    }
}

#[test]
fn rejected_placement_unit_modes_keep_explicit_default_and_no_false_payload_transfer() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            for (raw, tag) in [
                (json!({"clip":1}), "clip"),
                (json!({"future":null}), "future"),
                (json!({"clip":null,"repeat":null}), "clip"),
            ] {
                let converted = prepare_text(&input(version, raw.clone(), positional).to_string())
                    .validate()
                    .unwrap();
                let native = serde_json::to_value(converted.document()).unwrap();
                assert_eq!(
                    native.pointer("/placements/0/pattern/loop_mode"),
                    Some(&json!("repeat"))
                );
                let parent = mode_path(positional);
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
                let default = converted.report().entries().any(|entry| {
                    entry.path().as_str() == parent
                        && entry.native_json() == Some("\"repeat\"")
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::NativeDefault,
                                ..
                            }
                        )
                });
                assert!(default);
                let path = format!("{parent}/{tag}");
                let child_original = raw[tag].to_string();
                let child = converted.report().entries().any(|entry| {
                    entry.path().as_str() == path
                        && entry.original() == Some(child_original.as_str())
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )
                });
                assert!(child);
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
}

#[test]
fn escaped_unit_tag_binds_its_decoded_source_coordinate() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let text = input(version, json!({"clip": null}), positional)
                .to_string()
                .replace("\"clip\":null", r#""cl\u0069p":null"#);
            assert!(text.contains(r#"cl\u0069p"#));
            let converted = prepare_text(&text).validate().unwrap();
            let path = format!("{}/clip", mode_path(positional));
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == path
                        && row.original() == Some("null")
                        && row.native_json() == Some("\"clip\"")
                        && matches!(
                            row.action(),
                            ReportAction::Normalized {
                                reason: Normalization::SourceType,
                                ..
                            }
                        ))
            );
        }
    }
}
