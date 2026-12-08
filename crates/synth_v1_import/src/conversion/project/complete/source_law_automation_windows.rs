//! Falsifier: extracted automation loses an occurrence retained by the pattern
//! arrangement after an explicit best-effort start/length repair.
use super::*;
use serde_json::{Value, json};

fn input(version: &str) -> Value {
    let mut input = pattern_input(version);
    input["song"]["tracks"] = json!([{"id":0,"name":"Host","instrument":null,"mode":"Polyphonic"}]);
    input["song"]["patterns"][0]["automation"] = json!([
        {"target":{"Track":{"param":"Volume"}},"points":[[0,0.25,"Linear"]]},
        {"target":{"Track":{"param":"Volume"}},"points":[[0,0.75,"Step"]]},
        {"target":{"Global":"MasterVolume"},"points":[[0,0.5,"Linear"]]}
    ]);
    input["song"]["arrangement"] = json!([{"pattern_id":4,"track_id":0,"start":0}]);
    input
}

fn occurrence(start: Option<Value>, length: Option<Value>, positional: bool) -> Value {
    if positional {
        return if let Some(start) = start {
            json!([
                4,
                0,
                start,
                0.0,
                1.0,
                length.unwrap_or(Value::Null),
                "repeat"
            ])
        } else {
            json!([4, 0])
        };
    }
    let mut value = json!({"pattern_id":4,"track_id":0});
    if let Some(start) = start {
        value["start"] = start;
    }
    if let Some(length) = length {
        value["length_override"] = length;
    }
    value
}

#[test]
fn extracted_automation_uses_the_same_repaired_window_as_the_retained_pattern() {
    use synth_project_v2::timeline::Placement;
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            for (start, length, repaired_start) in [
                (None, None, 0),
                (Some(json!("bad")), None, 0),
                (Some(Value::Null), None, 0),
                (Some(json!({"unexpected":[1]})), None, 0),
                (Some(json!(960)), Some(json!("bad")), 960),
                (Some(json!(960)), Some(json!({"unexpected":[1]})), 960),
            ] {
                let mut baseline_source = input(version);
                baseline_source["song"]["arrangement"][0] =
                    occurrence(Some(json!(repaired_start)), None, positional);
                let baseline = prepare_text(&baseline_source.to_string())
                    .validate()
                    .unwrap();
                assert_eq!(baseline.document().data().placements.len(), 4);
                let mut source = baseline_source;
                source["song"]["arrangement"][0] = occurrence(start, length, positional);
                let converted = prepare_text(&source.to_string()).validate().unwrap();
                let placements = &converted.document().data().placements;
                assert_eq!(placements.len(), 4, "lost repaired occurrence: {version}");
                let Placement::Pattern(pattern) = &placements[0] else {
                    panic!("pattern")
                };
                for placement in &placements[1..] {
                    let Placement::Automation(automation) = placement else {
                        panic!("automation")
                    };
                    assert_eq!(automation.start, pattern.start);
                    assert_eq!(automation.length_override, pattern.length_override);
                    assert_eq!(automation.loop_mode, pattern.loop_mode);
                }
                assert_eq!(converted.document(), baseline.document());
                assert!(
                    !converted
                        .report()
                        .entries()
                        .any(|row| row.path().as_str() == "/song/arrangement/0"
                            && matches!(row.action(), ReportAction::Omitted { .. })),
                    "retained placement cannot be wholly omitted"
                );
            }
        }
    }
}

#[test]
fn extracted_windows_keep_valid_zero_absent_wide_and_overflow_decisions() {
    use synth_project_v2::timeline::Placement;
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            for (start, length) in [
                (0, None),
                (960, Some(1920)),
                (u64::from(u32::MAX) + 1, Some(960)),
                (u64::MAX, Some(0)),
            ] {
                let mut source = input(version);
                source["song"]["arrangement"][0] = occurrence(
                    Some(json!(start)),
                    length.map(|value| json!(value)),
                    positional,
                );
                let converted = prepare_text(&source.to_string()).validate().unwrap();
                assert_eq!(converted.document().data().placements.len(), 4);
                for placement in &converted.document().data().placements {
                    let (at, span) = match placement {
                        Placement::Pattern(value) => (value.start, value.length_override),
                        Placement::Automation(value) => (value.start, value.length_override),
                    };
                    assert_eq!(at.as_u64(), start);
                    assert_eq!(span.map(synth_project_v2::notes::TickSpan::as_u64), length);
                }
            }
            let mut source = input(version);
            source["song"]["arrangement"][0] = occurrence(Some(json!(u64::MAX)), None, positional);
            let converted = prepare_text(&source.to_string()).validate().unwrap();
            let placements = &converted.document().data().placements;
            assert_eq!(placements.len(), 1);
            let Placement::Automation(generated) = &placements[0] else {
                panic!("generated fixed target")
            };
            assert_eq!(generated.start.as_u64(), 0);
            assert_eq!(generated.length_override.unwrap().as_u64(), 0);
            assert!(converted.report().entries().any(|row| row.path().as_str()
                == "/song/arrangement/0"
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: crate::conversion::report::Omission::InvalidTopology
                    }
                )));
        }
    }
}
