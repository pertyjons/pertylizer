//! The native socket table agrees with the V1 catalogue and voice metadata.
use std::collections::BTreeSet;

use serde_json::json;
use synth_core::ModuleType;
use synth_project_v2::{authoring::presentation, format::LegacyProjectVersion};
use synth_v1_import::conversion::{
    catalogue::Catalogue, project::output_source::source_voice_descriptor,
};

fn kind(variant: &str) -> ModuleType {
    let kind = match variant {
        "wavetable_oscillator" => "wavetable_osc",
        other => other,
    };
    serde_json::from_value(json!(kind)).unwrap()
}

fn typed() -> impl Iterator<Item = &'static presentation::ModulePresentation> {
    presentation::modules().filter(|module| module.variant != "script")
}

fn tag(value: impl std::fmt::Debug) -> String {
    format!("{value:?}")
}

fn sockets(variant: &str) -> BTreeSet<(String, String, String)> {
    presentation::ports(variant)
        .iter()
        .map(|port| (port.key.to_owned(), tag(port.direction), tag(port.signal)))
        .collect()
}

#[test]
fn every_type_has_the_catalogues_sockets() {
    let catalogue = Catalogue::builtin().unwrap();
    let mut compared = 0;
    for module in typed() {
        let source = catalogue
            .module(LegacyProjectVersion::V1_1, kind(module.variant))
            .unwrap();
        let mut expected: BTreeSet<_> = source
            .ports()
            .map(|port| {
                (
                    port.name().as_str().to_owned(),
                    tag(port.direction()),
                    tag(port.port_type()),
                    tag(port.value_domain()),
                )
            })
            .collect();
        if matches!(module.variant, "granular_osc" | "sampler") {
            for key in ["out_l", "out_r"] {
                expected.insert((key.into(), "Output".into(), "Audio".into(), "Audio".into()));
            }
        }
        let ports = presentation::ports(module.variant);
        let found: BTreeSet<_> = ports
            .iter()
            .map(|port| {
                (
                    port.key.to_owned(),
                    tag(port.direction),
                    tag(port.signal),
                    tag(port.domain),
                )
            })
            .collect();
        assert_eq!(
            found.len(),
            ports.len(),
            "{} repeats a socket",
            module.variant
        );
        assert_eq!(found, expected, "{}", module.variant);
        compared += ports.len();
    }
    assert_eq!(compared, 204);
    for (variant, _) in presentation::all_ports() {
        assert!(presentation::module(variant).is_some(), "{variant}");
    }
}

#[test]
fn voice_metadata_agrees_on_names_directions_and_signals() {
    let mut compared = 0;
    for module in typed() {
        let Some(descriptor) =
            source_voice_descriptor(LegacyProjectVersion::V1_1, kind(module.variant))
        else {
            continue;
        };
        let mut expected: BTreeSet<_> = descriptor
            .ports()
            .iter()
            .map(|port| {
                (
                    port.name().as_str().to_owned(),
                    tag(port.direction()),
                    tag(port.signal()),
                )
            })
            .collect();
        if matches!(module.variant, "granular_osc" | "sampler") {
            for key in ["out_l", "out_r"] {
                expected.insert((key.into(), "Output".into(), "Audio".into()));
            }
        }
        assert_eq!(sockets(module.variant), expected, "{}", module.variant);
        compared += 1;
    }
    assert_eq!(compared, 43);
}
