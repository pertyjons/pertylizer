//! Exercise a real complete producer and its immutable root trace decision.
use super::*;
use crate::conversion::report::{Normalization, Omission, ReportAction};
#[path = "../../../../tests/support/project_runtime_conversion_limits.rs"]
mod conversion_limits;
use crate::conversion::source::*;
use synth_project_v2::{format::FormatReadLimits, json::CanonicalJsonDepth};

#[test]
fn whole_value_decision_cannot_be_replaced_by_a_direct_execution_omission() {
    for version in ["1.0", "1.1"] {
        let bytes = format!(
            r#"{{"file_type":"project","version":"{version}","future":{{"kept_but_unreported":1}}}}"#
        );
        let capture = Arc::new(
            SourceCapture::plain(
                bytes.as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(100_000),
                    values: JsonValueCount::new(1000),
                    pointers: JsonPointerBytes::new(100_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let prepare = || {
            prepare_project_conversion(
                Arc::clone(&capture),
                ProjectNamespace::from_bytes([71; 16]),
                Arc::new(Catalogue::builtin().unwrap()),
                conversion_limits::limits(),
            )
            .unwrap()
        };
        let converted = prepare().validate().unwrap();
        assert!(
            converted
                .report()
                .export_json()
                .contains("/future/kept_but_unreported")
        );
        let mut prepared = prepare();
        let position = prepared
            .traces
            .root
            .omitted_values
            .iter()
            .position(|(path, _)| path.as_str() == "/future")
            .unwrap();
        let (path, _) = prepared.traces.root.omitted_values.remove(position);
        prepared.traces.root.rows.push((
            path,
            ReportAction::Omitted {
                reason: Omission::SourceIgnored,
            },
        ));
        let error = match prepared.validate() {
            Ok(_) => panic!("a direct execution omission must not complete unreported children"),
            Err(error) => error,
        };
        assert_eq!(error.stage(), ProjectConversionStage::Report);
        assert!(error.to_string().contains("/future/kept_but_unreported"));
    }
}

#[path = "../../../../tests/support/root_composition_source.rs"]
mod rich_source;

#[test]
fn rich_complete_source_requires_every_actual_leaf_disposition() {
    let (source, expected_focus) = rich_source::focus_case("1.1", 0);
    assert_eq!(expected_focus, Some(9));
    let bytes = source.to_string();
    let capture = Arc::new(
        SourceCapture::plain(
            bytes.as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(1000),
                payload: SourcePayloadBytes::new(1_000_000),
                values: JsonValueCount::new(100_000),
                pointers: JsonPointerBytes::new(5_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    );
    let converted = prepare_project_conversion(
        capture,
        ProjectNamespace::from_bytes([73; 16]),
        Arc::new(Catalogue::builtin().unwrap()),
        conversion_limits::limits(),
    )
    .unwrap()
    .validate()
    .unwrap();
    converted
        .report()
        .verify_candidate(converted.document())
        .unwrap();
}

fn prepare_text(text: &str) -> PreparedProjectConversion {
    let source = Arc::new(
        SourceCapture::plain(
            text.as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(100_000),
                values: JsonValueCount::new(1000),
                pointers: JsonPointerBytes::new(100_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    );
    prepare_project_conversion(
        source,
        ProjectNamespace::from_bytes([74; 16]),
        Arc::new(Catalogue::builtin().unwrap()),
        conversion_limits::limits(),
    )
    .unwrap()
}

#[test]
fn actual_root_creation_anchors_cannot_replace_deleted_source_dispositions() {
    let mut prepared =
        prepare_text(r#"{"file_type":"project","version":"1.1","future":{"child":1}}"#);
    prepared.traces.root.rows.clear();
    prepared.traces.root.omitted_values.clear();
    // Put the actual native-default rows on a real missing source coordinate.
    // If the anchor loop grants ownership, the first missing address changes.
    for (path, _) in &mut prepared.traces.root.anchors {
        *path = JsonPointer::parse("/file_type".into()).unwrap();
    }
    let error = match prepared.validate() {
        Ok(_) => panic!("root anchors must not cover source"),
        Err(error) => error,
    };
    assert_eq!(error.stage(), ProjectConversionStage::Report);
    assert!(error.to_string().contains("/file_type"));
}

#[test]
fn real_focus_rejection_keeps_scalar_pairs_and_explicitly_omits_invalid_compounds() {
    use crate::conversion::report::Normalization;
    for version in ["1.0", "1.1"] {
        for raw in ["\"x\"", "[3]", "{\"id\":3}"] {
            let text = format!(
                r#"{{"file_type":"project","version":"{version}","active_instrument_id":{raw}}}"#
            );
            let converted = prepare_text(&text).validate().unwrap();
            let entries: Vec<_> = converted.report().entries().collect();
            assert!(
                entries
                    .iter()
                    .any(|entry| entry.path().as_str() == "/active_instrument_id"
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidValue
                            }
                        ))
            );
            assert!(
                entries
                    .iter()
                    .any(|entry| entry.path().as_str() == "/active_instrument_id"
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::NativeAbsence,
                                ..
                            }
                        ))
            );
            if raw.starts_with('[') || raw.starts_with('{') {
                assert!(entries.iter().any(|entry| {
                    entry.path().as_str().starts_with("/active_instrument_id/")
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )
                }));
            }
        }
    }
}

#[test]
fn real_empty_global_invalid_global_and_invalid_song_have_source_owned_dispositions() {
    for version in ["1.0", "1.1"] {
        for member in [
            "\"global\":{}",
            "\"global\":[]",
            "\"global\":5",
            "\"global\":null",
            "\"song\":5",
        ] {
            let text = format!(r#"{{"file_type":"project","version":"{version}",{member}}}"#);
            let converted = prepare_text(&text).validate().unwrap();
            converted
                .report()
                .verify_candidate(converted.document())
                .unwrap();
        }
    }
}

#[test]
fn real_hosted_parameter_container_rejection_covers_actual_scalar_and_compound_inputs() {
    for version in ["1.0", "1.1"] {
        for parameters in [
            serde_json::json!({}),
            serde_json::json!(5),
            serde_json::json!([]),
            serde_json::json!([3]),
        ] {
            let input = serde_json::json!({
                "file_type": "project", "version": version,
                "global": { "master_effects": [{
                    "id": format!("{}-1", synth_core::ModuleType::Reverb.prefix()),
                    "type": synth_core::ModuleType::Reverb,
                    "parameters": parameters,
                }] }
            });
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            converted
                .report()
                .verify_candidate(converted.document())
                .unwrap();
            if parameters.is_array() || parameters.is_number() {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str()
                            == "/global/master_effects/0/parameters"
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::InvalidValue
                                }
                            ))
                );
            }
        }
    }
}

