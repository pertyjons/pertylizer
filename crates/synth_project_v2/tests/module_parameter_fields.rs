//! External V1 field map checked against actual V2 serialized configurations.
//! This proves addresses, not value conversion, default reconstruction or audio.
#[path = "support/native_configurations.rs"]
mod native_configurations;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use synth_core::params::{AntiAliasMode, FmMode, PlayDirection, SamplerPlayMode, Waveform};
use synth_project_v2::graph::NodeDefinition;

fn mapping() -> Value {
    serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/module-parameter-fields.json"
    ))
    .unwrap()
}
fn tagged_cases() -> BTreeMap<String, Value> {
    let mut result: BTreeMap<_, _> = native_configurations::cases()
        .into_iter()
        .map(|(kind, value)| {
            let kind = if kind == "wavetable_oscillator" {
                "wavetable_osc"
            } else {
                kind
            };
            (kind.to_owned(), value)
        })
        .collect();
    result.insert("oscillator".into(), json!({
        "waveform": Waveform::default(), "frequency":440.0,"detune":0.0,"octave":0.0,
        "pulse_width":0.5,"level":0.75,"phase":0.25,"fm_mode":FmMode::default(),
        "fm_amount":0.25,"unison_voices":3,"unison_detune":12.5,"unison_spread":0.625,
        "unison_phase_random":0.375,"cross_mod_amount":0.125,"anti_alias":AntiAliasMode::default(),"glide_time":0.125
    }));
    result.insert(
        "amplifier".into(),
        json!({"level":0.5,"pan":-0.25,"cv_bipolar":true}),
    );
    result.insert("sampler".into(), json!({
        "map":"1","pitch_tracking":true,"level":0.75,"play_mode":SamplerPlayMode::default(),
        "direction":PlayDirection::default(),"velocity_sensitivity":0.5,"fine_tune":-3.5,"start_offset":0.125
    }));
    result.insert("mod_matrix".into(), json!({
        "grid_size":"Grid1x1","slots":(0..16).map(|position|json!({
            "position":position,"source":null,"destination":null,"amount":-0.25,"enabled":false,"script":null
        })).collect::<Vec<_>>()
    }));
    // Both domains share one canonical variant. Dynamic knob values are a known
    // gap in the default-module schema, separate from its static parameter keys.
    for kind in ["script", "audio_script"] {
        result.insert(kind.into(), json!({
            "version":2,"domain":if kind == "script" {"control"} else {"audio_mono"},
            "source":"param knob = 0.25\nout = knob","state":"1","parameter_state":{"history":{"next":"1","entries":[{"name":"knob","id":"0"}]},"values":[{"id":"0","value":0.375}]},
            "bindings":{"rows":[]}
        }));
    }
    // Supply declaration order opposite to the fixed domain roles. The checked
    // types must restore their own canonical role order before pointer lookup.
    result.get_mut("mseg").unwrap()["segments"]
        .as_array_mut()
        .unwrap()
        .reverse();
    result.get_mut("mod_matrix").unwrap()["slots"]
        .as_array_mut()
        .unwrap()
        .reverse();
    result
}
fn serialized_cases() -> BTreeMap<String, Value> {
    tagged_cases()
        .into_iter()
        .map(|(kind, fields)| {
            let variant = match kind.as_str() {
                "audio_script" => "script",
                "wavetable_osc" => "wavetable_oscillator",
                other => other,
            };
            let definition: NodeDefinition =
                serde_json::from_str(&json!({variant:fields}).to_string()).unwrap();
            let saved = serde_json::to_value(definition).unwrap();
            (kind, saved)
        })
        .collect()
}
fn leaves(value: &Value, path: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (key, value) in fields {
                leaves(value, &format!("{path}/{key}"), out);
            }
        }
        Value::Array(values) if !values.is_empty() => {
            for (index, value) in values.iter().enumerate() {
                leaves(value, &format!("{path}/{index}"), out);
            }
        }
        _ => {
            out.insert(path.to_owned());
        }
    }
}
fn check_fields(map: &Value, cases: &BTreeMap<String, Value>) -> Result<(), String> {
    let mut visited = BTreeSet::new();
    for (kind, entry) in map["modules"].as_object().ok_or("missing module map")? {
        if entry["disposition"] != "retained" && entry["disposition"] != "observation" {
            continue;
        }
        let saved = cases
            .get(kind)
            .ok_or_else(|| format!("missing real serialized case: {kind}"))?;
        let variant = entry["v2_variant"].as_str().ok_or("missing V2 variant")?;
        let fields = saved
            .get(variant)
            .ok_or_else(|| format!("{kind}: wrong canonical variant {variant}"))?;
        visited.insert(kind.clone());
        let mut covered = BTreeSet::new();
        let params = entry["parameters"]
            .as_object()
            .ok_or("missing parameters")?;
        let pointers = params
            .values()
            .flat_map(|p| p["targets"].as_array().unwrap())
            .chain(
                entry["generated_fields"]
                    .as_array()
                    .ok_or("missing generated fields")?,
            )
            .chain(
                entry["outside_static_keys"]
                    .as_array()
                    .ok_or("missing outside-static-key fields")?,
            );
        for pointer in pointers {
            let pointer = pointer.as_str().ok_or("non-string pointer")?;
            let value = fields
                .pointer(pointer)
                .ok_or_else(|| format!("{kind}: missing serialized target {pointer}"))?;
            leaves(value, pointer, &mut covered);
        }
        let mut actual = BTreeSet::new();
        leaves(fields, "", &mut actual);
        if actual != covered {
            return Err(format!(
                "{kind}: uncovered serialized fields: {:?}",
                actual.difference(&covered).collect::<Vec<_>>()
            ));
        }
    }
    if visited != cases.keys().cloned().collect() {
        return Err("retained map and actual serialized cases differ".into());
    }
    for (kind, gap) in map["known_source_gaps"]
        .as_object()
        .ok_or("missing schema gaps")?
    {
        let variant = map["modules"][kind]["v2_variant"]
            .as_str()
            .ok_or("missing gap variant")?;
        let fields = &cases.get(kind).ok_or("missing gap case")?[variant];
        for role in ["value_target", "identity_target"] {
            let pointer = gap[role].as_str().ok_or("missing gap address")?;
            if fields.pointer(pointer).is_none() {
                return Err(format!("{kind}: missing schema-gap address {pointer}"));
            }
        }
    }
    Ok(())
}

