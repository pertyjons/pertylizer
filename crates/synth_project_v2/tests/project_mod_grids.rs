//! Original-owner Mod Grid pools, source-order cable repair and immutable reports.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use synth_project_v2::{
    authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount,
        saved_mod_pool::*,
    },
    conversion::{catalogue::Catalogue, project::*, report::*},
    identity::ProjectNamespace,
    mod_grid::*,
};
use synth_sequencer::{ModConnection, ModGraphId, ModNodeConfig, ModNodeId, ModuleNode, Song};
fn limits() -> ProjectModGridLimits {
    ProjectModGridLimits {
        fields: SourceRecordFieldCount::new(100),
        graphs: LegacyModGraphCount::new(100),
        nodes: LegacyModNodeCount::new(500),
        nodes_per_graph: LegacyModNodeCount::new(100),
        edges: LegacyModEdgeCount::new(500),
        edges_per_graph: LegacyModEdgeCount::new(100),
        assignments: LegacyModAssignmentCount::new(100),
        metadata: ProjectModMetadataCount::new(100),
        parameters: LegacyModParameterCount::new(500),
        parameters_per_module: LegacyModParameterCount::new(100),
    }
}
fn input() -> Value {
    let mut song = Song::new("Mod grids");
    assert_eq!(
        serde_json::to_value(song.create_return_bus("Return")).unwrap(),
        json!(0)
    );
    let id = song.create_mod_graph("Shared");
    assert_eq!(id, ModGraphId::new(0));
    let graph = song.mod_graph_mut(id).unwrap();
    for (id, config) in [
        (
            2,
            ModNodeConfig::Macro(synth_sequencer::mod_grid::MacroNode {
                name: "Amount".into(),
                value: synth_core::NormalizedValue::new(0.375),
            }),
        ),
        (5, ModNodeConfig::Transport(Default::default())),
        (
            7,
            ModNodeConfig::MidiCc(synth_sequencer::mod_grid::MidiCcNode {
                cc: synth_core::MidiCcNumber::MOD_WHEEL,
                channel: Some(255),
            }),
        ),
        (
            10,
            ModNodeConfig::Module(ModuleNode {
                module_type: synth_core::ModuleType::Lfo,
                params: BTreeMap::from([("depth".into(), 0.625)]),
                seed: Some(u64::MAX),
            }),
        ),
        (
            30,
            ModNodeConfig::Target(synth_sequencer::mod_grid::ModTarget {
                target: synth_sequencer::AutomationTarget::Global(
                    synth_sequencer::GlobalParam::MasterVolume,
                ),
                amount: synth_sequencer::mod_grid::ModulationAmount::new(5.0),
                combine: Default::default(),
            }),
        ),
        (
            40,
            ModNodeConfig::Target(synth_sequencer::mod_grid::ModTarget {
                target: synth_sequencer::AutomationTarget::Track {
                    track: None,
                    param: synth_sequencer::TrackParam::Pitch,
                },
                amount: synth_sequencer::mod_grid::ModulationAmount::new(-12.5),
                combine: Default::default(),
            }),
        ),
    ] {
        graph.try_insert_node(ModNodeId::new(id), config).unwrap();
    }
    graph
        .try_connect(ModConnection::new(
            ModNodeId::new(10),
            "out",
            ModNodeId::new(30),
            "in",
        ))
        .unwrap();
    graph
        .try_connect(ModConnection::new(
            ModNodeId::new(2),
            "ignored source label",
            ModNodeId::new(10),
            "rate_cv",
        ))
        .unwrap();
    let mut result = json!({"file_type":"project","version":"1.1","instruments":[],"song":song});
    let graph = &mut result["song"]["mod_graphs"][0];
    graph["color"] = json!({"r":10,"g":20,"b":30});
    graph["node_descriptions"] = json!({"2":"Macro intent","99":"Orphan"});
    graph["node_positions"] = json!({"2":{"x":1.25,"y":-2.5},"10":{"x":3,"y":4}});
    assert!(serde_json::from_str::<Song>(&result["song"].to_string()).is_ok());
    result
}
fn setup(data: Value) -> Fixture {
    setup_with_tracks(data, &[])
}
fn setup_with_tracks(data: Value, tracks: &[u16]) -> Fixture {
    reserve_notes(Fixture::new(data, tracks, &[0]))
}
fn reserve_notes(mut f: Fixture) -> Fixture {
    let (owners, allocation) = reserve_project_note_owners(
        f.owners,
        f.allocation,
        &f.authority,
        ProjectNoteOwnerLimits {
            fields: SourceRecordFieldCount::new(100),
            notes: LegacyNoteCount::new(100),
            notes_per_pattern: LegacyNoteCount::new(100),
        },
    )
    .unwrap();
    f.owners = owners;
    f.allocation = allocation;
    f
}