fn single_instrument_input(version: &str) -> serde_json::Value {
    let mut input = rich_source::project();
    input["version"] = serde_json::json!(version);
    let first = input["instruments"][0].clone();
    input["instruments"] = serde_json::json!([first]);
    input["active_instrument_id"] = serde_json::json!(999);
    input.as_object_mut().unwrap().remove("song");
    input.as_object_mut().unwrap().remove("global");
    input
}

#[test]
fn real_empty_credit_and_song_records_and_unknown_credit_subtrees_are_accounted_for() {
    for version in ["1.0", "1.1"] {
        for member in [
            serde_json::json!({"author":{}}),
            serde_json::json!({"song":{}}),
            serde_json::json!({"song":[]}),
            serde_json::json!({"author":{"name":"Retained","future":{"child":1}}}),
        ] {
            let mut input = serde_json::json!({"file_type":"project","version":version});
            input
                .as_object_mut()
                .unwrap()
                .extend(member.as_object().unwrap().clone());
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            if member["author"]["name"] == "Retained" {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == "/author/future/child"
                            && matches!(
                                entry.action(),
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
fn real_focus_fallback_and_missing_or_empty_source_pool_keep_the_actual_decisions() {
    for version in ["1.0", "1.1"] {
        let input = single_instrument_input(version);
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        assert_eq!(
            converted.document().data().editor.focused_instrument,
            Some(converted.document().data().instruments[0].id)
        );
        assert!(converted.report().entries().any(|entry| entry.path().as_str() == "/active_instrument_id"
            && matches!(entry.action(), ReportAction::Normalized { policy, .. } if policy.as_str() == "v1_project_focus_first_source_fallback_v1")));
        for pool in [None, Some(serde_json::json!([]))] {
            let missing_pool = pool.is_none();
            let mut input = serde_json::json!({"file_type":"project","version":version,"active_instrument_id":3});
            if let Some(pool) = pool {
                input["instruments"] = pool;
            }
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                converted
                    .document()
                    .data()
                    .editor
                    .focused_instrument
                    .is_none()
            );
            let dependent = converted.report().entries().any(|entry| {
                entry.path().as_str() == "/active_instrument_id"
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    )
            });
            assert_eq!(dependent, missing_pool);
            if !missing_pool {
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == "/active_instrument_id"
                            && matches!(entry.action(), ReportAction::Omitted { .. }))
                );
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == "/active_instrument_id"
                            && matches!(entry.action(), ReportAction::Normalized { policy, .. }
                        if policy.as_str() == "v1_project_saved_focus_empty_source_v1"))
                );
            }
        }
        let mut ambiguous = single_instrument_input(version);
        let duplicate = ambiguous["instruments"][0].clone();
        ambiguous["instruments"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        let converted = prepare_text(&ambiguous.to_string()).validate().unwrap();
        assert!(
            converted
                .document()
                .data()
                .editor
                .focused_instrument
                .is_none()
        );
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == "/active_instrument_id"
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    ))
        );
        assert!(
            !converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == "/active_instrument_id"
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidIdentity
                        }
                    ))
        );
        let mut broken = single_instrument_input(version);
        broken["instruments"][0]["patch"] = serde_json::json!(5);
        let converted = prepare_text(&broken.to_string()).validate().unwrap();
        assert!(
            converted
                .document()
                .data()
                .editor
                .focused_instrument
                .is_none()
        );
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == "/active_instrument_id"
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
fn real_scalar_owners_cover_compound_omissions_key_range_and_both_rgb_shapes() {
    for version in ["1.0", "1.1"] {
        for color in [
            serde_json::json!({"r":1,"g":2,"b":3}),
            serde_json::json!([1, 2, 3]),
        ] {
            let mut input = single_instrument_input(version);
            input["instruments"][0]["key_range"] = serde_json::json!([100, 20]);
            input["instruments"][0]["solo"] = serde_json::json!({"ignored":true});
            input["instruments"][0]["patch"]["author"] = serde_json::json!({});
            input["instruments"][0]["patch"]["description"] = serde_json::json!({"invalid":[1]});
            input["instruments"][0]["patch"]["tags"] = serde_json::json!(["kept", {"invalid":[1]}]);
            input["song"] = serde_json::json!({
                "tracks":[{"id":1,"name":"Kept","instrument":7,"mode":"Polyphonic", "volume":0.5,"pan":0.0,"mute":false,
                    "color":color,"future":{"track":1}}],
                "return_busses":[{"id":2,"name":"Return","volume":0.5,"pan":0.0,"color":color,"future":{"bus":1}}]
            });
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let entries: Vec<_> = converted.report().entries().collect();
            for path in [
                "/instruments/0/solo/ignored",
                "/song/tracks/0/future/track",
                "/song/return_busses/0/future/bus",
                "/instruments/0/patch/description/invalid/0",
                "/instruments/0/patch/tags/1/invalid/0",
            ] {
                assert!(
                    entries.iter().any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                    "missing {path}"
                );
            }
            let projection = |source: &str, destination: &str, value: &str| {
                assert!(entries.iter().any(|entry| entry.path().as_str() == source
                    && entry.native_json() == Some(value)
                    && matches!(entry.action(),
                        ReportAction::Exact { destination: crate::conversion::report::ReportDestination::SnapshotField { field } }
                        | ReportAction::Normalized { destination: crate::conversion::report::ReportDestination::SnapshotField { field }, .. }
                        if field.as_str() == destination)), "missing projection {source} -> {destination} = {value}");
            };
            projection(
                "/instruments/0/key_range/0",
                "/instruments/0/performance/key_range/high",
                "100",
            );
            projection(
                "/instruments/0/key_range/1",
                "/instruments/0/performance/key_range/low",
                "20",
            );
            let components = if color.is_array() {
                ["0", "1", "2"]
            } else {
                ["r", "g", "b"]
            };
            for (index, key) in components.iter().enumerate() {
                projection(
                    &format!("/song/tracks/0/color/{key}"),
                    &format!("/tracks/0/instrument/metadata/color/{index}"),
                    &(index + 1).to_string(),
                );
                projection(
                    &format!("/song/return_busses/0/color/{key}"),
                    &format!("/returns/0/metadata/color/{index}"),
                    &(index + 1).to_string(),
                );
            }
            assert_eq!(
                converted.document().data().instruments[0]
                    .performance
                    .key_range
                    .low()
                    .as_u8(),
                20
            );
            assert_eq!(
                converted.document().data().instruments[0]
                    .performance
                    .key_range
                    .high()
                    .as_u8(),
                100
            );
        }
    }
}

