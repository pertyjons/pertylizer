//! Original-capture pooled Note Grid construction, independent of V1 execution.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::{
    document::ProjectDocument,
    identity::ProjectNamespace,
    note_grid::{NoteGrid, NoteGridConfig, NoteGridOutput},
};
use synth_v1_import::{
    authoring::{
        saved_note_config::{
            LegacyNoteConfigBytes, LegacyNoteConfigEntries, LegacyNoteConfigLimits,
            SavedLegacyNoteConfig,
        },
        saved_note_pool::{LegacyNotePoolEdgeCount, LegacyNotePoolNodeCount},
    },
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn limits() -> ProjectNoteGraphLimits {
    ProjectNoteGraphLimits {
        fields: SourceRecordFieldCount::new(100),
        nodes: LegacyNotePoolNodeCount::new(200),
        nodes_per_graph: LegacyNotePoolNodeCount::new(100),
        edges: LegacyNotePoolEdgeCount::new(200),
        edges_per_graph: LegacyNotePoolEdgeCount::new(100),
        metadata: LegacyNotePoolNodeCount::new(200),
        configuration_entries: LegacyNoteConfigEntries::new(100),
    }
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(20_000),
        encoded_bytes: ReportBytes::new(10_000_000),
        native_capture_bytes: ReportBytes::new(10_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(10_000_000),
    }
}
fn input(graphs: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"patterns":[],"tracks":[],"return_busses":[{"id":7}],"note_graphs":graphs}})
}
fn graph(id: u32, nodes: Value, edges: Value) -> Value {
    json!({"id":id,"name":"Graph","nodes":nodes,"connections":edges})
}
fn edge(from: u32, to: u32) -> Value {
    json!({"from":from,"to":to,"port":"NoteStream"})
}
fn setup(data: Value) -> Fixture {
    let mut fixture = Fixture::new(data, &[], &[7]);
    let (owners,allocation)=reserve_project_note_owners(fixture.owners,fixture.allocation,&fixture.authority,ProjectNoteOwnerLimits {
        fields:SourceRecordFieldCount::new(100),
        notes:synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount::new(100),
        notes_per_pattern:synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount::new(100),
    }).unwrap();
    fixture.owners = owners;
    fixture.allocation = allocation;
    fixture
}
fn install(f: &mut Fixture) -> ProjectNoteGraphsTrace {
    let p =
        prepare_project_note_graphs(&f.owners, &mut f.allocation, &f.authority, limits()).unwrap();
    f.candidate.note_graphs.extend(p.graphs);
    f.candidate.editor.layouts.extend(p.layouts);
    p.trace
}
fn emit(f: &Fixture, native: &ProjectDocument, trace: ProjectNoteGraphsTrace) -> ConversionReport {
    assert_eq!(native.data().returns[0].id, f.bus(7));
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
fn qualified(value: &Value) -> NoteGridConfig {
    let source: synth_sequencer::note_graph::NoteModuleConfig =
        serde_json::from_str(&value.to_string()).unwrap();
    let raw = serde_json::to_string(&source).unwrap();
    SavedLegacyNoteConfig::parse(
        &raw,
        LegacyNoteConfigLimits {
            bytes: LegacyNoteConfigBytes::new(100_000),
            step_levels: LegacyNoteConfigEntries::new(100),
            custom_offsets: LegacyNoteConfigEntries::new(100),
        },
    )
    .unwrap()
    .project()
    .unwrap()
    .into_parts()
    .0
}
fn assert_source_unit_note_ports() {
    for tag in ["NoteStream", "Value", "Gate"] {
        let actual: synth_sequencer::note_graph::NotePortType =
            serde_json::from_value(json!({tag:null})).unwrap();
        assert_eq!(serde_json::to_value(actual).unwrap(), json!(tag));
    }
}

#[test]
fn all_twelve_node_kinds_keep_actual_v1_defaults_requests_and_scoped_metadata() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let mut configs = vec![
                json!({"Processor":{"ScaleQuantize":{}}}),
                json!({"Processor":{"Chord":{}}}),
                json!({"Processor":{"Arpeggiator":{"octaves":255}}}),
                json!({"Processor":{"Humanize":{"seed":u64::MAX}}}),
                json!({"Euclidean":{}}),
                json!({"ProbabilityGate":{"seed":u64::MAX}}),
                json!({"NoteLfo":{"shape":{"Saw":null},"future":99}}),
                json!({"StepLfo":{"steps":[]}}),
                json!({"NoteEnvelope":{"trigger":{"StreamOnset":null}}}),
                json!({"NoteScriptTransform":{"source":"uncompiled authored source"}}),
                json!({"NoteDelay":{"delay_ticks":u32::MAX,"repeats":255}}),
                json!({"Ratchet":{"sub_ticks":u32::MAX,"count":0}}),
            ];
            if positional {
                configs[4] = json!({"Euclidean":[16,4,0,240,60,0.5]});
                configs[6] = json!({"NoteLfo":[{"Triangle":null},960,0.25,0.75]});
                configs[10] = json!({"NoteDelay":[u32::MAX,255,0.25]});
            }
            let expected = configs.iter().map(qualified).collect::<Vec<_>>();
            let nodes = Value::Object(
                configs
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v))
                    .collect(),
            );
            let mut source = graph(9, nodes, json!([]));
            source["description"] = json!("Authored graph");
            source["color"] = json!({"r":1,"g":2,"b":3});
            source["node_descriptions"] = json!({"0":"First","11":"Last","999":"Orphan"});
            source["node_positions"] = json!({"11":{"x":-0.0,"y":2},"0":[1,2]});
            let mut old: synth_sequencer::note_graph::NoteGraph =
                serde_json::from_str(&source.to_string()).unwrap();
            old.rebuild_derived().unwrap();
            assert_eq!(
                serde_json::to_value(old.stream_output_node()).unwrap(),
                json!(0)
            );
            let mut data = input(json!([
                source,
                graph(10, json!({"0":{"Processor":{"Humanize":{}}}}), json!([]))
            ]));
            data["version"] = json!(version);
            let mut f = setup(data);
            f.candidate.seed = None;
            let trace = install(&mut f);
            let native = f.native();
            let first = &native.data().note_graphs[0];
            assert_eq!(
                first
                    .nodes
                    .iter()
                    .map(|n| n.config.clone())
                    .collect::<Vec<_>>(),
                expected
            );
            assert_eq!(first.output, NoteGridOutput::Node(first.nodes[0].id));
            assert_ne!(first.nodes[0].id, native.data().note_graphs[1].nodes[0].id);
            assert_eq!(first.nodes[0].description, "First");
            assert_eq!(first.nodes[11].description, "Last");
            assert_eq!(native.data().editor.layouts[0].nodes.len(), 2);
            let report = emit(&f, &native, trace);
            if !positional {
                assert!(report.entries().any(|r| r.path().as_str()
                    == "/song/note_graphs/0/nodes/6/NoteLfo/future"
                    && matches!(
                        r.action(),
                        ReportAction::Omitted {
                            reason: Omission::UnknownField
                        }
                    )));
                assert!(report.entries().any(|r| r.path().as_str()
                    == "/song/note_graphs/0/nodes/6/NoteLfo"
                    && matches!(
                        r.action(),
                        ReportAction::Normalized {
                            reason: Normalization::SourceType,
                            ..
                        }
                    )));
            }
            assert!(report.entries().any(
                |r| r.path().as_str().ends_with("/node_descriptions/999")
                    && matches!(
                        r.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidIdentity
                        }
                    )
            ));
            assert!(report.entries().any(|r|matches!(r.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="native_seeded_note_graph_without_project_seed_not_executable")));
            assert!(report.entries().any(|r|matches!(r.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_note_script_compilation_and_execution_not_qualified")));
        }
    }
}
#[test]
fn terminal_selection_matches_actual_v1_longest_chain_and_numeric_source_ties() {
    for edges in [
        json!([]),
        json!([edge(20, 30)]),
        json!([edge(20, 30), edge(2, 10)]),
        json!([edge(2, 10), edge(10, 20), edge(20, 30)]),
    ] {
        let source = graph(
            0,
            json!({"30":{"ProbabilityGate":{}},"20":{"ProbabilityGate":{}},"10":{"ProbabilityGate":{}},"2":{"ProbabilityGate":{}},"0":{"NoteLfo":{}}}),
            edges,
        );
        let mut old: synth_sequencer::note_graph::NoteGraph =
            serde_json::from_str(&source.to_string()).unwrap();
        old.rebuild_derived().unwrap();
        let terminal = serde_json::to_value(old.stream_output_node())
            .unwrap()
            .as_u64()
            .unwrap();
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        let report = emit(&f, &native, trace);
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceType,policy,destination:ReportDestination::SnapshotField {field},..} if policy.as_str()=="v1_note_grid_drawn_spine_terminal_v1"&&field.as_str()=="/note_graphs/0/output")));
        let expected = report
            .entries()
            .find_map(|r| {
                if r.path().as_str() == format!("/song/note_graphs/0/nodes/{terminal}") {
                    match r.action() {
                        ReportAction::Exact {
                            destination: ReportDestination::Entity(id),
                        } => Some(id.ordinal()),
                        _ => None,
                    }
                } else {
                    None
                }
            })
            .unwrap();
        let NoteGridOutput::Node(output) = native.data().note_graphs[0].output else {
            panic!("output");
        };
        use synth_project_v2::identity::PersistentId;
        assert_eq!(output.ordinal(), expected);
    }
}
#[test]
fn invalid_leaves_preserve_siblings_full_step_tables_and_explicit_span_repairs() {
    let mut table = (0..66).map(|_| json!(0.25)).collect::<Vec<_>>();
    table[1] = json!(2);
    table[2] = json!("bad");
    table[3] = json!(-0.0);
    table[4] = json!(1e-50);
    table[5] = json!(1e100);
    let source = graph(
        0,
        json!({"0":{"Euclidean":{"steps":300,"pulses":400,"rotation":500,"step_len":u64::MAX,"pitch":255,"velocity":2}},"1":{"NoteEnvelope":{"attack":u64::MAX,"decay":480,"peak":0.25}},"2":{"Ratchet":{"count":300,"sub_ticks":u64::MAX,"decay":0.75}},"3":{"StepLfo":{"steps":table,"step_len":0}},"4":{"ProbabilityGate":{"probability":"bad","seed":u64::MAX}},"5":{"NoteScriptTransform":{}}}),
        json!([]),
    );
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    let nodes = &native.data().note_graphs[0].nodes;
    let NoteGridConfig::Euclidean {
        steps,
        pulses,
        rotation,
        step_length,
        pitch,
        ..
    } = nodes[0].config
    else {
        panic!("euclidean");
    };
    assert_eq!(
        (
            steps.get(),
            pulses.get(),
            rotation.get(),
            step_length.as_u64(),
            pitch.as_u8()
        ),
        (300, 400, 500, 0, 60)
    );
    let NoteGridConfig::Envelope {
        attack,
        decay,
        peak,
        ..
    } = nodes[1].config
    else {
        panic!("envelope");
    };
    assert_eq!(attack.as_u64(), u64::MAX);
    assert_eq!(decay.as_u64(), 0);
    assert_eq!(peak.as_normalized().as_f32(), 0.25);
    let NoteGridConfig::Ratchet {
        count,
        step_length,
        decay,
    } = nodes[2].config
    else {
        panic!("ratchet");
    };
    assert_eq!(count.get(), 300);
    assert_eq!(step_length.as_u64(), 0);
    assert_eq!(decay.as_normalized().as_f32(), 0.75);
    let NoteGridConfig::StepLfo { steps, .. } = &nodes[3].config else {
        panic!("steps");
    };
    assert_eq!(steps.len(), 66);
    assert_eq!(steps[1].as_normalized().as_f32(), 1.0);
    assert_eq!(steps[2].as_normalized().as_f32(), 0.0);
    assert_eq!(
        steps[3].as_normalized().as_f32().to_bits(),
        0.0f32.to_bits()
    );
    assert_eq!(steps[4].as_normalized().as_f32(), 0.0);
    let expected_overflow = serde_json::from_str::<synth_core::NormalizedValue>("1e100")
        .map_or(0.0, |value| value.as_f32());
    assert_eq!(steps[5].as_normalized().as_f32(), expected_overflow);
    let NoteGridConfig::ProbabilityGate { seed, .. } = nodes[4].config else {
        panic!("probability");
    };
    assert_eq!(seed.as_u64(), u64::MAX);
    assert_eq!(
        nodes[5].config,
        NoteGridConfig::Script {
            source: String::new()
        }
    );
    let report = emit(&f, &native, trace);
    assert_eq!(report.entries().filter(|r|matches!(r.action(),ReportAction::Normalized {policy,..} if policy.as_str()=="native_note_grid_span_overflow_zero_v1")).count(),3);
    assert!(report.entries().any(|r|matches!(r.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_note_step_runtime_cap_not_applied")));
    let extra = json!({"NoteLfo":["Sine",960,0.25,0.75,"extra"]});
    assert!(
        serde_json::from_str::<synth_sequencer::note_graph::NoteModuleConfig>(&extra.to_string())
            .is_err()
    );
    let mut f = setup(input(json!([graph(0, json!({"0":extra}), json!([]))])));
    let trace = install(&mut f);
    let native = f.native();
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/note_graphs/0/nodes/0/NoteLfo"
        && matches!(
            row.action(),
            ReportAction::Normalized {
                reason: Normalization::SourceRepair,
                ..
            }
        )));
}
#[test]
fn unsupported_nodes_bad_keys_and_conflicting_edges_have_no_identity_winner_or_bridge() {
    let source = graph(
        0,
        json!({"0":{"ProbabilityGate":{}},"1":{"Future":{}},"2":{"ProbabilityGate":{}},"3":{"ProbabilityGate":{}},"01":{"ProbabilityGate":{}}}),
        json!([edge(0, 1), edge(1, 2), edge(0, 2), edge(0, 3), edge(99, 2)]),
    );
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    let projected = &native.data().note_graphs[0];
    assert_eq!(projected.nodes.len(), 3);
    assert!(projected.edges.is_empty());
    let report = emit(&f, &native, trace);
    for (suffix, reason) in [
        ("/nodes/1", "unsupported"),
        ("/nodes/01", "identity"),
        ("/connections/0", "dependent"),
        ("/connections/1", "dependent"),
        ("/connections/2", "topology"),
        ("/connections/3", "topology"),
        ("/connections/4", "identity"),
    ] {
        assert!(
            report.entries().any(|r| r.path().as_str().ends_with(suffix)
                && matches!(
                    (r.action(), reason),
                    (
                        ReportAction::Omitted {
                            reason: Omission::UnsupportedKind,
                        },
                        "unsupported",
                    ) | (
                        ReportAction::Omitted {
                            reason: Omission::InvalidIdentity,
                        },
                        "identity",
                    ) | (
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission,
                        },
                        "dependent",
                    ) | (
                        ReportAction::Omitted {
                            reason: Omission::InvalidTopology,
                        },
                        "topology",
                    )
                )),
            "{suffix}"
        );
    }
    let source = graph(
        0,
        json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}},"2":{"Future":{}}}),
        json!([edge(0, 1), edge(1, 2)]),
    );
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().note_graphs[0].output, NoteGridOutput::Source);
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason:Normalization::NativeDefault,policy,..} if policy.as_str()=="native_note_graph_source_output_after_topology_omissions_v1")));
    let source = graph(
        0,
        json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}},"2":{"Future":{}},"5":{"ProbabilityGate":{}}}),
        json!([edge(0, 1), edge(1, 2)]),
    );
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(
        native.data().note_graphs[0].output,
        NoteGridOutput::Node(native.data().note_graphs[0].nodes[2].id)
    );
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceRepair,policy,..} if policy.as_str()=="native_note_graph_retained_authored_terminal_after_omissions_v1")));
    let source = graph(
        0,
        json!({"0":{"NoteLfo":{}},"1":{"NoteLfo":{}}}),
        json!([{"from":0,"to":1,"port":"Value"}]),
    );
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().note_graphs[0].output, NoteGridOutput::Source);
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceType,policy,destination:ReportDestination::SnapshotField {field},..} if policy.as_str()=="v1_note_grid_drawn_spine_terminal_v1"&&field.as_str()=="/note_graphs/0/output")));
    for (nodes, fallback) in [
        (json!({"x":{"ProbabilityGate":{}},"0":{"NoteLfo":{}}}), true),
        (json!({"4294967296":{"ProbabilityGate":{}}}), true),
        (json!({"x":{"Future":{}},"0":{"NoteLfo":{}}}), true),
        (json!({"x":{"NoteLfo":{}},"0":{"StepLfo":{}}}), false),
    ] {
        let mut f = setup(input(json!([graph(0, nodes, json!([]))])));
        let trace = install(&mut f);
        let native = f.native();
        assert_eq!(native.data().note_graphs[0].output, NoteGridOutput::Source);
        let report = emit(&f, &native, trace);
        let (expected, policy) = if fallback {
            (
                Normalization::NativeDefault,
                "native_note_graph_source_output_after_topology_omissions_v1",
            )
        } else {
            (
                Normalization::SourceType,
                "v1_note_grid_drawn_spine_terminal_v1",
            )
        };
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason,policy:actual,destination:ReportDestination::SnapshotField {field},..} if *reason==expected&&actual.as_str()==policy&&field.as_str()=="/note_graphs/0/output")));
    }
}
#[test]
fn source_value_and_gate_inputs_keep_roles_defaults_and_ignored_stream_indices() {
    assert_source_unit_note_ports();
    let source = graph(
        0,
        json!({"0":{"NoteLfo":{}},"1":{"StepLfo":{}},"2":{"ProbabilityGate":{}},"3":{"NoteScriptTransform":{"source":"out.pitch = in.pitch"}}}),
        json!([{"from":0,"to":2,"port":{"Value":null}},{"from":1,"to":3,"port":"Gate","to_input":3},{"from":2,"to":3,"port":"NoteStream","to_input":255}]),
    );
    let mut old: synth_sequencer::note_graph::NoteGraph =
        serde_json::from_str(&source.to_string()).unwrap();
    old.rebuild_derived().unwrap();
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().note_graphs[0].edges.len(), 3);
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|r| r.path().as_str().ends_with("/connections/2/to_input")
                && matches!(
                    r.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored
                    }
                ))
    );
    for index in [json!(256), json!(-1), json!(null), json!("bad")] {
        let source = graph(
            0,
            json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}}}),
            json!([{"from":0,"to":1,"port":"NoteStream","to_input":index}]),
        );
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        assert_eq!(native.data().note_graphs[0].edges.len(), 1);
        let report = emit(&f, &native, trace);
        assert!(report.entries().any(|row|row.path().as_str().ends_with("/connections/0/to_input")&&matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceRepair,policy,..} if policy.as_str()=="native_invalid_ignored_note_stream_input_zero_before_topology_v1")));
    }
    for source in [
        graph(
            0,
            json!({"0":{"ProbabilityGate":{}}}),
            json!([{"from":0,"to":99,"port":"NoteStream","to_input":256}]),
        ),
        graph(
            0,
            json!({"0":{"NoteLfo":{}},"1":{"ProbabilityGate":{}}}),
            json!([{"from":0,"to":1,"port":"NoteStream","to_input":256}]),
        ),
    ] {
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        assert!(native.data().note_graphs[0].edges.is_empty());
        let report = emit(&f, &native, trace);
        assert!(!report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {policy,..} if policy.as_str()=="native_invalid_ignored_note_stream_input_zero_before_topology_v1")));
    }
    for inputs in [[256, 0], [0, 256]] {
        let source = graph(
            0,
            json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}}}),
            json!([{"from":0,"to":1,"port":"NoteStream","to_input":inputs[0]},{"from":0,"to":1,"port":"NoteStream","to_input":inputs[1]}]),
        );
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        assert_eq!(native.data().note_graphs[0].edges.len(), 1);
        let report = emit(&f, &native, trace);
        assert_eq!(report.entries().filter(|row|matches!(row.action(),ReportAction::Normalized {policy,..} if policy.as_str()=="native_invalid_ignored_note_stream_input_zero_before_topology_v1")).count(),1);
        assert_eq!(
            report
                .entries()
                .filter(|row| matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceShadowed
                    }
                ))
                .count(),
            1
        );
    }
}
#[test]
fn raw_counts_and_nested_records_refuse_before_invalid_graph_or_node_filtering() {
    for case in 0..11 {
        let mut g = graph(
            0,
            json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}}}),
            json!([edge(0, 1), edge(1, 0)]),
        );
        g["id"] = json!("bad");
        let mut bounds = limits();
        match case {
            0 => bounds.nodes = LegacyNotePoolNodeCount::new(1),
            1 => bounds.edges_per_graph = LegacyNotePoolEdgeCount::new(1),
            2 => {
                g["node_positions"] = json!({"99":{"x":0,"y":0}});
                bounds.metadata = LegacyNotePoolNodeCount::new(0);
            }
            3 => {
                g["nodes"] = json!({"bad":{"StepLfo":{"steps":[0,1]}}});
                bounds.configuration_entries = LegacyNoteConfigEntries::new(1);
            }
            4 => {
                g["nodes"] = json!([{}, {}]);
                bounds.nodes = LegacyNotePoolNodeCount::new(1);
            }
            5 => {
                g["nodes"] = json!({"bad":{"Future":{"x":0,"y":0}}});
                bounds.fields = SourceRecordFieldCount::new(7);
                g["node_positions"] =
                    json!({"99":Value::Object((0..8).map(|i|(i.to_string(),json!(i))).collect())});
            }
            6 => {
                g["nodes"] = json!({});
                g["connections"] = json!({"a":{},"b":{}});
                bounds.edges = LegacyNotePoolEdgeCount::new(1);
            }
            7 => {
                g["nodes"] = json!([{"StepLfo":{"steps":[0,0]}}]);
                bounds.configuration_entries = LegacyNoteConfigEntries::new(1);
            }
            8 => {
                bounds.fields = SourceRecordFieldCount::new(7);
                g["connections"] =
                    json!({"bad":Value::Object((0..8).map(|i|(i.to_string(),json!(i))).collect())});
            }
            _ => {
                bounds.fields = SourceRecordFieldCount::new(7);
                let body = Value::Object((0..8).map(|i| (i.to_string(), json!(i))).collect());
                g[if case == 9 {
                    "node_positions"
                } else {
                    "node_descriptions"
                }] = json!([body]);
            }
        }
        let mut f = setup(input(json!([g])));
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        assert!(
            matches!(
                prepare_project_note_graphs(&f.owners, &mut f.allocation, &f.authority, bounds),
                Err(ProjectPatternsError::GraphLimit
                    | ProjectPatternsError::Record(SourceRecordError::Limit))
            ),
            "case {case}"
        );
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
    let mut unordered = Fixture::new(input(json!([])), &[], &[7]);
    assert!(matches!(
        prepare_project_note_graphs(
            &unordered.owners,
            &mut unordered.allocation,
            &unordered.authority,
            limits()
        ),
        Err(ProjectPatternsError::Context)
    ));
    {
        use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::{LegacyScopedNoteKey,LegacyPatternKey,LegacyLocalNoteKey};
        let mut data = input(json!([]));
        data["song"]["patterns"] = json!([{"id":1,"length":"bad","notes":[{"id":7}]}]);
        let mut f = setup(data);
        let ProjectNoteOwnerResolution::Reserved { note, .. } = f
            .owners
            .note_owners()
            .unwrap()
            .resolve(
                &f.owners,
                &f.allocation,
                &f.authority,
                LegacyScopedNoteKey {
                    pattern: LegacyPatternKey::new(1),
                    note: LegacyLocalNoteKey::new(7),
                },
            )
            .unwrap()
        else {
            panic!("reserved note");
        };
        let trace = install(&mut f);
        f.candidate.note_graphs.push(NoteGrid {
            id: serde_json::from_value(serde_json::to_value(note).unwrap()).unwrap(),
            name: "Wrong note role".into(),
            description: String::new(),
            color: None,
            nodes: Vec::new(),
            edges: Vec::new(),
            output: NoteGridOutput::Source,
        });
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(trace.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
    let mut f = setup(input(json!([])));
    let mut sibling = f.authority.begin();
    assert!(matches!(
        prepare_project_note_graphs(&f.owners, &mut sibling, &f.authority, limits()),
        Err(ProjectPatternsError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    f.authority.begin().commit(&mut f.authority).unwrap();
    assert!(
        prepare_project_note_graphs(&f.owners, &mut f.allocation, &f.authority, limits()).is_err()
    );
}
#[test]
fn cycles_omit_the_graph_and_late_report_paths_follow_retained_native_positions() {
    let bad = graph(
        0,
        json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}}}),
        json!([edge(0, 1), edge(1, 0)]),
    );
    let good = graph(
        1,
        json!({"0":{"Processor":{"Humanize":{"seed":7}}}}),
        json!([]),
    );
    let source = input(json!([bad, good]));
    let mut f = setup(source.clone());
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().note_graphs.len(), 1);
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|r| r.path().as_str() == "/song/note_graphs/0"
                && matches!(
                    r.action(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidTopology
                    }
                ))
    );
    assert!(report.entries().any(|r|r.path().as_str()=="/song/note_graphs/1/nodes/0/Processor/Humanize/seed"&&matches!(r.action(),ReportAction::Normalized {destination:ReportDestination::SnapshotField {field},..} if field.as_str()=="/note_graphs/0/nodes/0/config/humanize/seed")));
    for layout_role in [false, true] {
        let mut f = setup(source.clone());
        let trace = install(&mut f);
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::NoteGraph(spare)) = f
            .owners
            .resolve(
                f.capture.primary(),
                &f.allocation,
                &f.authority,
                ProjectOwnerKey::NoteGraph(
                    synth_v1_import::authoring::saved_note_pool::LegacyNoteGraphKey::new(0),
                ),
            )
            .unwrap()
        else {
            panic!("reserved graph");
        };
        let spare = *spare;
        let derived = if layout_role {
            f.allocation.allocate().unwrap()
        } else {
            spare
        };
        f.candidate.note_graphs.push(NoteGrid {
            id: derived,
            name: "Incorrectly revived".into(),
            description: String::new(),
            color: None,
            nodes: Vec::new(),
            edges: Vec::new(),
            output: NoteGridOutput::Source,
        });
        if layout_role {
            f.candidate
                .editor
                .layouts
                .push(synth_project_v2::editor::GraphLayout {
                    version: synth_project_v2::editor::EditorLayoutVersion,
                    id: serde_json::from_value(serde_json::to_value(spare).unwrap()).unwrap(),
                    scope: synth_project_v2::editor::EditorLayoutScope::Graph { graph: derived },
                    nodes: Vec::new(),
                    groups: Vec::new(),
                    viewport: None,
                });
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(trace.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
    for (key, value) in [
        ("nodes", json!([])),
        ("nodes", json!(null)),
        ("connections", json!({})),
    ] {
        let mut source = graph(0, json!({}), json!([]));
        source[key] = value;
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        assert!(native.data().note_graphs.is_empty());
        let report = emit(&f, &native, trace);
        assert!(
            report
                .entries()
                .any(|r| r.path().as_str() == "/song/note_graphs/0"
                    && matches!(
                        r.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidTopology
                        }
                    ))
        );
    }
}
#[test]
fn final_graph_layout_source_namespace_and_diagnostic_budget_changes_poison_completion() {
    for case in 0..6 {
        let data = input(json!([graph(
            0,
            json!({"0":{"ProbabilityGate":{}}}),
            json!([])
        )]));
        let mut f = setup(data.clone());
        let trace = install(&mut f);
        match case {
            0 => f.candidate.note_graphs[0].name.push('x'),
            1 => f.candidate.editor.layouts.clear(),
            2 => {
                f.candidate.note_graphs.clear();
                f.candidate.editor.layouts.clear();
            }
            _ => {}
        }
        let native = f.native();
        let native = if case == 3 {
            let mut candidate = native.data().clone();
            let mut value = serde_json::to_value(&candidate.allocation).unwrap();
            value["namespace"] =
                serde_json::to_value(ProjectNamespace::from_bytes([99; 16])).unwrap();
            candidate.allocation = serde_json::from_value(value).unwrap();
            candidate.validate(&f.assets).unwrap()
        } else {
            native
        };
        let capture = if case == 4 {
            setup(data).capture
        } else {
            f.capture.clone()
        };
        let mut bounds = budget();
        if case == 5 {
            bounds.entries = ReportEntries::new(0);
        }
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new_v4(capture, &native, &catalogue, bounds).unwrap();
        assert!(trace.emit_report(&mut report).is_err(), "case {case}");
        assert!(report.finish().is_err());
    }
}
#[test]
fn absent_empty_invalid_pools_keep_default_origins_when_derived_graphs_coexist() {
    for value in [None, Some(json!([])), Some(json!("bad"))] {
        let expected = if value.as_ref().is_some_and(|v| v.is_array()) {
            Normalization::SourceType
        } else {
            Normalization::SourceRepair
        };
        let expected_policy = match &value {
            None => "v1_note_graph_pool_default_then_derived_graphs_v1",
            Some(value) if value.is_array() => "v1_empty_note_graph_pool_then_derived_graphs_v1",
            Some(_) => "native_empty_note_graph_pool_then_derived_graphs_v1",
        };
        let mut data = input(json!([]));
        if let Some(value) = value {
            data["song"]["note_graphs"] = value;
        } else {
            data["song"].as_object_mut().unwrap().remove("note_graphs");
        }
        let mut f = setup(data);
        let trace = install(&mut f);
        let id = f.allocation.allocate().unwrap();
        f.candidate.note_graphs.push(NoteGrid {
            id,
            name: "Derived".into(),
            description: String::new(),
            color: None,
            nodes: Vec::new(),
            edges: Vec::new(),
            output: NoteGridOutput::Source,
        });
        let native = f.native();
        let report = emit(&f, &native, trace);
        assert_eq!(report.entries().count(), 1);
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason,policy,destination:ReportDestination::SnapshotField {field},..}
            if *reason==expected && policy.as_str()==expected_policy && field.as_str()=="/note_graphs")));
    }
}
#[test]
fn source_sanitization_keeps_last_writers_before_filtering_and_collapses_exact_duplicates() {
    for connections in [
        json!([edge(2, 3), edge(2, 3)]),
        json!([{"from":0,"to":2,"port":"Value"},{"from":1,"to":2,"port":"Gate"}]),
        json!([edge(2,3),{"from":2,"to":3,"port":"NoteStream","to_input":0}]),
    ] {
        let source = graph(
            0,
            json!({"0":{"NoteLfo":{}},"1":{"StepLfo":{}},"2":{"ProbabilityGate":{}},"3":{"ProbabilityGate":{}}}),
            connections.clone(),
        );
        let wire: Vec<synth_sequencer::note_graph::NoteConnection> =
            serde_json::from_str(&connections.to_string()).unwrap();
        let mut actual: synth_sequencer::note_graph::NoteGraph =
            serde_json::from_str(&source.to_string()).unwrap();
        actual.sanitize_connections();
        actual.rebuild_derived().unwrap();
        let mut expected = actual
            .connections()
            .iter()
            .map(|edge| wire.iter().rposition(|c| c == edge).unwrap())
            .collect::<Vec<_>>();
        expected.sort_unstable();
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        assert_eq!(native.data().note_graphs[0].edges.len(), expected.len());
        let report = emit(&f, &native, trace);
        let mut retained = report
            .entries()
            .filter_map(|row| {
                row.path()
                    .as_str()
                    .strip_prefix("/song/note_graphs/0/connections/")
                    .and_then(|index| index.parse::<usize>().ok())
                    .filter(|_| {
                        matches!(
                            row.action(),
                            ReportAction::Exact {
                                destination: ReportDestination::Entity(_)
                            }
                        )
                    })
            })
            .collect::<Vec<_>>();
        retained.sort_unstable();
        assert_eq!(retained, expected);
        assert_eq!(
            report
                .entries()
                .filter(|row| matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceShadowed
                    }
                ))
                .count(),
            wire.len() - expected.len()
        );
    }
    for (from, kind) in [
        (json!(99), json!({"StepLfo":{}})),
        (json!("bad"), json!({"StepLfo":{}})),
        (json!(-1), json!({"StepLfo":{}})),
        (json!(4294967296u64), json!({"StepLfo":{}})),
        (json!(1), json!({"ProbabilityGate":{}})),
    ] {
        let source = graph(
            0,
            json!({"0":{"NoteLfo":{}},"1":kind,"2":{"ProbabilityGate":{}}}),
            json!([{"from":0,"to":2,"port":"Value"},{"from":from,"to":2,"port":"Gate"}]),
        );
        match serde_json::from_str::<synth_sequencer::note_graph::NoteGraph>(&source.to_string()) {
            Ok(mut actual) => {
                actual.sanitize_connections();
                assert_eq!(actual.connections().len(), 1);
                assert!(actual.rebuild_derived().is_err());
            }
            Err(_) => assert!(serde_json::from_str::<u32>(&from.to_string()).is_err()),
        }
        let mut f = setup(input(json!([source])));
        let trace = install(&mut f);
        let native = f.native();
        assert!(native.data().note_graphs[0].edges.is_empty());
        let report = emit(&f, &native, trace);
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str().ends_with("/connections/0")
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::SourceShadowed
                        }
                    ))
        );
    }
    // V1's exact identity includes even an ignored stream index. These two
    // different source connections remain a topology conflict after sanitizing.
    let source = graph(
        0,
        json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}}}),
        json!([{"from":0,"to":1,"port":"NoteStream","to_input":0},{"from":0,"to":1,"port":"NoteStream","to_input":255}]),
    );
    let mut actual: synth_sequencer::note_graph::NoteGraph =
        serde_json::from_str(&source.to_string()).unwrap();
    actual.sanitize_connections();
    assert_eq!(actual.connections().len(), 2);
    assert!(actual.rebuild_derived().is_err());
    let mut f = setup(input(json!([source])));
    let trace = install(&mut f);
    let native = f.native();
    assert!(native.data().note_graphs[0].edges.is_empty());
    let report = emit(&f, &native, trace);
    assert_eq!(
        report
            .entries()
            .filter(|row| matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            ))
            .count(),
        2
    );
    assert!(!report.entries().any(|row| matches!(
        row.action(),
        ReportAction::Omitted {
            reason: Omission::SourceShadowed
        }
    )));
}