#[path = "support/project_mod_matrix_controls.rs"]
mod matrix_controls;
#[path = "support/project_mod_sampler_controls.rs"]
mod sampler_controls;
#[path = "support/project_mod_unhosted_controls.rs"]
mod unhosted_controls;
fn prepare(
    f: &mut Fixture,
    bounds: ProjectModGridLimits,
) -> Result<PreparedProjectModGrids, ProjectModGridError> {
    prepare_project_mod_grids(
        ProjectModGridContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            candidate: &f.candidate,
            bindings: &BTreeMap::new(),
            resources: None,
            limits: bounds,
        },
        &mut f.allocation,
    )
}
fn install(f: &mut Fixture) -> ProjectModGridsTrace {
    let result = prepare(f, limits()).unwrap();
    f.candidate.mod_grids = result.graphs;
    f.candidate.editor.layouts.extend(result.layouts);
    result.trace
}
fn budget() -> ReportLimits {
    use synth_project_v2::conversion::source::*;
    ReportLimits {
        entries: ReportEntries::new(20000),
        encoded_bytes: ReportBytes::new(10_000_000),
        native_capture_bytes: ReportBytes::new(10_000_000),
        native_index_values: JsonValueCount::new(100000),
        native_index_pointer_bytes: JsonPointerBytes::new(10_000_000),
    }
}
fn emit(f: &Fixture, trace: ProjectModGridsTrace) -> ConversionReport {
    let native = f.native();
    assert_eq!(native.data().returns[0].id, f.bus(0));
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    report
}
#[test]
fn both_source_versions_keep_five_config_families_numeric_node_order_seed_metadata_and_layouts() {
    for version in ["1.0", "1.1"] {
        let mut data = input();
        data["version"] = json!(version);
        let mut f = setup(data);
        let trace = install(&mut f);
        let native = f.native();
        let graph = native.data().mod_grids[0].data();
        assert_eq!(graph.nodes.len(), 6);
        assert_eq!(graph.edges.len(), 2);
        assert_eq!(graph.name, "Shared");
        assert_eq!(
            serde_json::to_value(graph.color).unwrap(),
            json!([10, 20, 30, 255])
        );
        assert!(matches!(graph.nodes[0].config, ModGridConfig::Macro { .. }));
        assert!(matches!(
            graph.nodes[1].config,
            ModGridConfig::Transport { .. }
        ));
        assert!(
            matches!(graph.nodes[2].config,ModGridConfig::MidiCc {channel:ModMidiChannelSelection::ChannelRequest(request),..} if request.as_u8()==255)
        );
        assert!(
            matches!(graph.nodes[3].config,ModGridConfig::Module {seed:Some(seed),..} if seed.as_u64()==u64::MAX)
        );
        assert!(
            matches!(graph.nodes[5].config,ModGridConfig::Target {target:ModGridTarget::Relative(_),amount,..} if amount.as_f32()==-12.5)
        );
        assert_eq!(native.data().editor.layouts.last().unwrap().nodes.len(), 2);
        let report = emit(&f, trace);
        for (index, key) in [2, 5, 7, 10, 30, 40].into_iter().enumerate() {
            let source = format!("/song/mod_graphs/0/nodes/{key}");
            let destination = format!("/mod_grids/0/nodes/{index}/id");
            assert!(report.entries().any(|row| row.path().as_str()==source
                && matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceType,policy,destination:ReportDestination::SnapshotField {field},..}
                    if policy.as_str()=="v1_mod_grid_numeric_node_order_and_fresh_identity_v1" && field.as_str()==destination)));
        }
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {policy,reason:Normalization::SourceType,..} if policy.as_str()=="v1_mod_grid_ignored_cheap_source_label_v1")));
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str().ends_with("/node_descriptions/99")
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidIdentity
                        }
                    ))
        );
    }
}
#[test]
fn source_replay_precedes_native_filtering_and_never_resurrects_shadowed_cables() {
    let mut data = input();
    let graph = &mut data["song"]["mod_graphs"][0];
    graph["nodes"]["20"] = json!({"Module":{"module_type":"lfo"}});
    graph["nodes"]["99"] = json!({"Module":{"module_type":"fooglers"}});
    let edge = |from, to, from_port, to_port| json!({"from":from,"to":to,"from_port":from_port,"to_port":to_port});
    graph["connections"] = json!([
        edge(99, 10, "out", "rate_cv"),
        edge(2, 10, "out", "rate_cv"),
        edge(10, 20, "out", "rate_cv"),
        edge(20, 10, "out", "reset"),
        edge(10, 30, "out", "in"),
        edge(20, 40, "bad", "in"),
        edge(7, 40, "out", "in"),
        edge(10, 30, "out", "in"),
        edge(30, 10, "out", "phase_cv"),
        edge(999, 10, "out", "phase_cv")
    ]);
    let mut actual: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
    actual.rebuild_mod_graphs();
    assert_eq!(
        actual
            .mod_graph(ModGraphId::new(0))
            .unwrap()
            .connections()
            .len(),
        4
    );
    let mut f = setup(data);
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().mod_grids[0].data().edges.len(), 2);
    let report = emit(&f, trace);
    for index in [1, 3, 5, 6, 7, 8] {
        assert!(report.entries().any(|row| row.path().as_str()
            == format!("/song/mod_graphs/0/connections/{index}")
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            )));
    }
    assert!(report.entries().any(
        |row| row.path().as_str() == "/song/mod_graphs/0/connections/0"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::DependentOmission
                }
            )
    ));
}
#[test]
fn raw_limits_precede_invalid_owner_filtering_and_pending_profiles_allocate_nothing() {
    for case in 0..4 {
        let mut data = input();
        let mut bounds = limits();
        match case {
            0 => {
                data["song"]["mod_graphs"][0]["id"] = json!("bad");
                bounds.nodes = LegacyModNodeCount::new(0);
            }
            1 => bounds.parameters = LegacyModParameterCount::new(0),
            2 => bounds.metadata = ProjectModMetadataCount::new(0),
            _ => {
                data["song"]["mod_graphs"][0]["nodes"]["10"] =
                    json!({"Module":{"module_type":"sampler"}});
            }
        }
        let mut f = setup(data);
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        let error = prepare(&mut f, bounds).unwrap_err();
        assert!(if case < 3 {
            matches!(error, ProjectModGridError::Limit)
        } else {
            matches!(error, ProjectModGridError::Pending(_))
        });
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
}
#[test]
fn changed_graph_layout_source_namespace_and_report_budgets_poison_completion() {
    for case in 0..6 {
        let data = input();
        let mut f = setup(data.clone());
        let trace = install(&mut f);
        match case {
            0 => {
                let mut graph = f.candidate.mod_grids.pop().unwrap().data().clone();
                graph.name.push('x');
                f.candidate
                    .mod_grids
                    .push(ModGridDefinition::try_from(graph).unwrap());
            }
            1 => f.candidate.editor.layouts.clear(),
            2 => {
                f.candidate.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
                let mut raw = serde_json::to_value(&f.candidate.allocation).unwrap();
                raw["namespace"] =
                    serde_json::to_value(ProjectNamespace::from_bytes([91; 16])).unwrap();
                f.candidate.allocation = serde_json::from_value(raw).unwrap();
            }
            _ => {}
        }
        let native = if case == 2 {
            f.candidate.clone().validate(&f.assets).unwrap()
        } else {
            f.native()
        };
        let catalogue = Catalogue::builtin().unwrap();
        let source = if case == 3 {
            setup(data).capture
        } else {
            f.capture.clone()
        };
        let mut limits = budget();
        if case == 4 {
            limits.entries = ReportEntries::new(0);
        }
        if case == 5 {
            limits.native_capture_bytes = ReportBytes::new(0);
        }
        let mut report = ReportBuilder::new_v4(source, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut report).is_err(), "case {case}");
        assert!(report.finish().is_err());
    }
}
#[test]
fn optional_pools_and_ambiguous_graphs_have_explicit_dispositions_and_omitted_ids_cannot_change_roles()
 {
    for pool in [
        None,
        Some(json!([])),
        Some(json!(null)),
        Some(json!({"bad":"shape"})),
    ] {
        let mut data = input();
        if let Some(pool) = pool {
            data["song"]["mod_graphs"] = pool;
        } else {
            data["song"].as_object_mut().unwrap().remove("mod_graphs");
        }
        let mut f = setup(data);
        let trace = install(&mut f);
        assert!(f.candidate.mod_grids.is_empty());
        let _report = emit(&f, trace);
    }
    let mut data = input();
    let duplicate = data["song"]["mod_graphs"][0].clone();
    data["song"]["mod_graphs"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    let mut f = setup(data);
    let trace = install(&mut f);
    assert!(f.candidate.mod_grids.is_empty());
    let report = emit(&f, trace);
    for index in [0, 1] {
        assert!(report.entries().any(|row| row.path().as_str()
            == format!("/song/mod_graphs/{index}")
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidIdentity
                }
            )));
    }
    let mut data = input();
    data["song"]["mod_graphs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":1,"name":"Invalid shape","nodes":[]}));
    let mut f = setup(data);
    let trace = install(&mut f);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ModGraph(id)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::ModGraph(LegacyModGraphKey::new(1)),
        )
        .unwrap()
    else {
        panic!("reserved graph")
    };
    f.candidate
        .note_graphs
        .push(synth_project_v2::note_grid::NoteGrid {
            id: *id,
            name: "Wrong role".into(),
            description: String::new(),
            color: None,
            nodes: vec![],
            edges: vec![],
            output: synth_project_v2::note_grid::NoteGridOutput::Source,
        });
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(trace.emit_report(&mut report).is_err());
    assert!(report.finish().is_err());
}
#[test]
fn node_pools_above_the_source_editor_cap_are_retained_without_hidden_truncation() {
    let mut data = input();
    let count = synth_sequencer::mod_grid::MAX_MOD_GRID_NODES + 1;
    let nodes: serde_json::Map<String, Value> = (0..count)
        .map(|index| (index.to_string(), json!({"Module":{"module_type":"lfo"}})))
        .collect();
    data["song"]["mod_graphs"][0]["nodes"] = Value::Object(nodes);
    data["song"]["mod_graphs"][0]["connections"] = json!([]);
    let mut source: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
    source.rebuild_mod_graphs();
    assert_eq!(
        source.mod_graph(ModGraphId::new(0)).unwrap().node_count(),
        count
    );
    let mut f = setup(data);
    let trace = install(&mut f);
    assert_eq!(f.candidate.mod_grids[0].data().nodes.len(), count);
    let _report = emit(&f, trace);
}
#[test]
fn signal_monitor_ports_and_unit_variant_map_forms_follow_the_actual_source_decoder() {
    let mut data = input();
    let graph = &mut data["song"]["mod_graphs"][0];
    graph["scope"] = json!({"Track":null});
    graph["nodes"]["5"]["Transport"]["source"] = json!({"BarPhase":null});
    graph["nodes"]["20"] = json!({"Module":{"module_type":"signal_monitor"}});
    graph["nodes"]["30"]["Target"]["combine"] = json!({"Add":null});
    graph["nodes"]["30"]["Target"]["target"]["Global"] = json!({"MasterVolume":null});
    graph["node_positions"]["99"] = json!({"x":3,"y":4});
    graph["connections"].as_array_mut().unwrap().extend([
        json!({"from":2,"from_port":"ignored","to":20,"to_port":"in"}),
        json!({"from":20,"from_port":"out","to":40,"to_port":"in"}),
    ]);
    let mut source: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
    source.rebuild_mod_graphs();
    assert_eq!(
        source
            .mod_graph(ModGraphId::new(0))
            .unwrap()
            .connections()
            .len(),
        4
    );
    let mut f = setup(data);
    let trace = install(&mut f);
    assert_eq!(f.candidate.mod_grids[0].data().edges.len(), 4);
    assert_eq!(f.candidate.mod_grids[0].data().scope, ModGridScope::Track);
    let report = emit(&f, trace);
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/mod_graphs/0/nodes/30/Target/combine"
        && matches!(
            row.action(),
            ReportAction::Normalized {
                reason: Normalization::SourceType,
                ..
            }
        )));
    assert!(!report.entries().any(|row| row.path().as_str()
        == "/song/mod_graphs/0/nodes/30/Target/combine"
        && matches!(
            row.action(),
            ReportAction::Normalized {
                reason: Normalization::NativeDefault,
                ..
            }
        )));
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/mod_graphs/0/node_positions/99"
        && matches!(
            row.action(),
            ReportAction::Omitted {
                reason: Omission::InvalidIdentity
            }
        )));
}
#[test]
fn malformed_writers_keep_conservative_history_without_claiming_unrelated_node_repairs() {
    for first in [
        json!({"from":"bad","from_port":"out","to":10,"to_port":"rate_cv"}),
        json!({"from":2,"from_port":false,"to":10,"to_port":"rate_cv"}),
    ] {
        let mut data = input();
        data["song"]["mod_graphs"][0]["connections"] = json!([first,{"from":2,"from_port":"out","to":10,"to_port":"rate_cv"},{"from":10,"from_port":"out","to":30,"to_port":"in"}]);
        assert!(serde_json::from_str::<Song>(&data["song"].to_string()).is_err());
        let mut f = setup(data);
        let trace = install(&mut f);
        assert_eq!(f.candidate.mod_grids[0].data().edges.len(), 1);
        let report = emit(&f, trace);
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="native_mod_grid_conservative_topology_recovery")));
        assert!(!report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="native_mod_grid_unreadable_node_capability_projection")));

        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/connections/1"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            )));
        assert!(report.entries().any(|row|row.path().as_str()=="/song/mod_graphs/0/connections"&&matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceRepair,policy,..} if policy.as_str()=="native_mod_grid_conservative_cable_replay_v1")));
    }
    let mut data = input();
    data["song"]["mod_graphs"][0]["nodes"]["20"] = json!({"Module":{"module_type":"lfo"}});
    data["song"]["mod_graphs"][0]["connections"] = json!([
        {"from":10,"from_port":"out","to":20,"to_port":false},
        {"from":20,"from_port":"out","to":10,"to_port":"rate_cv"}
    ]);
    assert!(serde_json::from_str::<Song>(&data["song"].to_string()).is_err());
    let mut without_history = data.clone();
    without_history["song"]["mod_graphs"][0]["connections"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    let mut control = setup(without_history);
    let control_trace = install(&mut control);
    assert_eq!(control.candidate.mod_grids[0].data().edges.len(), 1);
    let _control_report = emit(&control, control_trace);
    let mut f = setup(data);
    let trace = install(&mut f);
    assert!(f.candidate.mod_grids[0].data().edges.is_empty());
    let report = emit(&f, trace);
    assert!(report.entries().any(
        |row| row.path().as_str() == "/song/mod_graphs/0/connections/1"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            )
    ));
    for missing in [false, true] {
        let mut data = input();
        let graph = &mut data["song"]["mod_graphs"][0];
        graph["nodes"]["bad"] = json!({"Macro":{"name":"Invalid ID","value":0}});
        graph["nodes"]["40"] = json!({"Target":"bad body"});
        if missing {
            graph.as_object_mut().unwrap().remove("connections");
        }
        let mut f = setup(data);
        let trace = install(&mut f);
        let report = emit(&f, trace);
        assert!(!report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/connections"
            && matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceRepair,
                    ..
                }
            )));
        if missing {
            assert!(report.entries().any(|row| row.path().as_str()
                == "/song/mod_graphs/0/connections"
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceDefault,
                        ..
                    }
                )));
        }
    }
}
#[test]
fn omitted_target_bodies_invalid_metadata_and_variant_records_have_complete_dispositions() {
    for body in [json!({"amount":0.75,"combine":"Add"}), json!([])] {
        let mut data = input();
        data["song"]["mod_graphs"][0]["nodes"] = json!({"1":{"Target":body}});
        data["song"]["mod_graphs"][0]["connections"] = json!([]);
        let mut f = setup(data);
        let trace = install(&mut f);
        let report = emit(&f, trace);
        let omitted: Vec<_> = report
            .entries()
            .filter(|row| {
                row.path().as_str() == "/song/mod_graphs/0/nodes/1/Target"
                    && matches!(row.action(), ReportAction::Omitted { .. })
            })
            .collect();
        assert_eq!(omitted.len(), 1);
        assert!(matches!(
            omitted[0].action(),
            ReportAction::Omitted {
                reason: Omission::InvalidValue
            }
        ));
    }

    let mut data = input();
    let graph = &mut data["song"]["mod_graphs"][0];
    graph["nodes"] = json!({"1":{"Target":{"target":{"Instrument":{"instrument":999,"param":"Volume"}},"amount":0.75,"combine":"Add"}}});
    graph["connections"] = json!([]);
    graph["node_positions"] = json!([1, 2]);
    graph["node_descriptions"] = json!(false);
    let mut f = setup(data);
    let trace = install(&mut f);
    assert!(f.candidate.mod_grids[0].data().nodes.is_empty());
    let report = emit(&f, trace);
    assert!(report.entries().any(
        |row| row.path().as_str() == "/song/mod_graphs/0/nodes/1/Target"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::DependentOmission
                }
            )
    ));
    assert!(report.entries().any(
        |row| row.path().as_str() == "/song/mod_graphs/0/node_positions"
            && matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::NativeDefault,
                    ..
                }
            )
    ));
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/mod_graphs/0/node_descriptions"
        && matches!(
            row.action(),
            ReportAction::Omitted {
                reason: Omission::InvalidValue
            }
        )));
    let oversized: serde_json::Map<String, Value> = (0..101)
        .map(|index| (format!("unknown{index}"), json!(null)))
        .collect();
    for case in 0..7 {
        let mut data = input();
        let graph = &mut data["song"]["mod_graphs"][0];
        graph["id"] = json!("bad");
        match case {
            0 => graph["scope"] = Value::Object(oversized.clone()),
            1 => graph["nodes"]["30"]["Target"]["combine"] = Value::Object(oversized.clone()),
            2 => {
                graph["nodes"]["30"]["Target"]["target"]["Global"] =
                    Value::Object(oversized.clone())
            }
            3 => graph["nodes"]["5"]["Transport"]["source"] = Value::Object(oversized.clone()),
            4 => {
                graph["nodes"]["40"]["Target"]["target"]["Track"]["param"] =
                    Value::Object(oversized.clone())
            }
            5 => {
                graph["nodes"]["30"]["Target"]["target"] =
                    json!({"Instrument":{"instrument":1,"param":oversized}})
            }
            _ => graph["nodes"]["2"] = json!({"AudioTap":{"source":oversized}}),
        }
        let mut f = setup(data);
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        assert!(matches!(
            prepare(&mut f, limits()),
            Err(ProjectModGridError::Record(SourceRecordError::Limit))
        ));
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
}