#[test]
fn real_transport_object_and_positional_values_have_complete_source_dispositions() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let meter = if positional {
                serde_json::json!([3, 4])
            } else {
                serde_json::json!({"numerator":3,"denominator":4})
            };
            let grid = if positional {
                serde_json::json!([64, 240])
            } else {
                serde_json::json!({"rows":64,"ticks_per_row":240})
            };
            let region = if positional {
                serde_json::json!([0, 1920, true])
            } else {
                serde_json::json!({"start":0,"end":1920,"enabled":true})
            };
            let input = serde_json::json!({"file_type":"project","version":version,"song":{
                "default_tempo":144, "default_time_signature":meter,
                "tempo_changes":[{"tick":0,"bpm":90,"ramp":false},{"tick":960,"bpm":120,"ramp":true}],
                "time_signature_changes":[{"tick":960,"signature":{"numerator":5,"denominator":8}}],
                "row_resolution":grid, "transport_loop":region, "future":{"child":1}
            }});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            converted
                .report()
                .verify_candidate(converted.document())
                .unwrap();
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == "/song/future/child"
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
    }
}

#[test]
fn real_transport_empty_records_and_rejected_compounds_do_not_use_creation_shortcuts() {
    for version in ["1.0", "1.1"] {
        for empty in [serde_json::json!({}), serde_json::json!([])] {
            let input = serde_json::json!({"file_type":"project","version":version,"song":{
                "default_time_signature":empty,"row_resolution":empty,"tempo_changes":[],"time_signature_changes":[]
            }});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            converted
                .report()
                .verify_candidate(converted.document())
                .unwrap();
        }
        let input = serde_json::json!({"file_type":"project","version":version,"song":{
            "default_tempo":{"invalid":[1]},
            "default_time_signature":{"numerator":{"invalid":1},"denominator":4},
            "tempo_changes":{"invalid":[1]},
            "time_signature_changes":[
                {"tick":0,"signature":{"numerator":3,"denominator":4}},
                {"tick":0,"signature":{"numerator":4,"denominator":4}},
                {"tick":"invalid","signature":{}}
            ],
            "transport_loop":{"start":20,"end":10,"enabled":true,"future":{"child":1}},
            "row_resolution":{"rows":{"invalid":1},"ticks_per_row":0}
        }});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        for path in [
            "/song/default_tempo/invalid/0",
            "/song/default_time_signature/numerator/invalid",
            "/song/tempo_changes/invalid/0",
            "/song/transport_loop/start",
            "/song/row_resolution/rows/invalid",
        ] {
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "missing {path}"
            );
        }
    }
}

#[test]
fn actual_rejected_tag_containers_and_owner_pools_report_every_discarded_child() {
    for version in ["1.0", "1.1"] {
        let mut tags = single_instrument_input(version);
        tags["instruments"][0]["patch"]["tags"] = serde_json::json!({"x":{"y":1}});
        for (input, parent, child) in [
            (
                tags,
                "/instruments/0/patch/tags",
                "/instruments/0/patch/tags/x/y",
            ),
            (
                serde_json::json!({"file_type":"project","version":version,"instruments":{"x":1}}),
                "/instruments",
                "/instruments/x",
            ),
            (
                serde_json::json!({"file_type":"project","version":version,"song":{"patterns":{"x":1}}}),
                "/song/patterns",
                "/song/patterns/x",
            ),
        ] {
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            for (path, reason) in [(parent, false), (child, true)] {
                assert!(converted.report().entries().any(|entry| entry.path().as_str() == path
                    && matches!(entry.action(), ReportAction::Omitted { reason: actual } if matches!((actual, reason), (Omission::InvalidValue, false) | (Omission::DependentOmission, true)))), "missing {path}");
            }
        }
    }
}

#[test]
fn actual_send_fields_and_rejected_subtrees_have_complete_source_dispositions() {
    for version in ["1.0", "1.1"] {
        for (sends, child) in [
            (serde_json::json!([]), None),
            (serde_json::json!({"bad":[1]}), Some("/bad/0")),
            (
                serde_json::json!([{"target":2,"level":[1],"enabled":{"bad":true},"pre_fader":false}]),
                Some("/0/level/0"),
            ),
            (
                serde_json::json!([{"target":999,"future":{"bad":1}}]),
                Some("/0/future/bad"),
            ),
            (
                serde_json::json!([{"target":2,"level":0.5,"enabled":true,"pre_fader":false}]),
                None,
            ),
        ] {
            let mut input = single_instrument_input(version);
            input["song"] = serde_json::json!({
                "tracks":[{"id":1,"name":"Track","instrument":7,"mode":"Polyphonic","sends":sends}],
                "return_busses":[{"id":2,"name":"Return"}]
            });
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            if let Some(child) = child {
                let path = format!("/song/tracks/0/sends{child}");
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            )),
                    "missing {path}"
                );
            }
            if sends[0]["level"] == serde_json::json!(0.5) {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(
                            |entry| entry.path().as_str() == "/song/tracks/0/sends/0/level"
                                && entry.native_json() == Some("0.5")
                        )
                );
            }
        }
    }
}

#[test]
fn actual_rejected_rgb_preserves_default_and_disposes_each_source_component() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["song"] = serde_json::json!({"tracks":[{"id":1,"name":"Track","instrument":7,"mode":"Polyphonic","color":{"r":300,"g":2,"b":3}}]});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        for key in ["r", "g", "b"] {
            let path = format!("/song/tracks/0/color/{key}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == "/song/tracks/0/color"
                    && matches!(entry.action(), ReportAction::Normalized { .. })
                    && entry.native_json().is_some())
        );
    }
}

