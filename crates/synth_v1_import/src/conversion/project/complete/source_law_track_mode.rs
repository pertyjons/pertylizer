//! Falsifiers: valid V1 mode shapes fail, track mode changes instance allocation,
//! or an invalid required mode silently defaults instead of omitting its owner.
use super::*;
use crate::conversion::report::ReportDestination;
use serde_json::{Value, json};
use synth_project_v2::document::{AllocationMode, Track};

fn track_row(mode: Value, positional: bool) -> Value {
    if positional {
        json!([
            17,
            "Host",
            "",
            7,
            0.75,
            -0.25,
            false,
            false,
            [12, 34, 56],
            mode,
            []
        ])
    } else {
        json!({"id":17,"name":"Host","description":"","instrument":7,
            "volume":0.75,"pan":-0.25,"mute":false,"solo":false,
            "color":{"r":12,"g":34,"b":56},"mode":mode,"sends":[]})
    }
}
fn has_transfer(
    converted: &ValidatedProjectConversion,
    path: &str,
    original: &str,
    expected: &Value,
) -> bool {
    converted.report().entries().any(|entry| {
        let correct_destination = matches!(entry.action(),
            ReportAction::Normalized {
                reason: Normalization::SourceType,
                destination: ReportDestination::SnapshotField { field }, ..
            } if field.as_str() == "/tracks/0/instrument");
        entry.path().as_str() == path
            && entry.original() == Some(original)
            && entry
                .native_json()
                .map(|raw| serde_json::from_str::<Value>(raw).unwrap())
                .as_ref()
                == Some(expected)
            && correct_destination
    })
}

#[test]
fn polyphonic_track_mode_keeps_the_instances_authored_allocation_through_complete_conversion() {
    for version in ["1.0", "1.1"] {
        for (allocation, expected) in [
            ("Polyphonic", AllocationMode::Polyphonic),
            ("Mono", AllocationMode::Mono),
            ("Legato", AllocationMode::Legato),
            ("Unison", AllocationMode::Unison),
        ] {
            for positional in [false, true] {
                for raw_mode in [json!("Polyphonic"), json!({"Polyphonic":null})] {
                    let mut input = single_instrument_input(version);
                    input["instruments"][0]["allocation_mode"] = json!(allocation);
                    input["song"] = json!({"tracks":[track_row(raw_mode.clone(), positional)]});
                    let converted = prepare_text(&input.to_string()).validate().unwrap();
                    let data = converted.document().data();
                    assert_eq!(data.instruments.len(), 1);
                    assert_eq!(data.instruments[0].performance.allocation_mode, expected);
                    let [Track::Instrument(track)] = data.tracks.as_slice() else {
                        panic!("source Polyphonic is a native event-bearing track");
                    };
                    assert_eq!(track.instrument, Some(data.instruments[0].id));
                    let native = serde_json::to_value(converted.document()).unwrap();
                    let expected_track = native.pointer("/tracks/0/instrument").unwrap();
                    let path = if positional {
                        "/song/tracks/0/9"
                    } else {
                        "/song/tracks/0/mode"
                    };
                    assert!(has_transfer(
                        &converted,
                        path,
                        &raw_mode.to_string(),
                        expected_track
                    ));
                    if raw_mode.is_object() {
                        assert!(has_transfer(
                            &converted,
                            &format!("{path}/Polyphonic"),
                            "null",
                            expected_track
                        ));
                    }
                    let has_omission = converted.report().entries().any(|entry| {
                        entry.path().as_str().starts_with(path)
                            && matches!(entry.action(), ReportAction::Omitted { .. })
                    });
                    assert!(!has_omission);
                }
            }
        }
    }
}

