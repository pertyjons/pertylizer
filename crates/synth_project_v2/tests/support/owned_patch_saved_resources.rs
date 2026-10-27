//! Actual saved timing goldens versus V1 bounds; native capacity refuses without dropping.
use super::super::converted_sampler_graph::try_captured_source_with_recipe;
use super::*;
use std::collections::BTreeSet;
use synth_engine_v2::admit::AdmissionError;
use synth_engine_v2::schedule::exact::{ExactCompiledStreamError, notes::ExactNoteBuildError};
use synth_project_v2::{
    authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::{
            LegacyNoteCount, note_pool::LegacyNotePoolJoinError,
        },
        saved_legacy_project::LegacyProjectSourceError,
    },
    note_grid::NoteGridAnalysisError,
    note_intervals::NoteIntervalDisposition,
    note_transforms::{NoteTransformError, ScriptedNoteTransformError},
};
fn single(kind: LegacyNoteKind) -> Recipe {
    let mut case = recipe(kind, Scope::Pattern);
    case.notes = json!([{"id":0,"start":0,"duration":30,"pitch":69,"velocity":0.5}]);
    case
}
fn events(onsets: &[u64], velocities: &[f32]) -> Vec<Event> {
    assert_eq!(onsets.len(), velocities.len());
    onsets
        .iter()
        .zip(velocities)
        .map(|(tick, velocity)| Event {
            start: ClipTick::new(*tick),
            duration: Some(TickSpan::new(30)),
            pitch: MidiNote::new(69),
            velocity: NoteVelocity::new(
                synth_project_v2::sampling::UnitValue::try_from(*velocity).unwrap(),
            ),
        })
        .collect()
}
fn compile_resource(
    snapshot: &ProjectSnapshot,
) -> Result<owned_patch::NativeProgram, owned_patch::Fault> {
    let stop = SongTick::new(
        snapshot.document().data().patterns[0]
            .length
            .as_u64()
            .checked_add(960)
            .unwrap(),
    );
    let requests = requests(snapshot)
        .into_iter()
        .map(|r| {
            PlacementSourceRequest::new(r.placement(), r.placement_pass(), r.transport_pass(), stop)
        })
        .collect::<Vec<_>>();
    owned_patch::compile(
        snapshot,
        &requests,
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
}
fn frames(snapshot: &ProjectSnapshot) -> usize {
    // Whole local pass, relevant PCM/release tail and the renderer's priming quantum.
    usize::try_from(
        snapshot.document().data().patterns[0]
            .length
            .as_u64()
            .checked_add(960)
            .unwrap()
            .checked_mul(44100)
            .unwrap()
            .div_ceil(1920),
    )
    .unwrap()
        + usize::try_from(QUANTUM_FRAMES).unwrap()
}
fn policy(program: &owned_patch::NativeProgram) {
    assert!(
        program
            .dispositions()
            .contains(&owned_patch::Disposition::UnqualifiedWholePerformance)
    );
    assert_eq!(
        program
            .dispositions()
            .iter()
            .filter(|d| **d == owned_patch::Disposition::NativeConfiguredNoteResources)
            .count(),
        1
    );
}
fn timing(case: Recipe, native: Vec<Event>, old: Vec<Event>) {
    for scope in [Scope::Pattern, Scope::Note] {
        let mut scoped = case.clone();
        scoped.scope = scope;
        // Actual V1 single-note timing is dry-only; its shortened ratchet dry is30 ticks.
        let expected_v1 = if scope == Scope::Note {
            events(&[0], &[0.5])
        } else {
            old.clone()
        };
        timing_context(scoped, native.clone(), expected_v1);
    }
}
fn timing_context(case: Recipe, native: Vec<Event>, old: Vec<Event>) {
    let observed = legacy_window(
        &case,
        false,
        PatternTick(u32::try_from(case.pattern_length.as_u64()).unwrap()),
    );
    assert_eq!(observed, old, "real V1 resource observation");
    assert_ne!(native, old, "a resource contrast must not claim V1 parity");
    let capture = captured_source_with_recipe(CapturedSource::Project, Some(&case));
    let before = capture.document().candidate();
    let actual = compile_resource(&capture).unwrap();
    policy(&actual);
    assert_eq!(admitted(&actual), native, "explicit native timing golden");
    let intervals = saved_passes::intervals(&actual);
    let identities = intervals
        .iter()
        .map(|n| n.occurrence().clone())
        .collect::<BTreeSet<_>>();
    assert_eq!(identities.len(), native.len());
    let count = frames(&capture);
    let audio = render(&actual, count);
    let reference = reference(&capture, &native);
    let expected = render(&compile_resource(&reference).unwrap(), count);
    assert!(
        audio == expected,
        "native golden audio differs at {:?}",
        audio.iter().zip(&expected).position(|(a, b)| a != b)
    );
    let old_reference = super::reference(&capture, &old);
    assert!(
        audio != render(&compile_resource(&old_reference).unwrap(), count),
        "V1 truncation must be audibly distinct"
    );
    let context = &actual.contexts()[0];
    let source_count = context.source().source_intent().raw().len()
        + context.source().source_intent().ornamented().len();
    let material_count = source_count
        + context.source().stream_rejections().len()
        + context.source().diagnostics().len()
        + native.len();
    let requests = actual
        .contexts()
        .iter()
        .map(|c| c.request())
        .collect::<Vec<_>>();
    for kind in 0..4 {
        let mut exact = limits();
        match kind {
            0 => exact.source.sources = NoteSourceCount::new(source_count),
            1 => exact.source.material = NoteMaterialCount::new(material_count),
            2 => exact.source.work = context.source().work(),
            3 => {
                exact.notes.events = ExactNoteEventCount::new(native.len().checked_mul(2).unwrap())
            }
            _ => unreachable!(),
        }
        owned_patch::compile(
            &capture,
            &requests,
            profile(),
            exact,
            MixPolicy::FloatHeadroom,
        )
        .unwrap();
        let mut short = exact;
        match kind {
            0 => short.source.sources = NoteSourceCount::new(source_count.checked_sub(1).unwrap()),
            1 => {
                short.source.material =
                    NoteMaterialCount::new(material_count.checked_sub(1).unwrap())
            }
            2 => {
                short.source.work =
                    NoteTransformWork::new(context.source().work().get().checked_sub(1).unwrap())
            }
            3 => {
                short.notes.events = ExactNoteEventCount::new(
                    native.len().checked_mul(2).unwrap().checked_sub(1).unwrap(),
                )
            }
            _ => unreachable!(),
        }
        let failure = owned_patch::compile(
            &capture,
            &requests,
            profile(),
            short,
            MixPolicy::FloatHeadroom,
        )
        .unwrap_err();
        match kind {
            0 => assert!(matches!(
                failure,
                owned_patch::Fault::Source { .. } | owned_patch::Fault::Sources { .. }
            )),
            1 => assert!(matches!(failure, owned_patch::Fault::Material { .. })),
            2 => assert!(matches!(
                failure,
                owned_patch::Fault::Source { .. } | owned_patch::Fault::Work { .. }
            )),
            3 => assert!(matches!(
                failure,
                owned_patch::Fault::Notes(ExactNoteBuildError::Events { .. })
            )),
            _ => unreachable!(),
        }
        assert_eq!(capture.document().data(), &before);
    }
}
#[test]
fn saved_delay_products_and_gain_cutoffs_have_explicit_native_goldens() {
    let mut product = single(LegacyNoteKind::Delay);
    product.pattern_length = TickSpan::new(16000);
    product.nodes["0"]["NoteDelay"] = json!({"delay_ticks":7680,"repeats":2,"feedback":1.0});
    timing(
        product,
        events(&[0, 7680, 15360], &[0.5, 0.5, 0.5]),
        events(&[0, 7680], &[0.5, 0.5]),
    );
    let mut gain = single(LegacyNoteKind::Delay);
    gain.nodes["0"]["NoteDelay"] = json!({"delay_ticks":120,"repeats":8,"feedback":0.5});
    timing(
        gain,
        events(
            &[0, 120, 240, 360, 480, 600, 720, 840, 960],
            &[
                0.5,
                0.25,
                0.125,
                0.0625,
                0.03125,
                0.015625,
                0.0078125,
                0.00390625,
                0.001953125,
            ],
        ),
        events(
            &[0, 120, 240, 360, 480, 600, 720],
            &[0.5, 0.25, 0.125, 0.0625, 0.03125, 0.015625, 0.0078125],
        ),
    );
    let mut ratchet = single(LegacyNoteKind::Ratchet);
    ratchet.notes[0]["duration"] = json!(480);
    ratchet.nodes["0"]["Ratchet"] = json!({"sub_ticks":30,"count":16,"decay":0.5});
    timing(
        ratchet,
        events(
            &[
                0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330, 360, 390, 420, 450,
            ],
            &[
                0.5,
                0.25,
                0.125,
                0.0625,
                0.03125,
                0.015625,
                0.0078125,
                0.00390625,
                0.001953125,
                0.0009765625,
                0.00048828125,
                1.0 / 4096.0,
                1.0 / 8192.0,
                1.0 / 16384.0,
                1.0 / 32768.0,
                1.0 / 65536.0,
            ],
        ),
        events(
            &[0, 30, 60, 90, 120, 150, 180],
            &[0.5, 0.25, 0.125, 0.0625, 0.03125, 0.015625, 0.0078125],
        ),
    );
}
#[test]
fn saved_three_stage_delay_retains_the_third_nested_contribution() {
    let mut case = single(LegacyNoteKind::Delay);
    let delay = json!({"NoteDelay":{"delay_ticks":120,"repeats":1,"feedback":1.0}});
    case.nodes = json!({"0":delay,"1":delay,"2":delay});
    case.connections =
        json!([{"from":0,"to":1,"port":"NoteStream"},{"from":1,"to":2,"port":"NoteStream"}]);
    timing(
        case,
        events(&[0, 120, 120, 120, 240, 240, 240, 360], &[0.5; 8]),
        events(&[0, 120, 120, 120, 240, 240, 240], &[0.5; 7]),
    );
}
#[test]
fn saved_tick_overflow_counts_v1_drop_but_native_source_survives_until_atomic_admission() {
    for scope in [Scope::Pattern, Scope::Note] {
        for count in [96, 97, 128, 129] {
            let mut case = single(LegacyNoteKind::Script);
            case.scope = scope;
            case.notes = Value::Array(
                (0..count)
                    .map(|id| json!({"id":id,"start":0,"duration":60,"pitch":69,"velocity":0.5}))
                    .collect(),
            );
            case.voices = 128.try_into().unwrap();
            case.notes_capacity = LegacyNoteCount::new(256);
            let (old, dropped) = observe_legacy_window(&case, false, PatternTick(3840));
            assert_eq!(old.len(), usize::try_from(count.min(128)).unwrap());
            assert_eq!(dropped, if count == 129 { 1 } else { 0 });
            let capture = captured_source_with_recipe(CapturedSource::Project, Some(&case));
            let before = capture.document().candidate();
            let request = PlacementSourceRequest::new(
                capture.document().data().placements[0].id(),
                PlacementPass::new(0),
                TransportPass::new(0),
                SongTick::new(4800),
            );
            let source = capture
                .prepare_placement_source(request, limits().source, limits().clock)
                .unwrap();
            assert_eq!(
                source
                    .intervals()
                    .dispositions()
                    .iter()
                    .filter(|d| matches!(d, NoteIntervalDisposition::Interval(_)))
                    .count(),
                usize::try_from(count).unwrap()
            );
            if count == 96 {
                let actual = compile_resource(&capture).unwrap();
                policy(&actual);
                assert_eq!(admitted(&actual), old);
                let flat = reference(&capture, &old);
                assert!(
                    render(&actual, frames(&capture))
                        == render(&compile_resource(&flat).unwrap(), frames(&capture))
                );
            } else {
                let failure = compile_resource(&capture).unwrap_err();
                let owned_patch::Fault::Notes(ExactNoteBuildError::Admission(failure)) = failure
                else {
                    panic!("expected exact share refusal: {failure:?}")
                };
                let ExactCompiledStreamError::Window(AdmissionError::WindowOverShare {
                    requested,
                    share,
                    ..
                }) = failure.cause()
                else {
                    panic!("expected exact density diagnostic: {failure:?}")
                };
                assert_eq!(requested.get(), count);
                assert_eq!(share.get(), 96);
                assert_eq!(
                    failure.event_inputs().len(),
                    usize::try_from(count).unwrap().checked_mul(2).unwrap()
                );
            }
            assert_eq!(capture.document().data(), &before);
        }
    }
}
#[test]
fn saved_stream_onset_history_is_observed_in_v1_and_refused_before_native_publication() {
    for scope in [Scope::Pattern, Scope::Note] {
        for delay in [900, 960, 961, 1000] {
            let mut case = single(LegacyNoteKind::Envelope);
            case.scope = scope;
            case.nodes = json!({"0":{"NoteDelay":{"delay_ticks":delay,"repeats":1,"feedback":1.0}},"1":{"NoteEnvelope":{"attack":0,"decay":2000000000,"peak":1.0,"trigger":"StreamOnset"}},"2":{"ProbabilityGate":{"probability":1.0,"seed":17}}});
            case.connections = json!([{"from":0,"to":2,"port":"NoteStream"},{"from":1,"to":2,"port":"Value","to_input":0}]);
            let old = legacy_window(&case, false, PatternTick(1600));
            assert_eq!(
                old,
                if scope == Scope::Pattern && delay <= 960 {
                    events(&[0, delay], &[0.5, 0.5])
                } else {
                    events(&[0], &[0.5])
                }
            );
            let failure =
                try_captured_source_with_recipe(CapturedSource::Project, Some(&case)).unwrap_err();
            let Some(LegacyProjectSourceError::Import(LegacyNotePoolJoinError::Preparation(
                ScriptedNoteTransformError::Transform(NoteTransformError::Analysis(
                    NoteGridAnalysisError::Cycle,
                )),
            ))) = failure.downcast_ref::<LegacyProjectSourceError>()
            else {
                panic!("expected native terminal feedback cycle: {failure:?}")
            };
        }
        let mut inert = single(LegacyNoteKind::Script);
        inert.scope = scope;
        inert.nodes["9"] = json!({"NoteEnvelope":{"attack":0,"decay":2000000000,"peak":1.0,"trigger":"StreamOnset"}});
        let capture = captured_source_with_recipe(CapturedSource::Project, Some(&inert));
        let actual = compile_resource(&capture).unwrap();
        policy(&actual);
        let expected = legacy(&inert);
        assert_eq!(admitted(&actual), expected);
        let flat = reference(&capture, &expected);
        assert!(
            render(&actual, frames(&capture))
                == render(&compile_resource(&flat).unwrap(), frames(&capture))
        );
    }
}

#[test]
fn saved_maximum_delay_fields_expand_every_configured_repeat() {
    let mut case = single(LegacyNoteKind::Delay);
    case.pattern_length = TickSpan::new(123000);
    case.nodes["0"]["NoteDelay"] = json!({"delay_ticks":7680,"repeats":16,"feedback":1.0});
    timing(
        case,
        events(
            &[
                0, 7680, 15360, 23040, 30720, 38400, 46080, 53760, 61440, 69120, 76800, 84480,
                92160, 99840, 107520, 115200, 122880,
            ],
            &[0.5; 17],
        ),
        events(&[0, 7680], &[0.5, 0.5]),
    );
}