#[test]
fn actual_mod_grid_rgb_empty_bodies_and_rejected_fields_have_explicit_dispositions() {
    for version in ["1.0", "1.1"] {
        for color in [
            serde_json::json!({"r":1,"g":2,"b":3}),
            serde_json::json!([1, 2, 3]),
        ] {
            let input = serde_json::json!({"file_type":"project","version":version,"song":{"mod_graphs":[{
                "id":200,"name":"Grid","color":color,"nodes":{"1":{"MidiCc":{}}},"node_positions":{"1":{}}
            }]}});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let component = if color.is_array() { "0" } else { "r" };
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str()
                        == format!("/song/mod_graphs/0/color/{component}")
                        && entry.native_json() == Some("1"))
            );
            for path in [
                "/song/mod_graphs/0/nodes/1/MidiCc",
                "/song/mod_graphs/0/node_positions/1",
            ] {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && matches!(entry.action(), ReportAction::Normalized { .. })
                            && entry.native_json().is_some())
                );
            }
        }
        for (member, value, child) in [
            ("scope", serde_json::json!([1]), "/scope/0"),
            (
                "color",
                serde_json::json!({"r":300,"g":2,"b":3}),
                "/color/r",
            ),
            (
                "assigned_tracks",
                serde_json::json!({"x":1}),
                "/assigned_tracks/x",
            ),
            (
                "node_positions",
                serde_json::json!([1]),
                "/node_positions/0",
            ),
            (
                "nodes",
                serde_json::json!({"1":{"Macro":{"value":[1]}}}),
                "/nodes/1/Macro/value/0",
            ),
            (
                "nodes",
                serde_json::json!({"1":{"Transport":{"source":[1]}}}),
                "/nodes/1/Transport/source/0",
            ),
            (
                "nodes",
                serde_json::json!({"1":{"Target":{"target":{"Global":"MasterVolume"},"amount":[1],"combine":[1]}}}),
                "/nodes/1/Target/amount/0",
            ),
        ] {
            let mut grid = serde_json::json!({"id":200,"name":"Grid","nodes":{"1":{"Macro":[]}}});
            grid[member] = value;
            let input = serde_json::json!({"file_type":"project","version":version,"song":{"mod_graphs":[grid]}});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let path = format!("/song/mod_graphs/0{child}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "missing {path}"
            );
        }
        let input = serde_json::json!({"file_type":"project","version":version,"song":{"tempo_changes":[{"tick":0,"bpm":90,"ramp":[true]}]}});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        assert!(
            converted
                .report()
                .entries()
                .any(
                    |entry| entry.path().as_str() == "/song/tempo_changes/0/ramp/0"
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )
                )
        );
    }
}

#[test]
fn actual_mod_grid_unit_object_variants_project_their_null_payload_coordinates() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["song"] = serde_json::json!({"tracks":[{"id":1,"name":"Track","instrument":7,"mode":"Polyphonic"}],"mod_graphs":[{
            "id":200,"name":"Grid","scope":{"Track":null},"assigned_tracks":[1],"nodes":{
                "1":{"Transport":{"source":{"Tempo":null}}},
                "2":{"AudioTap":{"source":{"Master":null}}},
                "3":{"Target":{"target":{"Global":{"MasterVolume":null}},"combine":{"Add":null},"amount":0.5}},
                "4":{"Target":{"target":{"Instrument":{"instrument":7,"param":{"Volume":null}}},"amount":0.5}},
                "5":{"Target":{"target":{"Track":{"track":1,"param":{"Pitch":null}}},"amount":0.5}}
            }
        }]});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        for (suffix, expected) in [
            ("/scope/Track", "\"track\""),
            ("/nodes/1/Transport/source/Tempo", "\"tempo\""),
            ("/nodes/3/Target/target/Global/MasterVolume", "\"volume\""),
            ("/nodes/3/Target/combine/Add", "\"add\""),
            (
                "/nodes/4/Target/target/Instrument/param/Volume",
                "\"volume\"",
            ),
            ("/nodes/5/Target/target/Track/param/Pitch", "\"pitch\""),
        ] {
            let path = format!("/song/mod_graphs/0{suffix}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.native_json() == Some(expected)),
                "missing {path} = {expected}"
            );
        }
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str()
                    == "/song/mod_graphs/0/nodes/2/AudioTap/source/Master"
                    && matches!(entry.action(), ReportAction::Normalized { .. })
                    && entry.native_json().is_some())
        );
    }
}

#[test]
fn actual_transport_mod_grid_and_send_default_anchors_cannot_complete_source_leaves() {
    for version in ["1.0", "1.1"] {
        let transport = format!(
            r#"{{"file_type":"project","version":"{version}","song":{{"default_time_signature":[]}}}}"#
        );
        let _normal_transport = prepare_text(&transport).validate().unwrap();
        let path = JsonPointer::parse("/song/default_time_signature".into()).unwrap();
        let mut prepared = prepare_text(&transport);
        prepared
            .traces
            .transport
            .remove_empty_projection_for_test(&path);
        let error = prepared
            .validate()
            .err()
            .expect("transport anchors must not cover the positional empty record");
        assert!(error.to_string().contains(path.as_str()));

        let grid = format!(
            r#"{{"file_type":"project","version":"{version}","song":{{"mod_graphs":[{{"id":200,"name":"Grid","nodes":{{"1":{{"Macro":[]}}}}}}]}}}}"#
        );
        let _normal_grid = prepare_text(&grid).validate().unwrap();
        let path = JsonPointer::parse("/song/mod_graphs/0/nodes/1/Macro".into()).unwrap();
        let mut prepared = prepare_text(&grid);
        prepared.traces.mods.remove_empty_projection_for_test(&path);
        let error = prepared
            .validate()
            .err()
            .expect("Mod Grid anchors must not cover the positional empty record");
        assert!(error.to_string().contains(path.as_str()));

        let mut sends = single_instrument_input(version);
        sends["song"] = serde_json::json!({"tracks":[{"id":1,"name":"Track","instrument":7,"mode":"Polyphonic","sends":[{"target":2}]}],"return_busses":[{"id":2,"name":"Return"}]});
        let _normal_sends = prepare_text(&sends.to_string()).validate().unwrap();
        let path = JsonPointer::parse("/song/tracks/0/sends/0/target".into()).unwrap();
        let mut prepared = prepare_text(&sends.to_string());
        assert_eq!(
            prepared
                .traces
                .sends
                .replace_target_with_default_anchors_for_test(&path),
            3
        );
        let error = prepared
            .validate()
            .err()
            .expect("send default rows must not cover the removed real target");
        assert!(error.to_string().contains(path.as_str()));
    }
}