#[test]
fn audio_taps_keep_master_intent_and_report_unqualified_laws_in_both_versions() {
    use synth_project_v2::document::{AudioTap, AudioTapOwner, TapPosition};
    for version in ["1.0", "1.1"] {
        for source in [json!("Master"), json!({"Master":null})] {
            let mut data = input();
            data["version"] = json!(version);
            data["song"]["mod_graphs"][0]["nodes"]["2"] = json!({"AudioTap":{"source":source}});
            let actual: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
            assert!(matches!(
                actual.mod_graph_pool()[0].node(ModNodeId::new(2)),
                Some(ModNodeConfig::AudioTap(
                    synth_sequencer::mod_grid::AudioTapNode {
                        source: synth_sequencer::AudioTapSource::Master,
                    }
                ))
            ));
            let mut f = setup(data.clone());
            let trace = install(&mut f);
            assert_eq!(f.candidate.mod_grids[0].data().edges.len(), 2);
            assert!(matches!(
                f.candidate.mod_grids[0].data().nodes[0].config,
                ModGridConfig::AudioTap {
                    source: ModGridAudioTap::Point(AudioTap {
                        owner: AudioTapOwner::Bus(id),
                        position: TapPosition::PreFader,
                    }),
                } if id == f.candidate.master.id
            ));
            let report = emit(&f, trace);
            assert!(report.entries().any(|row| row.path().as_str()
                == "/song/mod_graphs/0/nodes/2/AudioTap/source"
                && matches!(row.action(), ReportAction::Normalized {reason:Normalization::SourceType,policy,..}
                    if policy.as_str()=="v1_mod_grid_prefader_tap_intent_v1")));
            assert!(report.entries().any(|row| row.path().as_str()
                == "/song/mod_graphs/0/nodes/2/AudioTap/source"
                && matches!(row.action(),ReportAction::Unqualified {capability,..}
                    if capability.as_str()=="v1_mod_grid_tap_delay_follower_mute_click_not_qualified")));
            let mut f = setup(data);
            let trace = install(&mut f);
            let mut grid = f.candidate.mod_grids.pop().unwrap().data().clone();
            let ModGridConfig::AudioTap {
                source: ModGridAudioTap::Point(point),
            } = &mut grid.nodes[0].config
            else {
                panic!("master tap")
            };
            point.position = TapPosition::PostEffects;
            f.candidate
                .mod_grids
                .push(ModGridDefinition::try_from(grid).unwrap());
            let native = f.native();
            let catalogue = Catalogue::builtin().unwrap();
            let mut report =
                ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
            assert!(trace.emit_report(&mut report).is_err());
            assert!(report.finish().is_err());
        }
    }
}