#[test]
fn invalid_required_track_mode_omits_only_that_track_without_defaulting_instance_allocation() {
    for version in ["1.0", "1.1"] {
        for mode in [
            None,
            Some(Value::Null),
            Some(json!("Mono")),
            Some(json!({"Polyphonic":125})),
            Some(json!({"Unknown":null})),
        ] {
            let mut invalid = track_row(json!("Polyphonic"), false);
            if let Some(raw) = &mode {
                invalid["mode"] = raw.clone();
            } else {
                invalid.as_object_mut().unwrap().remove("mode");
            }
            let mut valid = track_row(json!("Polyphonic"), false);
            valid["id"] = json!(18);
            valid["name"] = json!("Retained sibling");
            let mut input = single_instrument_input(version);
            input["instruments"][0]["allocation_mode"] = json!("Legato");
            input["song"] = json!({"tracks":[invalid, valid]});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let data = converted.document().data();
            assert_eq!(data.instruments.len(), 1);
            assert_eq!(
                data.instruments[0].performance.allocation_mode,
                AllocationMode::Legato
            );
            let [Track::Instrument(track)] = data.tracks.as_slice() else {
                panic!("only the valid sibling track survives");
            };
            assert_eq!(track.metadata.name, "Retained sibling");
            assert_eq!(track.instrument, Some(data.instruments[0].id));
            let expected_source = input["song"]["tracks"][0].to_string();
            let owner_omission = converted.report().entries().any(|entry| {
                entry.path().as_str() == "/song/tracks/0"
                    && entry.original() == Some(expected_source.as_str())
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidTopology
                        }
                    )
            });
            assert!(owner_omission);
            if let Some(raw) = mode {
                let (path, leaf) = if let Some(object) = raw.as_object() {
                    let (tag, value) = object.iter().next().unwrap();
                    (format!("/song/tracks/0/mode/{tag}"), value)
                } else {
                    ("/song/tracks/0/mode".into(), &raw)
                };
                let original = leaf.to_string();
                let mode_omission = converted.report().entries().any(|entry| {
                    entry.path().as_str() == path
                        && entry.original() == Some(original.as_str())
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )
                });
                assert!(mode_omission);
            }
        }
    }
}

#[test]
fn duplicate_track_owners_all_lose_their_leaves_without_hiding_valid_siblings() {
    for version in ["1.0", "1.1"] {
        let first = track_row(json!("Polyphonic"), false);
        let mut second = first.clone();
        second["name"] = json!("Same ID, different data");
        let mut retained = first.clone();
        retained["id"] = json!(18);
        retained["name"] = json!("Retained sibling");
        let mut input = single_instrument_input(version);
        input["song"] = json!({"tracks":[first, second, retained]});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let data = converted.document().data();
        let [Track::Instrument(track)] = data.tracks.as_slice() else {
            panic!("duplicate identities have no winner");
        };
        assert_eq!(track.metadata.name, "Retained sibling");
        assert_eq!(track.instrument, Some(data.instruments[0].id));
        for index in [0, 1] {
            let path = format!("/song/tracks/{index}");
            let original = input["song"]["tracks"][index].to_string();
            let omitted = converted.report().entries().any(|entry| {
                entry.path().as_str() == path
                    && entry.original() == Some(original.as_str())
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidIdentity
                        }
                    )
            });
            assert!(omitted);
            for (suffix, original) in [
                ("name", input["song"]["tracks"][index]["name"].to_string()),
                ("mode", "\"Polyphonic\"".into()),
                ("color/b", "56".into()),
            ] {
                let leaf = format!("{path}/{suffix}");
                let omitted = converted.report().entries().any(|entry| {
                    entry.path().as_str() == leaf
                        && entry.original() == Some(original.as_str())
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )
                });
                assert!(omitted);
            }
        }
        let false_loss = converted.report().entries().any(|entry| {
            entry.path().as_str().starts_with("/song/tracks/2/")
                && !entry.path().as_str().ends_with("/solo")
                && matches!(entry.action(), ReportAction::Omitted { .. })
        });
        assert!(!false_loss);
    }
}