#[test]
fn actual_non_rejected_default_paths_do_not_gain_invalid_value_omissions() {
    for version in ["1.0", "1.1"] {
        let mut tags = single_instrument_input(version);
        tags["instruments"][0]["patch"]["tags"] = serde_json::json!([5, {"bad":true}]);
        let mut sends = single_instrument_input(version);
        sends["song"] = serde_json::json!({"tracks":[{"id":1,"name":"Track","instrument":7,"mode":"Polyphonic","sends":[{"target":2}]}],"return_busses":[{"id":2,"name":"Return"}]});
        for (input, path) in [
            (tags, "/instruments/0/patch/tags"),
            (
                serde_json::json!({"file_type":"project","version":version,"song":5}),
                "/song",
            ),
            (sends, "/song/tracks/0/sends/0/level"),
        ] {
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidValue
                            }
                        )),
                "false rejection at {path}"
            );
        }
    }
}

fn pattern_input(version: &str) -> serde_json::Value {
    serde_json::json!({"file_type":"project","version":version,"song":{"patterns":[{
        "id":4,"name":"Pattern","length":960,"notes":[{"id":1,"start":0,"duration":null,"pitch":60,"velocity":0.5,"lane":0}],
        "automation":[],"processors":[],"note_graph":null
    }]}})
}

#[test]
fn real_collapsed_empty_expression_preserves_each_default_value_without_claiming_loss() {
    for version in ["1.0", "1.1"] {
        for expression in [
            serde_json::json!({"ghost":false,"accent":null,"gate":null,"probability":null,"vibrato":null}),
            serde_json::json!({"ghost":false,"accent":{"invalid":[1]}}),
        ] {
            let mut input = pattern_input(version);
            input["song"]["patterns"][0]["notes"][0]["expression"] = expression;
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                converted.document().data().patterns[0].notes[0]
                    .expression
                    .is_none()
            );
            let path = "/song/patterns/0/notes/0/expression/ghost";
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.native_json() == Some("null"))
            );
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
        }
    }
}

#[test]
fn real_rejected_note_blocks_and_note_pool_have_complete_discard_decisions() {
    for version in ["1.0", "1.1"] {
        for (field, value, child) in [
            (
                "glide",
                serde_json::json!({"from":{"Unknown":2},"time":25,"interp":"Continuous"}),
                "from/Unknown",
            ),
            (
                "ornament",
                serde_json::json!({"count":3,"spacing":u64::MAX}),
                "count",
            ),
            ("duration", serde_json::json!({"invalid":[1]}), "invalid/0"),
        ] {
            let mut input = pattern_input(version);
            input["song"]["patterns"][0]["notes"][0][field] = value;
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let parent = format!("/song/patterns/0/notes/0/{field}");
            let child = format!("{parent}/{child}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == parent
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidValue
                            }
                        )),
                "missing {parent}"
            );
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == child
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "missing {child}"
            );
        }
        let mut input = pattern_input(version);
        input["song"]["patterns"][0]["notes"] = serde_json::json!({"invalid":[1]});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        assert!(
            converted
                .report()
                .entries()
                .any(
                    |entry| entry.path().as_str() == "/song/patterns/0/notes/invalid/0"
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )
                )
        );
    }
}

#[test]
fn actual_patch_settings_discarded_canvas_and_invalid_values_keep_source_provenance() {
    for version in ["1.0", "1.1"] {
        for settings in [
            serde_json::json!({}),
            serde_json::json!([]),
            serde_json::json!({
                "canvas_size":{"width":800,"height":600},"octave_offset":{"bad":1},"effect_chain_order":{"bad":[1]}
            }),
        ] {
            let mut input = single_instrument_input(version);
            input["instruments"][0]["patch"]["settings"] = settings.clone();
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            if settings.get("canvas_size").is_some() {
                for suffix in [
                    "canvas_size/width",
                    "canvas_size/height",
                    "octave_offset/bad",
                    "effect_chain_order/bad/0",
                ] {
                    let path = format!("/instruments/0/patch/settings/{suffix}");
                    assert!(
                        converted
                            .report()
                            .entries()
                            .any(|entry| entry.path().as_str() == path
                                && matches!(
                                    entry.action(),
                                    ReportAction::Omitted {
                                        reason: Omission::DependentOmission
                                    }
                                )),
                        "missing {path}"
                    );
                }
            }
        }
    }
}

#[test]
fn actual_graph_discarded_modules_and_partial_position_repairs_have_complete_source_rows() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["instruments"][0]["patch"]["modules"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "id":"cnv-1","type":"future_effect","position":{"x":1,"y":2},"parameters":{"mix":0.5}
            }));
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let parent = "/instruments/0/patch/modules/4";
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == parent
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::UnsupportedKind
                        }
                    ))
        );
        for suffix in ["id", "position/x", "parameters/mix"] {
            let path = format!("{parent}/{suffix}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
        for position in [
            serde_json::json!({}),
            serde_json::json!([]),
            serde_json::json!(5),
            serde_json::json!({"x":{"bad":[1]},"y":20}),
        ] {
            let mut input = single_instrument_input(version);
            let module = &mut input["instruments"][0]["patch"]["modules"][0];
            module["position"] = position.clone();
            module["description"] = serde_json::json!({"bad":1});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str()
                        == "/instruments/0/patch/modules/0/description/bad"
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
            if position.is_object() && position.get("y").is_some() {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str()
                            == "/instruments/0/patch/modules/0/position/y"
                            && entry.native_json() == Some("20.0"))
                );
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str()
                            == "/instruments/0/patch/modules/0/position/y"
                            && matches!(entry.action(), ReportAction::Omitted { .. }))
                );
            }
        }
    }
}

