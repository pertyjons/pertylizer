//! Focused complete-producer value/discard laws; not universal conformance.
use super::*;
use crate::conversion::report::ReportDestination;
use serde_json::{Value, json};
use synth_project_v2::format::SemanticProjectDigest;

fn assert_ignored(converted: &ValidatedProjectConversion, path: &str, raw: &Value) {
    let original = raw.to_string();
    assert!(
        converted
            .report()
            .entries()
            .any(|entry| entry.path().as_str() == path
                && entry.original() == Some(original.as_str())
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored
                    }
                ))
    );
    if raw.is_object() {
        let child = format!("{path}/discarded/0");
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == child
                    && entry.original() == Some("1")
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    ))
        );
    }
}

#[test]
fn category_codes_follow_the_v1_load_law_through_the_complete_producer() {
    // V1 from_u8 defines eight categories and explicitly falls back for 8..255.
    let names = [
        "uncategorized",
        "drums",
        "bass",
        "pad",
        "lead",
        "arp",
        "keys",
        "fx",
    ];
    for version in ["1.0", "1.1"] {
        for code in u8::MIN..=u8::MAX {
            let mut input = single_instrument_input(version);
            input["instruments"][0]["category"] = json!(code);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let expected = json!(
                names
                    .get(usize::from(code))
                    .copied()
                    .unwrap_or("uncategorized")
            );
            let native = serde_json::to_value(converted.document()).unwrap();
            assert_eq!(native.pointer("/instruments/0/category"), Some(&expected));
            let original = code.to_string();
            let value = expected.to_string();
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == "/instruments/0/category"
                        && entry.original() == Some(original.as_str())
                        && entry.native_json() == Some(value.as_str())
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::SourceType,
                                ..
                            }
                        ))
            );
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == "/instruments/0/category"
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
        }
        let mut missing = single_instrument_input(version);
        missing["instruments"][0]
            .as_object_mut()
            .unwrap()
            .remove("category");
        let defaulted = prepare_text(&missing.to_string()).validate().unwrap();
        assert!(
            defaulted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == "/instruments/0/category"
                    && entry.original().is_none()
                    && entry.native_json() == Some("\"uncategorized\"")
                    && matches!(
                        entry.action(),
                        ReportAction::Normalized {
                            reason: Normalization::SourceDefault,
                            ..
                        }
                    ))
        );
        assert!(
            !defaulted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == "/instruments/0/category"
                    && matches!(entry.action(), ReportAction::Omitted { .. }))
        );
        for raw in [
            json!(256),
            json!("keys"),
            Value::Null,
            json!({"discarded":[1]}),
        ] {
            let mut input = single_instrument_input(version);
            input["instruments"][0]["category"] = raw;
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == "/instruments/0/category"
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidValue
                            }
                        ))
            );
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == "/instruments/0/category"
                        && entry.native_json() == Some("\"uncategorized\"")
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::NativeDefault,
                                ..
                            }
                        ))
            );
        }
    }
}

