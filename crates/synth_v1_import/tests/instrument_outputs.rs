//! Source mono projection, independent stereo evidence and final candidate checks.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::json;
use synth_core::{InstrumentId as LegacyId, ModuleType};
use synth_project_v2::{
    document::{InstrumentInstance, PatchMetadata, ProjectDocument},
    graph::NodeDefinition,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    },
    conversion::{catalogue::Catalogue, graph_parts::*, project::*, report::*, source::*},
};
fn node(id: &str, kind: ModuleType) -> serde_json::Value {
    json!({"id":id,"type":kind,"position":[0,0]})
}
fn edge(from: &str, to: &str) -> serde_json::Value {
    json!({"from":[from,"out"],"to":[to,"in"]})
}
fn source_rows(nodes: serde_json::Value, edges: serde_json::Value) -> String {
    json!([{"id":7,"patch":{"modules":nodes,"connections":edges}}]).to_string()
}
fn limits() -> GraphSourceLimits {
    GraphSourceLimits {
        modules: SavedModuleCount::new(100),
        connections: LegacyConnectionCount::new(100),
    }
}
fn build(nodes: serde_json::Value, edges: serde_json::Value) -> (shared::Fixture, GraphParts) {
    build_rows(&source_rows(nodes, edges))
}
fn build_rows(rows: &str) -> (shared::Fixture, GraphParts) {
    let mut fixture = shared::Fixture::new(rows);
    let source = fixture.capture.primary().clone();
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = fixture
        .owners
        .resolve(
            &source,
            &fixture.allocation,
            &fixture.authority,
            ProjectOwnerKey::Instrument(LegacyId::new(7)),
        )
        .unwrap()
    else {
        panic!("reserved instrument");
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::parse("/instruments/0".into()).unwrap(),
        ProjectRecordKind::Instrument,
        SourceRecordFieldCount::new(100),
    )
    .unwrap();
    let patch_path = record.field("patch").unwrap().unwrap().path().clone();
    let converted = convert_graph_parts(
        source,
        patch_path,
        owner.graphs(),
        &Catalogue::builtin().unwrap(),
        fixture.allocation,
        limits(),
    )
    .unwrap();
    fixture.allocation = converted.allocation;
    let GraphConversionOutcome::Retained { parts, .. } = converted.outcome else {
        panic!("retained graph");
    };
    (fixture, *parts)
}
fn binding(
    fixture: &shared::Fixture,
    parts: &GraphParts,
) -> Result<ConvertedInstrumentOutputs, OutputBindingError> {
    let source = output_source::analyze_source_voice_outputs(
        fixture.capture.primary().clone(),
        parts.bindings.scope().clone(),
        limits(),
    )
    .unwrap();
    bind_instrument_outputs(
        source,
        OutputBindingContext {
            owners: &fixture.owners,
            allocation: &fixture.allocation,
            authority: &fixture.authority,
            source_id: LegacyId::new(7),
            catalogue: &Catalogue::builtin().unwrap(),
            fields: SourceRecordFieldCount::new(100),
        },
        parts,
    )
}
fn instrument(converted: &ConvertedInstrumentOutputs, parts: &GraphParts) -> InstrumentInstance {
    let metadata:PatchMetadata = serde_json::from_value(json!({"name":"Output","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]})).unwrap();
    let mut instrument = shared::instrument(converted.owner(), &metadata);
    instrument.patch.graph = parts.voice.clone();
    instrument.channel.inserts = parts.effects.clone();
    instrument.channel.insert_order = parts.effects.nodes.iter().map(|node| node.id).collect();
    converted.apply_to(&mut instrument).unwrap();
    instrument
}
fn native(fixture: &shared::Fixture, instrument: InstrumentInstance) -> ProjectDocument {
    let mut candidate = fixture.candidate.clone();
    candidate.instruments.push(instrument);
    candidate.allocation = fixture
        .allocation
        .candidate_snapshot(&fixture.authority)
        .unwrap();
    candidate.validate(&fixture.assets).unwrap()
}
fn budgets() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(200_000),
        native_capture_bytes: ReportBytes::new(200_000),
        native_index_values: JsonValueCount::new(20_000),
        native_index_pointer_bytes: JsonPointerBytes::new(200_000),
    }
}
fn emit(
    fixture: &shared::Fixture,
    converted: &ConvertedInstrumentOutputs,
    native: &ProjectDocument,
) -> serde_json::Value {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(fixture.capture.clone(), native, &catalogue, budgets()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    serde_json::from_str(builder.finish().unwrap().export_json()).unwrap()
}
fn key(
    parts: &GraphParts,
    fixture: &shared::Fixture,
    address: &str,
) -> synth_project_v2::identity::NodeId {
    let ModuleResolution::Retained(binding) = parts
        .bindings
        .resolve(fixture.capture.primary(), parts.bindings.scope(), address)
        .unwrap()
    else {
        panic!("retained node");
    };
    binding.node()
}
#[test]
fn native_output_keeps_mono_meaning_while_both_channel_bindings_remain_inspectable() {
    let (fixture, mut parts) = build(
        json!([
            node("out-9", ModuleType::StereoOutput),
            node("amp-2", ModuleType::StereoOutput)
        ]),
        json!([]),
    );
    let converted = binding(&fixture, &parts).unwrap();
    assert_eq!(
        converted.mono().endpoint().unwrap().node,
        key(&parts, &fixture, "amp-2")
    );
    assert_eq!(
        converted.terminal(),
        OutputTerminalBinding::Retained(key(&parts, &fixture, "out-9"))
    );
    assert_eq!(converted.left().endpoint().unwrap().port.as_str(), "out_l");
    assert_eq!(converted.right().endpoint().unwrap().port.as_str(), "out_r");
    parts.voice.nodes.reverse();
    let document = native(&fixture, instrument(&converted, &parts));
    assert_eq!(
        document.data().instruments[0].patch.graph.output.as_ref(),
        converted.mono().endpoint()
    );
    let report = emit(&fixture, &converted, &document).to_string();
    assert!(report.contains("v1_independent_stereo_output_selection"));
    assert!(report.contains("v1_mono_output_projection_v1"));
    assert_eq!(
        converted.source_outputs().terminal().unwrap().to_string(),
        "out-9"
    );
}
#[test]
fn source_cycle_selection_retains_the_last_sink_after_cycle_rejection() {
    let source_only = format!("{}-1", ModuleType::Fooglers.prefix());
    let (fixture, parts) = build(
        json!([
            node("amp-1", ModuleType::Amplifier),
            node(&source_only, ModuleType::Fooglers),
            node("amp-3", ModuleType::Amplifier)
        ]),
        json!([
            edge("amp-1", &source_only),
            edge(&source_only, "amp-3"),
            edge("amp-3", "amp-1")
        ]),
    );
    let converted = binding(&fixture, &parts).unwrap();
    assert_eq!(
        converted
            .source_outputs()
            .mono()
            .unwrap()
            .module()
            .to_string(),
        "amp-3"
    );
    let selected = converted.mono().endpoint().unwrap();
    assert_eq!(selected.node, key(&parts, &fixture, "amp-3"));
    assert!(
        parts
            .voice
            .edges
            .iter()
            .any(|edge| edge.to.node == selected.node)
    );
    emit(
        &fixture,
        &converted,
        &native(&fixture, instrument(&converted, &parts)),
    );
}
#[test]
fn fooglers_selected_output_keeps_its_native_endpoint() {
    let id = format!("{}-1", ModuleType::Fooglers.prefix());
    let (fixture, parts) = build(
        json!([
            node("amp-1", ModuleType::Amplifier),
            node(&id, ModuleType::Fooglers)
        ]),
        json!([edge("amp-1", &id)]),
    );
    let converted = binding(&fixture, &parts).unwrap();
    let endpoint = converted.mono().endpoint().unwrap();
    assert_eq!(endpoint.node, key(&parts, &fixture, &id));
    assert_eq!(endpoint.port.as_str(), "out");
    let instrument = instrument(&converted, &parts);
    assert_eq!(instrument.patch.graph.output.as_ref(), Some(endpoint));
    emit(&fixture, &converted, &native(&fixture, instrument));
}
#[test]
fn ambiguous_selection_keeps_native_absence_without_replacement() {
    let (fixture, parts) = build(
        json!([
            node("out-1", ModuleType::StereoOutput),
            node("out-01", ModuleType::StereoOutput),
            node("out-5", ModuleType::StereoOutput)
        ]),
        json!([]),
    );
    let converted = binding(&fixture, &parts).unwrap();
    assert_eq!(
        converted.mono(),
        &OutputEndpointBinding::Omitted(OutputLoss::AmbiguousDeclaration)
    );
    let instrument = instrument(&converted, &parts);
    assert!(instrument.patch.graph.output.is_none());
    let report = emit(&fixture, &converted, &native(&fixture, instrument)).to_string();
    assert!(report.contains("v1_selected_output_declaration_ambiguous"));
    assert!(report.contains("native_absence"));
    assert!(!parts.voice.nodes.is_empty());
}
#[test]
fn readable_source_topology_absence_has_no_selected_owner_omission_diagnostic() {
    let (fixture, parts) = build(json!([node("osc-1", ModuleType::Oscillator)]), json!([]));
    let converted = binding(&fixture, &parts).unwrap();
    assert_eq!(converted.mono(), &OutputEndpointBinding::Absent);
    assert_eq!(converted.terminal(), OutputTerminalBinding::Absent);
    assert_eq!(converted.left(), &OutputEndpointBinding::Absent);
    assert_eq!(converted.right(), &OutputEndpointBinding::Absent);
    let report = emit(
        &fixture,
        &converted,
        &native(&fixture, instrument(&converted, &parts)),
    )
    .to_string();
    assert!(report.contains("native_absence"));
    assert!(report.contains("v1_project_file_admission_unchecked"));
    assert!(!report.contains("v1_selected_output_"));
}

#[test]
fn positional_owner_and_patch_coordinates_bind_without_fabricated_object_paths() {
    let patch = json!([
        "Output",
        null,
        "1",
        null,
        null,
        null,
        [],
        [["out-1", "stereo_output", [0, 0]]],
        []
    ]);
    let row = json!([
        7,
        "Owner",
        0,
        1,
        0,
        false,
        false,
        [0, 127],
        0,
        1,
        "",
        "",
        null,
        "polyphonic",
        "none",
        0,
        0,
        8,
        1,
        0,
        null,
        patch
    ]);
    let (fixture, parts) = build_rows(&json!([row]).to_string());
    assert_eq!(parts.bindings.scope().as_str(), "/instruments/0/21");
    let converted = binding(&fixture, &parts).unwrap();
    assert_eq!(
        converted.source_outputs().knowledge(),
        output_source::SourceOutputKnowledge::DecodedGraphRows
    );
    let report = emit(
        &fixture,
        &converted,
        &native(&fixture, instrument(&converted, &parts)),
    )
    .to_string();
    assert!(report.contains(r#""source_path":"/instruments/0/21""#));
    assert!(!report.contains(r#""source_path":"/instruments/0/patch"#));
}

#[test]
fn repaired_row_coordinates_remain_in_receipt_with_patch_scope_report_diagnostic() {
    let (fixture, parts) = build(
        json!([null, node("out-1", ModuleType::StereoOutput)]),
        json!([null]),
    );
    let converted = binding(&fixture, &parts).unwrap();
    assert_eq!(
        converted.source_outputs().knowledge(),
        output_source::SourceOutputKnowledge::RepairedGraphRows
    );
    assert_eq!(
        converted
            .source_outputs()
            .repaired_rows()
            .iter()
            .map(JsonPointer::as_str)
            .collect::<Vec<_>>(),
        [
            "/instruments/0/patch/modules/0",
            "/instruments/0/patch/connections/0"
        ]
    );
    let report = emit(
        &fixture,
        &converted,
        &native(&fixture, instrument(&converted, &parts)),
    )
    .to_string();
    assert!(report.contains("v1_output_topology_repaired_rows"));
    assert!(report.contains("v1_project_file_admission_unchecked"));
    assert!(converted.mono().endpoint().is_some());
}
#[test]
fn foreign_source_original_batch_and_changed_native_kind_cannot_acquire_bindings() {
    let nodes = json!([node("out-1", ModuleType::StereoOutput)]);
    let (fixture, mut parts) = build(nodes.clone(), json!([]));
    let (foreign, _) = build(nodes, json!([]));
    assert!(binding(&foreign, &parts).is_err());
    let source = output_source::analyze_source_voice_outputs(
        fixture.capture.primary().clone(),
        parts.bindings.scope().clone(),
        limits(),
    )
    .unwrap();
    let fresh_batch = fixture.authority.begin();
    assert!(
        bind_instrument_outputs(
            source,
            OutputBindingContext {
                owners: &fixture.owners,
                allocation: &fresh_batch,
                authority: &fixture.authority,
                source_id: LegacyId::new(7),
                catalogue: &Catalogue::builtin().unwrap(),
                fields: SourceRecordFieldCount::new(100)
            },
            &parts
        )
        .is_err()
    );
    let (other, other_parts) = build(json!([node("env-1", ModuleType::Envelope)]), json!([]));
    assert!(binding(&other, &parts).is_err());
    parts.voice.nodes[0].definition = other_parts.voice.nodes[0].definition.clone();
    assert!(matches!(
        parts.voice.nodes[0].definition,
        NodeDefinition::Envelope(_)
    ));
    assert!(binding(&fixture, &parts).is_err());
}
#[test]
fn apply_and_final_report_reject_graph_tampering_and_every_failure_poisons_completion() {
    let (fixture, parts) = build(json!([node("out-1", ModuleType::StereoOutput)]), json!([]));
    let converted = binding(&fixture, &parts).unwrap();
    let original = instrument(&converted, &parts);
    let mut wrong_output = original.clone();
    wrong_output.patch.graph.output.as_mut().unwrap().port =
        synth_project_v2::values::PortKey::try_from("out_l".to_owned()).unwrap();
    assert!(converted.apply_to(&mut wrong_output).is_err());
    assert_eq!(
        wrong_output
            .patch
            .graph
            .output
            .as_ref()
            .unwrap()
            .port
            .as_str(),
        "out_l"
    );
    let mut edited = original.clone();
    edited.patch.graph.nodes[0].description = "changed".into();
    assert!(converted.apply_to(&mut edited).is_err());
    for case in 0..4 {
        let mut instrument = original.clone();
        if case == 0 {
            instrument.patch.graph.output = None;
        }
        if case == 1 {
            instrument.patch.graph.nodes[0].description = "changed".into();
        }
        let document = native(&fixture, instrument);
        let capture = if case == 2 {
            shared::Fixture::new(&source_rows(
                json!([node("out-1", ModuleType::StereoOutput)]),
                json!([]),
            ))
            .capture
        } else {
            fixture.capture.clone()
        };
        let mut budget = budgets();
        if case == 3 {
            budget.entries = ReportEntries::new(0);
        }
        let catalogue = Catalogue::builtin().unwrap();
        let mut builder = ReportBuilder::new_v4(capture, &document, &catalogue, budget).unwrap();
        assert!(converted.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}

#[test]
fn root_script_output_ports_require_the_qualified_control_or_stereo_domain() {
    for kind in [ModuleType::Script, ModuleType::AudioScript] {
        let (fixture, mut parts) = build(json!([node("out-1", kind)]), json!([]));
        let converted = binding(&fixture, &parts).unwrap();
        if kind == ModuleType::Script {
            // Control Script has out1..out4, none of the voice channel names.
            assert_eq!(converted.left(), &OutputEndpointBinding::Absent);
            assert_eq!(converted.right(), &OutputEndpointBinding::Absent);
        } else {
            assert_eq!(converted.left().endpoint().unwrap().port.as_str(), "out_l");
            assert_eq!(converted.right().endpoint().unwrap().port.as_str(), "out_r");
        }
        emit(
            &fixture,
            &converted,
            &native(&fixture, instrument(&converted, &parts)),
        );
        let mut wire = serde_json::to_value(&parts.voice.nodes[0].definition).unwrap();
        wire["script"]["domain"] = json!("audio_mono");
        parts.voice.nodes[0].definition = serde_json::from_value(wire).unwrap();
        assert!(binding(&fixture, &parts).is_err());
    }
}
