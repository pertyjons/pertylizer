//! Sweep registered travel and closed choices in executable native graphs.
use super::*;
#[path = "../../../synth_project_v2/tests/support/native_configurations.rs"]
mod native_configurations;
use converted_sampler_graph::captured_dsp_source;
use std::collections::BTreeSet;
use synth_core::params::ModuleType;
use synth_project_v2::authoring::{
    parameter_domains::{ParameterDomain, REGISTER, fields},
    parameter_fields::{FieldChange, ParameterOwner},
};

fn baseline(variant: &str) -> Option<ProjectSnapshot> {
    let name = if variant == "wavetable_oscillator" {
        "wavetable_osc"
    } else {
        variant
    };
    let kind: ModuleType = serde_json::from_value(json!(name)).unwrap();
    use ModuleType::*;
    match kind {
        AudioInput | Chorus | Eq | LevelMeter | Limiter | Mixer | Mseg | Noise | Oscilloscope
        | Reverb | SignalMonitor | SpectrumAnalyzer | WavetableOsc => None,
        Amplifier | Envelope | Oscillator | Filter | StereoOutput => {
            Some(captured_dsp_source(&native_dsp::source()))
        }
        ModMatrix | Lfo => Some(captured_dsp_source(&modulation_cases::source())),
        Sampler => {
            let (data, assets) = fixture();
            Some(capture(data, assets))
        }
        Waveshaper | Phaser | Univibe | Flanger | EnsembleChorus | TransientShaper
        | CrossoverSplitter | FrequencyShifter | ModalResonator | BbdDelay | ReverseGateReverb
        | GranularFx | ShimmerReverb | Convolver | PhaseVocoder | SpectralBlur | Vocoder
        | MidSide | TiltEq | Distortion | Delay | Compressor => {
            Some(effect_cases::effect_snapshot(kind))
        }
        _ => Some(voice_cases::voice_snapshot(kind, &json!({}))),
    }
}

fn values(domain: &ParameterDomain, current: &str) -> Vec<String> {
    let mut tokens = vec![current.to_owned()];
    if let (Some(low), Some(high)) = (domain.minimum, domain.maximum) {
        tokens.push(domain.display_token_to_native(&low.to_string()).unwrap());
        if domain.upper_exclusive {
            tokens.push(f32::from_bits(1.0_f32.to_bits() - 1).to_string());
        } else {
            tokens.push(domain.display_token_to_native(&high.to_string()).unwrap());
        }
    }
    for (value, _) in domain.choices().unwrap() {
        tokens.push(value.to_string());
    }
    if (domain.variant, domain.path) == ("lfo", "/rate") {
        tokens.extend(["0.125", "1000", "1000000000"].map(str::to_owned));
    }
    tokens
}

#[test]
fn registered_fields_reach_the_owned_patch_renderer_or_have_an_explicit_refusal() {
    let variants: BTreeSet<_> = REGISTER.iter().map(|domain| domain.variant).collect();
    let tested: Vec<_> = REGISTER
        .iter()
        .filter(|d| d.probe_refusals.is_some())
        .collect();
    let tested_variants: BTreeSet<_> = tested.iter().map(|d| d.variant).collect();
    assert_eq!((tested.len(), tested_variants.len()), (450, 60));
    assert_eq!(
        (
            REGISTER.len() - tested.len(),
            variants.len() - tested_variants.len()
        ),
        (108, 13)
    );
    assert_eq!(
        tested
            .iter()
            .filter(|d| d.probe_refusals.is_some_and(|v| !v.is_empty()))
            .count(),
        44
    );
    for variant in variants {
        let Some(base) = baseline(variant) else {
            let (_, config) = native_configurations::cases()
                .into_iter()
                .find(|(name, _)| *name == variant)
                .unwrap();
            let node = GraphNode {
                id: 1.try_into().unwrap(),
                description: String::new(),
                definition: serde_json::from_str(&json!({variant:config}).to_string()).unwrap(),
            };
            assert!(
                owned_patch::refuses_unavailable_parameter_routes(&node),
                "{variant} needs an executable fixture"
            );
            let modulation = captured_dsp_source(&modulation_cases::source());
            let mut candidate = modulation.document().candidate();
            let source = candidate.instruments[0]
                .patch
                .graph
                .nodes
                .iter_mut()
                .find(|n| {
                    matches!(
                        n.definition,
                        synth_project_v2::graph::NodeDefinition::Lfo(_)
                    )
                })
                .unwrap();
            source.definition = node.definition;
            let snapshot = capture(candidate, modulation.assets().clone());
            assert!(
                matches!(
                    owned_patch::compile(
                        &snapshot,
                        &requests(&snapshot),
                        profile(),
                        limits(),
                        MixPolicy::FloatHeadroom
                    ),
                    Err(owned_patch::Fault::Unsupported {
                        field: "modulation source kind",
                        ..
                    })
                ),
                "{variant} needs a modulation fixture"
            );
            assert!(fields(variant).all(|field| field.probe_refusals.is_none()
                && field.playback_route.starts_with("Unavailable")));
            continue;
        };
        let original = base.document().data();
        let node = original.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .chain(&original.master.effects.nodes)
            .find(|node| ParameterOwner::Native(&node.definition).variant().unwrap() == variant)
            .unwrap_or_else(|| panic!("missing {variant}"));
        let encoded: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&node.definition).unwrap()).unwrap();
        for domain in fields(variant) {
            let current = encoded[variant].pointer(domain.path).unwrap().to_string();
            let mut refusals = Vec::new();
            for token in values(domain, &current) {
                let mut candidate = base.document().candidate();
                let target = candidate.instruments[0]
                    .patch
                    .graph
                    .nodes
                    .iter_mut()
                    .chain(&mut candidate.master.effects.nodes)
                    .find(|n| n.id == node.id)
                    .unwrap();
                FieldChange::new(domain.path, &token)
                    .unwrap()
                    .apply(&mut target.definition)
                    .unwrap();
                let snap = capture(candidate, base.assets().clone());
                let result = owned_patch::compile(
                    &snap,
                    &requests(&snap),
                    profile(),
                    limits(),
                    MixPolicy::FloatHeadroom,
                );
                match result {
                    Ok(program) => assert!(
                        render(&program, 256).iter().all(|value| value.is_finite()),
                        "{variant}{} {token}",
                        domain.path
                    ),
                    Err(err) => {
                        assert!(
                            domain.probe_refusals.unwrap().contains(&token.as_str()),
                            "unexpected refusal for {variant}{} {token}: {err}",
                            domain.path
                        );
                        if !refusals.contains(&token) {
                            refusals.push(token);
                        }
                    }
                }
            }
            assert_eq!(
                refusals,
                domain.probe_refusals.unwrap(),
                "{variant}{}",
                domain.path
            );
        }
    }
}