#[test]
fn optional_hex_colors_preserve_rgba_or_report_the_actual_rejection() {
    for version in ["1.0", "1.1"] {
        for path in ["/instruments/0/color", "/instruments/0/patch/color"] {
            for (source, expected, rejected) in [
                (
                    Some(json!(" #12aBcD80 ")),
                    json!([18, 171, 205, 128]),
                    false,
                ),
                (Some(json!("12AbCd")), json!([18, 171, 205, 255]), false),
                (Some(Value::Null), Value::Null, false),
                (None, Value::Null, false),
                (Some(json!("#12zz00")), Value::Null, true),
                (Some(json!({"discarded":[1]})), Value::Null, true),
            ] {
                let mut input = single_instrument_input(version);
                let (parent, key) = path.rsplit_once('/').unwrap();
                let fields = input.pointer_mut(parent).unwrap().as_object_mut().unwrap();
                if let Some(value) = &source {
                    fields.insert(key.into(), value.clone());
                } else {
                    fields.remove(key);
                }
                let converted = prepare_text(&input.to_string()).validate().unwrap();
                let native = serde_json::to_value(converted.document()).unwrap();
                let target = if path.ends_with("/patch/color") {
                    "/instruments/0/patch/metadata/color"
                } else {
                    path
                };
                assert_eq!(native.pointer(target), Some(&expected));
                let value = expected.to_string();
                let original = source.as_ref().map(Value::to_string);
                let transferred = converted.report().entries().any(|entry| {
                    if entry.path().as_str() != path
                        || entry.native_json() != Some(value.as_str())
                        || entry.original() != original.as_deref()
                    {
                        return false;
                    }
                    let destination = match entry.action() {
                        ReportAction::Exact { destination }
                        | ReportAction::Normalized { destination, .. } => destination,
                        _ => return false,
                    };
                    let correct_destination = matches!(
                        destination,
                        ReportDestination::SnapshotField { field } if field.as_str() == target
                    );
                    if !correct_destination {
                        return false;
                    }
                    let expected_reason = if source.is_none() {
                        Normalization::SourceDefault
                    } else if source.as_ref().is_some_and(Value::is_null) {
                        return matches!(entry.action(), ReportAction::Exact { .. });
                    } else if rejected {
                        Normalization::NativeAbsence
                    } else {
                        Normalization::SourceType
                    };
                    matches!(
                        entry.action(),
                        ReportAction::Normalized { reason, .. } if *reason == expected_reason
                    )
                });
                assert!(transferred);
                let omissions: Vec<_> = converted
                    .report()
                    .entries()
                    .filter(|entry| {
                        entry.path().as_str() == path
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::InvalidValue
                                }
                            )
                    })
                    .collect();
                assert_eq!(!omissions.is_empty(), rejected);
                if let Some(raw) = &source {
                    let original = raw.to_string();
                    assert!(
                        converted
                            .report()
                            .entries()
                            .any(|entry| entry.path().as_str() == path
                                && entry.original() == Some(original.as_str()))
                    );
                    if raw.is_object() {
                        assert!(
                            converted
                                .report()
                                .entries()
                                .any(|entry| entry.path().as_str()
                                    == format!("{path}/discarded/0")
                                    && matches!(
                                        entry.action(),
                                        ReportAction::Omitted {
                                            reason: Omission::DependentOmission
                                        }
                                    ))
                        );
                    }
                }
                if rejected {
                    assert!(
                        converted
                            .report()
                            .entries()
                            .any(|entry| entry.path().as_str() == path
                                && entry.native_json() == Some("null")
                                && matches!(
                                    entry.action(),
                                    ReportAction::Normalized {
                                        reason: Normalization::NativeAbsence,
                                        ..
                                    }
                                ))
                    );
                }
            }
        }
    }
}

