//! Falsifier: known V1 hosted type rejection lacks its exact edge warning,
//! or qualification changes authored data, replay or partial reports.
use super::*;
use serde_json::{Value, json};
use synth_core::{ModuleType, PortDirection};
const CAPABILITY: &str = "v1_mod_grid_hosted_cable_types_rejected";

fn input(version: &str, source: ModuleType, target: ModuleType, target_port: &str) -> Value {
    json!({"file_type":"project","version":version,"song":{"mod_graphs":[{
        "id":200,"name":"Cable","scope":"Global","assigned_tracks":[],"nodes":{
            "0":{"Module":{"module_type":source,"params":{}}},
            "1":{"Module":{"module_type":target,"params":{}}},
            "2":{"Target":{"target":{"Global":"MasterVolume"},"amount":1.0}}
        },"connections":[
            {"from":0,"from_port":"out","to":1,"to_port":target_port},
            {"from":1,"from_port":"out","to":2,"to_port":"in"}
        ]
    }]}})
}
fn has_warning(report: &ConversionReport, path: &str) -> bool {
    report.entries().any(|row| {
        row.path().as_str() == path
            && matches!(row.action(),
        ReportAction::Unqualified { capability, .. } if capability.as_str() == CAPABILITY)
    })
}
#[test]
fn incompatible_hosted_cable_has_its_exact_warning_and_retains_authored_endpoints() {
    for version in ["1.0", "1.1"] {
        let prepared = prepare_text(
            &input(
                version,
                ModuleType::Oscillator,
                ModuleType::Envelope,
                "gate",
            )
            .to_string(),
        );
        let catalogue = Catalogue::builtin().unwrap();
        let oscillator = catalogue
            .module(prepared.capture.primary().version(), ModuleType::Oscillator)
            .unwrap();
        let envelope = catalogue
            .module(prepared.capture.primary().version(), ModuleType::Envelope)
            .unwrap();
        let output = oscillator
            .ports()
            .find(|port| {
                port.name().as_str() == "out" && *port.direction() == PortDirection::Output
            })
            .unwrap();
        let input = envelope
            .ports()
            .find(|port| {
                port.name().as_str() == "gate" && *port.direction() == PortDirection::Input
            })
            .unwrap();
        assert!(!output.port_type().can_drive(*input.port_type()));
        let converted = prepared.validate().unwrap();
        let graph = converted.document().data().mod_grids[0].data();
        assert_eq!(graph.edges.len(), 2);
        let edge = &graph.edges[0];
        assert_eq!(edge.from.node, graph.nodes[0].id);
        assert_eq!(edge.to.node, graph.nodes[1].id);
        assert_eq!(edge.from.port.as_str(), "out");
        assert_eq!(edge.to.port.as_str(), "gate");
        assert!(converted.report().entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/connections/0"
            && matches!(row.action(), ReportAction::Unqualified { capability, owner }
                if capability.as_str() == CAPABILITY && matches!(owner,
                    crate::conversion::report::ReportOwner::Entity(id)
                    if *id == crate::identity_table::EntityIdentity::of(edge.id)))));
        assert!(!has_warning(
            converted.report(),
            "/song/mod_graphs/0/connections/1"
        ));
    }
}
#[test]
fn compatible_hosted_and_cheap_source_cables_have_no_false_type_warning() {
    for version in ["1.0", "1.1"] {
        for source in [ModuleType::Oscillator, ModuleType::Envelope] {
            let converted =
                prepare_text(&input(version, source, ModuleType::Amplifier, "in").to_string())
                    .validate()
                    .unwrap();
            assert_eq!(
                converted.document().data().mod_grids[0].data().edges.len(),
                2
            );
            assert!(!has_warning(
                converted.report(),
                "/song/mod_graphs/0/connections/0"
            ));
        }
        for cheap in [
            json!({"Macro":{"name":"Value","value":0.5}}),
            json!({"AudioTap":{"source":"Master"}}),
        ] {
            let mut input = input(
                version,
                ModuleType::Oscillator,
                ModuleType::Envelope,
                "gate",
            );
            input["song"]["mod_graphs"][0]["nodes"]["0"] = cheap;
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert_eq!(
                converted.document().data().mod_grids[0].data().edges.len(),
                2
            );
            assert!(!has_warning(
                converted.report(),
                "/song/mod_graphs/0/connections/0"
            ));
        }
    }
}
#[test]
fn qualified_cable_keeps_first_writer_and_source_cycle_history() {
    for version in ["1.0", "1.1"] {
        let mut input = input(
            version,
            ModuleType::Oscillator,
            ModuleType::Envelope,
            "gate",
        );
        input["song"]["mod_graphs"][0]["nodes"]["3"] =
            json!({"Module":{"module_type":"lfo","params":{}}});
        let context = prepare_text(&input.to_string());
        let catalogue = Catalogue::builtin().unwrap();
        let oscillator = catalogue
            .module(context.capture.primary().version(), ModuleType::Oscillator)
            .unwrap();
        let envelope = catalogue
            .module(context.capture.primary().version(), ModuleType::Envelope)
            .unwrap();
        let output = envelope
            .ports()
            .find(|port| {
                port.name().as_str() == "out" && *port.direction() == PortDirection::Output
            })
            .unwrap();
        let cycle_port = oscillator
            .ports()
            .find(|port| {
                *port.direction() == PortDirection::Input
                    && output.port_type().can_drive(*port.port_type())
            })
            .unwrap()
            .name()
            .as_str()
            .to_owned();
        input["song"]["mod_graphs"][0]["connections"]
            .as_array_mut()
            .unwrap()
            .extend([
                json!({"from":3,"from_port":"out","to":1,"to_port":"gate"}),
                json!({"from":1,"from_port":"out","to":0,"to_port":cycle_port}),
            ]);
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        assert_eq!(
            converted.document().data().mod_grids[0].data().edges.len(),
            2
        );
        assert!(has_warning(
            converted.report(),
            "/song/mod_graphs/0/connections/0"
        ));
        for index in [2, 3] {
            let path = format!("/song/mod_graphs/0/connections/{index}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == path
                        && matches!(
                            row.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidTopology
                            }
                        ))
            );
            assert!(!has_warning(converted.report(), &path));
        }
    }
}
#[test]
fn partial_v4_keeps_the_existing_cable_report_without_the_new_project_warning() {
    let mut prepared = prepare_text(
        &input("1.1", ModuleType::Oscillator, ModuleType::Envelope, "gate").to_string(),
    );
    prepared.candidate.allocation = prepared
        .allocation
        .candidate_snapshot(&prepared.authority)
        .unwrap();
    let document = prepared.candidate.validate(&prepared.assets).unwrap();
    let mut report = ReportBuilder::new_v4(
        prepared.capture,
        &document,
        &prepared.catalogue,
        prepared.report_limits,
    )
    .unwrap();
    prepared.traces.mods.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(&document).unwrap();
    assert!(!has_warning(&report, "/song/mod_graphs/0/connections/0"));
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/mod_graphs/0/connections/0/from_port")
    );
}

