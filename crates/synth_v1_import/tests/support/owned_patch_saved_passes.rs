//! Saved Repeat passes compiled together; local oracles and an independent song reference.
use super::*;
use std::collections::BTreeSet;
use synth_engine_v2::tempo::projection::IntervalProjectionDisposition;
use synth_project_v2::{
    note_intervals::{NoteIntervalDisposition, NoteIntervalRelease, PreparedNoteInterval},
    occurrence::LogicalNoteOccurrence,
    timeline::{LoopMode, Placement},
};

fn repeated(mut recipe: Recipe) -> Recipe {
    recipe.repeat_extent = Some(TickSpan::new(9600));
    recipe.song_start = SongTick::new(13);
    recipe
}
fn pass_requests(
    snapshot: &ProjectSnapshot,
    stop: SongTick,
    transport: TransportPass,
) -> Vec<PlacementSourceRequest> {
    let placement = snapshot.document().data().placements[0].id();
    [0, 1, 2]
        .map(|pass| {
            PlacementSourceRequest::new(placement, PlacementPass::new(pass), transport, stop)
        })
        .to_vec()
}
fn compile_passes(
    snapshot: &ProjectSnapshot,
    stop: SongTick,
    transport: TransportPass,
) -> owned_patch::NativeProgram {
    owned_patch::compile(
        snapshot,
        &pass_requests(snapshot, stop, transport),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap()
}
pub(super) fn intervals(program: &owned_patch::NativeProgram) -> Vec<&PreparedNoteInterval> {
    program
        .notes()
        .projection()
        .dispositions()
        .iter()
        .filter_map(|d| {
            let payload = match d {
                IntervalProjectionDisposition::Interval(n) => n.payload(),
                IntervalProjectionDisposition::Collapsed(n) => n.payload(),
                IntervalProjectionDisposition::Omitted(n) => n,
            };
            match payload.source() {
                NoteIntervalDisposition::Interval(note) => Some(note),
                _ => None,
            }
        })
        .collect()
}
fn event(note: &PreparedNoteInterval) -> Event {
    Event {
        start: ClipTick::new(u64::try_from(note.start().as_local_tick().get()).unwrap()),
        duration: note.shaped_intent().duration().as_optional_span(),
        pitch: note.pitch(),
        velocity: note.velocity().as_velocity(),
    }
}
fn local_events(program: &owned_patch::NativeProgram, pass: PlacementPass) -> Vec<Event> {
    intervals(program)
        .into_iter()
        .filter(|n| n.occurrence().placement_pass() == pass)
        .map(event)
        .collect()
}
fn identities(program: &owned_patch::NativeProgram) -> BTreeSet<LogicalNoteOccurrence> {
    intervals(program)
        .into_iter()
        .map(|n| n.occurrence().clone())
        .collect()
}
fn absolute(events: &[Event], pass: PlacementPass) -> Vec<Event> {
    events
        .iter()
        .cloned()
        .map(|mut event| {
            event.start = ClipTick::new(
                event
                    .start
                    .as_u64()
                    .checked_add(pass.get().checked_mul(3840).unwrap())
                    .unwrap(),
            );
            event
        })
        .collect()
}
fn flat_reference(snapshot: &ProjectSnapshot, events: &[Event]) -> ProjectSnapshot {
    let flat = reference(snapshot, events);
    let mut data = flat.document().candidate();
    data.patterns[0].length = 9600.try_into().unwrap();
    let Placement::Pattern(placed) = &mut data.placements[0] else {
        panic!("saved pattern placement")
    };
    placed.loop_mode = LoopMode::Clip;
    placed.length_override = None;
    capture(data, flat.assets().clone())
}
fn flat_program(snapshot: &ProjectSnapshot, stop: SongTick) -> owned_patch::NativeProgram {
    let placement = snapshot.document().data().placements[0].id();
    owned_patch::compile(
        snapshot,
        &[PlacementSourceRequest::new(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            stop,
        )],
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap()
}
fn assert_capture_context(
    snapshot: &ProjectSnapshot,
    program: &owned_patch::NativeProgram,
    transport: TransportPass,
) {
    assert_eq!(program.contexts().len(), 3);
    for (index, context) in program.contexts().iter().enumerate() {
        let pass = PlacementPass::new(u64::try_from(index).unwrap());
        assert_eq!(context.revision(), snapshot.revision());
        assert_eq!(
            context.capture().document().data(),
            snapshot.document().data()
        );
        assert_eq!(context.request().placement_pass(), pass);
        assert_eq!(context.request().transport_pass(), transport);
        let binding = snapshot
            .document()
            .placement_clock_binding(context.request().placement(), pass)
            .unwrap();
        assert_eq!(
            binding.origin().as_i128(),
            13 + i128::try_from(index).unwrap() * 3840
        );
        assert_eq!(
            binding.local_end().get(),
            if index == 2 { 1920 } else { 3840 }
        );
    }
    assert!(
        program
            .dispositions()
            .contains(&owned_patch::Disposition::UnqualifiedWholePerformance)
    );
    for note in intervals(program) {
        let occurrence = note.occurrence();
        assert_eq!(
            occurrence.namespace(),
            snapshot.document().data().allocation.namespace()
        );
        assert_eq!(occurrence.transport_pass(), transport);
        assert_eq!(
            occurrence.placement(),
            Some(snapshot.document().data().placements[0].id())
        );
        assert_eq!(
            occurrence.pattern(),
            snapshot.document().data().patterns[0].id
        );
        assert!(note.start().as_local_tick().get() >= 0);
        assert!(
            note.start().as_local_tick().get()
                < if occurrence.placement_pass() == PlacementPass::new(2) {
                    1920
                } else {
                    3840
                }
        );
    }
    let ids = identities(program);
    assert_eq!(
        ids.len(),
        intervals(program).len(),
        "pass identities cannot collapse"
    );
    let groups = [0, 1, 2].map(|pass| {
        ids.iter()
            .filter(|id| id.placement_pass() == PlacementPass::new(pass))
            .collect::<BTreeSet<_>>()
    });
    assert!(
        groups[0].is_disjoint(&groups[1])
            && groups[1].is_disjoint(&groups[2])
            && groups[0].is_disjoint(&groups[2])
    );
    let semantic_sources = |pass| {
        intervals(program)
            .into_iter()
            .filter(|n| n.occurrence().placement_pass() == pass)
            .map(|n| (n.occurrence().origin(), n.occurrence().path().to_vec()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        semantic_sources(PlacementPass::new(0)),
        semantic_sources(PlacementPass::new(1)),
        "pass reset preserves semantic source and branch provenance"
    );
}
fn compare_audio(
    snapshot: &ProjectSnapshot,
    actual: &owned_patch::NativeProgram,
    expected: &[Event],
    stop: SongTick,
) {
    let reference = flat_reference(snapshot, expected);
    let expected = render(&flat_program(&reference, stop), 240000);
    let actual = render(actual, 240000);
    assert!(
        actual == expected,
        "repeat/flat audio differs at {:?}",
        actual.iter().zip(&expected).position(|(a, b)| a != b)
    );
}
#[test]
fn saved_repeat_processors_reset_local_phase_and_partial_pass_windows() {
    use LegacyNoteKind::*;
    for scope in [Scope::Pattern, Scope::Note] {
        for kind in [
            ScaleQuantize,
            Chord,
            Arpeggiator,
            Euclidean,
            NoteLfo,
            StepLfo,
            Envelope,
            Script,
            Delay,
            Ratchet,
        ] {
            if kind == Envelope && scope == Scope::Note {
                continue;
            }
            let mut case = repeated(recipe(kind, scope));
            match kind {
                Arpeggiator => {
                    case.nodes["0"]["Processor"]["Arpeggiator"]["rate"] = json!({"Ticks":125})
                }
                Euclidean => case.nodes["0"]["Euclidean"]["step_len"] = json!(250),
                NoteLfo => case.nodes["0"]["NoteLfo"]["period"] = json!(500),
                StepLfo => case.nodes["0"]["StepLfo"]["step_len"] = json!(250),
                Delay => {
                    case.notes = json!([{"id":0,"start":10,"duration":30,"pitch":69,"velocity":0.5},{"id":1,"start":3800,"duration":30,"pitch":69,"velocity":0.5}])
                }
                _ => {}
            }
            let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
            let stop = SongTick::new(11000);
            let actual = compile_passes(&snapshot, stop, TransportPass::new(0));
            assert_capture_context(&snapshot, &actual, TransportPass::new(0));
            let native_timing = case.oracle == Oracle::NativeNoteTiming;
            if native_timing {
                assert_ne!(legacy_mode(&case, true), legacy(&case));
            }
            let mut all = Vec::new();
            for pass in [0, 1, 2] {
                let pass = PlacementPass::new(pass);
                let end = PatternTick(if pass == PlacementPass::new(2) {
                    1920
                } else {
                    3840
                });
                let expected = legacy_window(&case, native_timing, end);
                assert_eq!(
                    local_events(&actual, pass),
                    expected,
                    "{kind:?}/{scope:?}/{pass:?} complete local stream"
                );
                all.extend(absolute(&expected, pass));
            }
            compare_audio(&snapshot, &actual, &all, stop);
        }
    }
}
#[test]
fn saved_repeat_random_profiles_separate_draw_policy_from_pass_identity() {
    for scope in [Scope::Pattern, Scope::Note] {
        for kind in [
            LegacyNoteKind::Humanize,
            LegacyNoteKind::ProbabilityGate,
            LegacyNoteKind::Script,
        ] {
            let mut case = repeated(recipe(kind, scope));
            case.notes = raw_notes(
                32,
                synth_sequencer::time::Duration(120),
                synth_sequencer::time::Duration(60),
            );
            if kind == LegacyNoteKind::ProbabilityGate {
                case.nodes["0"]["ProbabilityGate"]["probability"] = json!(0.5);
            }
            let reroll = kind == LegacyNoteKind::Script;
            if reroll {
                case.nodes["0"]["NoteScriptTransform"]["source"] = json!("out.vel = rand(0, 1)");
            }
            let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
            let stop = SongTick::new(11000);
            let first = compile_passes(&snapshot, stop, TransportPass::new(0));
            let later = compile_passes(&snapshot, stop, TransportPass::new(3));
            assert!(identities(&first).is_disjoint(&identities(&later)));
            assert_eq!(
                local_events(&first, PlacementPass::new(0))
                    != local_events(&later, PlacementPass::new(0)),
                reroll,
                "{kind:?}/{scope:?} transport draw policy"
            );
            for (transport, actual) in [
                (TransportPass::new(0), &first),
                (TransportPass::new(3), &later),
            ] {
                assert_capture_context(&snapshot, actual, transport);
                assert_eq!(
                    local_events(actual, PlacementPass::new(0))
                        != local_events(actual, PlacementPass::new(1)),
                    reroll,
                    "{kind:?}/{scope:?} placement draw policy"
                );
                assert_ne!(local_events(actual, PlacementPass::new(0)), legacy(&case));
                let mut all = Vec::new();
                for pass in [0, 1, 2] {
                    let pass = PlacementPass::new(pass);
                    let events = local_events(actual, pass);
                    assert!(!events.is_empty());
                    if kind == LegacyNoteKind::Humanize {
                        assert_eq!(
                            events.len(),
                            if pass == PlacementPass::new(2) {
                                16
                            } else {
                                32
                            }
                        );
                        assert!(events.iter().all(|e| {
                            (0.25..=0.75).contains(&e.velocity.as_unit().as_normalized().as_f32())
                        }));
                    } else if kind == LegacyNoteKind::ProbabilityGate {
                        assert!(
                            events.len()
                                < if pass == PlacementPass::new(2) {
                                    16
                                } else {
                                    32
                                }
                        );
                        assert!(
                            events
                                .iter()
                                .all(|e| e.velocity.as_unit().as_normalized().as_f32() == 0.5)
                        );
                    }
                    if reroll {
                        assert!(events.iter().all(|e| {
                            (0.0..=1.0).contains(&e.velocity.as_unit().as_normalized().as_f32())
                        }));
                    }
                    all.extend(absolute(&events, pass));
                }
                compare_audio(&snapshot, actual, &all, stop);
            }
            assert_eq!(
                render(&first, 240000),
                render(
                    &compile_passes(&snapshot, stop, TransportPass::new(0)),
                    240000
                )
            );
        }
    }
}
#[test]
fn saved_repeat_stop_cuts_audible_tail_and_invalid_requests_refuse_atomically() {
    let mut case = repeated(recipe(LegacyNoteKind::Delay, Scope::Pattern));
    case.nodes["0"]["NoteDelay"]["repeats"] = json!(1);
    case.notes = json!([{"id":0,"start":1880,"duration":800,"pitch":69,"velocity":0.5}]);
    let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
    let before = snapshot.document().candidate();
    let stop = SongTick::new(9650);
    let actual = compile_passes(&snapshot, stop, TransportPass::new(0));
    assert_capture_context(&snapshot, &actual, TransportPass::new(0));
    let requests = pass_requests(&snapshot, stop, TransportPass::new(0));
    let tail = intervals(&actual)
        .into_iter()
        .find(|n| n.occurrence().placement_pass() == PlacementPass::new(2))
        .unwrap();
    assert_eq!(tail.start().as_local_tick().get(), 1880);
    assert_eq!(tail.end().as_local_tick().get(), 1957); // 9650 - (13 + 2*3840).
    assert_eq!(tail.release(), NoteIntervalRelease::ReleaseBoundary);
    assert_eq!(
        tail.shaped_intent().duration().as_optional_span(),
        Some(TickSpan::new(800))
    );
    let first = intervals(&actual)
        .into_iter()
        .find(|n| n.occurrence().placement_pass() == PlacementPass::new(0))
        .unwrap();
    assert_eq!(first.end().as_local_tick().get(), 2680);
    assert_eq!(first.release(), NoteIntervalRelease::Natural);
    let old = legacy(&case);
    let mut all = Vec::new();
    for pass in [0, 1, 2] {
        let pass = PlacementPass::new(pass);
        all.extend(absolute(
            &old.iter()
                .filter(|e| {
                    e.start
                        < ClipTick::new(if pass == PlacementPass::new(2) {
                            1920
                        } else {
                            3840
                        })
                })
                .cloned()
                .collect::<Vec<_>>(),
            pass,
        ));
    }
    compare_audio(&snapshot, &actual, &all, stop);
    assert!(
        render(&actual, 240000)
            != render(
                &compile_passes(&snapshot, SongTick::new(11000), TransportPass::new(0)),
                240000
            ),
        "an audible tail must expose a missing stop"
    );
    let request = requests[2];
    let early = PlacementSourceRequest::new(
        request.placement(),
        request.placement_pass(),
        request.transport_pass(),
        SongTick::new(9612),
    );
    assert!(matches!(
        owned_patch::compile(
            &snapshot,
            &[early],
            profile(),
            limits(),
            MixPolicy::FloatHeadroom
        ),
        Err(owned_patch::Fault::Source { .. })
    ));
    let absent = PlacementSourceRequest::new(
        request.placement(),
        PlacementPass::new(3),
        request.transport_pass(),
        SongTick::new(20000),
    );
    assert!(matches!(
        owned_patch::compile(
            &snapshot,
            &[absent],
            profile(),
            limits(),
            MixPolicy::FloatHeadroom
        ),
        Err(owned_patch::Fault::Source { .. })
    ));
    assert_eq!(snapshot.document().data(), &before);
    assert_eq!(
        render(&actual, 256),
        render(&compile_passes(&snapshot, stop, TransportPass::new(0)), 256)
    );
}