#[test]
fn invalid_or_unavailable_tap_sources_are_omitted_without_resurrecting_later_writers() {
    for case in 0..9 {
        let mut data = input();
        let mut song: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
        let track = song.create_track("Unbound");
        assert_eq!(serde_json::to_value(track).unwrap(), json!(0));
        data["song"] = serde_json::to_value(song).unwrap();
        let source = match case {
            0 => json!({}),
            1 => json!({"source":null}),
            2 => json!({"source":{"Track":-1}}),
            3 => json!({"source":{"Track":999}}),
            4..=6 => json!({"source":{"Track":0}}),
            7 => json!({"source":{"Master":null,"unexpected":true}}),
            _ => json!({"source":["Master",0,1]}),
        };
        let graph = &mut data["song"]["mod_graphs"][0];
        graph["nodes"]["2"] = json!({"AudioTap":source});
        graph["connections"] = json!([
            {"from":2,"from_port":"ignored","to":10,"to_port":"rate_cv"},
            {"from":5,"from_port":"ignored","to":10,"to_port":"rate_cv"},
            {"from":10,"from_port":"out","to":30,"to_port":"in"}
        ]);
        if case == 6 {
            let duplicate = data["song"]["tracks"][0].clone();
            data["song"]["tracks"]
                .as_array_mut()
                .unwrap()
                .push(duplicate);
        }
        let mut f = setup_with_tracks(data, if case == 5 { &[0] } else { &[] });
        let trace = install(&mut f);
        assert_eq!(
            f.candidate.mod_grids[0].data().nodes.len(),
            if case == 5 { 6 } else { 5 },
            "case {case}"
        );
        assert_eq!(
            f.candidate.mod_grids[0].data().edges.len(),
            if case == 5 { 2 } else { 1 },
            "case {case}"
        );
        let report = emit(&f, trace);
        if case == 5 {
            assert!(report.entries().any(|row| row.path().as_str()
                == "/song/mod_graphs/0/nodes/2/AudioTap/source"
                && matches!(row.action(), ReportAction::Unqualified {capability,..}
                    if capability.as_str()=="native_mod_grid_tap_unbound_source_channel")));
            assert!(!report.entries().any(|row| row.path().as_str()
                == "/song/mod_graphs/0/nodes/2/AudioTap"
                && matches!(row.action(), ReportAction::Omitted { .. })));
            continue;
        }
        if case == 8 {
            assert!(!report.entries().any(|row| {
                row.path()
                    .as_str()
                    .starts_with("/song/mod_graphs/0/nodes/2/AudioTap/source/")
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::UnknownField
                        }
                    )
            }));
        }
        let reason = match case {
            3 | 6 => Omission::InvalidIdentity,
            4 | 5 => Omission::DependentOmission,
            _ => Omission::InvalidValue,
        };
        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/nodes/2/AudioTap"
            && matches!(row.action(),ReportAction::Omitted {reason:actual} if std::mem::discriminant(actual)==std::mem::discriminant(&reason))), "case {case}");
        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/connections/1"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            )));
        if case == 7 {
            assert!(report.entries().any(|row| row.path().as_str()
                == "/song/mod_graphs/0/nodes/2/AudioTap/source/unexpected"
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                )));
        }
    }
}

