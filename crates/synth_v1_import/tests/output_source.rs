//! Source-only selectors must precede native filtering and preserve both laws.
use serde_json::json;
use std::sync::Arc;
use synth_core::{ModuleType, PortName};
use synth_project_v2::format::FormatReadLimits;
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::{LegacyModuleAddress, connections::LegacyConnectionCount},
        saved_modules::SavedModuleCount,
    },
    conversion::{graph_parts::GraphSourceLimits, project::output_source::*, source::*},
};
fn node(id: &str, kind: ModuleType) -> serde_json::Value {
    json!({"id":id,"type":kind,"position":[0,0]})
}
fn source(nodes: serde_json::Value, edges: serde_json::Value) -> Arc<SourceDocument> {
    Arc::new(SourceDocument::decode(Arc::from(json!({"file_type":"project","version":"1.1","patch":{"modules":nodes,"connections":edges}}).to_string()),
        SourceLimits {envelope:FormatReadLimits::DEFAULT,values:JsonValueCount::new(1000),pointer_bytes:JsonPointerBytes::new(100_000)}).unwrap())
}
fn analyze(source: Arc<SourceDocument>) -> SourceVoiceOutputs {
    analyze_source_voice_outputs(
        source,
        JsonPointer::parse("/patch".into()).unwrap(),
        GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
    )
    .unwrap()
}
fn address(value: &str) -> LegacyModuleAddress {
    value.parse().unwrap()
}
fn endpoint(value: Option<SourceOutputEndpoint>) -> Option<(LegacyModuleAddress, PortName)> {
    value.map(|value| (value.module(), value.port()))
}
#[test]
fn mono_category_and_voice_terminal_selectors_remain_independent_of_declaration_order() {
    for nodes in [
        json!([
            node("out-9", ModuleType::StereoOutput),
            node("amp-2", ModuleType::StereoOutput)
        ]),
        json!([
            node("amp-2", ModuleType::StereoOutput),
            node("out-9", ModuleType::StereoOutput)
        ]),
    ] {
        let result = analyze(source(nodes, json!([])));
        assert_eq!(
            endpoint(result.mono()),
            Some((address("amp-2"), PortName::OUT))
        );
        assert_eq!(result.terminal(), Some(address("out-9")));
        assert_eq!(
            endpoint(result.left()),
            Some((address("out-9"), PortName::OUT_L))
        );
        assert_eq!(
            endpoint(result.right()),
            Some((address("out-9"), PortName::OUT_R))
        );
    }
}
#[test]
fn duplicate_voice_declarations_replace_descriptors_but_skipped_observations_do_not() {
    let result = analyze(source(
        json!([
            node("out-1", ModuleType::StereoOutput),
            node("out-01", ModuleType::Filter)
        ]),
        json!([]),
    ));
    assert_eq!(result.mono(), None);
    assert_eq!(result.terminal(), Some(address("out-1")));
    assert_eq!(
        endpoint(result.left()),
        Some((address("out-1"), PortName::OUT))
    );
    assert_eq!(result.right(), result.left());
    let result = analyze(source(
        json!([
            node("out-1", ModuleType::StereoOutput),
            node("out-1", ModuleType::Oscilloscope)
        ]),
        json!([]),
    ));
    assert_eq!(
        endpoint(result.mono()),
        Some((address("out-1"), PortName::OUT))
    );
}
#[test]
fn source_only_nodes_and_original_cable_order_decide_the_rejected_cycle_and_mono_sink() {
    let source_only = format!("{}-1", ModuleType::Fooglers.prefix());
    let nodes = json!([
        node("amp-1", ModuleType::Amplifier),
        node(&source_only, ModuleType::Fooglers),
        node("amp-3", ModuleType::Amplifier)
    ]);
    let ab = json!({"from":["amp-1","out"],"to":[source_only,"in"]});
    let bc = json!({"from":[source_only,"out"],"to":["amp-3","in"]});
    let ca = json!({"from":["amp-3","out"],"to":["amp-1","in"]});
    let result = analyze(source(nodes.clone(), json!([ab, bc, ca])));
    assert_eq!(result.connections().len(), 2);
    assert_eq!(
        endpoint(result.mono()),
        Some((address("amp-3"), PortName::OUT))
    );
    assert_eq!(
        result.processing_order(),
        [address("amp-1"), address(&source_only), address("amp-3")]
    );
    let reversed = analyze(source(nodes, json!([ca, bc, ab])));
    assert_eq!(
        endpoint(reversed.mono()),
        Some((address("amp-1"), PortName::OUT))
    );
    assert_eq!(reversed.connections().len(), 2);
}
#[test]
fn empty_unconnected_and_positional_graphs_preserve_absence_and_connected_sink_priority() {
    for nodes in [json!([]), json!([node("osc-1", ModuleType::Oscillator)])] {
        let result = analyze(source(nodes, json!([])));
        assert_eq!(result.mono(), None);
        assert_eq!(result.left(), None);
        assert_eq!(result.right(), None);
    }
    let raw = r#"{"file_type":"project","version":"1.0","patch":["Patch",null,"1",null,null,null,[],[["osc-1","oscillator",[0,0]],["flt-2","filter",[0,0]],["lfo-9","lfo",[0,0]]],[[["osc-1","out"],["flt-2","in"]]]]}"#;
    let source = Arc::new(
        SourceDocument::decode(
            Arc::from(raw),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    );
    let result = analyze(source.clone());
    assert!(Arc::ptr_eq(result.source(), &source));
    assert_eq!(
        endpoint(result.mono()),
        Some((address("flt-2"), PortName::OUT))
    );
    assert_eq!(result.left(), result.mono());
    assert_eq!(result.right(), result.mono());
    assert!(matches!(
        analyze_source_voice_outputs(
            source,
            JsonPointer::parse("/patch".into()).unwrap(),
            GraphSourceLimits {
                modules: SavedModuleCount::new(2),
                connections: LegacyConnectionCount::new(1)
            }
        ),
        Err(SourceOutputError::Graph(_))
    ));
}

#[test]
fn raw_pool_limits_precede_filtering_and_missing_pools_do_not_fabricate_silence() {
    let capture = source(json!([null, false, {"id":"bad"}]), json!([null, false]));
    for (modules, connections) in [(2, 100), (100, 1)] {
        assert!(matches!(
            analyze_source_voice_outputs(
                capture.clone(),
                JsonPointer::parse("/patch".into()).unwrap(),
                GraphSourceLimits {
                    modules: SavedModuleCount::new(modules),
                    connections: LegacyConnectionCount::new(connections)
                }
            ),
            Err(SourceOutputError::Graph(
                synth_v1_import::conversion::graph_parts::GraphConversionError::Limit
            ))
        ));
    }
    for patch in [
        json!({}),
        json!({"modules":[],"connections":null}),
        json!({"modules":{},"connections":[]}),
    ] {
        let capture = Arc::new(
            SourceDocument::decode(
                Arc::from(json!({"file_type":"project","version":"1.1","patch":patch}).to_string()),
                SourceLimits {
                    envelope: FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(1000),
                    pointer_bytes: JsonPointerBytes::new(100_000),
                },
            )
            .unwrap(),
        );
        assert!(matches!(
            analyze_source_voice_outputs(
                capture,
                JsonPointer::parse("/patch".into()).unwrap(),
                GraphSourceLimits {
                    modules: SavedModuleCount::new(100),
                    connections: LegacyConnectionCount::new(100)
                }
            ),
            Err(SourceOutputError::Location)
        ));
    }
}

#[test]
fn invalid_declarations_and_cables_cannot_replace_a_valid_source_voice_node() {
    let capture = source(
        json!([
            node("out-1",ModuleType::StereoOutput),
            {"id":"out-1","type":"unknown_kind"},
            node("out-1",ModuleType::Delay),
            node("out-1",ModuleType::SignalMonitor),
            node("unparseable",ModuleType::StereoOutput),
            null
        ]),
        json!([
            {"from":["out-1","out"],"to":["out-1","in_l"]},
            {"from":["out-1","in_l"],"to":["out-1","out"]},
            {"from":["missing-1","out"],"to":["out-1","in_l"]},
            {"from":["out-1","out","extra"],"to":["out-1","in_l"]},
            null
        ]),
    );
    let result = analyze(capture);
    assert_eq!(result.knowledge(), SourceOutputKnowledge::RepairedGraphRows);
    assert!(!result.repaired_rows().is_empty());
    assert_eq!(result.processing_order(), [address("out-1")]);
    assert!(result.connections().is_empty());
    assert_eq!(
        endpoint(result.mono()),
        Some((address("out-1"), PortName::OUT))
    );
    assert_eq!(
        endpoint(result.left()),
        Some((address("out-1"), PortName::OUT_L))
    );
    assert_eq!(
        endpoint(result.right()),
        Some((address("out-1"), PortName::OUT_R))
    );
}

#[test]
fn repaired_row_absence_is_distinct_from_decoded_rows_with_runtime_skipped_ids() {
    for (nodes, expected) in [
        (json!([null]), SourceOutputKnowledge::RepairedGraphRows),
        (
            json!([{"id":"osc-1","type":"oscillator"}]),
            SourceOutputKnowledge::RepairedGraphRows,
        ),
        (
            json!([node("unparseable", ModuleType::Oscillator)]),
            SourceOutputKnowledge::DecodedGraphRows,
        ),
        (json!([]), SourceOutputKnowledge::DecodedGraphRows),
    ] {
        let result = analyze(source(nodes, json!([])));
        assert_eq!(result.knowledge(), expected);
        assert_eq!(
            result.repaired_rows().is_empty(),
            expected == SourceOutputKnowledge::DecodedGraphRows
        );
    }
    let result = analyze(source(json!([null]), json!([])));
    assert_eq!(result.mono(), None);
    assert_eq!(result.repaired_rows()[0].as_str(), "/patch/modules/0");
}
