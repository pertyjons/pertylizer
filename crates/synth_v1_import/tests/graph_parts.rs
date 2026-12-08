//! Source-scoped identities, best-effort graph parts and complete diagnostics.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use serde_json::{Value, json};
use std::sync::Arc;
use synth_core::params::ModuleType;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::AllocationAuthority,
    document::{ProjectCandidate, ProjectDocument},
    editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout},
    format::FormatReadLimits,
    identity::{ChannelId, InstrumentId, PatchId},
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    },
    conversion::{catalogue::Catalogue, graph_parts::*, report::*, source::*},
};
fn pointer(text: &str) -> JsonPointer {
    JsonPointer::parse(text.to_owned()).unwrap()
}
fn source(patch: &str) -> Arc<SourceDocument> {
    source_version(patch, "1.1")
}
fn source_version(patch: &str, version: &str) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"{version}","patch":{patch}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(100_000),
                pointer_bytes: JsonPointerBytes::new(8_000_000),
            },
        )
        .unwrap(),
    )
}
fn module(kind: ModuleType, id: &str, position: &str, extra: &str) -> String {
    format!(
        r#"{{"id":{},"type":{},"position":{position}{extra}}}"#,
        serde_json::to_string(id).unwrap(),
        serde_json::to_string(&kind).unwrap()
    )
}
fn basic(kind: ModuleType, id: &str) -> String {
    module(kind, id, r#"{"x":0,"y":0}"#, "")
}
#[test]
fn keyboard_panner_cycle_keeps_the_first_two_cables_and_reports_the_closing_edge() {
    let panner = format!("{}-1", ModuleType::KeyboardPanner.prefix());
    let source = graph(
        &[
            basic(ModuleType::Amplifier, "amp-1"),
            basic(ModuleType::KeyboardPanner, &panner),
            basic(ModuleType::Amplifier, "amp-3"),
        ],
        &json!([
            {"from":["amp-1","out"],"to":[panner,"in"]},
            {"from":[panner,"out_l"],"to":["amp-3","in"]},
            {"from":["amp-3","out"],"to":["amp-1","in"]}
        ])
        .to_string(),
    );
    let capture = captured(&source);
    let source = capture.primary().clone();
    let (candidate, assets, trace, _) = prepare(source);
    let native = candidate.validate(&assets).unwrap();
    assert_eq!(native.data().instruments[0].patch.graph.edges.len(), 2);
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    let rows: Vec<_> = report
        .entries()
        .map(|entry| serde_json::to_value(entry).unwrap())
        .filter(|row| row["source_path"] == "/patch/connections/2")
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["action"]["kind"], "omitted");
    assert_eq!(rows[0]["action"]["reason"], "invalid_topology");
}
fn graph(modules: &[String], connections: &str) -> Arc<SourceDocument> {
    source(&format!(
        r#"{{"modules":[{}],"connections":{connections}}}"#,
        modules.join(",")
    ))
}
fn graph_limits() -> GraphSourceLimits {
    GraphSourceLimits {
        modules: SavedModuleCount::new(128),
        connections: LegacyConnectionCount::new(4096),
    }
}
fn report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(20_000),
        encoded_bytes: ReportBytes::new(8_000_000),
        native_capture_bytes: ReportBytes::new(8_000_000),
        native_index_values: JsonValueCount::new(200_000),
        native_index_pointer_bytes: JsonPointerBytes::new(8_000_000),
    }
}
fn prepare(
    source: Arc<SourceDocument>,
) -> (
    ProjectCandidate,
    CanonicalAssets,
    GraphTrace,
    Option<GraphBindings>,
) {
    let (mut data, assets) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let catalogue = Catalogue::builtin().unwrap();
    let mut initial = authority.begin();
    let targets =
        InstrumentGraphTargets::new(initial.allocate().unwrap(), initial.allocate().unwrap())
            .unwrap();
    let GraphConversion {
        outcome,
        mut allocation,
    } = convert_graph_parts(
        source,
        pointer("/patch"),
        targets,
        &catalogue,
        initial,
        graph_limits(),
    )
    .unwrap();
    let (parts, trace) = match outcome {
        GraphConversionOutcome::Retained { parts, trace } => (Some(parts), trace),
        GraphConversionOutcome::Omitted { trace } => (None, trace),
        GraphConversionOutcome::MissingOwner { .. } => {
            panic!("prepare expects an existing patch; missing-owner handoff has its own control")
        }
    };
    let bindings=parts.map(|parts| {
        let instrument:InstrumentId=allocation.allocate().unwrap();
        let patch:PatchId=allocation.allocate().unwrap();
        let channel:ChannelId=allocation.allocate().unwrap();
        let order:Vec<_>=parts.effects.nodes.iter().map(|node|node.id).collect();
        data.instruments.push(serde_json::from_value(json!({
            "id":instrument,"name":"Converted","description":"","category":"uncategorized","color":null,
            "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":2,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
            "trim":1.0,"patch":{"id":patch,"metadata":{"name":"Converted","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]},"graph":parts.voice,"output_trim":1.0},
            "channel":{"id":channel,"mix":{"volume":1.0,"pan":0.0,"mute":false},"inserts":parts.effects,"insert_order":order}
        })).unwrap());
        data.editor.layouts.push(GraphLayout { version:EditorLayoutVersion,id:allocation.allocate().unwrap(),scope:EditorLayoutScope::Instrument { instrument },nodes:parts.positions,groups:vec![],viewport:None });
        parts.bindings
    });
    data.allocation = allocation.candidate_snapshot(&authority).unwrap();
    (data, assets, trace, bindings)
}
fn retained(result: ModuleResolution) -> ModuleBinding {
    match result {
        ModuleResolution::Retained(binding) => binding,
        other => panic!("not retained: {other:?}"),
    }
}
fn convert_with_limits(
    source: Arc<SourceDocument>,
    authority: &AllocationAuthority,
    limits: GraphSourceLimits,
) -> Result<GraphConversion, GraphConversionError> {
    let mut allocation = authority.begin();
    let targets = InstrumentGraphTargets::new(
        allocation.allocate().unwrap(),
        allocation.allocate().unwrap(),
    )
    .unwrap();
    convert_graph_parts(
        source,
        pointer("/patch"),
        targets,
        &Catalogue::builtin().unwrap(),
        allocation,
        limits,
    )
}
fn report(
    source: Arc<SourceDocument>,
    native: &ProjectDocument,
    trace: GraphTrace,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v2(source, native, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    builder.finish().unwrap()
}
fn captured(source: &SourceDocument) -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            source.text().as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(100_000),
                pointers: JsonPointerBytes::new(8_000_000),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn scripted(kind: ModuleType, instance: u16, text: &str, parameters: &str) -> String {
    module(
        kind,
        &format!("{}-{instance}", kind.prefix()),
        r#"{"x":0,"y":0}"#,
        &format!(
            r#", "scripts":{{"1":{}}},"parameters":{parameters}"#,
            serde_json::to_string(text).unwrap()
        ),
    )
}

#[test]
fn script_forward_references_bind_ports_native_fields_and_logical_knobs_before_reporting() {
    use synth_project_v2::{
        graph::NodeDefinition,
        mod_matrix::ModulationParameterLayer,
        script_bindings::{
            ScriptBindingTarget, ScriptParameterAddress, ScriptParameterRepresentation,
        },
    };
    let source = captured(&graph(
        &[
            scripted(
                ModuleType::Script,
                1,
                "src p = flt-7.cutoff\nsrc k = scr-9.drive\nsrc o = lfo-3.out\nout1 = p+k+o",
                r#"{"inactive":0.5}"#,
            ),
            basic(ModuleType::Filter, "flt-7"),
            basic(ModuleType::Lfo, "lfo-3"),
            scripted(
                ModuleType::Script,
                9,
                "param drive = 0.25\nout = drive",
                r#"{"drive":0.75}"#,
            ),
        ],
        "[]",
    ));
    let (candidate, assets, trace, bindings) = prepare(source.primary().clone());
    let document = candidate.validate(&assets).unwrap();
    let bindings = bindings.unwrap();
    let resolve = |address| {
        retained(
            bindings
                .resolve(source.primary(), &pointer("/patch"), address)
                .unwrap(),
        )
        .node()
    };
    let script = |id| match &document.data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|node| node.id == id)
        .unwrap()
        .definition
    {
        NodeDefinition::Script(script) => script,
        _ => panic!("Script"),
    };
    let host = script(resolve("scr-1"));
    let target = script(resolve("scr-9"));
    assert_ne!(host.state(), target.state());
    assert_eq!(host.bindings().rows().len(), 3);
    for binding in host.bindings().rows() {
        match &binding.target {
            ScriptBindingTarget::Signal { node, port } => {
                assert_eq!(*node, resolve("lfo-3"));
                assert_eq!(port.as_str(), "out");
            }
            ScriptBindingTarget::Parameter {
                address,
                layer,
                representation,
            } => {
                assert_eq!(*layer, ModulationParameterLayer::Base);
                assert_eq!(
                    *representation,
                    ScriptParameterRepresentation::NormalizedDescriptor
                );
                match address {
                    ScriptParameterAddress::Native { node, parameter } => {
                        assert_eq!(*node, resolve("flt-7"));
                        assert_eq!(parameter.as_str(), "cutoff");
                    }
                    ScriptParameterAddress::Script { node, parameter } => {
                        assert_eq!(*node, resolve("scr-9"));
                        assert_eq!(
                            target.parameter_state().value(*parameter).unwrap().as_f32(),
                            0.75
                        );
                    }
                }
            }
            _ => panic!("unexpected binding"),
        }
    }
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    assert!(report.entries().any(|entry| entry.path().as_str()
        == "/patch/modules/3/parameters/drive"
        && entry.native_json() == Some("0.75")));
    assert!(report.entries().any(|entry| matches!(entry.action(), ReportAction::Unqualified { capability, .. } if capability.as_str()=="v1_script_execution")));
    assert!(report.entries().any(|entry| matches!(entry.action(), ReportAction::Unqualified { capability, .. } if capability.as_str()=="v1_script_previous_block_signal_timing")));
}

#[test]
fn audio_script_keeps_structural_right_cables_and_reports_sparse_and_shadowed_values() {
    use synth_project_v2::graph::NodeDefinition;
    for text in [
        "param drive = 0.5\nout = drive",
        "param drive = 0.5\nout = (",
    ] {
        let source = captured(&graph(
            &[
                scripted(
                    ModuleType::AudioScript,
                    1,
                    text,
                    r#"{"DRIVE":0.25,"drive":1e39,"inactive":true}"#,
                ),
                basic(ModuleType::StereoOutput, "out-1"),
            ],
            r#"[{"from":["asc-1","out_r"],"to":["out-1","in_r"]}]"#,
        ));
        let (candidate, assets, trace, _) = prepare(source.primary().clone());
        let document = candidate.validate(&assets).unwrap();
        let graph = &document.data().instruments[0].patch.graph;
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].from.port.as_str(), "out_r");
        let NodeDefinition::Script(script) = &graph.nodes[0].definition else {
            panic!("Script")
        };
        assert_eq!(
            script.domain(),
            synth_project_v2::scripts::ScriptDomain::AudioStereo
        );
        assert_eq!(script.source().as_str(), text);
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
        trace.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        assert!(report.entries().any(|entry| entry.path().as_str()
            == "/patch/modules/0/parameters/drive"
            && entry.native_json() == Some("null")));
        assert!(report.entries().any(|entry| matches!(entry.action(), ReportAction::Unqualified { capability, .. } if capability.as_str()=="v1_script_nonfinite_source_state")));
        if !text.ends_with('(') {
            assert!(report.entries().any(|entry| entry.path().as_str()
                == "/patch/modules/0/parameters/DRIVE"
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceShadowed
                    }
                )));
        }
    }
}