#[test]
fn legacy_allocation_counters_are_explicit_loss_and_never_native_allocation_authority() {
    for version in ["1.0", "1.1"] {
        let input = pattern_input(version);
        let baseline = prepare_text(&input.to_string()).validate().unwrap();
        for path in [
            "/song/next_pattern_id",
            "/song/next_track_id",
            "/song/next_return_bus_id",
            "/song/next_section_id",
            "/song/next_note_graph_id",
            "/song/next_mod_graph_id",
            "/song/patterns/0/next_note_id",
        ] {
            assert!(
                !baseline
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
            let maximum = match path {
                "/song/next_track_id" | "/song/next_return_bus_id" => json!(u16::MAX),
                "/song/patterns/0/next_note_id" => json!(u64::MAX),
                _ => json!(u32::MAX),
            };
            for raw in [json!(0), maximum, json!({"discarded":[1]})] {
                let mut changed = input.clone();
                let (parent, key) = path.rsplit_once('/').unwrap();
                changed
                    .pointer_mut(parent)
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .insert(key.into(), raw.clone());
                let converted = prepare_text(&changed.to_string()).validate().unwrap();
                assert_ignored(&converted, path, &raw);
                assert_eq!(converted.document(), baseline.document());
                assert_eq!(
                    SemanticProjectDigest::of(converted.document()).unwrap(),
                    SemanticProjectDigest::of(baseline.document()).unwrap()
                );
            }
        }
    }
}

fn routed_note_input(version: &str) -> Value {
    let mut input = single_instrument_input(version);
    let mut second = input["instruments"][0].clone();
    second["id"] = json!(8);
    second["name"] = json!("Alternative instrument");
    second["channel"] = json!(1);
    input["instruments"].as_array_mut().unwrap().push(second);
    input["song"] = pattern_input(version)["song"].clone();
    input["song"]["patterns"][0]["notes"][0]["lane"] = json!(3);
    input["song"]["tracks"] = json!([
        {"id":0,"name":"Placement host","instrument":7,"mode":"Polyphonic"},
        {"id":7,"name":"Competing owner","instrument":8,"mode":"Polyphonic"}
    ]);
    input["song"]["arrangement"] = json!([
        {"pattern_id":4,"track_id":0,"start":0,"transpose":0.0,"gain":1.0,"length_override":960,"loop_mode":"clip"}
    ]);
    input
}
fn assert_routing_fixture(converted: &ValidatedProjectConversion) {
    use synth_project_v2::document::Track;
    let data = converted.document().data();
    assert_eq!(data.instruments.len(), 2);
    let [Track::Instrument(host), Track::Instrument(other)] = data.tracks.as_slice() else {
        panic!("two actual candidate owner tracks");
    };
    assert!(host.instrument.is_some());
    assert!(other.instrument.is_some());
    assert_ne!(host.instrument, other.instrument);
    assert_eq!(data.placements.len(), 1);
    assert_eq!(data.placements[0].track(), host.id);
    assert_ne!(data.placements[0].track(), other.id);
    assert_eq!(data.patterns.len(), 1);
    assert_eq!(data.patterns[0].notes.len(), 1);
    assert_eq!(data.editor.note_lanes.len(), 1);
    assert_eq!(data.editor.note_lanes[0].note, data.patterns[0].notes[0].id);
    assert_eq!(data.editor.note_lanes[0].lane.as_u8(), 3);
}
fn assert_same_output_bindings(
    actual: &ValidatedProjectConversion,
    expected: &ValidatedProjectConversion,
) {
    assert!(
        actual
            .instrument_outputs()
            .keys()
            .eq(expected.instrument_outputs().keys())
    );
    for (key, actual) in actual.instrument_outputs() {
        let expected = &expected.instrument_outputs()[key];
        assert_eq!(actual.mono(), expected.mono());
        assert_eq!(actual.left(), expected.left());
        assert_eq!(actual.right(), expected.right());
        assert_eq!(actual.terminal(), expected.terminal());
    }
    assert_eq!(
        actual.assets().iter().count(),
        expected.assets().iter().count()
    );
    for asset in expected.assets().iter() {
        assert_eq!(
            actual
                .assets()
                .get(asset.id(), asset.encoding())
                .unwrap()
                .bytes(),
            asset.bytes()
        );
    }
}

#[test]
fn vestigial_note_track_never_becomes_editor_lane_or_native_ownership() {
    for version in ["1.0", "1.1"] {
        let input = routed_note_input(version);
        let baseline = prepare_text(&input.to_string()).validate().unwrap();
        assert_routing_fixture(&baseline);
        let path = "/song/patterns/0/notes/0/track";
        assert!(
            !baseline
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == path
                    && matches!(entry.action(), ReportAction::Omitted { .. }))
        );
        for raw in [Value::Null, json!(0), json!(7), json!({"discarded":[1]})] {
            let mut changed = input.clone();
            changed["song"]["patterns"][0]["notes"][0]["track"] = raw.clone();
            let converted = prepare_text(&changed.to_string()).validate().unwrap();
            assert_routing_fixture(&converted);
            assert_ignored(&converted, path, &raw);
            assert_eq!(converted.document(), baseline.document());
            assert_eq!(
                SemanticProjectDigest::of(converted.document()).unwrap(),
                SemanticProjectDigest::of(baseline.document()).unwrap()
            );
            assert_same_output_bindings(&converted, &baseline);
        }
    }
}
