//! Registered defaults agree with V1 catalogue constructors for all 71 non-reference kinds.
#[path = "../../synth_project_v2/tests/support/native_configurations.rs"]
mod native_configurations;

use std::collections::BTreeMap;

use serde_json::{Value, json};
use synth_core::params::ModuleType;
use synth_project_v2::{
    authoring::{
        parameter_domains,
        parameter_fields::FieldChange,
        presentation::{filter, lfo, oscillator_preset},
    },
    choices::{AntiAliasMode, FmMode, PlayDirection, SamplerPlayMode, Waveform},
    format::LegacyProjectVersion,
    graph::NodeDefinition,
};
use synth_v1_import::{
    authoring::native_parameters::convert_native_parameters, conversion::catalogue::Catalogue,
};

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
    result.insert(
        "oscillator".into(),
        json!({
            "waveform": Waveform::default(), "frequency": 440.0, "detune": 0.0, "octave": 0.0,
            "pulse_width": 0.5, "level": 0.75, "phase": 0.25, "fm_mode": FmMode::default(),
            "fm_amount": 0.25, "unison_voices": 3, "unison_detune": 12.5, "unison_spread": 0.625,
            "unison_phase_random": 0.375, "cross_mod_amount": 0.125,
            "anti_alias": AntiAliasMode::default(), "glide_time": 0.125
        }),
    );
    result.insert(
        "amplifier".into(),
        json!({"level": 0.5, "pan": -0.25, "cv_bipolar": true}),
    );
    result.insert(
        "sampler".into(),
        json!({
            "map": "1", "pitch_tracking": true, "level": 0.75, "play_mode": SamplerPlayMode::default(),
            "direction": PlayDirection::default(), "velocity_sensitivity": 0.5,
            "fine_tune": -3.5, "start_offset": 0.125
        }),
    );
    result.insert(
        "mod_matrix".into(),
        json!({
            "grid_size": "Grid1x1", "slots": (0..16).map(|position| json!({
                "position": position, "source": null, "destination": null,
                "amount": -0.25, "enabled": false, "script": null
            })).collect::<Vec<_>>()
        }),
    );
    result
}

fn serialized_cases() -> BTreeMap<String, Value> {
    tagged_cases()
        .into_iter()
        .map(|(kind, fields)| {
            let variant = match kind.as_str() {
                "wavetable_osc" => "wavetable_oscillator",
                other => other,
            };
            let definition: NodeDefinition =
                serde_json::from_str(&json!({variant: fields}).to_string()).unwrap();
            let encoded = serde_json::to_value(definition).unwrap();
            (kind, encoded)
        })
        .collect()
}

fn defaulted(variant: &str, saved: &Value) -> NodeDefinition {
    let mut node: NodeDefinition = serde_json::from_value(saved.clone()).unwrap();
    for field in parameter_domains::fields(variant) {
        let Some(token) = field.default_value else {
            continue;
        };
        FieldChange::new(field.path, token)
            .unwrap()
            .apply(&mut node)
            .unwrap_or_else(|e| panic!("{variant}{} = {token}: {e}", field.path));
    }
    node
}

#[test]
fn registered_defaults_rebuild_creation_presets_and_catalogue_constructors() {
    let catalogue = Catalogue::builtin().unwrap();
    let mut compared = 0;
    for (kind, saved) in serialized_cases() {
        let variant = match kind.as_str() {
            "wavetable_osc" => "wavetable_oscillator",
            other => other,
        };
        let node = defaulted(variant, &saved);
        let expected = match kind.as_str() {
            "filter" => NodeDefinition::Filter(filter::creation_preset().unwrap()),
            "lfo" => NodeDefinition::Lfo(lfo::creation_preset().unwrap()),
            "oscillator" => NodeDefinition::Oscillator(oscillator_preset().unwrap()),
            "sampler" | "mod_matrix" => continue,
            _ => {
                let module: ModuleType = serde_json::from_value(json!(kind)).unwrap();
                let source = catalogue
                    .module(LegacyProjectVersion::V1_1, module)
                    .unwrap();
                convert_native_parameters(1.try_into().unwrap(), module, source.constructor())
                    .unwrap()
            }
        };
        assert_eq!(node, expected, "{kind}");
        compared += 1;
    }
    assert_eq!(compared, 71);
}