#[test]
fn slot_alias_reports_preserve_selected_source_carried_values_and_failed_text() {
    use synth_project_v2::graph::NodeDefinition;
    let selected = "param drive = 7\nsrc source = flt-7.cutoff\nout = drive+source";
    for kind in [ModuleType::Script, ModuleType::AudioScript] {
        for version in ["1.0", "1.1"] {
            let extra = format!(
                r#", "scripts":{{"+1":"param drive = 2\nout = drive","01":{},"1":"src bad = osc-999.out\nout = missing"}},"parameters":{{}}"#,
                serde_json::to_string(selected).unwrap()
            );
            let raw = graph(
                &[
                    module(
                        kind,
                        &format!("{}-1", kind.prefix()),
                        r#"{"x":0,"y":0}"#,
                        &extra,
                    ),
                    basic(ModuleType::Filter, "flt-7"),
                ],
                "[]",
            );
            let source = captured(&source_version(
                raw.value(&pointer("/patch")).unwrap(),
                version,
            ));
            let (candidate, assets, trace, _) = prepare(source.primary().clone());
            let document = candidate.validate(&assets).unwrap();
            let NodeDefinition::Script(script) =
                &document.data().instruments[0].patch.graph.nodes[0].definition
            else {
                panic!("Script")
            };
            assert_eq!(script.source().as_str(), selected);
            assert_eq!(script.bindings().rows().len(), 1);
            let id = script.parameters().entries()[0].id;
            assert_eq!(script.parameter_state().value(id).unwrap().as_f32(), 2.0);
            let catalogue = Catalogue::builtin().unwrap();
            let mut report =
                ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
            trace.emit_report(&mut report).unwrap();
            let report = report.finish().unwrap();
            assert!(report.entries().any(|entry| entry.path().as_str()=="/patch/modules/0/scripts/+1" && entry.native_json()==Some("2.0") && matches!(entry.action(), ReportAction::Normalized { policy, .. } if policy.as_str()=="v1_script_alias_default_remap_v1")));
            assert!(report.entries().any(|entry| entry.path().as_str()
                == "/patch/modules/0/scripts/1"
                && entry.original().is_some_and(|raw| raw.contains("missing"))
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidValue
                    }
                )));
            assert!(report.entries().any(|entry| entry.path().as_str()=="/patch/modules/0/scripts/01" && matches!(entry.action(),ReportAction::Normalized { policy, .. } if policy.as_str()=="v1_script_numeric_slot_alias_v1")));
        }
    }
}