#[test]
fn v1_unhostable_modules_never_claim_a_hosted_type_rejection() {
    assert!(!ModuleType::Compressor.is_voice_module());
    let catalogue = Catalogue::builtin().unwrap();
    for version in ["1.0", "1.1"] {
        let prepared = prepare_text(
            &input(
                version,
                ModuleType::Compressor,
                ModuleType::Envelope,
                "gate",
            )
            .to_string(),
        );
        let source_version = prepared.capture.primary().version();
        let compressor = catalogue
            .module(source_version, ModuleType::Compressor)
            .unwrap();
        let envelope = catalogue
            .module(source_version, ModuleType::Envelope)
            .unwrap();
        let output = compressor
            .ports()
            .find(|port| {
                port.name().as_str() == "out_l" && *port.direction() == PortDirection::Output
            })
            .unwrap();
        let input_port = envelope
            .ports()
            .find(|port| {
                port.name().as_str() == "gate" && *port.direction() == PortDirection::Input
            })
            .unwrap();
        assert!(!output.port_type().can_drive(*input_port.port_type()));

        // The reverse guard has no incompatible pair in this frozen catalogue.
        // Enumerate its actual domain instead of claiming a false counterexample.
        let modules: Vec<_> = ModuleType::all()
            .filter_map(|kind| catalogue.module(source_version, kind))
            .collect();
        assert_eq!(modules.len(), 26);
        assert!(
            catalogue
                .module(source_version, ModuleType::RandomGates)
                .is_none()
        );
        assert!(
            catalogue
                .module(source_version, ModuleType::Euclidean)
                .is_none()
        );
        let mut compared = 0;
        for target in modules
            .iter()
            .filter(|module| !module.kind().is_voice_module())
        {
            for input_port in target
                .ports()
                .filter(|port| *port.direction() == PortDirection::Input)
            {
                for source in modules
                    .iter()
                    .filter(|module| module.kind().is_voice_module())
                {
                    for output in source
                        .ports()
                        .filter(|port| *port.direction() == PortDirection::Output)
                    {
                        assert!(
                            output.port_type().can_drive(*input_port.port_type()),
                            "unexpected incompatible hosted source {:?} into unhostable {:?}",
                            source.kind(),
                            target.kind()
                        );
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 0);
        let mut source_effect = input(
            version,
            ModuleType::Compressor,
            ModuleType::Envelope,
            "gate",
        );
        source_effect["song"]["mod_graphs"][0]["connections"][0]["from_port"] = json!("out_l");
        let converted = prepare_text(&source_effect.to_string()).validate().unwrap();
        assert_eq!(
            converted.document().data().mod_grids[0].data().edges.len(),
            2
        );
        assert!(!has_warning(
            converted.report(),
            "/song/mod_graphs/0/connections/0"
        ));
        let target_effect = input(
            version,
            ModuleType::Oscillator,
            ModuleType::Compressor,
            "in_l",
        );
        let converted = prepare_text(&target_effect.to_string()).validate().unwrap();
        assert!(!has_warning(
            converted.report(),
            "/song/mod_graphs/0/connections/0"
        ));
    }
}
