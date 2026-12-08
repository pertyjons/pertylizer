//! Authored retired processors in derived native graphs, with no V1 migration.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
#[path = "support/project_note_limits.rs"]
mod note_limits;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::{
    document::ProjectDocument,
    identity::ProjectNamespace,
    note_grid::{NoteGridConfig, NoteGridOutput},
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::{
            LegacyNoteCount, note_pool::LegacyRetiredStageCount,
        },
        saved_note_config::{
            LegacyNoteConfigBytes, LegacyNoteConfigEntries, LegacyNoteConfigLimits,
            SavedLegacyNoteConfig,
        },
    },
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn limits() -> ProjectPatternLimits {
    ProjectPatternLimits {
        automation: SourceAutomationLimits {
            fields: SourceRecordFieldCount::new(100),
            lanes: SourceAutomationLaneCount::new(100),
            lanes_per_pattern: SourceAutomationLaneCount::new(100),
            points: SourceAutomationPointCount::new(1000),
            points_per_lane: SourceAutomationPointCount::new(1000),
        },
        graphs: note_limits::limits(SourceRecordFieldCount::new(100)),
        fields: SourceRecordFieldCount::new(100),
        racks: ProjectRackLimits {
            stages: LegacyRetiredStageCount::new(100),
            stages_per_pattern: LegacyRetiredStageCount::new(100),
            array_entries: LegacyNoteConfigEntries::new(100),
        },
    }
}
fn pattern(id: u32, stages: Value) -> Value {
    json!({"id":id,"name":"Rack","length":960,"notes":[],"automation":[],"processors":stages})
}
fn input(patterns: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"patterns":patterns,"tracks":[],"return_busses":[{"id":7}]}})
}
fn setup(data: Value) -> Fixture {
    let mut f = Fixture::new(data, &[], &[7]);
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
fn prepare(f: &mut Fixture) -> PreparedProjectPatterns {
    prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, limits()).unwrap()
}
fn install(f: &mut Fixture) -> ProjectPatternsTrace {
    let prepared = prepare(f);
    f.candidate.patterns = prepared.patterns;
    f.candidate.editor.note_lanes = prepared.note_lanes;
    f.candidate.note_graphs.extend(prepared.note_graphs);
    f.candidate.editor.layouts.extend(prepared.graph_layouts);
    prepared.trace
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(10_000),
        encoded_bytes: ReportBytes::new(10_000_000),
        native_capture_bytes: ReportBytes::new(10_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(10_000_000),
    }
}
fn emit(f: &Fixture, native: &ProjectDocument, trace: ProjectPatternsTrace) -> ConversionReport {
    assert_eq!(native.data().returns[0].id, f.bus(7));
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
fn qualified(stage: &Value) -> NoteGridConfig {
    let source: synth_sequencer::NoteProcessor = serde_json::from_value(stage.clone()).unwrap();
    let canonical = serde_json::to_string(&source).unwrap();
    let raw = format!("{{\"Processor\":{canonical}}}");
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
#[test]
fn all_four_processor_kinds_preserve_authored_order_defaults_banks_and_seed_in_both_versions() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let mut stages = json!([{"Humanize":{"velocity":0.25,"gate":0.5,"seed":u64::MAX}},{"ScaleQuantize":{}},{"Arpeggiator":{"mode":"Custom","velocity":"RampDown","octaves":255,"custom":[0,-2,7],"legato":true,"latch":true,"continuous_phase":true}},{"Chord":{"intervals":[0,4,7,11,1,2,5,9],"count":0,"direction":"Down"}}]);
            if positional {
                stages[0] = json!({"Humanize":[0.25,0.5,u64::MAX]});
                stages[1] = json!({"ScaleQuantize":[]});
                stages[2]["Arpeggiator"]["mode"] = json!({"Custom":null});
                stages[2]["Arpeggiator"]["velocity"] = json!({"RampDown":null});
                stages[3]["Chord"]["direction"] = json!({"Down":null});
            }
            let expected = stages
                .as_array()
                .unwrap()
                .iter()
                .map(|stage| {
                    let _: synth_sequencer::NoteProcessor =
                        serde_json::from_str(&stage.to_string()).unwrap();
                    qualified(stage)
                })
                .collect::<Vec<_>>();
            let mut data = input(json!([pattern(9, stages)]));
            data["version"] = json!(version);
            let mut f = setup(data);
            f.candidate.seed = None;
            let before = f
                .allocation
                .candidate_snapshot(&f.authority)
                .unwrap()
                .high_water()
                .as_u64();
            let trace = install(&mut f);
            let native = f.native();
            let graph = &native.data().note_graphs[0];
            assert_eq!(
                graph
                    .nodes
                    .iter()
                    .map(|node| node.config.clone())
                    .collect::<Vec<_>>(),
                expected
            );
            assert_eq!(graph.edges.len(), 3);
            assert_eq!(graph.output, NoteGridOutput::Node(graph.nodes[3].id));
            assert_eq!(native.data().patterns[0].note_graph, Some(graph.id));
            assert_eq!(
                f.allocation
                    .candidate_snapshot(&f.authority)
                    .unwrap()
                    .high_water()
                    .as_u64(),
                before + 9
            );
            let NoteGridConfig::Humanize { seed, .. } = &graph.nodes[0].config else {
                panic!("humanize");
            };
            assert_eq!(seed.as_u64(), u64::MAX);
            let NoteGridConfig::Chord {
                intervals,
                selection,
                ..
            } = &graph.nodes[3].config
            else {
                panic!("chord");
            };
            assert_eq!(intervals.len(), 8);
            assert!(selection.active_intervals(intervals).is_empty());
            let report = emit(&f, &native, trace);
            assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_rack_humanize_host_salt_not_applied")));
            assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="native_seeded_rack_without_project_seed_not_executable")));
        }
    }
}
#[test]
fn malformed_leaves_keep_valid_siblings_and_wider_native_requests_are_explicit_repairs() {
    let custom = Value::Array((0..20).map(|i| json!(i)).collect());
    let stages = json!([{"Humanize":{"velocity":3,"gate":"bad","seed":u64::MAX,"extra":9}},{"ScaleQuantize":{"root":12,"mask":65535}},{"Chord":{"intervals":[0,4,"bad",7,1,2,3,4,8],"count":300,"strum":u64::MAX,"direction":"Down"}},{"Arpeggiator":{"mode":"Custom","rate":{"Ticks":u64::MAX},"octaves":0,"gate":"bad","swing":2,"velocity":"RampDown","latch":true,"legato":true,"continuous_phase":true,"custom":custom}}]);
    assert!(
        serde_json::from_str::<Vec<synth_sequencer::NoteProcessor>>(&stages.to_string()).is_err()
    );
    let mut f = setup(input(json!([pattern(1, stages)])));
    let trace = install(&mut f);
    let native = f.native();
    let nodes = &native.data().note_graphs[0].nodes;
    let NoteGridConfig::Humanize {
        velocity,
        gate,
        seed,
    } = &nodes[0].config
    else {
        panic!("humanize");
    };
    assert_eq!(velocity.as_normalized().as_f32(), 1.0);
    assert_eq!(gate.as_normalized().as_f32(), 0.0);
    assert_eq!(seed.as_u64(), u64::MAX);
    let NoteGridConfig::ScaleQuantize { root, mask } = &nodes[1].config else {
        panic!("scale");
    };
    assert_eq!(root.get(), 0);
    assert_eq!(mask.get(), 2741);
    let NoteGridConfig::Chord {
        intervals,
        selection,
        strum,
        ..
    } = &nodes[2].config
    else {
        panic!("chord");
    };
    assert_eq!(intervals.len(), 9);
    assert_eq!(intervals[2].get(), 0);
    assert_eq!(selection.active_intervals(intervals).len(), 9);
    assert_eq!(strum.as_u64(), 0);
    let NoteGridConfig::Arpeggiator(arp) = &nodes[3].config else {
        panic!("arp");
    };
    assert_eq!(arp.custom.len(), 20);
    assert_eq!(arp.octaves.requested(), 0);
    assert!(arp.latch && arp.legato && arp.continuous_phase);
    let report = emit(&f, &native, trace);
    let strum_rows = report
        .entries()
        .filter(|row| row.path().as_str().ends_with("/Chord/strum"))
        .collect::<Vec<_>>();
    assert_eq!(strum_rows.len(), 1);
    assert!(matches!(strum_rows[0].action(), ReportAction::Normalized {
        reason: Normalization::NativeDefault, policy, ..
    } if policy.as_str() == "native_retired_chord_strum_overflow_zero_v1"));
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str().ends_with("/Chord/count")
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceRepair,
                        ..
                    }
                ))
    );
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str().ends_with("/Humanize/extra")
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                ))
    );
    // Inactive bank entries do not contribute to the span. Preserve even the
    // widest request when zero or one active gap can represent it.
    for (count, requested, expected) in [
        (0, u64::MAX, u64::MAX),
        (1, u64::MAX, u64::MAX),
        (2, u64::MAX, u64::MAX),
        (3, u64::MAX / 2, u64::MAX / 2),
        (3, u64::MAX / 2 + 1, 0),
    ] {
        let mut f = setup(input(json!([pattern(
            1,
            json!([
                {"Chord":{"count":count,"strum":requested}}
            ])
        )])));
        let trace = install(&mut f);
        let native = f.native();
        let NoteGridConfig::Chord { strum, .. } = &native.data().note_graphs[0].nodes[0].config
        else {
            panic!("chord");
        };
        assert_eq!(strum.as_u64(), expected, "count={count}, strum={requested}");
        let report = emit(&f, &native, trace);
        assert!(report.entries().any(|row| row.path().as_str().ends_with("/Chord/strum")
            && matches!(row.action(), ReportAction::Normalized {reason, ..}
                if *reason == if expected == requested { Normalization::SourceRepair } else { Normalization::NativeDefault })));
    }
}
#[test]
fn unsupported_stages_and_incident_adjacencies_are_omitted_without_a_bridge() {
    let mut f = setup(input(json!([pattern(
        1,
        json!([{"Humanize":{}},{"Future":{"kept_in_report":9}},{"Chord":{}},{"Arpeggiator":{}}])
    )])));
    let trace = install(&mut f);
    let native = f.native();
    let graph = &native.data().note_graphs[0];
    assert_eq!(graph.nodes.len(), 3);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.edges[0].from, graph.nodes[1].id);
    assert_eq!(graph.edges[0].to, graph.nodes[2].id);
    let report = emit(&f, &native, trace);
    assert_eq!(
        report
            .entries()
            .filter(|row| matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceRepair, policy, ..
                } if policy.as_str() == "v1_retired_rack_omitted_incoming_adjacency_v1"
            ))
            .count(),
        2
    );
    assert!(report.entries().any(|row| matches!(
        row.action(),
        ReportAction::Omitted {
            reason: Omission::UnsupportedKind
        }
    )));
    assert!(
        !report
            .entries()
            .any(|row| matches!(row.action(), ReportAction::Omitted { .. })
                && row.path().as_str().ends_with("/processors/2"))
    );
    for (stages, source_output) in [
        (json!([{"Humanize":{}},{"Future":{}}]), true),
        (json!([{"Future":{}}]), true),
        (json!([{"Future":{}},{"Chord":{}}]), false),
        (json!([{"Future":{}},{"Future":{}}]), true),
    ] {
        let mut f = setup(input(json!([pattern(1, stages)])));
        let trace = install(&mut f);
        let native = f.native();
        let graph = &native.data().note_graphs[0];
        assert!(graph.edges.is_empty());
        assert_eq!(graph.output == NoteGridOutput::Source, source_output);
        let report = emit(&f, &native, trace);
        assert_eq!(
            report.entries().any(
                |row| matches!(row.action(), ReportAction::Normalized {policy,..}
            if policy.as_str() == "native_retired_rack_omitted_terminal_source_output_v1")
            ),
            source_output
        );
    }
}
#[test]
fn racks_longer_than_the_v1_node_cap_are_retained_in_full_within_trusted_limits() {
    let count = synth_sequencer::MAX_NOTE_GRID_NODES + 3;
    let stages = Value::Array(
        (0..count)
            .map(|_| json!({"Humanize":{"velocity":0,"gate":0}}))
            .collect(),
    );
    let mut f = setup(input(json!([pattern(1, stages)])));
    let trace = install(&mut f);
    let native = f.native();
    assert_eq!(native.data().note_graphs[0].nodes.len(), count);
    assert_eq!(native.data().note_graphs[0].edges.len(), count - 1);
    let _report = emit(&f, &native, trace);
}
#[test]
fn raw_rack_payload_and_array_limits_run_before_invalid_parent_or_tag_filtering() {
    for case in 0..5 {
        let mut stages = json!([{"Humanize":{}},{"Humanize":{}}]);
        let mut bounded = limits();
        match case {
            0 => bounded.racks.stages = LegacyRetiredStageCount::new(1),
            1 => bounded.racks.stages_per_pattern = LegacyRetiredStageCount::new(1),
            2 => {
                bounded.fields = SourceRecordFieldCount::new(8);
                let payload = Value::Object((0..9).map(|i| (format!("x{i}"), json!(i))).collect());
                stages = json!([{"Humanize":payload,"Chord":{}}]);
            }
            3 => {
                bounded.racks.array_entries = LegacyNoteConfigEntries::new(8);
                stages = json!([{"Chord":{"intervals":[0,1,2,3,4,5,6,7,8]}}]);
            }
            _ => {
                bounded.fields = SourceRecordFieldCount::new(8);
                let tags =
                    Value::Object((0..9).map(|i| (format!("tag{i}"), Value::Null)).collect());
                stages = json!([{"Arpeggiator":{"mode":tags}}]);
            }
        }
        let mut p = pattern(1, stages);
        p["id"] = json!("bad");
        let mut f = setup(input(json!([p])));
        assert!(matches!(
            prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, bounded),
            Err(ProjectPatternsError::RackLimit
                | ProjectPatternsError::Record(SourceRecordError::Limit))
        ));
    }
}
#[test]
fn rack_report_paths_follow_actual_graph_positions_among_other_pooled_graphs() {
    use synth_v1_import::authoring::saved_note_pool::LegacyNoteGraphKey;
    let mut data = input(json!([pattern(1, json!([{"Humanize":{"seed":7}}]))]));
    data["song"]["note_graphs"] = json!([{"id":20,"name":"Other","nodes":{}}]);
    let mut f = setup(data);
    let trace = install(&mut f);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::NoteGraph(id)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::NoteGraph(LegacyNoteGraphKey::new(20)),
        )
        .unwrap()
    else {
        panic!("pool");
    };
    let native = f.native();
    assert_eq!(native.data().note_graphs[0].id, *id);
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|row|row.path().as_str().ends_with("/Humanize/seed")&&matches!(row.action(),ReportAction::Normalized {destination:ReportDestination::SnapshotField {field},..} if field.as_str()=="/note_graphs/1/nodes/0/config/humanize/seed")));
}
#[test]
fn changed_rack_values_edges_layout_source_namespace_and_budget_poison_report_completion() {
    for case in 0..7 {
        let data = input(json!([pattern(
            1,
            json!([{"Humanize":{"seed":7}},{"Chord":{}}])
        )]));
        let mut f = setup(data.clone());
        let trace = install(&mut f);
        match case {
            0 => {
                if let NoteGridConfig::Humanize { seed, .. } =
                    &mut f.candidate.note_graphs[0].nodes[0].config
                {
                    *seed = synth_project_v2::note_grid::NoteRandomSeed::new(8);
                }
            }
            1 => f.candidate.note_graphs[0].edges.clear(),
            2 => f.candidate.editor.layouts.clear(),
            3 => f.candidate.note_graphs[0].output = NoteGridOutput::Source,
            _ => {}
        }
        let native = f.native();
        let native = if case == 4 {
            let mut candidate = native.data().clone();
            let mut allocation = serde_json::to_value(&candidate.allocation).unwrap();
            allocation["namespace"] =
                serde_json::to_value(ProjectNamespace::from_bytes([99; 16])).unwrap();
            candidate.allocation = serde_json::from_value(allocation).unwrap();
            candidate.validate(&f.assets).unwrap()
        } else {
            native
        };
        let catalogue = Catalogue::builtin().unwrap();
        let capture = if case == 5 {
            setup(data).capture
        } else {
            f.capture.clone()
        };
        let mut bound = budget();
        if case == 6 {
            bound.entries = ReportEntries::new(0);
        }
        let mut report = ReportBuilder::new_v4(capture, &native, &catalogue, bound).unwrap();
        assert!(trace.emit_report(&mut report).is_err(), "case {case}");
        assert!(report.finish().is_err());
    }
}