#[test]
fn actual_empty_note_configs_positions_and_interval_elements_have_precise_source_rows() {
    for version in ["1.0", "1.1"] {
        for empty in [serde_json::json!({}), serde_json::json!([])] {
            let mut input = pattern_input(version);
            input["song"]["patterns"][0]["processors"] = serde_json::json!([{"Humanize":empty}]);
            input["song"]["note_graphs"] = serde_json::json!([{
                "id":100,"name":"Grid","nodes":{"40":{"ProbabilityGate":empty}},"node_positions":{"40":empty}
            }]);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            for path in [
                "/song/patterns/0/processors/0/Humanize",
                "/song/note_graphs/0/nodes/40/ProbabilityGate",
                "/song/note_graphs/0/node_positions/40",
            ] {
                assert!(converted.report().entries().any(|entry| entry.path().as_str() == path && entry.native_json().is_some()), "missing {path}");
            }
        }
        let mut input = pattern_input(version);
        input["song"]["patterns"][0]["processors"] =
            serde_json::json!([{"Chord":{"intervals":[0,{"bad":[1]},7]}}]);
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str()
                    == "/song/patterns/0/processors/0/Chord/intervals/1/bad/0"
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    ))
        );
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str()
                    == "/song/patterns/0/processors/0/Chord/intervals/2"
                    && entry.native_json() == Some("7"))
        );
    }
}

#[test]
fn actual_return_effect_discard_reports_the_complete_source_value() {
    for version in ["1.0", "1.1"] {
        let input = serde_json::json!({"file_type":"project","version":version,
            "song":{"return_busses":[{"id":0,"name":"Return"}]},
            "global":{"return_bus_effects":[{"id":0,"effects":[{
                "id":"cnv-1","type":"future_effect","position":{"x":0,"y":0},"parameters":{"mix":0.4,"ir_type":"hall"}
            }]}]}
        });
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let path = "/global/return_bus_effects/0/effects/0";
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str() == path
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::UnsupportedKind
                        }
                    ))
        );
        for suffix in ["id", "type", "parameters/mix", "position/x"] {
            let path = format!("{path}/{suffix}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
    }
}

#[test]
fn actual_inline_automation_points_keep_source_fields_and_explicitly_reject_only_bad_values() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let points = if positional {
                serde_json::json!([[0,0.25,{"Step":null}],[1],[2,{"bad":[1]},{"Exponential":-10}]])
            } else {
                serde_json::json!([{"tick":0,"value":0.25,"curve":{"Step":null}}, {"tick":1}, {"tick":2,"value":{"bad":[1]},"curve":{"Exponential":-10}}])
            };
            let mut input = pattern_input(version);
            input["song"]["patterns"][0]["automation"] = serde_json::json!([{"target":{"Track":{"param":{"Volume":null},"track":null}},"points":points}]);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let base = "/song/patterns/0/automation/0/points";
            let curve = if positional { "2" } else { "curve" };
            let value = if positional { "1" } else { "value" };
            let tick = if positional { "0" } else { "tick" };
            for (path, native) in [
                (format!("{base}/0/{curve}/Step"), "\"step\""),
                (format!("{base}/2/{curve}/Exponential"), "-10"),
            ] {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && entry.native_json() == Some(native)),
                    "missing {path}"
                );
            }
            assert!(
                converted
                    .report()
                    .entries()
                    .any(
                        |entry| entry.path().as_str() == format!("{base}/2/{value}/bad/0")
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            )
                    )
            );
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == format!("{base}/2/{tick}")
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str()
                        == "/song/patterns/0/automation/0/target/Track/param/Volume"
                        && entry.native_json() == Some("\"volume\""))
            );
        }
        let mut input = pattern_input(version);
        input["song"]["patterns"][0]["automation"] =
            serde_json::json!([{"target":{"Track":{"param":"Volume"}},"points":[{"tick":0}]}]);
        let _normal = prepare_text(&input.to_string()).validate().unwrap();
        let mut prepared = prepare_text(&input.to_string());
        let path =
            JsonPointer::parse("/song/patterns/0/automation/0/points/0/tick".into()).unwrap();
        assert_eq!(
            prepared
                .traces
                .patterns
                .replace_automation_time_with_default_anchor_for_test(&path),
            1
        );
        let error = prepared
            .validate()
            .err()
            .expect("a missing value's default must not replace the actual source tick");
        assert!(error.to_string().contains(path.as_str()));
    }
}

#[test]
fn actual_extracted_automation_targets_name_native_owner_and_parameter_fields() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["song"] = pattern_input(version)["song"].clone();
        input["song"]["patterns"][0]["automation"] = serde_json::json!([{
            "target":{"Module":{"instrument":7,"module_type":"amplifier","instance":1,"param_id":"level"}},
            "points":[{"tick":0,"value":0.5,"curve":"Linear"}]
        },{"target":{"Global":{"MasterVolume":null}},"points":[{"tick":0}]}]);
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let module = "/song/patterns/0/automation/0/target/Module";
        for suffix in ["instrument", "module_type", "instance"] {
            let path = format!("{module}/{suffix}");
            assert!(converted.report().entries().any(|entry| entry.path().as_str() == path && entry.native_json().is_some()
                && matches!(entry.action(), ReportAction::Normalized {destination: crate::conversion::report::ReportDestination::SnapshotField {field}, ..} if field.as_str().ends_with("/automation/target/node"))), "missing owner {path}");
        }
        assert!(
            converted
                .report()
                .entries()
                .any(
                    |entry| entry.path().as_str() == format!("{module}/param_id")
                        && entry.native_json() == Some("\"level\"")
                )
        );
        assert!(
            converted
                .report()
                .entries()
                .any(|entry| entry.path().as_str()
                    == "/song/patterns/0/automation/1/target/Global/MasterVolume"
                    && entry.native_json() == Some("\"volume\""))
        );
    }
}

#[test]
fn actual_sidechain_source_and_rejected_compounds_have_distinct_dispositions() {
    for version in ["1.0", "1.1"] {
        for target in [
            serde_json::json!(null),
            serde_json::json!(7),
            serde_json::json!(999),
            serde_json::json!({"bad":[1]}),
        ] {
            let mut input = single_instrument_input(version);
            input["instruments"][0]["sidechain_source_id"] = target.clone();
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let path = "/instruments/0/sidechain_source_id";
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path && entry.native_json().is_some())
            );
            if target.is_object() {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == format!("{path}/bad/0")
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            ))
                );
            }
            if target.is_null() {
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && matches!(entry.action(), ReportAction::Omitted { .. }))
                );
            }
        }
    }
}

