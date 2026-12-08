//! Actual Project parser/joins versus V1's owning load and migration behavior.
use super::super::converted_sampler_graph::try_captured_source_with_recipe;
use super::*;
use synth_v1_import::authoring::{
    saved_legacy_project::LegacyProjectSourceError, saved_note_pool::LegacyNoteGraphKey,
};
#[test]
fn actual_project_parser_owns_drawn_cycle_diagnosis() {
    for scope in [Scope::Pattern, Scope::Note] {
        let mut case = recipe(LegacyNoteKind::ScaleQuantize, scope);
        case.nodes["1"] = case.nodes["0"].clone();
        case.connections =
            json!([{"from":0,"to":1,"port":"NoteStream"},{"from":1,"to":0,"port":"NoteStream"}]);
        let song = loaded(&case, false);
        let expected = observed(&song);
        assert_eq!(expected.len(), 8);
        assert!(
            expected
                .iter()
                .all(|e| e.pitch == MidiNote::new(69).unwrap())
        );
        let failure =
            try_captured_source_with_recipe(CapturedSource::Project, Some(&case)).unwrap_err();
        let Some(LegacyProjectSourceError::Field { field, reason }) =
            failure.downcast_ref::<LegacyProjectSourceError>()
        else {
            panic!("expected actual Project parser error: {failure:?}")
        };
        assert_eq!(field, "song.note_graphs");
        assert!(reason.contains("cycle in source drawn edges"));
    }
}
#[test]
fn missing_pattern_graph_diagnostic_names_the_reference_field() {
    let mut case = recipe(LegacyNoteKind::ScaleQuantize, Scope::Pattern);
    case.pattern_graph_override = Some(Some(LegacyNoteGraphKey::new(999)));
    let failure =
        try_captured_source_with_recipe(CapturedSource::Project, Some(&case)).unwrap_err();
    let Some(LegacyProjectSourceError::Import(synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyNotePoolJoinError::Field {field,reason}))=failure.downcast_ref::<LegacyProjectSourceError>() else {panic!("expected missing reference diagnostic: {failure:?}")};
    assert_eq!(field, "patterns[0].note_graph");
    assert!(reason.contains("missing source pooled Note Grid"));
}

