//! Exact-ID direct-f32 Mod Grid parameters and final hosted-field evidence.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use serde_json::{Value, json};
use std::sync::Arc;
use synth_core::ModuleType;
use synth_project_v2::{
    authoring::AllocationAuthority,
    document::ProjectDocument,
    format::{FormatReadLimits, LegacyProjectVersion},
    identity::*,
    json::CanonicalJsonDepth,
    mod_grid::*,
};
use synth_v1_import::{
    authoring::saved_mod_pool::LegacyModParameterCount,
    conversion::{
        catalogue::Catalogue, parameter_object::*, parameters::InterpretedParameter, report::*,
        source::*,
    },
};
fn pointer(path: &str) -> JsonPointer {
    JsonPointer::parse(path.into()).unwrap()
}
fn capture(params: Option<&str>, version: &str) -> Arc<SourceCapture> {
    let field = params.map_or_else(String::new, |raw| format!(",\"params\":{raw}"));
    capture_body(&format!(r#"{{"module_type":"lfo"{field}}}"#), version)
}
fn capture_body(body: &str, version: &str) -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            format!(r#"{{"file_type":"project","version":"{version}","module":{body}}}"#)
                .as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(1_000_000),
                values: JsonValueCount::new(10000),
                pointers: JsonPointerBytes::new(1_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn bounds(entries: usize) -> ModGridParameterLimits {
    ModGridParameterLimits {
        fields: synth_v1_import::conversion::project::SourceRecordFieldCount::new(100),
        entries: LegacyModParameterCount::new(entries),
    }
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}
fn grid(id: GraphId, nodes: Vec<ModGridNode>) -> ModGridDefinition {
    ModGridDefinition::try_from(ModGridCandidate {
        version: ModGridVersion,
        id,
        name: "Parameters".into(),
        description: String::new(),
        color: None,
        scope: ModGridScope::Global,
        assigned_tracks: vec![],
        nodes,
        edges: vec![],
    })
    .unwrap()
}
fn prepare(source: &Arc<SourceCapture>) -> (ProjectDocument, ParameterTrace, ParameterTarget) {
    let (mut candidate, assets) = fixture::fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let first = batch.allocate().unwrap();
    let second = batch.allocate().unwrap();
    let before = batch.allocate().unwrap();
    let target = ParameterTarget {
        graph: second,
        node: batch.allocate().unwrap(),
    };
    let catalogue = Catalogue::builtin().unwrap();
    let converted = convert_mod_grid_parameters(
        source.primary().clone(),
        pointer("/module"),
        target,
        catalogue
            .module(source.primary().version(), ModuleType::Lfo)
            .unwrap(),
        bounds(100),
    )
    .unwrap();
    let (definition, trace) = converted.into_parts();
    candidate.mod_grids = vec![
        grid(first, vec![]),
        grid(
            second,
            vec![
                ModGridNode {
                    id: before,
                    description: "Earlier native source".into(),
                    config: ModGridConfig::Transport {
                        source: ModTransportSource::BeatPhase,
                    },
                },
                ModGridNode {
                    id: target.node,
                    description: "Converted".into(),
                    config: ModGridConfig::Module {
                        definition: Box::new(definition),
                        seed: Some(ModModuleSeed::new(u64::MAX)),
                    },
                },
            ],
        ),
    ];
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    (candidate.validate(&assets).unwrap(), trace, target)
}
fn definition(document: &ProjectDocument, target: ParameterTarget) -> Value {
    let grid = document
        .data()
        .mod_grids
        .iter()
        .find(|g| g.data().id == target.graph)
        .unwrap();
    let node = grid
        .data()
        .nodes
        .iter()
        .find(|n| n.id == target.node)
        .unwrap();
    let ModGridConfig::Module { definition, .. } = &node.config else {
        panic!("hosted module")
    };
    serde_json::to_value(definition).unwrap()
}
fn report(
    source: Arc<SourceCapture>,
    document: &ProjectDocument,
    trace: ParameterTrace,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v4(source, document, &catalogue, budget()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(document).unwrap();
    report
}
#[test]
fn exact_ids_and_numeric_only_requests_preserve_siblings_and_report_native_defaults() {
    for version in ["1.0", "1.1"] {
        let source = capture(
            Some(
                r#"{"depth":0.375,"rate":true,"waveform":"Triangle","phase":{"sample_id":99},"RATE":8,"a/b~c":false,"retrigger":1}"#,
            ),
            version,
        );
        assert!(
            serde_json::from_str::<synth_sequencer::ModuleNode>(
                source.primary().value(&pointer("/module")).unwrap()
            )
            .is_err()
        );
        let (document, trace, target) = prepare(&source);
        assert_eq!(trace.invalid_values().count(), 3);
        assert_eq!(trace.source_wire_recoveries().count(), 0);
        let actual = definition(&document, target);
        let empty = capture(None, version);
        let (defaults, _, default_target) = prepare(&empty);
        let defaults = definition(&defaults, default_target);
        assert_eq!(actual["lfo"]["depth"], json!(0.375));
        assert_eq!(actual["lfo"]["retrigger"], json!(true));
        for key in ["rate", "waveform", "phase"] {
            assert_eq!(actual["lfo"][key], defaults["lfo"][key]);
        }
        let report = report(source, &document, trace);
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/module/params/RATE"
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::SourceIgnored
                        }
                    ))
        );
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/module/params/a~1b~0c"
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    ))
        );
        assert!(!report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {policy,..} if policy.as_str()=="v1_unknown_choice_zero_v1")));
    }
}
#[test]
fn direct_numeric_decode_matches_actual_module_node_including_underflow_and_overflow() {
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Lfo)
        .unwrap();
    let parameter = module.parameters().find(|p| p.type_id() == "rate").unwrap();
    for raw in [
        "0.5000000298023224",
        "0.1",
        "1e-50",
        "-0.0",
        "1e100",
        "1e400",
        "true",
        "\"0.5\"",
        "{\"sample_id\":3}",
        "null",
        "[]",
    ] {
        let source = format!(r#"{{"module_type":"lfo","params":{{"rate":{raw}}}}}"#);
        let actual = serde_json::from_str::<synth_sequencer::ModuleNode>(&source);
        let converted = InterpretedParameter::decode_mod_grid(parameter, raw);
        match actual {
            Ok(actual) => assert_eq!(
                converted.unwrap().scalar().unwrap().to_bits(),
                actual.params["rate"].to_bits(),
                "{raw}"
            ),
            Err(_) => assert!(converted.is_err(), "{raw}"),
        }
    }
    let source = capture(Some(r#"{"rate":0.1,"phase":1e-50}"#), "1.1");
    let (document, trace, target) = prepare(&source);
    assert_eq!(definition(&document, target)["lfo"]["phase"], json!(0.0));
    let report = report(source, &document, trace);
    for path in ["/module/params/rate", "/module/params/phase"] {
        assert!(report.entries().any(|row|row.path().as_str()==path&&matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceNumeric,policy,..} if policy.as_str()=="v1_mod_grid_direct_f32_decode_v1")));
    }
}
#[test]
fn final_grid_and_node_order_select_snapshot_field_coordinates_without_a_wire_extension() {
    for reverse in [false, true] {
        let source = capture(Some(r#"{"depth":0.375}"#), "1.1");
        let (document, trace, _) = prepare(&source);
        let document = if reverse {
            let mut candidate = document.data().clone();
            let last = candidate.mod_grids.pop().unwrap();
            let mut changed = last.data().clone();
            changed.nodes.reverse();
            candidate
                .mod_grids
                .insert(0, ModGridDefinition::try_from(changed).unwrap());
            candidate.validate(&fixture::fixture().1).unwrap()
        } else {
            document
        };
        let report = report(source, &document, trace);
        let expected = if reverse {
            "/mod_grids/0/nodes/0/config/module/definition/lfo/depth"
        } else {
            "/mod_grids/1/nodes/1/config/module/definition/lfo/depth"
        };
        assert!(report.entries().any(|row|row.path().as_str()=="/module/params/depth"&&matches!(row.action(),ReportAction::Exact {destination:ReportDestination::SnapshotField {field}} if field.as_str()==expected)));
    }
}
#[test]
fn stale_values_wrong_node_role_foreign_capture_and_budget_poison_completion() {
    for case in 0..8 {
        let source = capture(Some(r#"{"depth":0.375}"#), "1.1");
        let (document, trace, target) = prepare(&source);
        let mut candidate = document.data().clone();
        match case {
            0 => {
                candidate.mod_grids.clear();
            }
            1 => {
                let mut changed = candidate.mod_grids.pop().unwrap().data().clone();
                let mut value = definition(&document, target);
                value["lfo"]["depth"] = json!(0.5);
                changed.nodes[1].config = ModGridConfig::Module {
                    definition: Box::new(serde_json::from_value(value).unwrap()),
                    seed: Some(ModModuleSeed::new(u64::MAX)),
                };
                candidate
                    .mod_grids
                    .push(ModGridDefinition::try_from(changed).unwrap());
            }
            2 => {
                let raw = definition(&document, target);
                candidate.mod_grids.clear();
                candidate.master.effects.id = target.graph;
                candidate
                    .master
                    .effects
                    .nodes
                    .push(synth_project_v2::graph::GraphNode {
                        id: target.node,
                        description: String::new(),
                        definition: serde_json::from_value(raw).unwrap(),
                    });
                candidate.master.effect_order.push(target.node);
            }
            7 => {
                let mut changed = candidate.mod_grids.pop().unwrap().data().clone();
                changed.nodes[1].config = ModGridConfig::Transport {
                    source: ModTransportSource::BeatPhase,
                };
                candidate
                    .mod_grids
                    .push(ModGridDefinition::try_from(changed).unwrap());
            }
            _ => {}
        }
        let document = candidate.validate(&fixture::fixture().1).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let input = if case == 3 {
            capture(Some(r#"{"depth":0.375}"#), "1.1")
        } else {
            source
        };
        let mut limits = budget();
        if case == 4 {
            limits.entries = ReportEntries::new(0);
        }
        if case == 5 {
            limits.native_capture_bytes = ReportBytes::new(0);
        }
        if case == 6 {
            limits.native_index_values = JsonValueCount::new(0);
        }
        let mut builder = ReportBuilder::new_v4(input, &document, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err(), "case {case}");
        assert!(builder.finish().is_err());
    }
}
#[test]
fn short_positional_module_records_select_defaults_at_existing_source_anchors() {
    for version in ["1.0", "1.1"] {
        let defaults = capture(None, version);
        let (expected, _, expected_target) = prepare(&defaults);
        for body in [r#"["lfo"]"#, r#"["lfo",{}]"#, r#"{"module_type":"lfo"}"#] {
            let actual: synth_sequencer::ModuleNode = serde_json::from_str(body).unwrap();
            assert!(actual.params.is_empty());
            let source = capture_body(body, version);
            let (document, trace, target) = prepare(&source);
            assert_eq!(
                definition(&document, target),
                definition(&expected, expected_target)
            );
            let report = report(source, &document, trace);
            let anchor = if body == r#"["lfo",{}]"# {
                "/module/1/rate"
            } else if body.starts_with('{') {
                "/module/params"
            } else {
                "/module"
            };
            assert!(report.entries().any(|row| row.path().as_str() == anchor
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceDefault,
                        ..
                    }
                )));
            if body == r#"["lfo"]"# {
                assert!(
                    !report
                        .entries()
                        .any(|row| row.path().as_str().starts_with("/module/1"))
                );
            }
        }
        let body = r#"["lfo",{"depth":0.375}]"#;
        let actual: synth_sequencer::ModuleNode = serde_json::from_str(body).unwrap();
        assert_eq!(actual.params["depth"], 0.375);
        let source = capture_body(body, version);
        let (document, trace, target) = prepare(&source);
        assert_eq!(definition(&document, target)["lfo"]["depth"], json!(0.375));
        let report = report(source, &document, trace);
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/module/1/depth"
                    && matches!(row.action(), ReportAction::Exact { .. }))
        );
    }
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Lfo)
        .unwrap();
    let (_, _, target) = prepare(&capture(None, "1.1"));
    for body in ["[]", r#"["filter"]"#, "null"] {
        let source = capture_body(body, "1.1");
        assert!(matches!(
            convert_mod_grid_parameters(
                source.primary().clone(),
                pointer("/module"),
                target,
                module,
                bounds(100)
            ),
            Err(ParameterObjectError::Location)
        ));
    }
    let source = capture(Some("{}"), "1.1");
    let mut limits = bounds(100);
    limits.fields = synth_v1_import::conversion::project::SourceRecordFieldCount::new(1);
    assert!(matches!(
        convert_mod_grid_parameters(
            source.primary().clone(),
            pointer("/module"),
            target,
            module,
            limits
        ),
        Err(ParameterObjectError::Record(
            synth_v1_import::conversion::project::SourceRecordError::Limit
        ))
    ));
}
#[test]
fn raw_parameter_limits_and_context_errors_refuse_before_lookup_or_native_preparation() {
    let catalogue = Catalogue::builtin().unwrap();
    let (source_document, _, target) = prepare(&capture(None, "1.1"));
    assert_eq!(source_document.data().mod_grids.len(), 2);
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Lfo)
        .unwrap();
    for raw in [r#"{"unknown":false,"RATE":3}"#, "[0,1]"] {
        let source = capture(Some(raw), "1.1");
        assert!(matches!(
            convert_mod_grid_parameters(
                source.primary().clone(),
                pointer("/module"),
                target,
                module,
                bounds(1)
            ),
            Err(ParameterObjectError::Limit)
        ));
    }
    let old = capture(None, "1.0");
    assert!(
        convert_mod_grid_parameters(
            old.primary().clone(),
            pointer("/module"),
            target,
            module,
            bounds(100)
        )
        .is_err()
    );
    let source = capture(None, "1.1");
    assert!(matches!(
        convert_mod_grid_parameters(
            source.primary().clone(),
            pointer("/missing/params"),
            target,
            module,
            bounds(100)
        ),
        Err(ParameterObjectError::Location)
    ));
    let effect = capture_body(r#"{"module_type":"delay"}"#, "1.1");
    assert!(
        convert_mod_grid_parameters(
            effect.primary().clone(),
            pointer("/module"),
            target,
            catalogue
                .module(LegacyProjectVersion::V1_1, ModuleType::Delay)
                .unwrap(),
            bounds(100)
        )
        .is_ok()
    );
}