#[test]
fn every_retained_parameter_address_exists_and_accounts_for_the_serialized_shape() {
    check_fields(&mapping(), &serialized_cases()).unwrap();
}

#[test]
fn missing_target_field_is_a_real_failure() {
    let mut map = mapping();
    map["modules"]["noise"]["parameters"]["level"]["targets"] = json!(["/not_a_real_field"]);
    assert!(
        check_fields(&map, &serialized_cases())
            .unwrap_err()
            .contains("missing serialized target")
    );
}

#[test]
fn deleted_and_added_canonical_fields_are_real_failures() {
    let mut cases = serialized_cases();
    assert!(
        cases
            .get_mut("noise")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .get_mut("noise")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("level")
            .is_some()
    );
    assert!(
        check_fields(&mapping(), &cases)
            .unwrap_err()
            .contains("missing serialized target")
    );
    let mut cases = serialized_cases();
    cases.get_mut("noise").unwrap()["noise"]["new_authored_field"] = json!(0.5);
    assert!(
        check_fields(&mapping(), &cases)
            .unwrap_err()
            .contains("uncovered serialized fields")
    );
}

#[test]
fn a_missing_retained_configuration_case_is_a_real_failure() {
    let mut cases = serialized_cases();
    cases.remove("sampler");
    assert!(
        check_fields(&mapping(), &cases)
            .unwrap_err()
            .contains("missing real serialized case")
    );
}

#[test]
fn a_wrong_canonical_variant_is_a_real_failure() {
    let mut map = mapping();
    map["modules"]["noise"]["v2_variant"] = json!("amplifier");
    assert!(
        check_fields(&map, &serialized_cases())
            .unwrap_err()
            .contains("wrong canonical variant")
    );
}

#[test]
fn segment_and_matrix_array_selectors_name_checked_fixed_roles() {
    let cases = serialized_cases();
    for (kind, collection, role) in [
        ("mseg", "segments", "slot"),
        ("mod_matrix", "slots", "position"),
    ] {
        let entries = cases[kind][kind][collection].as_array().unwrap();
        assert_eq!(entries.len(), 16);
        for (position, entry) in entries.iter().enumerate() {
            assert_eq!(entry[role], json!(position));
        }
    }
}

#[test]
fn dynamic_schema_gap_addresses_require_real_history_and_value_fields() {
    let cases = serialized_cases();
    for kind in ["script", "audio_script"] {
        let fields = &cases[kind]["script"]["parameter_state"];
        assert_eq!(fields["history"]["entries"][0]["name"], json!("knob"));
        assert_eq!(
            fields["history"]["entries"][0]["id"],
            fields["values"][0]["id"]
        );
        assert_eq!(fields["values"][0]["value"], json!(0.375));
    }
    let mut map = mapping();
    map["known_source_gaps"]["script"]["value_target"] = json!("/missing_values");
    assert!(
        check_fields(&map, &cases)
            .unwrap_err()
            .contains("missing schema-gap address")
    );
}