#[test]
fn rack_graph_defaults_and_automation_limits_do_not_consume_ids_on_refusal() {
    for (field, expected) in [
        (None, Normalization::SourceDefault),
        (Some(json!(null)), Normalization::SourceType),
        (Some(json!("bad")), Normalization::SourceRepair),
    ] {
        let mut p = pattern(1, json!([{"Chord":{}}]));
        if let Some(field) = field {
            p["note_graph"] = field;
        }
        let mut f = setup(input(json!([p])));
        let trace = install(&mut f);
        let native = f.native();
        let report = emit(&f, &native, trace);
        let expected_policy = if expected == Normalization::SourceRepair {
            "native_invalid_pattern_graph_absence_then_retired_rack_v1"
        } else {
            "v1_pattern_source_absence_then_retired_rack_v1"
        };
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/song/patterns/0/note_graph"
                    && matches!(row.action(), ReportAction::Normalized {reason,policy,..}
                if *reason == expected && policy.as_str() == expected_policy))
        );
    }
    let mut p = pattern(1, json!([{"Humanize":{}}]));
    p["automation"] = json!([{}]);
    let mut f = setup(input(json!([p])));
    let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
    let mut bounds = limits();
    bounds.automation.lanes = SourceAutomationLaneCount::new(0);
    assert!(matches!(
        prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, bounds),
        Err(ProjectPatternsError::Automation(
            SourceAutomationError::Limit
        ))
    ));
    assert_eq!(
        f.allocation.candidate_snapshot(&f.authority).unwrap(),
        before
    );
}
