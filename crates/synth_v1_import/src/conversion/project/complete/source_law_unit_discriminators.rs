//! Falsifier: supported typed V1 unit discriminators fail the complete producer
//! or change their authored native result relative to the canonical string form.
use super::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

fn source_unit<T: DeserializeOwned + Serialize>(tag: &str) {
    let actual: T = serde_json::from_value(json!({tag: null})).unwrap();
    assert_eq!(serde_json::to_value(actual).unwrap(), json!(tag));
}

fn check(mut input: Value, path: &str, tag: &str) {
    use crate::conversion::report::ReportDestination;
    let baseline = prepare_text(&input.to_string()).validate().unwrap();
    let field = if path.starts_with("/instruments/") {
        "/instruments/0/patch/graph/nodes/0/definition".to_owned()
    } else if path.starts_with("/global/master_effects/") {
        "/master/effects/nodes/0/definition".to_owned()
    } else if path.starts_with("/global/return_bus_effects/") {
        "/returns/0/effects/nodes/0/definition".to_owned()
    } else {
        let fields = baseline
            .report()
            .entries()
            .filter_map(|row| {
                if row.path().as_str() != path {
                    return None;
                }
                match row.action() {
                    ReportAction::Exact {
                        destination: ReportDestination::SnapshotField { field },
                    }
                    | ReportAction::Normalized {
                        destination: ReportDestination::SnapshotField { field },
                        ..
                    } => Some(field.as_str().to_owned()),
                    _ => None,
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(fields.len(), 1, "one canonical parent field: {path}");
        fields[0].clone()
    };
    let native: Value =
        serde_json::from_str(&serde_json::to_string(baseline.document()).unwrap()).unwrap();
    let expected = native.pointer(&field).unwrap();
    if field.ends_with("/definition") && !path.contains("/Module/") {
        assert!(expected.get(tag).is_some(), "source module kind: {tag}");
    }
    *input.pointer_mut(path).unwrap() = json!({tag: null});
    let converted = prepare_text(&input.to_string()).validate().unwrap();
    assert_eq!(converted.document(), baseline.document());
    let child = format!("{path}/{tag}");
    assert!(converted.report().entries().any(|row| {
        row.path().as_str() == child
            && row.original() == Some("null")
            && row
                .native_json()
                .and_then(|text| serde_json::from_str::<Value>(text).ok())
                .as_ref()
                == Some(expected)
            && matches!(row.action(), ReportAction::Normalized {
            reason: Normalization::SourceType,
            destination: ReportDestination::SnapshotField { field: actual }, ..
        } if actual.as_str() == field)
    }));
    assert!(
        !converted
            .report()
            .entries()
            .any(|row| row.path().as_str() == child
                && matches!(row.action(), ReportAction::Omitted { .. }))
    );
}

fn module_sequence(module: &Value) -> Value {
    json!([
        module["id"],
        module["type"],
        module["position"],
        module.get("description").cloned().unwrap_or(json!("")),
        module.get("parameters").cloned().unwrap_or(json!({})),
        module.get("scripts").cloned().unwrap_or(json!({}))
    ])
}

#[test]
fn section_kind_unit_form_reaches_the_complete_native_project() {
    for tag in [
        "intro",
        "verse",
        "pre_chorus",
        "chorus",
        "bridge",
        "break",
        "solo",
        "outro",
        "custom",
    ] {
        for version in ["1.0", "1.1"] {
            for positional in [false, true] {
                let section = if positional {
                    json!([0, "Section", tag, 0, 960, {"red":1,"green":2,"blue":3}])
                } else {
                    json!({"id":0,"name":"Section","kind":tag,"start":0,"length":960,
                        "color":{"red":1,"green":2,"blue":3}})
                };
                let input =
                    json!({"file_type":"project","version":version,"song":{"sections":[section]}});
                check(
                    input,
                    if positional {
                        "/song/sections/0/2"
                    } else {
                        "/song/sections/0/kind"
                    },
                    tag,
                );
            }
        }
    }
}

#[test]
fn patch_module_unit_form_reaches_the_complete_native_project() {
    source_unit::<synth_core::ModuleType>("oscillator");
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let mut input = single_instrument_input(version);
            if positional {
                input["instruments"][0]["patch"]["modules"][0] =
                    module_sequence(&input["instruments"][0]["patch"]["modules"][0]);
            }
            check(
                input,
                if positional {
                    "/instruments/0/patch/modules/0/1"
                } else {
                    "/instruments/0/patch/modules/0/type"
                },
                "oscillator",
            );
        }
    }
}

#[test]
fn master_effect_unit_form_reaches_the_complete_native_project() {
    source_unit::<synth_core::ModuleType>("reverb");
    for version in ["1.0", "1.1"] {
        let effects = rich_source::project()["global"]["master_effects"].clone();
        check(
            json!({"file_type":"project","version":version,"global":{"master_effects":effects}}),
            "/global/master_effects/0/type",
            "reverb",
        );
    }
}

#[test]
fn return_effect_unit_form_reaches_the_complete_native_project() {
    source_unit::<synth_core::ModuleType>("distortion");
    for version in ["1.0", "1.1"] {
        let effects = rich_source::project()["global"]["return_bus_effects"].clone();
        check(
            json!({"file_type":"project","version":version,
            "song":{"return_busses":[{"id":5,"name":"Return"}]},
            "global":{"return_bus_effects":effects}}),
            "/global/return_bus_effects/0/effects/0/type",
            "distortion",
        );
    }
}

#[test]
fn note_port_unit_form_reaches_the_complete_native_project() {
    for version in ["1.0", "1.1"] {
        check(
            json!({"file_type":"project","version":version,"song":{"note_graphs":[{
                "id":100,"name":"Grid","nodes":{"0":{"NoteLfo":{}},"1":{"ProbabilityGate":{}}},
                "connections":[{"from":0,"to":1,"port":"Value"}]
            }]}}),
            "/song/note_graphs/0/connections/0/port",
            "Value",
        );
    }
}

fn check_modulation_module(tag: &str) {
    source_unit::<synth_core::ModuleType>(tag);
    for version in ["1.0", "1.1"] {
        check(
            json!({"file_type":"project","version":version,"song":{"mod_graphs":[{
                "id":200,"name":"Grid","nodes":{"9":{"Module":{
                    "module_type":tag,"params":{},"seed":17
                }}}
            }]}}),
            "/song/mod_graphs/0/nodes/9/Module/module_type",
            tag,
        );
    }
}
#[test]
fn modulation_module_unit_form_reaches_the_complete_native_project() {
    check_modulation_module("lfo");
}
#[test]
fn modulation_script_unit_form_reaches_the_complete_native_project() {
    check_modulation_module("script");
}
#[test]
fn modulation_matrix_unit_form_reaches_the_complete_native_project() {
    check_modulation_module("mod_matrix");
}

fn rejection_inputs(version: &str) -> Vec<(Value, &'static str, &'static str)> {
    let master = rich_source::project()["global"]["master_effects"].clone();
    let returns = rich_source::project()["global"]["return_bus_effects"].clone();
    vec![
        (
            json!({"file_type":"project","version":version,"song":{"sections":[{
                "id":0,"name":"Section","kind":"verse","start":0,"length":960,
                "color":{"red":1,"green":2,"blue":3}
            }]}}),
            "/song/sections/0/kind",
            "verse",
        ),
        (
            single_instrument_input(version),
            "/instruments/0/patch/modules/0/type",
            "oscillator",
        ),
        (
            json!({"file_type":"project","version":version,"global":{"master_effects":master}}),
            "/global/master_effects/0/type",
            "reverb",
        ),
        (
            json!({"file_type":"project","version":version,"song":{"return_busses":[{"id":5,"name":"Return"}]},
            "global":{"return_bus_effects":returns}}),
            "/global/return_bus_effects/0/effects/0/type",
            "distortion",
        ),
        (
            json!({"file_type":"project","version":version,"song":{"note_graphs":[{
                "id":100,"name":"Grid","nodes":{"0":{"NoteLfo":{}},"1":{"ProbabilityGate":{}}},
                "connections":[{"from":0,"to":1,"port":"Value"}]
            }]}}),
            "/song/note_graphs/0/connections/0/port",
            "Value",
        ),
        (
            json!({"file_type":"project","version":version,"song":{"mod_graphs":[{
                "id":200,"name":"Grid","nodes":{"9":{"Module":{"module_type":"lfo","params":{},"seed":17}}}
            }]}}),
            "/song/mod_graphs/0/nodes/9/Module/module_type",
            "lfo",
        ),
    ]
}

#[test]
fn rejected_unit_discriminators_never_acquire_false_child_transfers() {
    let mut failures = Vec::new();
    for version in ["1.0", "1.1"] {
        for (input, path, tag) in rejection_inputs(version) {
            for rejected in [
                json!({tag:1}),
                json!({"__unrecognized_unit__":null}),
                json!({tag:null,"__unrecognized_unit__":null}),
            ] {
                let mut input = input.clone();
                *input.pointer_mut(path).unwrap() = rejected.clone();
                let converted = match prepare_text(&input.to_string()).validate() {
                    Ok(converted) => converted,
                    Err(error) => {
                        failures.push(format!("{version} {path} {rejected}: {error}"));
                        continue;
                    }
                };
                for (key, value) in rejected.as_object().unwrap() {
                    let child = format!("{path}/{key}");
                    let raw = value.to_string();
                    assert!(
                        converted
                            .report()
                            .entries()
                            .any(|row| row.path().as_str() == child
                                && row.original() == Some(raw.as_str())
                                && matches!(
                                    row.action(),
                                    ReportAction::Omitted {
                                        reason: Omission::DependentOmission
                                    }
                                )),
                        "missing explicit loss: {child}"
                    );
                    assert!(
                        !converted
                            .report()
                            .entries()
                            .any(|row| row.path().as_str() == child
                                && matches!(
                                    row.action(),
                                    ReportAction::Exact { .. } | ReportAction::Normalized { .. }
                                )),
                        "false successful transfer: {child}"
                    );
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn rejected_section_kind_discards_only_its_owner_and_reports_every_actual_leaf() {
    for version in ["1.0", "1.1"] {
        let input = json!({"file_type":"project","version":version,"song":{"sections":[
            {"id":0,"name":"Rejected","kind":{"verse":1},"start":0,"length":960,"color":{"red":1,"green":2,"blue":3}},
            {"id":1,"name":"Kept","kind":"chorus","start":960,"length":960,"color":{"red":4,"green":5,"blue":6}}
        ]}});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let sections = &converted.document().data().transport.sections;
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "Kept");
        let native: Value =
            serde_json::from_str(&serde_json::to_string(converted.document()).unwrap()).unwrap();
        assert_eq!(
            native.pointer("/transport/sections/0/kind"),
            Some(&json!("chorus"))
        );
        assert!(
            converted
                .report()
                .entries()
                .any(|row| row.path().as_str() == "/song/sections/0"
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    ))
        );
        for child in ["name", "kind/verse", "color/blue"] {
            let path = format!("/song/sections/0/{child}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == path
                        && matches!(
                            row.action(),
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
                .any(|row| row.path().as_str() == "/song/sections/1/kind"
                    && row.native_json() == Some("\"chorus\"")
                    && matches!(row.action(), ReportAction::Exact { .. }))
        );
    }
}

#[test]
fn empty_matrix_parameters_have_their_own_checked_constructor_disposition() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["instruments"][0]["patch"]["modules"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": format!("{}-8", synth_core::ModuleType::ModMatrix.prefix()),
                "type":"mod_matrix","position":{"x":0.0,"y":0.0},"parameters":{}
            }));
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let instrument = &converted.document().data().instruments[0];
        let (graph, node) = [&instrument.patch.graph, &instrument.channel.inserts]
            .into_iter()
            .find_map(|graph| {
                graph
                    .nodes
                    .iter()
                    .find(|node| {
                        matches!(
                            node.definition,
                            synth_project_v2::graph::NodeDefinition::ModMatrix(_)
                        )
                    })
                    .map(|node| (graph, node))
            })
            .unwrap();
        checked_empty_matrix_row(
            &converted,
            "/instruments/0/patch/modules/4/parameters",
            graph.id,
            node.id,
            &node.definition,
        );
        let input = json!({"file_type":"project","version":version,"song":{"mod_graphs":[{
            "id":200,"name":"Matrix","nodes":{"9":{"Module":{"module_type":"mod_matrix","params":{}}}}
        }]}});
        let converted = prepare_text(&input.to_string()).validate().unwrap();
        let graph = converted.document().data().mod_grids[0].data();
        let node = &graph.nodes[0];
        let synth_project_v2::mod_grid::ModGridConfig::Module { definition, .. } = &node.config
        else {
            panic!("expected matrix module");
        };
        checked_empty_matrix_row(
            &converted,
            "/song/mod_graphs/0/nodes/9/Module/params",
            graph.id,
            node.id,
            definition,
        );
    }
}

fn checked_empty_matrix_row(
    converted: &ValidatedProjectConversion,
    path: &str,
    graph: synth_project_v2::identity::GraphId,
    node: synth_project_v2::identity::NodeId,
    definition: &synth_project_v2::graph::NodeDefinition,
) {
    let native: Value = serde_json::from_str(&serde_json::to_string(definition).unwrap()).unwrap();
    let expected = native.pointer("/mod_matrix/grid_size").unwrap();
    assert!(converted.report().entries().any(|row| row.path().as_str() == path
        && row.original() == Some("{}")
        && row.native_json().and_then(|raw| serde_json::from_str::<Value>(raw).ok()).as_ref() == Some(expected)
        && matches!(row.action(), ReportAction::Normalized {
            reason: Normalization::SourceDefault, policy,
            destination: crate::conversion::report::ReportDestination::NodeField { graph: actual_graph, node: actual_node, field }, ..
        } if *actual_graph == graph && *actual_node == node && field.as_str() == "/mod_matrix/grid_size"
            && policy.as_str() == "v1_matrix_empty_parameters_constructor_default_v1")));
}

fn section_record(id: u32, name: &str) -> Value {
    json!({"id":id,"name":name,"kind":"chorus","start":0,"length":960,
        "color":{"red":1,"green":2,"blue":3}})
}

#[test]
fn complete_section_losses_cover_duplicate_invalid_and_temporal_owners_with_a_retained_sibling() {
    for version in ["1.0", "1.1"] {
        let mut bad_id = section_record(0, "Bad id");
        bad_id["id"] = json!("invalid");
        let mut zero = section_record(0, "Zero");
        zero["length"] = json!(0);
        let mut overflow = section_record(0, "Overflow");
        overflow["start"] = json!(u64::MAX);
        overflow["length"] = json!(1);
        for (mut rows, reason) in [
            (
                vec![
                    section_record(0, "Duplicate A"),
                    section_record(0, "Duplicate B"),
                ],
                Omission::InvalidIdentity,
            ),
            (vec![bad_id], Omission::InvalidIdentity),
            (vec![json!(false)], Omission::InvalidTopology),
            (vec![zero], Omission::InvalidTopology),
            (vec![overflow], Omission::InvalidTopology),
        ] {
            let rejected = rows.clone();
            let mut kept = section_record(99, "Kept");
            kept["start"] = json!(1920);
            rows.push(kept);
            let input = json!({"file_type":"project","version":version,"song":{"sections":rows}});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            let sections = &converted.document().data().transport.sections;
            assert_eq!(sections.len(), 1);
            assert_eq!(sections[0].name, "Kept");
            for (index, original) in rejected.iter().enumerate() {
                let path = format!("/song/sections/{index}");
                assert!(converted.report().entries().any(|row| {
                    row.path().as_str() == path
                        && row
                            .original()
                            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                            .as_ref()
                            == Some(original)
                        && matches!(row.action(), ReportAction::Omitted { reason: actual }
                        if std::mem::discriminant(actual) == std::mem::discriminant(&reason))
                }));
                if let Some(name) = original.get("name") {
                    let child = format!("{path}/name");
                    assert!(converted.report().entries().any(|row| {
                        row.path().as_str() == child
                            && row
                                .original()
                                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                                .as_ref()
                                == Some(name)
                            && matches!(
                                row.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            )
                    }));
                }
            }
        }
    }
}

#[test]
fn complete_unknown_section_and_color_fields_report_only_the_unknown_values() {
    for version in ["1.0", "1.1"] {
        let rows = json!([section_record(0, "Authored"), section_record(99, "Kept")]);
        let baseline = json!({"file_type":"project","version":version,"song":{"sections":rows}});
        let expected = prepare_text(&baseline.to_string()).validate().unwrap();
        for suffix in ["", "/color"] {
            let mut input = baseline.clone();
            input
                .pointer_mut(&format!("/song/sections/0{suffix}"))
                .unwrap()["future"] = json!({"x":1});
            let converted = prepare_text(&input.to_string()).validate().unwrap();
            assert_eq!(converted.document(), expected.document());
            let parent = format!("/song/sections/0{suffix}/future");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == parent
                        && row.original() == Some("{\"x\":1}")
                        && matches!(
                            row.action(),
                            ReportAction::Omitted {
                                reason: Omission::UnknownField
                            }
                        ))
            );
            let child = format!("{parent}/x");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == child
                        && row.original() == Some("1")
                        && matches!(
                            row.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        ))
            );
        }
    }
}