#[test]
fn note_palette_presets_match_the_v1_add_menu_and_socket_roles() {
    use synth_project_v2::authoring::presentation::note_grid;
    use synth_sequencer::{NoteModuleConfig as V1, NoteProcessor, NoteScriptTransform};
    let originals = [
        V1::Processor(NoteProcessor::ScaleQuantize(Default::default())),
        V1::Processor(NoteProcessor::Chord(Default::default())),
        V1::Processor(NoteProcessor::Arpeggiator(Default::default())),
        V1::Processor(NoteProcessor::Humanize(Default::default())),
        V1::Euclidean(Default::default()),
        V1::ProbabilityGate(Default::default()),
        V1::NoteLfo(Default::default()),
        V1::StepLfo(Default::default()),
        V1::NoteEnvelope(Default::default()),
        V1::NoteScriptTransform(NoteScriptTransform::new("out.pitch = note_pitch")),
        V1::NoteDelay(Default::default()),
        V1::Ratchet(Default::default()),
    ];
    let presets = note_grid::creation_presets().unwrap();
    assert_eq!(presets.len(), originals.len());
    assert_eq!(presets.len(), note_grid::MODULES.len());
    for ((old, config), entry) in originals.iter().zip(presets).zip(note_grid::MODULES) {
        let name = old.display_name();
        assert_eq!(name, entry.name);
        assert_eq!(note_grid::module(&config).unwrap().variant, entry.variant);
        assert_eq!(
            config,
            qualified(&serde_json::to_value(old).unwrap()),
            "{name}"
        );
        assert_eq!(config.stream_input(), old.has_stream_input(), "{name}");
        assert_eq!(config.stream_output(), old.has_stream_output(), "{name}");
        assert_eq!(config.value_output(), old.is_value_source(), "{name}");
        assert_eq!(
            config.control_inputs().len(),
            usize::from(old.value_input_count()),
            "{name}"
        );
    }
}