#[test]
fn actual_arrangement_rejections_do_not_erase_retained_sibling_fields() {
    for version in ["1.0", "1.1"] {
        for (arrangement, lost) in [
            (serde_json::json!({"bad":[1]}), "/song/arrangement/bad/0"),
            (
                serde_json::json!([{"pattern_id":999,"track_id":1,"future":{"bad":1}}]),
                "/song/arrangement/0/future/bad",
            ),
            (
                serde_json::json!([{"pattern_id":4,"track_id":1,"start":0,"transpose":{"bad":[1]},"gain":0.5,"length_override":null,"loop_mode":"repeat"}]),
                "/song/arrangement/0/transpose/bad/0",
            ),
        ] {
            let mut input = single_instrument_input(version);
            input["song"] = pattern_input(version)["song"].clone();
            input["song"]["tracks"] =
                serde_json::json!([{"id":1,"name":"Track","instrument":7,"mode":"Polyphonic"}]);
            input["song"]["arrangement"] = arrangement;
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == lost
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "missing {lost}"
            );
            if lost.contains("transpose") {
                let gain = "/song/arrangement/0/gain";
                assert!(converted.report().entries().any(
                    |entry| entry.path().as_str() == gain && entry.native_json() == Some("0.5")
                ));
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == gain
                            && matches!(entry.action(), ReportAction::Omitted { .. }))
                );
            }
        }
    }
}

#[test]
fn actual_script_rejected_maps_names_and_values_keep_valid_saved_siblings() {
    for version in ["1.0", "1.1"] {
        for (parameters, child) in [
            (serde_json::json!([1]), "/0"),
            (
                serde_json::json!({"Kept":0.75,"bad name":{"bad":[1]}}),
                "/bad name/bad/0",
            ),
            (
                serde_json::json!({"Kept":0.75,"Amount":{"bad":[1]}}),
                "/Amount/bad/0",
            ),
        ] {
            let input = serde_json::json!({"file_type":"project","version":version,"song":{"mod_graphs":[{
                "id":200,"name":"Grid","nodes":{"1":{"Module":{"module_type":synth_core::ModuleType::Script,"params":parameters}}}
            }]}});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let base = "/song/mod_graphs/0/nodes/1/Module/params";
            let lost = format!("{base}{child}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == lost
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "missing {lost}"
            );
            if parameters.is_object() {
                let kept = format!("{base}/Kept");
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == kept
                            && entry.native_json() == Some("0.75"))
                );
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == kept
                            && matches!(
                                entry.action(),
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
fn actual_empty_patch_module_and_connection_arrays_map_to_checked_empty_native_pools() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["instruments"][0]["patch"]["modules"] = serde_json::json!([]);
        input["instruments"][0]["patch"]["connections"] = serde_json::json!([]);
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        for suffix in ["modules", "connections"] {
            let path = format!("/instruments/0/patch/{suffix}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.native_json() == Some("[]")
                        && matches!(entry.action(), ReportAction::Exact { .. })),
                "missing {path}"
            );
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
        }
    }
}

#[test]
fn actual_root_script_empty_saved_maps_use_logical_parameters_without_exposing_state() {
    for version in ["1.0", "1.1"] {
        for kind in [
            synth_core::ModuleType::Script,
            synth_core::ModuleType::AudioScript,
        ] {
            for declared in [false, true] {
                let text = if !declared {
                    ""
                } else if kind == synth_core::ModuleType::AudioScript {
                    "param gain = 0.5\nout_l = gain\nout_r = gain"
                } else {
                    "param gain = 0.5\nout = gain"
                };
                let mut input = single_instrument_input(version);
                input["instruments"][0]["patch"]["modules"].as_array_mut().unwrap().push(serde_json::json!({
                    "id":format!("{}-1",kind.prefix()),"type":kind,"position":{"x":0,"y":0},"scripts":{"1":text},"parameters":{}
                }));
                let converted = prepare_text(&input.to_string()).validate().unwrap();
                let path = "/instruments/0/patch/modules/4/parameters";
                if declared {
                    assert!(converted.report().entries().any(|entry| entry.path().as_str() == path
                        && matches!(entry.action(), ReportAction::Normalized {destination: crate::conversion::report::ReportDestination::ScriptParameter {..}, ..})
                        && entry.native_json().is_some()));
                    assert!(
                        !converted
                            .report()
                            .entries()
                            .any(|entry| entry.path().as_str() == path
                                && matches!(entry.action(), ReportAction::Omitted { .. }))
                    );
                } else {
                    assert!(
                        converted
                            .report()
                            .entries()
                            .any(|entry| entry.path().as_str() == path
                                && matches!(
                                    entry.action(),
                                    ReportAction::Omitted {
                                        reason: Omission::SourceIgnored
                                    }
                                ))
                    );
                    assert!(!converted.report().entries().any(|entry| entry.path().as_str() == path
                        && matches!(entry.action(), ReportAction::Normalized {destination: crate::conversion::report::ReportDestination::ScriptParameter { .. }, ..})));
                }
            }
        }
    }
}