#[test]
fn carried_default_reports_follow_saved_resets_without_claiming_stale_values() {
    for (request, expected, carried) in [
        ("null", "null", false),
        ("1e39", "null", false),
        ("9", "9.0", false),
        (r#"{"sample_id":18446744073709551615}"#, "2.0", true),
    ] {
        let extra = format!(
            r#", "scripts":{{"+1":"param drive = 2\nout = drive","1":"param drive = 7\nout = drive"}},"parameters":{{"drive":{request}}}"#
        );
        let source = captured(&graph(
            &[module(
                ModuleType::Script,
                "scr-1",
                r#"{"x":0,"y":0}"#,
                &extra,
            )],
            "[]",
        ));
        let (candidate, assets, trace, _) = prepare(source.primary().clone());
        let document = candidate.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
        trace.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        let has_carry = report.entries().any(|entry| matches!(entry.action(),ReportAction::Normalized { policy,.. } if policy.as_str()=="v1_script_alias_default_remap_v1"));
        assert_eq!(has_carry, carried, "{request}");
        assert!(
            report
                .entries()
                .any(|entry| entry.native_json() == Some(expected)),
            "{request}"
        );
    }
}

#[test]
fn matrix_native_slots_and_owned_children_bind_the_complete_forward_graph() {
    use synth_project_v2::{
        graph::NodeDefinition,
        mod_matrix::ModulationSource,
        parameter_reference::ParameterSelector,
        script_bindings::{ScriptBindingTarget, ScriptParameterAddress},
    };
    let matrix = module(
        ModuleType::ModMatrix,
        "mmx-1",
        r#"{"x":0,"y":0}"#,
        r#", "parameters":{"grid_size":"1x1","slot_1_source":"env2","slot_1_dest":"flt2_cutoff","slot_1_amount":0.75,"slot_1_enabled":true,"slot_16_source":"velocity","slot_16_dest":"scr-9.drive","slot_16_enabled":true},"scripts":{"16":"src value = scr-9.drive\nout = value"}"#,
    );
    let source = captured(&graph(
        &[
            matrix,
            scripted(
                ModuleType::Script,
                1,
                "src amount = mmx-1.slot_1_amount\nsrc routing = mmx-1.slot_1_source\nout = amount+routing",
                "{}",
            ),
            basic(ModuleType::Envelope, "env-6"),
            basic(ModuleType::Envelope, "env-5"),
            basic(ModuleType::Filter, "flt-8"),
            basic(ModuleType::Filter, "flt-7"),
            scripted(
                ModuleType::Script,
                9,
                "param drive = 0.25\nout = drive",
                r#"{"drive":0.5}"#,
            ),
        ],
        "[]",
    ));
    let (candidate, assets, trace, bindings) = prepare(source.primary().clone());
    let document = candidate.validate(&assets).unwrap();
    let bindings = bindings.unwrap();
    let node = |address| {
        retained(
            bindings
                .resolve(source.primary(), &pointer("/patch"), address)
                .unwrap(),
        )
        .node()
    };
    let graph = &document.data().instruments[0].patch.graph;
    let NodeDefinition::ModMatrix(matrix) = &graph
        .nodes
        .iter()
        .find(|entry| entry.id == node("mmx-1"))
        .unwrap()
        .definition
    else {
        panic!("Matrix")
    };
    assert_eq!(matrix.slots().len(), 16);
    assert_eq!(
        matrix.grid_size(),
        synth_project_v2::choices::ModMatrixGridSize::Grid1x1
    );
    let first = &matrix.slots()[0];
    assert!(
        matches!(&first.source,Some(ModulationSource::Signal {node:source,..}) if *source==node("env-6"))
    );
    assert_eq!(first.destination.as_ref().unwrap().node, node("flt-8"));
    assert_eq!(first.amount.as_bipolar().as_f32(), 0.75);
    let last = &matrix.slots()[15];
    assert!(last.enabled);
    assert!(matches!(
        last.source,
        Some(ModulationSource::Macro(
            synth_project_v2::choices::MacroSource::Velocity,
        ))
    ));
    let child = last.script.as_ref().unwrap();
    let child_id = child.id();
    assert_ne!(child.id(), node("mmx-1"));
    let NodeDefinition::Script(root) = &graph
        .nodes
        .iter()
        .find(|entry| entry.id == node("scr-9"))
        .unwrap()
        .definition
    else {
        panic!("Script")
    };
    assert_ne!(child.definition().state(), root.state());
    let parameter = root.parameters().entries()[0].id;
    assert_eq!(
        last.destination.as_ref().unwrap().parameter,
        ParameterSelector::Script(parameter)
    );
    assert!(
        matches!(&child.definition().bindings().rows()[0].target,ScriptBindingTarget::Parameter {address:ScriptParameterAddress::Script {node:target,parameter:actual},..} if *target==node("scr-9") && *actual==parameter)
    );
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    assert!(report.entries().any(|entry|matches!(entry.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_script_non_scalar_routing_binding")));
    assert!(report.entries().any(|entry| matches!(entry.action(), ReportAction::Unqualified { capability, .. } if capability.as_str() == "v1_script_descriptor_normalization_unqualified")));
    assert!(report.entries().any(|entry| entry.path().as_str() == "/patch/modules/0/scripts/16"
        && matches!(entry.action(), ReportAction::Exact { destination: ReportDestination::Entity(identity) } if *identity == synth_project_v2::identity_table::EntityIdentity::of(child_id))));
    assert!(report.entries().any(
        |entry| entry.path().as_str() == "/patch/modules/0/scripts/16"
            && matches!(entry.action(), ReportAction::Exact { .. })
    ));
}

#[test]
fn matrix_missing_cross_graph_and_normalized_sources_have_explicit_smallest_omissions() {
    use synth_project_v2::graph::NodeDefinition;
    let source = captured(&graph(
        &[
            module(
                ModuleType::ModMatrix,
                "mmx-1",
                r#"{"x":0,"y":0}"#,
                r#", "parameters":{"slot_1_source":"flt-7.cutoff","slot_1_dest":"dly-1.time_l","slot_2_source":"env-2.out","slot_2_dest":"flt-7.cutoff","slot_3_source":"osc-99.out","slot_3_dest":"flt-7.missing","slot_4_source":"velocity","slot_4_dest":"mmx-1.slot_1_source","slot_5_source":"kin-1.vel"},"scripts":{"17":"out = 0","16":null}"#,
            ),
            basic(ModuleType::Filter, "flt-7"),
            basic(ModuleType::Delay, "dly-1"),
            basic(ModuleType::Envelope, "env-2"),
            basic(ModuleType::Envelope, "env-02"),
            basic(ModuleType::KineticModulator, "kin-1"),
        ],
        "[]",
    ));
    let (candidate, assets, trace, _) = prepare(source.primary().clone());
    let document = candidate.validate(&assets).unwrap();
    let NodeDefinition::ModMatrix(matrix) =
        &document.data().instruments[0].patch.graph.nodes[0].definition
    else {
        panic!("Matrix")
    };
    assert!(matrix.slots()[0].source.is_none());
    assert!(matrix.slots()[0].destination.is_none());
    assert!(matrix.slots()[1].source.is_none());
    assert!(matrix.slots()[1].destination.is_some());
    assert!(matrix.slots().iter().all(|slot| slot.script.is_none()));
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    for capability in [
        "v1_matrix_normalized_parameter_source_unrepresented",
        "v1_matrix_cross_graph_reference",
        "v1_matrix_omitted_reference_owner",
        "v1_matrix_undeclared_reference_owner",
        "v1_matrix_unsupported_kinetic_output",
        "v1_matrix_missing_reference_member",
        "v1_matrix_non_scalar_destination",
    ] {
        assert!(report.entries().any(|entry|matches!(entry.action(),ReportAction::Unqualified {capability:actual,..} if actual.as_str()==capability)),"{capability}");
    }
    assert!(report.entries().any(|entry| entry.path().as_str()
        == "/patch/modules/0/parameters/slot_1_source"
        && entry.native_json() == Some("null")));
    for (field, expected) in [
        ("slot_1_dest", "invalid_topology"),
        ("slot_2_source", "dependent_omission"),
        ("slot_3_source", "invalid_identity"),
        ("slot_5_source", "unsupported_kind"),
    ] {
        assert!(report.entries().any(|entry| entry.path().as_str() == format!("/patch/modules/0/parameters/{field}")
            && matches!(entry.action(), ReportAction::Omitted { reason } if serde_json::to_value(reason).unwrap() == expected)), "{field}");
    }
    for field in ["slot_1_source", "slot_4_dest"] {
        assert!(!report.entries().any(|entry| entry.path().as_str()
            == format!("/patch/modules/0/parameters/{field}")
            && matches!(
                entry.action(),
                ReportAction::Omitted {
                    reason: Omission::UnsupportedKind
                }
            )));
    }
}

#[test]
fn matrix_parent_and_child_tampering_and_old_report_profiles_poison_completion() {
    use synth_project_v2::{
        graph::NodeDefinition,
        mod_matrix::{ControlScriptNode, ModMatrixDefinition},
        script_bindings::ScriptBindingTable,
    };
    let source = captured(&graph(
        &[module(
            ModuleType::ModMatrix,
            "mmx-1",
            r#"{"x":0,"y":0}"#,
            r#", "scripts":{"1":"out = 0.5"}"#,
        )],
        "[]",
    ));
    let catalogue = Catalogue::builtin().unwrap();
    let (candidate, assets, trace, _) = prepare(source.primary().clone());
    let document = candidate.validate(&assets).unwrap();
    let mut old = ReportBuilder::new_v2(
        source.primary().clone(),
        &document,
        &catalogue,
        report_limits(),
    )
    .unwrap();
    assert!(matches!(
        trace.emit_report(&mut old),
        Err(ReportError::Version)
    ));
    assert!(matches!(old.finish(), Err(ReportError::Failed)));
    let (mut candidate, assets, trace, _) = prepare(source.primary().clone());
    let node = &mut candidate.instruments[0].patch.graph.nodes[0];
    let NodeDefinition::ModMatrix(matrix) = &node.definition else {
        panic!("Matrix")
    };
    let mut slots = matrix.slots().to_vec();
    let child = slots[0].script.as_ref().unwrap();
    let changed = child
        .definition()
        .stage_source("out = 0.75".to_owned().into(), [])
        .unwrap()
        .with_bindings(ScriptBindingTable::empty());
    slots[0].script = Some(ControlScriptNode::new(child.id(), String::new(), changed).unwrap());
    node.definition = NodeDefinition::ModMatrix(Box::new(
        ModMatrixDefinition::new(matrix.grid_size(), slots).unwrap(),
    ));
    let document = candidate.validate(&assets).unwrap();
    let mut report = ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut report),
        Err(ReportError::Destination)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}

#[test]
fn mseg_fixed_roles_and_monitor_fields_bind_declared_native_parameter_keys() {
    use synth_project_v2::{
        format::LegacyProjectVersion,
        graph::NodeDefinition,
        mod_matrix::ModulationParameterLayer,
        script_bindings::{
            ScriptBindingTarget, ScriptParameterAddress, ScriptParameterRepresentation,
        },
    };
    let catalogue = Catalogue::builtin().unwrap();
    let mut fields = 0;
    let mut segment_roles = 0;
    for kind in [ModuleType::SignalMonitor, ModuleType::Mseg] {
        let descriptor = catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap();
        for parameter in descriptor.parameters() {
            let member = parameter.type_id();
            let text = format!("src value = {}-1.{member}\nout = value", kind.prefix());
            let source = captured(&graph(
                &[
                    scripted(ModuleType::Script, 1, &text, "{}"),
                    basic(kind, &format!("{}-1", kind.prefix())),
                ],
                "[]",
            ));
            let (candidate, assets, trace, bindings) = prepare(source.primary().clone());
            let document = candidate.validate(&assets).unwrap();
            let NodeDefinition::Script(script) =
                &document.data().instruments[0].patch.graph.nodes[0].definition
            else {
                panic!("Script")
            };
            let [binding] = script.bindings().rows() else {
                panic!("missing {kind:?}.{member}")
            };
            let ScriptBindingTarget::Parameter {
                address: ScriptParameterAddress::Native { node, parameter },
                layer,
                representation,
            } = &binding.target
            else {
                panic!("native parameter")
            };
            let expected = match (kind, member) {
                (ModuleType::SignalMonitor, "time") => "time_scale",
                (ModuleType::SignalMonitor, "trig") => "trigger_level",
                (ModuleType::SignalMonitor, "freeze") => "initially_frozen",
                (ModuleType::Mseg, "segments") => "active_count",
                (ModuleType::Mseg, "sustain_seg") => "sustain_segment",
                (ModuleType::Mseg, "loop") => "loop_enabled",
                _ => member,
            };
            assert_eq!(parameter.as_str(), expected, "{kind:?}.{member}");
            assert_eq!(*layer, ModulationParameterLayer::Base);
            assert_eq!(
                *representation,
                ScriptParameterRepresentation::NormalizedDescriptor
            );
            let bindings = bindings.unwrap();
            assert_eq!(
                *node,
                retained(
                    bindings
                        .resolve(
                            source.primary(),
                            &pointer("/patch"),
                            &format!("{}-1", kind.prefix())
                        )
                        .unwrap()
                )
                .node()
            );
            if kind == ModuleType::Mseg && member.starts_with("seg") && member != "segments" {
                segment_roles += 1;
            }
            let mut report =
                ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
            trace.emit_report(&mut report).unwrap();
            let report = report.finish().unwrap();
            assert!(report.entries().any(|entry| matches!(entry.action(), ReportAction::Unqualified { capability, .. } if capability.as_str()=="v1_script_execution")));
            fields += 1;
        }
    }
    assert_eq!(fields, 58);
    assert_eq!(segment_roles, 48);
}

#[test]
fn script_missing_cross_graph_and_invalid_references_preserve_source_without_zero_bindings() {
    use synth_project_v2::graph::NodeDefinition;
    let text = "src a = lfo-6.out\nsrc b = cmp-1.threshold\nsrc c = scr-8.old\nsrc d = osc-70000.out\nsrc e = flt-7.Unknown\nsrc f = kin-1.vel\nout = a+b+c+d+e+f";
    let source = captured(&graph(
        &[
            scripted(ModuleType::AudioScript, 1, text, "{}"),
            basic(ModuleType::Lfo, "lfo-6"),
            basic(ModuleType::Lfo, "lfo-06"),
            basic(ModuleType::Compressor, "cmp-1"),
            scripted(ModuleType::Script, 8, "out = 0", r#"{"old":0.5}"#),
            basic(ModuleType::Filter, "flt-7"),
            basic(ModuleType::KineticModulator, "kin-1"),
        ],
        "[]",
    ));
    let (candidate, assets, trace, _) = prepare(source.primary().clone());
    let document = candidate.validate(&assets).unwrap();
    let NodeDefinition::Script(script) =
        &document.data().instruments[0].patch.graph.nodes[0].definition
    else {
        panic!("Script")
    };
    assert_eq!(
        script.domain(),
        synth_project_v2::scripts::ScriptDomain::AudioStereo
    );
    assert_eq!(script.source().as_str(), text);
    assert!(script.bindings().rows().is_empty());
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    for code in [
        "v1_script_omitted_binding_owner",
        "v1_script_cross_graph_binding",
        "v1_script_inactive_knob_binding",
        "v1_script_invalid_source_address",
        "v1_script_missing_source_member",
        "v1_script_unsupported_kinetic_output",
    ] {
        assert!(report.entries().any(|entry| matches!(entry.action(), ReportAction::Unqualified { capability, .. } if capability.as_str()==code)), "{code}");
    }
}

#[test]
fn script_reports_reject_old_profiles_and_changed_values_and_poison_completion() {
    let raw = graph(
        &[scripted(
            ModuleType::Script,
            1,
            "param drive = 0.5\nout = drive",
            r#"{"drive":0.75}"#,
        )],
        "[]",
    );
    let source = captured(&raw);
    let (candidate, assets, trace, _) = prepare(source.primary().clone());
    let document = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut old = ReportBuilder::new_v2(
        source.primary().clone(),
        &document,
        &catalogue,
        report_limits(),
    )
    .unwrap();
    assert!(matches!(
        trace.emit_report(&mut old),
        Err(ReportError::Version)
    ));
    assert!(matches!(old.finish(), Err(ReportError::Failed)));
    let (mut candidate, assets, trace, _) = prepare(source.primary().clone());
    use synth_project_v2::{
        graph::NodeDefinition,
        script_parameters::{ScriptKnobValue, ScriptStoredValue},
    };
    let node = &mut candidate.instruments[0].patch.graph.nodes[0];
    let NodeDefinition::Script(script) = &node.definition else {
        panic!("Script")
    };
    let id = script.parameters().entries()[0].id;
    node.definition = NodeDefinition::Script(
        script
            .with_values(vec![ScriptStoredValue {
                id,
                value: ScriptKnobValue::try_from(0.9).unwrap(),
            }])
            .unwrap(),
    );
    let document = candidate.validate(&assets).unwrap();
    let mut report = ReportBuilder::new_v4(source, &document, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut report),
        Err(ReportError::Destination)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
fn encoded(report: &ConversionReport) -> Value {
    serde_json::from_str(report.export_json()).unwrap()
}
fn row<'a>(report: &'a Value, path: &str, kind: &str) -> &'a Value {
    report["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["source_path"] == path && row["action"]["kind"] == kind)
        .unwrap()
}
#[test]
fn every_reference_free_kind_retains_headers_values_positions_and_fresh_entity_bindings() {
    let table: Value =
        serde_json::from_str(include_str!("../src/conversion/catalogue.json")).unwrap();
    let kinds: Vec<ModuleType> = table["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| serde_json::from_value(entry["kind"].clone()).unwrap())
        .filter(|kind| {
            !matches!(
                kind,
                ModuleType::Sampler
                    | ModuleType::Script
                    | ModuleType::AudioScript
                    | ModuleType::ModMatrix
            )
        })
        .collect();
    assert_eq!(kinds.len(), 71);
    let modules: Vec<_> = kinds
        .iter()
        .map(|kind| {
            module(
                *kind,
                &format!("{}-0", kind.prefix()),
                r#"{"x":12.5,"y":-4}"#,
                r#", "description":"Retained", "parameters":{}, "extra/~":1e1000"#,
            )
        })
        .collect();
    for version in ["1.0", "1.1"] {
        let source = source_version(
            &format!(r#"{{"modules":[{}],"connections":[]}}"#, modules.join(",")),
            version,
        );
        let (data, assets, trace, bindings) = prepare(source.clone());
        let bindings = bindings.unwrap();
        assert_eq!(data.instruments[0].patch.graph.nodes.len(), 42);
        assert_eq!(data.instruments[0].channel.inserts.nodes.len(), 29);
        assert_eq!(data.editor.layouts[0].nodes.len(), 71);
        for kind in &kinds {
            let binding = retained(
                bindings
                    .resolve(
                        &source,
                        &pointer("/patch"),
                        &format!("{}-+0", kind.prefix()),
                    )
                    .unwrap(),
            );
            assert_eq!(binding.kind(), *kind);
            let graph = if kind.is_voice_module() {
                &data.instruments[0].patch.graph
            } else {
                &data.instruments[0].channel.inserts
            };
            assert_eq!(binding.graph(), graph.id);
            assert_eq!(
                graph
                    .nodes
                    .iter()
                    .find(|node| node.id == binding.node())
                    .unwrap()
                    .description,
                "Retained"
            );
        }
        let native = data.validate(&assets).unwrap();
        let output = encoded(&report(source, &native, trace));
        assert_eq!(output["header"]["source_version"], version);
        assert_eq!(
            output["entries"]
                .as_array()
                .unwrap()
                .iter()
                .filter(
                    |entry| entry["action"]["capability"] == "v1_project_observation_not_installed"
                )
                .count(),
            4
        );
        for (index, kind) in kinds.iter().enumerate() {
            let base = format!("/patch/modules/{index}");
            if *kind == ModuleType::RandomGates {
                assert_eq!(
                    row(&output, &format!("{base}/type"), "normalized")["action"]["policy"],
                    "v2_random_gates_local_voice_seed"
                );
            }
            if matches!(kind, ModuleType::SpectralBlur | ModuleType::PhaseVocoder) {
                let normalized = row(&output, &format!("{base}/type"), "normalized");
                assert!(
                    normalized["action"]["policy"]
                        .as_str()
                        .unwrap()
                        .contains("retains_window_tails")
                );
            }
            assert_eq!(
                row(&output, &format!("{base}/extra~1~0"), "omitted")["source"]["json"],
                "1e1000"
            );
            assert_eq!(
                row(&output, &format!("{base}/position/x"), "exact")["native_json"],
                "12.5"
            );
            assert_eq!(
                row(&output, &format!("{base}/description"), "exact")["native_json"],
                r#""Retained""#
            );
        }
        assert_eq!(
            row(&output, "/patch", "unqualified")["action"]["capability"],
            "v1_graph_execution"
        );
    }
}
#[test]
fn census_omits_all_canonical_collisions_and_every_dependent_connection() {
    let source = graph(
        &[
            basic(ModuleType::Oscillator, "osc-1"),
            basic(ModuleType::Oscillator, "osc-01"),
            basic(ModuleType::Amplifier, "amp-0"),
            basic(ModuleType::Filter, "osc-2"),
            r#"{"id":"osc-3","type":"future_kind","position":{}}"#.to_owned(),
            r#"{"id":"osc-+3","type":"oscillator","position":{}}"#.to_owned(),
        ],
        r#"[{"from":["osc-1","out"],"to":["amp-0","in"]},{"from":["osc-2","out"],"to":["amp-0","in"]},{"from":["osc-3","out"],"to":["amp-0","in"]},{"from":["osc-99","out"],"to":["amp-0","in"]}]"#,
    );
    let (data, assets, trace, bindings) = prepare(source.clone());
    assert_eq!(data.instruments[0].patch.graph.nodes.len(), 2);
    assert_eq!(data.instruments[0].patch.graph.edges.len(), 1);
    assert_eq!(
        bindings
            .unwrap()
            .resolve(&source, &pointer("/patch"), "osc-1")
            .unwrap(),
        ModuleResolution::Omitted
    );
    let native = data.validate(&assets).unwrap();
    let output = encoded(&report(source, &native, trace));
    for index in [0, 1, 4, 5] {
        assert_eq!(
            row(&output, &format!("/patch/modules/{index}"), "omitted")["action"]["reason"],
            "invalid_identity"
        );
    }
    for index in [0, 2] {
        assert_eq!(
            row(&output, &format!("/patch/connections/{index}"), "omitted")["action"]["reason"],
            "dependent_omission"
        );
    }
    assert_eq!(
        row(&output, "/patch/connections/3", "omitted")["action"]["reason"],
        "invalid_identity"
    );
}
#[test]
fn direct_position_decode_defaults_underflow_signed_zero_and_additive_fields_are_reported() {
    let source = graph(
        &[
            module(
                ModuleType::Amplifier,
                "amp-1",
                r#"{"x":1e-1000,"y":-0.0,"extra/key":[1e1000]}"#,
                r#", "description":null, "scripts":{"1":"opaque"}"#,
            ),
            module(
                ModuleType::Amplifier,
                "amp-2",
                r#"{"x":1e1000,"y":"bad"}"#,
                "",
            ),
            r#"{"id":"amp-3","type":"amplifier","position":null}"#.into(),
            r#"{"id":"amp-4","type":"amplifier"}"#.into(),
            module(ModuleType::Amplifier, "amp-5", r#"{"x":0.1,"y":2}"#, ""),
        ],
        "[]",
    );
    let source = captured(&source);
    let (data, assets, trace, _) = prepare(source.primary().clone());
    for layout in &data.editor.layouts[0].nodes[..4] {
        assert_eq!(layout.position.x.as_f32().to_bits(), 0.0_f32.to_bits());
        assert_eq!(layout.position.y.as_f32().to_bits(), 0.0_f32.to_bits());
    }
    let native = data.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let (_, _, old_trace, _) = prepare(source.primary().clone());
    let mut old = ReportBuilder::new_v2(
        source.primary().clone(),
        &native,
        &catalogue,
        report_limits(),
    )
    .unwrap();
    assert!(matches!(
        old_trace.emit_report(&mut old),
        Err(ReportError::Version)
    ));
    assert!(old.finish().is_err());
    let mut builder = ReportBuilder::new_v4(source, &native, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let output = encoded(&builder.finish().unwrap());
    for (path, reason) in [
        ("/patch/modules/0/position/x", "source_numeric"),
        ("/patch/modules/0/position/y", "source_type"),
        ("/patch/modules/0/description", "native_default"),
        ("/patch/modules/1/position/x", "native_default"),
        ("/patch/modules/1/position/y", "native_default"),
        ("/patch/modules/1/description", "source_default"),
        ("/patch/modules/2/position", "native_default"),
        ("/patch/modules/3/position", "native_default"),
        ("/patch/modules/4/position/x", "source_numeric"),
    ] {
        assert_eq!(row(&output, path, "normalized")["action"]["reason"], reason);
    }
    assert_eq!(
        row(&output, "/patch/modules/0/position/extra~1key", "omitted")["source"]["json"],
        "[1e1000]"
    );
    assert_eq!(
        row(&output, "/patch/modules/0/scripts", "omitted")["action"]["reason"],
        "source_ignored"
    );
    assert_eq!(
        row(&output, "/patch/modules/0/scripts", "omitted")["source"]["json"],
        r#"{"1":"opaque"}"#
    );
    let source = graph(
        &[module(
            ModuleType::Amplifier,
            "amp-1",
            r#"{"x":-1e-1000,"y":-1e-50}"#,
            " ",
        )],
        "[]",
    );
    let (data, assets, trace, _) = prepare(source.clone());
    let native = data.validate(&assets).unwrap();
    let output = encoded(&report(source, &native, trace));
    for axis in ["x", "y"] {
        let path = format!("/patch/modules/0/position/{axis}");
        let rows: Vec<_> = output["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["source_path"] == path)
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["action"]["reason"], "source_numeric");
        assert_eq!(
            rows[1]["action"]["policy"],
            "native_zero_canonicalization_v1"
        );
        assert_eq!(
            rows[1]["action"]["evidence"]["before"]["bits"],
            (-0.0_f32).to_bits()
        );
        assert_eq!(
            rows[1]["action"]["evidence"]["after"]["bits"],
            0.0_f32.to_bits()
        );
    }
}
#[test]
fn duplicates_renames_cycles_bad_ports_and_malformed_tuples_have_explicit_dispositions() {
    let source = graph(
        &[
            basic(ModuleType::Amplifier, "amp-1"),
            basic(ModuleType::Amplifier, "amp-2"),
        ],
        r#"[
        {"from":["amp-1","left"],"to":["amp-2","in_l"],"extra/~":null},
        {"from":["amp-01","out_l"],"to":["amp-2","in_l"]},
        {"from":["amp-2","out"],"to":["amp-1","in"]},
        {"from":["amp-1","in"],"to":["amp-2","in"]},
        {"from":["amp-1","missing"],"to":["amp-2","in"]},
        {"from":["amp-1","out"],"to":["amp-2","in",3]}, null
    ]"#,
    );
    let (data, assets, trace, _) = prepare(source.clone());
    assert_eq!(data.instruments[0].patch.graph.edges.len(), 1);
    let edge = &data.instruments[0].patch.graph.edges[0];
    assert_eq!(edge.from.port.as_str(), "out_l");
    let native = data.validate(&assets).unwrap();
    let output = encoded(&report(source, &native, trace));
    assert_eq!(
        row(&output, "/patch/connections/0/from/1", "normalized")["native_json"],
        r#""out_l""#
    );
    assert_eq!(
        row(&output, "/patch/connections/0/extra~1~0", "omitted")["source"]["json"],
        "null"
    );
    assert_eq!(
        row(&output, "/patch/connections/1", "normalized")["action"]["policy"],
        "v1_connection_set_v1"
    );
    for index in 2..7 {
        assert_eq!(
            row(&output, &format!("/patch/connections/{index}"), "omitted")["action"]["reason"],
            "invalid_topology"
        );
    }
}
#[test]
fn bindings_refuse_foreign_captures_and_scopes_and_reports_follow_native_reordering() {
    let source = graph(
        &[
            basic(ModuleType::Amplifier, "amp-7"),
            basic(ModuleType::Oscillator, "osc-9"),
        ],
        r#"[{"from":["osc-9","out"],"to":["amp-7","in"]}]"#,
    );
    let (mut data, assets, trace, bindings) = prepare(source.clone());
    let bindings = bindings.unwrap();
    let foreign = Arc::new(
        SourceDocument::decode(
            Arc::from(source.text()),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    );
    assert!(matches!(
        bindings.resolve(&foreign, &pointer("/patch"), "amp-7"),
        Err(GraphConversionError::SourceContext)
    ));
    assert!(matches!(
        bindings.resolve(&source, &pointer("/other"), "amp-7"),
        Err(GraphConversionError::SourceContext)
    ));
    data.instruments[0].patch.graph.nodes.reverse();
    data.editor.layouts[0].nodes.reverse();
    let expected = retained(
        bindings
            .resolve(&source, &pointer("/patch"), "osc-9")
            .unwrap(),
    )
    .node();
    let native = data.validate(&assets).unwrap();
    let output = encoded(&report(source, &native, trace));
    let node = row(&output, "/patch/connections/0/from/0", "exact");
    assert_eq!(
        node["native_json"],
        serde_json::to_string(&expected).unwrap()
    );
}
#[test]
fn omitted_owner_required_pools_and_trusted_limits_never_publish_partial_parts() {
    for raw in [
        "null",
        "[]",
        "{}",
        r#"{"modules":[],"connections":null}"#,
        r#"{"modules":{},"connections":[]}"#,
    ] {
        let source = source(raw);
        let (data, assets, trace, bindings) = prepare(source.clone());
        assert!(bindings.is_none());
        assert!(data.instruments.is_empty());
        let native = data.validate(&assets).unwrap();
        let output = encoded(&report(source, &native, trace));
        assert_eq!(output["entries"].as_array().unwrap().len(), 1);
        assert_eq!(row(&output, "/patch", "omitted")["source"]["json"], raw);
    }
    let captured = graph(&[basic(ModuleType::Amplifier, "amp-1")], "[]");
    let (data, _) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let result = convert_with_limits(
        captured,
        &authority,
        GraphSourceLimits {
            modules: SavedModuleCount::new(0),
            connections: LegacyConnectionCount::new(0),
        },
    );
    assert!(matches!(result, Err(GraphConversionError::Limit)));
    assert_eq!(authority.snapshot(), &data.allocation);
    for raw in [
        r#"{"modules":[null],"connections":null}"#,
        r#"{"modules":null,"connections":[null]}"#,
        r#"{"modules":[],"connections":[null]}"#,
    ] {
        assert!(matches!(
            convert_with_limits(
                source(raw),
                &authority,
                GraphSourceLimits {
                    modules: SavedModuleCount::new(0),
                    connections: LegacyConnectionCount::new(0)
                }
            ),
            Err(GraphConversionError::Limit)
        ));
    }
    let empty = convert_with_limits(
        graph(&[], "[]"),
        &authority,
        GraphSourceLimits {
            modules: SavedModuleCount::new(0),
            connections: LegacyConnectionCount::new(0),
        },
    )
    .unwrap();
    let GraphConversionOutcome::Retained { parts, .. } = empty.outcome else {
        panic!("empty pools")
    };
    assert!(parts.voice.nodes.is_empty());
    assert!(parts.effects.nodes.is_empty());
    assert_eq!(
        empty
            .allocation
            .candidate_snapshot(&authority)
            .unwrap()
            .high_water()
            .as_u64(),
        data.allocation.high_water().as_u64() + 2
    );
    let missing = convert_with_limits(source("{}"), &authority, graph_limits()).unwrap();
    assert!(matches!(
        missing.outcome,
        GraphConversionOutcome::Omitted { .. }
    ));
    let no_patch = Arc::new(
        SourceDocument::decode(
            Arc::from(r#"{"file_type":"project","version":"1.1"}"#),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(100),
                pointer_bytes: JsonPointerBytes::new(1000),
            },
        )
        .unwrap(),
    );
    let missing = convert_with_limits(no_patch, &authority, graph_limits()).unwrap();
    let GraphConversionOutcome::MissingOwner { path } = missing.outcome else {
        panic!("recoverable missing owner")
    };
    assert_eq!(path, pointer("/patch"));
    assert_eq!(
        missing
            .allocation
            .candidate_snapshot(&authority)
            .unwrap()
            .high_water()
            .as_u64(),
        data.allocation.high_water().as_u64() + 2
    );
}
#[test]
fn header_edge_layout_source_and_report_budget_failures_poison_completion() {
    for mutation in 0..5 {
        let source = graph(
            &[
                basic(ModuleType::Amplifier, "amp-1"),
                basic(ModuleType::Amplifier, "amp-2"),
            ],
            r#"[{"from":["amp-1","out"],"to":["amp-2","in"]}]"#,
        );
        let (mut data, assets, trace, _) = prepare(source.clone());
        match mutation {
            0 => data.instruments[0].patch.graph.nodes[0].description = "Changed".into(),
            1 => {
                data.instruments[0].patch.graph.edges[0].from.port =
                    "out_l".to_owned().try_into().unwrap()
            }
            2 => data.editor.layouts[0].nodes.clear(),
            _ => {}
        }
        let native = data.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = report_limits();
        if mutation == 4 {
            limits.entries = ReportEntries::new(0);
        }
        let report_source = if mutation == 3 {
            Arc::new(
                SourceDocument::decode(
                    Arc::from(source.text()),
                    SourceLimits {
                        envelope: FormatReadLimits::DEFAULT,
                        values: JsonValueCount::new(1000),
                        pointer_bytes: JsonPointerBytes::new(100_000),
                    },
                )
                .unwrap(),
            )
        } else {
            source
        };
        let mut builder =
            ReportBuilder::new_v2(report_source, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
    let source = graph(&[basic(ModuleType::Amplifier, "amp-1")], "[]");
    let (mut data, assets, trace, _) = prepare(source.clone());
    let moved = data.instruments[0].patch.graph.nodes.remove(0);
    data.instruments[0].channel.insert_order.push(moved.id);
    data.instruments[0].channel.inserts.nodes.push(moved);
    let native = data.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v2(source, &native, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut builder),
        Err(ReportError::Destination)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    // Omitted pools may not be quietly replaced by an empty retained instrument.
    let source = source_version(r#"{"modules":null,"connections":[]}"#, "1.1");
    let (mut data, assets, trace, _) = prepare(source.clone());
    let (mut kept, _, _, _) = prepare(graph(&[], "[]"));
    data.instruments.append(&mut kept.instruments);
    data.allocation = kept.allocation;
    let native = data.validate(&assets).unwrap();
    let mut builder = ReportBuilder::new_v2(source, &native, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut builder),
        Err(ReportError::Destination)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
}

#[test]
fn stale_prefixes_keep_declared_types_and_prefix_based_port_migration() {
    let source = graph(
        &[
            basic(ModuleType::Oscillator, "amp-1"),
            basic(ModuleType::Amplifier, "osc-2"),
            basic(ModuleType::Delay, "osc-3"),
            basic(ModuleType::Amplifier, "amp-4"),
        ],
        r#"[
        {"from":["amp-1","left"],"to":["osc-2","in"]},
        {"from":["osc-2","left"],"to":["amp-4","in"]},
        {"from":["osc-3","out"],"to":["osc-2","in"]}
    ]"#,
    );
    let (data, assets, trace, bindings) = prepare(source.clone());
    let bindings = bindings.unwrap();
    assert_eq!(data.instruments[0].patch.graph.nodes.len(), 3);
    assert_eq!(data.instruments[0].channel.inserts.nodes.len(), 1);
    assert_eq!(data.instruments[0].patch.graph.edges.len(), 1);
    for (id, kind, voice) in [
        ("amp-1", ModuleType::Oscillator, true),
        ("osc-2", ModuleType::Amplifier, true),
        ("osc-3", ModuleType::Delay, false),
    ] {
        let binding = retained(bindings.resolve(&source, &pointer("/patch"), id).unwrap());
        assert_eq!(binding.kind(), kind);
        assert_eq!(
            binding.graph(),
            if voice {
                data.instruments[0].patch.graph.id
            } else {
                data.instruments[0].channel.inserts.id
            }
        );
    }
    let native = data.validate(&assets).unwrap();
    let output = encoded(&report(source, &native, trace));
    for index in 0..3 {
        assert_eq!(
            row(
                &output,
                &format!("/patch/modules/{index}/id"),
                "unqualified"
            )["action"]["capability"],
            "v1_id_prefix_type_disagreement"
        );
    }
    assert_eq!(
        row(&output, "/patch/connections/0/from/1", "normalized")["native_json"],
        r#""out_l""#
    );
    for index in [1, 2] {
        assert_eq!(
            row(&output, &format!("/patch/connections/{index}"), "omitted")["action"]["reason"],
            "invalid_topology"
        );
    }
}
#[test]
fn pending_kinds_binding_states_and_foreign_instrument_pairs_refuse_false_reports() {
    let captured = graph(
        &[basic(
            ModuleType::Sampler,
            &format!("{}-1", ModuleType::Sampler.prefix()),
        )],
        "[]",
    );
    let (data, _) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    assert!(matches!(
        convert_with_limits(captured, &authority, graph_limits()),
        Err(GraphConversionError::PendingKind(ModuleType::Sampler))
    ));
    let graph_id = data.master.effects.id;
    assert!(matches!(
        InstrumentGraphTargets::new(graph_id, graph_id),
        Err(GraphConversionError::DestinationAlias)
    ));
    let source = graph(
        &[
            basic(ModuleType::Amplifier, "amp-1"),
            basic(ModuleType::Amplifier, "amp-01"),
            basic(ModuleType::Oscillator, "osc-1"),
        ],
        "[]",
    );
    let (mut data, assets, trace, bindings) = prepare(source.clone());
    let bindings = bindings.unwrap();
    assert_eq!(
        bindings
            .resolve(&source, &pointer("/patch"), "amp-1")
            .unwrap(),
        ModuleResolution::Omitted
    );
    assert_eq!(
        bindings
            .resolve(&source, &pointer("/patch"), "amp-2")
            .unwrap(),
        ModuleResolution::Undeclared
    );
    assert_eq!(
        bindings
            .resolve(&source, &pointer("/patch"), "not-an-id")
            .unwrap(),
        ModuleResolution::InvalidAddress
    );
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut allocation = authority.begin();
    let mut other = data.instruments[0].clone();
    other.id = allocation.allocate().unwrap();
    other.patch.id = allocation.allocate().unwrap();
    other.channel.id = allocation.allocate().unwrap();
    other.patch.graph.id = allocation.allocate().unwrap();
    other.patch.graph.nodes.clear();
    other.patch.graph.edges.clear();
    other.patch.graph.output = None;
    other.channel.inserts = std::mem::replace(
        &mut data.instruments[0].channel.inserts,
        synth_project_v2::graph::GraphDefinition {
            id: allocation.allocate().unwrap(),
            nodes: vec![],
            edges: vec![],
            output: None,
        },
    );
    data.instruments.push(other);
    data.allocation = allocation.candidate_snapshot(&authority).unwrap();
    let native = data.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v2(source, &native, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut builder),
        Err(ReportError::Destination)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
}

#[test]
fn vowel_cv_reports_block_size_sensitivity_only_for_a_connected_input() {
    for kind in [ModuleType::AmFormant, ModuleType::FormantFilter] {
        let id = format!("{}-1", kind.prefix());
        for connected in [false, true] {
            let edges = if connected {
                serde_json::json!([{"from":["env-1","out"], "to":[id,"vowel_cv"]}])
            } else {
                serde_json::json!([])
            };
            let captured = graph(
                &[basic(ModuleType::Envelope, "env-1"), basic(kind, &id)],
                &edges.to_string(),
            );
            let (candidate, assets, trace, _) = prepare(captured.clone());
            let native = candidate.validate(&assets).unwrap();
            let report = report(captured, &native, trace);
            assert_eq!(report.entries().any(|entry|matches!(entry.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_vowel_cv_depends_on_processing_block_size")),connected,"{kind:?}");
        }
    }
}

#[test]
fn keyboard_panner_and_its_left_output_are_retained_without_hiding_pending_native_consumers() {
    let captured = graph(
        &[
            basic(
                ModuleType::KeyboardPanner,
                &format!("{}-1", ModuleType::KeyboardPanner.prefix()),
            ),
            basic(ModuleType::Amplifier, "amp-1"),
        ],
        &format!(
            r#"[{{"from":["{}-1","out_l"],"to":["amp-1","in"]}}]"#,
            ModuleType::KeyboardPanner.prefix()
        ),
    );
    let (candidate, assets, trace, bindings) = prepare(captured.clone());
    let bindings = bindings.unwrap();
    assert!(matches!(
        bindings
            .resolve(
                &captured,
                &pointer("/patch"),
                &format!("{}-1", ModuleType::KeyboardPanner.prefix())
            )
            .unwrap(),
        ModuleResolution::Retained(_)
    ));
    let voice = &candidate.instruments[0].patch.graph;
    assert_eq!(voice.nodes.len(), 2);
    assert_eq!(voice.edges.len(), 1);
    assert_eq!(voice.edges[0].from.port.as_str(), "out_l");
    let native = candidate.validate(&assets).unwrap();
    report(captured, &native, trace)
        .verify_candidate(&native)
        .unwrap();
    {
        let kind = ModuleType::Sampler;
        let source = graph(&[basic(kind, &format!("{}-1", kind.prefix()))], "[]");
        let (data, _) = fixture::fixture();
        let authority = AllocationAuthority::open(data.allocation);
        assert!(
            matches!(convert_with_limits(source,&authority,graph_limits()),Err(GraphConversionError::PendingKind(actual)) if actual==kind)
        );
    }
}

#[test]
fn positional_patch_modules_positions_and_connections_keep_real_source_coordinates() {
    let source = source(
        r#"["Patch",null,"1",null,null,null,[],[["osc-3","oscillator",[0.1,-0.0,1e1000],"Source",{},null,1e1000],["amp-1","amplifier",[2,3]]],[[["osc-3","out"],["amp-1","in"],1e1000]]]"#,
    );
    let capture = captured(&source);
    let source = capture.primary().clone();
    let (candidate, assets, trace, bindings) = prepare(source.clone());
    let bindings = bindings.unwrap();
    assert!(matches!(
        bindings
            .resolve(&source, &pointer("/patch"), "osc-3")
            .unwrap(),
        ModuleResolution::Retained(_)
    ));
    assert_eq!(candidate.instruments[0].patch.graph.nodes.len(), 2);
    assert_eq!(candidate.instruments[0].patch.graph.edges.len(), 1);
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    let paths: Vec<_> = report
        .entries()
        .map(|entry| entry.path().as_str().to_owned())
        .collect();
    for expected in [
        "/patch/7/0/0",
        "/patch/7/0/1",
        "/patch/7/0/2/0",
        "/patch/7/0/2/1",
        "/patch/7/0/2/2",
        "/patch/7/0/3",
        "/patch/7/0/6",
        "/patch/8/0/0/0",
        "/patch/8/0/1/1",
        "/patch/8/0/2",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "missing {expected}: {paths:?}"
        );
    }
    assert!(
        report
            .entries()
            .filter(|entry| entry.original() == Some("1e1000"))
            .count()
            >= 3
    );
    // The short amplifier record has no parameters/description slot. Defaults
    // anchor at its actual record, never absent positional leaves.
    assert!(
        report
            .entries()
            .any(|entry| entry.path().as_str() == "/patch/7/1"
                && matches!(
                    entry.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceDefault,
                        ..
                    }
                ))
    );
    assert!(!paths.iter().any(|path| path.starts_with("/patch/7/1/4")));
    assert!(!paths.iter().any(|path| path == "/patch/7"));
    assert!(!paths.iter().any(|path| path.contains("/modules")
        || path.contains("/parameters")
        || path.contains("/position")));
}

#[test]
fn positional_script_audio_script_and_matrix_bind_values_programs_and_reports() {
    for kind in [
        ModuleType::Script,
        ModuleType::AudioScript,
        ModuleType::ModMatrix,
    ] {
        let row = serde_json::to_string(&json!([
            format!("{}-1",kind.prefix()),kind,[1,2],"Source",{}, {"1":"out = 0.5"}
        ]))
        .unwrap();
        for missing in [false, true] {
            let row = if missing {
                serde_json::to_string(&json!([format!("{}-1", kind.prefix()), kind, [1, 2]]))
                    .unwrap()
            } else {
                row.clone()
            };
            let input = source(&format!(
                r#"["Patch",null,"1",null,null,null,[],[{row}],[]]"#
            ));
            let capture = captured(&input);
            let (candidate, assets, trace, bindings) = prepare(capture.primary().clone());
            assert!(bindings.is_some());
            assert_eq!(candidate.instruments[0].patch.graph.nodes.len(), 1);
            let native = candidate.validate(&assets).unwrap();
            let catalogue = Catalogue::builtin().unwrap();
            let mut builder =
                ReportBuilder::new_v4(capture.clone(), &native, &catalogue, report_limits())
                    .unwrap();
            trace.emit_report(&mut builder).unwrap();
            let report = builder.finish().unwrap();
            assert_eq!(
                report
                    .entries()
                    .any(|entry| entry.path().as_str() == "/patch/7/0/5/1"),
                !missing,
                "{kind:?}"
            );
            if missing {
                assert!(
                    !report
                        .entries()
                        .any(|entry| entry.path().as_str().starts_with("/patch/7/0/5"))
                );
                assert!(
                    report
                        .entries()
                        .any(|entry| entry.path().as_str() == "/patch/7/0")
                );
            }
            assert!(
                !report
                    .entries()
                    .any(|entry| entry.path().as_str().contains("/scripts")
                        || entry.path().as_str().contains("/parameters"))
            );
        }
    }
}

#[test]
fn mixed_record_collisions_and_positional_pool_limits_precede_content_filtering() {
    let source = source(
        r#"{"modules":[{"id":"osc-1","type":"oscillator","position":[0,0]},["osc-01","filter",[0,0]],["amp-2","amplifier",[0,0]]],"connections":[[["osc-1","out"],["amp-2","in"]]]}"#,
    );
    let (candidate, assets, trace, bindings) = prepare(source.clone());
    let bindings = bindings.unwrap();
    assert_eq!(
        bindings
            .resolve(&source, &pointer("/patch"), "osc-1")
            .unwrap(),
        ModuleResolution::Omitted
    );
    assert_eq!(candidate.instruments[0].patch.graph.nodes.len(), 1);
    let native = candidate.validate(&assets).unwrap();
    let report = report(source, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/patch/connections/0"
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::DependentOmission
                    }
                ))
    );
    let authority = AllocationAuthority::open(fixture::fixture().0.allocation);
    let source = source_version(
        r#"["Patch",null,"1",null,null,null,[],[null,3],false]"#,
        "1.0",
    );
    assert!(matches!(
        convert_with_limits(
            source,
            &authority,
            GraphSourceLimits {
                modules: SavedModuleCount::new(1),
                connections: LegacyConnectionCount::new(0)
            }
        ),
        Err(GraphConversionError::Limit)
    ));
}

#[test]
fn tagged_unit_discriminators_follow_actual_enum_decoding_without_accepting_invalid_payloads() {
    let source = source(
        r#"{"modules":[{"id":"osc-1","type":{"oscillator":null},"position":[0,0]},["amp-2",{"amplifier":null},[0,0]],["flt-3",{"filter":0},[0,0]]],"connections":[]}"#,
    );
    let (candidate, assets, trace, bindings) = prepare(source.clone());
    let bindings = bindings.unwrap();
    assert_eq!(candidate.instruments[0].patch.graph.nodes.len(), 2);
    assert!(matches!(
        bindings
            .resolve(&source, &pointer("/patch"), "osc-1")
            .unwrap(),
        ModuleResolution::Retained(_)
    ));
    assert_eq!(
        bindings
            .resolve(&source, &pointer("/patch"), "flt-3")
            .unwrap(),
        ModuleResolution::Omitted
    );
    let native = candidate.validate(&assets).unwrap();
    let report = report(source, &native, trace);
    assert!(
        report
            .entries()
            .any(|entry| entry.path().as_str() == "/patch/modules/2"
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidTopology
                    }
                ))
    );
    assert!(
        report
            .entries()
            .any(|entry| entry.original() == Some(r#"{"oscillator":null}"#)
                && matches!(entry.action(), ReportAction::Exact { .. }))
    );
}