#[test]
fn graph_unit_coordinate_adapter_directly_rejects_invalid_shapes_and_decodes_real_paths() {
    for positional in [false, true] {
        for raw in [
            json!({"oscillator":null}),
            json!({"oscillator":1}),
            json!({"future":null}),
            json!({"oscillator":null,"filter":null}),
            json!("oscillator"),
        ] {
            let record = if positional {
                json!(["osc-1", raw])
            } else {
                json!({"id":"osc-1","type":raw})
            };
            let prepared = prepare_text(
                &json!({"file_type":"project","version":"1.1","probe":record}).to_string(),
            );
            let actual = super::super::super::graph_unit_variant_path::<synth_core::ModuleType>(
                prepared.capture.primary(),
                &JsonPointer::parse("/probe".into()).unwrap(),
                ProjectRecordKind::Module,
                "type",
            );
            let expected = if raw == json!({"oscillator":null}) {
                Some(
                    JsonPointer::parse(
                        if positional {
                            "/probe/1/oscillator"
                        } else {
                            "/probe/type/oscillator"
                        }
                        .into(),
                    )
                    .unwrap(),
                )
            } else {
                None
            };
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn partial_v4_omits_all_new_project_only_unit_and_empty_map_rows() {
    for version in ["1.0", "1.1"] {
        let mut input = single_instrument_input(version);
        input["instruments"][0]["patch"]["modules"][0]["type"] = json!({"oscillator":null});
        let source = rich_source::project();
        input["global"] = source["global"].clone();
        input["global"]["master_effects"][0]["type"] = json!({"reverb":null});
        input["global"]["return_bus_effects"][0]["effects"][0]["type"] = json!({"distortion":null});
        input["song"] = json!({"return_busses":[{"id":5,"name":"Return"}],"sections":[
            {"id":0,"name":"Kept","kind":{"chorus":null},"start":0,"length":960,"color":{"red":1,"green":2,"blue":3}},
            {"id":1,"name":"Rejected","kind":{"verse":1},"start":960,"length":960,"color":{"red":4,"green":5,"blue":6}}
        ],"note_graphs":[{"id":100,"name":"Grid","nodes":{"0":{"NoteLfo":{}},"1":{"ProbabilityGate":{}}},
            "connections":[{"from":0,"to":1,"port":{"Value":null}}]}],
        "mod_graphs":[{"id":200,"name":"Matrix","nodes":{"9":{"Module":{"module_type":{"mod_matrix":null},"params":{}}}}}]});
        let mut prepared = prepare_text(&input.to_string());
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
        let _outputs = prepared
            .traces
            .instruments
            .emit_report(&mut report)
            .unwrap();
        prepared.traces.sections.emit_report(&mut report).unwrap();
        prepared.traces.patterns.emit_report(&mut report).unwrap();
        prepared.traces.effects.emit_report(&mut report).unwrap();
        prepared.traces.mods.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        report.verify_candidate(&document).unwrap();
        for path in [
            "/instruments/0/patch/modules/0/type/oscillator",
            "/global/master_effects/0/type/reverb",
            "/global/return_bus_effects/0/effects/0/type/distortion",
            "/song/sections/0/kind/chorus",
            "/song/sections/1/color/blue",
            "/song/note_graphs/0/connections/0/port/Value",
            "/song/mod_graphs/0/nodes/9/Module/module_type/mod_matrix",
            "/song/mod_graphs/0/nodes/9/Module/params",
        ] {
            assert!(
                !report.entries().any(|row| row.path().as_str() == path),
                "partial-only row: {path}"
            );
        }
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/song/sections/0/kind")
        );
    }
}
