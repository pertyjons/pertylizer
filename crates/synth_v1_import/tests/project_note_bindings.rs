//! Original-owner joins for pooled, dormant and missing note-processing graphs.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
#[path = "support/project_note_limits.rs"]
mod note_limits;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::{
    document::ProjectDocument, identity::ProjectNamespace, note_grid::NoteGridConfig,
};
use synth_sequencer::{Duration, NoteGraphId, NoteModuleId, PatternTick, Pitch, Song, Velocity};
use synth_sequencer::{
    note::Ornament,
    note_graph::NoteModuleConfig,
    note_processor::{Chord, NoteProcessor},
};
use synth_v1_import::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::{
        LegacyNoteCount, note_pool::LegacyRetiredStageCount,
    },
    authoring::saved_note_config::LegacyNoteConfigEntries,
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
        fields: SourceRecordFieldCount::new(100),
        graphs: note_limits::limits(SourceRecordFieldCount::new(100)),
        racks: ProjectRackLimits {
            stages: LegacyRetiredStageCount::new(100),
            stages_per_pattern: LegacyRetiredStageCount::new(100),
            array_entries: LegacyNoteConfigEntries::new(100),
        },
    }
}
fn input(song: &Song) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":song})
}
fn song() -> Song {
    let mut song = Song::new("Bindings");
    assert_eq!(
        serde_json::to_value(song.create_return_bus("Return")).unwrap(),
        json!(0)
    );
    let pid = song.create_pattern(Duration(960));
    let p = song.pattern_mut(pid).unwrap();
    let note = p.add_note(PatternTick(240), Pitch::new(60).unwrap(), Velocity::MF);
    assert!(p.resize_note(note, Duration(240)));
    song
}
fn add_graph(song: &mut Song, kind: Option<NoteModuleConfig>) -> NoteGraphId {
    let id = song.create_note_graph("Pool");
    if let Some(kind) = kind {
        song.note_graph_mut(id)
            .unwrap()
            .try_insert_node(NoteModuleId::new(10), kind)
            .unwrap();
    }
    id
}
fn setup(data: Value) -> Fixture {
    let mut f = Fixture::new(data, &[], &[0]);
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
fn install(f: &mut Fixture) -> ProjectPatternsTrace {
    let p = prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, limits()).unwrap();
    f.candidate.patterns = p.patterns;
    f.candidate.editor.note_lanes = p.note_lanes;
    f.candidate.note_graphs = p.note_graphs;
    f.candidate.editor.layouts.extend(p.graph_layouts);
    p.trace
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
fn emit(f: &Fixture, native: &ProjectDocument, trace: ProjectPatternsTrace) -> ConversionReport {
    assert_eq!(native.data().returns[0].id, f.bus(0));
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
#[test]
fn actual_note_scope_ornament_controls_preserve_both_authoring_fields_in_both_versions() {
    for case in ["none", "missing", "empty", "chord", "generator"] {
        for version in ["1.0", "1.1"] {
            let mut song = song();
            let pid = song.patterns().next().unwrap().id;
            let binding = match case {
                "none" => None,
                "missing" => Some(NoteGraphId::new(999)),
                "empty" => Some(add_graph(&mut song, None)),
                "chord" => Some(add_graph(
                    &mut song,
                    Some(NoteModuleConfig::Processor(NoteProcessor::Chord(
                        Chord::new(&[0, 4]),
                    ))),
                )),
                _ => Some(add_graph(
                    &mut song,
                    Some(NoteModuleConfig::Euclidean(
                        synth_sequencer::note_graph::EuclideanGenerator {
                            steps: 1,
                            pulses: 1,
                            step_len: Duration(960),
                            ..Default::default()
                        },
                    )),
                )),
            };
            let nid = song.pattern(pid).unwrap().notes()[0].id;
            let note = song.pattern_mut(pid).unwrap().note_mut(nid).unwrap();
            note.ornament = Some(Ornament::default());
            note.note_graph = binding;
            let mut data = input(&song);
            data["version"] = json!(version);
            let mut execution = song.clone();
            let count = execution
                .freeze_pattern(pid, synth_core::Bpm::DEFAULT)
                .notes;
            assert_eq!(
                count,
                match case {
                    "chord" => 4,
                    "generator" => 1,
                    _ => 2,
                },
                "{case}"
            );
            let mut f = setup(data);
            let trace = install(&mut f);
            let native = f.native();
            let note = &native.data().patterns[0].notes[0];
            assert!(note.ornament.is_some());
            assert_eq!(
                note.note_graph.is_some(),
                matches!(case, "empty" | "chord" | "generator")
            );
            let report = emit(&f, &native, trace);
            if note.note_graph.is_some() {
                assert!(report.entries().any(|r|matches!(r.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_note_graph_ornament_pipeline_not_qualified")));
            }
            if case == "missing" {
                assert!(report.entries().any(
                    |r| r.path().as_str().ends_with("/notes/0/note_graph")
                        && matches!(
                            r.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidIdentity
                            }
                        )
                ));
            }
        }
    }
}
#[test]
fn resolved_empty_and_populated_pools_suppress_but_preserve_the_dormant_rack() {
    for empty in [false, true] {
        let mut song = song();
        let gid = add_graph(
            &mut song,
            if empty {
                None
            } else {
                Some(NoteModuleConfig::Processor(NoteProcessor::ScaleQuantize(
                    Default::default(),
                )))
            },
        );
        let pid = song.patterns().next().unwrap().id;
        let p = song.pattern_mut(pid).unwrap();
        p.add_processor(NoteProcessor::Chord(Chord::major()));
        p.set_note_graph(Some(gid));
        let mut execution = song.clone();
        assert_eq!(execution.migrate_processor_racks_to_graphs(), 0);
        execution.rebuild_note_graphs();
        assert_eq!(
            execution
                .freeze_pattern(pid, synth_core::Bpm::DEFAULT)
                .notes,
            1
        );
        let mut f = setup(input(&song));
        let trace = install(&mut f);
        let native = f.native();
        let p = &native.data().patterns[0];
        assert_eq!(native.data().note_graphs.len(), 2);
        let active = native
            .data()
            .note_graphs
            .iter()
            .find(|g| Some(g.id) == p.note_graph)
            .unwrap();
        assert_eq!(active.nodes.is_empty(), empty);
        let dormant = native
            .data()
            .note_graphs
            .iter()
            .find(|g| Some(g.id) != p.note_graph)
            .unwrap();
        assert!(matches!(
            dormant.nodes[0].config,
            NoteGridConfig::Chord { .. }
        ));
        let report = emit(&f, &native, trace);
        assert!(report.entries().any(|r|matches!(r.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_dormant_rack_fallback_not_native_bound")));
    }
}
#[test]
fn genuinely_missing_pattern_graphs_activate_the_rack_without_preserving_dangling_native_ids() {
    for pool in [
        None,
        Some(json!([])),
        Some(json!([{ "id":1,"name":"Other" }])),
    ] {
        let mut song = song();
        let pid = song.patterns().next().unwrap().id;
        let p = song.pattern_mut(pid).unwrap();
        p.add_processor(NoteProcessor::Chord(Chord::major()));
        p.set_note_graph(Some(NoteGraphId::new(999)));
        let mut execution = song.clone();
        assert_eq!(execution.migrate_processor_racks_to_graphs(), 0);
        execution.rebuild_note_graphs();
        assert_eq!(
            execution
                .freeze_pattern(pid, synth_core::Bpm::DEFAULT)
                .notes,
            3
        );
        let mut data = input(&song);
        if let Some(pool) = pool {
            data["song"]["note_graphs"] = pool;
        } else {
            data["song"].as_object_mut().unwrap().remove("note_graphs");
        }
        data["song"]["patterns"][0]["notes"][0]["note_graph"] = json!(999);
        let mut actual: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
        assert_eq!(
            actual.freeze_pattern(pid, synth_core::Bpm::DEFAULT).notes,
            3
        );
        let mut f = setup(data);
        let trace = install(&mut f);
        let native = f.native();
        let p = &native.data().patterns[0];
        let active = native
            .data()
            .note_graphs
            .iter()
            .find(|g| Some(g.id) == p.note_graph)
            .unwrap();
        assert!(matches!(
            active.nodes[0].config,
            NoteGridConfig::Chord { .. }
        ));
        let report = emit(&f, &native, trace);
        assert!(report.entries().any(|r|matches!(r.action(),ReportAction::Normalized {reason:Normalization::SourceRepair,policy,..} if policy.as_str()=="native_missing_note_graph_then_retired_rack_v1")));
        for path in [
            "/song/patterns/0/note_graph",
            "/song/patterns/0/notes/0/note_graph",
        ] {
            assert!(report.entries().any(|row| row.path().as_str() == path
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidIdentity
                    }
                )));
        }
    }
}
#[test]
fn unreadable_pools_and_unaddressable_declarations_keep_racks_dormant() {
    for pool in [
        json!("bad"),
        json!(null),
        json!({"0":{"id":999,"name":"Hidden"}}),
        json!([{"id":"bad","name":"Unreadable identity"}]),
        json!([{"name":"Missing identity"}]),
        json!([null]),
    ] {
        let mut song = song();
        let pid = song.patterns().next().unwrap().id;
        let p = song.pattern_mut(pid).unwrap();
        p.add_processor(NoteProcessor::Chord(Chord::major()));
        p.set_note_graph(Some(NoteGraphId::new(999)));
        let mut data = input(&song);
        data["song"]["note_graphs"] = pool.clone();
        data["song"]["patterns"][0]["notes"][0]["note_graph"] = json!(999);
        assert!(serde_json::from_str::<Song>(&data["song"].to_string()).is_err());
        let mut f = setup(data);
        let trace = install(&mut f);
        let native = f.native();
        assert_eq!(native.data().patterns[0].note_graph, None);
        assert_eq!(native.data().patterns[0].notes[0].note_graph, None);
        assert_eq!(native.data().note_graphs.len(), 1);
        assert!(matches!(
            native.data().note_graphs[0].nodes[0].config,
            NoteGridConfig::Chord { .. }
        ));
        let report = emit(&f, &native, trace);
        for path in [
            "/song/patterns/0/note_graph",
            "/song/patterns/0/notes/0/note_graph",
        ] {
            assert!(report.entries().any(|row| row.path().as_str() == path && matches!(row.action(), ReportAction::Omitted { reason } if matches!((reason, pool.is_array()), (Omission::InvalidIdentity, true) | (Omission::DependentOmission, false)))));
        }
        assert!(!report.entries().any(|row| matches!(row.action(), ReportAction::Normalized { policy,.. } if policy.as_str() == "native_missing_note_graph_then_retired_rack_v1")));
    }
}
#[test]
fn declared_omitted_and_ambiguous_graphs_never_activate_a_dormant_rack() {
    for ambiguous in [false, true] {
        let mut song = song();
        let gid = add_graph(
            &mut song,
            Some(NoteModuleConfig::ProbabilityGate(Default::default())),
        );
        let pid = song.patterns().next().unwrap().id;
        let p = song.pattern_mut(pid).unwrap();
        p.add_processor(NoteProcessor::Chord(Chord::major()));
        p.set_note_graph(Some(gid));
        let mut data = input(&song);
        if ambiguous {
            let g = data["song"]["note_graphs"][0].clone();
            data["song"]["note_graphs"].as_array_mut().unwrap().push(g);
        } else {
            data["song"]["note_graphs"][0]["nodes"] =
                json!({"0":{"ProbabilityGate":{}},"1":{"ProbabilityGate":{}}});
            data["song"]["note_graphs"][0]["connections"] = json!([{"from":0,"to":1,"port":"NoteStream"},{"from":1,"to":0,"port":"NoteStream"}]);
            let mut actual: Song = serde_json::from_str(&data["song"].to_string()).unwrap();
            assert_eq!(actual.migrate_processor_racks_to_graphs(), 0);
            actual.rebuild_note_graphs();
            assert_eq!(
                actual.freeze_pattern(pid, synth_core::Bpm::DEFAULT).notes,
                1
            );
        }
        let mut f = setup(data);
        let trace = install(&mut f);
        let native = f.native();
        assert_eq!(native.data().patterns[0].note_graph, None);
        assert_eq!(native.data().note_graphs.len(), 1);
        assert!(matches!(
            native.data().note_graphs[0].nodes[0].config,
            NoteGridConfig::Chord { .. }
        ));
        let report = emit(&f, &native, trace);
        assert!(report.entries().any(|r|r.path().as_str().ends_with("/patterns/0/note_graph")&&matches!(r.action(),ReportAction::Omitted {reason} if matches!((reason,ambiguous),(Omission::InvalidIdentity,true)|(Omission::DependentOmission,false)))));
    }
}
#[test]
fn raw_graph_rack_and_automation_limits_refuse_before_allocation() {
    let mut song = song();
    let graph_id = add_graph(
        &mut song,
        Some(NoteModuleConfig::ProbabilityGate(Default::default())),
    );
    assert_eq!(serde_json::to_value(graph_id).unwrap(), json!(0));
    let mut data = input(&song);
    data["song"]["note_graphs"][0]["id"] = json!("bad");
    data["song"]["patterns"][0]["automation"] =
        json!([{"target":{"Track":{"param":"Volume"}},"points":[[0,0.5,"Linear"]]}]);
    let mut f = setup(data);
    let mut bounds = limits();
    bounds.graphs.nodes =
        synth_v1_import::authoring::saved_note_pool::LegacyNotePoolNodeCount::new(0);
    let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
    assert!(matches!(
        prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, bounds),
        Err(ProjectPatternsError::GraphLimit)
    ));
    assert_eq!(
        f.allocation.candidate_snapshot(&f.authority).unwrap(),
        before
    );
    let mut data = input(&song);
    data["song"]["patterns"][0]["length"] = json!("bad");
    data["song"]["patterns"][0]["processors"] = json!([{"Humanize":{}}]);
    let mut f = setup(data);
    let mut bounds = limits();
    bounds.racks.stages = LegacyRetiredStageCount::new(0);
    let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
    assert!(matches!(
        prepare_project_patterns(&f.owners, &mut f.allocation, &f.authority, bounds),
        Err(ProjectPatternsError::RackLimit)
    ));
    assert_eq!(
        f.allocation.candidate_snapshot(&f.authority).unwrap(),
        before
    );
    let mut data = input(&song);
    data["song"]["patterns"][0]["automation"] = json!([{}]);
    let mut f = setup(data);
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
#[test]
fn final_references_pooled_values_layouts_source_namespace_and_budget_are_sealed() {
    for case in 0..7 {
        let mut song = song();
        let gid = add_graph(
            &mut song,
            Some(NoteModuleConfig::ProbabilityGate(Default::default())),
        );
        let other = add_graph(&mut song, None);
        assert_ne!(gid, other);
        let pid = song.patterns().next().unwrap().id;
        song.pattern_mut(pid).unwrap().set_note_graph(Some(gid));
        let data = input(&song);
        let mut f = setup(data.clone());
        let trace = install(&mut f);
        match case {
            0 => f.candidate.patterns[0].note_graph = Some(f.candidate.note_graphs[1].id),
            1 => f.candidate.note_graphs[0].name.push('x'),
            2 => f.candidate.editor.layouts.clear(),
            _ => {}
        }
        let native = f.native();
        let native = if case == 3 {
            let mut candidate = native.data().clone();
            let mut state = serde_json::to_value(&candidate.allocation).unwrap();
            state["namespace"] =
                serde_json::to_value(ProjectNamespace::from_bytes([99; 16])).unwrap();
            candidate.allocation = serde_json::from_value(state).unwrap();
            candidate.validate(&f.assets).unwrap()
        } else {
            native
        };
        let capture = if case == 4 {
            setup(data).capture
        } else {
            f.capture.clone()
        };
        let mut bound = budget();
        if case == 5 {
            bound.entries = ReportEntries::new(0);
        }
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = if case == 6 {
            ReportBuilder::new_v2(capture.primary().clone(), &native, &catalogue, bound).unwrap()
        } else {
            ReportBuilder::new_v4(capture, &native, &catalogue, bound).unwrap()
        };
        assert!(trace.emit_report(&mut report).is_err(), "case {case}");
        assert!(report.finish().is_err());
    }
}