fn script_input(params: Value) -> Value {
    let mut data = input();
    let graph = &mut data["song"]["mod_graphs"][0];
    graph["nodes"]["10"] =
        json!({"Module":{"module_type":"script","params":params,"seed":u64::MAX}});
    graph["connections"][0]["from_port"] = json!("out1");
    graph["connections"][1]["to_port"] = json!("in1");
    data
}
fn stored_script(f: &Fixture) -> &synth_project_v2::scripts::ScriptDefinition {
    f.candidate.mod_grids[0]
        .data()
        .nodes
        .iter()
        .find_map(|node| {
            if let ModGridConfig::Module { definition, .. } = &node.config
                && let synth_project_v2::graph::NodeDefinition::Script(value) = definition.as_ref()
            {
                Some(value)
            } else {
                None
            }
        })
        .unwrap()
}
#[test]
fn fresh_control_scripts_keep_inactive_requests_seed_and_fixed_ports_in_both_versions() {
    use synth_core::Describable;
    use synth_project_v2::{scripts::ScriptDomain, values::ParameterKey};
    assert!(
        synth_modules::ScriptModule::new()
            .descriptor()
            .parameters
            .is_empty()
    );
    for version in ["1.0", "1.1"] {
        let mut data = script_input(json!({"zeta":-0.0,"alpha":0.375,"Case_Name":-17.5}));
        data["version"] = json!(version);
        let actual: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
        let Some(ModNodeConfig::Module(source)) =
            actual.mod_graph_pool()[0].node(ModNodeId::new(10))
        else {
            panic!("source Script")
        };
        let mut f = setup(data);
        let trace = install(&mut f);
        assert_eq!(f.candidate.mod_grids[0].data().edges.len(), 2);
        let native = stored_script(&f);
        assert_eq!(native.domain(), ScriptDomain::Control);
        assert!(native.source().as_str().is_empty());
        assert!(native.bindings().rows().is_empty());
        assert_eq!(native.parameters().entries().len(), 3);
        for (index, (name, request)) in source.params.iter().enumerate() {
            let key = ParameterKey::try_from(name.clone()).unwrap();
            let id = native.parameters().get(&key).unwrap();
            assert_eq!(usize::from(id.as_u16()), index);
            assert_eq!(
                native
                    .parameter_state()
                    .value(id)
                    .unwrap()
                    .as_f32()
                    .to_bits(),
                request.to_bits()
            );
        }
        assert!(matches!(f.candidate.mod_grids[0].data().nodes[3].config,
            ModGridConfig::Module {seed:Some(seed),..} if seed == ModModuleSeed::new(u64::MAX)));
        let constructor = serde_json::to_value(native).unwrap();
        let owner = f.candidate.mod_grids[0].data().nodes[3].id;
        let report = emit(&f, trace);
        for field in ["source", "state", "bindings"] {
            let destination =
                format!("/mod_grids/0/nodes/3/config/module/definition/script/{field}");
            let expected = serde_json::to_string(&constructor[field]).unwrap();
            assert!(report.entries().any(|row|row.path().as_str()=="/song/mod_graphs/0/nodes/10/Module"
                && row.native_json()==Some(expected.as_str())
                && matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceDefault,policy,destination:ReportDestination::SnapshotField {field},..}
                    if policy.as_str()=="v1_mod_grid_fresh_script_host_v1" && field.as_str()==destination)));
        }
        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/nodes/10/Module/params"
            && matches!(row.action(),ReportAction::Exact {destination:ReportDestination::Entity(id)}
                if id==&synth_project_v2::identity_table::EntityIdentity::of(owner))));
        for key in source.params.keys() {
            let path = format!("/song/mod_graphs/0/nodes/10/Module/params/{key}");
            assert!(report.entries().any(|row| row.path().as_str() == path
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        destination: ReportDestination::ScriptParameter { .. },
                        ..
                    }
                )));
            assert!(report.entries().any(|row| row.path().as_str() == path
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored
                    }
                )));
        }
        for (index, field, port) in [(0, "from_port", "out"), (1, "to_port", "in5")] {
            let mut data = script_input(json!({"alpha":0.375}));
            data["version"] = json!(version);
            data["song"]["mod_graphs"][0]["connections"][index][field] = json!(port);
            let mut f = setup(data);
            let trace = install(&mut f);
            assert_eq!(f.candidate.mod_grids[0].data().edges.len(), 1);
            let report = emit(&f, trace);
            let path = format!("/song/mod_graphs/0/connections/{index}");
            assert!(report.entries().any(|row| row.path().as_str() == path
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidTopology
                    }
                )));
        }
    }
}
#[test]
fn inactive_script_invalid_values_preserve_name_reservations_and_sparse_absence() {
    use synth_project_v2::values::ParameterKey;
    let mut overflow_policies = BTreeMap::new();
    let mut nonfinite = false;
    for (key, raw, expected) in [
        ("beta", "1e100", f32::INFINITY),
        ("beta_neg", "-1e100", f32::NEG_INFINITY),
    ] {
        let input = format!(r#"{{"module_type":"script","params":{{"{key}":{raw}}}}}"#);
        let policy = match serde_json::from_str::<ModuleNode>(&input) {
            Ok(decoded) => {
                assert_eq!(decoded.params[key], expected);
                nonfinite = true;
                "v1_mod_grid_direct_f32_nonfinite_sparse_absence_v1"
            }
            Err(error) => {
                assert!(error.to_string().contains("number out of range"));
                "v1_mod_grid_invalid_numeric_script_sparse_absence_v1"
            }
        };
        overflow_policies.insert(key, policy);
    }
    let mut f = setup(script_input(
        json!({"":1,"alpha":false,"beta":1e100,"beta_neg":-1e100,"gamma":1e-50,"zeta":-0.0}),
    ));
    let trace = install(&mut f);
    let native = stored_script(&f);
    assert_eq!(native.parameters().entries().len(), 5);
    for (index, name) in ["alpha", "beta", "beta_neg", "gamma", "zeta"]
        .into_iter()
        .enumerate()
    {
        let id = native
            .parameters()
            .get(&ParameterKey::try_from(name.to_owned()).unwrap())
            .unwrap();
        assert_eq!(usize::from(id.as_u16()), index);
        match name {
            "alpha" | "beta" | "beta_neg" => assert!(native.parameter_state().value(id).is_none()),
            "gamma" => assert_eq!(
                native
                    .parameter_state()
                    .value(id)
                    .unwrap()
                    .as_f32()
                    .to_bits(),
                0.0f32.to_bits()
            ),
            _ => assert_eq!(
                native
                    .parameter_state()
                    .value(id)
                    .unwrap()
                    .as_f32()
                    .to_bits(),
                (-0.0f32).to_bits()
            ),
        }
    }
    let report = emit(&f, trace);
    for key in ["alpha", "beta"] {
        let path = format!("/song/mod_graphs/0/nodes/10/Module/params/{key}");
        assert!(report.entries().any(|row| row.path().as_str() == path
            && matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::NativeAbsence,
                    destination: ReportDestination::ScriptParameter { .. },
                    ..
                }
            )));
    }
    for (key, reason, policy) in [
        (
            "alpha",
            Normalization::NativeAbsence,
            "v1_mod_grid_invalid_script_sparse_absence_v1",
        ),
        (
            "beta",
            Normalization::NativeAbsence,
            overflow_policies["beta"],
        ),
        (
            "beta_neg",
            Normalization::NativeAbsence,
            overflow_policies["beta_neg"],
        ),
        (
            "gamma",
            Normalization::SourceNumeric,
            "v1_mod_grid_direct_f32_decode_v1",
        ),
        (
            "zeta",
            Normalization::SourceType,
            "v1_mod_grid_inactive_script_knob_request_v1",
        ),
    ] {
        let path = format!("/song/mod_graphs/0/nodes/10/Module/params/{key}");
        assert!(report.entries().any(|row|row.path().as_str()==path
            && matches!(row.action(),ReportAction::Normalized {reason:actual,policy:actual_policy,..}
                if *actual==reason && actual_policy.as_str()==policy)));
    }
    for key in ["beta", "beta_neg"] {
        let path = format!("/song/mod_graphs/0/nodes/10/Module/params/{key}");
        let expected =
            if overflow_policies[key] == "v1_mod_grid_direct_f32_nonfinite_sparse_absence_v1" {
                Omission::SourceIgnored
            } else {
                Omission::InvalidValue
            };
        assert!(report.entries().any(|row|row.path().as_str()==path
            && matches!(row.action(),ReportAction::Omitted {reason} if std::mem::discriminant(reason)==std::mem::discriminant(&expected))));
    }
    assert_eq!(
        report
            .entries()
            .filter(
                |row| row.path().as_str() == "/song/mod_graphs/0/nodes/10/Module"
                    && matches!(row.action(),ReportAction::Unqualified {capability,..}
            if capability.as_str()=="v1_mod_grid_nonfinite_script_request")
            )
            .count(),
        usize::from(nonfinite)
    );
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/mod_graphs/0/nodes/10/Module/params/"
        && matches!(
            row.action(),
            ReportAction::Omitted {
                reason: Omission::InvalidIdentity
            }
        )));
    for params in [json!(null), json!([1, 2]), json!(false)] {
        let mut f = setup(script_input(params));
        let trace = install(&mut f);
        assert!(stored_script(&f).parameters().entries().is_empty());
        let report = emit(&f, trace);
        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/nodes/10/Module/params"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidValue
                }
            )));
    }
    for body in [json!({"module_type":"script"}), json!(["script"])] {
        let mut data = script_input(json!({}));
        data["song"]["mod_graphs"][0]["nodes"]["10"]["Module"] = body;
        assert!(serde_json::from_str::<Song>(&data["song"].to_string()).is_ok());
        let mut f = setup(data);
        let trace = install(&mut f);
        assert!(stored_script(&f).parameters().entries().is_empty());
        let report = emit(&f, trace);
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceDefault,policy,..} if policy.as_str()=="v1_mod_grid_fresh_script_host_v1")));
    }
}
#[test]
fn script_state_history_values_program_seed_and_report_budget_cannot_change_after_preparation() {
    for case in 0..6 {
        let data = script_input(json!({"alpha":0.375,"beta":0.5}));
        let mut f = setup(data.clone());
        let trace = install(&mut f);
        let mut bounds = budget();
        if case == 5 {
            let count = emit(&f, trace).entries().count();
            f = setup(data);
            let trace = install(&mut f);
            bounds.entries = ReportEntries::new(count - 1);
            let native = f.native();
            let catalogue = Catalogue::builtin().unwrap();
            let mut report =
                ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, bounds).unwrap();
            assert!(trace.emit_report(&mut report).is_err());
            assert!(report.finish().is_err());
            continue;
        }
        let mut grid = f.candidate.mod_grids.pop().unwrap().data().clone();
        let config = &mut grid.nodes[3].config;
        let mut raw = serde_json::to_value(&*config).unwrap();
        let script = &mut raw["module"]["definition"]["script"];
        match case {
            0 => script["parameter_state"]["values"][0]["value"] = json!(0.75),
            1 => script["parameter_state"]["history"]["entries"][0]["name"] = json!("changed"),
            2 => {
                let state: synth_project_v2::identity::ScriptStateId =
                    f.allocation.allocate().unwrap();
                script["state"] = serde_json::to_value(state).unwrap();
            }
            3 => raw["module"]["seed"] = json!("1"),
            _ => script["source"] = json!("out1 = 1;"),
        }
        *config = serde_json::from_str(&raw.to_string()).unwrap();
        f.candidate
            .mod_grids
            .push(ModGridDefinition::try_from(grid).unwrap());
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, bounds).unwrap();
        assert!(trace.emit_report(&mut report).is_err(), "case {case}");
        assert!(report.finish().is_err());
    }
}