use synth_project_v2::{
    note_grid::NoteGridAnalysisError,
    note_transforms::{NoteTransformError, ScriptedNoteTransformError},
};
use synth_sequencer::{PatternId, Song};
use synth_v1_import::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::{
        LegacyNotePoolJoinError, LegacyRetiredStageCount,
    },
    authoring::saved_note_pool::{LegacyNotePoolEdgeCount, LegacyNotePoolNodeCount},
};
fn loaded(case: &Recipe, migrate: bool) -> Song {
    let mut timeline = json!({"patterns":[{"id":0,"name":"Actual saved source","length":3840,"notes":[],"automation":[],"next_note_id":0}],"arrangement":[{}]});
    case.timeline(&mut timeline);
    let mut raw = serde_json::to_value(Song::new("Owning legacy load")).unwrap();
    raw["patterns"] = timeline["patterns"].clone();
    raw["note_graphs"] = case.pool();
    raw["next_note_graph_id"] = json!(2);
    raw["next_pattern_id"] = json!(1);
    let mut song: Song = serde_json::from_value(raw).unwrap();
    if migrate {
        assert_eq!(song.migrate_processor_racks_to_graphs(), 1);
    }
    song.rebuild_note_graphs();
    song
}
fn observed(song: &Song) -> Vec<Event> {
    let pattern = song.pattern(PatternId(0)).unwrap();
    let graphs = song.note_graphs().cloned().collect::<Vec<_>>();
    let mut scratch = ExpansionBuffer::new();
    let mut out = ExpansionBuffer::new();
    let mut lookback = lookback_pool();
    let mut events = Vec::new();
    for tick in 0..3840 {
        let mut scope = NoteScopeCtx {
            pool: &graphs,
            scratch: &mut scratch,
        };
        if let Some(graph) = pattern
            .note_graph()
            .and_then(|id| graphs.iter().find(|g| g.id == id))
        {
            graph.expand_at_tick(
                pattern.notes(),
                PatternTick(tick),
                HostKey::from(pattern.id),
                synth_core::Bpm::new(120.0),
                |_| true,
                Some(&mut scope),
                Some(&mut lookback),
                &mut out,
            );
        } else {
            pattern.expand_at_tick(
                PatternTick(tick),
                |_| true,
                synth_core::Bpm::new(120.0),
                Some(&mut scope),
                &mut out,
            );
        }
        assert_eq!(out.dropped(), 0, "loaded V1 oracle cannot hide drops");
        for note in out.notes() {
            events.push(Event {
                start: ClipTick::new(u64::from(tick)),
                duration: note.duration.map(|d| TickSpan::new(u64::from(d.0))),
                pitch: MidiNote::new(note.pitch.as_midi()).unwrap(),
                velocity: NoteVelocity::new(
                    synth_project_v2::sampling::UnitValue::try_from(note.velocity.as_f32())
                        .unwrap(),
                ),
            });
        }
    }
    events
}
fn audio(case: &Recipe, expected: &[Event]) {
    let capture = captured_source_with_recipe(CapturedSource::Project, Some(case));
    let actual = program(&capture);
    assert_eq!(admitted(&actual), expected);
    let plain = reference(&capture, expected);
    assert!(
        render(&actual, 100000) == render(&program(&plain), 100000),
        "actual saved join audio differs from owning V1 flat notes"
    );
}
fn root_pool_failure(case: &Recipe, phrase: &str) {
    let failure = try_captured_source_with_recipe(CapturedSource::Project, Some(case)).unwrap_err();
    let Some(LegacyProjectSourceError::Field { field, reason }) =
        failure.downcast_ref::<LegacyProjectSourceError>()
    else {
        panic!("expected actual Project parse context: {failure:?}")
    };
    assert_eq!(field, "song.note_graphs");
    assert!(reason.contains(phrase), "{reason}");
}
fn capacity_failure(case: &Recipe) {
    let failure = try_captured_source_with_recipe(CapturedSource::Project, Some(case)).unwrap_err();
    let Some(LegacyProjectSourceError::Import(LegacyNotePoolJoinError::Preparation(cause))) =
        failure.downcast_ref::<LegacyProjectSourceError>()
    else {
        panic!("expected original-owner preparation failure: {failure:?}")
    };
    assert!(
        matches!(
            cause,
            ScriptedNoteTransformError::Transform(NoteTransformError::Analysis(
                NoteGridAnalysisError::Capacity
            ))
        ),
        "expected native analysis capacity, not truncation: {cause:?}"
    );
}
#[test]
fn actual_loaded_value_writer_order_is_diagnosed_by_project_parsing() {
    for scope in [Scope::Pattern, Scope::Note] {
        for reverse in [false, true] {
            let mut case = recipe(LegacyNoteKind::StepLfo, scope);
            case.nodes = json!({"0":{"StepLfo":{"steps":[1.0],"step_len":1}},"1":{"StepLfo":{"steps":[0.0],"step_len":1}},"2":{"ProbabilityGate":{"probability":1.0,"seed":17}}});
            case.connections = json!([{"from":0,"to":2,"port":"Value","to_input":0},{"from":1,"to":2,"port":"Value","to_input":0}]);
            if reverse {
                case.connections.as_array_mut().unwrap().reverse();
            }
            let song = loaded(&case, false);
            let graph = song
                .note_graphs()
                .find(|g| g.id.0 == u32::from(scope == Scope::Note))
                .unwrap();
            assert_eq!(graph.connections().len(), 1);
            let expected = observed(&song);
            assert_eq!(expected.len(), if reverse { 8 } else { 0 });
            root_pool_failure(&case, "multiple writers");
            case.connections = Value::Array(vec![
                case.connections.as_array().unwrap().last().unwrap().clone(),
            ]);
            audio(&case, &expected);
        }
    }
}
#[test]
fn dangling_bindings_refuse_but_explicit_absence_and_empty_graph_precedence_render() {
    for scope in [Scope::Pattern, Scope::Note] {
        let mut case = recipe(LegacyNoteKind::ScaleQuantize, scope);
        case.rack = Some(json!([{"ScaleQuantize":{"root":0,"mask":1}}]));
        if scope == Scope::Pattern {
            case.pattern_graph_override = Some(Some(LegacyNoteGraphKey::new(999)));
        } else {
            case.note_graph_override = Some(Some(LegacyNoteGraphKey::new(999)));
        }
        let expected = observed(&loaded(&case, false));
        assert!(
            expected
                .iter()
                .all(|e| e.pitch == MidiNote::new(72).unwrap())
        );
        let failure =
            try_captured_source_with_recipe(CapturedSource::Project, Some(&case)).unwrap_err();
        let root = failure.downcast_ref::<LegacyProjectSourceError>().unwrap();
        match (scope, root) {
            (Scope::Pattern, LegacyProjectSourceError::Import(LegacyNotePoolJoinError::Field { field, .. })) => assert_eq!(field, "patterns[0].note_graph"),
            (Scope::Note, LegacyProjectSourceError::Import(LegacyNotePoolJoinError::Timeline(synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyTimelineError::Field { field, .. }))) => assert_eq!(field, "patterns[0].notes[0].note_graph"),
            _ => panic!("expected source-scoped reference diagnostic: {root:?}"),
        }
        if scope == Scope::Pattern {
            case.pattern_graph_override = Some(None);
        } else {
            case.note_graph_override = Some(None);
        }
        audio(&case, &expected);
    }
    let mut empty = recipe(LegacyNoteKind::ScaleQuantize, Scope::Pattern);
    empty.nodes = json!({});
    empty.rack = Some(json!([{"ScaleQuantize":{"root":0,"mask":1}}]));
    empty.shadowed_rack = true;
    empty.pattern_graph_override = Some(Some(LegacyNoteGraphKey::new(0)));
    let expected = observed(&loaded(&empty, false));
    assert_eq!(expected.len(), 8);
    assert!(
        expected
            .iter()
            .all(|e| e.pitch == MidiNote::new(69).unwrap())
    );
    audio(&empty, &expected);
}
#[test]
fn source_graph_and_retired_rack_one_over_limits_refuse_without_v1_truncation() {
    let identity = json!({"Processor":{"ScaleQuantize":{"root":0,"mask":4095}}});
    let meaningful = json!({"Processor":{"ScaleQuantize":{"root":0,"mask":1}}});
    for scope in [Scope::Pattern, Scope::Note] {
        for count in [32, 33] {
            let mut case = recipe(LegacyNoteKind::ScaleQuantize, scope);
            case.nodes = json!({});
            case.connections = json!([]);
            case.pool_nodes_capacity = LegacyNotePoolNodeCount::new(64);
            case.pool_graph_nodes_capacity = LegacyNotePoolNodeCount::new(64);
            case.pool_edges_capacity = LegacyNotePoolEdgeCount::new(64);
            for id in 0..count {
                case.nodes[id.to_string()] = if id == count - 1 {
                    meaningful.clone()
                } else {
                    identity.clone()
                };
                if id > 0 {
                    case.connections
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"from":id-1,"to":id,"port":"NoteStream"}));
                }
            }
            let expected = observed(&loaded(&case, false));
            assert_eq!(expected.len(), 8);
            assert!(
                expected
                    .iter()
                    .all(|e| e.pitch == MidiNote::new(72).unwrap())
            );
            if count == 32 {
                audio(&case, &expected);
            } else {
                capacity_failure(&case);
            }
        }
    }
    for count in [32, 33] {
        let mut case = recipe(LegacyNoteKind::ScaleQuantize, Scope::Pattern);
        case.rack_capacity = LegacyRetiredStageCount::new(64);
        case.rack = Some(Value::Array(
            (0..count)
                .map(|i| {
                    if i == count - 1 {
                        meaningful["Processor"].clone()
                    } else {
                        identity["Processor"].clone()
                    }
                })
                .collect(),
        ));
        let before = observed(&loaded(&case, false));
        assert!(before.iter().all(|e| e.pitch == MidiNote::new(72).unwrap()));
        let song = loaded(&case, true);
        let pattern = song.pattern(PatternId(0)).unwrap();
        assert!(pattern.processors().is_empty());
        let graph = song.note_graph(pattern.note_graph().unwrap()).unwrap();
        assert_eq!(graph.nodes().len(), 32);
        let after = observed(&song);
        assert_eq!(after.len(), 8);
        if count == 32 {
            assert_eq!(after, before);
            audio(&case, &after);
        } else {
            assert!(after.iter().all(|e| e.pitch == MidiNote::new(69).unwrap()));
            assert_ne!(after, before);
            capacity_failure(&case);
        }
    }
}