#[test]
fn actual_sampler_object_reference_members_and_missing_node_bodies_have_source_dispositions() {
    for version in ["1.0", "1.1"] {
        for selected in [0, 1] {
            let mut input = single_instrument_input(version);
            input["instruments"][0]["patch"]["modules"].as_array_mut().unwrap().push(serde_json::json!({
                "id":format!("{}-1",synth_core::ModuleType::Sampler.prefix()),"type":synth_core::ModuleType::Sampler,
                "position":{"x":0,"y":0},"parameters":{"sample_select":{"sample_id":selected,"extra":{"bad":[1]}}}
            }));
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let base = "/instruments/0/patch/modules/4";
            let selected_path = format!("{base}/parameters/sample_select/sample_id");
            if selected == 0 {
                let map = converted.document().data().instruments[0]
                    .patch
                    .graph
                    .nodes
                    .iter()
                    .find_map(|node| {
                        if let synth_project_v2::graph::NodeDefinition::Sampler(sampler) =
                            &node.definition
                        {
                            Some(sampler.map)
                        } else {
                            None
                        }
                    })
                    .unwrap();
                let native_map = converted
                    .document()
                    .data()
                    .sampling
                    .maps()
                    .iter()
                    .find(|entry| entry.id() == map)
                    .unwrap();
                assert!(native_map.zones().is_empty());
                let encoded_map = serde_json::to_string(&map).unwrap();
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == selected_path
                            && entry.native_json() == Some(encoded_map.as_str())
                            && matches!(entry.action(), ReportAction::Normalized { .. }))
                );
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str()
                            == format!("{base}/parameters/sample_select/extra/bad/0")
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            ))
                );
            } else {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == base
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::MissingAsset
                                }
                            ))
                );
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == selected_path
                            && matches!(
                                entry.action(),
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
fn actual_note_grid_metadata_tracks_retained_rejected_and_empty_source_values() {
    for version in ["1.0", "1.1"] {
        for description in [serde_json::json!("Gate"), serde_json::json!({"bad":[1]})] {
            let mut input = pattern_input(version);
            input["song"]["note_graphs"] = serde_json::json!([{
                "id":100,"nodes":{"40":{"ProbabilityGate":{}}},
                "node_descriptions":{"40":description},"node_positions":{}
            }]);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let path = "/song/note_graphs/0/node_descriptions/40";
            if description.is_string() {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && entry.native_json() == Some("\"Gate\""))
                );
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && matches!(entry.action(), ReportAction::Omitted { .. }))
                );
            } else {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == format!("{path}/bad/0")
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            ))
                );
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && entry.native_json() == Some("\"\""))
                );
            }
            assert!(
                converted
                    .report()
                    .entries()
                    .any(
                        |entry| entry.path().as_str() == "/song/note_graphs/0/node_positions"
                            && entry.native_json() == Some("[]")
                    )
            );
        }
        for field in ["node_positions", "node_descriptions"] {
            let mut input = pattern_input(version);
            input["song"]["note_graphs"] = serde_json::json!([{
                "id":100,"nodes":{"40":{"ProbabilityGate":{}}},field:[{"bad":1}]
            }]);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let path = format!("/song/note_graphs/0/{field}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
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
                    .any(|entry| entry.path().as_str() == format!("{path}/0/bad")
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
        for pool in ["note_graphs", "mod_graphs"] {
            let mut input = pattern_input(version);
            input["song"][pool] = serde_json::json!([{"id":200,"nodes":{},"node_descriptions":{}}]);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str()
                        == format!("/song/{pool}/0/node_descriptions")
                        && entry.native_json() == Some("[]"))
            );
        }
    }
}

#[test]
fn actual_exponential_string_preserves_curve_kind_and_defaults_only_missing_strength() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let points = if positional {
                serde_json::json!([[0,0.25,"Exponential"],[1,0.5,{"Exponential":{"bad":1}}]])
            } else {
                serde_json::json!([{"tick":0,"value":0.25,"curve":"Exponential"},
                    {"tick":1,"value":0.5,"curve":{"Exponential":{"bad":1}}}])
            };
            let mut input = pattern_input(version);
            input["song"]["patterns"][0]["automation"] = serde_json::json!([{
                "target":{"Track":{"param":"Volume","track":null}},"points":points
            }]);
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let field = if positional { "2" } else { "curve" };
            let base = "/song/patterns/0/automation/0/points";
            let path = format!("{base}/0/{field}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.native_json() == Some("{\"exponential\":0}")
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::SourceRepair,
                                ..
                            }
                        ))
            );
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.native_json() == Some("0")
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::NativeDefault,
                                ..
                            }
                        ))
            );
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str()
                        == format!("{base}/1/{field}/Exponential/bad")
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
            let mut prepared = prepare_text(&input.to_string());
            let source = JsonPointer::parse(path.clone()).unwrap();
            assert_eq!(
                prepared
                    .traces
                    .patterns
                    .remove_automation_curve_source_for_test(&source),
                1
            );
            let error = prepared
                .validate()
                .err()
                .expect("a missing strength default must not cover the actual curve tag");
            assert!(error.to_string().contains(&path));
        }
    }
}

#[test]
fn actual_scalar_graph_description_and_axis_rejections_keep_retained_siblings() {
    for version in ["1.0", "1.1"] {
        for effect_chain in [false, true] {
            let (mut input, path) = if effect_chain {
                (
                    serde_json::json!({"file_type":"project","version":version,
                    "song":{"return_busses":[{"id":0}]},
                    "global":{"return_bus_effects":[{"id":0,"effects":[{
                        "id":"dly-1","type":"delay","parameters":{},
                        "description":5,"position":{"x":false,"y":20}
                    }]}]}}),
                    "/global/return_bus_effects/0/effects/0",
                )
            } else {
                (
                    single_instrument_input(version),
                    "/instruments/0/patch/modules/0",
                )
            };
            let module = input.pointer_mut(path).unwrap();
            module["description"] = serde_json::json!(5);
            module["position"] = serde_json::json!({"x":false,"y":20});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            for field in ["description", "position/x"] {
                let field = format!("{path}/{field}");
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == field
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::InvalidValue
                                }
                            )),
                    "missing rejection for {field}"
                );
            }
            let y = format!("{path}/position/y");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == y && entry.native_json() == Some("20.0"))
            );
            assert!(
                !converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == y
                        && matches!(entry.action(), ReportAction::Omitted { .. }))
            );
        }
    }
}

#[path = "source_law.rs"]
mod source_law;

#[path = "source_law_track_mode.rs"]
mod source_law_track_mode;

#[path = "source_law_owner_losses.rs"]
mod source_law_owner_losses;

#[path = "source_law_instrument_enums.rs"]
mod source_law_instrument_enums;

#[path = "source_law_placement_modes.rs"]
mod source_law_placement_modes;

#[path = "source_law_unit_discriminators.rs"]
mod source_law_unit_discriminators;

#[path = "source_law_foreign_samples.rs"]
mod source_law_foreign_samples;

#[path = "source_law_cable_types.rs"]
mod source_law_cable_types;

#[path = "source_law_automation_windows.rs"]
mod source_law_automation_windows;
