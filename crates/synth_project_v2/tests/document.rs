#[path = "support/denormal.rs"]
mod denormal;
#[path = "support/native_configurations.rs"]
mod native_configurations;
#[path = "support/script_binding_targets.rs"]
mod script_binding_targets;
use serde_json::{Value, json};
use synth_core_v2::{
    Cents, DeviceSampleRate, Gain, Hertz, MidiChannel, MidiNote, Seconds, Semitones,
};
use synth_project_v2::choices::{AntiAliasMode, FmMode, PlayDirection, SamplerPlayMode, Waveform};
use synth_project_v2::{
    assets::{
        CanonicalAsset, CanonicalAssets, PcmShape, SourceChannelCount, SourceFrameCount,
        SourceSampleRate,
    },
    authoring::{AllocationAuthority, AllocationBatch},
    automation::{
        AbsoluteTarget, AutomationCurve, AutomationPoint, CurveStrength, ProjectAutomationLane,
        SongTick, TargetOwner, TrackAutomationLane, TrackLaneTarget,
    },
    document::*,
    editor::*,
    graph::*,
    identity::*,
    identity_table::{EntityIdentity, EntityOwner, IdentityTableError},
    note_clock::*,
    note_placement_clock::*,
    notes::*,
    patterns::*,
    sampling::*,
    transport::*,
    tuning::*,
    values::*,
};

fn clock_fixture(default: f64, changes: &[(u64, f64, TempoShape)]) -> ProjectDocument {
    let (document, assets, _) = occurrence_fixture();
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(default).unwrap();
    candidate.transport.tempo_changes = changes
        .iter()
        .map(|&(tick, bpm, shape)| TempoChange {
            at: SongTick::new(tick),
            bpm: TempoBpm::try_from(bpm).unwrap(),
            shape,
        })
        .collect();
    candidate.validate(&assets).unwrap()
}
fn clock_point(tick: i128) -> ProjectClockPoint {
    ProjectClockPoint::at_tick(SignedSongTick::new(tick)).unwrap()
}
fn project_clock(document: &ProjectDocument) -> PreparedProjectNoteClock {
    document
        .prepare_project_note_clock(NoteClockSegmentCount::new(32))
        .unwrap()
}

#[test]
fn project_clock_constant_tempo_and_signed_half_ticks() {
    let clock = project_clock(&clock_fixture(120.0, &[]));
    assert_eq!(clock.segment_count().get(), 1);
    for (tick, seconds) in [(0, 0.0), (960, 0.5), (-960, -0.5)] {
        assert_eq!(
            clock.seconds_at(clock_point(tick)).unwrap().as_f64(),
            seconds
        );
    }
    for (point, seconds) in [
        (
            ProjectClockPoint::after_half(SignedSongTick::new(0)).unwrap(),
            1.0 / 3840.0,
        ),
        (
            ProjectClockPoint::before_half(SignedSongTick::new(0)).unwrap(),
            -1.0 / 3840.0,
        ),
    ] {
        assert_eq!(clock.seconds_at(point).unwrap().as_f64(), seconds);
        assert_eq!(clock.tempo_at(point).unwrap().as_f64(), 120.0);
    }
}

#[test]
fn project_clock_zero_override_preserves_baseline_before_zero() {
    let clock = project_clock(&clock_fixture(
        120.0,
        &[(0, 60.0, TempoShape::Step), (960, 240.0, TempoShape::Step)],
    ));
    assert_eq!(clock.segment_count().get(), 2);
    for (tick, seconds) in [(-480, -0.25), (480, 0.5), (1440, 1.125)] {
        assert_eq!(
            clock.seconds_at(clock_point(tick)).unwrap().as_f64(),
            seconds
        );
    }
    assert_eq!(clock.tempo_at(clock_point(0)).unwrap().as_f64(), 60.0);
    assert_eq!(
        clock
            .tempo_at(ProjectClockPoint::before_half(SignedSongTick::new(0)).unwrap())
            .unwrap()
            .as_f64(),
        120.0
    );
    let delayed = project_clock(&clock_fixture(120.0, &[(960, 60.0, TempoShape::Step)]));
    assert_eq!(delayed.seconds_at(clock_point(960)).unwrap().as_f64(), 0.5);
    assert_eq!(delayed.seconds_at(clock_point(1440)).unwrap().as_f64(), 1.0);
}

#[test]
fn project_clock_integrates_period_ramps_and_holds_trailing_ramps() {
    let clock = project_clock(&clock_fixture(
        120.0,
        &[
            (0, 120.0, TempoShape::LinearPeriod),
            (1920, 60.0, TempoShape::Step),
        ],
    ));
    for (tick, seconds) in [(960, 0.625), (1920, 1.5), (2400, 2.0)] {
        assert_eq!(
            clock.seconds_at(clock_point(tick)).unwrap().as_f64(),
            seconds
        );
    }
    assert_eq!(clock.tempo_at(clock_point(960)).unwrap().as_f64(), 80.0);
    let trailing = project_clock(&clock_fixture(
        120.0,
        &[(960, 60.0, TempoShape::LinearPeriod)],
    ));
    assert_eq!(
        trailing.seconds_at(clock_point(1920)).unwrap().as_f64(),
        1.5
    );
}

#[test]
fn project_clock_flat_ramps_match_steps_at_integer_and_half_ticks() {
    let ramp = project_clock(&clock_fixture(
        137.0,
        &[
            (0, 137.0, TempoShape::LinearPeriod),
            (8107, 137.0, TempoShape::Step),
        ],
    ));
    let step = project_clock(&clock_fixture(
        137.0,
        &[
            (0, 137.0, TempoShape::Step),
            (8107, 137.0, TempoShape::Step),
        ],
    ));
    for tick in (-10..10_000).step_by(37) {
        for point in [
            clock_point(tick),
            ProjectClockPoint::after_half(SignedSongTick::new(tick)).unwrap(),
        ] {
            assert_eq!(
                ramp.seconds_at(point).unwrap().as_f64().to_bits(),
                step.seconds_at(point).unwrap().as_f64().to_bits()
            );
        }
    }
}

#[test]
fn project_clock_points_refuse_inexact_coordinates_without_wrapping() {
    let bound = 1_i128 << 52;
    assert_eq!(clock_point(bound).as_ticks_f64(), 4_503_599_627_370_496.0);
    assert_eq!(clock_point(-bound).as_ticks_f64(), -4_503_599_627_370_496.0);
    for tick in [bound + 1, -bound - 1, i128::MIN, i128::MAX] {
        assert!(matches!(
            ProjectClockPoint::at_tick(SignedSongTick::new(tick)),
            Err(NoteClockError::Position { .. })
        ));
    }
    assert!(ProjectClockPoint::after_half(SignedSongTick::new(bound)).is_err());
    assert!(ProjectClockPoint::before_half(SignedSongTick::new(-bound)).is_err());
    assert_eq!(
        ProjectClockPoint::before_half(SignedSongTick::new(bound))
            .unwrap()
            .as_ticks_f64(),
        4_503_599_627_370_495.5
    );
}

#[test]
fn project_clock_refusals_preserve_authored_data() {
    let document = clock_fixture(
        120.0,
        &[
            (960, 90.0, TempoShape::Step),
            (1920, 60.0, TempoShape::Step),
        ],
    );
    let before = serde_json::to_value(document.candidate()).unwrap();
    assert_eq!(
        document.prepare_project_note_clock(NoteClockSegmentCount::new(2)),
        Err(NoteClockError::Capacity {
            required: NoteClockSegmentCount::new(3),
            capacity: NoteClockSegmentCount::new(2),
        })
    );
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
    let outside = clock_fixture(120.0, &[((1_u64 << 52) + 1, 90.0, TempoShape::Step)]);
    assert!(matches!(
        outside.prepare_project_note_clock(NoteClockSegmentCount::new(2)),
        Err(NoteClockError::Position { .. })
    ));
    let slow = project_clock(&clock_fixture(3.34e-307, &[]));
    assert!(matches!(
        slow.seconds_at(clock_point(1_i128 << 52)),
        Err(NoteClockError::Time { .. })
    ));
}

#[test]
fn project_clock_detects_collapsed_and_reversed_intervals() {
    let clock = project_clock(&clock_fixture(3.34e-307, &[(960, 1e100, TempoShape::Step)]));
    let start = clock_point(960);
    let end = clock_point(961);
    assert_eq!(
        clock.interval_seconds(start, end),
        Err(NoteClockError::Collapsed { start, end })
    );
    assert_eq!(
        clock.interval_seconds(end, start),
        Err(NoteClockError::Reversed {
            start: end,
            end: start
        })
    );
    assert_eq!(clock.interval_seconds(start, start).unwrap().as_f64(), 0.0);
}

#[test]
fn project_clock_conforms_to_sound_core_at_three_sample_rates() {
    use synth_engine_v2::{
        quantities::SampleRate,
        tempo::{Bpm, MusicalTick, TempoChange as EngineChange, TempoMap},
    };
    let cases: &[&[(u64, f64, TempoShape)]] = &[
        &[],
        &[(0, 79.0, TempoShape::Step)],
        &[
            (321, 71.3, TempoShape::LinearPeriod),
            (2987, 223.9, TempoShape::Step),
            (4001, 117.1, TempoShape::LinearPeriod),
            (7593, 63.7, TempoShape::LinearPeriod),
        ],
        &[
            (0, 137.0, TempoShape::LinearPeriod),
            (8107, 137.0, TempoShape::Step),
        ],
    ];
    for changes in cases {
        let document = clock_fixture(137.0, changes);
        let clock = project_clock(&document);
        let engine_changes: Vec<_> = changes
            .iter()
            .map(|&(tick, bpm, shape)| {
                let at = MusicalTick::new(tick);
                let bpm = Bpm::new(bpm).unwrap();
                match shape {
                    TempoShape::Step => EngineChange::step(at, bpm),
                    TempoShape::LinearPeriod => EngineChange::ramp(at, bpm),
                }
            })
            .collect();
        for rate in [44_100.0_f32, 48_000.0, 96_000.0] {
            let engine = TempoMap::new(
                Bpm::new(137.0).unwrap(),
                &engine_changes,
                SampleRate::new(rate).unwrap(),
            )
            .unwrap();
            let ticks = (0..10_000_u64)
                .step_by(37)
                .chain(changes.iter().map(|c| c.0));
            for tick in ticks {
                let point = clock_point(i128::from(tick));
                let frames = (clock.seconds_at(point).unwrap().as_f64() * f64::from(rate)).round();
                let expected =
                    u32::try_from(engine.position_of(MusicalTick::new(tick)).unwrap().as_u64())
                        .unwrap();
                assert_eq!(
                    frames,
                    f64::from(expected),
                    "tick={tick} rate={rate} changes={changes:?}"
                );
                assert_eq!(
                    clock.tempo_at(point).unwrap().as_f64().to_bits(),
                    engine.tempo_at(MusicalTick::new(tick)).as_f64().to_bits()
                );
            }
        }
    }
}

fn placement_clock_fixture(
    mode: synth_project_v2::timeline::LoopMode,
    length: Option<u64>,
    start: u64,
) -> (ProjectDocument, CanonicalAssets, PlacementId) {
    use synth_project_v2::timeline::Placement;
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    let Some(Placement::Pattern(placed)) = candidate
        .placements
        .iter_mut()
        .find(|p| p.id() == placement)
    else {
        panic!("musical placement");
    };
    placed.start = SongTick::new(start);
    placed.loop_mode = mode;
    placed.length_override = length.map(TickSpan::new);
    let pattern = placed.pattern;
    candidate
        .patterns
        .iter_mut()
        .find(|p| p.id == pattern)
        .unwrap()
        .length = 960.try_into().unwrap();
    candidate.transport.default_tempo = TempoBpm::try_from(120.0).unwrap();
    candidate.transport.tempo_changes.clear();
    (candidate.validate(&assets).unwrap(), assets, placement)
}

#[test]
fn placement_clock_repeat_uses_source_period_and_shortens_last_pass() {
    use synth_project_v2::{
        occurrence::{LocalNoteTick, PlacementPass},
        timeline::LoopMode,
    };
    let (document, _, placement) = placement_clock_fixture(LoopMode::Repeat, Some(2500), 1920);
    for (pass, origin, end) in [(0, 1920, 960), (1, 2880, 960), (2, 3840, 580)] {
        let binding = document
            .placement_clock_binding(placement, PlacementPass::new(pass))
            .unwrap();
        assert_eq!(binding.placement(), placement);
        assert_eq!(binding.pass().get(), pass);
        assert_eq!(binding.origin().as_i128(), origin);
        assert_eq!(binding.local_end(), LocalNoteTick::new(end));
        assert_eq!(
            binding.song_tick(LocalNoteTick::new(10)).unwrap().as_i128(),
            origin + 10
        );
    }
    assert_eq!(
        document.placement_clock_binding(placement, PlacementPass::new(3)),
        Err(PlacementNoteClockError::Unoccupied {
            placement,
            pass: PlacementPass::new(3)
        })
    );
}

#[test]
fn placement_clock_clip_extension_never_creates_another_source_pass() {
    use synth_project_v2::{occurrence::PlacementPass, timeline::LoopMode};
    let (document, _, placement) = placement_clock_fixture(LoopMode::Clip, Some(2500), 1920);
    let first = document
        .placement_clock_binding(placement, PlacementPass::new(0))
        .unwrap();
    assert_eq!(first.local_end().get(), 960);
    assert_eq!(
        document.placement_clock_binding(placement, PlacementPass::new(1)),
        Err(PlacementNoteClockError::Unoccupied {
            placement,
            pass: PlacementPass::new(1)
        })
    );
    let (short, _, placement) = placement_clock_fixture(LoopMode::Clip, Some(15), 1920);
    assert_eq!(
        short
            .placement_clock_binding(placement, PlacementPass::new(0))
            .unwrap()
            .local_end()
            .get(),
        15
    );
}

#[test]
fn placement_clock_zero_override_is_empty_and_absence_is_one_period() {
    use synth_project_v2::{occurrence::PlacementPass, timeline::LoopMode};
    for mode in [LoopMode::Clip, LoopMode::Repeat] {
        let (empty, _, placement) = placement_clock_fixture(mode, Some(0), 0);
        let pass = PlacementPass::new(0);
        // Occupancy refusal precedes even an undersized tempo-map capacity.
        assert_eq!(
            empty.prepare_placement_note_clock(placement, pass, NoteClockSegmentCount::new(0)),
            Err(PlacementNoteClockError::Unoccupied { placement, pass })
        );
        let (default, _, placement) = placement_clock_fixture(mode, None, 0);
        assert_eq!(
            default
                .placement_clock_binding(placement, pass)
                .unwrap()
                .local_end()
                .get(),
            960
        );
        assert!(matches!(
            default.placement_clock_binding(placement, PlacementPass::new(1)),
            Err(PlacementNoteClockError::Unoccupied { .. })
        ));
    }
}

#[test]
fn placement_clock_full_width_pass_product_never_aliases_an_occupied_pass() {
    use synth_project_v2::{occurrence::PlacementPass, timeline::LoopMode};
    let (document, assets, placement) = placement_clock_fixture(LoopMode::Repeat, Some(1), 0);
    let mut candidate = document.candidate();
    for pattern in &mut candidate.patterns {
        pattern.length = u64::MAX.try_into().unwrap();
    }
    let document = candidate.validate(&assets).unwrap();
    let before = serde_json::to_value(document.candidate()).unwrap();
    let pass = PlacementPass::new(u64::MAX);
    assert_eq!(
        document.prepare_placement_note_clock(placement, pass, NoteClockSegmentCount::new(0)),
        Err(PlacementNoteClockError::Unoccupied { placement, pass })
    );
    assert_eq!(
        document
            .placement_clock_binding(placement, PlacementPass::new(0))
            .unwrap()
            .local_end()
            .get(),
        1
    );
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
}

#[test]
fn placement_clock_lead_ins_and_tails_read_their_actual_song_tempo() {
    use synth_project_v2::{
        occurrence::{LocalNoteTick, PlacementPass},
        timeline::LoopMode,
    };
    let (document, assets, placement) = placement_clock_fixture(LoopMode::Clip, None, 960);
    let mut candidate = document.candidate();
    candidate.transport.tempo_changes = vec![
        TempoChange {
            at: SongTick::new(960),
            bpm: 60.0.try_into().unwrap(),
            shape: TempoShape::Step,
        },
        TempoChange {
            at: SongTick::new(1920),
            bpm: 240.0.try_into().unwrap(),
            shape: TempoShape::Step,
        },
    ];
    let clock = candidate
        .validate(&assets)
        .unwrap()
        .prepare_placement_note_clock(
            placement,
            PlacementPass::new(0),
            NoteClockSegmentCount::new(3),
        )
        .unwrap();
    for (local, seconds, tempo) in [
        (-1920, -0.5, 120.0),
        (-960, 0.0, 120.0),
        (0, 0.5, 60.0),
        (1440, 1.625, 240.0),
    ] {
        assert_eq!(
            clock
                .seconds_at(LocalNoteTick::new(local))
                .unwrap()
                .as_f64(),
            seconds
        );
        assert_eq!(
            clock.tempo_at(LocalNoteTick::new(local)).unwrap().as_f64(),
            tempo
        );
    }
    assert_eq!(
        clock
            .interval_seconds(LocalNoteTick::new(0), LocalNoteTick::new(1440))
            .unwrap()
            .as_f64(),
        1.125
    );
    assert_eq!(
        clock
            .binding()
            .before_half(LocalNoteTick::new(0))
            .unwrap()
            .as_ticks_f64(),
        959.5
    );
    assert_eq!(
        clock
            .binding()
            .after_half(LocalNoteTick::new(-961))
            .unwrap()
            .as_ticks_f64(),
        -0.5
    );
}

#[test]
fn placement_clock_integrates_period_ramps_across_the_local_interval() {
    use synth_project_v2::{
        occurrence::{LocalNoteTick, PlacementPass},
        timeline::LoopMode,
    };
    let (document, assets, placement) = placement_clock_fixture(LoopMode::Clip, None, 480);
    let mut candidate = document.candidate();
    candidate.transport.tempo_changes = vec![
        TempoChange {
            at: SongTick::new(0),
            bpm: 120.0.try_into().unwrap(),
            shape: TempoShape::LinearPeriod,
        },
        TempoChange {
            at: SongTick::new(1920),
            bpm: 60.0.try_into().unwrap(),
            shape: TempoShape::Step,
        },
    ];
    let clock = candidate
        .validate(&assets)
        .unwrap()
        .prepare_placement_note_clock(
            placement,
            PlacementPass::new(0),
            NoteClockSegmentCount::new(2),
        )
        .unwrap();
    assert_eq!(
        clock.seconds_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        0.28125
    );
    assert_eq!(
        clock.seconds_at(LocalNoteTick::new(960)).unwrap().as_f64(),
        1.03125
    );
    assert_eq!(
        clock
            .interval_seconds(LocalNoteTick::new(0), LocalNoteTick::new(960))
            .unwrap()
            .as_f64(),
        0.75
    );
}

#[test]
fn placement_clock_snapshot_survives_document_tempo_and_position_edits() {
    use synth_project_v2::{
        occurrence::{LocalNoteTick, PlacementPass},
        timeline::{LoopMode, Placement},
    };
    let (document, assets, placement) = placement_clock_fixture(LoopMode::Repeat, Some(1920), 960);
    let pass = PlacementPass::new(1);
    let clock = document
        .prepare_placement_note_clock(placement, pass, NoteClockSegmentCount::new(1))
        .unwrap();
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = 60.0.try_into().unwrap();
    if let Some(Placement::Pattern(placed)) = candidate
        .placements
        .iter_mut()
        .find(|p| p.id() == placement)
    {
        placed.start = SongTick::new(0);
    }
    let changed = candidate
        .validate(&assets)
        .unwrap()
        .prepare_placement_note_clock(placement, pass, NoteClockSegmentCount::new(1))
        .unwrap();
    assert_eq!(
        clock.seconds_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        1.0
    );
    assert_eq!(
        changed.seconds_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        1.0
    );
    assert_eq!(clock.binding().origin().as_i128(), 1920);
    assert_eq!(changed.binding().origin().as_i128(), 960);
    assert_eq!(
        clock.tempo_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        120.0
    );
    assert_eq!(
        changed.tempo_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        60.0
    );
    assert_eq!(
        clock.seconds_at(LocalNoteTick::new(960)).unwrap().as_f64(),
        1.5
    );
    assert_eq!(
        changed
            .seconds_at(LocalNoteTick::new(960))
            .unwrap()
            .as_f64(),
        2.0
    );
}

#[test]
fn placement_clock_keeps_structural_and_exact_clock_domains_distinct() {
    use synth_project_v2::{
        occurrence::{LocalNoteTick, PlacementPass},
        timeline::LoopMode,
    };
    let (document, _, placement) = placement_clock_fixture(LoopMode::Clip, None, (1_u64 << 52) + 1);
    let pass = PlacementPass::new(0);
    let binding = document.placement_clock_binding(placement, pass).unwrap();
    assert_eq!(
        binding.song_tick(LocalNoteTick::new(0)).unwrap().as_i128(),
        (1_i128 << 52) + 1
    );
    assert!(matches!(
        document.prepare_placement_note_clock(placement, pass, NoteClockSegmentCount::new(0)),
        Err(PlacementNoteClockError::Clock(
            NoteClockError::Position { .. }
        ))
    ));
    assert_eq!(
        binding.song_tick(LocalNoteTick::new(i128::MAX)),
        Err(PlacementNoteClockError::Point {
            local: LocalNoteTick::new(i128::MAX)
        })
    );
    assert!(matches!(
        binding.at_tick(LocalNoteTick::new(i128::MIN)),
        Err(PlacementNoteClockError::Clock(
            NoteClockError::Position { .. }
        ))
    ));
}

#[test]
fn placement_clock_refuses_missing_and_nonmusical_placements() {
    use synth_project_v2::{occurrence::PlacementPass, timeline::Placement};
    let (candidate, assets) = timeline_fixture();
    let automation = candidate
        .placements
        .iter()
        .find(|p| matches!(p, Placement::Automation(_)))
        .unwrap()
        .id();
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        document.prepare_placement_note_clock(
            automation,
            PlacementPass::new(0),
            NoteClockSegmentCount::new(0)
        ),
        Err(PlacementNoteClockError::Placement {
            placement: automation
        })
    );
    let (document, assets, placement) =
        placement_clock_fixture(synth_project_v2::timeline::LoopMode::Clip, None, 0);
    let mut candidate = document.candidate();
    candidate.placements.clear();
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        document.placement_clock_binding(placement, PlacementPass::new(0)),
        Err(PlacementNoteClockError::Placement { placement })
    );
}

#[test]
fn placement_clock_binds_shared_pattern_by_placement_identity() {
    use synth_project_v2::{
        occurrence::{LocalNoteTick, PlacementPass},
        timeline::{LoopMode, Placement},
    };
    let (document, assets, first) = placement_clock_fixture(LoopMode::Repeat, Some(1920), 0);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let second = mint(&mut batch);
    let Some(Placement::Pattern(mut placed)) = candidate.placements.first().cloned() else {
        panic!("musical placement");
    };
    placed.id = second;
    placed.start = SongTick::new(3840);
    candidate.placements.insert(0, Placement::Pattern(placed));
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let first = document
        .prepare_placement_note_clock(first, PlacementPass::new(1), NoteClockSegmentCount::new(1))
        .unwrap();
    let second = document
        .prepare_placement_note_clock(second, PlacementPass::new(1), NoteClockSegmentCount::new(1))
        .unwrap();
    assert_eq!(first.binding().origin().as_i128(), 960);
    assert_eq!(second.binding().origin().as_i128(), 4800);
    assert_eq!(
        first.seconds_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        0.5
    );
    assert_eq!(
        second.seconds_at(LocalNoteTick::new(0)).unwrap().as_f64(),
        2.5
    );
}

fn arp_config(mode: &str, rate: Value) -> synth_project_v2::note_grid::NoteGridConfig {
    serde_json::from_value(json!({"arpeggiator": {
        "mode":mode,"rate":rate,"octaves":1,"gate":1.0,"swing":0.0,
        "velocity":"as_played","latch":false,"legato":false,
        "continuous_phase":false,"custom":[0,7,12]
    }}))
    .unwrap()
}
fn arp_fixture(
    configs: Vec<synth_project_v2::note_grid::NoteGridConfig>,
) -> (ProjectDocument, CanonicalAssets, PlacementId) {
    let (document, assets, placement) = transform_fixture(configs);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut third = candidate.patterns[0].notes[0].clone();
    third.id = mint(&mut batch);
    candidate.patterns[0].note_order.push(third.id);
    candidate.patterns[0].notes.push(third);
    candidate.patterns[0].note_order = candidate.patterns[0].notes.iter().map(|n| n.id).collect();
    for (note, pitch) in candidate.patterns[0].notes.iter_mut().zip([64, 60, 67]) {
        note.start = ClipTick::new(0);
        note.duration = Some(TickSpan::new(10_000));
        note.pitch = MidiNote::new(pitch).unwrap();
        note.ornament = None;
        note.expression = None;
        note.glide = None;
        note.legato = false;
    }
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    candidate.transport.default_tempo = 120.0.try_into().unwrap();
    candidate.transport.tempo_changes.clear();
    (candidate.validate(&assets).unwrap(), assets, placement)
}
fn arpeggiate(
    document: &ProjectDocument,
    placement: PlacementId,
    start: i128,
    end: i128,
) -> Result<
    synth_project_v2::note_transforms::PreparedSeededNoteTransforms,
    synth_project_v2::note_transforms::ArpeggiatedNoteTransformError,
> {
    use synth_project_v2::{note_generation::GeneratorWindow, occurrence::*};
    document.prepare_arpeggiated_note_transforms(
        placement,
        PlacementPass::new(0),
        TransportPass::new(0),
        GeneratorWindow::new(LocalNoteTick::new(start), LocalNoteTick::new(end)).unwrap(),
        transform_limits(),
        NoteClockSegmentCount::new(32),
    )
}

fn requested_octave_config(
    mode: &str,
    rate: Value,
    raw: u8,
    velocity: synth_project_v2::note_grid::ArpVelocity,
) -> synth_project_v2::note_grid::NoteGridConfig {
    use synth_project_v2::note_grid::{ArpOctaveRequest, NoteGridConfig};
    let mut config = arp_config(mode, rate);
    let NoteGridConfig::Arpeggiator(ref mut arp) = config else {
        panic!()
    };
    arp.octaves = ArpOctaveRequest::new(raw);
    arp.velocity = velocity;
    config
}

#[test]
fn requested_octaves_execute_like_the_effective_native_count_in_all_modes() {
    use synth_project_v2::note_grid::ArpVelocity;
    for mode in [
        "up",
        "down",
        "up_down",
        "down_up",
        "as_played",
        "random",
        "chord",
        "custom",
    ] {
        let baselines: Vec<_> = (1..=4)
            .map(|raw| {
                let (document, _, placement) = arp_fixture(vec![requested_octave_config(
                    mode,
                    json!({"ticks":10}),
                    raw,
                    ArpVelocity::AsPlayed,
                )]);
                arpeggiate(&document, placement, 0, 240).unwrap()
            })
            .collect();
        for raw in u8::MIN..=u8::MAX {
            let (document, _, placement) = arp_fixture(vec![requested_octave_config(
                mode,
                json!({"ticks":10}),
                raw,
                ArpVelocity::AsPlayed,
            )]);
            let actual = arpeggiate(&document, placement, 0, 240).unwrap();
            let expected = &baselines[usize::from(raw.clamp(1, 4) - 1)];
            assert_eq!(actual, *expected, "mode={mode}, request={raw}");
        }
    }
}

#[test]
fn requested_octave_aliases_keep_physical_and_named_clock_articulation() {
    use synth_project_v2::note_grid::{ArpVelocity, NoteGridConfig};
    for mode in [
        "up",
        "down",
        "up_down",
        "down_up",
        "as_played",
        "random",
        "chord",
        "custom",
    ] {
        for velocity in [
            ArpVelocity::AsPlayed,
            ArpVelocity::RampUp,
            ArpVelocity::RampDown,
        ] {
            for (rate, end) in [
                (json!("thirty_second"), 2880),
                (json!({"milli_hertz":10000}), 3840),
            ] {
                for raw in [0_u8, 1, 2, 4, 5, 255] {
                    let mut config = requested_octave_config(mode, rate.clone(), raw, velocity);
                    let NoteGridConfig::Arpeggiator(ref mut arp) = config else {
                        panic!()
                    };
                    arp.gate = unit(0.7);
                    arp.swing = unit(0.25);
                    arp.legato = true;
                    arp.continuous_phase = true;
                    let mut baseline = config.clone();
                    let NoteGridConfig::Arpeggiator(ref mut arp) = baseline else {
                        panic!()
                    };
                    arp.octaves =
                        synth_project_v2::note_grid::ArpOctaveRequest::new(raw.clamp(1, 4));
                    let (document, _, placement) = arp_fixture(vec![config]);
                    let (expected, _, expected_placement) = arp_fixture(vec![baseline]);
                    let render = |document: &ProjectDocument, placement| {
                        use synth_project_v2::{
                            note_generation::GeneratorWindow, note_transforms::NoteTransformWork,
                            occurrence::*,
                        };
                        let mut limits = transform_limits();
                        // The longer clock windows need an explicit larger test
                        // work budget; both compared candidates use the same cap.
                        limits.work = NoteTransformWork::new(1_000_000);
                        document
                            .prepare_arpeggiated_note_transforms(
                                placement,
                                PlacementPass::new(0),
                                TransportPass::new(0),
                                GeneratorWindow::new(
                                    LocalNoteTick::new(0),
                                    LocalNoteTick::new(end),
                                )
                                .unwrap(),
                                limits,
                                NoteClockSegmentCount::new(32),
                            )
                            .unwrap()
                    };
                    assert_eq!(
                        render(&document, placement),
                        render(&expected, expected_placement),
                        "{mode} {velocity:?} {rate} request={raw}"
                    );
                }
            }
        }
    }
}

#[test]
fn requested_octaves_survive_validated_root_reload_and_independent_owned_copy() {
    use synth_project_v2::{
        authoring::revision::{OpenInstanceCount, OpenInstanceRegistry},
        note_grid::{ArpVelocity, NoteGridConfig},
    };
    for raw in u8::MIN..=u8::MAX {
        let (document, assets, _) = arp_fixture(vec![requested_octave_config(
            "up",
            json!({"ticks":10}),
            raw,
            ArpVelocity::AsPlayed,
        )]);
        let bytes = serde_json::to_vec(&document).unwrap();
        let candidate: ProjectCandidate = serde_json::from_slice(&bytes).unwrap();
        let reloaded = candidate.validate(&assets).unwrap();
        assert_eq!(document, reloaded);
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(3));
        let owner = registry
            .open_with(reloaded.candidate(), assets, |b| {
                b.fill(1);
                Ok(())
            })
            .unwrap();
        let source = owner.snapshot();
        let copied = registry
            .copy_independent_with(
                source.clone(),
                &[],
                complete_copy_conformance::limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap();
        let snapshot = copied.snapshot();
        assert_ne!(
            source.document().data().allocation.namespace(),
            snapshot.document().data().allocation.namespace()
        );
        assert_ne!(
            source.document().data().note_graphs[0].id,
            snapshot.document().data().note_graphs[0].id
        );
        for root in [source.document(), snapshot.document()] {
            let NoteGridConfig::Arpeggiator(ref arp) = root.data().note_graphs[0].nodes[0].config
            else {
                panic!()
            };
            assert_eq!(arp.octaves.requested(), raw);
        }
        assert!(owner.is_current(&source));
    }
}

#[test]
fn arpeggiator_all_ordered_modes_and_custom_cycles_execute() {
    for (mode, expected) in [
        ("up", vec![60, 64, 67, 60, 64, 67]),
        ("down", vec![67, 64, 60, 67, 64, 60]),
        ("up_down", vec![60, 64, 67, 64, 60, 64]),
        ("down_up", vec![67, 64, 60, 64, 67, 64]),
        ("as_played", vec![64, 60, 67, 64, 60, 67]),
        ("custom", vec![60, 67, 72, 60, 67, 72]),
    ] {
        let (document, _, placement) = arp_fixture(vec![arp_config(mode, json!({"ticks":10}))]);
        let result = arpeggiate(&document, placement, 0, 60).unwrap();
        assert_eq!(
            result
                .notes()
                .iter()
                .map(|n| n.pitch().as_u8())
                .collect::<Vec<_>>(),
            expected,
            "{mode}"
        );
        assert_eq!(
            result
                .notes()
                .iter()
                .map(|n| n.onset().get())
                .collect::<Vec<_>>(),
            vec![0, 10, 20, 30, 40, 50]
        );
        assert!(
            result
                .notes()
                .iter()
                .all(|n| n.duration() == Some(TickSpan::new(10)))
        );
    }
}

#[test]
fn arpeggiator_chord_octaves_velocities_and_legato_keep_full_occurrences() {
    use synth_project_v2::{
        note_grid::{ArpOctaveRequest, ArpVelocity, NoteGridConfig},
        occurrence::*,
    };
    let mut config = arp_config("chord", json!({"ticks":10}));
    let NoteGridConfig::Arpeggiator(ref mut arp) = config else {
        panic!()
    };
    arp.octaves = ArpOctaveRequest::new(2);
    arp.legato = true;
    arp.velocity = ArpVelocity::RampUp;
    let (document, _, placement) = arp_fixture(vec![config]);
    let result = arpeggiate(&document, placement, 0, 20).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.pitch().as_u8())
            .collect::<Vec<_>>(),
        vec![64, 60, 67, 76, 72, 79]
    );
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.legato() && n.glide().is_none() && n.expression().is_none())
    );
    assert!(
        result.notes()[..3]
            .iter()
            .all(|n| n.velocity().as_unit() == unit(0.4))
    );
    assert!(
        result.notes()[3..]
            .iter()
            .all(|n| n.velocity().as_unit() == UnitValue::MAX)
    );
    let names: std::collections::BTreeSet<_> =
        result.notes().iter().map(|n| n.occurrence()).collect();
    assert_eq!(names.len(), 6);
    for note in result.notes() {
        assert!(
            matches!(note.occurrence().path().last(),Some(EmissionStep::Node { role:EmissionRole::ArpeggiatorVoice { step_tick,.. },.. }) if *step_tick==note.onset())
        );
    }
}

#[test]
fn arpeggiator_integer_swing_gate_and_zero_rate_are_exact() {
    use synth_project_v2::note_grid::NoteGridConfig;
    let mut config = arp_config("up", json!({"ticks":5}));
    let NoteGridConfig::Arpeggiator(ref mut arp) = config else {
        panic!()
    };
    arp.swing = UnitValue::MAX;
    let (document, _, placement) = arp_fixture(vec![config]);
    let result = arpeggiate(&document, placement, 0, 20).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.duration().unwrap().as_u64()))
            .collect::<Vec<_>>(),
        vec![(0, 5), (7, 3), (10, 5), (17, 3)]
    );
    let mut config = arp_config("up", json!({"ticks":0}));
    let NoteGridConfig::Arpeggiator(ref mut arp) = config else {
        panic!()
    };
    arp.gate = UnitValue::MIN;
    let (document, _, placement) = arp_fixture(vec![config]);
    assert_eq!(
        arpeggiate(&document, placement, 0, 4)
            .unwrap()
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.duration().unwrap().as_u64()))
            .collect::<Vec<_>>(),
        vec![(0, 1), (1, 1), (2, 1), (3, 1)]
    );
}

#[test]
fn arpeggiator_latch_reset_continuous_phase_and_adjacent_windows() {
    use synth_project_v2::note_grid::NoteGridConfig;
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":10}))]);
    let mut candidate = document.candidate();
    for note in &mut candidate.patterns[0].notes {
        note.start = ClipTick::new(3);
        note.duration = Some(TickSpan::new(12));
    }
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        arpeggiate(&document, placement, 0, 40)
            .unwrap()
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![3, 13]
    );
    let mut candidate = document.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.latch = true;
    let latched = candidate.validate(&assets).unwrap();
    let all = arpeggiate(&latched, placement, 0, 40).unwrap();
    let left = arpeggiate(&latched, placement, 0, 20).unwrap();
    let right = arpeggiate(&latched, placement, 20, 40).unwrap();
    assert_eq!(
        all.notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![3, 13, 23, 33]
    );
    assert_eq!(all.notes(), [left.notes(), right.notes()].concat());
    let mut candidate = latched.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.continuous_phase = true;
    let continuous = candidate.validate(&assets).unwrap();
    assert_eq!(
        arpeggiate(&continuous, placement, 0, 40)
            .unwrap()
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![10, 20, 30]
    );
}

#[test]
fn arpeggiator_physical_grid_is_drift_free_and_gate_search_keeps_tails() {
    let (document, _, placement) =
        arp_fixture(vec![arp_config("up", json!({"milli_hertz":50_000}))]);
    let result = arpeggiate(&document, placement, 0, 300).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![0, 38, 77, 115, 154, 192, 230, 269]
    );
    assert_eq!(
        result.notes().last().unwrap().duration().unwrap().as_u64(),
        38
    );
    let left = arpeggiate(&document, placement, 0, 154).unwrap();
    let right = arpeggiate(&document, placement, 154, 300).unwrap();
    assert_eq!(result.notes(), [left.notes(), right.notes()].concat());
    let single = arpeggiate(&document, placement, 0, 1).unwrap();
    assert_eq!(single.notes()[0].duration(), Some(TickSpan::new(38)));
}

#[test]
fn arpeggiator_physical_rate_integrates_period_ramps() {
    let (document, assets, placement) =
        arp_fixture(vec![arp_config("up", json!({"milli_hertz":50_000}))]);
    let mut candidate = document.candidate();
    candidate.transport.tempo_changes = vec![
        TempoChange {
            at: SongTick::new(0),
            bpm: 120.0.try_into().unwrap(),
            shape: TempoShape::LinearPeriod,
        },
        TempoChange {
            at: SongTick::new(1920),
            bpm: 60.0.try_into().unwrap(),
            shape: TempoShape::Step,
        },
    ];
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 0, 300).unwrap();
    for (ordinal, note) in result.notes().iter().enumerate() {
        let tick = f64::from(i32::try_from(note.onset().get()).unwrap());
        let seconds = 0.02 * f64::from(u32::try_from(ordinal).unwrap());
        let time = |t: f64| t / 1920.0 + t * t / 7_372_800.0;
        assert!(
            time(tick - 0.5) <= seconds && seconds < time(tick + 0.5),
            "step={ordinal} tick={tick}"
        );
    }
    assert_ne!(result.notes()[7].onset().get(), 269);
}

#[test]
fn arpeggiator_refuses_colliding_physical_pulses_and_preserves_document() {
    use synth_project_v2::{
        note_arpeggiator::ArpeggiatorError, note_transforms::ArpeggiatedNoteTransformError,
    };
    let (document, _, placement) =
        arp_fixture(vec![arp_config("up", json!({"milli_hertz":u32::MAX}))]);
    let before = serde_json::to_value(document.candidate()).unwrap();
    assert!(matches!(
        arpeggiate(&document, placement, 0, 1),
        Err(ArpeggiatedNoteTransformError::Arpeggiator {
            cause: ArpeggiatorError::Collision { .. },
            ..
        })
    ));
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
}

#[test]
fn arpeggiator_composes_actual_chord_strum_and_downstream_delay() {
    let configs = vec![
        transform_config(
            r#"{"chord":{"selection":"all","intervals":[0,4,7],"strum":7,"direction":"up"}}"#,
        ),
        arp_config("up", json!({"ticks":5})),
        transform_config(r#"{"delay":{"version":2,"delay":2,"repeats":1,"feedback":1.0}}"#),
    ];
    let (document, assets, placement) = arp_fixture(configs);
    let mut candidate = document.candidate();
    for note in candidate.patterns[0].notes.iter_mut().skip(1) {
        note.duration = Some(TickSpan::new(0));
    }
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 0, 11).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.pitch().as_u8()))
            .collect::<Vec<_>>(),
        vec![(0, 64), (2, 64), (5, 64), (7, 64), (10, 64), (12, 64)]
    );
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.occurrence().path().len() >= 2)
    );
    assert!(generated(&document, placement, 0, 11, transform_limits()).is_err());
}

#[test]
fn arpeggiator_random_choices_are_stable_across_storage_order_and_windows() {
    let (document, assets, placement) = arp_fixture(vec![arp_config("random", json!({"ticks":3}))]);
    let result = arpeggiate(&document, placement, 0, 120).unwrap();
    let mut candidate = document.candidate();
    candidate.patterns[0].notes.reverse();
    candidate.note_graphs[0].nodes.reverse();
    candidate.note_graphs[0].edges.reverse();
    let changed = candidate.validate(&assets).unwrap();
    assert_eq!(result, arpeggiate(&changed, placement, 0, 120).unwrap());
    let left = arpeggiate(&document, placement, 0, 60).unwrap();
    let right = arpeggiate(&document, placement, 60, 120).unwrap();
    assert_eq!(result.notes(), [left.notes(), right.notes()].concat());
    assert!(
        result
            .notes()
            .windows(2)
            .any(|n| n[0].pitch() != n[1].pitch())
    );
}

#[test]
fn arpeggiator_named_divisions_and_full_u64_tick_products_are_exact() {
    use synth_project_v2::note_grid::NoteGridConfig;
    for (rate, length) in [
        ("quarter", 960),
        ("quarter_dotted", 1440),
        ("quarter_triplet", 640),
        ("eighth", 480),
        ("eighth_dotted", 720),
        ("eighth_triplet", 320),
        ("sixteenth", 240),
        ("sixteenth_dotted", 360),
        ("sixteenth_triplet", 160),
        ("thirty_second", 120),
        ("thirty_second_dotted", 180),
        ("thirty_second_triplet", 80),
    ] {
        let (document, _, placement) = arp_fixture(vec![arp_config("up", json!(rate))]);
        let result = arpeggiate(&document, placement, 0, 3 * length + 1).unwrap();
        assert_eq!(
            result
                .notes()
                .iter()
                .map(|n| n.onset().get())
                .collect::<Vec<_>>(),
            vec![0, length, 2 * length, 3 * length]
        );
    }
    let mut config = arp_config("up", json!({"ticks":u64::MAX}));
    let NoteGridConfig::Arpeggiator(arp) = &mut config else {
        panic!()
    };
    arp.gate = unit(0.5);
    arp.swing = UnitValue::MAX;
    let (document, _, placement) = arp_fixture(vec![config]);
    assert_eq!(
        arpeggiate(&document, placement, 0, 1).unwrap().notes()[0].duration(),
        Some(TickSpan::new((1_u64 << 63) - 1))
    );
}

#[test]
fn arpeggiator_physical_swing_and_half_tick_ties_have_one_owner() {
    use synth_project_v2::note_grid::NoteGridConfig;
    let mut config = arp_config("up", json!({"milli_hertz":50_000}));
    let NoteGridConfig::Arpeggiator(arp) = &mut config else {
        panic!()
    };
    arp.swing = UnitValue::MAX;
    let (document, _, placement) = arp_fixture(vec![config]);
    let result = arpeggiate(&document, placement, 0, 155).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.duration().unwrap().as_u64()))
            .collect::<Vec<_>>(),
        vec![(0, 38), (58, 19), (77, 38), (134, 20), (154, 38)]
    );
    let (document, _, placement) =
        arp_fixture(vec![arp_config("up", json!({"milli_hertz":256_000}))]);
    let all = arpeggiate(&document, placement, 0, 31).unwrap();
    assert_eq!(
        all.notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![0, 8, 15, 23, 30]
    );
    assert_eq!(
        all.notes(),
        [
            arpeggiate(&document, placement, 0, 8).unwrap().notes(),
            arpeggiate(&document, placement, 8, 31).unwrap().notes()
        ]
        .concat()
    );
}

#[test]
fn arpeggiator_zero_physical_rate_keeps_the_one_millihertz_alias() {
    use synth_project_v2::note_grid::{ArpMilliHertz, ArpRate, NoteGridConfig};
    let mut config = arp_config("up", json!({"milli_hertz":0}));
    let NoteGridConfig::Arpeggiator(arp) = &mut config else {
        panic!()
    };
    arp.gate = UnitValue::MIN;
    let (document, assets, placement) = arp_fixture(vec![config]);
    let zero = arpeggiate(&document, placement, 0, 100).unwrap();
    assert_eq!(zero.notes().len(), 1);
    assert_eq!(zero.notes()[0].duration(), Some(TickSpan::new(1)));
    let mut candidate = document.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.rate = ArpRate::MilliHertz(ArpMilliHertz::new(1));
    assert_eq!(
        zero,
        arpeggiate(&candidate.validate(&assets).unwrap(), placement, 0, 100).unwrap()
    );
}

#[test]
fn arpeggiator_empty_custom_and_ignored_custom_data_are_distinct() {
    use synth_project_v2::{
        note_grid::{ArpMode, ChromaticInterval, NoteGridConfig},
        note_transforms::{ArpeggiatedNoteTransformError, NoteTransformError},
    };
    let mut config = arp_config("custom", json!({"ticks":2}));
    let NoteGridConfig::Arpeggiator(arp) = &mut config else {
        panic!()
    };
    arp.custom.clear();
    let (document, assets, placement) = arp_fixture(vec![config]);
    assert!(
        arpeggiate(&document, placement, 0, 10)
            .unwrap()
            .notes()
            .is_empty()
    );
    let mut candidate = document.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.custom = vec![ChromaticInterval::new(0); 17];
    let over = candidate.validate(&assets).unwrap();
    assert!(matches!(
        arpeggiate(&over, placement, 0, 1),
        Err(ArpeggiatedNoteTransformError::Transform(
            NoteTransformError::FanOut { .. }
        ))
    ));
    let mut candidate = over.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.mode = ArpMode::Up;
    assert_eq!(
        arpeggiate(&candidate.validate(&assets).unwrap(), placement, 0, 1)
            .unwrap()
            .notes()
            .len(),
        1
    );
}

#[test]
fn arpeggiator_no_duration_sustains_and_zero_duration_holds_nothing() {
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":10}))]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].duration = None;
    for note in candidate.patterns[0].notes.iter_mut().skip(1) {
        note.duration = Some(TickSpan::new(0));
    }
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 90, 111).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.pitch().as_u8()))
            .collect::<Vec<_>>(),
        vec![(90, 64), (100, 64), (110, 64)]
    );
    assert!(
        arpeggiate(&document, placement, 10, 10)
            .unwrap()
            .notes()
            .is_empty()
    );
}

#[test]
fn arpeggiator_note_hosts_apply_whole_articulation_probability() {
    use synth_project_v2::occurrence::{EmissionStep, NoteHost};
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":10}))]);
    let mut candidate = document.candidate();
    let graph = candidate.patterns[0].note_graph.take().unwrap();
    for note in &mut candidate.patterns[0].notes {
        note.note_graph = Some(graph);
    }
    candidate.patterns[0].notes[0].expression = Some(
        serde_json::from_value(
            json!({"vibrato":null,"accent":null,"gate":null,"ghost":false,"probability":0.0}),
        )
        .unwrap(),
    );
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 0, 20).unwrap();
    assert_eq!(result.notes().len(), 4);
    assert!(result.notes().iter().all(|n| matches!(
        n.occurrence().path().last(),
        Some(EmissionStep::Node {
            host: NoteHost::Note(_),
            ..
        })
    )));
    assert!(result.notes().iter().all(|n| n.pitch().as_u8() != 64));
}

#[test]
fn arpeggiator_work_material_and_held_capacity_refuse_without_truncation() {
    use synth_project_v2::{note_generation::GeneratorWindow, note_transforms::*, occurrence::*};
    let (document, _, placement) =
        arp_fixture(vec![arp_config("chord", json!({"milli_hertz":50_000}))]);
    let prepare = |document: &ProjectDocument, limits| {
        document.prepare_arpeggiated_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(100)).unwrap(),
            limits,
            NoteClockSegmentCount::new(32),
        )
    };
    let mut limits = transform_limits();
    limits.work = NoteTransformWork::new(30);
    assert!(matches!(
        prepare(&document, limits),
        Err(ArpeggiatedNoteTransformError::Transform(
            NoteTransformError::Work { node: Some(_), .. }
        ))
    ));
    let mut limits = transform_limits();
    limits.material = NoteMaterialCount::new(3);
    assert!(matches!(
        prepare(&document, limits),
        Err(ArpeggiatedNoteTransformError::Transform(
            NoteTransformError::Material { node: Some(_), .. }
        ))
    ));
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":10}))]);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    for _ in 3..40 {
        let mut note = candidate.patterns[0].notes[0].clone();
        note.id = mint(&mut batch);
        candidate.patterns[0].note_order.push(note.id);
        candidate.patterns[0].notes.push(note);
    }
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    assert!(
        matches!(arpeggiate(&document,placement,0,1),Err(ArpeggiatedNoteTransformError::Transform(NoteTransformError::FanOut { required,capacity,.. })) if required.get()==40 && capacity.get()==16)
    );
}

#[test]
fn arpeggiator_consumes_finite_euclidean_material_without_authored_sources() {
    let (document, assets, placement) = arp_fixture(vec![
        euclidean(4, 4, 0, 10),
        arp_config("up", json!({"ticks":2})),
    ]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes.clear();
    candidate.patterns[0].note_order.clear();
    candidate.editor.note_lanes.clear();
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 0, 30).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        (0..30).step_by(2).collect::<Vec<_>>()
    );
    assert!(result.notes().iter().all(|n| matches!(
        n.occurrence().origin(),
        synth_project_v2::occurrence::NoteOrigin::Generated { .. }
    )));
}

#[test]
fn arpeggiator_keeps_negative_ornament_sources_and_refuses_out_of_range_pitch() {
    use synth_project_v2::{
        note_grid::{ArpOctaveRequest, NoteGridConfig},
        note_transforms::*,
    };
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":1}))]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(1);
    candidate.patterns[0].notes[0].ornament = Some(source_ornament());
    for note in candidate.patterns[0].notes.iter_mut().skip(1) {
        note.duration = Some(TickSpan::new(0));
    }
    let negative = candidate.validate(&assets).unwrap();
    assert_eq!(
        arpeggiate(&negative, placement, -4, 2)
            .unwrap()
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.pitch().as_u8()))
            .collect::<Vec<_>>(),
        vec![(-3, 71), (-1, 71), (1, 64)]
    );
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].pitch = MidiNote::new(127).unwrap();
    for note in candidate.patterns[0].notes.iter_mut().skip(1) {
        note.duration = Some(TickSpan::new(0));
    }
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.octaves = ArpOctaveRequest::new(2);
    let high = candidate.validate(&assets).unwrap();
    assert!(matches!(
        arpeggiate(&high, placement, 0, 2),
        Err(ArpeggiatedNoteTransformError::Transform(
            NoteTransformError::Pitch { .. }
        ))
    ));
}

#[test]
fn arpeggiator_refuses_collapsed_physical_clock_points() {
    use synth_project_v2::{
        note_arpeggiator::ArpeggiatorError, note_transforms::ArpeggiatedNoteTransformError,
        timeline::Placement,
    };
    let (document, assets, placement) =
        arp_fixture(vec![arp_config("up", json!({"milli_hertz":50_000}))]);
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = 3.34e-307.try_into().unwrap();
    candidate.transport.tempo_changes = vec![TempoChange {
        at: SongTick::new(960),
        bpm: 1e100.try_into().unwrap(),
        shape: TempoShape::Step,
    }];
    let Placement::Pattern(placed) = candidate
        .placements
        .iter_mut()
        .find(|p| p.id() == placement)
        .unwrap()
    else {
        panic!()
    };
    placed.start = SongTick::new(960);
    let document = candidate.validate(&assets).unwrap();
    assert!(matches!(
        arpeggiate(&document, placement, 0, 1),
        Err(ArpeggiatedNoteTransformError::Arpeggiator {
            cause: ArpeggiatorError::Precision,
            ..
        })
    ));
}

#[test]
fn arpeggiator_physical_grid_reads_the_tempo_at_each_placement_pass() {
    use synth_project_v2::{note_generation::GeneratorWindow, occurrence::*, timeline::Placement};
    let (document, assets, placement) =
        arp_fixture(vec![arp_config("up", json!({"milli_hertz":50_000}))]);
    let mut candidate = document.candidate();
    let length = candidate.patterns[0].length.as_u64();
    let Placement::Pattern(placed) = candidate
        .placements
        .iter_mut()
        .find(|p| p.id() == placement)
        .unwrap()
    else {
        panic!()
    };
    placed.length_override = Some(TickSpan::new(length * 2));
    candidate.transport.tempo_changes = vec![TempoChange {
        at: SongTick::new(length),
        bpm: 60.0.try_into().unwrap(),
        shape: TempoShape::Step,
    }];
    let document = candidate.validate(&assets).unwrap();
    let prepare = |pass| {
        document
            .prepare_arpeggiated_note_transforms(
                placement,
                PlacementPass::new(pass),
                TransportPass::new(0),
                GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(100)).unwrap(),
                transform_limits(),
                NoteClockSegmentCount::new(2),
            )
            .unwrap()
    };
    assert_eq!(
        prepare(0)
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![0, 38, 77]
    );
    assert_eq!(
        prepare(1)
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        vec![0, 19, 38, 58, 77, 96]
    );
}

#[test]
fn arpeggiator_chord_neighbor_edits_preserve_child_identity_and_randomness() {
    use synth_project_v2::occurrence::NoteOrigin;
    let (document, assets, placement) = arp_fixture(vec![
        arp_config("chord", json!({"ticks":10})),
        transform_config(r#"{"humanize":{"velocity":0.5,"gate":0.5,"seed":"0"}}"#),
    ]);
    let b = document.data().patterns[0].notes[1].id;
    let before = arpeggiate(&document, placement, 0, 20).unwrap();
    let original = before
        .notes()
        .iter()
        .find(|n| n.onset().get() == 10 && n.occurrence().origin() == NoteOrigin::Authored(b))
        .unwrap();
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(5));
    let changed = candidate.validate(&assets).unwrap();
    let after = arpeggiate(&changed, placement, 0, 20).unwrap();
    let retained = after
        .notes()
        .iter()
        .find(|n| n.onset().get() == 10 && n.occurrence().origin() == NoteOrigin::Authored(b))
        .unwrap();
    assert_eq!(original, retained);
}

#[test]
fn arpeggiator_continuous_grid_extends_before_zero_for_tick_and_physical_rates() {
    use synth_project_v2::note_grid::NoteGridConfig;
    for rate in [json!({"ticks":1}), json!({"milli_hertz":1_920_000})] {
        let mut config = arp_config("up", rate);
        let NoteGridConfig::Arpeggiator(arp) = &mut config else {
            panic!()
        };
        arp.continuous_phase = true;
        let (document, assets, placement) = arp_fixture(vec![config]);
        let mut candidate = document.candidate();
        for note in &mut candidate.patterns[0].notes {
            note.start = ClipTick::new(1);
            note.ornament = Some(source_ornament());
        }
        let document = candidate.validate(&assets).unwrap();
        assert_eq!(
            arpeggiate(&document, placement, -4, 2)
                .unwrap()
                .notes()
                .iter()
                .map(|n| (n.onset().get(), n.pitch().as_u8()))
                .collect::<Vec<_>>(),
            vec![(-3, 67), (-1, 74), (1, 64)]
        );
    }
}

#[test]
fn arpeggiator_tick_and_inactive_physical_nodes_do_not_read_tempo() {
    use synth_project_v2::{
        note_generation::GeneratorWindow, note_grid::NoteGridConfig, occurrence::*,
    };
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":10}))]);
    let mut candidate = document.candidate();
    candidate.transport.tempo_changes = vec![TempoChange {
        at: SongTick::new((1_u64 << 52) + 1),
        bpm: 1e100.try_into().unwrap(),
        shape: TempoShape::Step,
    }];
    // An inactive millihertz node is retained but has no execution dependency.
    candidate.note_graphs[0].nodes[2].config = arp_config("up", json!({"milli_hertz":50_000}));
    let document = candidate.validate(&assets).unwrap();
    let prepare = |document: &ProjectDocument| {
        document.prepare_arpeggiated_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(20)).unwrap(),
            transform_limits(),
            NoteClockSegmentCount::new(0),
        )
    };
    assert_eq!(prepare(&document).unwrap().notes().len(), 2);
    let mut candidate = document.candidate();
    candidate.patterns[0].note_graph = None;
    assert_eq!(
        prepare(&candidate.validate(&assets).unwrap())
            .unwrap()
            .notes()
            .len(),
        3
    );
    let mut candidate = document.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut candidate.note_graphs[0].nodes[0].config else {
        panic!()
    };
    arp.rate = synth_project_v2::note_grid::ArpRate::MilliHertz(
        synth_project_v2::note_grid::ArpMilliHertz::new(50_000),
    );
    assert!(prepare(&candidate.validate(&assets).unwrap()).is_err());
}

#[test]
fn arpeggiator_equal_pitch_modes_keep_authored_tie_order() {
    for mode in ["up", "down"] {
        let (document, assets, placement) =
            arp_fixture(vec![arp_config(mode, json!({"ticks":10}))]);
        let mut candidate = document.candidate();
        for (note, velocity) in candidate.patterns[0]
            .notes
            .iter_mut()
            .take(2)
            .zip([0.2, 0.8])
        {
            note.pitch = MidiNote::new(60).unwrap();
            note.velocity = NoteVelocity::new(unit(velocity));
        }
        candidate.patterns[0].notes[2].duration = Some(TickSpan::new(0));
        let document = candidate.validate(&assets).unwrap();
        let result = arpeggiate(&document, placement, 0, 20).unwrap();
        assert_eq!(
            result
                .notes()
                .iter()
                .map(|n| n.velocity().as_unit())
                .collect::<Vec<_>>(),
            vec![unit(0.2), unit(0.8)]
        );
    }
}

#[test]
fn arpeggiator_reads_upstream_echo_records_and_runs_after_note_scope() {
    use synth_project_v2::occurrence::{EmissionStep, NoteHost};
    let (document, assets, placement) = arp_fixture(vec![
        transform_config(r#"{"delay":{"version":2,"delay":2,"repeats":1,"feedback":0.5}}"#),
        arp_config("as_played", json!({"ticks":1})),
    ]);
    let mut candidate = document.candidate();
    for note in candidate.patterns[0].notes.iter_mut().skip(1) {
        note.duration = Some(TickSpan::new(0));
    }
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 0, 5).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.velocity().as_unit())
            .collect::<Vec<_>>(),
        vec![
            UnitValue::MAX,
            UnitValue::MAX,
            UnitValue::MAX,
            unit(0.5),
            UnitValue::MAX
        ]
    );
    assert_eq!(result.notes()[3].occurrence().path().len(), 2);
    let (document, assets, placement) = arp_fixture(vec![arp_config("up", json!({"ticks":10}))]);
    let mut candidate = document.candidate();
    let graph = candidate.patterns[0].note_graph.unwrap();
    for note in &mut candidate.patterns[0].notes {
        note.note_graph = Some(graph);
    }
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, 0, 20).unwrap();
    assert_eq!(result.notes().len(), 2);
    assert!(result.notes().iter().all(|n| matches!(
        n.occurrence().path(),
        [
            EmissionStep::Node {
                host: NoteHost::Note(_),
                ..
            },
            EmissionStep::Node {
                host: NoteHost::Pattern(_),
                ..
            }
        ]
    )));
}

#[test]
fn arpeggiator_signed_swing_keeps_an_in_range_onset_with_out_of_range_base() {
    use synth_project_v2::note_grid::NoteGridConfig;
    let mut config = arp_config("up", json!({"ticks":3}));
    let NoteGridConfig::Arpeggiator(arp) = &mut config else {
        panic!()
    };
    arp.continuous_phase = true;
    arp.swing = UnitValue::MAX;
    let (document, assets, placement) = arp_fixture(vec![euclidean(4, 4, 0, 1), config]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes.clear();
    candidate.patterns[0].note_order.clear();
    candidate.editor.note_lanes.clear();
    let document = candidate.validate(&assets).unwrap();
    let result = arpeggiate(&document, placement, i128::MIN, i128::MIN + 4).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| (n.onset().get(), n.duration().unwrap().as_u64()))
            .collect::<Vec<_>>(),
        vec![(i128::MIN, 2), (i128::MIN + 2, 3)]
    );
}

fn mint<I: PersistentId>(batch: &mut AllocationBatch) -> I {
    batch.allocate().unwrap()
}
fn unit(value: f32) -> UnitValue {
    UnitValue::try_from(value).unwrap()
}
fn gain(value: f32) -> LinearGain {
    LinearGain::try_from(Gain::new(value).unwrap()).unwrap()
}
fn key(value: &str) -> ParameterKey {
    value.to_owned().try_into().unwrap()
}
fn port(value: &str) -> PortKey {
    value.to_owned().try_into().unwrap()
}
fn color() -> ProjectColor {
    ProjectColor::new([1, 2, 3, 128])
}
fn position(value: f32) -> CanvasPosition {
    CanvasPosition {
        x: value.try_into().unwrap(),
        y: (-value).try_into().unwrap(),
    }
}
fn metadata() -> TrackMetadata {
    TrackMetadata {
        name: "Same display name".into(),
        description: "Authored track intent".into(),
        color: color(),
    }
}
fn amplifier(batch: &mut AllocationBatch) -> GraphNode {
    GraphNode {
        id: mint(batch),
        description: "Instance-local identity".into(),
        definition: NodeDefinition::Amplifier(AmplifierDefinition {
            level: gain(0.8),
            pan: Pan::CENTER,
            cv_bipolar: true,
        }),
    }
}
fn graph(batch: &mut AllocationBatch) -> GraphDefinition {
    let id = mint(batch);
    let node = amplifier(batch);
    let output = Some(GraphEndpoint {
        node: node.id,
        port: port("out"),
    });
    GraphDefinition {
        id,
        nodes: vec![node],
        edges: vec![],
        output,
    }
}
fn points() -> Vec<AutomationPoint> {
    vec![
        AutomationPoint {
            at: SongTick::new(0),
            value: unit(0.25),
            curve: AutomationCurve::Exponential(CurveStrength::try_from(-64).unwrap()),
        },
        AutomationPoint {
            at: SongTick::new(960),
            value: unit(0.75),
            curve: AutomationCurve::SCurve,
        },
    ]
}
fn fixture() -> (ProjectCandidate, CanonicalAssets) {
    fixture_with_allocation(AllocationState::new(ProjectNamespace::from_bytes([7; 16])))
}
fn fixture_with_allocation(allocation: AllocationState) -> (ProjectCandidate, CanonicalAssets) {
    let authority = AllocationAuthority::open(allocation);
    let mut batch = authority.begin();
    let tuning_id = mint(&mut batch);
    let mapping = KeyboardMapping::new(
        mint(&mut batch),
        std::array::from_fn(|key| ScaleDegree::new(i32::try_from(key).unwrap() - 69)),
    );
    let tuning = TuningDefinition::new(
        tuning_id,
        "Explicit 12-TET".into(),
        ScaleDefinition::new(
            ScaleInterval::Ratio {
                numerator: 2.try_into().unwrap(),
                denominator: 1.try_into().unwrap(),
            },
            (0_u8..12)
                .map(|degree| ScaleInterval::Cents {
                    value: ScaleCents::try_from(Cents::new(f32::from(degree) * 100.0).unwrap())
                        .unwrap(),
                })
                .collect(),
        )
        .unwrap(),
        mapping,
        MidiNote::A4,
        ReferenceFrequency::try_from(Hertz::A4).unwrap(),
        None,
    )
    .unwrap();
    let mut assets = CanonicalAssets::default();
    let pcm = assets
        .insert(
            CanonicalAsset::from_pcm(
                PcmShape::new(
                    SourceSampleRate::try_from(DeviceSampleRate::CD_QUALITY).unwrap(),
                    SourceChannelCount::try_from(1).unwrap(),
                    SourceFrameCount::try_from(8).unwrap(),
                ),
                &[0.0; 8],
            )
            .unwrap(),
        )
        .unwrap();
    let sample = SampleAsset::new(
        mint(&mut batch),
        "Sample".into(),
        "Retained metadata".into(),
        pcm,
        SampleDefaults::new(None, None, None).unwrap(),
        SampleSource::new(SampleOrigin::Recorded {}, None),
    );
    let map_id = mint(&mut batch);
    let map = SampleMap::new(
        map_id,
        "Reusable map".into(),
        ZoneSelection::FirstMatch,
        vec![SampleZone::new(
            mint(&mut batch),
            sample.id(),
            SampleZoneSettings::new(
                KeyRange::FULL,
                VelocityRange::FULL,
                MidiNote::A4,
                ZoneFineTune::try_from(Cents::ZERO).unwrap(),
                SampleRegion::new(SampleFrame::new(0), SampleFrame::new(8)).unwrap(),
                None,
                ZoneGain::try_from(Gain::UNITY).unwrap(),
            )
            .unwrap(),
        )],
    )
    .unwrap();
    let sampling = SamplingData::new(vec![sample], vec![map]).unwrap();
    let return_id = mint(&mut batch);
    let return_graph = graph(&mut batch);
    let return_order = return_graph.nodes.iter().map(|node| node.id).collect();
    let returns = vec![ReturnBus {
        id: return_id,
        metadata: metadata(),
        mix: TrackPerformanceMix {
            volume: unit(0.5),
            pan: Pan::CENTER,
            mute: false,
        },
        effects: return_graph,
        effect_order: return_order,
        sends: vec![],
    }];
    let master_graph = graph(&mut batch);
    let master_order = master_graph.nodes.iter().map(|node| node.id).collect();
    let master = MasterBus {
        id: mint(&mut batch),
        volume: gain(0.85),
        effects: master_graph,
        effect_order: master_order,
    };
    let instrument_id = mint(&mut batch);
    let patch_id = mint(&mut batch);
    let patch_graph_id = mint(&mut batch);
    let sampler = GraphNode {
        id: mint(&mut batch),
        description: "Full sample assignment".into(),
        definition: NodeDefinition::Sampler(SamplerDefinition {
            map: map_id,
            pitch_tracking: true,
            level: gain(0.6),
            play_mode: SamplerPlayMode::Loop,
            direction: PlayDirection::Reverse,
            velocity_sensitivity: unit(0.75),
            fine_tune: AuthoredCents::try_from(Cents::new(-12.5).unwrap()).unwrap(),
            start_offset: unit(0.125),
        }),
    };
    let sampler_id = sampler.id;
    let amp = amplifier(&mut batch);
    let amp_id = amp.id;
    let oscillator = GraphNode {
        id: mint(&mut batch),
        description: "All authored oscillator fields".into(),
        definition: NodeDefinition::Oscillator(OscillatorDefinition {
            waveform: Waveform::Pulse,
            frequency: Frequency::try_from(Hertz::A4).unwrap(),
            detune: AuthoredCents::try_from(Cents::new(3.5).unwrap()).unwrap(),
            octave: Transpose::try_from(Semitones::new(-12.0).unwrap()).unwrap(),
            pulse_width: unit(0.3),
            level: gain(0.7),
            phase: unit(0.125),
            fm_mode: FmMode::Linear,
            fm_amount: BipolarAmount::try_from(-0.5).unwrap(),
            unison_voices: UnisonVoiceCount::try_from(3).unwrap(),
            unison_detune: AuthoredCents::try_from(Cents::new(7.5).unwrap()).unwrap(),
            unison_spread: unit(0.8),
            unison_phase_random: unit(0.6),
            cross_mod_amount: unit(0.2),
            anti_alias: AntiAliasMode::Raw,
            glide_time: GlideTime::try_from(Seconds::new(0.125).unwrap()).unwrap(),
        }),
    };
    let edge = GraphEdge {
        id: mint(&mut batch),
        from: GraphEndpoint {
            node: sampler_id,
            port: port("out"),
        },
        to: GraphEndpoint {
            node: amp_id,
            port: port("in"),
        },
    };
    let patch_graph = GraphDefinition {
        id: patch_graph_id,
        nodes: vec![oscillator, amp, sampler],
        edges: vec![edge],
        output: Some(GraphEndpoint {
            node: amp_id,
            port: port("out"),
        }),
    };
    let channel_graph = graph(&mut batch);
    let insert_order = channel_graph.nodes.iter().map(|node| node.id).collect();
    let channel_id = mint(&mut batch);
    let instrument = InstrumentInstance {
        id: instrument_id,
        name: "Same display name".into(),
        description: "Instrument metadata".into(),
        category: InstrumentCategory::Keys,
        color: Some(color()),
        performance: PerformanceSettings {
            midi_channel: MidiChannelSelection::Channel(MidiChannel::DRUMS),
            key_range: KeyRange::FULL,
            transpose: Transpose::try_from(Semitones::new(2.0).unwrap()).unwrap(),
            max_voices: VoiceLimit::try_from(128).unwrap(),
            allocation_mode: AllocationMode::Legato,
            stealing_strategy: StealingStrategy::SameNote,
            oversampling: Oversampling::Four,
            unison_detune: AuthoredCents::try_from(Cents::new(12.0).unwrap()).unwrap(),
            unison_spread: unit(0.5),
            velocity_amp_sensitivity: unit(1.0),
            velocity_filter_sensitivity: unit(0.4),
            tuning: TuningSelection::Definition { tuning: tuning_id },
            preview_octave: PreviewOctave::new(-2),
            glide_override: Some(GlideTime::try_from(Seconds::new(0.15).unwrap()).unwrap()),
            sidechain: Some(AudioTap {
                owner: AudioTapOwner::Bus(return_id),
                position: TapPosition::PostFader,
            }),
        },
        trim: gain(0.8),
        patch: PatchDefinition {
            id: patch_id,
            metadata: PatchMetadata {
                name: "Patch metadata".into(),
                version: "1.2".into(),
                description: Some("Description".into()),
                notes: Some("Detailed intent".into()),
                author: Some(Author {
                    name: "Patch author".into(),
                    email: "patch@example.test".into(),
                    website: "https://example.test/patch".into(),
                    license: "CC0".into(),
                }),
                color: Some(color()),
                tags: vec!["first".into(), "second".into()],
            },
            graph: patch_graph,
            output_trim: gain(0.7),
        },
        channel: ChannelStrip {
            id: channel_id,
            mix: ChannelMix {
                volume: unit(0.9),
                pan: Pan::try_from(0.2).unwrap(),
                mute: false,
            },
            inserts: channel_graph,
            insert_order,
        },
    };
    let first_track = InstrumentTrack {
        id: mint(&mut batch),
        metadata: metadata(),
        instrument: Some(instrument_id),
        mix: TrackPerformanceMix {
            volume: unit(0.25),
            pan: Pan::try_from(-0.3).unwrap(),
            mute: false,
        },
        sends: vec![TrackSendBinding {
            target: return_id,
            level: unit(0.2),
            pre_fader: true,
            enabled: false,
        }],
        automation: vec![],
    };
    let first_id = first_track.id;
    let second_track = InstrumentTrack {
        id: mint(&mut batch),
        metadata: metadata(),
        instrument: Some(instrument_id),
        mix: TrackPerformanceMix {
            volume: unit(0.75),
            pan: Pan::try_from(0.4).unwrap(),
            mute: true,
        },
        sends: vec![TrackSendBinding {
            target: return_id,
            level: unit(0.6),
            pre_fader: false,
            enabled: true,
        }],
        automation: vec![],
    };
    let control_track = AutomationTrack {
        id: mint(&mut batch),
        metadata: metadata(),
        enabled: true,
        target: Some(TargetOwner::Node(sampler_id)),
        automation: vec![TrackAutomationLane {
            id: mint(&mut batch),
            target: TrackLaneTarget::ThisTarget(key("start_offset").into()),
            points: points(),
        }],
    };
    let automation = [
        TargetOwner::Track(first_id),
        TargetOwner::Channel(channel_id),
        TargetOwner::Instance(instrument_id),
        TargetOwner::Patch(patch_id),
        TargetOwner::Bus(return_id),
        TargetOwner::Node(sampler_id),
    ]
    .into_iter()
    .map(|owner| ProjectAutomationLane {
        id: mint(&mut batch),
        target: AbsoluteTarget {
            owner,
            parameter: key("volume").into(),
        },
        points: points(),
    })
    .collect();
    let mut editor = EditorMetadata {
        row_grid: EditorRowGrid {
            rows: 64.try_into().unwrap(),
            ticks_per_row: 240.try_into().unwrap(),
        },
        note_lanes: vec![],
        focused_instrument: Some(instrument_id),
        layouts: vec![GraphLayout {
            version: synth_project_v2::editor::EditorLayoutVersion,
            id: mint(&mut batch),
            scope: synth_project_v2::editor::EditorLayoutScope::Graph {
                graph: patch_graph_id,
            },
            nodes: vec![
                NodeLayout {
                    node: amp_id,
                    position: position(100.0),
                },
                NodeLayout {
                    node: sampler_id,
                    position: position(-25.0),
                },
            ],
            groups: vec![ModuleGroup {
                id: mint(&mut batch),
                name: "Group intent".into(),
                color: Some(color()),
                position: position(5.0),
                collapsed: true,
                members: vec![amp_id, sampler_id],
                inputs: vec![ExposedPort {
                    label: "CV".into(),
                    node: amp_id,
                    port: port("cv"),
                }],
                outputs: vec![ExposedPort {
                    label: "Audio".into(),
                    node: sampler_id,
                    port: port("out"),
                }],
            }],
            viewport: Some(Viewport {
                origin: position(12.0),
                zoom: ViewZoom::try_from(1.25).unwrap(),
            }),
        }],
    };
    let transport = Transport {
        default_tempo: TempoBpm::try_from(120.0).unwrap(),
        tempo_changes: vec![
            TempoChange {
                at: SongTick::new(0),
                bpm: TempoBpm::try_from(90.0).unwrap(),
                shape: TempoShape::LinearPeriod,
            },
            TempoChange {
                at: SongTick::new(1920),
                bpm: TempoBpm::try_from(180.0).unwrap(),
                shape: TempoShape::Step,
            },
        ],
        default_meter: Meter {
            numerator: 4.try_into().unwrap(),
            denominator: 4.try_into().unwrap(),
        },
        meter_changes: vec![MeterChange {
            at: SongTick::new(0),
            meter: Meter {
                numerator: 7.try_into().unwrap(),
                denominator: 8.try_into().unwrap(),
            },
        }],
        loop_region: Some(TransportLoop {
            start: SongTick::new(0),
            end: SongTick::new(3840),
            enabled: false,
        }),
        sections: vec![Section {
            id: mint(&mut batch),
            name: "Intro".into(),
            kind: SectionKind::Intro,
            start: SongTick::new(0),
            length: SectionLength::try_from(3840).unwrap(),
            color: color(),
        }],
    };
    let first_note = Note {
        id: mint(&mut batch),
        start: ClipTick::new(1920),
        duration: Some(TickSpan::new(0)),
        pitch: MidiNote::C4,
        velocity: NoteVelocity::new(unit(0.75)),
        legato: true,
        glide: None,
        expression: None,
        ornament: None,
        note_graph: None,
    };
    let mut second_note = first_note.clone();
    second_note.id = mint(&mut batch);
    second_note.duration = None;
    editor.note_lanes = vec![
        NoteLaneIntent {
            note: second_note.id,
            lane: VoiceLaneIndex::new(255),
        },
        NoteLaneIntent {
            note: first_note.id,
            lane: VoiceLaneIndex::new(0),
        },
    ];
    let pattern = Pattern {
        id: mint(&mut batch),
        name: "Hidden neutral notes".into(),
        description: "Retained beyond the shortened clip length".into(),
        length: ClipLength::try_from(960).unwrap(),
        note_order: vec![second_note.id, first_note.id],
        notes: vec![second_note, first_note],
        node_slots: vec![],
        automation: vec![],
        note_graph: None,
    };
    (
        ProjectCandidate {
            allocation: batch.candidate_snapshot(&authority).unwrap(),
            seed: Some(ProjectSeed::new(u64::MAX)),
            metadata: ProjectMetadata {
                name: "Canonical root".into(),
                description: "Plain authoring snapshot".into(),
                song_author: "Separate song credit".into(),
                author: Some(Author {
                    name: "Project author".into(),
                    email: "project@example.test".into(),
                    website: "https://example.test/project".into(),
                    license: "CC BY".into(),
                }),
            },
            default_glide: GlideTime::try_from(Seconds::new(0.2).unwrap()).unwrap(),
            default_tuning: tuning_id,
            tunings: vec![tuning],
            sampling,
            patterns: vec![pattern],
            note_graphs: vec![],
            mod_grids: vec![],
            automation_clips: vec![],
            placements: vec![],
            transport,
            instruments: vec![instrument],
            tracks: vec![
                Track::Instrument(first_track),
                Track::Instrument(second_track),
                Track::Automation(control_track),
            ],
            master,
            returns,
            automation,
            editor,
        },
        assets,
    )
}

#[test]
fn canonical_root_round_trip_needs_no_engine_or_gui_and_preserves_both_mix_stages() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let encoded = serde_json::to_string(&document).unwrap();
    let restored = serde_json::from_str::<ProjectCandidate>(&encoded)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(serde_json::to_string(&restored).unwrap(), encoded);
    let data = restored.data();
    let (Track::Instrument(first), Track::Instrument(second)) = (&data.tracks[0], &data.tracks[1])
    else {
        panic!()
    };
    assert_eq!(first.instrument, second.instrument);
    assert_ne!(first.mix, second.mix);
    assert_ne!(first.sends, second.sends);
    assert_eq!(first.mix.volume, unit(0.25));
    assert_eq!(second.mix.volume, unit(0.75));
    assert_eq!(data.instruments[0].channel.mix.volume, unit(0.9));
    assert_eq!(data.instruments[0].trim, gain(0.8));
    assert_eq!(data.instruments[0].patch.output_trim, gain(0.7));
    assert_eq!(data.seed, Some(ProjectSeed::new(u64::MAX)));
    assert_eq!(
        data.metadata.author.as_ref().unwrap().name,
        "Project author"
    );
    assert_eq!(data.metadata.song_author, "Separate song credit");
    assert_eq!(data.editor.focused_instrument, Some(data.instruments[0].id));
    assert_eq!(data.instruments[0].performance.preview_octave.as_i32(), -2);
    assert!(!encoded.contains("solo"));
    assert!(!encoded.contains("canvas_size"));
    assert!(!encoded.contains("revision"));
    assert!(!encoded.contains("prepared"));
}

#[test]
fn ownership_and_global_ordinal_census_cover_all_integrated_sections() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let data = document.data();
    let identities = document.identity_table().unwrap();
    let instrument = &data.instruments[0];
    identities
        .require_owner(
            instrument.patch.id,
            EntityOwner::Entity(EntityIdentity::of(instrument.id)),
        )
        .unwrap();
    identities
        .require_owner(
            instrument.channel.id,
            EntityOwner::Entity(EntityIdentity::of(instrument.id)),
        )
        .unwrap();
    identities
        .require_owner(
            instrument.patch.graph.id,
            EntityOwner::Entity(EntityIdentity::of(instrument.patch.id)),
        )
        .unwrap();
    identities
        .require_owner(
            data.editor.layouts[0].groups[0].id,
            EntityOwner::Entity(EntityIdentity::of(data.editor.layouts[0].id)),
        )
        .unwrap();
    for ordinal in [
        data.tunings[0].id().as_u64(),
        data.sampling.samples()[0].id().as_u64(),
        data.master.id.as_u64(),
    ] {
        let mut invalid = document.candidate();
        invalid.editor.layouts[0].groups[0].id = GroupId::try_from(ordinal).unwrap();
        assert!(matches!(
            invalid.validate(&assets),
            Err(DocumentError::Identity(
                IdentityTableError::Duplicate { .. }
            ))
        ));
    }
    let mut duplicate_owned_graph = document.candidate();
    let mut copied = duplicate_owned_graph.instruments[0].clone();
    copied.id =
        InstrumentId::try_from(duplicate_owned_graph.allocation.high_water().as_u64() + 1).unwrap();
    // A duplicate root ID is not the issue: raise the saved floor to admit it,
    // while deliberately leaving the purported copy's owned IDs unchanged.
    let mut value = serde_json::to_value(&duplicate_owned_graph.allocation).unwrap();
    value["high_water"] = json!(copied.id.as_u64().to_string());
    duplicate_owned_graph.allocation = serde_json::from_value(value).unwrap();
    duplicate_owned_graph.instruments.push(copied);
    assert!(matches!(
        duplicate_owned_graph.validate(&assets),
        Err(DocumentError::Identity(
            IdentityTableError::Duplicate { .. }
        ))
    ));
}

#[test]
fn missing_wrong_kind_and_wrong_owner_references_refuse_without_changing_old_snapshot() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let before = serde_json::to_string(&document).unwrap();
    let original = serde_json::to_value(&document).unwrap();
    let data = document.data();
    for (path, id) in [
        ("/default_tuning", data.master.id.as_u64()),
        ("/editor/focused_instrument", data.tunings[0].id().as_u64()),
        ("/tracks/0/instrument/instrument", data.master.id.as_u64()),
        (
            "/instruments/0/performance/tuning/tuning",
            data.master.id.as_u64(),
        ),
        (
            "/instruments/0/performance/sidechain/owner/bus",
            data.instruments[0].channel.id.as_u64(),
        ),
        (
            "/automation/0/target/owner/track",
            data.tunings[0].id().as_u64(),
        ),
    ] {
        let mut invalid = original.clone();
        *invalid.pointer_mut(path).unwrap() = json!(id.to_string());
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::KindMismatch { .. },
                    ..
                })
            ),
            "{path}"
        );
    }
    for path in [
        "/default_tuning",
        "/editor/focused_instrument",
        "/tracks/0/instrument/instrument",
    ] {
        let mut invalid = original.clone();
        *invalid.pointer_mut(path).unwrap() = json!(u64::MAX.to_string());
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::Missing(_),
                    ..
                })
            ),
            "{path}"
        );
    }
    for path in [
        "/instruments/0/patch/graph/edges/0/from/node",
        "/editor/layouts/0/groups/0/members/0",
        "/editor/layouts/0/groups/0/outputs/0/node",
    ] {
        let mut invalid = original.clone();
        *invalid.pointer_mut(path).unwrap() = json!(data.master.effects.nodes[0].id);
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::OwnerMismatch { .. },
                    ..
                })
            ),
            "{path}"
        );
    }
    assert_eq!(serde_json::to_string(&document).unwrap(), before);
}

#[test]
fn automation_only_project_needs_no_dummy_instrument_or_channel() {
    let (mut candidate, _) = fixture();
    let Track::Automation(mut track) = candidate.tracks.pop().unwrap() else {
        panic!()
    };
    track.target = None;
    candidate.tracks = vec![Track::Automation(track)];
    candidate.instruments.clear();
    candidate.editor.focused_instrument = None;
    candidate.editor.layouts.clear();
    candidate.sampling = SamplingData::new(vec![], vec![]).unwrap();
    candidate.automation.clear();
    let document = candidate.validate(&CanonicalAssets::default()).unwrap();
    assert!(document.data().instruments.is_empty());
    let encoded = serde_json::to_string(&document.data().tracks[0]).unwrap();
    for absent in ["channel", "instrument", "mix", "meter", "mute", "solo"] {
        assert!(!encoded.contains(absent), "{absent}");
    }
    assert!(encoded.contains("this_target"));
    let mut invalid = serde_json::to_value(&document.data().tracks[0]).unwrap();
    invalid["automation"]["channel"] = json!("1");
    assert!(serde_json::from_value::<Track>(invalid).is_err());
}

#[test]
fn snapshot_normalizes_unordered_graph_pools_and_preserves_authored_orders() {
    let (mut candidate, assets) = fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let original = &candidate.tunings[0];
    let second = TuningDefinition::new(
        mint(&mut batch),
        "Second definition".into(),
        original.scale().clone(),
        KeyboardMapping::new(
            mint(&mut batch),
            std::array::from_fn(|index| {
                original
                    .mapping()
                    .degree_at(MidiNote::new(u8::try_from(index).unwrap()).unwrap())
            }),
        ),
        original.reference_key(),
        original.reference_frequency(),
        None,
    )
    .unwrap();
    candidate.tunings.push(second);
    let patch = &mut candidate.instruments[0].patch.graph;
    patch.edges.push(GraphEdge {
        id: mint(&mut batch),
        from: GraphEndpoint {
            node: patch.nodes[0].id,
            port: port("out"),
        },
        to: GraphEndpoint {
            node: patch.nodes[1].id,
            port: port("cv"),
        },
    });
    let extra = amplifier(&mut batch);
    let channel = &mut candidate.instruments[0].channel;
    channel.insert_order.insert(0, extra.id);
    channel.inserts.nodes.push(extra);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let expected = candidate.clone().validate(&assets).unwrap();
    let mut reordered = candidate;
    reordered.instruments[0].patch.graph.nodes.reverse();
    reordered.instruments[0].patch.graph.edges.reverse();
    reordered.tunings.reverse();
    reordered.editor.layouts[0].nodes.reverse();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(
        serde_json::to_string(&reordered).unwrap(),
        serde_json::to_string(&expected).unwrap()
    );
    let mut tracks = expected.candidate();
    tracks.tracks.swap(0, 1);
    let tracks = tracks.validate(&assets).unwrap();
    assert_ne!(
        serde_json::to_string(&tracks).unwrap(),
        serde_json::to_string(&expected).unwrap()
    );
    assert_eq!(tracks.data().tracks[0].id(), expected.data().tracks[1].id());
    assert_eq!(tracks.data().editor, expected.data().editor);
    let mut chain = expected.candidate();
    chain.instruments[0].channel.insert_order.reverse();
    let chain = chain.validate(&assets).unwrap();
    assert_ne!(
        serde_json::to_string(&chain).unwrap(),
        serde_json::to_string(&expected).unwrap()
    );
    assert_eq!(
        chain.data().instruments[0].channel.inserts.nodes,
        expected.data().instruments[0].channel.inserts.nodes
    );
}

#[test]
fn root_asset_closure_failure_and_chain_order_errors_preserve_existing_document() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let before = serde_json::to_string(&document).unwrap();
    assert!(matches!(
        document.candidate().validate(&CanonicalAssets::default()),
        Err(DocumentError::Sampling(_))
    ));
    let mut invalid = document.candidate();
    let expected_graph = invalid.instruments[0].channel.inserts.id;
    let expected_node = invalid.instruments[0]
        .channel
        .inserts
        .nodes
        .iter()
        .map(|entry| entry.id)
        .min()
        .unwrap();
    invalid.instruments[0].channel.insert_order.clear();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::MissingOrderedEffect {graph,node}) if graph == expected_graph && node == expected_node
    ));
    let mut invalid = document.candidate();
    invalid
        .master
        .effect_order
        .push(invalid.master.effect_order[0]);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::InsertOrder)
    ));
    let mut invalid = document.candidate();
    let expected_graph = invalid.returns[0].effects.id;
    let expected_node = invalid.returns[0]
        .effects
        .nodes
        .iter()
        .map(|entry| entry.id)
        .min()
        .unwrap();
    invalid.returns[0].effect_order.clear();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::MissingOrderedEffect {graph,node}) if graph == expected_graph && node == expected_node
    ));
    let mut invalid = document.candidate();
    let Track::Instrument(track) = &mut invalid.tracks[0] else {
        panic!()
    };
    track.sends[0].target = invalid.master.id;
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::SendRole(_))
    ));
    assert_eq!(serde_json::to_string(&document).unwrap(), before);
}

fn object_paths(value: &Value, path: &str, result: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            result.push(path.into());
            for (key, child) in object {
                object_paths(child, &format!("{path}/{key}"), result);
            }
        }
        Value::Array(array) => {
            for (index, child) in array.iter().enumerate() {
                object_paths(child, &format!("{path}/{index}"), result);
            }
        }
        _ => {}
    }
}

#[test]
fn every_populated_root_object_rejects_unknown_and_missing_fields() {
    let (candidate, _) = fixture();
    let complete = serde_json::to_value(candidate).unwrap();
    let mut paths = vec![];
    object_paths(&complete, "", &mut paths);
    assert!(paths.len() > 70);
    for path in paths {
        let object = complete.pointer(&path).unwrap().as_object().unwrap();
        for field in object.keys() {
            let mut missing = complete.clone();
            missing
                .pointer_mut(&path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(
                serde_json::from_value::<ProjectCandidate>(missing).is_err(),
                "missing {path}/{field}"
            );
        }
        let mut unknown = complete.clone();
        unknown
            .pointer_mut(&path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), json!(1));
        assert!(
            serde_json::from_value::<ProjectCandidate>(unknown).is_err(),
            "unknown field {path}"
        );
    }
}

#[test]
fn exact_json_scalars_reach_nested_enums_without_lossy_buffering() {
    let (candidate, assets) = fixture();
    let encoded = serde_json::to_string(&candidate).unwrap();
    for (needle, replacement) in [
        (r#""volume":0.25"#, r#""volume":1.0000000000000001"#),
        (
            r#""start_offset":0.125"#,
            r#""start_offset":1.0000000000000001"#,
        ),
        (r#""pulse_width":0.3"#, r#""pulse_width":-1e-400"#),
        (r#""pan":-0.3"#, r#""pan":-1.0000000000000001"#),
        (r#""default_glide":0.2"#, r#""default_glide":-1e-400"#),
    ] {
        assert!(encoded.contains(needle), "{needle}");
        let invalid = encoded.replacen(needle, replacement, 1);
        assert!(
            serde_json::from_str::<ProjectCandidate>(&invalid).is_err(),
            "{replacement}"
        );
    }
    let restored: ProjectCandidate = serde_json::from_str(&encoded).unwrap();
    let _document = restored.validate(&assets).unwrap();
}

#[test]
fn strict_values_preserve_case_bits_and_physical_units_without_host_clamping() {
    for name in ["cutoff", "_local", "UpperCase2"] {
        assert_eq!(key(name).as_str(), name);
        assert_eq!(port(name).as_str(), name);
    }
    for name in ["", "1key", "two words", "node.key", "bad-key", "å"] {
        assert!(ParameterKey::try_from(name.to_owned()).is_err());
    }
    for invalid in ["0", r#""01""#, r#""+1""#, r#""18446744073709551616""#] {
        assert!(serde_json::from_str::<ProjectSeed>(invalid).is_err());
    }
    assert_eq!(
        serde_json::from_str::<ProjectSeed>(r#""0""#).unwrap(),
        ProjectSeed::new(0)
    );
    assert!(serde_json::from_str::<VoiceLimit>("0").is_err());
    assert_eq!(VoiceLimit::try_from(u32::MAX).unwrap().as_u32(), u32::MAX);
    assert!(serde_json::from_str::<GlideTime>("-0.1").is_err());
    assert!(serde_json::from_str::<Frequency>("0").is_err());
    assert!(serde_json::from_str::<CurveStrength>("-128").is_err());
    assert_eq!(
        serde_json::from_str::<CurveStrength>("127")
            .unwrap()
            .as_i8(),
        127
    );
    let negative = gain(-0.0);
    assert_eq!(negative, gain(0.0));
    assert_eq!(
        serde_json::from_str::<LinearGain>(&serde_json::to_string(&negative).unwrap()).unwrap(),
        negative
    );
    assert!(Gain::new(f32::NAN).is_err());
    assert!(Pan::try_from(f32::INFINITY).is_err());
    assert_eq!(
        serde_json::from_str::<Pan>("-0")
            .unwrap()
            .as_f32()
            .to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        serde_json::from_str::<LinearGain>("-0e999999999999999999999").unwrap(),
        negative
    );
}

#[test]
fn target_ownership_points_and_candidate_identity_bounds_are_checked() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let mut invalid = document.candidate();
    let Track::Instrument(track) = &mut invalid.tracks[0] else {
        panic!()
    };
    track.automation.push(TrackAutomationLane {
        id: document.data().automation[0].id,
        target: TrackLaneTarget::ThisTarget(key("volume").into()),
        points: points(),
    });
    invalid.automation.remove(0);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Automation(_))
    ));
    let mut invalid = document.candidate();
    invalid.automation[0].points[1].at = SongTick::new(0);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Automation(_))
    ));
    let mut invalid = document.candidate();
    let duplicate = invalid.editor.layouts[0].nodes[0].clone();
    invalid.editor.layouts[0].nodes.push(duplicate);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::DuplicateNodeLayout)
    ));
    let mut invalid = document.candidate();
    invalid.editor.layouts[0].groups[0].id = GroupId::try_from(u64::MAX).unwrap();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Identity(
            IdentityTableError::BeyondHighWater(_)
        ))
    ));
}

fn numeric_string_paths(value: &Value, path: &str, result: &mut Vec<String>) {
    match value {
        Value::String(value) if value.parse::<EntityOrdinal>().is_ok() => {
            if !path.ends_with("/id") && path != "/seed" && path != "/allocation/high_water" {
                result.push(path.into());
            }
        }
        Value::Object(object) => {
            for (key, child) in object {
                numeric_string_paths(child, &format!("{path}/{key}"), result);
            }
        }
        Value::Array(array) => {
            for (index, child) in array.iter().enumerate() {
                numeric_string_paths(child, &format!("{path}/{index}"), result);
            }
        }
        _ => {}
    }
}

#[test]
fn every_populated_reference_field_participates_in_complete_root_validation() {
    let (mut candidate, assets) = fixture();
    // Populate branches absent from the basic fixture: absolute track-owned
    // targets, channel sidechain taps, and return sends. Musical topology
    // qualification (including cycles) is compiler work, not an entity census.
    let id = candidate.automation.remove(0).id;
    let node_id = candidate.instruments[0].patch.graph.nodes[0].id;
    let Track::Instrument(track) = &mut candidate.tracks[0] else {
        panic!()
    };
    track.automation.push(TrackAutomationLane {
        id,
        target: TrackLaneTarget::Absolute(AbsoluteTarget {
            owner: TargetOwner::Node(node_id),
            parameter: key("frequency").into(),
        }),
        points: points(),
    });
    candidate.instruments[0].performance.sidechain = Some(AudioTap {
        owner: AudioTapOwner::Channel(candidate.instruments[0].channel.id),
        position: TapPosition::PreFader,
    });
    let return_id = candidate.returns[0].id;
    candidate.returns[0].sends.push(ReturnSend {
        target: return_id,
        level: unit(0.25),
        enabled: false,
    });
    let document = candidate.validate(&assets).unwrap();
    let value = serde_json::to_value(&document).unwrap();
    let mut paths = vec![];
    // The controlled fixture has no numeric free-text strings: all canonical
    // positive decimal strings outside declared IDs/allocation/seed are refs.
    // This is a fixture coverage oracle, never a production reference parser.
    numeric_string_paths(&value, "", &mut paths);
    assert!(paths.len() >= 30, "{paths:?}");
    for path in paths {
        let mut invalid = value.clone();
        *invalid.pointer_mut(&path).unwrap() = json!(u64::MAX.to_string());
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::Missing(_),
                    ..
                })
            ),
            "unvisited reference: {path}"
        );
    }
}

#[test]
fn explicit_reference_absence_is_retained_without_inventing_an_owner() {
    let (mut candidate, assets) = fixture();
    candidate.seed = None;
    candidate.editor.focused_instrument = None;
    candidate.instruments[0].performance.sidechain = None;
    candidate.instruments[0].performance.glide_override = None;
    candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
    let Track::Instrument(track) = &mut candidate.tracks[0] else {
        panic!()
    };
    track.instrument = None;
    let Track::Automation(track) = &mut candidate.tracks[2] else {
        panic!()
    };
    track.target = None;
    let document = candidate.validate(&assets).unwrap();
    let encoded = serde_json::to_string(&document).unwrap();
    let restored = serde_json::from_str::<ProjectCandidate>(&encoded)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(serde_json::to_string(&restored).unwrap(), encoded);
    assert_eq!(restored.data().editor.focused_instrument, None);
    assert_eq!(restored.data().seed, None);
    assert!(matches!(
        restored.data().instruments[0].performance.tuning,
        TuningSelection::ProjectDefault {}
    ));
}

#[test]
fn sends_and_editor_intent_have_unambiguous_reference_keys() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let mut invalid = document.candidate();
    let Track::Instrument(track) = &mut invalid.tracks[0] else {
        panic!()
    };
    let mut duplicate = track.sends[0].clone();
    duplicate.enabled = true;
    duplicate.pre_fader = !duplicate.pre_fader;
    track.sends.push(duplicate);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::DuplicateSend { .. })
    ));
    let mut invalid = document.candidate();
    let target = invalid.returns[0].id;
    invalid.returns[0].sends = vec![
        ReturnSend {
            target,
            level: unit(0.25),
            enabled: false,
        },
        ReturnSend {
            target,
            level: unit(0.5),
            enabled: true,
        },
    ];
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::DuplicateSend { .. })
    ));
    let mut invalid = document.candidate();
    let authority = AllocationAuthority::open(invalid.allocation.clone());
    let mut batch = authority.begin();
    let mut duplicate = invalid.editor.layouts[0].clone();
    duplicate.id = mint(&mut batch);
    duplicate.groups.clear();
    duplicate.nodes[0].position = position(1234.0);
    invalid.editor.layouts.push(duplicate);
    invalid.allocation = batch.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::DuplicateGraphLayout(_))
    ));
    for field in ["members", "inputs", "outputs"] {
        let mut invalid = document.candidate();
        let group = &mut invalid.editor.layouts[0].groups[0];
        match field {
            "members" => group.members.push(group.members[0]),
            "inputs" => {
                let mut port = group.inputs[0].clone();
                port.label = "Other display label".into();
                group.inputs.push(port);
            }
            "outputs" => {
                let mut port = group.outputs[0].clone();
                port.label = "Other display label".into();
                group.outputs.push(port);
            }
            _ => unreachable!(),
        }
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::DuplicateGroupReference)
            ),
            "{field}"
        );
    }
}

#[test]
fn volumes_and_durations_are_unipolar_with_canonical_zero() {
    assert!(Gain::new(f32::NEG_INFINITY).is_err());
    for raw in [-3.0, -0.01] {
        assert!(LinearGain::try_from(Gain::new(raw).unwrap()).is_err());
    }
    for text in ["-3", "-0.1", "-1e-400"] {
        assert!(serde_json::from_str::<LinearGain>(text).is_err());
    }
    for text in ["-0", "-0.0", "-0e999999999999999999999"] {
        let gain: LinearGain = serde_json::from_str(text).unwrap();
        let time: GlideTime = serde_json::from_str(text).unwrap();
        assert_eq!(gain.as_gain().as_f32().to_bits(), 0.0_f32.to_bits());
        assert_eq!(time.as_seconds().as_f32().to_bits(), 0.0_f32.to_bits());
    }
    let time = GlideTime::try_from(Seconds::new(-0.0).unwrap()).unwrap();
    assert_eq!(time.as_seconds().as_f32().to_bits(), 0.0_f32.to_bits());
    let (candidate, _) = fixture();
    let encoded = serde_json::to_string(&candidate).unwrap();
    let needle = r#""volume":0.9"#;
    assert!(encoded.contains(needle));
    let invalid = encoded.replacen(needle, r#""volume":1.0000000000000001"#, 1);
    assert!(serde_json::from_str::<ProjectCandidate>(&invalid).is_err());
    let fm = BipolarAmount::try_from(-0.75).unwrap();
    assert_eq!(fm.as_bipolar().as_f32(), -0.75);
    assert!(serde_json::from_str::<BipolarAmount>("-1.0000000000000001").is_err());
    assert!(serde_json::from_str::<UnisonVoiceCount>("0").is_err());
}

#[test]
fn group_presentation_is_exclusive_and_exposes_only_its_own_members() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let mut invalid = document.candidate();
    let authority = AllocationAuthority::open(invalid.allocation.clone());
    let mut batch = authority.begin();
    let mut second = invalid.editor.layouts[0].groups[0].clone();
    second.id = mint(&mut batch);
    second.position = position(999.0);
    second.collapsed = !second.collapsed;
    second.members.truncate(1);
    second.inputs.clear();
    second.outputs.clear();
    invalid.editor.layouts[0].groups.push(second);
    invalid.allocation = batch.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::GroupMembershipConflict(_))
    ));
    let outside = document.data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|node| {
            !document.data().editor.layouts[0].groups[0]
                .members
                .contains(&node.id)
        })
        .unwrap()
        .id;
    for input in [true, false] {
        let mut invalid = document.candidate();
        let group = &mut invalid.editor.layouts[0].groups[0];
        if input {
            group.inputs[0].node = outside;
        } else {
            group.outputs[0].node = outside;
        }
        assert!(
            matches!(invalid.validate(&assets), Err(DocumentError::ExposedPortNotMember { node, .. }) if node == outside)
        );
    }
}

#[test]
fn neutral_pattern_storage_order_is_independent_from_authored_tie_order() {
    let (candidate, assets) = fixture();
    let mut reordered = candidate.clone();
    reordered.patterns[0].notes.reverse();
    let original = candidate.validate(&assets).unwrap();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(original, reordered);
    let pattern = &original.data().patterns[0];
    assert_eq!(pattern.length.as_u64(), 960);
    assert!(pattern.notes.iter().all(|note| note.start.as_u64() == 1920));
    assert_eq!(pattern.notes[0].duration, Some(TickSpan::new(0)));
    assert_eq!(pattern.notes[1].duration, None);
    assert_eq!(pattern.note_order[0], pattern.notes[1].id);
    let mut changed_order = original.candidate();
    changed_order.patterns[0].note_order.reverse();
    assert_ne!(changed_order.validate(&assets).unwrap(), original);
    for order in [vec![], vec![pattern.notes[0].id; 2]] {
        let mut invalid = original.candidate();
        invalid.patterns[0].note_order = order;
        assert!(matches!(
            invalid.validate(&assets),
            Err(DocumentError::Pattern(PatternError::NoteOrder))
        ));
    }
    let mut invalid = original.candidate();
    invalid.patterns[0].notes[0].start = ClipTick::new(u64::MAX);
    invalid.patterns[0].notes[0].duration = Some(TickSpan::new(1));
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Pattern(PatternError::Note(
            NoteError::EndOverflow
        )))
    ));
}

fn timeline_fixture() -> (ProjectCandidate, CanonicalAssets) {
    timeline_fixture_with_allocation(AllocationState::new(ProjectNamespace::from_bytes([7; 16])))
}
fn timeline_fixture_with_allocation(
    allocation: AllocationState,
) -> (ProjectCandidate, CanonicalAssets) {
    let (candidate, assets) = fixture_with_allocation(allocation);
    add_timeline_fixture(candidate, assets)
}
fn add_timeline_fixture(
    mut candidate: ProjectCandidate,
    assets: CanonicalAssets,
) -> (ProjectCandidate, CanonicalAssets) {
    use synth_project_v2::timeline::*;
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let slot = mint(&mut batch);
    candidate.patterns[0].node_slots = vec![NodeBindingSlot {
        id: slot,
        name: "Tone".into(),
    }];
    candidate.patterns[0].automation = vec![ClipLane {
        id: mint(&mut batch),
        target: RelativeTarget::Node {
            slot,
            parameter: key("frequency").into(),
        },
        points: vec![ClipPoint {
            at: ClipTick::new(2000),
            value: unit(0.5),
            curve: AutomationCurve::Step,
        }],
    }];
    let clip_slot = mint(&mut batch);
    let clip = AutomationClip {
        id: mint(&mut batch),
        name: "Reusable automation".into(),
        description: "Relative paths".into(),
        length: ClipLength::try_from(960).unwrap(),
        node_slots: vec![NodeBindingSlot {
            id: clip_slot,
            name: "Tone".into(),
        }],
        lanes: [
            RelativeTarget::ThisTrackPerformanceMix(MixParameter::Volume),
            RelativeTarget::ThisSourceChannelMix(MixParameter::Pan),
            RelativeTarget::ThisSourceInstanceTrim,
            RelativeTarget::ThisSourcePatchTrim,
            RelativeTarget::ThisTarget(key("start_offset").into()),
            RelativeTarget::Node {
                slot: clip_slot,
                parameter: key("level").into(),
            },
        ]
        .into_iter()
        .map(|target| ClipLane {
            id: mint(&mut batch),
            target,
            points: vec![],
        })
        .collect(),
    };
    let node = candidate.instruments[0].patch.graph.nodes[0].id;
    candidate.placements = vec![
        Placement::Pattern(PatternPlacement {
            id: mint(&mut batch),
            pattern: candidate.patterns[0].id,
            track: candidate.tracks[0].id(),
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Repeat,
            transpose: Transpose::try_from(Semitones::new(2.0).unwrap()).unwrap(),
            gain: gain(0.5),
            node_bindings: vec![NodeBinding {
                slot,
                node: Some(node),
            }],
        }),
        Placement::Automation(AutomationPlacement {
            id: mint(&mut batch),
            clip: clip.id,
            track: candidate.tracks[0].id(),
            start: SongTick::new(960),
            length_override: Some(TickSpan::new(0)),
            loop_mode: LoopMode::Clip,
            node_bindings: vec![NodeBinding {
                slot: clip_slot,
                node: Some(node),
            }],
        }),
        Placement::Automation(AutomationPlacement {
            id: mint(&mut batch),
            clip: clip.id,
            track: candidate.tracks[2].id(),
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Repeat,
            node_bindings: vec![NodeBinding {
                slot: clip_slot,
                node: None,
            }],
        }),
    ];
    candidate.automation_clips = vec![clip];
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    (candidate, assets)
}

#[test]
fn relative_targets_resolve_only_their_explicit_placement_context() {
    use synth_project_v2::timeline::*;
    let (candidate, assets) = timeline_fixture();
    let document = candidate.validate(&assets).unwrap();
    let data = document.data();
    let placement = data.placements[1].id();
    let lanes = &data.automation_clips[0].lanes;
    let instrument = &data.instruments[0];
    let expected = [
        ResolvedClipTarget::TrackMix {
            track: data.tracks[0].id(),
            parameter: MixParameter::Volume,
        },
        ResolvedClipTarget::ChannelMix {
            channel: instrument.channel.id,
            parameter: MixParameter::Pan,
        },
        ResolvedClipTarget::InstanceTrim(instrument.id),
        ResolvedClipTarget::PatchTrim(instrument.patch.id),
    ];
    for (lane, expected) in lanes.iter().zip(expected) {
        assert_eq!(
            document.resolve_clip_target(placement, lane.id).unwrap(),
            ClipTargetResolution::Resolved(expected)
        );
    }
    assert_eq!(
        document
            .resolve_clip_target(placement, lanes[4].id)
            .unwrap(),
        ClipTargetResolution::Unavailable(BindingUnavailable::NoTrackTarget)
    );
    let control_placement = data.placements[2].id();
    let Track::Automation(track) = &data.tracks[2] else {
        panic!()
    };
    assert_eq!(
        document
            .resolve_clip_target(control_placement, lanes[4].id)
            .unwrap(),
        ClipTargetResolution::Resolved(ResolvedClipTarget::BoundTarget {
            owner: track.target.clone().unwrap(),
            parameter: key("start_offset").into()
        })
    );
    assert_eq!(
        document
            .resolve_clip_target(control_placement, lanes[0].id)
            .unwrap(),
        ClipTargetResolution::Unavailable(BindingUnavailable::NotInstrumentTrack)
    );
    assert_eq!(
        document.resolve_clip_target(placement, data.patterns[0].automation[0].id),
        Err(BindingLookupError::Lane)
    );
    let mut unbound = document.candidate();
    let Track::Instrument(track) = &mut unbound.tracks[0] else {
        panic!()
    };
    track.instrument = None;
    let unbound = unbound.validate(&assets).unwrap();
    assert!(matches!(
        unbound.resolve_clip_target(placement, lanes[2].id).unwrap(),
        ClipTargetResolution::Unavailable(BindingUnavailable::NoInstrument)
    ));
    // Track mix remains available without an instrument; no dummy source is created.
    assert!(matches!(
        unbound.resolve_clip_target(placement, lanes[0].id).unwrap(),
        ClipTargetResolution::Resolved(ResolvedClipTarget::TrackMix { .. })
    ));
}

#[test]
fn placement_bindings_are_total_owned_maps_and_unavailable_nodes_are_never_guessed() {
    use synth_project_v2::timeline::*;
    let (candidate, assets) = timeline_fixture();
    let document = candidate.validate(&assets).unwrap();
    let mut invalid = document.candidate();
    let Placement::Pattern(placement) = &mut invalid.placements[0] else {
        panic!()
    };
    placement.node_bindings.clear();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Timeline(TimelineError::Bindings))
    ));
    let mut invalid = document.candidate();
    let Placement::Pattern(placement) = &mut invalid.placements[0] else {
        panic!()
    };
    placement
        .node_bindings
        .push(placement.node_bindings[0].clone());
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Timeline(TimelineError::Bindings))
    ));
    let mut invalid = document.candidate();
    let Placement::Pattern(placement) = &mut invalid.placements[0] else {
        panic!()
    };
    placement.node_bindings[0].slot = invalid.automation_clips[0].node_slots[0].id;
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference { .. })
    ));
    let mut unavailable = document.candidate();
    let bus_node = unavailable.master.effects.nodes[0].id;
    let Placement::Pattern(placement) = &mut unavailable.placements[0] else {
        panic!()
    };
    placement.node_bindings[0].node = Some(bus_node);
    let unavailable = unavailable.validate(&assets).unwrap();
    assert!(
        matches!(unavailable.resolve_clip_target(unavailable.data().placements[0].id(), unavailable.data().patterns[0].automation[0].id).unwrap(), ClipTargetResolution::Unavailable(BindingUnavailable::DifferentSourceOwner { node, .. }) if node == bus_node)
    );
    let mut unassigned = document.candidate();
    let Placement::Pattern(placement) = &mut unassigned.placements[0] else {
        panic!()
    };
    placement.node_bindings[0].node = None;
    let unassigned = unassigned.validate(&assets).unwrap();
    assert!(matches!(
        unassigned
            .resolve_clip_target(
                unassigned.data().placements[0].id(),
                unassigned.data().patterns[0].automation[0].id
            )
            .unwrap(),
        ClipTargetResolution::Unavailable(BindingUnavailable::UnassignedNodeSlot(_))
    ));
}

#[test]
fn every_timeline_reference_is_censused_and_time_extents_do_not_saturate() {
    use synth_project_v2::timeline::*;
    let (candidate, assets) = timeline_fixture();
    let document = candidate.validate(&assets).unwrap();
    let value = serde_json::to_value(&document).unwrap();
    let mut paths = vec![];
    for section in ["patterns", "automation_clips", "placements"] {
        numeric_string_paths(&value[section], &format!("/{section}"), &mut paths);
    }
    assert!(paths.len() >= 10);
    for path in paths {
        let mut invalid = value.clone();
        *invalid.pointer_mut(&path).unwrap() = json!(u64::MAX.to_string());
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::Missing(_),
                    ..
                })
            ),
            "{path}"
        );
    }
    let mut invalid = document.candidate();
    let Placement::Pattern(placement) = &mut invalid.placements[0] else {
        panic!()
    };
    placement.start = SongTick::new(u64::MAX);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Timeline(TimelineError::EndOverflow))
    ));
    let mut invalid = document.candidate();
    let Placement::Pattern(placement) = &mut invalid.placements[0] else {
        panic!()
    };
    placement.track = invalid.tracks[2].id();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Timeline(TimelineError::TrackKind))
    ));
    let mut invalid = document.candidate();
    let duplicate = invalid.patterns[0].automation[0].points[0].clone();
    invalid.patterns[0].automation[0].points.push(duplicate);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Pattern(PatternError::Automation(
            TimelineError::PointOrder
        )))
    ));
}

#[test]
fn one_pattern_can_bind_two_instruments_without_capture_or_retargeting() {
    use synth_project_v2::timeline::*;
    let (mut candidate, assets) = timeline_fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut second = candidate.instruments[0].clone();
    second.id = mint(&mut batch);
    second.patch.id = mint(&mut batch);
    second.patch.graph = graph(&mut batch);
    second.channel.id = mint(&mut batch);
    second.channel.inserts = graph(&mut batch);
    second.channel.insert_order = second
        .channel
        .inserts
        .nodes
        .iter()
        .map(|node| node.id)
        .collect();
    let second_node = second.patch.graph.nodes[0].id;
    let second_id = second.id;
    candidate.instruments.push(second);
    let Track::Instrument(track) = &mut candidate.tracks[1] else {
        panic!()
    };
    track.instrument = Some(second_id);
    let Placement::Pattern(first) = &candidate.placements[0] else {
        panic!()
    };
    let mut second = first.clone();
    second.id = mint(&mut batch);
    second.track = candidate.tracks[1].id();
    second.node_bindings[0].node = Some(second_node);
    let second_placement_id = second.id;
    candidate.placements.push(Placement::Pattern(second));
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let lane = document.data().patterns[0].automation[0].id;
    assert_eq!(
        document
            .resolve_clip_target(second_placement_id, lane)
            .unwrap(),
        ClipTargetResolution::Resolved(ResolvedClipTarget::Node {
            node: second_node,
            parameter: key("frequency").into()
        })
    );
    let mut rebound = document.candidate();
    let Track::Instrument(track) = &mut rebound.tracks[0] else {
        panic!()
    };
    track.instrument = Some(second_id);
    let rebound = rebound.validate(&assets).unwrap();
    assert!(
        matches!(rebound.resolve_clip_target(rebound.data().placements[0].id(), lane).unwrap(), ClipTargetResolution::Unavailable(BindingUnavailable::DifferentSourceOwner { instrument, .. }) if instrument == second_id)
    );
    assert_eq!(rebound.data().patterns, document.data().patterns);
    assert_ne!(
        document.resolve_clip_target(document.data().placements[0].id(), lane),
        rebound.resolve_clip_target(rebound.data().placements[0].id(), lane)
    );
    let mut reordered = document.candidate();
    reordered.instruments.reverse();
    reordered.patterns[0].notes.reverse();
    reordered.placements.reverse();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(
        reordered.resolve_clip_target(second_placement_id, lane),
        document.resolve_clip_target(second_placement_id, lane)
    );
}

#[test]
fn transport_and_editor_intent_are_checked_without_host_timing_or_grid_clamping() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(document.data().transport.default_tempo.as_f64(), 120.0);
    assert_eq!(
        document.data().transport.tempo_changes[0].bpm.as_f64(),
        90.0
    );
    assert_eq!(
        document.data().transport.tempo_changes[0].shape,
        TempoShape::LinearPeriod
    );
    assert!(!document.data().transport.loop_region.unwrap().enabled);
    let lanes = &document.data().editor.note_lanes;
    assert_eq!(lanes[0].lane.as_u8(), 0);
    assert_eq!(lanes[1].lane.as_u8(), 255);
    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::from_bits(1)] {
        assert!(TempoBpm::try_from(invalid).is_err());
    }
    assert!(TempoBpm::try_from(f64::MAX).is_ok());
    assert!(BeatDenominator::try_from(3).is_ok());
    assert!(BeatDenominator::try_from(0).is_err());
    let mut invalid = document.candidate();
    invalid.transport.tempo_changes[1].at = SongTick::new(0);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Transport(TransportError::ChangeOrder))
    ));
    let mut invalid = document.candidate();
    invalid.transport.loop_region.as_mut().unwrap().end = SongTick::new(0);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Transport(TransportError::LoopOrder))
    ));
    let mut invalid = document.candidate();
    invalid.transport.sections[0].start = SongTick::new(u64::MAX);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Transport(TransportError::SectionOverflow))
    ));
    let mut invalid = document.candidate();
    invalid.editor.note_lanes.push(invalid.editor.note_lanes[0]);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::DuplicateNoteLane)
    ));
    let mut invalid = document.candidate();
    invalid.editor.row_grid.ticks_per_row = u64::MAX.try_into().unwrap();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::EditorGridOverflow)
    ));
    let mut changed = document.candidate();
    changed.editor.note_lanes.clear();
    changed.editor.row_grid.rows = 1.try_into().unwrap();
    assert_eq!(
        changed.validate(&assets).unwrap().data().patterns,
        document.data().patterns
    );
}

#[test]
fn all_timeline_objects_reject_unknown_and_missing_fields() {
    let (candidate, _) = timeline_fixture();
    let complete = serde_json::to_value(candidate).unwrap();
    let mut paths = vec![];
    for section in [
        "patterns",
        "automation_clips",
        "placements",
        "transport",
        "editor",
    ] {
        object_paths(&complete[section], &format!("/{section}"), &mut paths);
    }
    for path in paths {
        let object = complete.pointer(&path).unwrap().as_object().unwrap();
        for field in object.keys() {
            let mut missing = complete.clone();
            missing
                .pointer_mut(&path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(
                serde_json::from_value::<ProjectCandidate>(missing).is_err(),
                "missing {path}/{field}"
            );
        }
        let mut unknown = complete.clone();
        unknown
            .pointer_mut(&path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), json!(1));
        assert!(
            serde_json::from_value::<ProjectCandidate>(unknown).is_err(),
            "unknown {path}"
        );
    }
}

#[test]
fn track_pitch_is_relative_performance_and_dead_pattern_targets_are_rejected() {
    use synth_project_v2::timeline::*;
    let (mut candidate, assets) = timeline_fixture();
    candidate.patterns[0].automation[0].target = RelativeTarget::ThisTrackPitch;
    let document = candidate.validate(&assets).unwrap();
    let placement = document.data().placements[0].id();
    let lane = document.data().patterns[0].automation[0].id;
    assert_eq!(
        document.resolve_clip_target(placement, lane).unwrap(),
        ClipTargetResolution::Resolved(ResolvedClipTarget::TrackPitch(
            document.data().tracks[0].id()
        ))
    );
    let mut invalid = document.candidate();
    invalid.patterns[0].automation[0].target = RelativeTarget::ThisTarget(key("frequency").into());
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Pattern(PatternError::Automation(
            TimelineError::PatternTarget
        )))
    ));
    let mut invalid = document.candidate();
    invalid.automation_clips[0].lanes[1].target =
        invalid.automation_clips[0].lanes[0].target.clone();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Timeline(TimelineError::DuplicateTarget))
    ));
    let mut invalid = document.candidate();
    let authority = AllocationAuthority::open(invalid.allocation.clone());
    let mut batch = authority.begin();
    let mut duplicate = invalid.patterns[0].automation[0].clone();
    duplicate.id = mint(&mut batch);
    invalid.patterns[0].automation.push(duplicate);
    invalid.allocation = batch.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Pattern(PatternError::Automation(
            TimelineError::DuplicateTarget
        )))
    ));
    // Resolve an actual concrete node through the reusable automation clip too.
    let node_lane = document.data().automation_clips[0].lanes[5].id;
    let Placement::Automation(p) = &document.data().placements[1] else {
        panic!()
    };
    assert_eq!(
        document.resolve_clip_target(p.id, node_lane).unwrap(),
        ClipTargetResolution::Resolved(ResolvedClipTarget::Node {
            node: p.node_bindings[0].node.unwrap(),
            parameter: key("level").into()
        })
    );
}

#[test]
fn timeline_kind_and_owned_reference_controls_reject_existing_foreign_entities() {
    let (candidate, assets) = timeline_fixture();
    let value = serde_json::to_value(&candidate).unwrap();
    for path in [
        "/placements/0/pattern/pattern",
        "/placements/0/pattern/track",
        "/placements/0/pattern/node_bindings/0/node",
        "/placements/0/pattern/node_bindings/0/slot",
        "/placements/1/automation/clip",
        "/patterns/0/note_order/0",
        "/patterns/0/automation/0/target/node/slot",
        "/editor/note_lanes/0/note",
    ] {
        let mut invalid = value.clone();
        *invalid.pointer_mut(path).unwrap() =
            json!(candidate.instruments[0].id.as_u64().to_string());
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::KindMismatch { .. },
                    ..
                })
            ),
            "{path}"
        );
    }
    let mut invalid = candidate.clone();
    let authority = AllocationAuthority::open(invalid.allocation.clone());
    let mut batch = authority.begin();
    let note_id = mint(&mut batch);
    let mut note = invalid.patterns[0].notes[0].clone();
    note.id = note_id;
    invalid.patterns.push(Pattern {
        id: mint(&mut batch),
        name: "Other pattern".into(),
        description: String::new(),
        length: ClipLength::try_from(960).unwrap(),
        notes: vec![note],
        note_order: vec![note_id],
        automation: vec![],
        node_slots: vec![],
        note_graph: None,
    });
    invalid.patterns[0].note_order[0] = note_id;
    invalid.allocation = batch.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
    let mut invalid = candidate;
    let synth_project_v2::timeline::RelativeTarget::Node { slot, .. } =
        &mut invalid.patterns[0].automation[0].target
    else {
        panic!()
    };
    *slot = invalid.automation_clips[0].node_slots[0].id;
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
}

#[test]
fn outgoing_period_ramps_baseline_zero_override_and_trailing_hold_are_explicit() {
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let outgoing = document.tempo_segment_at(SongTick::new(0));
    assert_eq!(outgoing.initial.as_f64(), 90.0);
    assert_eq!(outgoing.final_tempo.as_f64(), 180.0);
    assert_eq!(outgoing.end, Some(SongTick::new(1920)));
    assert_eq!(outgoing.shape, TempoShape::LinearPeriod);
    assert_eq!(document.tempo_segment_at(SongTick::new(1919)), outgoing);
    let mut changed = document.candidate();
    changed.transport.tempo_changes[1].shape = TempoShape::LinearPeriod;
    let changed = changed.validate(&assets).unwrap();
    let trailing = changed.tempo_segment_at(SongTick::new(1920));
    assert_eq!(trailing.shape, TempoShape::Step);
    assert_eq!(trailing.initial, trailing.final_tempo);
    assert_eq!(trailing.end, None);
    let mut changed = document.candidate();
    changed.transport.tempo_changes[0].at = SongTick::new(100);
    let changed = changed.validate(&assets).unwrap();
    let baseline = changed.tempo_segment_at(SongTick::new(0));
    assert_eq!(baseline.initial.as_f64(), 120.0);
    assert_eq!(baseline.final_tempo.as_f64(), 120.0);
    assert_eq!(baseline.end, Some(SongTick::new(100)));
    assert_eq!(baseline.shape, TempoShape::Step);
}

#[test]
fn section_lengths_are_positive_and_chronological_order_preserves_equal_start_occurrences() {
    let (mut candidate, assets) = fixture();
    assert!(SectionLength::try_from(0).is_err());
    assert!(serde_json::from_str::<SectionLength>("0").is_err());
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let original = candidate.transport.sections[0].clone();
    let mut first = original.clone();
    first.id = mint(&mut batch);
    first.start = SongTick::new(960);
    let mut second = first.clone();
    second.id = mint(&mut batch);
    candidate.transport.sections = vec![first.clone(), second.clone(), original.clone()];
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        document.data().transport.sections,
        vec![original, first, second]
    );
}

fn note_grid_fixture() -> (ProjectCandidate, CanonicalAssets) {
    let (candidate, assets) = fixture();
    add_note_grid_fixture(candidate, assets)
}
fn add_note_grid_fixture(
    mut candidate: ProjectCandidate,
    assets: CanonicalAssets,
) -> (ProjectCandidate, CanonicalAssets) {
    use synth_project_v2::note_grid::*;
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let id = mint(&mut batch);
    let configurations = [
        r#"{"scale_quantize":{"root":0,"mask":4095}}"#,
        r#"{"chord":{"selection":"all","intervals":[0,4,7],"strum":0,"direction":"up"}}"#,
        r#"{"arpeggiator":{"mode":"custom","rate":{"ticks":40},"octaves":2,"gate":0.75,"swing":0.2,"velocity":"ramp_up","latch":true,"legato":true,"continuous_phase":true,"custom":[0,7,12]}}"#,
        r#"{"humanize":{"velocity":0.1,"gate":0.2,"seed":"18446744073709551615"}}"#,
        r#"{"euclidean":{"steps":16,"pulses":4,"rotation":2,"step_length":240,"pitch":60,"velocity":0.7}}"#,
        r#"{"probability_gate":{"probability":0.5,"seed":"123"}}"#,
        r#"{"note_lfo":{"shape":"triangle","period":960,"phase":0.25,"depth":0.8}}"#,
        r#"{"step_lfo":{"steps":[1.0,0.2,0.5],"step_length":120}}"#,
        r#"{"envelope":{"attack":0,"decay":480,"peak":0.9,"trigger":"source_onset"}}"#,
        r#"{"script":{"source":"This is deliberately not compiled at document validation."}}"#,
        r#"{"delay":{"version":2,"delay":7680,"repeats":16,"feedback":0.5}}"#,
        r#"{"ratchet":{"step_length":120,"count":32,"decay":0.5}}"#,
    ];
    let nodes: Vec<_> = configurations
        .iter()
        .map(|text| NoteGridNode {
            id: mint(&mut batch),
            description: "Authored explanation".into(),
            config: serde_json::from_str(text).unwrap(),
        })
        .collect();
    let mut edges = vec![];
    // Explicit chain plus three modulation sources; the unused Euclidean node
    // remains data, rather than being selected as a second stream by ID order.
    let chain = [0, 1, 2, 3, 5, 9, 10, 11];
    for pair in chain.windows(2) {
        edges.push(NoteGridEdge {
            id: mint(&mut batch),
            from: nodes[pair[0]].id,
            to: nodes[pair[1]].id,
            signal: NoteSignal::Notes,
            input: NoteInput::Notes,
        });
    }
    for (source, destination, signal, input) in [
        (6, 5, NoteSignal::Value, "threshold"),
        (7, 9, NoteSignal::Gate, "in1"),
        (8, 9, NoteSignal::Value, "in4"),
    ] {
        edges.push(NoteGridEdge {
            id: mint(&mut batch),
            from: nodes[source].id,
            to: nodes[destination].id,
            signal,
            input: NoteInput::Control(port(input)),
        });
    }
    let output = NoteGridOutput::Node(nodes[11].id);
    candidate.editor.layouts.push(GraphLayout {
        version: synth_project_v2::editor::EditorLayoutVersion,
        id: mint(&mut batch),
        scope: synth_project_v2::editor::EditorLayoutScope::Graph { graph: id },
        nodes: vec![NodeLayout {
            node: nodes[0].id,
            position: position(42.0),
        }],
        groups: vec![],
        viewport: None,
    });
    candidate.note_graphs = vec![NoteGrid {
        id,
        name: "All retained configurations".into(),
        description: "No runtime objects".into(),
        color: Some(color()),
        nodes,
        edges,
        output,
    }];
    candidate.patterns[0].note_graph = Some(id);
    candidate.patterns[0].notes[0].note_graph = Some(id);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    (candidate, assets)
}

fn note_grid_limits() -> synth_project_v2::note_grid::NoteGridAnalysisLimits {
    synth_project_v2::note_grid::NoteGridAnalysisLimits {
        nodes: 32.try_into().unwrap(),
        edges: 128.try_into().unwrap(),
    }
}

#[test]
fn saved_note_grid_round_trip_preserves_configs_refs_and_explicit_terminal() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let mut reordered = candidate.clone();
    reordered.note_graphs[0].nodes.reverse();
    reordered.note_graphs[0].edges.reverse();
    let document = candidate.validate(&assets).unwrap();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(document, reordered);
    let graph = &document.data().note_graphs[0];
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert_eq!(
        analysis,
        reordered
            .analyze_note_graph(graph.id, note_grid_limits())
            .unwrap()
    );
    assert_eq!(analysis.graph(), graph.id);
    assert_eq!(analysis.processing_order().len(), 12);
    assert_eq!(analysis.stream_spine().len(), 8);
    assert!(!analysis.stream_spine().contains(&graph.nodes[4].id));
    assert_eq!(analysis.stream_spine().last(), Some(&graph.nodes[11].id));
    let encoded = serde_json::to_string(&document).unwrap();
    let restored: ProjectCandidate = serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored.validate(&assets).unwrap(), document);
    assert!(
        matches!(graph.nodes[11].config, NoteGridConfig::Ratchet { count, .. } if count.get() == 32)
    );
    // More than the renderer's old 16 subdivisions remains authored intent.
    // Topology analysis does not expand or admit it as a runtime source.
    let mut pass = document.candidate();
    pass.note_graphs[0].output = NoteGridOutput::Source;
    let pass = pass.validate(&assets).unwrap();
    assert!(
        pass.analyze_note_graph(graph.id, note_grid_limits())
            .unwrap()
            .stream_spine()
            .is_empty()
    );
    assert_eq!(pass.data().note_graphs[0].nodes.len(), 12);
}

#[test]
fn note_graph_role_and_owned_endpoint_references_are_not_satisfied_by_dsp_graphs() {
    let (candidate, assets) = note_grid_fixture();
    let mut invalid = candidate.clone();
    invalid.patterns[0].note_graph = Some(invalid.instruments[0].patch.graph.id);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
    let mut invalid = candidate.clone();
    invalid.patterns[0].notes[0].note_graph = Some(invalid.instruments[0].channel.inserts.id);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
    let mut invalid = candidate.clone();
    invalid.note_graphs[0].edges[0].from = invalid.instruments[0].patch.graph.nodes[0].id;
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
    let value = serde_json::to_value(candidate).unwrap();
    let mut paths = vec![];
    numeric_string_paths(&value, "", &mut paths);
    // Processor seeds are numeric strings but not entity references.
    paths.retain(|path| !path.ends_with("/seed"));
    for path in paths
        .into_iter()
        .filter(|path| path.starts_with("/note_graphs/") || path.ends_with("/note_graph"))
    {
        let mut invalid = value.clone();
        *invalid.pointer_mut(&path).unwrap() = json!(u64::MAX.to_string());
        let invalid: ProjectCandidate = serde_json::from_value(invalid).unwrap();
        assert!(
            matches!(
                invalid.validate(&assets),
                Err(DocumentError::Reference {
                    error: IdentityTableError::Missing(_),
                    ..
                })
            ),
            "{path}"
        );
    }
}

#[test]
fn cyclic_and_ambiguous_note_grids_remain_editable_but_analysis_refuses() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let document = candidate.validate(&assets).unwrap();
    let mut cyclic = document.candidate();
    let graph = &mut cyclic.note_graphs[0];
    let authority = AllocationAuthority::open(cyclic.allocation.clone());
    let mut batch = authority.begin();
    graph.edges.push(NoteGridEdge {
        id: mint(&mut batch),
        from: graph.nodes[11].id,
        to: graph.nodes[0].id,
        signal: NoteSignal::Notes,
        input: NoteInput::Notes,
    });
    cyclic.note_graphs[0].output = NoteGridOutput::Source;
    cyclic.allocation = batch.candidate_snapshot(&authority).unwrap();
    let cyclic = cyclic.validate(&assets).unwrap();
    assert_eq!(
        cyclic.analyze_note_graph(cyclic.data().note_graphs[0].id, note_grid_limits()),
        Err(NoteGridAnalysisError::Cycle)
    );
    let mut invalid_port = document.candidate();
    invalid_port.note_graphs[0].edges[0].from = invalid_port.note_graphs[0].nodes[6].id;
    let invalid_port = invalid_port.validate(&assets).unwrap();
    assert!(matches!(
        invalid_port.analyze_note_graph(invalid_port.data().note_graphs[0].id, note_grid_limits()),
        Err(NoteGridAnalysisError::Port(_))
    ));
    let mut two_writers = document.candidate();
    let graph = &mut two_writers.note_graphs[0];
    graph.edges[8].to = graph.nodes[5].id;
    graph.edges[8].input = NoteInput::Control(port("threshold"));
    let two_writers = two_writers.validate(&assets).unwrap();
    assert!(matches!(
        two_writers.analyze_note_graph(two_writers.data().note_graphs[0].id, note_grid_limits()),
        Err(NoteGridAnalysisError::InputWriter(_))
    ));
    let graph = &document.data().note_graphs[0];
    assert_eq!(
        document.analyze_note_graph(
            graph.id,
            NoteGridAnalysisLimits {
                nodes: 1.try_into().unwrap(),
                edges: 128.try_into().unwrap()
            }
        ),
        Err(NoteGridAnalysisError::Capacity)
    );
    assert_eq!(
        document.analyze_note_graph(
            document.data().instruments[0].patch.graph.id,
            note_grid_limits()
        ),
        Err(NoteGridAnalysisError::NotNoteGraph(
            document.data().instruments[0].patch.graph.id
        ))
    );
}

#[test]
fn implicit_final_stream_reads_participate_in_cycle_analysis() {
    use synth_project_v2::note_grid::*;
    let (mut candidate, assets) = note_grid_fixture();
    let NoteGridConfig::Envelope { trigger, .. } = &mut candidate.note_graphs[0].nodes[8].config
    else {
        panic!()
    };
    *trigger = EnvelopeTrigger::StreamOnset;
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        document.analyze_note_graph(document.data().note_graphs[0].id, note_grid_limits()),
        Err(NoteGridAnalysisError::Cycle)
    );
    let (candidate, assets) = note_grid_fixture();
    let document = candidate.validate(&assets).unwrap();
    let graph = &document.data().note_graphs[0];
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert!(analysis.external_reads().contains(&NoteGridRead {
        node: graph.nodes[2].id,
        source: NoteGridReadSource::UpstreamPitchView
    }));
    assert!(analysis.external_reads().contains(&NoteGridRead {
        node: graph.nodes[8].id,
        source: NoteGridReadSource::RawNotes
    }));
}

#[test]
fn saved_note_grid_objects_are_closed_and_do_not_buffer_normalized_decimals() {
    use synth_project_v2::note_grid::*;
    let (candidate, _) = note_grid_fixture();
    let complete = serde_json::to_value(&candidate).unwrap();
    let mut paths = vec![];
    object_paths(&complete["note_graphs"], "/note_graphs", &mut paths);
    for path in paths {
        for field in complete.pointer(&path).unwrap().as_object().unwrap().keys() {
            let mut missing = complete.clone();
            missing
                .pointer_mut(&path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(
                serde_json::from_value::<ProjectCandidate>(missing).is_err(),
                "missing {path}/{field}"
            );
        }
        let mut unknown = complete.clone();
        unknown
            .pointer_mut(&path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), json!(1));
        assert!(
            serde_json::from_value::<ProjectCandidate>(unknown).is_err(),
            "unknown {path}"
        );
    }
    for raw in [
        r#"{"probability_gate":{"probability":1.000000000000000000001,"seed":"1"}}"#,
        r#"{"humanize":{"velocity":-1e-999,"gate":0,"seed":"1"}}"#,
        r#"{"arpeggiator":{"mode":"up","rate":"quarter","octaves":1,"gate":1.000000000000000000001,"swing":0,"velocity":"as_played","latch":false,"legato":false,"continuous_phase":false,"custom":[]}}"#,
    ] {
        assert!(
            serde_json::from_str::<NoteGridConfig>(raw).is_err(),
            "{raw}"
        );
    }
    assert!(serde_json::from_str::<PitchClass>("12").is_err());
    assert!(serde_json::from_str::<ScaleMask>("4096").is_err());
    assert!(serde_json::from_str::<ArpOctaves>("0").is_err());
    assert!(serde_json::from_str::<DelayTicks>("7681").is_err());
    assert!(serde_json::from_str::<DelayRepeats>("17").is_err());
    for invalid in ["1", r#""01""#, r#""-1""#] {
        assert!(serde_json::from_str::<NoteRandomSeed>(invalid).is_err());
    }
    assert_eq!(
        serde_json::from_str::<NoteRandomSeed>(r#""18446744073709551615""#)
            .unwrap()
            .as_u64(),
        u64::MAX
    );
}

#[test]
fn note_grid_payload_spans_are_checked_and_capacity_limits_never_truncate_storage() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let mut overflow = candidate.clone();
    let NoteGridConfig::Envelope { attack, .. } = &mut overflow.note_graphs[0].nodes[8].config
    else {
        panic!()
    };
    *attack = TickSpan::new(u64::MAX);
    let node = overflow.note_graphs[0].nodes[8].id;
    let Err(DocumentError::NoteGrid(NoteGridDataError::Node {
        node: failed,
        cause,
    })) = overflow.validate(&assets)
    else {
        panic!()
    };
    assert_eq!(failed, node);
    assert_eq!(*cause, NoteGridDataError::Span);
    let mut wide = candidate;
    let NoteGridConfig::Chord { intervals, .. } = &mut wide.note_graphs[0].nodes[1].config else {
        panic!()
    };
    *intervals = vec![ChromaticInterval::new(0); 9];
    let NoteGridConfig::Arpeggiator(arp) = &mut wide.note_graphs[0].nodes[2].config else {
        panic!()
    };
    arp.custom = vec![ChromaticInterval::new(7); 17];
    let wide = wide.validate(&assets).unwrap();
    let NodeGridCounts { chord, arp } = node_grid_counts(&wide.data().note_graphs[0]);
    assert_eq!((chord, arp), (9, 17));
    let snapshot = serde_json::to_string(&wide).unwrap();
    let admitted = ProjectDocument::decode_json(
        &snapshot,
        &assets,
        synth_project_v2::json::CanonicalJsonLimits {
            bytes: synth_project_v2::json::CanonicalJsonBytes::new(snapshot.len()),
            depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    assert_eq!(admitted, wide);
    let restored = serde_json::from_str::<ProjectCandidate>(&snapshot)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(restored, wide);
}

struct NodeGridCounts {
    chord: usize,
    arp: usize,
}
fn node_grid_counts(graph: &synth_project_v2::note_grid::NoteGrid) -> NodeGridCounts {
    use synth_project_v2::note_grid::NoteGridConfig;
    let NoteGridConfig::Chord { intervals, .. } = &graph.nodes[1].config else {
        panic!()
    };
    let NoteGridConfig::Arpeggiator(arp) = &graph.nodes[2].config else {
        panic!()
    };
    NodeGridCounts {
        chord: intervals.len(),
        arp: arp.custom.len(),
    }
}

#[test]
fn note_nodes_cannot_enter_dsp_automation_or_source_placement_bindings() {
    let (candidate, assets) = note_grid_fixture();
    let node = candidate.note_graphs[0].nodes[0].id;
    let mut invalid = candidate.clone();
    invalid.automation[0].target.owner = TargetOwner::Node(node);
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::NodeRole { .. })
    ));
    let mut invalid = candidate.clone();
    let Track::Automation(track) = &mut invalid.tracks[2] else {
        panic!()
    };
    track.target = Some(TargetOwner::Node(node));
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::NodeRole { .. })
    ));
    let (mut placement, assets) = timeline_fixture();
    // Add the valid note graph with fresh globally allocated IDs by using the
    // same candidate authority, rather than copying colliding fixture ordinals.
    let authority = AllocationAuthority::open(placement.allocation.clone());
    let mut batch = authority.begin();
    let mut graph = candidate.note_graphs[0].clone();
    graph.id = mint(&mut batch);
    graph.nodes.truncate(1);
    graph.nodes[0].id = mint(&mut batch);
    graph.edges.clear();
    graph.output = synth_project_v2::note_grid::NoteGridOutput::Node(graph.nodes[0].id);
    let synth_project_v2::timeline::Placement::Pattern(p) = &mut placement.placements[0] else {
        panic!()
    };
    p.node_bindings[0].node = Some(graph.nodes[0].id);
    placement.note_graphs.push(graph);
    placement.allocation = batch.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        placement.validate(&assets),
        Err(DocumentError::NodeRole { .. })
    ));
}

#[test]
fn note_grid_editor_layouts_enforce_graph_owner_in_both_directions() {
    let (candidate, assets) = note_grid_fixture();
    let mut invalid = candidate.clone();
    invalid.editor.layouts[1].nodes[0].node = invalid.instruments[0].patch.graph.nodes[0].id;
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
    let mut invalid = candidate;
    invalid.editor.layouts[0].nodes[0].node = invalid.note_graphs[0].nodes[0].id;
    assert!(matches!(
        invalid.validate(&assets),
        Err(DocumentError::Reference {
            error: IdentityTableError::OwnerMismatch { .. },
            ..
        })
    ));
}

#[test]
fn note_grid_source_dependencies_distinguish_seeded_events_and_raw_views() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let document = candidate.validate(&assets).unwrap();
    let pattern = &document.data().patterns[0];
    let bound = document
        .analyze_pattern_note_graph(pattern.id, note_grid_limits())
        .unwrap();
    assert_eq!(bound.pattern(), pattern.id);
    assert_eq!(
        bound.graph().unwrap().seeded_input(),
        NoteGridSeedInput::Required
    );
    assert!(
        bound
            .graph()
            .unwrap()
            .external_reads()
            .contains(&NoteGridRead {
                node: document.data().note_graphs[0].nodes[0].id,
                source: NoteGridReadSource::SeededNotes
            })
    );
    assert_eq!(bound.seeded_sources().len(), pattern.notes.len());
    assert!(
        bound
            .seeded_sources()
            .iter()
            .any(|source| source.note_graph == pattern.note_graph)
    );
    assert!(
        pattern
            .notes
            .iter()
            .all(|note| note.start.as_u64() >= pattern.length.as_u64())
    );
    // A generator head ignores the seeded stream, while retaining all authored
    // per-note links in the project. Analysis never evaluates their programs.
    let mut generated = document.candidate();
    generated.note_graphs[0].output = NoteGridOutput::Node(generated.note_graphs[0].nodes[4].id);
    let generated = generated.validate(&assets).unwrap();
    let bound = generated
        .analyze_pattern_note_graph(pattern.id, note_grid_limits())
        .unwrap();
    assert_eq!(
        bound.graph().unwrap().seeded_input(),
        NoteGridSeedInput::Unused
    );
    assert!(bound.seeded_sources().is_empty());
    assert_eq!(generated.data().patterns[0].notes, pattern.notes);
}

#[test]
fn tempo_reads_follow_arp_rate_and_intrinsic_aliases_preserve_saved_values() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let document = candidate.validate(&assets).unwrap();
    let graph = &document.data().note_graphs[0];
    let tempo_read = NoteGridRead {
        node: graph.nodes[2].id,
        source: NoteGridReadSource::Tempo,
    };
    assert!(
        !document
            .analyze_note_graph(graph.id, note_grid_limits())
            .unwrap()
            .external_reads()
            .contains(&tempo_read)
    );
    let mut changed = document.candidate();
    let NoteGridConfig::Arpeggiator(arp) = &mut changed.note_graphs[0].nodes[2].config else {
        panic!()
    };
    arp.rate = ArpRate::MilliHertz(ArpMilliHertz::new(0));
    let changed = changed.validate(&assets).unwrap();
    assert!(
        changed
            .analyze_note_graph(graph.id, note_grid_limits())
            .unwrap()
            .external_reads()
            .contains(&tempo_read)
    );
    for text in [r#"{"ticks":0}"#, r#"{"milli_hertz":0}"#] {
        let rate: ArpRate = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_string(&rate).unwrap(), text);
    }
    let pulses = EuclideanPulseCount::new(20);
    assert_eq!(
        pulses
            .effective_for_steps(EuclideanStepCount::new(16))
            .get(),
        16
    );
    assert_eq!(pulses.get(), 20);
    assert_eq!(
        pulses.effective_for_steps(EuclideanStepCount::new(0)).get(),
        0
    );
}

#[test]
fn all_note_graph_port_ambiguities_have_explicit_analysis_refusals() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let document = candidate.validate(&assets).unwrap();
    for case in 0..5 {
        let mut invalid = document.candidate();
        let graph = &mut invalid.note_graphs[0];
        let expected = match case {
            0 => {
                graph.edges[0].from = graph.nodes[1].id;
                NoteGridAnalysisError::StreamFanOut(graph.nodes[1].id)
            }
            1 => {
                graph.edges[0].from = graph.nodes[4].id;
                graph.edges[0].to = graph.nodes[2].id;
                NoteGridAnalysisError::InputWriter(graph.nodes[2].id)
            }
            2 => {
                graph.edges[0].input = NoteInput::Control(port("in1"));
                NoteGridAnalysisError::Port(graph.edges[0].to)
            }
            3 => {
                graph.output = NoteGridOutput::Node(graph.nodes[6].id);
                NoteGridAnalysisError::Port(graph.nodes[6].id)
            }
            _ => {
                graph.output = NoteGridOutput::Node(graph.nodes[1].id);
                NoteGridAnalysisError::OutputConsumed(graph.nodes[1].id)
            }
        };
        let id = graph.id;
        let invalid = invalid.validate(&assets).unwrap();
        assert_eq!(
            invalid.analyze_note_graph(id, note_grid_limits()),
            Err(expected),
            "case {case}"
        );
    }
}

#[test]
fn note_grid_range_and_span_diagnostics_identify_node_and_rejected_value() {
    use synth_project_v2::note_grid::*;
    let (candidate, assets) = note_grid_fixture();
    let mut invalid = candidate.clone();
    let graph = &mut invalid.note_graphs[0];
    let node = graph.nodes[11].id;
    let NoteGridConfig::Ratchet {
        step_length, count, ..
    } = &mut graph.nodes[11].config
    else {
        panic!()
    };
    *step_length = TickSpan::new(u64::MAX);
    *count = RatchetCount::new(3);
    let Err(DocumentError::NoteGrid(NoteGridDataError::Node {
        node: failed,
        cause,
    })) = invalid.validate(&assets)
    else {
        panic!()
    };
    assert_eq!(failed, node);
    assert_eq!(*cause, NoteGridDataError::Span);
    let encoded = serde_json::to_string(&candidate).unwrap();
    let invalid = encoded.replace(r#""delay":7680"#, r#""delay":4294967296"#);
    // Match the exact original JSON field, without any f64 intermediate.
    assert_ne!(invalid, encoded);
    let error = serde_json::from_str::<ProjectCandidate>(&invalid)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(&candidate.note_graphs[0].nodes[10].id.to_string()),
        "{error}"
    );
    assert!(error.contains("4294967296"), "{error}");
    assert!(error.contains("u32"), "{error}");
}

#[test]
fn project_note_node_decode_preserves_the_original_out_of_range_decimal() {
    let (candidate, _) = note_grid_fixture();
    let encoded = serde_json::to_string(&candidate).unwrap();
    let invalid = encoded.replacen(
        r#""probability":0.5"#,
        r#""probability":1.000000000000000000001"#,
        1,
    );
    assert_ne!(invalid, encoded);
    let error = serde_json::from_str::<ProjectCandidate>(&invalid)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(&format!(
            "note node {}",
            candidate.note_graphs[0].nodes[5].id
        )),
        "{error}"
    );
}

fn occurrence_fixture() -> (ProjectDocument, CanonicalAssets, PlacementId) {
    use synth_project_v2::timeline::*;
    let (mut candidate, assets) = note_grid_fixture();
    let graph = candidate.note_graphs[0].id;
    for note in &mut candidate.patterns[0].notes {
        note.note_graph = Some(graph);
    }
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let placement = mint(&mut batch);
    candidate.placements = vec![Placement::Pattern(PatternPlacement {
        id: placement,
        pattern: candidate.patterns[0].id,
        track: candidate.tracks[0].id(),
        start: SongTick::new(0),
        length_override: None,
        loop_mode: LoopMode::Repeat,
        transpose: Transpose::try_from(Semitones::new(0.0).unwrap()).unwrap(),
        gain: gain(1.0),
        node_bindings: vec![],
    })];
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    (candidate.validate(&assets).unwrap(), assets, placement)
}

fn source_ornament() -> Ornament {
    Ornament {
        count: OrnamentHitCount::new(3),
        spacing: TickSpan::new(2),
        spacing_curve: OrnamentSpacing::Even,
        dynamics: OrnamentDynamics::Flat,
        placement: OrnamentPlacement::LeadIn,
        pitch_offset: PitchOffset::try_from(Semitones::new(7.0).unwrap()).unwrap(),
        grace_gate: unit(0.5),
    }
}

fn transform_config(text: &str) -> synth_project_v2::note_grid::NoteGridConfig {
    serde_json::from_str(text).unwrap()
}

fn transform_fixture(
    configs: Vec<synth_project_v2::note_grid::NoteGridConfig>,
) -> (ProjectDocument, CanonicalAssets, PlacementId) {
    use synth_project_v2::note_grid::*;
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    for (index, note) in candidate.patterns[0].notes.iter_mut().enumerate() {
        note.note_graph = None;
        note.start = ClipTick::new(10 + u64::try_from(index).unwrap() * 10);
        note.duration = if index == 0 {
            Some(TickSpan::new(25))
        } else {
            None
        };
        note.pitch = MidiNote::C4;
        note.velocity = NoteVelocity::new(UnitValue::MAX);
    }
    let graph = &mut candidate.note_graphs[0];
    let ids: Vec<_> = graph
        .nodes
        .iter()
        .take(configs.len())
        .map(|n| n.id)
        .collect();
    for (node, config) in graph.nodes.iter_mut().zip(configs) {
        node.config = config;
    }
    graph.edges.truncate(ids.len().saturating_sub(1));
    for (edge, pair) in graph.edges.iter_mut().zip(ids.windows(2)) {
        edge.from = pair[0];
        edge.to = pair[1];
        edge.signal = NoteSignal::Notes;
        edge.input = NoteInput::Notes;
    }
    graph.output = ids
        .last()
        .copied()
        .map_or(NoteGridOutput::Source, NoteGridOutput::Node);
    (candidate.validate(&assets).unwrap(), assets, placement)
}

fn transform_limits() -> synth_project_v2::note_transforms::NoteTransformLimits {
    use synth_project_v2::{note_sources::NoteSourceCount, note_transforms::*};
    NoteTransformLimits {
        graph: note_grid_limits(),
        sources: NoteSourceCount::new(1000),
        material: NoteMaterialCount::new(10000),
        work: NoteTransformWork::new(100000),
    }
}

fn transform(
    document: &ProjectDocument,
    placement: PlacementId,
    limits: synth_project_v2::note_transforms::NoteTransformLimits,
) -> Result<
    synth_project_v2::note_transforms::PreparedNoteTransforms,
    synth_project_v2::note_transforms::NoteTransformError,
> {
    use synth_project_v2::occurrence::*;
    document.prepare_note_transforms(
        placement,
        PlacementPass::new(1),
        TransportPass::new(2),
        limits,
    )
}

#[test]
fn deterministic_graph_transforms_follow_edges_and_ignore_declaration_order() {
    let configs = vec![
        transform_config(
            r#"{"chord":{"selection":"all","intervals":[0,4,7],"strum":0,"direction":"up"}}"#,
        ),
        transform_config(r#"{"delay":{"version":2,"delay":10,"repeats":2,"feedback":0.5}}"#),
    ];
    let (document, assets, placement) = transform_fixture(configs);
    let result = transform(&document, placement, transform_limits()).unwrap();
    assert_eq!(result.notes().len(), 18);
    assert_eq!(result.sources().raw().len(), 2);
    assert!(
        result
            .notes()
            .windows(2)
            .all(|pair| pair[0].onset() <= pair[1].onset())
    );
    let identities: std::collections::BTreeSet<_> =
        result.notes().iter().map(|n| n.occurrence()).collect();
    assert_eq!(identities.len(), 18);
    let mut changed = document.candidate();
    changed.note_graphs[0].nodes.reverse();
    changed.note_graphs[0].edges.reverse();
    changed.patterns[0].notes.reverse();
    let changed = changed.validate(&assets).unwrap();
    assert_eq!(
        result,
        transform(&changed, placement, transform_limits()).unwrap()
    );
}

fn seeded_transform(
    document: &ProjectDocument,
    placement: PlacementId,
    pass: u64,
    transport: u64,
) -> Result<
    synth_project_v2::note_transforms::PreparedSeededNoteTransforms,
    synth_project_v2::note_transforms::SeededNoteTransformError,
> {
    use synth_project_v2::occurrence::*;
    document.prepare_seeded_note_transforms(
        placement,
        PlacementPass::new(pass),
        TransportPass::new(transport),
        transform_limits(),
    )
}

fn seeded_projection(
    result: &synth_project_v2::note_transforms::PreparedSeededNoteTransforms,
) -> std::collections::BTreeMap<
    (
        synth_project_v2::occurrence::NoteOrigin,
        Vec<synth_project_v2::occurrence::EmissionStep>,
    ),
    (u32, Option<TickSpan>),
> {
    result
        .notes()
        .iter()
        .map(|n| {
            (
                (n.occurrence().origin(), n.occurrence().path().to_vec()),
                (
                    n.velocity().as_unit().as_normalized().as_f32().to_bits(),
                    n.duration(),
                ),
            )
        })
        .collect()
}

#[test]
fn seeded_api_requires_an_explicit_seed_and_preserves_the_legacy_family() {
    use synth_project_v2::note_transforms::*;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"humanize":{"velocity":0.0,"gate":0.0,"seed":"0"}}"#,
    )]);
    assert!(matches!(
        transform(&document, placement, transform_limits()),
        Err(NoteTransformError::Unsupported { .. })
    ));
    let mut candidate = document.candidate();
    candidate.seed = None;
    let missing = candidate.clone().validate(&assets).unwrap();
    assert_eq!(
        seeded_transform(&missing, placement, 0, 0),
        Err(SeededNoteTransformError::MissingProjectSeed)
    );
    candidate.seed = Some(ProjectSeed::new(0));
    let explicit = candidate.validate(&assets).unwrap();
    let result = seeded_transform(&explicit, placement, 0, 0).unwrap();
    assert_eq!(result.notes(), result.sources().ornamented());
    assert_eq!(result.probability_rejections().get(), 0);
    assert_eq!(
        result,
        seeded_transform(&explicit, placement, 0, 0).unwrap()
    );
}

#[test]
fn humanize_draws_survive_storage_tie_order_and_pass_changes() {
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"humanize":{"velocity":0.4,"gate":0.4,"seed":"18446744073709551615"}}"#,
    )]);
    let mut candidate = document.candidate();
    for note in &mut candidate.patterns[0].notes {
        note.start = ClipTick::new(10);
        note.velocity = NoteVelocity::new(unit(0.5));
        note.duration = Some(TickSpan::new(1000));
    }
    let document = candidate.validate(&assets).unwrap();
    let baseline = seeded_transform(&document, placement, 1, 2).unwrap();
    assert_eq!(
        seeded_projection(&baseline),
        seeded_projection(&seeded_transform(&document, placement, 9, 8).unwrap())
    );
    let mut reordered = document.candidate();
    reordered.patterns[0].notes.reverse();
    reordered.patterns[0].note_order.reverse();
    reordered.note_graphs[0].nodes.reverse();
    reordered.note_graphs[0].edges.reverse();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(
        seeded_projection(&baseline),
        seeded_projection(&seeded_transform(&reordered, placement, 1, 2).unwrap())
    );
    let mut changed = document.candidate();
    changed.seed = Some(ProjectSeed::new(1));
    let changed = changed.validate(&assets).unwrap();
    assert_ne!(
        seeded_projection(&baseline),
        seeded_projection(&seeded_transform(&changed, placement, 1, 2).unwrap())
    );
    assert!(
        baseline
            .notes()
            .iter()
            .all(|n| n.occurrence().path().is_empty())
    );
}

#[test]
fn humanize_velocity_and_gate_use_independent_draws_and_keep_absence_and_zero() {
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"humanize":{"velocity":0.5,"gate":0.5,"seed":"123"}}"#,
    )]);
    let mut candidate = document.candidate();
    for note in &mut candidate.patterns[0].notes {
        note.velocity = NoteVelocity::new(unit(0.5));
    }
    let document = candidate.validate(&assets).unwrap();
    let baseline = seeded_transform(&document, placement, 0, 0).unwrap();
    let mut velocity_only = document.candidate();
    velocity_only.note_graphs[0].nodes[0].config =
        transform_config(r#"{"humanize":{"velocity":0.5,"gate":0.0,"seed":"123"}}"#);
    let velocity_only =
        seeded_transform(&velocity_only.validate(&assets).unwrap(), placement, 0, 0).unwrap();
    assert_eq!(
        baseline
            .notes()
            .iter()
            .map(|n| n.velocity())
            .collect::<Vec<_>>(),
        velocity_only
            .notes()
            .iter()
            .map(|n| n.velocity())
            .collect::<Vec<_>>()
    );
    let mut gate_only = document.candidate();
    gate_only.note_graphs[0].nodes[0].config =
        transform_config(r#"{"humanize":{"velocity":0.0,"gate":0.5,"seed":"123"}}"#);
    let gate_only =
        seeded_transform(&gate_only.validate(&assets).unwrap(), placement, 0, 0).unwrap();
    assert_eq!(
        baseline
            .notes()
            .iter()
            .map(|n| n.duration())
            .collect::<Vec<_>>(),
        gate_only
            .notes()
            .iter()
            .map(|n| n.duration())
            .collect::<Vec<_>>()
    );
    assert_eq!(baseline.notes()[1].duration(), None);
    let mut zero = document.candidate();
    zero.patterns[0].notes[0].duration = Some(TickSpan::new(0));
    let zero = seeded_transform(&zero.validate(&assets).unwrap(), placement, 0, 0).unwrap();
    assert_eq!(zero.notes()[0].duration(), Some(TickSpan::new(0)));
}

#[test]
fn per_note_probability_filters_whole_articulations_and_rerolls_passes() {
    use synth_project_v2::occurrence::NoteOrigin;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"chord":{"selection":"all","intervals":[0,4,7],"strum":0,"direction":"up"}}"#,
    )]);
    let mut candidate = document.candidate();
    let graph = candidate.note_graphs[0].id;
    let note = &mut candidate.patterns[0].notes[0];
    let id = note.id;
    note.note_graph = Some(graph);
    note.ornament = Some(source_ornament());
    note.expression = Some(NoteExpression {
        vibrato: None,
        accent: None,
        gate: None,
        ghost: false,
        probability: Some(UnitValue::MIN),
    });
    let blocked = candidate.clone().validate(&assets).unwrap();
    assert_eq!(
        transform(&blocked, placement, transform_limits())
            .unwrap()
            .notes()
            .len(),
        30
    );
    let result = seeded_transform(&blocked, placement, 0, 0).unwrap();
    assert_eq!(result.notes().len(), 3);
    assert_eq!(result.probability_rejections().get(), 3);
    candidate.patterns[0].notes[0]
        .expression
        .as_mut()
        .unwrap()
        .probability = Some(UnitValue::MAX);
    let all = seeded_transform(
        &candidate.clone().validate(&assets).unwrap(),
        placement,
        0,
        0,
    )
    .unwrap();
    assert_eq!(all.notes().len(), 30);
    assert_eq!(all.probability_rejections().get(), 0);
    candidate.patterns[0].notes[0]
        .expression
        .as_mut()
        .unwrap()
        .probability = Some(unit(0.5));
    let document = candidate.validate(&assets).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for pass in 0..32 {
        let result = seeded_transform(&document, placement, pass, 0).unwrap();
        let count = result
            .notes()
            .iter()
            .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
            .count();
        assert!(count == 0 || count == 27);
        seen.insert(count);
    }
    assert_eq!(seen, std::collections::BTreeSet::from([0, 27]));
}

#[test]
fn graph_probability_masks_repeat_across_passes_and_thresholds_reuse_draws() {
    let (document, assets, placement) = transform_fixture(vec![
        transform_config(
            r#"{"chord":{"selection":"all","intervals":[0,4,7],"strum":0,"direction":"up"}}"#,
        ),
        transform_config(r#"{"probability_gate":{"probability":0.5,"seed":"123"}}"#),
    ]);
    let baseline = seeded_transform(&document, placement, 1, 2).unwrap();
    assert_eq!(
        seeded_projection(&baseline),
        seeded_projection(&seeded_transform(&document, placement, 9, 8).unwrap())
    );
    assert_eq!(
        baseline.notes().len() + baseline.probability_rejections().get(),
        6
    );
    let mut sets = vec![];
    for threshold in [0.0, 0.25, 0.75, 1.0] {
        let mut candidate = document.candidate();
        candidate.note_graphs[0].nodes[1].config = transform_config(&format!(
            r#"{{"probability_gate":{{"probability":{threshold},"seed":"123"}}}}"#
        ));
        let result =
            seeded_transform(&candidate.validate(&assets).unwrap(), placement, 1, 2).unwrap();
        sets.push(
            seeded_projection(&result)
                .into_keys()
                .collect::<std::collections::BTreeSet<_>>(),
        );
    }
    assert!(sets[0].is_empty());
    assert_eq!(sets[3].len(), 6);
    assert!(sets.windows(2).all(|pair| pair[0].is_subset(&pair[1])));
}

#[test]
fn seeded_probability_does_not_ignore_connected_control_inputs() {
    use synth_project_v2::{note_grid::*, note_transforms::*};
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"probability_gate":{"probability":1.0,"seed":"0"}}"#,
    )]);
    let mut candidate = document.candidate();
    let graph = &mut candidate.note_graphs[0];
    let node = graph.nodes[0].id;
    let source = graph.nodes[7].id;
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    graph.edges.push(NoteGridEdge {
        id: mint(&mut batch),
        from: source,
        to: node,
        signal: NoteSignal::Value,
        input: NoteInput::Control(port("threshold")),
    });
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let controlled = candidate.validate(&assets).unwrap();
    assert!(
        matches!(seeded_transform(&controlled, placement, 0, 0), Err(SeededNoteTransformError::Transform(NoteTransformError::Unsupported { node: rejected, .. })) if rejected == node)
    );
}

fn controlled_fixture(
    configs: Vec<synth_project_v2::note_grid::NoteGridConfig>,
    control: synth_project_v2::note_grid::NoteGridConfig,
    signal: synth_project_v2::note_grid::NoteSignal,
) -> (ProjectDocument, CanonicalAssets, PlacementId) {
    use synth_project_v2::note_grid::*;
    let receiver = configs.len() - 1;
    let (document, assets, placement) = transform_fixture(configs);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph = &mut candidate.note_graphs[0];
    let target = graph.nodes[receiver].id;
    let source = graph.nodes[11].id;
    graph.nodes[11].config = control;
    graph.edges.push(NoteGridEdge {
        id: mint(&mut batch),
        from: source,
        to: target,
        signal,
        input: NoteInput::Control(port("threshold")),
    });
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    (candidate.validate(&assets).unwrap(), assets, placement)
}

fn controlled(
    document: &ProjectDocument,
    placement: PlacementId,
) -> Result<
    synth_project_v2::note_transforms::PreparedSeededNoteTransforms,
    synth_project_v2::note_transforms::ControlledNoteTransformError,
> {
    use synth_project_v2::occurrence::*;
    document.prepare_controlled_note_transforms(
        placement,
        PlacementPass::new(0),
        TransportPass::new(0),
        transform_limits(),
    )
}

fn pass_all_gate() -> synth_project_v2::note_grid::NoteGridConfig {
    transform_config(r#"{"probability_gate":{"probability":1.0,"seed":"0"}}"#)
}

fn euclidean(
    steps: u32,
    pulses: u32,
    rotation: u32,
    step: u64,
) -> synth_project_v2::note_grid::NoteGridConfig {
    transform_config(&format!(
        r#"{{"euclidean":{{"steps":{steps},"pulses":{pulses},"rotation":{rotation},"step_length":{step},"pitch":60,"velocity":0.75}}}}"#
    ))
}

fn empty_generator_fixture(
    configs: Vec<synth_project_v2::note_grid::NoteGridConfig>,
) -> (ProjectDocument, CanonicalAssets, PlacementId) {
    let (document, assets, placement) = transform_fixture(configs);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes.clear();
    candidate.patterns[0].note_order.clear();
    candidate.editor.note_lanes.clear();
    (candidate.validate(&assets).unwrap(), assets, placement)
}

fn generated(
    document: &ProjectDocument,
    placement: PlacementId,
    start: i128,
    end: i128,
    limits: synth_project_v2::note_transforms::NoteTransformLimits,
) -> Result<
    synth_project_v2::note_transforms::PreparedSeededNoteTransforms,
    synth_project_v2::note_transforms::ControlledNoteTransformError,
> {
    use synth_project_v2::{note_generation::GeneratorWindow, occurrence::*};
    document.prepare_generated_note_transforms(
        placement,
        PlacementPass::new(1),
        TransportPass::new(2),
        GeneratorWindow::new(LocalNoteTick::new(start), LocalNoteTick::new(end)).unwrap(),
        limits,
    )
}

#[test]
fn euclidean_generates_from_an_empty_pattern_with_full_origin_and_explicit_gate() {
    use synth_project_v2::{note_transforms::*, occurrence::*};
    let (document, _assets, placement) = empty_generator_fixture(vec![euclidean(8, 3, 0, 10)]);
    assert!(matches!(
        controlled(&document, placement),
        Err(ControlledNoteTransformError::Transform(
            NoteTransformError::Unsupported { .. }
        ))
    ));
    let result = generated(&document, placement, 0, 80, transform_limits()).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [0, 30, 60]
    );
    assert!(result.sources().raw().is_empty() && result.sources().ornamented().is_empty());
    for note in result.notes() {
        assert_eq!(note.duration(), Some(TickSpan::new(10)));
        assert_eq!(note.pitch(), MidiNote::C4);
        assert!(!note.legato() && note.glide().is_none() && note.expression().is_none());
        assert!(
            matches!(note.occurrence().origin(),NoteOrigin::Generated { host:NoteHost::Pattern(id),trigger,.. }
            if id==document.data().patterns[0].id && trigger==note.onset())
        );
        assert_eq!(
            note.occurrence().namespace(),
            document.data().allocation.namespace()
        );
    }
}

#[test]
fn signed_rotation_and_adjacent_half_open_windows_never_duplicate_a_trigger() {
    let (document, _assets, placement) = empty_generator_fixture(vec![euclidean(4, 1, 1, 10)]);
    let whole = generated(&document, placement, -40, 40, transform_limits()).unwrap();
    assert_eq!(
        whole
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [-10, 30]
    );
    let left = generated(&document, placement, -40, 0, transform_limits()).unwrap();
    let right = generated(&document, placement, 0, 40, transform_limits()).unwrap();
    let joined: Vec<_> = left.notes().iter().chain(right.notes()).cloned().collect();
    assert_eq!(whole.notes(), joined);
    assert!(
        generated(&document, placement, 0, 0, transform_limits())
            .unwrap()
            .notes()
            .is_empty()
    );
}

#[test]
fn generator_window_does_not_clip_downstream_echoes() {
    let (document, _assets, placement) = empty_generator_fixture(vec![
        euclidean(1, 1, 0, 10),
        transform_config(r#"{"delay":{"version":2,"delay":20,"repeats":1,"feedback":1.0}}"#),
    ]);
    let result = generated(&document, placement, 0, 10, transform_limits()).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [0, 20]
    );
    assert_ne!(
        result.notes()[0].occurrence(),
        result.notes()[1].occurrence()
    );
}

#[test]
fn hidden_note_generators_ignore_unused_ornaments_and_keep_distinct_host_identities() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = transform_fixture(vec![euclidean(1, 1, 0, 10)]);
    let mut candidate = document.candidate();
    let graph = candidate.note_graphs[0].id;
    candidate.patterns[0].note_graph = None;
    for note in &mut candidate.patterns[0].notes {
        note.start = ClipTick::new(1920);
        note.note_graph = Some(graph);
        let mut ornament = source_ornament();
        ornament.count = OrnamentHitCount::new(65);
        note.ornament = Some(ornament);
    }
    let document = candidate.clone().validate(&assets).unwrap();
    let mut limits = transform_limits();
    limits.sources = synth_project_v2::note_sources::NoteSourceCount::new(2);
    let result = generated(&document, placement, 0, 20, limits).unwrap();
    assert_eq!(result.notes().len(), 4);
    assert!(result.sources().ornamented().is_empty());
    assert_eq!(result.sources().raw().len(), 2);
    let names: std::collections::BTreeSet<_> =
        result.notes().iter().map(|n| n.occurrence()).collect();
    assert_eq!(names.len(), 4);
    assert!(result.notes().iter().all(|n| matches!(
        n.occurrence().origin(),
        NoteOrigin::Generated {
            host: NoteHost::Note(_),
            ..
        }
    )));
    candidate.patterns[0].notes[0].expression = Some(NoteExpression {
        vibrato: None,
        accent: None,
        gate: None,
        ghost: false,
        probability: Some(UnitValue::MIN),
    });
    let gated = generated(
        &candidate.validate(&assets).unwrap(),
        placement,
        0,
        20,
        limits,
    )
    .unwrap();
    assert_eq!(gated.notes().len(), 2);
    assert_eq!(gated.probability_rejections().get(), 0); // No hypothetical generated records were materialized.
}

#[test]
fn a_pattern_generator_does_not_compile_unused_note_scripts_or_expand_their_ornaments() {
    use synth_project_v2::note_grid::*;
    let (document, assets, placement) = transform_fixture(vec![euclidean(1, 1, 0, 10)]);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph_id = mint(&mut batch);
    let script = candidate.note_graphs[0].nodes.remove(9);
    candidate.note_graphs.push(NoteGrid {
        id: graph_id,
        name: "Unused invalid script".into(),
        description: String::new(),
        color: None,
        output: NoteGridOutput::Node(script.id),
        nodes: vec![script],
        edges: vec![],
    });
    for note in &mut candidate.patterns[0].notes {
        note.note_graph = Some(graph_id);
    }
    let mut ornament = source_ornament();
    ornament.count = OrnamentHitCount::new(65);
    candidate.patterns[0].notes[0].ornament = Some(ornament);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let mut limits = transform_limits();
    limits.sources = synth_project_v2::note_sources::NoteSourceCount::new(2);
    let result = generated(&document, placement, 0, 20, limits).unwrap();
    assert_eq!(result.notes().len(), 2);
    assert_eq!(result.sources().raw().len(), 2);
    assert!(result.sources().ornamented().is_empty());
}

#[test]
fn euclidean_zero_laws_and_effective_pulses_do_not_truncate_stored_values() {
    for config in [
        euclidean(0, 1, 0, 10),
        euclidean(4, 0, 0, 10),
        euclidean(4, 1, 0, 0),
    ] {
        let (document, _assets, placement) = empty_generator_fixture(vec![config]);
        let mut limits = transform_limits();
        limits.work = synth_project_v2::note_transforms::NoteTransformWork::new(0);
        assert!(
            generated(&document, placement, i128::MIN, i128::MAX, limits)
                .unwrap()
                .notes()
                .is_empty()
        );
    }
    let (document, _assets, placement) = empty_generator_fixture(vec![euclidean(4, 8, 0, 10)]);
    let result = generated(&document, placement, 0, 40, transform_limits()).unwrap();
    assert_eq!(result.notes().len(), 4);
    assert!(
        matches!(document.data().note_graphs[0].nodes[0].config,synth_project_v2::note_grid::NoteGridConfig::Euclidean { pulses,.. } if pulses.get()==8)
    );
    let (wide, _assets, at) =
        empty_generator_fixture(vec![euclidean(u32::MAX, 1, u32::MAX - 1, 1)]);
    let rotated = generated(&wide, at, 0, 3, transform_limits()).unwrap();
    assert_eq!(
        rotated
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [1]
    );
    let (wide, _assets, at) =
        empty_generator_fixture(vec![euclidean(u32::MAX, u32::MAX, u32::MAX - 1, 1)]);
    assert_eq!(
        generated(&wide, at, 0, 3, transform_limits())
            .unwrap()
            .notes()
            .len(),
        3
    );
}

#[test]
fn sparse_generator_windows_charge_probes_and_refuse_without_a_partial_prefix() {
    use synth_project_v2::note_transforms::*;
    let (document, _assets, placement) =
        empty_generator_fixture(vec![euclidean(1_000_000, 1, 0, 1)]);
    let before = serde_json::to_vec(&document.candidate()).unwrap();
    let mut limits = transform_limits();
    limits.work = NoteTransformWork::new(3);
    assert!(matches!(
        generated(&document, placement, 0, i128::MAX, limits),
        Err(ControlledNoteTransformError::Transform(
            NoteTransformError::Work { .. }
        ))
    ));
    let mut limits = transform_limits();
    limits.material = NoteMaterialCount::new(0);
    assert!(matches!(
        generated(&document, placement, 0, 1, limits),
        Err(ControlledNoteTransformError::Transform(
            NoteTransformError::Material { .. }
        ))
    ));
    assert_eq!(serde_json::to_vec(&document.candidate()).unwrap(), before);
}

#[test]
fn generator_boundaries_near_both_signed_extremes_do_not_wrap() {
    use synth_project_v2::note_transforms::*;
    let (document, _assets, placement) = empty_generator_fixture(vec![euclidean(1, 1, 0, 4)]);
    let high = generated(
        &document,
        placement,
        i128::MAX - 3,
        i128::MAX,
        transform_limits(),
    );
    assert!(matches!(
        high,
        Err(ControlledNoteTransformError::Transform(
            NoteTransformError::Arithmetic { .. }
        ))
    ));
    assert!(
        generated(
            &document,
            placement,
            i128::MAX - 1,
            i128::MAX,
            transform_limits()
        )
        .unwrap()
        .notes()
        .is_empty()
    );
    let (last, _assets, last_placement) = empty_generator_fixture(vec![euclidean(1, 1, 0, 1)]);
    let fits = generated(
        &last,
        last_placement,
        i128::MAX - 1,
        i128::MAX,
        transform_limits(),
    )
    .unwrap();
    assert_eq!(fits.notes().len(), 1);
    assert_eq!(
        fits.notes()[0].onset().get() + i128::from(fits.notes()[0].duration().unwrap().as_u64()),
        i128::MAX
    );
    // A final non-pulse boundary advances beyond the domain without wrapping.
    let (silent, _assets, silent_placement) = empty_generator_fixture(vec![euclidean(4, 1, 0, 4)]);
    assert!(
        generated(
            &silent,
            silent_placement,
            i128::MAX - 3,
            i128::MAX,
            transform_limits()
        )
        .unwrap()
        .notes()
        .is_empty()
    );
    let low = generated(
        &document,
        placement,
        i128::MIN,
        i128::MIN + 5,
        transform_limits(),
    )
    .unwrap();
    assert_eq!(
        low.notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [i128::MIN, i128::MIN + 4]
    );
}

#[test]
fn generated_onsets_flow_through_the_same_controlled_probability_stage() {
    use synth_project_v2::note_grid::NoteSignal;
    let (document, _assets, placement) = controlled_fixture(
        vec![euclidean(1, 1, 0, 10), pass_all_gate()],
        transform_config(r#"{"note_lfo":{"shape":"square","period":20,"phase":0.0,"depth":1.0}}"#),
        NoteSignal::Value,
    );
    let result = generated(&document, placement, 0, 40, transform_limits()).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [0, 20]
    );
}

#[test]
fn step_control_overrides_threshold_and_samples_retimed_delay_inputs() {
    use synth_project_v2::note_grid::NoteSignal;
    let (document, _assets, placement) = controlled_fixture(
        vec![
            transform_config(r#"{"delay":{"version":2,"delay":10,"repeats":2,"feedback":1.0}}"#),
            pass_all_gate(),
        ],
        transform_config(r#"{"step_lfo":{"steps":[1.0,0.0],"step_length":10}}"#),
        NoteSignal::Value,
    );
    let result = controlled(&document, placement).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [20, 20, 40]
    );
    assert_eq!(result.probability_rejections().get(), 3);
}

#[test]
fn lfo_value_and_gate_interfaces_both_override_the_configured_probability() {
    use synth_project_v2::note_grid::NoteSignal;
    for signal in [NoteSignal::Value, NoteSignal::Gate] {
        let (document, _assets, placement) = controlled_fixture(
            vec![transform_config(
                r#"{"probability_gate":{"probability":0.0,"seed":"0"}}"#,
            )],
            transform_config(
                r#"{"note_lfo":{"shape":"square","period":40,"phase":0.0,"depth":1.0}}"#,
            ),
            signal,
        );
        let result = controlled(&document, placement).unwrap();
        assert_eq!(result.notes().len(), 1);
        assert_eq!(result.notes()[0].onset().get(), 10);
    }
}

#[test]
fn raw_envelope_triggers_are_not_echoes_and_do_not_leak_between_note_hosts() {
    use synth_project_v2::note_grid::NoteSignal;
    let (document, assets, placement) = controlled_fixture(
        vec![
            transform_config(r#"{"delay":{"version":2,"delay":10,"repeats":1,"feedback":1.0}}"#),
            pass_all_gate(),
        ],
        transform_config(
            r#"{"envelope":{"attack":0,"decay":1,"peak":1.0,"trigger":"source_onset"}}"#,
        ),
        NoteSignal::Value,
    );
    let pattern = controlled(&document, placement).unwrap();
    assert_eq!(
        pattern
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [10, 20, 20]
    );
    let mut candidate = document.candidate();
    let graph = candidate.note_graphs[0].id;
    candidate.patterns[0].note_graph = None;
    for note in &mut candidate.patterns[0].notes {
        note.note_graph = Some(graph);
    }
    let scoped = controlled(&candidate.validate(&assets).unwrap(), placement).unwrap();
    assert_eq!(
        scoped
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [10, 20]
    );
}

#[test]
fn probability_rejected_authored_notes_remain_raw_envelope_triggers() {
    use synth_project_v2::note_grid::NoteSignal;
    let (document, assets, placement) = controlled_fixture(
        vec![
            transform_config(r#"{"delay":{"version":2,"delay":10,"repeats":1,"feedback":1.0}}"#),
            pass_all_gate(),
        ],
        transform_config(
            r#"{"envelope":{"attack":0,"decay":1,"peak":1.0,"trigger":"source_onset"}}"#,
        ),
        NoteSignal::Value,
    );
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].expression = Some(NoteExpression {
        vibrato: None,
        accent: None,
        gate: None,
        ghost: false,
        probability: Some(UnitValue::MIN),
    });
    candidate.patterns[0].notes[1].start = ClipTick::new(0);
    let result = controlled(&candidate.validate(&assets).unwrap(), placement).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [0, 10]
    );
    assert_eq!(result.probability_rejections().get(), 1);
}

#[test]
fn active_control_table_capacity_is_explicit_and_inactive_tables_are_retained() {
    use synth_project_v2::{note_controls::NoteControlError, note_grid::*, note_transforms::*};
    let control = NoteGridConfig::StepLfo {
        steps: vec![UnitValue::MAX; 65],
        step_length: TickSpan::new(10),
    };
    let (document, assets, placement) =
        controlled_fixture(vec![pass_all_gate()], control, NoteSignal::Value);
    assert!(
        matches!(controlled(&document, placement), Err(ControlledNoteTransformError::Control(NoteControlError::StepCapacity { required, capacity, .. }))
        if required.get() == 65 && capacity.get() == 64)
    );
    let mut candidate = document.candidate();
    candidate.note_graphs[0].edges.clear();
    let inactive = candidate.validate(&assets).unwrap();
    assert_eq!(controlled(&inactive, placement).unwrap().notes().len(), 2);
    assert!(
        matches!(&inactive.data().note_graphs[0].nodes[11].config, NoteGridConfig::StepLfo { steps, .. } if steps.len() == 65)
    );
}

#[test]
fn control_samples_are_charged_and_budget_failure_does_not_mutate_the_document() {
    use synth_project_v2::{note_grid::NoteSignal, note_transforms::*, occurrence::*};
    let (document, assets, placement) = controlled_fixture(
        vec![pass_all_gate()],
        transform_config(r#"{"step_lfo":{"steps":[1.0],"step_length":10}}"#),
        NoteSignal::Value,
    );
    let mut candidate = document.candidate();
    candidate.note_graphs[0].edges.clear();
    let plain = controlled(&candidate.validate(&assets).unwrap(), placement).unwrap();
    let sampled = controlled(&document, placement).unwrap();
    assert_eq!(sampled.notes(), plain.notes());
    assert_eq!(sampled.work().get(), plain.work().get() + 2);
    let mut limits = transform_limits();
    limits.work = plain.work();
    let before = serde_json::to_vec(&document.candidate()).unwrap();
    assert!(matches!(
        document.prepare_controlled_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            limits
        ),
        Err(ControlledNoteTransformError::Transform(
            NoteTransformError::Work { .. }
        ))
    ));
    assert_eq!(serde_json::to_vec(&document.candidate()).unwrap(), before);
}

#[test]
fn stream_envelope_feedback_remains_a_cycle_instead_of_a_source_fallback() {
    use synth_project_v2::{note_grid::*, note_transforms::*};
    let (document, _assets, placement) = controlled_fixture(
        vec![pass_all_gate()],
        transform_config(
            r#"{"envelope":{"attack":0,"decay":1,"peak":1.0,"trigger":"stream_onset"}}"#,
        ),
        NoteSignal::Value,
    );
    assert_eq!(
        controlled(&document, placement),
        Err(ControlledNoteTransformError::Transform(
            NoteTransformError::Analysis(NoteGridAnalysisError::Cycle)
        ))
    );
}

#[test]
fn negative_ornament_onsets_receive_periodic_controls_before_window_selection() {
    use synth_project_v2::note_grid::NoteSignal;
    let (document, assets, placement) = controlled_fixture(
        vec![pass_all_gate()],
        transform_config(r#"{"note_lfo":{"shape":"square","period":4,"phase":0.0,"depth":1.0}}"#),
        NoteSignal::Value,
    );
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(0);
    candidate.patterns[0].notes[0].ornament = Some(source_ornament());
    let result = controlled(&candidate.validate(&assets).unwrap(), placement).unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [-4, 0, 20]
    );
}

#[test]
fn different_placements_have_distinct_native_humanize_inputs() {
    use synth_project_v2::timeline::Placement;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"humanize":{"velocity":0.5,"gate":0.5,"seed":"1"}}"#,
    )]);
    let mut candidate = document.candidate();
    for note in &mut candidate.patterns[0].notes {
        note.velocity = NoteVelocity::new(unit(0.5));
    }
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let second = mint(&mut batch);
    let mut duplicate = candidate.placements[0].clone();
    let Placement::Pattern(ref mut placed) = duplicate else {
        panic!()
    };
    placed.id = second;
    candidate.placements.push(duplicate);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    assert_ne!(
        seeded_projection(&seeded_transform(&document, placement, 0, 0).unwrap()),
        seeded_projection(&seeded_transform(&document, second, 0, 0).unwrap())
    );
}

#[test]
fn humanize_large_duration_overflow_refuses_without_saturation_or_mutation() {
    use synth_project_v2::note_transforms::*;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"humanize":{"velocity":0.0,"gate":1.0,"seed":"1"}}"#,
    )]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(0);
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(u64::MAX));
    let mut overflow = false;
    let mut fits = false;
    for seed in 0..16 {
        candidate.seed = Some(ProjectSeed::new(seed));
        let document = candidate.clone().validate(&assets).unwrap();
        let before = serde_json::to_vec(&document.candidate()).unwrap();
        match seeded_transform(&document, placement, 0, 0) {
            Ok(_) => fits = true,
            Err(SeededNoteTransformError::Transform(NoteTransformError::Arithmetic { .. })) => {
                overflow = true
            }
            Err(error) => panic!("unexpected refusal: {error}"),
        }
        assert_eq!(serde_json::to_vec(&document.candidate()).unwrap(), before);
    }
    assert!(overflow && fits);
}

#[test]
fn same_shared_graph_runs_in_note_scope_before_pattern_scope_without_aliasing() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"chord":{"selection":"all","intervals":[0,4],"strum":0,"direction":"up"}}"#,
    )]);
    let mut candidate = document.candidate();
    let graph = candidate.note_graphs[0].id;
    let id = candidate.patterns[0].notes[0].id;
    candidate.patterns[0].notes[0].note_graph = Some(graph);
    let document = candidate.validate(&assets).unwrap();
    let result = transform(&document, placement, transform_limits()).unwrap();
    let scoped: Vec<_> = result
        .notes()
        .iter()
        .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
        .collect();
    assert_eq!(scoped.len(), 4);
    assert_eq!(result.notes().len(), 6);
    for note in scoped {
        assert!(
            matches!(note.occurrence().path(), [EmissionStep::Node { host: NoteHost::Note(owner), .. }, EmissionStep::Node { host: NoteHost::Pattern(_), .. }] if *owner == id)
        );
    }
    let identities: std::collections::BTreeSet<_> =
        result.notes().iter().map(|n| n.occurrence()).collect();
    assert_eq!(identities.len(), 6);
}

#[test]
fn strum_retimes_actual_upstream_ornaments_and_keeps_authored_tone_ordinals() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"chord":{"selection":"all","intervals":[7,0,7,4],"strum":3,"direction":"down"}}"#,
    )]);
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.start = ClipTick::new(0);
    let id = note.id;
    let mut ornament = source_ornament();
    ornament.pitch_offset = PitchOffset::try_from(Semitones::new(0.0).unwrap()).unwrap();
    note.ornament = Some(ornament);
    let result = transform(
        &candidate.validate(&assets).unwrap(),
        placement,
        transform_limits(),
    )
    .unwrap();
    let raw_main: Vec<_> = result
        .notes()
        .iter()
        .filter(|n| {
            n.occurrence().origin() == NoteOrigin::Authored(id) && n.occurrence().path().len() == 1
        })
        .collect();
    assert_eq!(
        raw_main
            .iter()
            .map(|n| (n.onset().get(), n.pitch().as_u8()))
            .collect::<Vec<_>>(),
        [(0, 67), (3, 67), (6, 64), (9, 60)]
    );
    let ordinals: Vec<_> = raw_main
        .iter()
        .map(|n| match n.occurrence().path()[0] {
            EmissionStep::Node {
                role: EmissionRole::ChordTone(index),
                ..
            } => index.get(),
            _ => panic!(),
        })
        .collect();
    assert_eq!(ordinals, [0, 2, 3, 1]);
    assert!(
        result
            .notes()
            .iter()
            .any(|n| n.onset().get() < 0 && n.occurrence().path().len() == 2)
    );
    assert_eq!(result.notes().len(), 16);
}

#[test]
fn quantize_handles_ties_empty_masks_and_midi_edges_without_renaming_sources() {
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"scale_quantize":{"root":0,"mask":1}}"#,
    )]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].pitch = MidiNote::new(66).unwrap();
    candidate.patterns[0].notes[1].pitch = MidiNote::MAX;
    let result = transform(
        &candidate.validate(&assets).unwrap(),
        placement,
        transform_limits(),
    )
    .unwrap();
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.pitch().as_u8())
            .collect::<Vec<_>>(),
        [72, 120]
    );
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.occurrence().path().is_empty())
    );
    let mut candidate = document.candidate();
    candidate.note_graphs[0].nodes[0].config =
        transform_config(r#"{"scale_quantize":{"root":0,"mask":0}}"#);
    let result = transform(
        &candidate.validate(&assets).unwrap(),
        placement,
        transform_limits(),
    )
    .unwrap();
    assert_eq!(result.notes(), result.sources().ornamented());
}

#[test]
fn nested_delays_retain_full_tails_zero_velocity_and_unique_same_key_branches() {
    let delay =
        transform_config(r#"{"delay":{"version":2,"delay":7680,"repeats":16,"feedback":0.0}}"#);
    let (document, _assets, placement) =
        transform_fixture(vec![delay.clone(), delay.clone(), delay]);
    let result = transform(&document, placement, transform_limits()).unwrap();
    assert_eq!(result.notes().len(), 2 * 17_usize.pow(3));
    assert_eq!(
        result.notes().last().unwrap().onset().get(),
        20 + 3 * 16 * 7680
    );
    let identities: std::collections::BTreeSet<_> =
        result.notes().iter().map(|n| n.occurrence()).collect();
    assert_eq!(identities.len(), result.notes().len());
    assert!(
        result
            .notes()
            .iter()
            .filter(|n| !n.occurrence().path().is_empty())
            .all(|n| n.velocity().as_unit() == UnitValue::MIN)
    );
    assert!(result.notes().iter().any(|n| n.duration().is_none()));
}

#[test]
fn ratchet_clips_finite_gates_and_distinguishes_explicit_zero_from_indefinite() {
    use synth_project_v2::occurrence::NoteOrigin;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"ratchet":{"step_length":10,"count":4,"decay":0.5}}"#,
    )]);
    let result = transform(&document, placement, transform_limits()).unwrap();
    let first = document.data().patterns[0].notes[0].id;
    let finite: Vec<_> = result
        .notes()
        .iter()
        .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(first))
        .collect();
    assert_eq!(
        finite
            .iter()
            .map(|n| (n.onset().get(), n.duration().unwrap().as_u64()))
            .collect::<Vec<_>>(),
        [(10, 10), (20, 10), (30, 5)]
    );
    assert_eq!(
        finite
            .iter()
            .map(|n| n.velocity().as_unit().as_normalized().as_f32())
            .collect::<Vec<_>>(),
        [1.0, 0.5, 0.25]
    );
    assert_eq!(result.notes().len(), 7);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(0));
    let result = transform(
        &candidate.validate(&assets).unwrap(),
        placement,
        transform_limits(),
    )
    .unwrap();
    let zero: Vec<_> = result
        .notes()
        .iter()
        .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(first))
        .collect();
    assert_eq!(zero.len(), 1);
    assert_eq!(zero[0].duration(), Some(TickSpan::new(0)));
    assert_eq!(result.notes().len(), 5);
}

#[test]
fn active_unsupported_nodes_and_fanout_refuse_even_on_empty_material() {
    use synth_project_v2::{note_grid::NoteGridConfig, note_transforms::*};
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"script":{"source":"invalid retained source"}}"#,
    )]);
    let graph = &document.data().note_graphs[0];
    assert_eq!(
        transform(&document, placement, transform_limits()),
        Err(NoteTransformError::Unsupported {
            graph: graph.id,
            node: graph.nodes[0].id
        })
    );
    let mut no_sources = transform_limits();
    no_sources.sources = synth_project_v2::note_sources::NoteSourceCount::new(0);
    assert!(matches!(
        transform(&document, placement, no_sources),
        Err(NoteTransformError::Sources(
            synth_project_v2::note_sources::NoteSourceError::Capacity { .. }
        ))
    ));
    let mut candidate = document.candidate();
    candidate.note_graphs[0].nodes[0].config = NoteGridConfig::Chord {
        intervals: vec![],
        selection: synth_project_v2::note_grid::ChordSelection::All,
        strum: TickSpan::new(0),
        direction: synth_project_v2::note_grid::StrumDirection::Up,
    };
    let silent = candidate.clone().validate(&assets).unwrap();
    assert!(
        transform(&silent, placement, transform_limits())
            .unwrap()
            .notes()
            .is_empty()
    );
    let next = candidate.note_graphs[0].nodes[1].id;
    let last = candidate.note_graphs[0].nodes[0].id;
    candidate.note_graphs[0].output = synth_project_v2::note_grid::NoteGridOutput::Node(next);
    candidate.note_graphs[0].nodes[1].config =
        transform_config(r#"{"ratchet":{"step_length":10,"count":17,"decay":1.0}}"#);
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    candidate.note_graphs[0]
        .edges
        .push(synth_project_v2::note_grid::NoteGridEdge {
            id: mint(&mut batch),
            from: last,
            to: next,
            signal: synth_project_v2::note_grid::NoteSignal::Notes,
            input: synth_project_v2::note_grid::NoteInput::Notes,
        });
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let invalid = candidate.clone().validate(&assets).unwrap();
    assert!(
        matches!(transform(&invalid, placement, transform_limits()), Err(NoteTransformError::FanOut { node, .. }) if node == next)
    );
    candidate.note_graphs[0].nodes[1].config = transform_config(
        r#"{"chord":{"selection":"all","intervals":[0,0,0,0,0,0,0,0,0],"strum":0,"direction":"up"}}"#,
    );
    let invalid = candidate.validate(&assets).unwrap();
    assert!(matches!(transform(&invalid, placement, transform_limits()),
        Err(NoteTransformError::FanOut { node, required, capacity })
        if node == next && required.get() == 9 && capacity.get() == 8));
}

#[test]
fn transform_budgets_refuse_whole_results_without_changing_document() {
    use synth_project_v2::note_transforms::*;
    let (document, assets, placement) = transform_fixture(vec![transform_config(
        r#"{"chord":{"selection":"all","intervals":[0,4,7],"strum":0,"direction":"up"}}"#,
    )]);
    let before = serde_json::to_vec(&document.candidate()).unwrap();
    let mut limits = transform_limits();
    limits.material = NoteMaterialCount::new(5);
    assert!(matches!(
        transform(&document, placement, limits),
        Err(NoteTransformError::Material { .. })
    ));
    limits = transform_limits();
    limits.work = NoteTransformWork::new(0);
    assert!(matches!(
        transform(&document, placement, limits),
        Err(NoteTransformError::Work { .. })
    ));
    let complete = transform(&document, placement, transform_limits()).unwrap();
    limits.work = complete.work();
    assert_eq!(complete, transform(&document, placement, limits).unwrap());
    limits.work = NoteTransformWork::new(complete.work().get() - 1);
    assert!(matches!(
        transform(&document, placement, limits),
        Err(NoteTransformError::Work { .. })
    ));
    assert_eq!(serde_json::to_vec(&document.candidate()).unwrap(), before);
    let mut candidate = document.candidate();
    let graph = candidate.note_graphs[0].id;
    candidate.patterns[0].note_graph = None;
    for note in &mut candidate.patterns[0].notes {
        note.note_graph = Some(graph);
    }
    let notes_only = candidate.validate(&assets).unwrap();
    let mut limits = transform_limits();
    limits.material = NoteMaterialCount::new(5);
    // Each note's three-record result fits, but merging the two must still refuse.
    assert!(matches!(transform(&notes_only, placement, limits),
        Err(NoteTransformError::Material { node: None, required, .. }) if required.get() == 6));
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].pitch = MidiNote::MAX;
    let outside = candidate.validate(&assets).unwrap();
    assert!(matches!(
        transform(&outside, placement, transform_limits()),
        Err(NoteTransformError::Pitch { .. })
    ));
}

#[test]
fn large_strum_offsets_remain_signed_local_material_for_later_time_admission() {
    let (document, _assets, placement) = transform_fixture(vec![transform_config(
        r#"{"chord":{"selection":"all","intervals":[0,4],"strum":18446744073709551615,"direction":"up"}}"#,
    )]);
    let result = transform(&document, placement, transform_limits()).unwrap();
    assert_eq!(result.notes().len(), 4);
    assert_eq!(
        result.notes().last().unwrap().onset().get(),
        i128::from(u64::MAX) + 20
    );
}

#[test]
fn source_output_bypasses_inactive_nodes_and_intrinsic_noops_keep_identity() {
    let (document, _assets, placement) = transform_fixture(vec![]);
    let bypass = transform(&document, placement, transform_limits()).unwrap();
    assert_eq!(bypass.notes(), bypass.sources().ornamented());
    for config in [
        r#"{"delay":{"version":2,"delay":0,"repeats":16,"feedback":0.0}}"#,
        r#"{"ratchet":{"step_length":0,"count":16,"decay":0.0}}"#,
        r#"{"ratchet":{"step_length":10,"count":0,"decay":0.0}}"#,
        r#"{"ratchet":{"step_length":10,"count":1,"decay":0.0}}"#,
    ] {
        let (document, _assets, placement) = transform_fixture(vec![transform_config(config)]);
        let result = transform(&document, placement, transform_limits()).unwrap();
        assert_eq!(result.notes(), result.sources().ornamented());
    }
}

fn prepare_sources(
    document: &ProjectDocument,
    placement: PlacementId,
    capacity: usize,
) -> Result<
    synth_project_v2::note_sources::PreparedNoteSources,
    synth_project_v2::note_sources::NoteSourceError,
> {
    use synth_project_v2::{note_sources::NoteSourceCount, occurrence::*};
    document.prepare_note_sources(
        placement,
        PlacementPass::new(2),
        TransportPass::new(3),
        NoteSourceCount::new(capacity),
    )
}

#[test]
fn prepared_sources_keep_hidden_notes_signed_graces_and_pending_intent() {
    use synth_project_v2::occurrence::NoteOrigin;
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.start = ClipTick::new(0);
    note.duration = None;
    note.ornament = Some(source_ornament());
    note.legato = true;
    note.glide = Some(NoteGlide {
        from: GlideFrom::Pitch(MidiNote::A4),
        time: NoteTime::try_from(synth_core_v2::Milliseconds::new(30.0).unwrap()).unwrap(),
        interpolation: GlideInterpolation::Continuous,
    });
    note.expression = Some(NoteExpression {
        vibrato: None,
        accent: None,
        gate: None,
        ghost: true,
        probability: Some(unit(0.0)),
    });
    let id = note.id;
    let document = candidate.validate(&assets).unwrap();
    let sources = prepare_sources(&document, placement, 6).unwrap();
    assert_eq!(sources.raw().len(), 2);
    assert_eq!(sources.ornamented().len(), 4);
    let raw = sources
        .raw()
        .iter()
        .find(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
        .unwrap();
    assert_eq!(raw.duration(), None);
    assert!(raw.legato() && raw.glide().is_some() && raw.expression().is_some());
    let graces = &sources.ornamented()[..2];
    assert_eq!(
        graces.iter().map(|n| n.onset().get()).collect::<Vec<_>>(),
        [-4, -2]
    );
    for grace in graces {
        assert_eq!(grace.duration(), Some(TickSpan::new(1)));
        assert_eq!(grace.pitch().as_u8(), raw.pitch().as_u8() + 7);
        assert!(!grace.legato());
        assert!(grace.glide().is_none() && grace.expression().is_none());
        assert_eq!(grace.note_graph(), raw.note_graph());
        assert_ne!(grace.occurrence(), raw.occurrence());
    }
    let main = &sources.ornamented()[2];
    assert_eq!(main, raw);
    // Probability zero and a bound graph are retained intent, not executed here.
    assert!(main.expression().unwrap().probability.is_some());
    assert!(main.note_graph().is_some());
    // The other note starts beyond the current pattern length and is still available.
    assert!(
        sources.ornamented()[3].onset().get()
            >= i128::from(document.data().patterns[0].length.as_u64())
    );
}

#[test]
fn prepared_sources_use_authored_tie_order_and_ignore_storage_order() {
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    for note in &mut candidate.patterns[0].notes {
        note.start = ClipTick::new(0);
    }
    candidate.patterns[0].note_order.reverse();
    let order = candidate.patterns[0].note_order.clone();
    let document = candidate.validate(&assets).unwrap();
    let sources = prepare_sources(&document, placement, 4).unwrap();
    use synth_project_v2::occurrence::NoteOrigin;
    assert_eq!(
        sources
            .raw()
            .iter()
            .map(|n| n.occurrence().origin())
            .collect::<Vec<_>>(),
        order
            .iter()
            .map(|id| NoteOrigin::Authored(*id))
            .collect::<Vec<_>>()
    );
    assert_eq!(sources.raw(), sources.ornamented());
    let mut reordered = document.candidate();
    reordered.patterns[0].notes.reverse();
    reordered.note_graphs[0].nodes.reverse();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(sources, prepare_sources(&reordered, placement, 4).unwrap());
    // An authored tie-order edit changes ordering, never the notes' logical names.
    let mut edited = document.candidate();
    edited.patterns[0].note_order.reverse();
    let edited = prepare_sources(&edited.validate(&assets).unwrap(), placement, 4).unwrap();
    assert_eq!(sources.raw()[0].occurrence(), edited.raw()[1].occurrence());
}

#[test]
fn source_budget_and_hit_ceiling_refuse_without_mutating_or_truncating() {
    use synth_project_v2::note_sources::*;
    let (document, assets, placement) = occurrence_fixture();
    let original = serde_json::to_vec(&document.candidate()).unwrap();
    assert_eq!(
        prepare_sources(&document, placement, 3),
        Err(NoteSourceError::Capacity {
            required: NoteSourceCount::new(4),
            capacity: NoteSourceCount::new(3),
        })
    );
    assert_eq!(serde_json::to_vec(&document.candidate()).unwrap(), original);
    assert!(prepare_sources(&document, placement, 4).is_ok());
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    let id = note.id;
    let mut ornament = source_ornament();
    ornament.count = OrnamentHitCount::new(65);
    note.ornament = Some(ornament);
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        prepare_sources(&document, placement, 1000),
        Err(NoteSourceError::OrnamentCapacity {
            note: id,
            requested: OrnamentHitCount::new(65),
            maximum: MAX_SOURCE_ORNAMENT_HITS,
        })
    );
    assert_eq!(
        document.data().patterns[0].notes[0]
            .ornament
            .as_ref()
            .unwrap()
            .count
            .as_u32(),
        65
    );
}

#[test]
fn large_ornament_spans_and_binary32_gate_products_keep_integer_precision() {
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.start = ClipTick::new(0);
    let id = note.id;
    let mut ornament = source_ornament();
    ornament.count = OrnamentHitCount::new(4);
    let spacing = u64::MAX / 3;
    ornament.spacing = TickSpan::new(spacing);
    note.ornament = Some(ornament);
    let document = candidate.validate(&assets).unwrap();
    let sources = prepare_sources(&document, placement, 7).unwrap();
    use synth_project_v2::occurrence::NoteOrigin;
    let hits: Vec<_> = sources
        .ornamented()
        .iter()
        .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
        .collect();
    assert_eq!(
        hits.iter().map(|n| n.onset().get()).collect::<Vec<_>>(),
        [
            -i128::from(u64::MAX),
            -2 * i128::from(spacing),
            -i128::from(spacing),
            0
        ]
    );
    assert_eq!(hits[0].duration(), Some(TickSpan::new(spacing / 2)));
    assert_eq!(hits[1].duration(), Some(TickSpan::new(spacing / 2)));
}

#[test]
fn ornament_noops_zero_spacing_curves_and_main_positions_are_explicit() {
    let (document, assets, placement) = occurrence_fixture();
    let baseline = prepare_sources(&document, placement, 4).unwrap();
    for count in [0, 1] {
        let mut candidate = document.candidate();
        let mut ornament = source_ornament();
        ornament.count = OrnamentHitCount::new(count);
        candidate.patterns[0].notes[0].ornament = Some(ornament);
        let prepared =
            prepare_sources(&candidate.validate(&assets).unwrap(), placement, 4).unwrap();
        assert_eq!(prepared, baseline);
    }
    for curve in [
        OrnamentSpacing::Even,
        OrnamentSpacing::Accelerate,
        OrnamentSpacing::Decelerate,
    ] {
        for count in [2, 3, 64] {
            for mode in [OrnamentPlacement::LeadIn, OrnamentPlacement::OnBeat] {
                let mut candidate = document.candidate();
                let note = &mut candidate.patterns[0].notes[0];
                note.start = ClipTick::new(100);
                note.duration = Some(TickSpan::new(0));
                let id = note.id;
                let mut ornament = source_ornament();
                ornament.count = OrnamentHitCount::new(count);
                ornament.spacing = TickSpan::new(0);
                ornament.spacing_curve = curve;
                ornament.placement = mode;
                ornament.grace_gate = UnitValue::MIN;
                note.ornament = Some(ornament);
                let prepared =
                    prepare_sources(&candidate.validate(&assets).unwrap(), placement, 67).unwrap();
                use synth_project_v2::occurrence::NoteOrigin;
                let hits: Vec<_> = prepared
                    .ornamented()
                    .iter()
                    .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
                    .collect();
                assert_eq!(hits.len(), count as usize);
                assert!(
                    hits.windows(2)
                        .all(|pair| pair[1].onset().get() == pair[0].onset().get() + 1)
                );
                let main = hits
                    .iter()
                    .find(|n| n.occurrence().path().is_empty())
                    .unwrap();
                assert_eq!(main.onset().get(), 100);
                assert_eq!(main.duration(), Some(TickSpan::new(0)));
                assert!(
                    hits.iter()
                        .filter(|n| !n.occurrence().path().is_empty())
                        .all(|n| n.duration() == Some(TickSpan::new(1)))
                );
            }
        }
    }
}

#[test]
fn out_of_range_grace_pitch_refuses_instead_of_dropping_a_hit() {
    use synth_project_v2::note_sources::NoteSourceError;
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    let id = note.id;
    note.pitch = MidiNote::MAX;
    note.ornament = Some(source_ornament());
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        prepare_sources(&document, placement, 6),
        Err(NoteSourceError::GracePitch { note: id })
    );
}

#[test]
fn ornament_curves_have_distinct_exact_tie_rounding() {
    let (document, assets, placement) = occurrence_fixture();
    for (curve, expected) in [
        (OrnamentSpacing::Even, [0, 10, 20, 30, 40]),
        (OrnamentSpacing::Accelerate, [0, 18, 30, 38, 40]),
        (OrnamentSpacing::Decelerate, [0, 3, 10, 23, 40]),
    ] {
        let mut candidate = document.candidate();
        let note = &mut candidate.patterns[0].notes[0];
        note.start = ClipTick::new(0);
        let id = note.id;
        let mut ornament = source_ornament();
        ornament.count = OrnamentHitCount::new(5);
        ornament.spacing = TickSpan::new(10);
        ornament.spacing_curve = curve;
        ornament.placement = OrnamentPlacement::OnBeat;
        note.ornament = Some(ornament);
        let sources = prepare_sources(&candidate.validate(&assets).unwrap(), placement, 8).unwrap();
        use synth_project_v2::occurrence::NoteOrigin;
        assert_eq!(
            sources
                .ornamented()
                .iter()
                .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
                .map(|n| n.onset().get())
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn grace_gate_extremes_and_subnormal_values_have_exact_duration_laws() {
    let (document, assets, placement) = occurrence_fixture();
    for (gate, duration) in [
        (1.0, u64::MAX),
        (0.5, u64::MAX / 2),
        (0.0, 1),
        (f32::from_bits(1), 1),
    ] {
        let mut candidate = document.candidate();
        let note = &mut candidate.patterns[0].notes[0];
        note.start = ClipTick::new(0);
        let mut ornament = source_ornament();
        ornament.count = OrnamentHitCount::new(2);
        ornament.spacing = TickSpan::new(u64::MAX);
        ornament.grace_gate = unit(gate);
        note.ornament = Some(ornament);
        let sources = prepare_sources(&candidate.validate(&assets).unwrap(), placement, 5).unwrap();
        assert_eq!(
            sources.ornamented()[0].duration(),
            Some(TickSpan::new(duration))
        );
    }
}

#[test]
fn ornament_dynamics_and_fractional_grace_offsets_have_declared_source_laws() {
    let (document, assets, placement) = occurrence_fixture();
    for dynamics in [OrnamentDynamics::Crescendo, OrnamentDynamics::Decrescendo] {
        for (offset, midi) in [(0.49, 60), (0.5, 61), (-0.5, 59)] {
            let mut candidate = document.candidate();
            let note = &mut candidate.patterns[0].notes[0];
            note.pitch = MidiNote::C4;
            note.velocity = NoteVelocity::new(UnitValue::MAX);
            let id = note.id;
            let mut ornament = source_ornament();
            ornament.dynamics = dynamics;
            ornament.pitch_offset = PitchOffset::try_from(Semitones::new(offset).unwrap()).unwrap();
            note.ornament = Some(ornament);
            let sources =
                prepare_sources(&candidate.validate(&assets).unwrap(), placement, 6).unwrap();
            use synth_project_v2::occurrence::NoteOrigin;
            let hits: Vec<_> = sources
                .ornamented()
                .iter()
                .filter(|n| n.occurrence().origin() == NoteOrigin::Authored(id))
                .collect();
            assert_eq!(hits[0].pitch().as_u8(), midi);
            assert_eq!(hits[1].pitch().as_u8(), midi);
            assert_eq!(hits[2].pitch(), MidiNote::C4);
            let levels: Vec<_> = hits
                .iter()
                .map(|n| n.velocity().as_unit().as_normalized().as_f32())
                .collect();
            let expected = if dynamics == OrnamentDynamics::Crescendo {
                [0.35, 0.675, 1.0]
            } else {
                [1.0, 0.675, 0.35]
            };
            assert!(
                levels
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| (*a - b).abs() < 1.0e-6)
            );
        }
    }
}

#[test]
fn logical_note_sources_keep_full_namespace_placement_passes_and_authored_identity() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = occurrence_fixture();
    let pattern = &document.data().patterns[0];
    let zero = PlacementPass::new(0);
    let transport = TransportPass::new(0);
    assert_eq!(pattern.notes[0].pitch, pattern.notes[1].pitch);
    let first = document
        .note_occurrence(placement, pattern.notes[0].id, zero, transport)
        .unwrap();
    let second = document
        .note_occurrence(placement, pattern.notes[1].id, zero, transport)
        .unwrap();
    assert_ne!(first, second);
    assert_eq!(first.namespace(), document.data().allocation.namespace());
    assert_eq!(first.placement(), Some(placement));
    assert_eq!(first.pattern(), pattern.id);
    assert_eq!(first.origin(), NoteOrigin::Authored(pattern.notes[0].id));
    assert!(first.path().is_empty());
    assert_ne!(
        first,
        document
            .note_occurrence(
                placement,
                pattern.notes[0].id,
                PlacementPass::new(1),
                transport
            )
            .unwrap()
    );
    assert_ne!(
        first,
        document
            .note_occurrence(placement, pattern.notes[0].id, zero, TransportPass::new(1))
            .unwrap()
    );
    let mut namespace = serde_json::to_value(document.candidate()).unwrap();
    namespace["allocation"]["namespace"] =
        serde_json::to_value(ProjectNamespace::from_bytes([42; 16])).unwrap();
    let other = serde_json::from_value::<ProjectCandidate>(namespace)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_ne!(
        first,
        other
            .note_occurrence(placement, pattern.notes[0].id, zero, transport)
            .unwrap()
    );
    let mut copied = document.candidate();
    let authority = AllocationAuthority::open(copied.allocation.clone());
    let mut batch = authority.begin();
    let mut placement_copy = copied.placements[0].clone();
    let synth_project_v2::timeline::Placement::Pattern(p) = &mut placement_copy else {
        panic!()
    };
    p.id = mint(&mut batch);
    let copied_id = p.id;
    copied.placements.push(placement_copy);
    copied.allocation = batch.candidate_snapshot(&authority).unwrap();
    let copied = copied.validate(&assets).unwrap();
    assert_ne!(
        first,
        copied
            .note_occurrence(copied_id, pattern.notes[0].id, zero, transport)
            .unwrap()
    );
}

#[test]
fn generated_sources_name_host_node_and_trigger_without_storage_positions() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = occurrence_fixture();
    let pattern = &document.data().patterns[0];
    let node = document.data().note_graphs[0].nodes[4].id;
    let source = document
        .generated_occurrence(
            placement,
            NoteHost::Pattern(pattern.id),
            node,
            LocalNoteTick::new(240),
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    assert_ne!(
        source,
        document
            .generated_occurrence(
                placement,
                NoteHost::Pattern(pattern.id),
                node,
                LocalNoteTick::new(480),
                PlacementPass::new(0),
                TransportPass::new(0)
            )
            .unwrap()
    );
    let note_source = document
        .generated_occurrence(
            placement,
            NoteHost::Note(pattern.notes[0].id),
            node,
            LocalNoteTick::new(240),
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    assert_ne!(source, note_source);
    assert_ne!(
        note_source,
        document
            .generated_occurrence(
                placement,
                NoteHost::Note(pattern.notes[1].id),
                node,
                LocalNoteTick::new(240),
                PlacementPass::new(0),
                TransportPass::new(0)
            )
            .unwrap()
    );
    let mut reordered = document.candidate();
    reordered.patterns[0].notes.reverse();
    reordered.note_graphs[0].nodes.reverse();
    reordered.note_graphs[0].edges.reverse();
    reordered.tracks.reverse();
    let reordered = reordered.validate(&assets).unwrap();
    assert_eq!(
        source,
        reordered
            .generated_occurrence(
                placement,
                NoteHost::Pattern(pattern.id),
                node,
                LocalNoteTick::new(240),
                PlacementPass::new(0),
                TransportPass::new(0)
            )
            .unwrap()
    );
    assert_eq!(
        document.generated_occurrence(
            placement,
            NoteHost::Pattern(pattern.id),
            document.data().note_graphs[0].nodes[0].id,
            LocalNoteTick::new(0),
            PlacementPass::new(0),
            TransportPass::new(0)
        ),
        Err(OccurrenceError::NodeKind)
    );
}

#[test]
fn semantic_emission_paths_keep_shared_node_scopes_and_branches_distinct() {
    use synth_project_v2::occurrence::*;
    let (document, _, placement) = occurrence_fixture();
    let pattern = &document.data().patterns[0];
    let note = pattern.notes[0].id;
    let chord = document.data().note_graphs[0].nodes[1].id;
    let source = document
        .note_occurrence(
            placement,
            note,
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    let step = |host, ordinal| EmissionStep::Node {
        host,
        node: chord,
        role: EmissionRole::ChordTone(EmissionOrdinal::new(ordinal)),
    };
    let note_scoped = document
        .append_note_emission(&source, step(NoteHost::Note(note), 0))
        .unwrap();
    let pattern_scoped = document
        .append_note_emission(&source, step(NoteHost::Pattern(pattern.id), 0))
        .unwrap();
    assert_ne!(note_scoped, pattern_scoped);
    assert_ne!(
        pattern_scoped,
        document
            .append_note_emission(&source, step(NoteHost::Pattern(pattern.id), 1))
            .unwrap()
    );
    let both = document
        .append_note_emission(&note_scoped, step(NoteHost::Pattern(pattern.id), 0))
        .unwrap();
    assert_eq!(
        both.path(),
        &[
            step(NoteHost::Note(note), 0),
            step(NoteHost::Pattern(pattern.id), 0)
        ]
    );
    assert_eq!(
        document.append_note_emission(&pattern_scoped, step(NoteHost::Note(note), 0)),
        Err(OccurrenceError::Stage)
    );
    assert_eq!(
        document.append_note_emission(&source, step(NoteHost::Note(pattern.notes[1].id), 0)),
        Err(OccurrenceError::Host)
    );
    assert_eq!(
        document.append_note_emission(&source, step(NoteHost::Pattern(pattern.id), 3)),
        Err(OccurrenceError::Ordinal)
    );
}

#[test]
fn stale_or_foreign_occurrence_paths_cannot_be_extended_in_a_new_snapshot() {
    use synth_project_v2::note_grid::NoteGridConfig;
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = occurrence_fixture();
    let pattern = &document.data().patterns[0];
    let chord = document.data().note_graphs[0].nodes[1].id;
    let source = document
        .note_occurrence(
            placement,
            pattern.notes[0].id,
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    let step = EmissionStep::Node {
        host: NoteHost::Pattern(pattern.id),
        node: chord,
        role: EmissionRole::ChordTone(EmissionOrdinal::new(0)),
    };
    let derived = document.append_note_emission(&source, step).unwrap();
    let mut changed = document.candidate();
    changed.note_graphs[0].nodes[1].config = NoteGridConfig::Script {
        source: String::new(),
    };
    let changed = changed.validate(&assets).unwrap();
    assert_eq!(
        changed.append_note_emission(&derived, step),
        Err(OccurrenceError::NodeKind)
    );
    let dsp_step = EmissionStep::Node {
        host: NoteHost::Pattern(pattern.id),
        node: document.data().instruments[0].patch.graph.nodes[0].id,
        role: EmissionRole::ChordTone(EmissionOrdinal::new(0)),
    };
    assert_eq!(
        document.append_note_emission(&source, dsp_step),
        Err(OccurrenceError::NodeOwner)
    );
    let mut other = serde_json::to_value(document.candidate()).unwrap();
    other["allocation"]["namespace"] =
        serde_json::to_value(ProjectNamespace::from_bytes([43; 16])).unwrap();
    let other = serde_json::from_value::<ProjectCandidate>(other)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(
        other.append_note_emission(&source, step),
        Err(OccurrenceError::SourceContext)
    );
}

#[test]
fn logical_emission_roles_validate_ordinals_without_truncating_native_intent() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].ornament = Some(Ornament {
        count: OrnamentHitCount::new(3),
        spacing: TickSpan::new(240),
        spacing_curve: OrnamentSpacing::Even,
        dynamics: OrnamentDynamics::Flat,
        placement: OrnamentPlacement::LeadIn,
        pitch_offset: PitchOffset::try_from(Semitones::new(0.0).unwrap()).unwrap(),
        grace_gate: unit(0.5),
    });
    let document = candidate.validate(&assets).unwrap();
    let pattern = &document.data().patterns[0];
    let source = document
        .note_occurrence(
            placement,
            pattern.notes[0].id,
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    let ornament = |index| EmissionStep::Ornament {
        hit: EmissionOrdinal::new(index),
    };
    assert_ne!(
        document.append_note_emission(&source, ornament(0)).unwrap(),
        document.append_note_emission(&source, ornament(1)).unwrap()
    );
    assert_eq!(
        document.append_note_emission(&source, ornament(3)),
        Err(OccurrenceError::Ordinal)
    );
    for (node_index, valid_role, invalid_role) in [
        (
            2,
            EmissionRole::ArpeggiatorVoice {
                step_tick: LocalNoteTick::new(1920),
                voice: EmissionOrdinal::new(0),
            },
            EmissionRole::ArpeggiatorVoice {
                step_tick: LocalNoteTick::new(1920),
                voice: EmissionOrdinal::new(1),
            },
        ),
        (
            10,
            EmissionRole::DelayEcho(EmissionOrdinal::new(16)),
            EmissionRole::DelayEcho(EmissionOrdinal::new(0)),
        ),
        (
            11,
            EmissionRole::RatchetHit(EmissionOrdinal::new(31)),
            EmissionRole::RatchetHit(EmissionOrdinal::new(32)),
        ),
    ] {
        let step = |role| EmissionStep::Node {
            host: NoteHost::Pattern(pattern.id),
            node: document.data().note_graphs[0].nodes[node_index].id,
            role,
        };
        let emitted = document
            .append_note_emission(&source, step(valid_role))
            .unwrap();
        assert_eq!(emitted.path(), &[step(valid_role)]);
        assert_eq!(
            document.append_note_emission(&source, step(invalid_role)),
            Err(OccurrenceError::Ordinal)
        );
        assert_eq!(
            document.append_note_emission(&emitted, ornament(0)),
            Err(OccurrenceError::Stage)
        );
    }
}

#[test]
fn logical_sources_cover_negative_derived_time_and_distinct_arpeggiator_steps() {
    use synth_project_v2::occurrence::*;
    let (document, _, placement) = occurrence_fixture();
    let pattern = &document.data().patterns[0];
    let graph = &document.data().note_graphs[0];
    let generated = document
        .generated_occurrence(
            placement,
            NoteHost::Pattern(pattern.id),
            graph.nodes[4].id,
            LocalNoteTick::new(-240),
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    assert!(
        matches!(generated.origin(), NoteOrigin::Generated { trigger, .. } if trigger.get() == -240)
    );
    let source = document
        .note_occurrence(
            placement,
            pattern.notes[0].id,
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    let step = |tick| EmissionStep::Node {
        host: NoteHost::Pattern(pattern.id),
        node: graph.nodes[2].id,
        role: EmissionRole::ArpeggiatorVoice {
            step_tick: LocalNoteTick::new(tick),
            voice: EmissionOrdinal::new(0),
        },
    };
    assert_ne!(
        document.append_note_emission(&source, step(1920)).unwrap(),
        document.append_note_emission(&source, step(2160)).unwrap()
    );
    assert!(document.append_note_emission(&source, step(-240)).is_ok());
}

#[test]
fn ornament_main_hit_has_one_canonical_source_name_and_stale_aliases_refuse() {
    use synth_project_v2::occurrence::*;
    let (document, assets, placement) = occurrence_fixture();
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(0);
    candidate.patterns[0].notes[0].ornament = Some(Ornament {
        count: OrnamentHitCount::new(3),
        spacing: TickSpan::new(240),
        spacing_curve: OrnamentSpacing::Even,
        dynamics: OrnamentDynamics::Flat,
        placement: OrnamentPlacement::LeadIn,
        pitch_offset: PitchOffset::try_from(Semitones::new(0.0).unwrap()).unwrap(),
        grace_gate: unit(0.5),
    });
    let document = candidate.validate(&assets).unwrap();
    let pattern = &document.data().patterns[0];
    let source = document
        .note_occurrence(
            placement,
            pattern.notes[0].id,
            PlacementPass::new(0),
            TransportPass::new(0),
        )
        .unwrap();
    assert_eq!(
        document
            .append_note_emission(
                &source,
                EmissionStep::Ornament {
                    hit: EmissionOrdinal::new(2)
                }
            )
            .unwrap(),
        source
    );
    let grace = document
        .append_note_emission(
            &source,
            EmissionStep::Ornament {
                hit: EmissionOrdinal::new(0),
            },
        )
        .unwrap();
    assert_ne!(grace, source); // Its derived onset is before zero; no unsigned time is required to name it.
    let delay = EmissionStep::Node {
        host: NoteHost::Pattern(pattern.id),
        node: document.data().note_graphs[0].nodes[10].id,
        role: EmissionRole::DelayEcho(EmissionOrdinal::new(1)),
    };
    assert!(document.append_note_emission(&grace, delay).is_ok());
    let mut changed = document.candidate();
    changed.patterns[0].notes[0]
        .ornament
        .as_mut()
        .unwrap()
        .placement = OrnamentPlacement::OnBeat;
    let changed = changed.validate(&assets).unwrap();
    assert_eq!(
        changed
            .append_note_emission(
                &source,
                EmissionStep::Ornament {
                    hit: EmissionOrdinal::new(0)
                }
            )
            .unwrap(),
        source
    );
    assert_eq!(
        changed.append_note_emission(&grace, delay),
        Err(OccurrenceError::NonCanonicalPath)
    );
    let mut removed = document.candidate();
    removed.patterns[0].notes[0].ornament = None;
    let removed = removed.validate(&assets).unwrap();
    assert_eq!(
        removed.append_note_emission(&grace, delay),
        Err(OccurrenceError::Ornament)
    );
}

fn script_config(source: &str) -> synth_project_v2::note_grid::NoteGridConfig {
    synth_project_v2::note_grid::NoteGridConfig::Script {
        source: source.to_owned(),
    }
}
fn scripted(
    document: &ProjectDocument,
    placement: PlacementId,
) -> Result<
    synth_project_v2::note_transforms::PreparedScriptedNoteTransforms,
    synth_project_v2::note_transforms::ScriptedNoteTransformError,
> {
    use synth_project_v2::{note_generation::GeneratorWindow, occurrence::*};
    document.prepare_scripted_note_transforms(
        placement,
        PlacementPass::new(0),
        TransportPass::new(0),
        GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(10_000)).unwrap(),
        transform_limits(),
        NoteClockSegmentCount::new(32),
    )
}

#[test]
fn script_preserves_exact_unwritten_wide_fields_occurrences_and_metadata() {
    let (document, assets, placement) = transform_fixture(vec![script_config("out.gate = 1")]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(u64::MAX - 100);
    candidate.patterns[0].notes[1].start = ClipTick::new(0);
    candidate.patterns[0].notes[1].duration = Some(TickSpan::new(u64::MAX));
    candidate.patterns[0].notes[0].legato = true;
    let document = candidate.validate(&assets).unwrap();
    let actual = scripted(&document, placement).unwrap();
    let mut baseline = document.candidate();
    baseline.note_graphs[0].output = synth_project_v2::note_grid::NoteGridOutput::Source;
    let baseline = baseline.validate(&assets).unwrap();
    let expected = arpeggiate(&baseline, placement, 0, 10_000).unwrap();
    assert_eq!(actual.notes(), expected.notes());
    assert!(
        actual
            .notes()
            .iter()
            .any(|n| n.duration() == Some(TickSpan::new(u64::MAX)))
    );
}

#[test]
fn script_outputs_apply_two_roundings_and_keep_no_duration_gate_semantics() {
    let (document, _, placement) = transform_fixture(vec![script_config(
        "out.pitch = 127.5\nout.vel = 0.25\nout.dur = 2.5\nout.gate = 0.5",
    )]);
    let result = scripted(&document, placement).unwrap();
    assert!(!result.notes().is_empty());
    for note in result.notes() {
        assert_eq!(note.pitch(), MidiNote::new(127).unwrap());
        assert_eq!(note.velocity().as_unit(), unit(0.25));
        assert_eq!(note.duration(), Some(TickSpan::new(2)));
    }
    let (document, _, placement) =
        transform_fixture(vec![script_config("out.dur = -1\nout.gate = 0")]);
    assert!(
        scripted(&document, placement)
            .unwrap()
            .notes()
            .iter()
            .all(|n| n.duration().is_none())
    );
}

#[test]
fn script_sentinels_and_nonfinite_sanitization_are_explicit() {
    let (document, _, placement) = transform_fixture(vec![script_config("out.vel = -1")]);
    let result = scripted(&document, placement).unwrap();
    assert!(result.notes().is_empty());
    assert!(result.script_rejections().get() > 0);
    assert_eq!(result.probability_rejections().get(), 0);
    let (document, _, placement) =
        transform_fixture(vec![script_config("out.vel = -0.0\nout.dur = -0.0")]);
    let result = scripted(&document, placement).unwrap();
    assert!(result.notes().iter().all(
        |n| n.velocity().as_unit() == UnitValue::MIN && n.duration() == Some(TickSpan::new(0))
    ));
    let (document, _, placement) = transform_fixture(vec![script_config(
        "out.vel = -exp(1000)\nout.pitch = exp(1000)\nout.dur = exp(1000)\nout.gate = exp(1000)",
    )]);
    let result = scripted(&document, placement).unwrap();
    assert!(!result.notes().is_empty());
    assert_eq!(result.script_rejections().get(), 0);
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.pitch() == MidiNote::new(0).unwrap()
                && n.velocity().as_unit() == UnitValue::MIN
                && n.duration() == Some(TickSpan::new(0)))
    );
}

#[test]
fn invalid_active_scripts_refuse_before_empty_or_probability_rejected_execution() {
    use synth_project_v2::{
        note_script::NoteScriptError, note_transforms::ScriptedNoteTransformError,
    };
    let (document, assets, placement) = transform_fixture(vec![
        transform_config(r#"{"probability_gate":{"probability":0.0,"seed":"0"}}"#),
        script_config("out.pitch = missing"),
    ]);
    let graph = document.data().note_graphs[0].id;
    let node = document.data().note_graphs[0].nodes[1].id;
    assert!(
        matches!(scripted(&document, placement), Err(ScriptedNoteTransformError::Script { graph: g, node: n, cause: NoteScriptError::Compilation { diagnostics } }) if g == graph && n == node && !diagnostics.is_empty())
    );
    let mut candidate = document.candidate();
    candidate.patterns[0].notes.clear();
    candidate.patterns[0].note_order.clear();
    candidate.editor.note_lanes.clear();
    let empty = candidate.validate(&assets).unwrap();
    assert!(matches!(
        scripted(&empty, placement),
        Err(ScriptedNoteTransformError::Script {
            cause: NoteScriptError::Compilation { .. },
            ..
        })
    ));
}

#[test]
fn inactive_scripts_remain_editable_and_legacy_entry_points_keep_refusing_active_scripts() {
    let (document, assets, placement) =
        transform_fixture(vec![script_config("out.pitch = missing")]);
    assert!(matches!(
        arpeggiate(&document, placement, 0, 100),
        Err(
            synth_project_v2::note_transforms::ArpeggiatedNoteTransformError::Transform(
                synth_project_v2::note_transforms::NoteTransformError::Unsupported { .. }
            )
        )
    ));
    let mut candidate = document.candidate();
    candidate.note_graphs[0].output = synth_project_v2::note_grid::NoteGridOutput::Source;
    assert!(
        !scripted(&candidate.validate(&assets).unwrap(), placement)
            .unwrap()
            .notes()
            .is_empty()
    );
}

#[test]
fn script_warnings_are_retained_with_graph_node_and_source_span() {
    let (document, _, placement) =
        transform_fixture(vec![script_config("arr t = [1, 2]\nout.pitch = t[99]")]);
    let result = scripted(&document, placement).unwrap();
    assert_eq!(result.diagnostics().len(), 1);
    let warning = &result.diagnostics()[0];
    assert_eq!(warning.graph, document.data().note_graphs[0].id);
    assert_eq!(warning.node, document.data().note_graphs[0].nodes[0].id);
    assert_eq!(
        warning.diagnostic.severity,
        synth_script_v2::Severity::Warning
    );
    assert!(warning.diagnostic.span.end > warning.diagnostic.span.start);
}

#[test]
fn script_reads_incoming_tick_fields_and_unwired_controls_without_device_context() {
    let (document, _, placement) = transform_fixture(vec![script_config(
        "out.pitch = tick\nout.vel = in1 + in2 + in3 + in4\nout.dur = note_dur",
    )]);
    let result = scripted(&document, placement).unwrap();
    assert!(
        result
            .notes()
            .iter()
            .any(|n| n.pitch() == MidiNote::new(10).unwrap())
    );
    assert!(
        result
            .notes()
            .iter()
            .any(|n| n.pitch() == MidiNote::new(20).unwrap())
    );
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.velocity().as_unit() == UnitValue::MIN)
    );
    assert!(result.notes().iter().any(|n| n.duration().is_none()));
}

#[test]
fn script_random_is_repeatable_host_qualified_and_rerolls_transport_passes() {
    use synth_project_v2::{note_generation::GeneratorWindow, occurrence::*};
    let (document, assets, placement) =
        transform_fixture(vec![script_config("out.vel = rand(0, 1)")]);
    let first = scripted(&document, placement).unwrap();
    assert_eq!(first, scripted(&document, placement).unwrap());
    let repeated = document
        .prepare_scripted_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(1),
            GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(10_000)).unwrap(),
            transform_limits(),
            NoteClockSegmentCount::new(32),
        )
        .unwrap();
    assert_ne!(first.notes()[0].velocity(), repeated.notes()[0].velocity());
    let mut candidate = document.candidate();
    candidate.patterns[0].notes.reverse();
    let reordered = scripted(&candidate.validate(&assets).unwrap(), placement).unwrap();
    let by_occurrence =
        |result: &synth_project_v2::note_transforms::PreparedScriptedNoteTransforms| {
            result
                .notes()
                .iter()
                .map(|n| (n.occurrence().clone(), n.velocity()))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
    assert_eq!(by_occurrence(&first), by_occurrence(&reordered));
}

#[test]
fn script_binds_all_four_wired_scalar_ports_and_refuses_invalid_control_evaluators() {
    use synth_project_v2::note_grid::*;
    let (document, assets, placement) = transform_fixture(vec![script_config(
        "out.pitch = in1*10 + in2*20 + in3*30 + in4*40",
    )]);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph = &mut candidate.note_graphs[0];
    let target = graph.nodes[0].id;
    for (i, level) in [0.1, 0.2, 0.3, 0.4].into_iter().enumerate() {
        graph.nodes[i + 1].config = NoteGridConfig::StepLfo {
            steps: vec![unit(level)],
            step_length: TickSpan::new(10),
        };
        graph.edges.push(NoteGridEdge {
            id: mint(&mut batch),
            from: graph.nodes[i + 1].id,
            to: target,
            signal: NoteSignal::Value,
            input: NoteInput::Control(port(&format!("in{}", i + 1))),
        });
    }
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let result = scripted(&document, placement).unwrap();
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.pitch() == MidiNote::new(30).unwrap())
    );
    let mut candidate = document.candidate();
    candidate.note_graphs[0].nodes[4].config = NoteGridConfig::StepLfo {
        steps: vec![unit(0.4); 65],
        step_length: TickSpan::new(10),
    };
    let document = candidate.validate(&assets).unwrap();
    assert!(matches!(
        scripted(&document, placement),
        Err(
            synth_project_v2::note_transforms::ScriptedNoteTransformError::Script {
                cause: synth_project_v2::note_script::NoteScriptError::Control(_),
                ..
            }
        )
    ));
}

#[test]
fn script_control_sampling_uses_actual_incoming_onsets_and_preserves_chord_occurrences() {
    use synth_project_v2::note_grid::*;
    let (document, assets, placement) = transform_fixture(vec![
        transform_config(
            r#"{"chord":{"selection":"all","intervals":[0,7],"strum":0,"direction":"up"}}"#,
        ),
        script_config("out.pitch = 60 + in4*12"),
    ]);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph = &mut candidate.note_graphs[0];
    graph.nodes[7].config = NoteGridConfig::StepLfo {
        steps: vec![UnitValue::MIN, UnitValue::MAX],
        step_length: TickSpan::new(10),
    };
    graph.edges.push(NoteGridEdge {
        id: mint(&mut batch),
        from: graph.nodes[7].id,
        to: graph.nodes[1].id,
        signal: NoteSignal::Value,
        input: NoteInput::Control(port("in4")),
    });
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let result = scripted(&document, placement).unwrap();
    for note in result.notes() {
        assert_eq!(
            note.pitch(),
            MidiNote::new(if note.onset().get() == 10 { 72 } else { 60 }).unwrap()
        );
        assert_eq!(note.occurrence().path().len(), 1);
    }
}

#[test]
fn script_weight_charges_the_complete_scale_snap_table_and_refuses_partial_material() {
    use synth_project_v2::{note_generation::GeneratorWindow, note_transforms::*, occurrence::*};
    let long = format!(
        "arr t = [{}]\nout.pitch = scale_snap(note_pitch, t)",
        vec!["0"; 256].join(",")
    );
    let mut short = "arr t = [0]\nout.pitch = scale_snap(note_pitch, t)".to_owned();
    short.extend(std::iter::repeat_n(' ', long.len() - short.len()));
    let (small, _, p_small) = transform_fixture(vec![script_config(&short)]);
    let (large, _, p_large) = transform_fixture(vec![script_config(&long)]);
    let small_result = scripted(&small, p_small).unwrap();
    let result = scripted(&large, p_large).unwrap();
    assert_eq!(
        result.work().get() - small_result.work().get(),
        3 * 255 * result.notes().len()
    );
    let mut limits = transform_limits();
    limits.work = NoteTransformWork::new(result.work().get() - 1);
    assert!(matches!(
        large.prepare_scripted_note_transforms(
            p_large,
            PlacementPass::new(0),
            TransportPass::new(0),
            GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(10_000)).unwrap(),
            limits,
            NoteClockSegmentCount::new(32)
        ),
        Err(ScriptedNoteTransformError::Transform(
            NoteTransformError::Work { .. }
        ))
    ));
}

#[test]
fn script_uses_negative_ornament_onsets_and_fixed_implicit_clock_bindings() {
    let (document, assets, placement) =
        transform_fixture(vec![script_config("out.vel = tick < 0 ? 0.2 : 0.8")]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(1);
    candidate.patterns[0].notes[0].ornament = Some(source_ornament());
    let document = candidate.validate(&assets).unwrap();
    let result = scripted(&document, placement).unwrap();
    assert!(result.notes().iter().any(|n| n.onset().get() < 0));
    for note in result.notes() {
        assert_eq!(
            note.velocity().as_unit(),
            unit(if note.onset().get() < 0 { 0.2 } else { 0.8 })
        );
    }
    let (document, _, placement) = transform_fixture(vec![script_config(
        "out.vel = lag(note_vel, note_pitch * 0.0001)",
    )]);
    let result = scripted(&document, placement).unwrap();
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.velocity().as_unit().as_normalized().as_f32() > 0.0
                && n.velocity().as_unit().as_normalized().as_f32() < 1.0)
    );
}

#[test]
fn scripted_errors_report_execution_and_preparation_failures_without_nested_aliases() {
    use synth_project_v2::{
        note_arpeggiator::ArpeggiatorError, note_transforms::ScriptedNoteTransformError,
    };
    let (document, _, placement) = arp_fixture(vec![
        arp_config("up", json!({"milli_hertz":u32::MAX})),
        script_config("out.vel = 0.5"),
    ]);
    assert!(matches!(
        scripted(&document, placement),
        Err(ScriptedNoteTransformError::Arpeggiator {
            cause: ArpeggiatorError::Collision { .. },
            ..
        })
    ));
    let (document, assets, placement) = transform_fixture(vec![script_config("out.vel = 0.5")]);
    let mut candidate = document.candidate();
    candidate.seed = None;
    let document = candidate.validate(&assets).unwrap();
    assert!(matches!(
        scripted(&document, placement),
        Err(ScriptedNoteTransformError::MissingProjectSeed)
    ));
}

#[test]
fn script_implicit_beat_uses_the_incoming_local_tick_and_resets_pulse_state_per_event() {
    let (document, assets, placement) = arp_fixture(vec![script_config("out.vel = pulse(2)")]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(10);
    candidate.patterns[0].notes[1].start = ClipTick::new(20);
    candidate.patterns[0].notes[2].start = ClipTick::new(1000);
    let document = candidate.validate(&assets).unwrap();
    let result = scripted(&document, placement).unwrap();
    assert!(
        result
            .notes()
            .iter()
            .any(|n| n.onset().get() == 10 && n.velocity().as_unit() == UnitValue::MAX)
    );
    assert!(
        result
            .notes()
            .iter()
            .any(|n| n.onset().get() == 20 && n.velocity().as_unit() == UnitValue::MAX)
    );
    assert!(
        result
            .notes()
            .iter()
            .any(|n| n.onset().get() == 1000 && n.velocity().as_unit() == UnitValue::MIN)
    );
}

fn shaped(
    document: &ProjectDocument,
    placement: PlacementId,
) -> Result<
    synth_project_v2::note_shaping::PreparedShapedNoteTransforms,
    synth_project_v2::note_shaping::NoteShapeError,
> {
    use synth_project_v2::{note_generation::GeneratorWindow, occurrence::*};
    document.prepare_shaped_note_transforms(
        placement,
        PlacementPass::new(0),
        TransportPass::new(0),
        GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(10_000)).unwrap(),
        transform_limits(),
        NoteClockSegmentCount::new(32),
    )
}

#[test]
fn shaping_runs_after_script_and_preserves_vibrato_glide_identity_and_document() {
    let (document, assets, placement) =
        transform_fixture(vec![script_config("out.vel = note_vel * 0.5\nout.dur = 5")]);
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.velocity = NoteVelocity::new(unit(0.5));
    note.legato = false;
    note.glide = Some(NoteGlide {
        from: GlideFrom::Pitch(MidiNote::A4),
        time: NoteTime::try_from(synth_core_v2::Milliseconds::new(30.0).unwrap()).unwrap(),
        interpolation: GlideInterpolation::Continuous,
    });
    note.expression = Some(NoteExpression {
        vibrato: Some(Vibrato {
            depth: PitchOffset::try_from(Semitones::new(1.0).unwrap()).unwrap(),
            rate: ModulationRate::try_from(Hertz::new(6.0).unwrap()).unwrap(),
            delay: NoteTime::try_from(synth_core_v2::Milliseconds::new(20.0).unwrap()).unwrap(),
            shape: VibratoShape::Sine,
        }),
        accent: Some(gain(2.0)),
        gate: Some(unit(0.5)),
        ghost: true,
        probability: None,
    });
    let document = candidate.validate(&assets).unwrap();
    let before = serde_json::to_value(document.candidate()).unwrap();
    let input = scripted(&document, placement).unwrap();
    let result = shaped(&document, placement).unwrap();
    assert_eq!(result.notes().len(), input.notes().len());
    for (actual, expected) in result.notes().iter().zip(input.notes()) {
        assert_eq!(actual.input(), expected);
        assert_eq!(actual.occurrence(), expected.occurrence());
        assert_eq!(actual.glide(), expected.glide());
    }
    let first = result
        .notes()
        .iter()
        .find(|n| n.onset().get() == 10)
        .unwrap();
    assert_eq!(first.input().velocity().as_unit(), unit(0.25));
    assert_eq!(first.input().duration(), Some(TickSpan::new(5)));
    assert_eq!(first.velocity().as_velocity().as_unit(), unit(0.2));
    assert_eq!(first.duration().as_optional_span(), Some(TickSpan::new(3)));
    assert_eq!(
        first.vibrato(),
        document.data().patterns[0].notes[0]
            .expression
            .as_ref()
            .unwrap()
            .vibrato
            .as_ref()
    );
    assert_eq!(result, shaped(&document, placement).unwrap());
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
}

#[test]
fn shaping_waits_for_both_note_and_pattern_scopes() {
    let (document, assets, placement) =
        transform_fixture(vec![script_config("out.vel = note_vel + 0.2")]);
    let mut candidate = document.candidate();
    let graph = candidate.patterns[0].note_graph.unwrap();
    let note = &mut candidate.patterns[0].notes[0];
    note.note_graph = Some(graph);
    note.velocity = NoteVelocity::new(unit(0.3));
    note.expression = Some(NoteExpression {
        vibrato: None,
        accent: Some(gain(0.5)),
        gate: None,
        ghost: false,
        probability: None,
    });
    let result = shaped(&candidate.validate(&assets).unwrap(), placement).unwrap();
    let note = result
        .notes()
        .iter()
        .find(|n| n.onset().get() == 10)
        .unwrap();
    assert_eq!(note.input().velocity().as_unit(), unit(0.7));
    assert_eq!(note.velocity().as_velocity().as_unit(), unit(0.35));
}

#[test]
fn shaping_gate_preserves_zero_until_cut_and_legato_and_uses_exact_integer_products() {
    for (duration, gate, legato, expected) in [
        (None, 0.0, false, None),
        (Some(0), 0.0, false, Some(0)),
        (Some(0), 1.0, false, Some(0)),
        (Some(3), 0.0, false, Some(1)),
        (Some(3), 0.5, false, Some(2)),
        (Some(5), 0.7, false, Some(3)),
        (Some(15), 0.7, false, Some(10)),
        (Some(5), 0.0, true, Some(5)),
        (Some(0), 0.0, true, Some(0)),
        (Some(u64::MAX), 0.5, false, Some(1_u64 << 63)),
    ] {
        let (document, assets, placement) = transform_fixture(vec![]);
        let mut candidate = document.candidate();
        let note = &mut candidate.patterns[0].notes[0];
        note.start = ClipTick::new(0);
        note.duration = duration.map(TickSpan::new);
        note.legato = legato;
        note.expression = Some(NoteExpression {
            vibrato: None,
            accent: None,
            gate: Some(unit(gate)),
            ghost: false,
            probability: None,
        });
        let result = shaped(&candidate.validate(&assets).unwrap(), placement).unwrap();
        assert_eq!(
            result.notes()[0].duration().as_optional_span(),
            expected.map(TickSpan::new)
        );
    }
}

#[test]
fn shaping_keeps_script_computed_zero_and_equal_onset_sequence() {
    let (document, assets, placement) = transform_fixture(vec![script_config("out.dur = 0")]);
    let mut candidate = document.candidate();
    for note in &mut candidate.patterns[0].notes {
        note.start = ClipTick::new(10);
        note.legato = false;
        note.expression = Some(NoteExpression {
            vibrato: None,
            accent: None,
            gate: Some(UnitValue::MAX),
            ghost: false,
            probability: None,
        });
    }
    candidate.patterns[0].note_order.reverse();
    let document = candidate.validate(&assets).unwrap();
    let input = scripted(&document, placement).unwrap();
    let result = shaped(&document, placement).unwrap();
    assert_eq!(
        result.work().get(),
        input.work().get() + 16 + input.notes().len()
    );
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.occurrence())
            .collect::<Vec<_>>(),
        input
            .notes()
            .iter()
            .map(|n| n.occurrence())
            .collect::<Vec<_>>()
    );
    assert!(
        result
            .notes()
            .iter()
            .all(|n| n.duration().as_optional_span() == Some(TickSpan::new(0)))
    );
}

#[test]
fn shaping_accent_ghost_order_saturates_and_keeps_near_unity_intent() {
    for (accent, ghost, expected) in [
        (2.0, true, 0.8),
        (f32::MAX, true, 1.0),
        (0.0, false, 0.0),
        (
            f32::from_bits(0x3f7f_ffff),
            false,
            f32::from_bits(0x3f7f_ffff),
        ),
    ] {
        let (document, assets, placement) = transform_fixture(vec![]);
        let mut candidate = document.candidate();
        candidate.patterns[0].notes[0].expression = Some(NoteExpression {
            vibrato: None,
            accent: Some(gain(accent)),
            gate: None,
            ghost,
            probability: None,
        });
        let result = shaped(&candidate.validate(&assets).unwrap(), placement).unwrap();
        assert_eq!(
            result.notes()[0].velocity().as_velocity().as_unit(),
            unit(expected)
        );
    }
}

#[test]
fn shaping_work_is_charged_and_budget_failure_leaves_the_document_unchanged() {
    use synth_project_v2::{
        note_generation::GeneratorWindow, note_shaping::NoteShapeError,
        note_transforms::NoteTransformWork, occurrence::*,
    };
    let (document, _, placement) = transform_fixture(vec![]);
    let input = scripted(&document, placement).unwrap();
    let result = shaped(&document, placement).unwrap();
    assert_eq!(
        result.work().get(),
        input.work().get() + 16 + input.notes().len()
    );
    let before = serde_json::to_value(document.candidate()).unwrap();
    let mut limits = transform_limits();
    limits.work = NoteTransformWork::new(result.work().get() - 1);
    assert!(matches!(
        document.prepare_shaped_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(10_000)).unwrap(),
            limits,
            NoteClockSegmentCount::new(32)
        ),
        Err(NoteShapeError::Work { .. })
    ));
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
}

#[test]
fn shaping_refuses_changed_fp_mode_even_without_a_script() {
    let (document, _, placement) = transform_fixture(vec![]);
    let expected = shaped(&document, placement).unwrap();
    let guard = denormal::DenormalGuard::new();
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    assert!(matches!(
        shaped(&document, placement),
        Err(synth_project_v2::note_shaping::NoteShapeError::Environment(
            _
        ))
    ));
    drop(guard);
    assert_eq!(shaped(&document, placement).unwrap(), expected);
}

#[test]
fn shaping_unifies_input_and_scalar_work_failures_at_the_callers_capacity() {
    use synth_project_v2::{
        note_generation::GeneratorWindow, note_shaping::NoteShapeError,
        note_transforms::NoteTransformWork, occurrence::*,
    };
    let source = "out.vel = note_vel";
    let (document, _, placement) = transform_fixture(vec![script_config(source)]);
    let base = scripted(&document, placement).unwrap();
    let complete = shaped(&document, placement).unwrap();
    let node = document.data().note_graphs[0].nodes[0].id;
    for (capacity, cache_failure) in [
        (16 + source.len(), true),
        (16 + base.work().get() - 1, false),
        (complete.work().get() - 1, false),
    ] {
        let mut limits = transform_limits();
        limits.work = NoteTransformWork::new(capacity);
        let error = document
            .prepare_shaped_note_transforms(
                placement,
                PlacementPass::new(0),
                TransportPass::new(0),
                GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(10_000)).unwrap(),
                limits,
                NoteClockSegmentCount::new(32),
            )
            .unwrap_err();
        let NoteShapeError::Work {
            capacity: reported,
            node: failed_node,
        } = error
        else {
            panic!("wrong work error: {error:?}")
        };
        assert_eq!(reported, limits.work);
        if cache_failure {
            assert_eq!(failed_node, Some(node));
        }
    }
}

#[test]
fn native_dependencies_describe_incoming_strum_and_arp_streams_without_global_pitch_views() {
    use synth_project_v2::note_grid::*;
    let (document, _, _) = transform_fixture(vec![
        transform_config(
            r#"{"chord":{"selection":"all","intervals":[0,7],"strum":3,"direction":"up"}}"#,
        ),
        arp_config("up", json!({"ticks":10})),
    ]);
    let graph = &document.data().note_graphs[0];
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert_eq!(
        analysis.active_nodes(),
        &[graph.nodes[0].id, graph.nodes[1].id]
    );
    assert_eq!(
        analysis.native_external_reads(),
        &[NoteGridRead {
            node: graph.nodes[0].id,
            source: NoteGridReadSource::SeededNotes
        }]
    );
    for node in [graph.nodes[0].id, graph.nodes[1].id] {
        for source in [
            NoteGridReadSource::RawNotes,
            NoteGridReadSource::UpstreamPitchView,
        ] {
            assert!(
                analysis
                    .external_reads()
                    .contains(&NoteGridRead { node, source })
            );
        }
    }
}

#[test]
fn native_dependency_source_passthrough_has_no_synthetic_active_node() {
    use synth_project_v2::note_grid::*;
    let (document, _, _) = transform_fixture(vec![]);
    let graph = &document.data().note_graphs[0];
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert_eq!(analysis.seeded_input(), NoteGridSeedInput::Required);
    assert!(analysis.active_nodes().is_empty());
    assert!(analysis.native_external_reads().is_empty());
    assert!(!analysis.processing_order().is_empty());
    assert!(!analysis.external_reads().is_empty());
}

#[test]
fn native_generator_to_arp_dependencies_do_not_require_raw_or_seeded_notes() {
    use synth_project_v2::note_grid::*;
    let (document, _, placement) = empty_generator_fixture(vec![
        euclidean(1, 1, 0, 10),
        arp_config("up", json!({"ticks":10})),
    ]);
    let graph = &document.data().note_graphs[0];
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert_eq!(analysis.seeded_input(), NoteGridSeedInput::Unused);
    assert_eq!(
        analysis.active_nodes(),
        &[graph.nodes[0].id, graph.nodes[1].id]
    );
    assert!(analysis.native_external_reads().is_empty());
    let generated = arpeggiate(&document, placement, 0, 30).unwrap();
    assert_eq!(generated.notes().len(), 3);
    assert!(generated.sources().raw().is_empty());
}

#[test]
fn native_dependency_closure_includes_connected_envelope_control_but_not_inactive_views() {
    use synth_project_v2::note_grid::*;
    let (document, _, placement) = controlled_fixture(
        vec![pass_all_gate()],
        NoteGridConfig::Envelope {
            attack: TickSpan::new(0),
            decay: TickSpan::new(100),
            peak: UnitValue::MAX,
            trigger: EnvelopeTrigger::SourceOnset,
        },
        NoteSignal::Value,
    );
    let graph = &document.data().note_graphs[0];
    let target = graph.nodes[0].id;
    let scalar = graph.nodes[11].id;
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert_eq!(analysis.stream_spine(), &[target]);
    assert_eq!(analysis.active_nodes(), &[scalar, target]);
    assert_eq!(
        analysis.native_external_reads(),
        &[
            NoteGridRead {
                node: scalar,
                source: NoteGridReadSource::RawNotes
            },
            NoteGridRead {
                node: target,
                source: NoteGridReadSource::SeededNotes
            }
        ]
    );
    assert!(
        analysis
            .external_reads()
            .iter()
            .any(|read| read.node == graph.nodes[8].id
                && read.source == NoteGridReadSource::RawNotes)
    );
    assert!(!analysis.active_nodes().contains(&graph.nodes[8].id));
    assert!(!controlled(&document, placement).unwrap().notes().is_empty());
}

#[test]
fn native_dependency_tempo_selection_ignores_inactive_physical_arp_and_requires_active_clock() {
    use synth_project_v2::{
        note_generation::GeneratorWindow, note_grid::*,
        note_transforms::ScriptedNoteTransformError, occurrence::*,
    };
    let (document, assets, placement) = transform_fixture(vec![script_config("out.vel = 1")]);
    let mut candidate = document.candidate();
    candidate.note_graphs[0].nodes[2].config = arp_config("up", json!({"milli_hertz":u32::MAX}));
    let document = candidate.validate(&assets).unwrap();
    let graph = &document.data().note_graphs[0];
    let tempo = NoteGridRead {
        node: graph.nodes[2].id,
        source: NoteGridReadSource::Tempo,
    };
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert!(analysis.external_reads().contains(&tempo));
    assert!(!analysis.native_external_reads().contains(&tempo));
    let prepare = |document: &ProjectDocument| {
        document.prepare_scripted_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            GeneratorWindow::new(LocalNoteTick::new(0), LocalNoteTick::new(40)).unwrap(),
            transform_limits(),
            NoteClockSegmentCount::new(0),
        )
    };
    assert!(prepare(&document).is_ok());
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph = &mut candidate.note_graphs[0];
    graph.edges.push(NoteGridEdge {
        id: mint(&mut batch),
        from: graph.nodes[0].id,
        to: graph.nodes[2].id,
        signal: NoteSignal::Notes,
        input: NoteInput::Notes,
    });
    graph.output = NoteGridOutput::Node(graph.nodes[2].id);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let active = candidate.validate(&assets).unwrap();
    let analysis = active
        .analyze_note_graph(active.data().note_graphs[0].id, note_grid_limits())
        .unwrap();
    assert!(analysis.native_external_reads().contains(&tempo));
    assert!(matches!(
        prepare(&active),
        Err(ScriptedNoteTransformError::Clock(
            PlacementNoteClockError::Clock(NoteClockError::Capacity { .. })
        ))
    ));
}

#[test]
fn native_generator_raw_control_context_is_retained_without_seeded_expansion() {
    use synth_project_v2::note_grid::*;
    let (document, assets, placement) = controlled_fixture(
        vec![euclidean(1, 1, 0, 10), pass_all_gate()],
        NoteGridConfig::Envelope {
            attack: TickSpan::new(0),
            decay: TickSpan::new(100),
            peak: UnitValue::MAX,
            trigger: EnvelopeTrigger::SourceOnset,
        },
        NoteSignal::Value,
    );
    let mut candidate = document.candidate();
    let mut ornament = source_ornament();
    ornament.count = OrnamentHitCount::new(u32::MAX);
    candidate.patterns[0].notes[0].ornament = Some(ornament);
    let document = candidate.validate(&assets).unwrap();
    let graph = &document.data().note_graphs[0];
    let analysis = document
        .analyze_note_graph(graph.id, note_grid_limits())
        .unwrap();
    assert_eq!(analysis.seeded_input(), NoteGridSeedInput::Unused);
    assert_eq!(
        analysis.native_external_reads(),
        &[NoteGridRead {
            node: graph.nodes[11].id,
            source: NoteGridReadSource::RawNotes
        }]
    );
    let result = arpeggiate(&document, placement, 0, 30).unwrap();
    assert_eq!(result.sources().raw().len(), 2);
    assert!(result.sources().ornamented().is_empty());
    assert_eq!(
        result
            .notes()
            .iter()
            .map(|n| n.onset().get())
            .collect::<Vec<_>>(),
        [10, 20]
    );
    assert_eq!(result.probability_rejections().get(), 1);
}

fn interval_request(
    placement: PlacementId,
    start: i128,
    end: i128,
    release: i128,
) -> synth_project_v2::note_intervals::NoteIntervalRequest {
    use synth_project_v2::{note_generation::GeneratorWindow, note_intervals::*, occurrence::*};
    NoteIntervalRequest {
        placement,
        placement_pass: PlacementPass::new(0),
        transport_pass: TransportPass::new(0),
        generator_window: GeneratorWindow::new(
            LocalNoteTick::new(-10_000),
            LocalNoteTick::new(10_000),
        )
        .unwrap(),
        scope: NoteIntervalScope::new(
            NoteOnsetSelection::new(LocalNoteTick::new(start), LocalNoteTick::new(end)).unwrap(),
            LocalNoteTick::new(release),
        )
        .unwrap(),
    }
}

#[test]
fn interval_bounds_refuse_reversed_or_incomplete_context_before_source_evaluation() {
    use synth_project_v2::{note_intervals::*, occurrence::LocalNoteTick};
    assert!(matches!(
        NoteOnsetSelection::new(LocalNoteTick::new(2), LocalNoteTick::new(1)),
        Err(NoteIntervalError::ReversedSelection { .. })
    ));
    let onsets = NoteOnsetSelection::new(LocalNoteTick::new(0), LocalNoteTick::new(10)).unwrap();
    assert!(matches!(
        NoteIntervalScope::new(onsets, LocalNoteTick::new(9)),
        Err(NoteIntervalError::ReleaseBeforeSelection { .. })
    ));
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.seed = None;
    let document = candidate.validate(&assets).unwrap();
    for (start, end) in [(-10_001, 10), (0, 10_001)] {
        assert!(matches!(
            document.prepare_note_intervals(
                interval_request(placement, start, end, end),
                transform_limits(),
                NoteClockSegmentCount::new(32)
            ),
            Err(NoteIntervalError::GeneratorContext { .. })
        ));
    }
}

#[test]
fn intervals_keep_finite_tails_separate_from_selection_and_classify_every_release() {
    use synth_project_v2::note_intervals::*;
    let (document, _, placement) = transform_fixture(vec![]);
    let before = serde_json::to_value(document.candidate()).unwrap();
    let input = shaped(&document, placement).unwrap();
    for (release, first_end, reason) in [
        (30, 30, NoteIntervalRelease::ReleaseBoundary),
        (35, 35, NoteIntervalRelease::Natural),
        (60, 35, NoteIntervalRelease::Natural),
    ] {
        let request = interval_request(placement, 0, 25, release);
        let output = document
            .prepare_note_intervals(request, transform_limits(), NoteClockSegmentCount::new(32))
            .unwrap();
        assert_eq!(output.request(), request);
        assert_eq!(output.namespace(), document.data().allocation.namespace());
        assert_eq!(output.source_intent(), input.source_intent());
        assert_eq!(output.diagnostics(), input.diagnostics());
        assert_eq!(
            output.probability_rejections(),
            input.probability_rejections()
        );
        assert_eq!(output.script_rejections(), input.script_rejections());
        for (actual, expected) in output.dispositions().iter().zip(input.notes()) {
            assert_eq!(actual.shaped_intent(), expected);
            let NoteIntervalDisposition::Interval(actual) = actual else {
                panic!("selected positive note")
            };
            assert_eq!(actual.occurrence(), expected.occurrence());
            assert_eq!(actual.start().as_local_tick(), expected.onset());
            assert_eq!(actual.velocity(), expected.velocity());
            assert_eq!(actual.pitch(), expected.pitch());
            assert_eq!(actual.legato(), expected.legato());
            assert_eq!(actual.glide(), expected.glide());
            assert_eq!(actual.vibrato(), expected.vibrato());
            if actual.start().as_local_tick().get() == 10 {
                assert_eq!(actual.end().as_local_tick().get(), first_end);
                assert_eq!(actual.release(), reason);
            } else {
                assert_eq!(actual.end().as_local_tick().get(), release);
                assert_eq!(actual.release(), NoteIntervalRelease::UntilBoundary);
            }
        }
    }
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
}

#[test]
fn intervals_suppress_authored_and_computed_zero_without_joining_same_key_neighbours() {
    use synth_project_v2::note_intervals::*;
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(0));
    candidate.patterns[0].notes[1].start = ClipTick::new(10);
    let document = candidate.validate(&assets).unwrap();
    let input = shaped(&document, placement).unwrap();
    let output = document
        .prepare_note_intervals(
            interval_request(placement, 0, 30, 40),
            transform_limits(),
            NoteClockSegmentCount::new(32),
        )
        .unwrap();
    assert_eq!(output.dispositions().len(), 2);
    for (actual, expected) in output.dispositions().iter().zip(input.notes()) {
        assert_eq!(actual.shaped_intent(), expected);
    }
    let zero = output
        .dispositions()
        .iter()
        .find_map(|d| match d {
            NoteIntervalDisposition::Suppressed(note) => Some(note),
            NoteIntervalDisposition::Interval(_) => None,
        })
        .unwrap();
    assert_eq!(zero.reason(), NoteIntervalSuppression::ZeroDuration);
    let neighbour = output
        .dispositions()
        .iter()
        .find_map(|d| match d {
            NoteIntervalDisposition::Interval(note) => Some(note),
            NoteIntervalDisposition::Suppressed(_) => None,
        })
        .unwrap();
    assert_eq!(neighbour.start().as_local_tick().get(), 10);
    assert_eq!(neighbour.end().as_local_tick().get(), 40);
    assert_eq!(neighbour.release(), NoteIntervalRelease::UntilBoundary);

    let (document, _, placement) = transform_fixture(vec![script_config("out.dur = 0")]);
    let output = document
        .prepare_note_intervals(
            interval_request(placement, 0, 30, 40),
            transform_limits(),
            NoteClockSegmentCount::new(32),
        )
        .unwrap();
    assert!(output.dispositions().iter().all(|d| matches!(d,
        NoteIntervalDisposition::Suppressed(note) if note.reason() == NoteIntervalSuppression::ZeroDuration
    )));
}

#[test]
fn intervals_select_half_open_onsets_without_chasing_negative_graces() {
    use synth_project_v2::note_intervals::*;
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.start = ClipTick::new(1);
    let mut ornament = source_ornament();
    ornament.spacing = TickSpan::new(4);
    ornament.grace_gate = UnitValue::MAX;
    note.ornament = Some(ornament);
    let document = candidate.validate(&assets).unwrap();
    for (start, expected) in [
        (0, vec![(1, 26)]),
        (-4, vec![(-3, 1), (1, 26)]),
        (1, vec![(1, 26)]),
        (15, vec![]),
    ] {
        let output = document
            .prepare_note_intervals(
                interval_request(placement, start, 20, 40),
                transform_limits(),
                NoteClockSegmentCount::new(32),
            )
            .unwrap();
        let actual: Vec<_> = output
            .dispositions()
            .iter()
            .filter_map(|d| match d {
                NoteIntervalDisposition::Interval(n) => Some((
                    n.start().as_local_tick().get(),
                    n.end().as_local_tick().get(),
                )),
                NoteIntervalDisposition::Suppressed(n) => {
                    assert_eq!(n.reason(), NoteIntervalSuppression::OutsideSelection);
                    None
                }
            })
            .collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn interval_onset_partition_keeps_occurrences_and_releases_with_one_source_context() {
    use synth_project_v2::note_intervals::*;
    let (document, _, placement) = transform_fixture(vec![]);
    let selected = |start, end| {
        document
            .prepare_note_intervals(
                interval_request(placement, start, end, 60),
                transform_limits(),
                NoteClockSegmentCount::new(32),
            )
            .unwrap()
            .dispositions()
            .iter()
            .filter_map(|d| match d {
                NoteIntervalDisposition::Interval(n) => {
                    Some((n.occurrence().clone(), n.start(), n.end(), n.release()))
                }
                NoteIntervalDisposition::Suppressed(_) => None,
            })
            .collect::<Vec<_>>()
    };
    let whole = selected(0, 40);
    let mut parts = selected(0, 15);
    assert_eq!(parts[0].2.as_local_tick().get(), 35);
    parts.extend(selected(15, 40));
    assert_eq!(whole, parts);
}

#[test]
fn empty_interval_selection_keeps_context_and_reports_every_input_disposition() {
    use synth_project_v2::note_intervals::*;
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(0));
    let document = candidate.validate(&assets).unwrap();
    let request = interval_request(placement, 10, 10, 10);
    let output = document
        .prepare_note_intervals(request, transform_limits(), NoteClockSegmentCount::new(32))
        .unwrap();
    assert_eq!(output.request(), request);
    assert_eq!(output.dispositions().len(), 2);
    let reasons: Vec<_> = output
        .dispositions()
        .iter()
        .map(|d| match d {
            NoteIntervalDisposition::Suppressed(n) => n.reason(),
            NoteIntervalDisposition::Interval(_) => panic!("empty selection"),
        })
        .collect();
    assert_eq!(
        reasons,
        [
            NoteIntervalSuppression::ZeroDuration,
            NoteIntervalSuppression::OutsideSelection
        ]
    );
}

#[test]
fn interval_endpoints_keep_full_u64_spans_and_do_not_reapply_expression() {
    use synth_project_v2::note_intervals::*;
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.start = ClipTick::new(0);
    note.duration = Some(TickSpan::new(u64::MAX));
    note.expression = Some(NoteExpression {
        vibrato: None,
        accent: Some(gain(0.5)),
        gate: Some(UnitValue::MAX),
        ghost: false,
        probability: None,
    });
    let document = candidate.validate(&assets).unwrap();
    let output = document
        .prepare_note_intervals(
            interval_request(placement, 0, 10, i128::from(u64::MAX)),
            transform_limits(),
            NoteClockSegmentCount::new(32),
        )
        .unwrap();
    let NoteIntervalDisposition::Interval(note) = &output.dispositions()[0] else {
        panic!("wide interval")
    };
    assert_eq!(note.end().as_local_tick().get(), i128::from(u64::MAX));
    assert_eq!(note.release(), NoteIntervalRelease::Natural);
    assert_eq!(note.velocity().as_velocity().as_unit(), unit(0.5));
    assert_eq!(
        note.shaped_intent().duration().as_optional_span(),
        Some(TickSpan::new(u64::MAX))
    );
}

#[test]
fn interval_work_includes_suppressions_and_retains_outer_capacity_and_upstream_nodes() {
    use synth_project_v2::{
        note_intervals::*, note_shaping::NoteShapeError, note_transforms::NoteTransformWork,
    };
    let (document, _, placement) = transform_fixture(vec![script_config("out.vel = 0.5")]);
    let request = interval_request(placement, 10, 10, 10);
    let input = shaped(&document, placement).unwrap();
    let output = document
        .prepare_note_intervals(request, transform_limits(), NoteClockSegmentCount::new(32))
        .unwrap();
    assert_eq!(
        output.work().get(),
        input.work().get() + input.notes().len()
    );
    let before = serde_json::to_value(document.candidate()).unwrap();
    for capacity in [0, 16, output.work().get() - 1, output.work().get()] {
        let mut limits = transform_limits();
        limits.work = NoteTransformWork::new(capacity);
        let actual =
            document.prepare_note_intervals(request, limits, NoteClockSegmentCount::new(32));
        if capacity == output.work().get() {
            assert_eq!(actual.unwrap(), output);
        } else {
            let NoteIntervalError::Work {
                capacity: reported,
                node,
            } = actual.unwrap_err()
            else {
                panic!("unified work error")
            };
            assert_eq!(reported, limits.work);
            let upstream = document.prepare_shaped_note_transforms(
                request.placement,
                request.placement_pass,
                request.transport_pass,
                request.generator_window,
                limits,
                NoteClockSegmentCount::new(32),
            );
            if let Err(NoteShapeError::Work { node: expected, .. }) = upstream {
                assert_eq!(node, expected);
            } else {
                assert_eq!(node, None);
            }
        }
    }
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
}

// Conformance adapter only: one captured document supplies every source, binding
// and tempo. This is not a shipping compiler or a composite admission proof.
type ProjectFrameBatch = synth_engine_v2::tempo::projection::PreparedIntervalProjection<
    synth_project_v2::note_intervals::NoteIntervalDisposition,
>;

#[derive(Debug, thiserror::Error)]
enum FrameConformanceError {
    #[error("source: {0}")]
    Source(#[from] synth_project_v2::note_intervals::NoteIntervalError),
    #[error("binding: {0}")]
    Binding(#[from] PlacementNoteClockError),
    #[error("unrepresentable absolute song coordinate {0:?}")]
    Coordinate(SignedSongTick),
    #[error("range: {0}")]
    Range(#[from] synth_engine_v2::tempo::projection::InvalidProjectionInterval),
    #[error("tempo: {0}")]
    Tempo(#[from] synth_engine_v2::tempo::TempoError),
    #[error("projection: {0}")]
    Projection(#[from] synth_engine_v2::tempo::projection::IntervalProjectionError),
    #[error("arithmetic environment: {0}")]
    Environment(#[from] synth_script_v2::PortableNoteEvaluationError),
    #[error("tempo segment capacity exceeded")]
    TempoCapacity,
    #[error("unexecuted voice intent on {0:?}")]
    VoiceIntent(Box<synth_project_v2::occurrence::LogicalNoteOccurrence>),
    #[error("invalid note target quantity: {0}")]
    Target(#[from] synth_engine_v2::quantities::QuantityError),
    #[error("invalid note target unit: {0}")]
    Unit(#[from] synth_engine_v2::quantities::UnitError),
}

fn project_frame_batch(
    document: &ProjectDocument,
    requests: &[synth_project_v2::note_intervals::NoteIntervalRequest],
    sample_rate: synth_engine_v2::quantities::SampleRate,
) -> Result<
    (
        Vec<synth_project_v2::note_intervals::NoteIntervalContext>,
        ProjectFrameBatch,
    ),
    FrameConformanceError,
> {
    project_frame_batch_with_payload(document, requests, sample_rate, Ok)
}

fn project_frame_batch_with_payload<T>(
    document: &ProjectDocument,
    requests: &[synth_project_v2::note_intervals::NoteIntervalRequest],
    sample_rate: synth_engine_v2::quantities::SampleRate,
    mut payload: impl FnMut(
        synth_project_v2::note_intervals::NoteIntervalDisposition,
    ) -> Result<T, FrameConformanceError>,
) -> Result<
    (
        Vec<synth_project_v2::note_intervals::NoteIntervalContext>,
        synth_engine_v2::tempo::projection::PreparedIntervalProjection<T>,
    ),
    FrameConformanceError,
> {
    use synth_engine_v2::tempo::{
        Bpm, MusicalTick, TempoChange as EngineChange, TempoMap, projection::*,
    };
    use synth_project_v2::note_intervals::NoteIntervalDisposition;
    // Covers map construction as well as querying, including empty source sets.
    synth_script_v2::validate_portable_note_environment()?;
    let segment_capacity = NoteClockSegmentCount::new(32);
    let tempo = &document.data().transport;
    let baseline = usize::from(tempo.tempo_changes.first().map(|c| c.at.as_u64()) != Some(0));
    if tempo
        .tempo_changes
        .len()
        .checked_add(baseline)
        .is_none_or(|n| n > segment_capacity.get())
    {
        return Err(FrameConformanceError::TempoCapacity);
    }
    let mut contexts = Vec::new();
    let mut inputs = Vec::new();
    for &request in requests {
        let prepared =
            document.prepare_note_intervals(request, transform_limits(), segment_capacity)?;
        let binding =
            document.placement_clock_binding(request.placement, request.placement_pass)?;
        let (context, dispositions) = prepared.into_compilation_parts();
        contexts.push(context);
        for disposition in dispositions {
            let input = match &disposition {
                NoteIntervalDisposition::Interval(note) => {
                    let song_tick = |local| {
                        let song = binding.song_tick(local)?;
                        u64::try_from(song.as_i128())
                            .map(MusicalTick::new)
                            .map_err(|_| FrameConformanceError::Coordinate(song))
                    };
                    let interval = ProjectionInterval::new(
                        song_tick(note.start().as_local_tick())?,
                        song_tick(note.end().as_local_tick())?,
                    )?;
                    IntervalProjectionInput::Interval {
                        interval,
                        payload: payload(disposition)?,
                    }
                }
                NoteIntervalDisposition::Suppressed(_) => {
                    IntervalProjectionInput::Omitted(payload(disposition)?)
                }
            };
            inputs.push(input);
        }
    }
    let changes = tempo
        .tempo_changes
        .iter()
        .map(|change| {
            let tick = MusicalTick::new(change.at.as_u64());
            let bpm = Bpm::new(change.bpm.as_f64())?;
            Ok(match change.shape {
                TempoShape::Step => EngineChange::step(tick, bpm),
                TempoShape::LinearPeriod => EngineChange::ramp(tick, bpm),
            })
        })
        .collect::<Result<Vec<_>, synth_engine_v2::tempo::TempoError>>()?;
    let map = TempoMap::new(
        Bpm::new(tempo.default_tempo.as_f64())?,
        &changes,
        sample_rate,
    )?;
    let output = project_intervals(
        map,
        inputs,
        ProjectionLimits {
            inputs: ProjectionInputCount::new(10000),
            work: ProjectionWork::new(100000),
        },
    )?;
    Ok((contexts, output))
}

#[test]
fn sound_frame_projection_rounds_absolute_time_once_and_retains_consumed_context() {
    use synth_engine_v2::{
        quantities::SampleRate,
        tempo::{Bpm, MusicalTick, TempoMap, projection::IntervalProjectionDisposition as Output},
    };
    use synth_project_v2::{note_intervals::*, occurrence::PlacementPass, timeline::Placement};
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(240.0).unwrap();
    candidate.transport.tempo_changes.clear();
    candidate.patterns[0].notes[0].start = ClipTick::new(1);
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(1));
    let Placement::Pattern(placed) = &mut candidate.placements[0] else {
        panic!("pattern")
    };
    placed.start = SongTick::new(1);
    placed.length_override = Some(TickSpan::new(candidate.patterns[0].length.as_u64() * 3));
    let document = candidate.validate(&assets).unwrap();
    let mut request = interval_request(placement, 0, 30, 40);
    for pass in [0, 2] {
        request.placement_pass = PlacementPass::new(pass);
        let source = document
            .prepare_note_intervals(request, transform_limits(), NoteClockSegmentCount::new(32))
            .unwrap();
        let (contexts, output) =
            project_frame_batch(&document, &[request], SampleRate::new(48000.0).unwrap()).unwrap();
        let context = &contexts[0];
        assert_eq!(context.request(), request);
        assert_eq!(context.namespace(), source.namespace());
        assert_eq!(context.source_intent(), source.source_intent());
        assert_eq!(context.work(), source.work());
        assert_eq!(
            context.probability_rejections(),
            source.probability_rejections()
        );
        assert_eq!(context.script_rejections(), source.script_rejections());
        assert_eq!(context.diagnostics(), source.diagnostics());
        assert_eq!(output.dispositions().len(), source.dispositions().len());
        let first = output
            .dispositions()
            .iter()
            .find_map(|d| match d {
                Output::Interval(n)
                    if n.musical_interval().end().as_u64()
                        - n.musical_interval().start().as_u64()
                        == 1 =>
                {
                    Some(n)
                }
                _ => None,
            })
            .unwrap();
        let origin = 1 + pass * document.data().patterns[0].length.as_u64();
        assert_eq!(first.musical_interval().start().as_u64(), origin + 1);
        let expected = TempoMap::new(
            Bpm::new(240.0).unwrap(),
            &[],
            SampleRate::new(48000.0).unwrap(),
        )
        .unwrap();
        assert_eq!(
            first.start(),
            expected.position_of(MusicalTick::new(origin + 1)).unwrap()
        );
        assert_eq!(
            first.end(),
            expected.position_of(MusicalTick::new(origin + 2)).unwrap()
        );
        if pass == 0 {
            // Rounding the two one-tick terms independently would produce 26.
            assert_eq!(first.start().as_u64(), 25);
            assert_eq!(first.end().as_u64(), 38);
        }
        let NoteIntervalDisposition::Interval(musical) = first.payload() else {
            panic!("musical")
        };
        assert_eq!(musical.start().as_local_tick().get(), 1);
        assert_eq!(musical.end().as_local_tick().get(), 2);
        assert_eq!(musical.release(), NoteIntervalRelease::Natural);
    }
}

#[test]
fn sound_projection_uses_one_full_ramp_map_across_multiple_passes_at_three_rates() {
    use synth_engine_v2::{
        quantities::SampleRate,
        tempo::{
            Bpm, MusicalTick, TempoChange as Change, TempoMap,
            projection::IntervalProjectionDisposition as Output,
        },
    };
    use synth_project_v2::{occurrence::PlacementPass, timeline::Placement};
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(137.0).unwrap();
    candidate.transport.tempo_changes = vec![
        TempoChange {
            at: SongTick::new(0),
            bpm: TempoBpm::try_from(71.3).unwrap(),
            shape: TempoShape::LinearPeriod,
        },
        TempoChange {
            at: SongTick::new(2987),
            bpm: TempoBpm::try_from(223.9).unwrap(),
            shape: TempoShape::Step,
        },
        TempoChange {
            at: SongTick::new(4001),
            bpm: TempoBpm::try_from(117.1).unwrap(),
            shape: TempoShape::LinearPeriod,
        },
    ];
    let Placement::Pattern(placed) = &mut candidate.placements[0] else {
        panic!("pattern")
    };
    placed.start = SongTick::new(321);
    placed.length_override = Some(TickSpan::new(candidate.patterns[0].length.as_u64() * 3));
    let document = candidate.validate(&assets).unwrap();
    let mut later = interval_request(placement, 0, 30, 40);
    later.placement_pass = PlacementPass::new(2);
    let earlier = interval_request(placement, 0, 30, 40);
    for hz in [44100.0, 48000.0, 96000.0] {
        let rate = SampleRate::new(hz).unwrap();
        let expected = TempoMap::new(
            Bpm::new(137.0).unwrap(),
            &[
                Change::ramp(MusicalTick::ZERO, Bpm::new(71.3).unwrap()),
                Change::step(MusicalTick::new(2987), Bpm::new(223.9).unwrap()),
                Change::ramp(MusicalTick::new(4001), Bpm::new(117.1).unwrap()),
            ],
            rate,
        )
        .unwrap();
        let (contexts, output) = project_frame_batch(&document, &[later, earlier], rate).unwrap();
        assert_eq!(
            contexts.iter().map(|c| c.request()).collect::<Vec<_>>(),
            [later, earlier]
        );
        assert_eq!(output.sample_rate(), rate);
        assert_eq!(output.tempo_map().segment_count(), expected.segment_count());
        for disposition in output.dispositions() {
            let Output::Interval(note) = disposition else {
                panic!("positive")
            };
            assert_eq!(
                note.start(),
                expected
                    .position_of(note.musical_interval().start())
                    .unwrap()
            );
            assert_eq!(
                note.end(),
                expected.position_of(note.musical_interval().end()).unwrap()
            );
        }
    }
}

#[test]
fn sound_projection_distinguishes_musical_zero_from_frame_collapse_and_keeps_occurrences() {
    use synth_engine_v2::{
        quantities::SampleRate, tempo::projection::IntervalProjectionDisposition as Output,
    };
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(1e9).unwrap();
    candidate.transport.tempo_changes.clear();
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(0));
    let document = candidate.validate(&assets).unwrap();
    let request = interval_request(placement, 0, 30, 40);
    let source = document
        .prepare_note_intervals(request, transform_limits(), NoteClockSegmentCount::new(32))
        .unwrap();
    let (_, output) =
        project_frame_batch(&document, &[request], SampleRate::new(48000.0).unwrap()).unwrap();
    assert_eq!(output.dispositions().len(), source.dispositions().len());
    let mut omitted = 0;
    let mut collapsed = 0;
    for (actual, expected) in output.dispositions().iter().zip(source.dispositions()) {
        let payload = match actual {
            Output::Omitted(note) => {
                omitted += 1;
                note
            }
            Output::Collapsed(note) => {
                collapsed += 1;
                assert_eq!(note.position().as_u64(), 0);
                note.payload()
            }
            Output::Interval(_) => panic!("no positive frame interval"),
        };
        assert_eq!(payload, expected);
        assert_eq!(
            payload.shaped_intent().occurrence(),
            expected.shaped_intent().occurrence()
        );
    }
    assert_eq!((omitted, collapsed), (1, 1));
}

#[test]
fn sound_projection_translates_signed_lead_ins_before_rejecting_negative_song_positions() {
    use synth_engine_v2::{
        quantities::SampleRate, tempo::projection::IntervalProjectionDisposition as Output,
    };
    use synth_project_v2::timeline::Placement;
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(1);
    candidate.patterns[0].notes[0].ornament = Some(source_ornament());
    let document = candidate.validate(&assets).unwrap();
    let request = interval_request(placement, -10, 30, 40);
    let before = serde_json::to_value(document.candidate()).unwrap();
    assert!(
        matches!(project_frame_batch(&document, &[request], SampleRate::new(48000.0).unwrap()),
        Err(FrameConformanceError::Coordinate(song)) if song.as_i128() < 0)
    );
    assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
    let mut candidate = document.candidate();
    let Placement::Pattern(placed) = &mut candidate.placements[0] else {
        panic!("pattern")
    };
    placed.start = SongTick::new(10);
    let document = candidate.validate(&assets).unwrap();
    let (_, output) =
        project_frame_batch(&document, &[request], SampleRate::new(48000.0).unwrap()).unwrap();
    assert!(
        output
            .dispositions()
            .iter()
            .all(|d| matches!(d, Output::Interval(_)))
    );
}

#[derive(Debug)]
struct ProjectExactIntent {
    source: synth_project_v2::note_intervals::NoteIntervalDisposition,
    target: Option<synth_engine_v2::schedule::exact::notes::ExactNoteTarget>,
}
impl synth_engine_v2::schedule::exact::notes::ProjectedNoteIntent for ProjectExactIntent {
    type LogicalKey = synth_project_v2::occurrence::LogicalNoteOccurrence;
    fn logical_key(&self) -> &Self::LogicalKey {
        self.source.shaped_intent().occurrence()
    }
    fn target(&self) -> Option<synth_engine_v2::schedule::exact::notes::ExactNoteTarget> {
        self.target
    }
}
impl ProjectExactIntent {
    fn prepare(
        source: synth_project_v2::note_intervals::NoteIntervalDisposition,
        slot: synth_engine_v2::plan::NoteSlot,
    ) -> Result<Self, FrameConformanceError> {
        use synth_engine_v2::{
            quantities::{MidiNote as EngineMidiNote, Velocity as EngineVelocity},
            schedule::exact::notes::ExactNoteTarget,
        };
        use synth_project_v2::note_intervals::NoteIntervalDisposition;
        let note = source.shaped_intent();
        if note.legato() || note.glide().is_some() || note.vibrato().is_some() {
            return Err(FrameConformanceError::VoiceIntent(Box::new(
                note.occurrence().clone(),
            )));
        }
        let target = match &source {
            NoteIntervalDisposition::Interval(note) => Some(ExactNoteTarget::new(
                slot,
                EngineMidiNote::new(note.pitch().as_u8())?,
                EngineVelocity::new(
                    note.velocity()
                        .as_velocity()
                        .as_unit()
                        .as_normalized()
                        .as_f32(),
                )?,
            )),
            NoteIntervalDisposition::Suppressed(_) => None,
        };
        Ok(Self { source, target })
    }
}

// Explicit test voice: this does not lower the document's authored patch.
fn exact_conformance_plan() -> synth_engine_v2::plan::CompiledPlan {
    use synth_engine_v2::{
        compile::{RenderConfig, compile},
        ir::{
            ExecutionScope, GraphIr, IrNodeKind, NodeId as EngineNode, NoteProducerDeclaration,
            PlanDeclarations, PortId, SignalDomain, StealingPolicy,
        },
        profile::HostProfile,
        quantities::{
            Amplitude, ChannelLayout, EventCount, HeldNoteCount, Hertz as EngineHertz,
            NormalizedValue as EngineNormalized, SampleRate as EngineRate,
            Seconds as EngineSeconds,
        },
        time::FrameCount,
        tuning::PreparedTuning,
    };
    let oscillator = EngineNode::new(1);
    let envelope = EngineNode::new(2);
    let amplifier = EngineNode::new(3);
    let output = EngineNode::new(4);
    let graph = GraphIr::builder()
        .node(
            oscillator,
            IrNodeKind::Sine {
                frequency: EngineHertz::new(220.0).unwrap(),
                amplitude: Amplitude::new(0.25).unwrap(),
            },
            ExecutionScope::Voice,
        )
        .node(
            envelope,
            IrNodeKind::Envelope {
                attack: EngineSeconds::ZERO,
                decay: EngineSeconds::ZERO,
                sustain: EngineNormalized::FULL,
                release: EngineSeconds::ZERO,
                velocity_sensitivity: EngineNormalized::FULL,
                shaping: synth_engine_v2::voice::EnvelopeShaping::LINEAR,
            },
            ExecutionScope::Voice,
        )
        .node(amplifier, IrNodeKind::Amplifier, ExecutionScope::Voice)
        .node(output, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (oscillator, PortId::FIRST),
            (amplifier, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (envelope, PortId::FIRST),
            (amplifier, synth_engine_v2::node::AMPLIFIER_CONTROL),
            SignalDomain::Control,
        )
        .connect(
            (amplifier, PortId::FIRST),
            (output, PortId::FIRST),
            SignalDomain::Audio,
        )
        .tuning(
            ExecutionScope::Voice,
            PreparedTuning::equal_temperament().unwrap(),
        )
        .declaring(PlanDeclarations {
            note_producers: vec![NoteProducerDeclaration {
                compiled: true,
                simultaneous_notes: HeldNoteCount::measured(2),
                simultaneous_holds: EventCount::NONE,
            }],
            held_notes: HeldNoteCount::measured(2),
            stealing: StealingPolicy::None,
            ..PlanDeclarations::default()
        })
        .build()
        .unwrap();
    let profile = HostProfile::harness(
        EngineRate::new(48000.0).unwrap(),
        FrameCount::new(256),
        ChannelLayout::Mono,
    )
    .unwrap();
    compile(&graph, &RenderConfig::new(profile))
        .into_plan()
        .unwrap()
}

#[test]
fn projected_project_occurrences_compile_to_exact_pairs_and_render_on_the_ordinary_path() {
    use synth_engine_v2::{
        ir::NodeId as EngineNode,
        quantities::SampleRate as EngineRate,
        schedule::{
            CompiledEventScheduler,
            exact::{ExactCompiledPayload, notes::*},
        },
        stream::StreamControl,
        time::{PlanPosition, SampleTime, StreamAnchor},
    };
    let (document, assets, placement) = transform_fixture(vec![]);
    let mut candidate = document.candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(3000.0).unwrap();
    candidate.transport.tempo_changes.clear();
    for (index, note) in candidate.patterns[0].notes.iter_mut().enumerate() {
        note.start = ClipTick::new(if index == 0 { 0 } else { 32 });
        note.duration = Some(TickSpan::new(if index == 0 { 128 } else { 160 }));
        note.velocity = NoteVelocity::new(unit(if index == 0 { 0.25 } else { 0.75 }));
        note.legato = false;
        note.glide = None;
        note.expression = None;
    }
    let document = candidate.validate(&assets).unwrap();
    let plan = exact_conformance_plan();
    let slot = plan.resolve_note(EngineNode::new(2)).unwrap();
    let request = interval_request(placement, 0, 300, 300);
    let (contexts, batch) = project_frame_batch_with_payload(
        &document,
        &[request],
        EngineRate::new(48000.0).unwrap(),
        |source| ProjectExactIntent::prepare(source, slot),
    )
    .unwrap();
    let admitted = admit_projected_notes(
        &plan,
        batch,
        ExactNoteBuildLimits {
            events: ExactNoteEventCount::new(16),
            work: synth_engine_v2::tempo::projection::ProjectionWork::new(100000),
        },
    )
    .unwrap();
    assert_eq!(contexts[0].request(), request);
    assert_eq!(admitted.references().len(), 2);
    let first = admitted.references()[0].unwrap();
    let second = admitted.references()[1].unwrap();
    assert_ne!(first, second);
    assert!(
        matches!(admitted.stream().events()[2].payload(),ExactCompiledPayload::NoteOff {note,..} if note == first)
    );
    assert!(
        matches!(admitted.stream().events()[3].payload(),ExactCompiledPayload::NoteOff {note,..} if note == second)
    );
    for input in admitted.projection().dispositions() {
        let synth_engine_v2::tempo::projection::IntervalProjectionDisposition::Interval(note) =
            input
        else {
            panic!("positive")
        };
        assert_eq!(
            note.payload().logical_key().namespace(),
            document.data().allocation.namespace()
        );
        assert_eq!(
            note.payload().logical_key(),
            note.payload().source.shaped_intent().occurrence()
        );
    }
    let (mut control, mut renderer) = StreamControl::open(
        plan.clone(),
        StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
    )
    .unwrap();
    let mut scheduler =
        CompiledEventScheduler::prepare_exact(&mut control, admitted.stream()).unwrap();
    let profile = synth_engine_v2::profile::HostProfile::harness(
        EngineRate::new(48000.0).unwrap(),
        synth_engine_v2::time::FrameCount::new(256),
        synth_engine_v2::quantities::ChannelLayout::Mono,
    )
    .unwrap();
    let mut arbiter = synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
    let mut samples = vec![0.0; 512];
    for chunk in samples.chunks_mut(256) {
        scheduler
            .render(
                &mut renderer,
                &mut arbiter,
                synth_engine_v2::render::AudioBlockMut::new(
                    chunk,
                    256,
                    synth_engine_v2::quantities::ChannelLayout::Mono,
                )
                .unwrap(),
            )
            .unwrap();
    }
    assert!(samples[192..256].iter().any(|sample| *sample != 0.0));
    assert!(samples[256..].iter().all(|sample| *sample == 0.0));
    assert!(scheduler.is_complete());
}

#[test]
fn project_note_target_conformance_refuses_unexecuted_legato_glide_and_vibrato_intent() {
    use synth_engine_v2::{ir::NodeId as EngineNode, quantities::SampleRate as EngineRate};
    let plan = exact_conformance_plan();
    let slot = plan.resolve_note(EngineNode::new(2)).unwrap();
    for kind in 0..3 {
        let (document, assets, placement) = transform_fixture(vec![]);
        let mut candidate = document.candidate();
        for note in &mut candidate.patterns[0].notes {
            note.legato = false;
            note.glide = None;
            note.expression = None;
        }
        let note = &mut candidate.patterns[0].notes[0];
        match kind {
            0 => note.legato = true,
            1 => {
                note.glide = Some(NoteGlide {
                    from: GlideFrom::Pitch(MidiNote::A4),
                    time: NoteTime::try_from(synth_core_v2::Milliseconds::new(10.0).unwrap())
                        .unwrap(),
                    interpolation: GlideInterpolation::Continuous,
                })
            }
            _ => {
                note.expression = Some(NoteExpression {
                    vibrato: Some(Vibrato {
                        depth: PitchOffset::try_from(Semitones::new(1.0).unwrap()).unwrap(),
                        rate: ModulationRate::try_from(Hertz::new(5.0).unwrap()).unwrap(),
                        delay: NoteTime::try_from(synth_core_v2::Milliseconds::new(0.0).unwrap())
                            .unwrap(),
                        shape: VibratoShape::Sine,
                    }),
                    accent: None,
                    gate: None,
                    ghost: false,
                    probability: None,
                })
            }
        }
        let document = candidate.validate(&assets).unwrap();
        let before = serde_json::to_value(document.candidate()).unwrap();
        assert!(matches!(
            project_frame_batch_with_payload(
                &document,
                &[interval_request(placement, 0, 30, 40)],
                EngineRate::new(48000.0).unwrap(),
                |source| ProjectExactIntent::prepare(source, slot)
            ),
            Err(FrameConformanceError::VoiceIntent(_))
        ));
        assert_eq!(serde_json::to_value(document.candidate()).unwrap(), before);
    }
}

#[test]
fn full_project_node_identity_crosses_the_script_probe_boundary_without_compaction() {
    use synth_engine_v2::{
        ir::NodeId as IrNode,
        logical::{LogicalNodeIdentity as SoundNode, ProjectNamespace as SoundNamespace},
        script::{
            CanonicalScriptIdentity, ProjectSeed as SoundSeed, ScriptIdentity, ScriptStateId,
        },
    };
    // This maps identity inputs only. It is not a saved Script/patch compiler:
    // this standalone probe supplies its own state selector. Saved Script state
    // and history restoration are exercised by the later root fixtures.
    fn probe(
        source: LogicalNodeIdentity,
        seed: Option<ProjectSeed>,
        compact: IrNode,
    ) -> Result<ScriptIdentity, &'static str> {
        let seed = seed.ok_or("MissingProjectSeed")?;
        let node = SoundNode::new(
            SoundNamespace::from_bytes(*source.namespace().as_bytes()),
            source.node().as_u64(),
        )
        .map_err(|_| "InvalidNodeIdentity")?;
        let canonical = CanonicalScriptIdentity::new(node, ScriptStateId::new(u64::MAX))
            .map_err(|_| "InvalidStateSelector")?;
        Ok(ScriptIdentity::new_canonical(
            compact,
            canonical,
            SoundSeed::new(seed.as_u64()),
        ))
    }
    let (candidate, assets) = fixture();
    let document = candidate.validate(&assets).unwrap();
    let original = document.clone();
    let node = document.data().instruments[0].patch.graph.nodes[0].id;
    let source = LogicalNodeIdentity::new(document.data().allocation.namespace(), node);
    let id = probe(source, document.data().seed, IrNode::FIRST).unwrap();
    let full = id.canonical_identity().unwrap();
    assert_eq!(
        full.node().namespace().as_bytes(),
        *source.namespace().as_bytes()
    );
    assert_eq!(full.node().ordinal(), node.as_u64());
    let mut reordered = document.candidate();
    reordered.instruments[0].patch.graph.nodes.reverse();
    let restored: ProjectCandidate =
        serde_json::from_slice(&serde_json::to_vec(&reordered).unwrap()).unwrap();
    let restored = restored.validate(&assets).unwrap();
    let restored_source = LogicalNodeIdentity::new(restored.data().allocation.namespace(), node);
    assert_eq!(
        probe(restored_source, restored.data().seed, IrNode::new(u32::MAX))
            .unwrap()
            .canonical_identity(),
        Some(full)
    );
    assert_eq!(
        probe(source, None, IrNode::FIRST),
        Err("MissingProjectSeed")
    );
    // Typed boundary values exercise every byte and all 64 ordinal bits, without
    // claiming that this stand-alone value is an admitted document reference.
    let high = LogicalNodeIdentity::new(
        ProjectNamespace::from_bytes(std::array::from_fn(|i| u8::try_from(i).unwrap())),
        NodeId::try_from(u64::MAX).unwrap(),
    );
    let mut bound = probe(high, document.data().seed, IrNode::new(7)).unwrap();
    let program = bound
        .compile_audio(
            "out = rand(0, 1)",
            synth_engine_v2::quantities::SampleRate::new(48_000.0).unwrap(),
            synth_engine_v2::quantities::ChannelLayout::Mono,
            &[],
        )
        .unwrap();
    let compiled = program.canonical_identity().unwrap();
    assert_eq!(compiled.node().ordinal(), u64::MAX);
    assert_eq!(
        compiled.node().namespace().as_bytes(),
        *high.namespace().as_bytes()
    );
    assert_eq!(compiled.state().as_u64(), u64::MAX);
    assert_eq!(document, original);
}

fn saved_script_fixture() -> (ProjectCandidate, CanonicalAssets, NodeId) {
    use synth_project_v2::scripts::*;
    let (mut candidate, assets) = fixture();
    let authority = AllocationAuthority::open(candidate.allocation);
    let mut batch = authority.begin();
    let node = mint(&mut batch);
    let state = mint(&mut batch);
    let history = ScriptParameterHistory::empty()
        .reserve([
            ParameterKey::try_from("a".to_owned()).unwrap(),
            ParameterKey::try_from("b".to_owned()).unwrap(),
        ])
        .unwrap();
    candidate.instruments[0].patch.graph.nodes.push(GraphNode {
        id: node,
        description: "Canonical Script identity probe".into(),
        definition: NodeDefinition::Script(ScriptDefinition::new(
            ScriptDomain::Control,
            "param a = 0.2\nparam b = 0.3\nout = a + b"
                .to_owned()
                .into(),
            state,
            synth_project_v2::script_parameters::ScriptParameterState::new(history, Vec::new())
                .unwrap(),
            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
        )),
    });
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    (candidate, assets, node)
}
fn script_definition(
    candidate: &ProjectCandidate,
    node: NodeId,
) -> &synth_project_v2::scripts::ScriptDefinition {
    match &candidate.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| n.id == node)
        .unwrap()
        .definition
    {
        NodeDefinition::Script(definition) => definition,
        _ => panic!("fixture node is Script"),
    }
}
fn replace_script(
    candidate: &mut ProjectCandidate,
    node: NodeId,
    definition: synth_project_v2::scripts::ScriptDefinition,
) {
    candidate.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|n| n.id == node)
        .unwrap()
        .definition = NodeDefinition::Script(definition);
}
fn saved_script_definition(
    data: &ProjectCandidate,
    id: NodeId,
) -> &synth_project_v2::scripts::ScriptDefinition {
    for graph in data
        .instruments
        .iter()
        .flat_map(|instrument| [&instrument.patch.graph, &instrument.channel.inserts])
        .chain([&data.master.effects])
        .chain(data.returns.iter().map(|bus| &bus.effects))
    {
        for node in &graph.nodes {
            match &node.definition {
                NodeDefinition::Script(script) if node.id == id => return script,
                NodeDefinition::ModMatrix(matrix) => {
                    if let Some(child) = matrix
                        .slots()
                        .iter()
                        .filter_map(|slot| slot.script.as_ref())
                        .find(|child| child.id() == id)
                    {
                        return child.definition();
                    }
                }
                _ => {}
            }
        }
    }
    panic!("saved Script fixture is absent")
}
// Local/constant-only identity probe, not a general saved Script graph compiler.
fn compile_saved_script_probe(
    document: &ProjectDocument,
    node: NodeId,
    compact: synth_engine_v2::ir::NodeId,
) -> Result<
    (
        synth_engine_v2::script::ScriptIdentity,
        synth_engine_v2::script::ScriptProgram,
    ),
    String,
> {
    compile_saved_script_probe_with_provider(document, node, compact, |_| {
        Err("test adapter does not qualify nonconstant Script bindings".to_owned())
    })
}
#[derive(Debug, thiserror::Error)]
enum SavedScriptProbeError {
    #[error("MissingProjectSeed")]
    MissingSeed,
    #[error(transparent)]
    Logical(#[from] synth_engine_v2::logical::LogicalIdentityError),
    #[error(transparent)]
    Identity(#[from] synth_engine_v2::script::ScriptIdentityError),
    #[error(transparent)]
    History(#[from] synth_engine_v2::script::ScriptHistoryError),
    #[error(transparent)]
    Quantity(#[from] synth_engine_v2::quantities::QuantityError),
    #[error(transparent)]
    Initial(#[from] synth_engine_v2::script::ScriptInitialValueError),
    #[error("{diagnostics:?}")]
    Diagnostics {
        diagnostics: Vec<synth_script_v2::diag::Diagnostic>,
    },
}

// Immutable saved definition and the exact single compilation used by its consumers.
struct PreparedSavedScriptProbe<'a> {
    definition: &'a synth_project_v2::scripts::ScriptDefinition,
    identity: synth_engine_v2::script::ScriptIdentity,
    source: synth_engine_v2::script::PreparedScriptSource,
}
fn prepare_saved_script_probe(
    document: &ProjectDocument,
    node: NodeId,
    compact: synth_engine_v2::ir::NodeId,
    rate: synth_engine_v2::quantities::SampleRate,
) -> Result<PreparedSavedScriptProbe<'_>, SavedScriptProbeError> {
    use synth_engine_v2::{
        ir::ParameterId,
        logical::{LogicalNodeIdentity as SoundNode, ProjectNamespace as SoundNamespace},
        script::{
            CanonicalScriptIdentity, ProjectSeed as SoundSeed, ScriptIdentity,
            ScriptParameterHistory as SoundHistory, ScriptParameterName,
            ScriptStateId as SoundState,
        },
    };
    let definition = saved_script_definition(document.data(), node);
    let seed = document
        .data()
        .seed
        .ok_or(SavedScriptProbeError::MissingSeed)?;
    let logical = SoundNode::new(
        SoundNamespace::from_bytes(*document.data().allocation.namespace().as_bytes()),
        node.as_u64(),
    )?;
    let canonical =
        CanonicalScriptIdentity::new(logical, SoundState::new(definition.state().as_u64()))?;
    let rows = definition
        .parameters()
        .entries()
        .iter()
        .map(|entry| {
            Ok((
                ScriptParameterName::try_from(entry.name.as_str().to_owned())?,
                ParameterId::new(entry.id.as_u16()),
            ))
        })
        .collect::<Result<Vec<_>, synth_engine_v2::script::ScriptHistoryError>>()?;
    let next = definition
        .parameters()
        .next()
        .map(|id| ParameterId::new(id.as_u16()));
    let history = SoundHistory::new(next, rows)?;
    let identity = ScriptIdentity::new_canonical_with_history(
        compact,
        canonical,
        SoundSeed::new(seed.as_u64()),
        history,
    );
    use synth_project_v2::scripts::ScriptDomain;
    let prepared = match definition.domain() {
        ScriptDomain::Control => synth_engine_v2::script::PreparedScriptSource::control(
            definition.source().as_str(),
            rate,
        ),
        ScriptDomain::AudioMono => synth_engine_v2::script::PreparedScriptSource::audio(
            definition.source().as_str(),
            rate,
            synth_engine_v2::quantities::ChannelLayout::Mono,
        ),
        ScriptDomain::AudioStereo => synth_engine_v2::script::PreparedScriptSource::audio(
            definition.source().as_str(),
            rate,
            synth_engine_v2::quantities::ChannelLayout::Stereo,
        ),
    }
    .map_err(|diagnostics| SavedScriptProbeError::Diagnostics { diagnostics })?;
    Ok(PreparedSavedScriptProbe {
        definition,
        identity,
        source: prepared,
    })
}
fn apply_saved_script_values(
    definition: &synth_project_v2::scripts::ScriptDefinition,
    program: synth_engine_v2::script::ScriptProgram,
) -> Result<synth_engine_v2::script::ScriptProgram, SavedScriptProbeError> {
    let values = program
        .parameters()
        .iter()
        .filter_map(|parameter| {
            definition
                .parameter_state()
                .value(synth_project_v2::scripts::ScriptParameterId::new(
                    parameter.id.as_raw(),
                ))
                .map(|value| {
                    synth_engine_v2::quantities::ParameterValue::new(value.as_f32())
                        .map(|value| (parameter.id, value))
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(program.with_initial_values(&values)?)
}
// Test resolver injection preserves the exact prepared inputs and identity/value path.
fn compile_saved_script_probe_with_provider(
    document: &ProjectDocument,
    node: NodeId,
    compact: synth_engine_v2::ir::NodeId,
    mut resolve: impl FnMut(
        &synth_project_v2::script_bindings::ScriptBindingTarget,
    ) -> Result<synth_engine_v2::logical::LogicalScriptSource, String>,
) -> Result<
    (
        synth_engine_v2::script::ScriptIdentity,
        synth_engine_v2::script::ScriptProgram,
    ),
    String,
> {
    let PreparedSavedScriptProbe {
        definition,
        mut identity,
        source: prepared,
    } = prepare_saved_script_probe(
        document,
        node,
        compact,
        synth_engine_v2::quantities::SampleRate::new(48_000.0).unwrap(),
    )
    .map_err(|error| error.to_string())?;
    let rows = definition
        .bindings()
        .resolve_compiled_modules(prepared.inputs())
        .map_err(|error| {
            if let synth_project_v2::script_bindings::ScriptBindingError::MissingSelector {
                selector,
            } = &error
            {
                let input = synth_script_v2::compile::SourceInput::Module {
                    module: selector.module().as_str().to_owned(),
                    instance: selector.instance().as_u32(),
                    member: selector.member().as_str().to_owned(),
                };
                format!(
                    "Script {node}, source {:?}: {error}",
                    prepared.input_span(&input)
                )
            } else {
                error.to_string()
            }
        })?;
    let mut bindings = Vec::new();
    let mut logical_bindings = Vec::new();
    for row in rows {
        if let synth_project_v2::script_bindings::ScriptBindingTarget::Constant(value) = row.target
        {
            bindings.push(synth_engine_v2::script::ScriptBinding {
                input: row.input.clone(),
                source: synth_engine_v2::script::ScriptSource::Constant(
                    synth_engine_v2::quantities::ParameterValue::new(value.as_f32()).unwrap(),
                ),
            });
        } else {
            logical_bindings.push(synth_engine_v2::logical::LogicalScriptBinding {
                input: row.input.clone(),
                source: resolve(row.target).map_err(|error| {
                    format!(
                        "Script {node}, source {:?}: {error}",
                        prepared.input_span(row.input)
                    )
                })?,
            });
        }
    }
    let program = prepared
        .bind_with_logical(&mut identity, &bindings, &logical_bindings)
        .map_err(|diagnostics| format!("{diagnostics:?}"))?;
    let program =
        apply_saved_script_values(definition, program).map_err(|error| error.to_string())?;
    Ok((identity, program))
}
#[test]
fn saved_script_history_survives_source_edit_reload_and_actual_core_recompilation() {
    use synth_project_v2::{
        authoring::script::ScriptAuthoringAuthority, scripts::ScriptParameterId,
    };
    let (candidate, assets, node) = saved_script_fixture();
    let document = candidate.validate(&assets).unwrap();
    let definition = script_definition(document.data(), node);
    document
        .identity_table()
        .unwrap()
        .require_owner(
            definition.state(),
            EntityOwner::Entity(EntityIdentity::of(node)),
        )
        .unwrap();
    let owner = LogicalNodeIdentity::new(document.data().allocation.namespace(), node);
    let mut authority = ScriptAuthoringAuthority::open(owner, definition);
    let original = serde_json::to_vec(&document).unwrap();
    let (_, first) =
        compile_saved_script_probe(&document, node, synth_engine_v2::ir::NodeId::FIRST).unwrap();
    assert_eq!(
        first
            .parameters()
            .iter()
            .map(|p| p.id.as_raw())
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    let edit = authority
        .stage_source(
            owner,
            definition,
            "param b = 0.4\nparam c = 0.5\nout = b + c"
                .to_owned()
                .into(),
            [
                ParameterKey::try_from("b".to_owned()).unwrap(),
                ParameterKey::try_from("c".to_owned()).unwrap(),
            ],
        )
        .unwrap();
    assert_eq!(authority.history(), definition.parameters());
    let mut edited = document.candidate();
    replace_script(&mut edited, node, edit.candidate().clone());
    let edited = edited.validate(&assets).unwrap();
    edit.commit(&mut authority).unwrap();
    let encoded = serde_json::to_vec(&edited).unwrap();
    let restored = serde_json::from_slice::<ProjectCandidate>(&encoded)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(restored, edited);
    let (identity, program) =
        compile_saved_script_probe(&restored, node, synth_engine_v2::ir::NodeId::new(u32::MAX))
            .unwrap();
    assert_eq!(
        program
            .parameters()
            .iter()
            .map(|p| p.id.as_raw())
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(program.canonical_identity(), first.canonical_identity());
    assert_eq!(
        identity
            .parameter_history()
            .entries()
            .map(|(name, id)| (name.as_str().to_owned(), id.as_raw()))
            .collect::<Vec<_>>(),
        vec![("a".into(), 0), ("b".into(), 1), ("c".into(), 2)]
    );
    assert_eq!(
        script_definition(restored.data(), node)
            .parameters()
            .get(&ParameterKey::try_from("a".to_owned()).unwrap()),
        Some(ScriptParameterId::new(0))
    );
    assert_eq!(serde_json::to_vec(&restored).unwrap(), encoded);
    assert_eq!(serde_json::to_vec(&document).unwrap(), original);
}
#[test]
fn editing_only_script_failures_preserve_saved_history_and_never_allocate_on_compile() {
    let (candidate, assets, node) = saved_script_fixture();
    let document = candidate.validate(&assets).unwrap();
    let before = serde_json::to_vec(&document).unwrap();
    let definition = script_definition(document.data(), node);
    for source in [
        "param unreserved = 0.2\nout = unreserved".to_owned(),
        "out = missing".to_owned(),
        "out = ".to_owned(),
        " ".repeat(synth_script_v2::MAX_SOURCE_LEN + 1),
    ] {
        let mut edited = document.candidate();
        let content = definition.stage_source(source.into(), []).unwrap();
        replace_script(&mut edited, node, content);
        let edited = edited.validate(&assets).unwrap();
        let saved = serde_json::to_vec(&edited).unwrap();
        let restored = serde_json::from_slice::<ProjectCandidate>(&saved)
            .unwrap()
            .validate(&assets)
            .unwrap();
        let error = compile_saved_script_probe(&restored, node, synth_engine_v2::ir::NodeId::FIRST)
            .unwrap_err();
        assert!(!error.is_empty());
        assert_eq!(
            script_definition(restored.data(), node).parameters(),
            definition.parameters()
        );
        assert_eq!(serde_json::to_vec(&restored).unwrap(), saved);
    }
    assert_eq!(serde_json::to_vec(&document).unwrap(), before);
}
#[test]
fn script_state_entities_are_owned_unique_and_inside_the_global_allocation_bound() {
    let (candidate, assets, node) = saved_script_fixture();
    let original = candidate.clone().validate(&assets).unwrap();
    let mut duplicate = candidate.clone();
    let duplicate_node = duplicate.instruments[0]
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|n| n.id != node)
        .unwrap();
    duplicate_node.definition = NodeDefinition::Script(script_definition(&candidate, node).clone());
    let state = script_definition(&candidate, node).state();
    assert!(
        matches!(duplicate.validate(&assets), Err(DocumentError::Identity(IdentityTableError::Duplicate {first,second})) if first==EntityIdentity::of(state) && second==EntityIdentity::of(state))
    );
    let definition = script_definition(&candidate, node).clone();
    let mut beyond = candidate;
    replace_script(
        &mut beyond,
        node,
        synth_project_v2::scripts::ScriptDefinition::new(
            definition.domain(),
            definition.source().clone(),
            synth_project_v2::identity::ScriptStateId::try_from(u64::MAX).unwrap(),
            synth_project_v2::script_parameters::ScriptParameterState::new(
                definition.parameters().clone(),
                Vec::new(),
            )
            .unwrap(),
            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
        ),
    );
    assert!(
        matches!(beyond.validate(&assets), Err(DocumentError::Identity(IdentityTableError::BeyondHighWater(id))) if id==EntityIdentity::of(synth_project_v2::identity::ScriptStateId::try_from(u64::MAX).unwrap()))
    );
    assert_eq!(
        original.identity_table().unwrap().namespace(),
        original.data().allocation.namespace()
    );
}

#[test]
fn explicit_script_commit_reserves_names_before_runtime_failure_and_preserves_them_on_undo() {
    use synth_project_v2::authoring::script::ScriptAuthoringAuthority;
    let (candidate, assets, node) = saved_script_fixture();
    let original = candidate.validate(&assets).unwrap();
    let definition = script_definition(original.data(), node);
    let owner = LogicalNodeIdentity::new(original.data().allocation.namespace(), node);
    let mut authority = ScriptAuthoringAuthority::open(owner, definition);
    let edit = authority
        .stage_source(
            owner,
            definition,
            "param d = 0.4\nout = missing".to_owned().into(),
            [ParameterKey::try_from("d".to_owned()).unwrap()],
        )
        .unwrap();
    let mut candidate = original.candidate();
    replace_script(&mut candidate, node, edit.candidate().clone());
    let edited = candidate.validate(&assets).unwrap();
    edit.commit(&mut authority).unwrap();
    let before = serde_json::to_vec(&edited).unwrap();
    let floor = authority.history().clone();
    assert!(compile_saved_script_probe(&edited, node, synth_engine_v2::ir::NodeId::FIRST).is_err());
    assert_eq!(serde_json::to_vec(&edited).unwrap(), before);
    assert_eq!(authority.history(), &floor);
    let undo = authority.stage_restore(owner, definition).unwrap();
    let mut candidate = edited.candidate();
    replace_script(&mut candidate, node, undo.candidate().clone());
    let undone = candidate.validate(&assets).unwrap();
    undo.commit(&mut authority).unwrap();
    let (_, program) =
        compile_saved_script_probe(&undone, node, synth_engine_v2::ir::NodeId::FIRST).unwrap();
    assert_eq!(
        program
            .parameters()
            .iter()
            .map(|p| p.id.as_raw())
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(script_definition(undone.data(), node).parameters(), &floor);
    let definition = script_definition(undone.data(), node);
    let fix = authority
        .stage_source(
            owner,
            definition,
            "param d = 0.4\nout = d".to_owned().into(),
            [],
        )
        .unwrap();
    let mut candidate = undone.candidate();
    replace_script(&mut candidate, node, fix.candidate().clone());
    let fixed = candidate.validate(&assets).unwrap();
    fix.commit(&mut authority).unwrap();
    let (_, program) =
        compile_saved_script_probe(&fixed, node, synth_engine_v2::ir::NodeId::new(7)).unwrap();
    assert_eq!(program.parameters()[0].id.as_raw(), 2);
    assert_eq!(authority.history(), &floor);
}

#[test]
fn saved_script_domain_and_audio_layout_survive_reload_into_the_core_compiler() {
    use synth_project_v2::scripts::{ScriptDefinition, ScriptDomain};
    for domain in [
        ScriptDomain::Control,
        ScriptDomain::AudioMono,
        ScriptDomain::AudioStereo,
    ] {
        let (mut candidate, assets, node) = saved_script_fixture();
        let definition = script_definition(&candidate, node);
        let source = if domain == ScriptDomain::AudioStereo {
            format!(
                "{}\nout.right = 0.25",
                definition.source().as_str().replace("out =", "out.left =")
            )
        } else {
            definition.source().as_str().to_owned()
        };
        let changed = ScriptDefinition::new(
            domain,
            source.into(),
            definition.state(),
            synth_project_v2::script_parameters::ScriptParameterState::new(
                definition.parameters().clone(),
                Vec::new(),
            )
            .unwrap(),
            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
        );
        replace_script(&mut candidate, node, changed);
        let validated = candidate.validate(&assets).unwrap();
        let restored =
            serde_json::from_slice::<ProjectCandidate>(&serde_json::to_vec(&validated).unwrap())
                .unwrap()
                .validate(&assets)
                .unwrap();
        let (_, program) =
            compile_saved_script_probe(&restored, node, synth_engine_v2::ir::NodeId::new(10))
                .unwrap();
        use synth_engine_v2::{quantities::ChannelLayout, script::ScriptDomain as CoreDomain};
        let expected = match domain {
            ScriptDomain::Control => CoreDomain::Control,
            ScriptDomain::AudioMono => CoreDomain::Audio(ChannelLayout::Mono),
            ScriptDomain::AudioStereo => CoreDomain::Audio(ChannelLayout::Stereo),
        };
        assert_eq!(program.domain(), expected);
        assert_eq!(
            program
                .parameters()
                .iter()
                .map(|p| p.id.as_raw())
                .collect::<Vec<_>>(),
            vec![0, 1]
        );
    }
}

mod revision_conformance {
    use super::*;
    use synth_project_v2::authoring::revision::*;
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(registry: &mut OpenInstanceRegistry, byte: u8) -> DocumentRevisionOwner {
        let (candidate, assets) = fixture();
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(byte);
                Ok(())
            })
            .unwrap()
    }
    fn publish_name(owner: &mut DocumentRevisionOwner, name: &str) -> ProjectSnapshot {
        let captured = owner.snapshot();
        let mut candidate = captured.document().candidate();
        candidate.metadata.name = name.to_owned();
        let prepared = owner
            .prepare(
                captured.revision().expected(),
                candidate,
                captured.assets().clone(),
            )
            .unwrap();
        let result = owner.commit(prepared).unwrap();
        assert_eq!(result.effect(), SnapshotEffect::Published);
        result.snapshot().clone()
    }
    #[test]
    fn same_namespace_opens_have_distinct_instances_and_parsed_tokens_are_only_preconditions() {
        let mut registry = registry();
        let first = open(&mut registry, 1);
        let second = open(&mut registry, 2);
        let a = first.snapshot();
        let b = second.snapshot();
        assert_eq!(a.document(), b.document());
        assert_ne!(a.revision().instance(), b.revision().instance());
        assert_eq!(a.revision().ordinal().as_u64(), 0);
        assert_eq!(b.revision().ordinal().as_u64(), 0);
        let external = a
            .revision()
            .to_string()
            .parse::<ExpectedRevision>()
            .unwrap();
        assert!(first.check_expected(external).is_ok());
        assert!(matches!(
            second.check_expected(external),
            Err(RevisionError::ForeignInstance { .. })
        ));
        let before = serde_json::to_vec(a.document()).unwrap();
        assert_eq!(serde_json::to_vec(b.document()).unwrap(), before);
        drop(first);
        drop(a);
        let (candidate, assets) = fixture();
        let mut attempts = 0;
        assert!(matches!(
            registry.open_with(candidate, assets, |bytes| {
                attempts += 1;
                bytes.fill(1);
                Ok(())
            }),
            Err(RevisionError::Mint(InstanceMintError::CollisionLimit))
        ));
        assert_eq!(attempts, 8);
        assert_eq!(registry.registered_count().get(), 2);
    }
    #[test]
    fn competing_preparations_publish_once_and_content_aba_does_not_revalidate_old_work() {
        let mut registry = registry();
        let mut owner = open(&mut registry, 3);
        let original = owner.snapshot();
        let mut a = original.document().candidate();
        a.metadata.name = "A".into();
        let mut b = original.document().candidate();
        b.metadata.name = "B".into();
        let first = owner
            .prepare(original.revision().expected(), a, original.assets().clone())
            .unwrap();
        let second = owner
            .prepare(original.revision().expected(), b, original.assets().clone())
            .unwrap();
        assert_eq!(owner.snapshot().revision(), original.revision());
        let committed = owner.commit(first).unwrap().snapshot().clone();
        assert_eq!(committed.revision().ordinal().as_u64(), 1);
        assert!(matches!(
            owner.commit(second),
            Err(RevisionError::StaleRevision { .. })
        ));
        assert_eq!(owner.snapshot().revision(), committed.revision());
        let restore = owner
            .prepare(
                committed.revision().expected(),
                original.document().candidate(),
                original.assets().clone(),
            )
            .unwrap();
        let restored = owner.commit(restore).unwrap().snapshot().clone();
        assert_eq!(restored.document(), original.document());
        assert_eq!(restored.revision().ordinal().as_u64(), 2);
        assert!(matches!(
            owner.check_expected(original.revision().expected()),
            Err(RevisionError::StaleRevision { .. })
        ));
        assert!(!owner.is_current(&original));
        assert!(owner.is_current(&restored));
    }
    #[test]
    fn normalized_noop_keeps_revision_and_ignores_unreferenced_incoming_payloads() {
        let mut registry = registry();
        let mut owner = open(&mut registry, 4);
        let original = owner.snapshot();
        let mut value = serde_json::to_value(original.document()).unwrap();
        value["allocation"]["high_water"] = "0".into();
        let candidate = serde_json::from_value::<ProjectCandidate>(value).unwrap();
        let mut assets = original.assets().clone();
        let unreferenced = assets
            .insert(
                CanonicalAsset::from_bytes(
                    synth_project_v2::assets::AssetEncoding::SourceBytesV1,
                    b"not referenced".to_vec().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let prepared = owner
            .prepare(original.revision().expected(), candidate, assets)
            .unwrap();
        assert_eq!(prepared.candidate(), original.document());
        let result = owner.commit(prepared).unwrap();
        assert_eq!(result.effect(), SnapshotEffect::Unchanged);
        assert_eq!(result.snapshot().revision(), original.revision());
        assert!(
            result
                .snapshot()
                .assets()
                .get(
                    unreferenced,
                    synth_project_v2::assets::AssetEncoding::SourceBytesV1
                )
                .is_err()
        );
        assert_eq!(
            result.snapshot().assets().iter().count(),
            original.assets().iter().count()
        );
    }
    #[test]
    fn failed_validation_foreign_namespace_and_entropy_leave_the_owner_unchanged() {
        let mut registry = registry();
        let owner = open(&mut registry, 5);
        let original = owner.snapshot();
        let mut invalid = original.document().candidate();
        invalid.master.id = invalid.returns[0].id;
        assert!(matches!(
            owner.prepare(
                original.revision().expected(),
                invalid,
                original.assets().clone()
            ),
            Err(RevisionError::Document(_))
        ));
        assert!(
            owner
                .prepare(
                    original.revision().expected(),
                    original.document().candidate(),
                    CanonicalAssets::default()
                )
                .is_err()
        );
        let mut foreign = original.document().candidate();
        foreign.allocation = AllocationState::new(ProjectNamespace::from_bytes([9; 16]));
        assert!(matches!(
            owner.prepare(
                original.revision().expected(),
                foreign,
                original.assets().clone()
            ),
            Err(RevisionError::ForeignNamespace)
        ));
        let (candidate, assets) = fixture();
        assert!(matches!(
            registry.open_with(candidate, assets, |_| Err(getrandom::Error::UNSUPPORTED)),
            Err(RevisionError::Mint(InstanceMintError::Entropy(_)))
        ));
        assert_eq!(registry.registered_count().get(), 1);
        assert_eq!(owner.snapshot().revision(), original.revision());
        let mut invalid = original.document().candidate();
        invalid.master.id = invalid.returns[0].id;
        let mut entropy_called = false;
        assert!(
            registry
                .open_with(invalid, original.assets().clone(), |_| {
                    entropy_called = true;
                    Ok(())
                })
                .is_err()
        );
        assert!(!entropy_called);
        assert_eq!(registry.registered_count().get(), 1);
    }
    #[test]
    fn internal_owner_capability_rejects_foreign_drafts_even_across_application_scopes() {
        let mut a = registry();
        let mut b = registry();
        let mut first = open(&mut a, 6);
        let second = open(&mut b, 6);
        let original = first.snapshot();
        let foreign = second.snapshot();
        // Raw tokens are scoped to one registry, never globally unique promises.
        assert_eq!(original.revision(), foreign.revision());
        assert!(!first.is_current(&foreign));
        let mut candidate = foreign.document().candidate();
        candidate.metadata.name = "foreign".into();
        let prepared = second
            .prepare(
                foreign.revision().expected(),
                candidate,
                foreign.assets().clone(),
            )
            .unwrap();
        assert!(matches!(
            first.commit(prepared),
            Err(RevisionError::ForeignPreparation)
        ));
        assert!(first.is_current(&original));
    }
    #[test]
    fn signed_zero_is_authored_change_and_retained_snapshot_fields_are_immutable() {
        let mut registry = registry();
        let mut owner = open(&mut registry, 7);
        let original = owner.snapshot();
        let mut plus = serde_json::to_value(original.document()).unwrap();
        plus["sampling"]["maps"][0]["zones"][0]["settings"]["gain"] = json!(0.0);
        let plus = serde_json::from_value::<ProjectCandidate>(plus).unwrap();
        let prepared = owner
            .prepare(
                original.revision().expected(),
                plus,
                original.assets().clone(),
            )
            .unwrap();
        let positive = owner.commit(prepared).unwrap().snapshot().clone();
        let mut minus = serde_json::to_value(positive.document()).unwrap();
        minus["sampling"]["maps"][0]["zones"][0]["settings"]["gain"] = json!(-0.0);
        let minus = serde_json::from_value::<ProjectCandidate>(minus).unwrap();
        let prepared = owner
            .prepare(
                positive.revision().expected(),
                minus,
                positive.assets().clone(),
            )
            .unwrap();
        let negative = owner.commit(prepared).unwrap();
        assert_eq!(negative.effect(), SnapshotEffect::Published);
        assert_eq!(
            negative.snapshot().revision().ordinal().as_u64(),
            positive.revision().ordinal().as_u64() + 1
        );
        let before = serde_json::to_vec(positive.document()).unwrap();
        let newer = publish_name(&mut owner, "later");
        assert_ne!(newer.revision(), positive.revision());
        assert_eq!(serde_json::to_vec(positive.document()).unwrap(), before);
        let gain = negative.snapshot().document().data().sampling.maps()[0].zones()[0]
            .settings()
            .gain();
        assert_eq!(gain.as_gain().as_f32().to_bits(), (-0.0_f32).to_bits());
    }
    #[test]
    fn asset_closure_tracks_document_references_and_old_leases_survive_removal() {
        use synth_project_v2::assets::AssetEncoding;
        let (mut candidate, mut assets) = fixture();
        let original_bytes = assets
            .insert(
                CanonicalAsset::from_bytes(
                    AssetEncoding::SourceBytesV1,
                    b"original source bytes".to_vec().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let unused = assets
            .insert(
                CanonicalAsset::from_bytes(
                    AssetEncoding::SourceBytesV1,
                    b"unreferenced".to_vec().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let mut value = serde_json::to_value(&candidate).unwrap();
        value["sampling"]["samples"][0]["source"]["original_bytes"] =
            serde_json::to_value(original_bytes).unwrap();
        candidate = serde_json::from_value(value).unwrap();
        let mut registry = registry();
        let mut owner = registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(8);
                Ok(())
            })
            .unwrap();
        let original = owner.snapshot();
        assert_eq!(original.assets().iter().count(), 2);
        assert!(
            original
                .assets()
                .get(unused, AssetEncoding::SourceBytesV1)
                .is_err()
        );
        let mut removed = original.document().candidate();
        let maps = removed
            .sampling
            .maps()
            .iter()
            .map(|map| {
                SampleMap::new(map.id(), map.name().to_owned(), map.selection(), vec![]).unwrap()
            })
            .collect();
        removed.sampling = SamplingData::new(vec![], maps).unwrap();
        let prepared = owner
            .prepare(
                original.revision().expected(),
                removed,
                CanonicalAssets::default(),
            )
            .unwrap();
        let empty = owner.commit(prepared).unwrap().snapshot().clone();
        assert_eq!(empty.assets().iter().count(), 0);
        assert_eq!(
            original
                .assets()
                .get(original_bytes, AssetEncoding::SourceBytesV1)
                .unwrap()
                .bytes(),
            b"original source bytes"
        );
        let restored = owner
            .prepare(
                empty.revision().expected(),
                original.document().candidate(),
                original.assets().clone(),
            )
            .unwrap();
        let restored = owner.commit(restored).unwrap().snapshot().clone();
        assert_eq!(restored.assets().iter().count(), 2);
        drop(owner);
        assert_eq!(
            original
                .assets()
                .get(original_bytes, AssetEncoding::SourceBytesV1)
                .unwrap()
                .bytes(),
            b"original source bytes"
        );
    }
    #[test]
    fn absent_script_floors_survive_restore_and_conflicting_histories_refuse() {
        use synth_project_v2::scripts::{ScriptDefinition, ScriptParameterHistory};
        let (candidate, assets, node) = saved_script_fixture();
        let mut registry = registry();
        let mut owner = registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(9);
                Ok(())
            })
            .unwrap();
        let original = owner.snapshot();
        let mut removed = original.document().candidate();
        removed.instruments[0]
            .patch
            .graph
            .nodes
            .retain(|n| n.id != node);
        let prepared = owner
            .prepare(
                original.revision().expected(),
                removed,
                original.assets().clone(),
            )
            .unwrap();
        let empty = owner.commit(prepared).unwrap().snapshot().clone();
        let definition = script_definition(original.document().data(), node);
        let conflict = ScriptParameterHistory::empty()
            .reserve([
                ParameterKey::try_from("b".to_owned()).unwrap(),
                ParameterKey::try_from("a".to_owned()).unwrap(),
            ])
            .unwrap();
        let mut bad = original.document().candidate();
        replace_script(
            &mut bad,
            node,
            ScriptDefinition::new(
                definition.domain(),
                definition.source().clone(),
                definition.state(),
                synth_project_v2::script_parameters::ScriptParameterState::new(
                    conflict,
                    Vec::new(),
                )
                .unwrap(),
                synth_project_v2::script_bindings::ScriptBindingTable::empty(),
            ),
        );
        assert!(matches!(
            owner.prepare(empty.revision().expected(), bad, original.assets().clone()),
            Err(RevisionError::Script(
                synth_project_v2::script_parameters::ScriptParameterStateError::History(
                    synth_project_v2::scripts::ScriptDataError::HistoryConflict
                )
            ))
        ));
        assert_eq!(owner.snapshot().revision(), empty.revision());
        let mut historical = original.document().candidate();
        replace_script(
            &mut historical,
            node,
            ScriptDefinition::new(
                definition.domain(),
                definition.source().clone(),
                definition.state(),
                synth_project_v2::script_parameters::ScriptParameterState::new(
                    ScriptParameterHistory::empty(),
                    Vec::new(),
                )
                .unwrap(),
                synth_project_v2::script_bindings::ScriptBindingTable::empty(),
            ),
        );
        let restored = owner
            .prepare(
                empty.revision().expected(),
                historical,
                original.assets().clone(),
            )
            .unwrap();
        let restored = owner.commit(restored).unwrap();
        assert_eq!(
            script_definition(restored.snapshot().document().data(), node).parameters(),
            definition.parameters()
        );
    }
    #[test]
    fn stale_noop_cannot_report_success_after_an_intervening_publication() {
        let mut registry = registry();
        let mut owner = open(&mut registry, 10);
        let original = owner.snapshot();
        let noop = owner
            .prepare(
                original.revision().expected(),
                original.document().candidate(),
                original.assets().clone(),
            )
            .unwrap();
        let changed = publish_name(&mut owner, "intervening");
        assert!(matches!(
            owner.commit(noop),
            Err(RevisionError::StaleRevision { .. })
        ));
        assert_eq!(owner.snapshot().revision(), changed.revision());
    }
    #[test]
    fn published_state_replacement_retains_the_nodes_parameter_history() {
        use synth_project_v2::scripts::{ScriptDefinition, ScriptParameterHistory};
        let (candidate, assets, node) = saved_script_fixture();
        let mut registry = registry();
        let mut owner = registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(11);
                Ok(())
            })
            .unwrap();
        let original = owner.snapshot();
        let mut candidate = original.document().candidate();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let state = mint(&mut batch);
        let definition = script_definition(&candidate, node);
        let replacement = ScriptDefinition::new(
            definition.domain(),
            definition.source().clone(),
            state,
            synth_project_v2::script_parameters::ScriptParameterState::new(
                ScriptParameterHistory::empty(),
                Vec::new(),
            )
            .unwrap(),
            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
        );
        replace_script(&mut candidate, node, replacement);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let prepared = owner
            .prepare(
                original.revision().expected(),
                candidate,
                original.assets().clone(),
            )
            .unwrap();
        let result = owner.commit(prepared).unwrap();
        let updated = script_definition(result.snapshot().document().data(), node);
        assert_eq!(updated.state(), state);
        assert_eq!(
            updated.parameters(),
            script_definition(original.document().data(), node).parameters()
        );
        assert!(
            result.snapshot().document().data().allocation.high_water()
                > original.document().data().allocation.high_water()
        );
    }
    #[test]
    fn captured_script_and_tempo_keep_their_own_revision_through_later_compilation() {
        let (mut candidate, assets, node) = saved_script_fixture();
        // Isolate baseline tempo from the general fixture's tick-zero override.
        candidate.transport.tempo_changes.clear();
        candidate.transport.default_tempo = TempoBpm::try_from(120.0).unwrap();
        let mut registry = registry();
        let mut owner = registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(12);
                Ok(())
            })
            .unwrap();
        let old = owner.snapshot();
        let (_, before) =
            compile_saved_script_probe(old.document(), node, synth_engine_v2::ir::NodeId::new(10))
                .unwrap();
        let old_source = before.source().to_owned();
        let old_clock = old
            .document()
            .prepare_project_note_clock(NoteClockSegmentCount::new(32))
            .unwrap();
        let mut candidate = old.document().candidate();
        let definition = script_definition(&candidate, node);
        let edited = definition
            .stage_source(
                "param a = 0.2\nparam b = 0.3\nout = a * b"
                    .to_owned()
                    .into(),
                [],
            )
            .unwrap();
        replace_script(&mut candidate, node, edited);
        candidate.transport.default_tempo = TempoBpm::try_from(180.0).unwrap();
        let prepared = owner
            .prepare(old.revision().expected(), candidate, old.assets().clone())
            .unwrap();
        let new = owner.commit(prepared).unwrap().snapshot().clone();
        let (_, after) =
            compile_saved_script_probe(new.document(), node, synth_engine_v2::ir::NodeId::new(10))
                .unwrap();
        let (_, old_again) =
            compile_saved_script_probe(old.document(), node, synth_engine_v2::ir::NodeId::new(10))
                .unwrap();
        assert_eq!(old_again.source(), old_source);
        assert_ne!(after.source(), old_source);
        assert_eq!(before.canonical_identity(), after.canonical_identity());
        let new_clock = new
            .document()
            .prepare_project_note_clock(NoteClockSegmentCount::new(32))
            .unwrap();
        let point = ProjectClockPoint::at_tick(SignedSongTick::new(960)).unwrap();
        let old_clock_again = old
            .document()
            .prepare_project_note_clock(NoteClockSegmentCount::new(32))
            .unwrap();
        assert_eq!(
            old_clock_again.seconds_at(point).unwrap(),
            old_clock.seconds_at(point).unwrap()
        );
        assert_ne!(
            old_clock_again.seconds_at(point).unwrap(),
            new_clock.seconds_at(point).unwrap()
        );
        assert!(!owner.is_current(&old));
        assert!(owner.is_current(&new));
        assert!(matches!(
            owner.check_expected(old.revision().expected()),
            Err(RevisionError::StaleRevision { .. })
        ));
    }
    #[test]
    fn all_current_dsp_graph_locations_share_floor_retention_and_canonicalization() {
        use synth_project_v2::scripts::{ScriptDefinition, ScriptParameterHistory};
        fn graph(candidate: &mut ProjectCandidate, slot: usize) -> &mut GraphDefinition {
            match slot {
                0 => &mut candidate.instruments[0].patch.graph,
                1 => &mut candidate.instruments[0].channel.inserts,
                2 => &mut candidate.master.effects,
                3 => &mut candidate.returns[0].effects,
                _ => panic!("four current graph locations"),
            }
        }
        let mut registry = registry();
        for slot in 0..4 {
            let (mut candidate, assets, node) = saved_script_fixture();
            let index = candidate.instruments[0]
                .patch
                .graph
                .nodes
                .iter()
                .position(|n| n.id == node)
                .unwrap();
            let script = candidate.instruments[0].patch.graph.nodes.remove(index);
            graph(&mut candidate, slot).nodes.push(script);
            match slot {
                0 => {}
                1 => candidate.instruments[0].channel.insert_order.push(node),
                2 => candidate.master.effect_order.push(node),
                3 => candidate.returns[0].effect_order.push(node),
                _ => unreachable!(),
            }
            let mut owner = registry
                .open_with(candidate, assets, |bytes| {
                    bytes.fill(u8::try_from(slot + 20).unwrap());
                    Ok(())
                })
                .unwrap();
            let original = owner.snapshot();
            let mut candidate = original.document().candidate();
            let location = graph(&mut candidate, slot);
            location.nodes.reverse();
            let scripted = location.nodes.iter_mut().find(|n| n.id == node).unwrap();
            let NodeDefinition::Script(definition) = &scripted.definition else {
                panic!("Script fixture")
            };
            scripted.definition = NodeDefinition::Script(ScriptDefinition::new(
                definition.domain(),
                definition.source().clone(),
                definition.state(),
                synth_project_v2::script_parameters::ScriptParameterState::new(
                    ScriptParameterHistory::empty(),
                    Vec::new(),
                )
                .unwrap(),
                synth_project_v2::script_bindings::ScriptBindingTable::empty(),
            ));
            let prepared = owner
                .prepare(
                    original.revision().expected(),
                    candidate,
                    original.assets().clone(),
                )
                .unwrap();
            let result = owner.commit(prepared).unwrap();
            assert_eq!(
                result.effect(),
                SnapshotEffect::Unchanged,
                "graph location {slot}"
            );
            assert_eq!(result.snapshot().revision(), original.revision());
        }
    }
    #[test]
    fn revision_errors_keep_untrusted_claims_separate_from_authoritative_revisions() {
        let mut registry = registry();
        let mut owner = open(&mut registry, 40);
        let current = publish_name(&mut owner, "current");
        let foreign = "ffffffffffffffffffffffffffffffff:37"
            .parse::<ExpectedRevision>()
            .unwrap();
        let stale = format!("{}:37", current.revision().instance())
            .parse::<ExpectedRevision>()
            .unwrap();
        for (claim, foreign_instance) in [(foreign, true), (stale, false)] {
            let error = owner.check_expected(claim).unwrap_err();
            let (expected, actual) = match error {
                RevisionError::ForeignInstance { expected, actual } if foreign_instance => {
                    (expected, actual)
                }
                RevisionError::StaleRevision { expected, actual } if !foreign_instance => {
                    (expected, actual)
                }
                other => panic!("unexpected precondition error: {other}"),
            };
            // This annotation fails to compile if errors expose ProjectRevision.
            let expected: ExpectedRevision = expected;
            assert_eq!(expected, claim);
            assert_eq!(actual, current.revision());
        }
        assert!(owner.is_current(&current));
    }
}

#[test]
fn central_owned_closure_uses_root_census_without_following_references() {
    let (candidate, assets, script_node) = saved_script_fixture();
    let document = candidate.validate(&assets).unwrap();
    let data = document.data();
    let table = document.identity_table().unwrap();
    let instrument = &data.instruments[0];
    let mut expected = std::collections::BTreeSet::from([
        EntityIdentity::of(instrument.id),
        EntityIdentity::of(instrument.patch.id),
        EntityIdentity::of(instrument.channel.id),
    ]);
    for graph in [&instrument.patch.graph, &instrument.channel.inserts] {
        expected.insert(EntityIdentity::of(graph.id));
        for node in &graph.nodes {
            expected.insert(EntityIdentity::of(node.id));
            if let NodeDefinition::Script(script) = &node.definition {
                expected.insert(EntityIdentity::of(script.state()));
            }
        }
        expected.extend(graph.edges.iter().map(|edge| EntityIdentity::of(edge.id)));
    }
    let closure = table
        .owned_closure([EntityIdentity::of(instrument.id)])
        .unwrap();
    assert_eq!(
        closure
            .entities()
            .collect::<std::collections::BTreeSet<_>>(),
        expected
    );
    assert!(closure.contains(instrument.id));
    assert!(closure.contains(instrument.patch.id));
    assert!(closure.contains(instrument.channel.id));
    for graph in [&instrument.patch.graph, &instrument.channel.inserts] {
        assert!(closure.contains(graph.id));
        for node in &graph.nodes {
            assert!(closure.contains(node.id));
        }
        for edge in &graph.edges {
            assert!(closure.contains(edge.id));
        }
    }
    assert!(closure.contains(script_node));
    assert!(closure.contains(script_definition(data, script_node).state()));
    assert!(!closure.contains(data.default_tuning));
    for map in data.sampling.maps() {
        assert!(!closure.contains(map.id()));
        for zone in map.zones() {
            assert!(!closure.contains(zone.id()));
            assert!(!closure.contains(zone.sample()));
        }
    }
    for track in &data.tracks {
        assert!(!closure.contains(track.id()));
    }
    assert!(!closure.contains(data.master.id));
    assert!(matches!(
        instrument.performance.sidechain,
        Some(AudioTap {
            owner: AudioTapOwner::Bus(_),
            ..
        })
    ));
    assert!(!data.returns.is_empty());
    for bus in &data.returns {
        assert!(!closure.contains(bus.id));
        assert!(!closure.contains(bus.effects.id));
        for node in &bus.effects.nodes {
            assert!(!closure.contains(node.id));
        }
    }
    for lane in &data.automation {
        assert!(!closure.contains(lane.id));
    }
    for layout in &data.editor.layouts {
        assert!(!closure.contains(layout.id));
        for group in &layout.groups {
            assert!(!closure.contains(group.id));
        }
    }
    // An adapter may explicitly include the associated authored layout; its
    // groups are then owned descendants, while its graph reference adds nothing.
    let layout = &data.editor.layouts[0];
    let combined = table
        .owned_closure([
            EntityIdentity::of(layout.id),
            EntityIdentity::of(instrument.id),
        ])
        .unwrap();
    assert_eq!(combined.roots().count(), 2);
    assert!(combined.contains(layout.id));
    for group in &layout.groups {
        assert!(combined.contains(group.id));
    }
    assert_eq!(
        combined.entities().count(),
        closure.entities().count() + 1 + layout.groups.len()
    );
    let layout_only = table
        .owned_closure([EntityIdentity::of(layout.id)])
        .unwrap();
    assert!(!layout_only.contains(layout.scope.graph().unwrap()));
    assert!(!layout_only.contains(instrument.id));
}

mod copy_identity_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::CopyIdentityError,
        revision::{DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry},
    };

    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn raised(mut candidate: ProjectCandidate, high_water: u64) -> ProjectCandidate {
        candidate.allocation = serde_json::from_value(json!({"namespace":candidate.allocation.namespace().to_string(),"high_water":high_water.to_string()})).unwrap();
        candidate
    }

    #[test]
    fn pinned_source_owned_mapping_is_typed_deterministic_and_unpublished() {
        let (candidate, assets, node) = saved_script_fixture();
        let mut registry = registry();
        let mut source = open(&mut registry, 1, candidate.clone(), assets.clone());
        let destination = open(&mut registry, 2, candidate, assets);
        let captured = source.snapshot();
        let before = destination.snapshot();
        let root = captured.document().data().instruments[0].id;
        let first = destination
            .plan_copy_identities(captured.clone(), [EntityIdentity::of(root)])
            .unwrap();
        let second = destination
            .plan_copy_identities(
                captured.clone(),
                [EntityIdentity::of(node), EntityIdentity::of(root)],
            )
            .unwrap();
        assert_eq!(
            first.mappings().collect::<Vec<_>>(),
            second.mappings().collect::<Vec<_>>()
        );
        let qualified = first.qualify_owned(node).unwrap();
        let mapped: NodeId = first.remap_owned(&qualified).unwrap();
        assert!(mapped.as_u64() > captured.document().data().allocation.high_water().as_u64());
        let state = script_definition(captured.document().data(), node).state();
        let new_state: ScriptStateId = first
            .remap_owned(&first.qualify_owned(state).unwrap())
            .unwrap();
        assert_ne!(new_state.as_u64(), mapped.as_u64());
        assert!(matches!(
            second.remap_owned(&qualified),
            Err(CopyIdentityError::ForeignSourceToken)
        ));
        assert!(matches!(
            first.qualify_owned(captured.document().data().default_tuning),
            Err(CopyIdentityError::External(_))
        ));
        assert!(matches!(
            first.qualify_owned(TrackId::try_from(node.as_u64()).unwrap()),
            Err(CopyIdentityError::Identity(
                IdentityTableError::KindMismatch { .. }
            ))
        ));
        assert!(matches!(
            first.qualify_owned(NodeId::try_from(u64::MAX).unwrap()),
            Err(CopyIdentityError::Identity(IdentityTableError::Missing(_)))
        ));
        let original_bytes = serde_json::to_vec(captured.document()).unwrap();
        let mut edit = captured.document().candidate();
        edit.metadata.name = "Later source".into();
        edit = raised(
            edit,
            captured.document().data().allocation.high_water().as_u64() + 100,
        );
        let prepared = source
            .prepare(
                captured.revision().expected(),
                edit,
                captured.assets().clone(),
            )
            .unwrap();
        let publication = source.commit(prepared).unwrap();
        assert_eq!(
            publication.effect(),
            synth_project_v2::authoring::revision::SnapshotEffect::Published
        );
        assert_eq!(
            publication.snapshot().document().data().metadata.name,
            "Later source"
        );
        assert_eq!(
            publication
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            captured.document().data().allocation.high_water().as_u64() + 100
        );
        assert!(source.is_current(publication.snapshot()));
        drop(source);
        let historical = destination
            .plan_copy_identities(captured.clone(), [EntityIdentity::of(root)])
            .unwrap();
        assert_eq!(
            historical.mappings().collect::<Vec<_>>(),
            first.mappings().collect::<Vec<_>>()
        );
        assert_eq!(
            serde_json::to_vec(first.source().document()).unwrap(),
            original_bytes
        );
        for asset in captured.assets().iter() {
            assert_eq!(
                first
                    .source()
                    .assets()
                    .get(asset.id(), asset.encoding())
                    .unwrap()
                    .bytes(),
                asset.bytes()
            );
        }
        assert_eq!(first.source().revision(), captured.revision());
        first.check_destination(&destination).unwrap();
        assert!(destination.is_current(&before));
        assert_eq!(
            destination.snapshot().document().data().allocation,
            before.document().data().allocation
        );
        drop(first);
        drop(second);
        assert!(destination.is_current(&before));
    }

    #[test]
    fn same_namespace_source_floor_is_captured_and_empty_selection_is_unchanged() {
        let (candidate, assets) = fixture();
        let high = candidate.allocation.high_water().as_u64() + 100;
        let mut registry = registry();
        let source = open(
            &mut registry,
            3,
            raised(candidate.clone(), high),
            assets.clone(),
        );
        let destination = open(&mut registry, 4, candidate.clone(), assets.clone());
        let snapshot = source.snapshot();
        let before = destination.snapshot();
        let root = snapshot.document().data().instruments[0].id;
        let plan = destination
            .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(root)])
            .unwrap();
        assert!(
            plan.mappings()
                .all(|(_, new)| new.ordinal().as_u64() > high)
        );
        let empty = destination.plan_copy_identities(snapshot, []).unwrap();
        assert_eq!(
            empty.candidate_allocation(),
            &before.document().data().allocation
        );
        assert_eq!(empty.mappings().count(), 0);
        assert!(destination.is_current(&before));
        let full = open(&mut registry, 5, raised(candidate, u64::MAX - 1), assets);
        assert!(matches!(
            destination.plan_copy_identities(full.snapshot(), [EntityIdentity::of(root)]),
            Err(CopyIdentityError::Allocation(AllocationError::Exhausted))
        ));
        assert!(destination.is_current(&before));
    }

    #[test]
    fn foreign_owner_with_identical_raw_revision_and_stale_destination_are_refused() {
        let (candidate, assets) = fixture();
        let mut first_registry = registry();
        let mut second_registry = registry();
        let mut destination = open(&mut first_registry, 7, candidate.clone(), assets.clone());
        let foreign = open(&mut second_registry, 7, candidate, assets);
        let snapshot = destination.snapshot();
        assert_eq!(snapshot.revision(), foreign.snapshot().revision());
        let plan = destination
            .plan_copy_identities(
                snapshot.clone(),
                [EntityIdentity::of(
                    snapshot.document().data().instruments[0].id,
                )],
            )
            .unwrap();
        assert!(matches!(
            plan.check_destination(&foreign),
            Err(CopyIdentityError::DestinationNotCurrent)
        ));
        let noop = destination
            .prepare(
                snapshot.revision().expected(),
                snapshot.document().candidate(),
                snapshot.assets().clone(),
            )
            .unwrap();
        let publication = destination.commit(noop).unwrap();
        assert_eq!(
            publication.effect(),
            synth_project_v2::authoring::revision::SnapshotEffect::Unchanged
        );
        plan.check_destination(&destination).unwrap();
        let mut changed = snapshot.document().candidate();
        changed.metadata.name = "content-only edit".into();
        let prepared = destination
            .prepare(
                snapshot.revision().expected(),
                changed,
                snapshot.assets().clone(),
            )
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(
            publication.effect(),
            synth_project_v2::authoring::revision::SnapshotEffect::Published
        );
        assert!(matches!(
            plan.check_destination(&destination),
            Err(CopyIdentityError::DestinationNotCurrent)
        ));
    }
}

mod copy_graph_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{CopyIdentityError, CopyIdentityPlan, CopyReferenceError},
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };

    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(32))
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn map_in(graph: &GraphDefinition) -> SampleMapId {
        graph
            .nodes
            .iter()
            .find_map(|node| match &node.definition {
                NodeDefinition::Sampler(sampler) => Some(sampler.map),
                _ => None,
            })
            .unwrap()
    }
    fn second_map(mut candidate: ProjectCandidate) -> (ProjectCandidate, SampleMapId) {
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let id = mint(&mut batch);
        let mut maps = candidate.sampling.maps().to_vec();
        maps.push(
            SampleMap::new(
                id,
                "Explicit import target".into(),
                ZoneSelection::FirstMatch,
                vec![],
            )
            .unwrap(),
        );
        candidate.sampling =
            SamplingData::new(candidate.sampling.samples().to_vec(), maps).unwrap();
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, id)
    }

    #[test]
    fn patch_copy_remaps_edges_output_and_script_state_and_preserves_all_configuration() {
        let (candidate, assets, _) = saved_script_fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 1, candidate, assets);
        let snapshot = owner.snapshot();
        let original = &snapshot.document().data().instruments[0].patch.graph;
        let plan = owner
            .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(original.id)])
            .unwrap();
        let mut bindings = plan.reference_bindings().unwrap();
        let map = map_in(original);
        assert!(matches!(
            bindings.bind(map, map),
            Err(CopyReferenceError::InDocumentBinding(_))
        ));
        let copied = plan.copy_dsp_graph(original.id, &bindings).unwrap();
        assert_eq!(copied.role(), DspGraphRole::Patch);
        assert!(copied.order().is_none());
        let graph = copied.graph();
        assert_eq!(graph.id, mapped(&plan, original.id));
        assert_eq!(graph.nodes.len(), original.nodes.len());
        assert_eq!(graph.edges.len(), original.edges.len());
        for (old, new) in original.nodes.iter().zip(&graph.nodes) {
            assert_eq!(new.id, mapped(&plan, old.id));
            assert_ne!(old.id, new.id);
            assert_eq!(new.description, old.description);
            let mut expected = serde_json::to_value(&old.definition).unwrap();
            if let NodeDefinition::Script(script) = &old.definition {
                expected["script"]["state"] =
                    serde_json::to_value(mapped(&plan, script.state())).unwrap();
            }
            assert_eq!(serde_json::to_value(&new.definition).unwrap(), expected);
        }
        for (old, new) in original.edges.iter().zip(&graph.edges) {
            assert_eq!(new.id, mapped(&plan, old.id));
            assert_eq!(new.from.node, mapped(&plan, old.from.node));
            assert_eq!(new.to.node, mapped(&plan, old.to.node));
            assert_eq!(new.from.port, old.from.port);
            assert_eq!(new.to.port, old.to.port);
        }
        let output = graph.output.as_ref().unwrap();
        let old = original.output.as_ref().unwrap();
        assert_eq!(output.node, mapped(&plan, old.node));
        assert_eq!(output.port, old.port);
        assert_eq!(map_in(graph), map);
        let other = owner
            .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(original.id)])
            .unwrap();
        assert!(matches!(
            plan.copy_dsp_graph(original.id, &other.reference_bindings().unwrap()),
            Err(CopyReferenceError::ForeignBindings)
        ));
        assert!(owner.is_current(&snapshot));
    }

    #[test]
    fn import_never_binds_equal_ids_or_tokens_and_pair_failures_preserve_valid_bindings() {
        for namespace in [7, 9] {
            let (candidate, assets, _) = saved_script_fixture();
            let (candidate, target) = second_map(candidate);
            let mut source_registry = registry();
            let mut destination_registry = registry();
            let source = open(&mut source_registry, 3, candidate.clone(), assets.clone());
            let mut foreign = candidate;
            foreign.allocation = serde_json::from_value(json!({"namespace":ProjectNamespace::from_bytes([namespace;16]).to_string(),"high_water":foreign.allocation.high_water().to_string()})).unwrap();
            let destination = open(&mut destination_registry, 3, foreign, assets);
            let source = source.snapshot();
            let before = destination.snapshot();
            assert_eq!(source.revision(), before.revision());
            let graph = &source.document().data().instruments[0].patch.graph;
            let map = map_in(graph);
            let plan = destination
                .plan_copy_identities(source.clone(), [EntityIdentity::of(graph.id)])
                .unwrap();
            let mut bindings = plan.reference_bindings().unwrap();
            assert!(
                matches!(plan.copy_dsp_graph(graph.id,&bindings),Err(CopyReferenceError::MissingBinding(found)) if found==EntityIdentity::of(map))
            );
            let wrong_kind = SampleMapId::try_from(graph.nodes[0].id.as_u64()).unwrap();
            assert!(matches!(
                bindings.bind(map, wrong_kind),
                Err(CopyReferenceError::DestinationTarget {
                    error: IdentityTableError::KindMismatch { .. },
                    ..
                })
            ));
            assert!(matches!(
                bindings.bind(wrong_kind, target),
                Err(CopyReferenceError::SourceIdentity(
                    IdentityTableError::KindMismatch { .. }
                ))
            ));
            assert!(matches!(
                bindings.bind(graph.id, graph.id),
                Err(CopyReferenceError::OwnedBinding(_))
            ));
            bindings.bind(map, target).unwrap();
            assert!(matches!(
                bindings.bind(map, map),
                Err(CopyReferenceError::DuplicateBinding(_))
            ));
            assert!(matches!(
                bindings.bind(map, SampleMapId::try_from(u64::MAX).unwrap()),
                Err(CopyReferenceError::DestinationTarget {
                    error: IdentityTableError::Missing(_),
                    ..
                })
            ));
            assert_eq!(
                map_in(plan.copy_dsp_graph(graph.id, &bindings).unwrap().graph()),
                target
            );
            assert!(destination.is_current(&before));
        }
    }

    #[test]
    fn historical_same_owner_source_requires_explicit_external_binding() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 5, candidate, assets);
        let old = owner.snapshot();
        let mut changed = old.document().candidate();
        changed.metadata.name = "New revision".into();
        let prepared = owner
            .prepare(old.revision().expected(), changed, old.assets().clone())
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let graph = &old.document().data().instruments[0].patch.graph;
        let plan = owner
            .plan_copy_identities(old.clone(), [EntityIdentity::of(graph.id)])
            .unwrap();
        let mut bindings = plan.reference_bindings().unwrap();
        assert!(matches!(
            plan.copy_dsp_graph(graph.id, &bindings),
            Err(CopyReferenceError::MissingBinding(_))
        ));
        let map = map_in(graph);
        bindings.bind(map, map).unwrap();
        assert_eq!(
            map_in(plan.copy_dsp_graph(graph.id, &bindings).unwrap().graph()),
            map
        );
    }

    #[test]
    fn ordered_graph_bundles_preserve_authored_order_and_validate_as_explicit_replacements() {
        for role in [
            DspGraphRole::Channel,
            DspGraphRole::Master,
            DspGraphRole::Return,
        ] {
            let (mut candidate, assets) = fixture();
            let authority = AllocationAuthority::open(candidate.allocation.clone());
            let mut batch = authority.begin();
            let (graph, order) = match role {
                DspGraphRole::Channel => {
                    let channel = &mut candidate.instruments[0].channel;
                    (&mut channel.inserts, &mut channel.insert_order)
                }
                DspGraphRole::Master => (
                    &mut candidate.master.effects,
                    &mut candidate.master.effect_order,
                ),
                DspGraphRole::Return => {
                    let bus = &mut candidate.returns[0];
                    (&mut bus.effects, &mut bus.effect_order)
                }
                DspGraphRole::Patch => unreachable!(),
            };
            graph.nodes.push(amplifier(&mut batch));
            *order = graph.nodes.iter().rev().map(|node| node.id).collect();
            let source_graph = graph.id;
            let source_order = order.clone();
            candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
            let mut registry = registry();
            let mut owner = open(&mut registry, 7, candidate, assets);
            let snapshot = owner.snapshot();
            let plan = owner
                .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(source_graph)])
                .unwrap();
            let copied = plan
                .copy_dsp_graph(source_graph, &plan.reference_bindings().unwrap())
                .unwrap();
            assert_eq!(copied.role(), role);
            assert_eq!(
                copied.order().unwrap(),
                source_order
                    .iter()
                    .map(|id| mapped(&plan, *id))
                    .collect::<Vec<_>>()
            );
            let (graph, order) = copied.into_parts();
            let order = order.unwrap();
            let expected_order = order.clone();
            let new_id = graph.id;
            let mut candidate = snapshot.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            match role {
                DspGraphRole::Channel => {
                    candidate.instruments[0].channel.inserts = graph;
                    candidate.instruments[0].channel.insert_order = order;
                }
                DspGraphRole::Master => {
                    candidate.master.effects = graph;
                    candidate.master.effect_order = order;
                }
                DspGraphRole::Return => {
                    candidate.returns[0].effects = graph;
                    candidate.returns[0].effect_order = order;
                }
                DspGraphRole::Patch => unreachable!(),
            }
            plan.check_destination(&owner).unwrap();
            let prepared = owner
                .prepare(
                    snapshot.revision().expected(),
                    candidate,
                    snapshot.assets().clone(),
                )
                .unwrap();
            let publication = owner.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let published = publication.snapshot().document().data();
            let published_order = match role {
                DspGraphRole::Channel => &published.instruments[0].channel.insert_order,
                DspGraphRole::Master => &published.master.effect_order,
                DspGraphRole::Return => &published.returns[0].effect_order,
                DspGraphRole::Patch => unreachable!(),
            };
            assert_eq!(published_order, &expected_order);
            publication
                .snapshot()
                .document()
                .identity_table()
                .unwrap()
                .require(new_id)
                .unwrap();
            assert!(matches!(
                plan.check_destination(&owner),
                Err(CopyIdentityError::DestinationNotCurrent)
            ));
        }
    }

    #[test]
    fn wrong_graph_role_partial_selection_and_empty_output_remain_explicit() {
        let (candidate, assets) = note_grid_fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 9, candidate, assets);
        let snapshot = owner.snapshot();
        let note_graph = snapshot.document().data().note_graphs[0].id;
        let plan = owner
            .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(note_graph)])
            .unwrap();
        assert!(
            matches!(plan.copy_dsp_graph(note_graph,&plan.reference_bindings().unwrap()),Err(CopyReferenceError::NotDspGraph(found)) if found==note_graph)
        );
        let patch = &snapshot.document().data().instruments[0].patch.graph;
        let partial = owner
            .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(patch.nodes[0].id)])
            .unwrap();
        assert!(matches!(
            partial.copy_dsp_graph(patch.id, &partial.reference_bindings().unwrap()),
            Err(CopyReferenceError::Plan(CopyIdentityError::External(_)))
        ));
        let (mut candidate, assets) = fixture();
        candidate.master.effects.nodes.clear();
        candidate.master.effects.edges.clear();
        candidate.master.effects.output = None;
        candidate.master.effect_order.clear();
        let empty = open(&mut registry, 10, candidate, assets);
        let snapshot = empty.snapshot();
        let graph = snapshot.document().data().master.effects.id;
        let plan = empty
            .plan_copy_identities(snapshot, [EntityIdentity::of(graph)])
            .unwrap();
        let copied = plan
            .copy_dsp_graph(graph, &plan.reference_bindings().unwrap())
            .unwrap();
        assert!(copied.graph().nodes.is_empty());
        assert!(copied.graph().output.is_none());
        assert_eq!(copied.order(), Some([].as_slice()));
    }
    #[test]
    fn selected_sample_map_uses_owned_mapping_before_in_document_retention() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 11, candidate, assets);
        let snapshot = owner.snapshot();
        let graph = &snapshot.document().data().instruments[0].patch.graph;
        let map = map_in(graph);
        let plan = owner
            .plan_copy_identities(
                snapshot.clone(),
                [EntityIdentity::of(graph.id), EntityIdentity::of(map)],
            )
            .unwrap();
        let mut bindings = plan.reference_bindings().unwrap();
        assert!(matches!(
            bindings.bind(map, map),
            Err(CopyReferenceError::OwnedBinding(_))
        ));
        let copied = plan.copy_dsp_graph(graph.id, &bindings).unwrap();
        assert_eq!(map_in(copied.graph()), mapped(&plan, map));
        assert_ne!(map_in(copied.graph()), map);
        // The map/zone materializer is still required before this DTO can be
        // admitted in a whole copied candidate; no existing map is a fallback.
        assert!(owner.is_current(&snapshot));
    }

    #[test]
    fn replacement_with_unrewritten_incoming_references_refuses_whole_candidate() {
        use synth_project_v2::authoring::revision::RevisionError;
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 12, candidate, assets);
        let snapshot = owner.snapshot();
        let graph = snapshot.document().data().instruments[0].patch.graph.id;
        let plan = owner
            .plan_copy_identities(snapshot.clone(), [EntityIdentity::of(graph)])
            .unwrap();
        let copied = plan
            .copy_dsp_graph(graph, &plan.reference_bindings().unwrap())
            .unwrap();
        let (copied, order) = copied.into_parts();
        assert!(order.is_none());
        let mut candidate = snapshot.document().candidate();
        candidate.instruments[0].patch.graph = copied;
        candidate.allocation = plan.candidate_allocation().clone();
        match owner.prepare(
            snapshot.revision().expected(),
            candidate,
            snapshot.assets().clone(),
        ) {
            Err(RevisionError::Document(error)) => assert!(matches!(
                *error,
                DocumentError::Reference {
                    error: IdentityTableError::Missing(_),
                    ..
                }
            )),
            result => {
                panic!("unrewritten incoming graph/node reference was not refused: {result:?}")
            }
        }
        assert!(owner.is_current(&snapshot));
    }
    #[test]
    fn complex_ordered_copy_publishes_edges_sampler_and_fresh_script_history_owner() {
        use synth_project_v2::scripts::{ScriptDefinition, ScriptParameterHistory};
        let (mut candidate, assets, script_node) = saved_script_fixture();
        // Author a channel fixture with no incoming references to the graph being
        // replaced. These are source fixture choices, not copy-time data removal.
        let channel = &mut candidate.instruments[0];
        std::mem::swap(&mut channel.patch.graph, &mut channel.channel.inserts);
        channel.channel.insert_order = channel
            .channel
            .inserts
            .nodes
            .iter()
            .rev()
            .map(|node| node.id)
            .collect();
        candidate.editor.layouts.clear();
        candidate.automation.clear();
        for track in &mut candidate.tracks {
            if let Track::Automation(track) = track {
                track.target = None;
                track.automation.clear();
            }
        }
        let mut registry = registry();
        let mut owner = open(&mut registry, 13, candidate, assets);
        let source = owner.snapshot();
        let original = &source.document().data().instruments[0].channel.inserts;
        assert!(!original.edges.is_empty());
        let original_map = map_in(original);
        let old_script = match &original
            .nodes
            .iter()
            .find(|node| node.id == script_node)
            .unwrap()
            .definition
        {
            NodeDefinition::Script(script) => script.clone(),
            _ => panic!("missing Script fixture"),
        };
        let plan = owner
            .plan_copy_identities(source.clone(), [EntityIdentity::of(original.id)])
            .unwrap();
        let copied_node = mapped(&plan, script_node);
        let copied_state = mapped(&plan, old_script.state());
        let copied = plan
            .copy_dsp_graph(original.id, &plan.reference_bindings().unwrap())
            .unwrap();
        assert_eq!(copied.role(), DspGraphRole::Channel);
        let new_graph = copied.graph().id;
        assert_eq!(new_graph, mapped(&plan, original.id));
        assert_ne!(new_graph, original.id);
        let expected_order = copied.order().unwrap().to_vec();
        assert_eq!(
            copied.order().unwrap(),
            source.document().data().instruments[0]
                .channel
                .insert_order
                .iter()
                .map(|node| mapped(&plan, *node))
                .collect::<Vec<_>>()
        );
        let (graph, order) = copied.into_parts();
        let mut candidate = source.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.instruments[0].channel.inserts = graph;
        candidate.instruments[0].channel.insert_order = order.unwrap();
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot();
        let graph = &current.document().data().instruments[0].channel.inserts;
        assert_eq!(graph.id, new_graph);
        assert_eq!(
            current.document().data().instruments[0]
                .channel
                .insert_order,
            expected_order
        );
        assert_eq!(graph.edges[0].id, mapped(&plan, original.edges[0].id));
        assert_ne!(graph.edges[0].id, original.edges[0].id);
        assert_eq!(
            graph.edges[0].from.node,
            mapped(&plan, original.edges[0].from.node)
        );
        assert_eq!(
            graph.edges[0].to.node,
            mapped(&plan, original.edges[0].to.node)
        );
        assert_eq!(map_in(graph), original_map);
        let table = current.document().identity_table().unwrap();
        table
            .require_owner(
                copied_node,
                EntityOwner::Entity(EntityIdentity::of(new_graph)),
            )
            .unwrap();
        table
            .require_owner(
                copied_state,
                EntityOwner::Entity(EntityIdentity::of(copied_node)),
            )
            .unwrap();
        assert!(matches!(
            table.require(script_node),
            Err(IdentityTableError::Missing(_))
        ));
        assert!(matches!(
            table.require(original.id),
            Err(IdentityTableError::Missing(_))
        ));
        assert!(matches!(
            table.require(old_script.state()),
            Err(IdentityTableError::Missing(_))
        ));
        let copied_script = match &graph
            .nodes
            .iter()
            .find(|node| node.id == copied_node)
            .unwrap()
            .definition
        {
            NodeDefinition::Script(script) => script,
            _ => panic!("missing copied Script"),
        };
        assert_eq!(copied_script.state(), copied_state);
        assert_eq!(copied_script.domain(), old_script.domain());
        assert_eq!(copied_script.source(), old_script.source());
        assert_eq!(
            copied_script.parameter_state(),
            old_script.parameter_state()
        );
        // A fresh node must receive its own retained floor during publication.
        // Restoring an empty history under that new node cannot rewind it.
        let mut restored = current.document().candidate();
        let node = restored.instruments[0]
            .channel
            .inserts
            .nodes
            .iter_mut()
            .find(|node| node.id == copied_node)
            .unwrap();
        node.definition = NodeDefinition::Script(ScriptDefinition::new(
            old_script.domain(),
            old_script.source().clone(),
            copied_state,
            synth_project_v2::script_parameters::ScriptParameterState::new(
                ScriptParameterHistory::empty(),
                Vec::new(),
            )
            .unwrap(),
            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
        ));
        let prepared = owner
            .prepare(
                current.revision().expected(),
                restored,
                current.assets().clone(),
            )
            .unwrap();
        let unchanged = owner.commit(prepared).unwrap();
        assert_eq!(unchanged.effect(), SnapshotEffect::Unchanged);
        assert_eq!(unchanged.snapshot().revision(), current.revision());
    }
}

mod copy_instrument_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{
            CopyIdentityPlan, CopyModelBindings, CopyModelError, CopyReferenceError,
            DefaultTuningCopy,
        },
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(32))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn rich_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let (mut candidate, assets, _) = saved_script_fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let channel = &mut candidate.instruments[0].channel;
        channel.inserts.nodes.push(amplifier(&mut batch));
        channel.insert_order = channel
            .inserts
            .nodes
            .iter()
            .rev()
            .map(|node| node.id)
            .collect();
        let node = channel.inserts.nodes[0].id;
        let mut layout = candidate.editor.layouts[0].clone();
        layout.id = mint(&mut batch);
        layout.scope = synth_project_v2::editor::EditorLayoutScope::Graph {
            graph: channel.inserts.id,
        };
        layout.nodes = vec![NodeLayout {
            node,
            position: position(222.0),
        }];
        for group in &mut layout.groups {
            group.id = mint(&mut batch);
            group.members = vec![node];
            for port in group.inputs.iter_mut().chain(&mut group.outputs) {
                port.node = node;
            }
        }
        candidate.editor.layouts.push(layout);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn extra_tuning(mut candidate: ProjectCandidate) -> (ProjectCandidate, TuningId) {
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let tuning: TuningId = mint(&mut batch);
        let mapping: KeyboardMappingId = mint(&mut batch);
        let mut value = serde_json::to_value(&candidate.tunings[0]).unwrap();
        value["id"] = json!(tuning);
        value["mapping"]["id"] = json!(mapping);
        value["name"] = json!("Destination-only tuning");
        candidate
            .tunings
            .push(serde_json::from_value(value).unwrap());
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, tuning)
    }
    fn bind_map(
        bindings: &mut CopyModelBindings<'_>,
        source: &ProjectCandidate,
        destination: &ProjectCandidate,
    ) {
        bindings
            .bind(
                source.sampling.maps()[0].id(),
                destination.sampling.maps()[0].id(),
            )
            .unwrap();
    }

    #[test]
    fn independent_instrument_and_both_layouts_publish_without_mutating_source_or_global_intent() {
        let (candidate, assets) = rich_fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 1, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        let original = &data.instruments[0];
        let original_bytes = serde_json::to_vec(original).unwrap();
        let plan = owner
            .plan_instrument_copy(source.clone(), original.id)
            .unwrap();
        let copied = plan
            .copy_instrument(original.id, &plan.model_bindings().unwrap())
            .unwrap();
        let new_id = copied.instrument().id;
        assert_ne!(new_id, original.id);
        assert_eq!(copied.instrument().name, original.name);
        assert_eq!(copied.instrument().description, original.description);
        assert_eq!(copied.instrument().category, original.category);
        assert_eq!(copied.instrument().color, original.color);
        assert_ne!(copied.instrument().patch.id, original.patch.id);
        assert_ne!(copied.instrument().channel.id, original.channel.id);
        assert_eq!(copied.instrument().performance, original.performance);
        assert_eq!(copied.instrument().patch.metadata, original.patch.metadata);
        assert_eq!(copied.instrument().trim, original.trim);
        assert_eq!(
            copied.instrument().patch.output_trim,
            original.patch.output_trim
        );
        assert_eq!(copied.instrument().channel.mix, original.channel.mix);
        let expected_layout_ids: Vec<_> = data
            .editor
            .layouts
            .iter()
            .map(|layout| mapped(&plan, layout.id))
            .collect();
        let (instance, layouts) = copied.into_parts();
        let mut candidate = source.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.instruments.push(instance);
        candidate.editor.layouts.extend(layouts);
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot();
        let published = current.document().data();
        let copy = published
            .instruments
            .iter()
            .find(|instance| instance.id == new_id)
            .unwrap();
        assert_eq!(published.instruments.last().unwrap().id, new_id);
        assert_eq!(
            published.editor.layouts[data.editor.layouts.len()..]
                .iter()
                .map(|layout| layout.id)
                .collect::<Vec<_>>(),
            expected_layout_ids
        );
        assert_eq!(
            published.editor.focused_instrument,
            data.editor.focused_instrument
        );
        assert_eq!(published.editor.row_grid, data.editor.row_grid);
        assert_eq!(published.editor.note_lanes, data.editor.note_lanes);
        assert_eq!(
            published.editor.layouts[..data.editor.layouts.len()],
            data.editor.layouts
        );
        assert_eq!(published.tracks, data.tracks);
        assert_eq!(
            copy.channel.insert_order,
            original
                .channel
                .insert_order
                .iter()
                .map(|node| mapped(&plan, *node))
                .collect::<Vec<_>>()
        );
        let table = current.document().identity_table().unwrap();
        table
            .require_owner(
                copy.patch.id,
                EntityOwner::Entity(EntityIdentity::of(new_id)),
            )
            .unwrap();
        table
            .require_owner(
                copy.channel.id,
                EntityOwner::Entity(EntityIdentity::of(new_id)),
            )
            .unwrap();
        table
            .require_owner(
                copy.patch.graph.id,
                EntityOwner::Entity(EntityIdentity::of(copy.patch.id)),
            )
            .unwrap();
        table
            .require_owner(
                copy.channel.inserts.id,
                EntityOwner::Entity(EntityIdentity::of(copy.channel.id)),
            )
            .unwrap();
        for old in &data.editor.layouts {
            let layout = published
                .editor
                .layouts
                .iter()
                .find(|layout| layout.id == mapped(&plan, old.id))
                .unwrap();
            assert_eq!(
                layout.scope.graph(),
                Some(mapped(&plan, old.scope.graph().unwrap()))
            );
            assert_eq!(layout.viewport, old.viewport);
            assert_eq!(layout.nodes.len(), old.nodes.len());
            assert_eq!(layout.groups.len(), old.groups.len());
            for position in &old.nodes {
                let copied = layout
                    .nodes
                    .iter()
                    .find(|node| node.node == mapped(&plan, position.node))
                    .unwrap();
                assert_eq!(copied.position, position.position);
            }
            for group in &old.groups {
                let copied = layout
                    .groups
                    .iter()
                    .find(|candidate| candidate.id == mapped(&plan, group.id))
                    .unwrap();
                table
                    .require_owner(
                        copied.id,
                        EntityOwner::Entity(EntityIdentity::of(layout.id)),
                    )
                    .unwrap();
                assert_eq!(copied.name, group.name);
                assert_eq!(copied.inputs.len(), group.inputs.len());
                assert_eq!(copied.outputs.len(), group.outputs.len());
                assert_eq!(copied.color, group.color);
                assert_eq!(copied.position, group.position);
                assert_eq!(copied.collapsed, group.collapsed);
                assert_eq!(
                    copied.members,
                    group
                        .members
                        .iter()
                        .map(|node| mapped(&plan, *node))
                        .collect::<Vec<_>>()
                );
                for (old, new) in group
                    .inputs
                    .iter()
                    .chain(&group.outputs)
                    .zip(copied.inputs.iter().chain(&copied.outputs))
                {
                    assert_eq!(new.node, mapped(&plan, old.node));
                    assert_eq!(new.label, old.label);
                    assert_eq!(new.port, old.port);
                }
            }
        }
        for old in &original.patch.graph.nodes {
            if let NodeDefinition::Script(script) = &old.definition {
                let node = mapped(&plan, old.id);
                table
                    .require_owner(
                        mapped(&plan, script.state()),
                        EntityOwner::Entity(EntityIdentity::of(node)),
                    )
                    .unwrap();
            }
        }
        assert_eq!(
            serde_json::to_vec(
                published
                    .instruments
                    .iter()
                    .find(|instance| instance.id == original.id)
                    .unwrap()
            )
            .unwrap(),
            original_bytes
        );
        let mut edit = current.document().candidate();
        let changed = edit
            .instruments
            .iter_mut()
            .find(|instance| instance.id == new_id)
            .unwrap();
        changed.name = "Independent edit".into();
        changed.patch.metadata.notes = Some("Only the copy".into());
        let prepared = owner
            .prepare(
                current.revision().expected(),
                edit,
                current.assets().clone(),
            )
            .unwrap();
        let edited = owner.commit(prepared).unwrap();
        assert_eq!(edited.effect(), SnapshotEffect::Published);
        assert_eq!(
            serde_json::to_vec(
                edited
                    .snapshot()
                    .document()
                    .data()
                    .instruments
                    .iter()
                    .find(|instance| instance.id == original.id)
                    .unwrap()
            )
            .unwrap(),
            original_bytes
        );
    }

    #[test]
    fn symbolic_default_import_requires_per_instrument_explicit_destination_meaning() {
        for follow_default in [false, true] {
            let (mut candidate, assets) = rich_fixture();
            candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
            let mut sources = registry();
            let source_owner = open(&mut sources, 3, candidate, assets);
            let source = source_owner.snapshot();
            let instrument = source.document().data().instruments[0].id;
            let (candidate, assets) = fixture();
            let (candidate, target) = extra_tuning(candidate);
            let mut destinations = registry();
            let mut destination = open(&mut destinations, 3, candidate, assets);
            let before = destination.snapshot();
            assert_eq!(source.revision(), before.revision());
            let plan = destination
                .plan_instrument_copy(source.clone(), instrument)
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            bind_map(
                &mut bindings,
                source.document().data(),
                before.document().data(),
            );
            bindings.omit_sidechain(instrument).unwrap();
            assert!(
                matches!(plan.copy_instrument(instrument,&bindings),Err(CopyModelError::MissingDefaultTuning(found)) if found==instrument)
            );
            let wrong = TuningId::try_from(before.document().data().master.id.as_u64()).unwrap();
            assert!(matches!(
                bindings.bind_default_tuning(instrument, DefaultTuningCopy::Definition(wrong)),
                Err(CopyModelError::Reference(
                    CopyReferenceError::DestinationTarget {
                        error: IdentityTableError::KindMismatch { .. },
                        ..
                    }
                ))
            ));
            assert!(matches!(
                plan.copy_instrument(instrument, &bindings),
                Err(CopyModelError::MissingDefaultTuning(_))
            ));
            let choice = if follow_default {
                DefaultTuningCopy::FollowDestinationDefault
            } else {
                DefaultTuningCopy::Definition(target)
            };
            bindings.bind_default_tuning(instrument, choice).unwrap();
            assert!(matches!(
                bindings
                    .bind_default_tuning(instrument, DefaultTuningCopy::FollowDestinationDefault),
                Err(CopyModelError::DuplicateDefaultTuning(_))
            ));
            assert!(matches!(
                bindings.omit_sidechain(instrument),
                Err(CopyModelError::DuplicateSidechainOmission(_))
            ));
            let copied = plan.copy_instrument(instrument, &bindings).unwrap();
            assert!(copied.instrument().performance.sidechain.is_none());
            let expected = if follow_default {
                TuningSelection::ProjectDefault {}
            } else {
                TuningSelection::Definition { tuning: target }
            };
            assert_eq!(copied.instrument().performance.tuning, expected);
            let new_id = copied.instrument().id;
            let (instance, layouts) = copied.into_parts();
            let mut candidate = before.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.instruments.push(instance);
            candidate.editor.layouts.extend(layouts);
            plan.check_destination(&destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            assert_eq!(
                publication
                    .snapshot()
                    .document()
                    .data()
                    .instruments
                    .iter()
                    .find(|instance| instance.id == new_id)
                    .unwrap()
                    .performance
                    .tuning,
                expected
            );
        }
    }

    #[test]
    fn omission_and_default_policies_are_scoped_per_instrument_not_shared_target() {
        let (mut candidate, assets) = rich_fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        let mut sources = registry();
        let mut source_owner = open(&mut sources, 5, candidate, assets);
        let original = source_owner.snapshot();
        let first = original.document().data().instruments[0].id;
        let duplication = source_owner
            .plan_instrument_copy(original.clone(), first)
            .unwrap();
        let second = duplication
            .copy_instrument(first, &duplication.model_bindings().unwrap())
            .unwrap();
        let second_id = second.instrument().id;
        let (instance, layouts) = second.into_parts();
        let mut candidate = original.document().candidate();
        candidate.allocation = duplication.candidate_allocation().clone();
        candidate.instruments.push(instance);
        candidate.editor.layouts.extend(layouts);
        duplication.check_destination(&source_owner).unwrap();
        let prepared = source_owner
            .prepare(
                original.revision().expected(),
                candidate,
                original.assets().clone(),
            )
            .unwrap();
        let publication = source_owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let source = publication.snapshot();
        let (candidate, assets) = fixture();
        let (candidate, target_tuning) = extra_tuning(candidate);
        let mut destinations = registry();
        let mut destination = open(&mut destinations, 6, candidate, assets);
        let before = destination.snapshot();
        let selected = source
            .document()
            .data()
            .instruments
            .iter()
            .map(|instance| EntityIdentity::of(instance.id))
            .chain(
                source
                    .document()
                    .data()
                    .editor
                    .layouts
                    .iter()
                    .map(|layout| EntityIdentity::of(layout.id)),
            )
            .collect::<Vec<_>>();
        let plan = destination
            .plan_copy_identities(source.clone(), selected)
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        bind_map(
            &mut bindings,
            source.document().data(),
            before.document().data(),
        );
        let source_bus = source.document().data().returns[0].id;
        let target_bus = before.document().data().master.id;
        bindings.bind(source_bus, target_bus).unwrap();
        bindings.omit_sidechain(first).unwrap();
        bindings
            .bind_default_tuning(first, DefaultTuningCopy::FollowDestinationDefault)
            .unwrap();
        bindings
            .bind_default_tuning(second_id, DefaultTuningCopy::Definition(target_tuning))
            .unwrap();
        let first_copy = plan.copy_instrument(first, &bindings).unwrap();
        let second_copy = plan.copy_instrument(second_id, &bindings).unwrap();
        assert!(first_copy.instrument().performance.sidechain.is_none());
        assert_eq!(
            second_copy
                .instrument()
                .performance
                .sidechain
                .unwrap()
                .owner,
            AudioTapOwner::Bus(target_bus)
        );
        assert_eq!(
            first_copy.instrument().performance.tuning,
            TuningSelection::ProjectDefault {}
        );
        assert_eq!(
            second_copy.instrument().performance.tuning,
            TuningSelection::Definition {
                tuning: target_tuning
            }
        );
        let mut candidate = before.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        let expected = [first_copy.instrument().id, second_copy.instrument().id];
        for copy in [first_copy, second_copy] {
            let (instance, layouts) = copy.into_parts();
            candidate.instruments.push(instance);
            candidate.editor.layouts.extend(layouts);
        }
        plan.check_destination(&destination).unwrap();
        let prepared = destination
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        assert_eq!(
            publication.snapshot().document().data().instruments
                [before.document().data().instruments.len()..]
                .iter()
                .map(|instance| instance.id)
                .collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn absent_and_owned_sidechains_never_need_or_accept_external_omission() {
        for owned_sidechain in [false, true] {
            let (mut candidate, assets) = rich_fixture();
            let id = candidate.instruments[0].id;
            candidate.instruments[0].performance.sidechain = if owned_sidechain {
                Some(AudioTap {
                    owner: AudioTapOwner::Channel(candidate.instruments[0].channel.id),
                    position: TapPosition::PreFader,
                })
            } else {
                None
            };
            let mut sources = registry();
            let source_owner = open(&mut sources, 8, candidate, assets);
            let source = source_owner.snapshot();
            let (candidate, assets) = fixture();
            let mut destinations = registry();
            let destination = open(&mut destinations, 9, candidate, assets);
            let before = destination.snapshot();
            let plan = destination
                .plan_instrument_copy(source.clone(), id)
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            bind_map(
                &mut bindings,
                source.document().data(),
                before.document().data(),
            );
            bindings
                .bind(
                    source.document().data().default_tuning,
                    before.document().data().default_tuning,
                )
                .unwrap();
            assert!(matches!(
                bindings.bind_default_tuning(id, DefaultTuningCopy::FollowDestinationDefault),
                Err(CopyModelError::NotProjectDefault(_))
            ));
            if owned_sidechain {
                assert!(matches!(
                    bindings.omit_sidechain(id),
                    Err(CopyModelError::OwnedSidechainOmission { .. })
                ));
            } else {
                assert!(matches!(
                    bindings.omit_sidechain(id),
                    Err(CopyModelError::NoSidechain(_))
                ));
            }
            let copy = plan.copy_instrument(id, &bindings).unwrap();
            assert_eq!(
                copy.instrument().performance.sidechain,
                if owned_sidechain {
                    Some(AudioTap {
                        owner: AudioTapOwner::Channel(copy.instrument().channel.id),
                        position: TapPosition::PreFader,
                    })
                } else {
                    None
                }
            );
            assert!(destination.is_current(&before));
        }
    }

    #[test]
    fn unselected_layouts_sources_and_foreign_policy_sets_refuse_without_silent_data_loss() {
        let (candidate, assets) = rich_fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 11, candidate, assets);
        let source = owner.snapshot();
        let id = source.document().data().instruments[0].id;
        let incomplete = owner
            .plan_copy_identities(source.clone(), [EntityIdentity::of(id)])
            .unwrap();
        assert!(matches!(
            incomplete.copy_instrument(id, &incomplete.model_bindings().unwrap()),
            Err(CopyModelError::LayoutNotSelected(_))
        ));
        let plan = owner.plan_instrument_copy(source.clone(), id).unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        assert!(matches!(
            bindings.omit_sidechain(id),
            Err(CopyModelError::InDocumentPolicy(_))
        ));
        assert!(matches!(
            bindings.bind_default_tuning(id, DefaultTuningCopy::FollowDestinationDefault),
            Err(CopyModelError::InDocumentPolicy(_))
        ));
        let other = owner.plan_instrument_copy(source.clone(), id).unwrap();
        assert!(matches!(
            plan.copy_instrument(id, &other.model_bindings().unwrap()),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        let empty = owner.plan_copy_identities(source.clone(), []).unwrap();
        assert!(empty.model_bindings().unwrap().omit_sidechain(id).is_err());
        assert!(
            empty
                .copy_instrument(id, &empty.model_bindings().unwrap())
                .is_err()
        );
        assert_eq!(
            plan.copy_instrument(id, &bindings).unwrap().layouts().len(),
            source.document().data().editor.layouts.len()
        );
        assert!(owner.is_current(&source));
    }

    #[test]
    fn in_document_symbolic_default_is_preserved_and_cannot_be_rebound() {
        let (mut candidate, assets) = rich_fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        let mut registry = registry();
        let owner = open(&mut registry, 12, candidate, assets);
        let source = owner.snapshot();
        let id = source.document().data().instruments[0].id;
        let plan = owner.plan_instrument_copy(source, id).unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        assert!(matches!(
            bindings.bind_default_tuning(id, DefaultTuningCopy::FollowDestinationDefault),
            Err(CopyModelError::InDocumentPolicy(_))
        ));
        assert_eq!(
            plan.copy_instrument(id, &bindings)
                .unwrap()
                .instrument()
                .performance
                .tuning,
            TuningSelection::ProjectDefault {}
        );
    }
    #[test]
    fn missing_import_tuning_sidechain_and_sampler_bindings_each_refuse_before_publication() {
        let (candidate, assets) = rich_fixture();
        let mut sources = registry();
        let source_owner = open(&mut sources, 14, candidate, assets);
        let source = source_owner.snapshot();
        let id = source.document().data().instruments[0].id;
        let (candidate, assets) = fixture();
        let (candidate, tuning) = extra_tuning(candidate);
        let mut destinations = registry();
        let mut destination = open(&mut destinations, 15, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_instrument_copy(source.clone(), id)
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        let source_tuning = source.document().data().default_tuning;
        let source_bus = source.document().data().returns[0].id;
        let source_map = source.document().data().sampling.maps()[0].id();
        assert!(
            matches!(plan.copy_instrument(id,&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(source_tuning))
        );
        bindings.bind(source_tuning, tuning).unwrap();
        assert!(
            matches!(plan.copy_instrument(id,&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(source_bus))
        );
        bindings
            .bind(source_bus, before.document().data().master.id)
            .unwrap();
        assert!(
            matches!(plan.copy_instrument(id,&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(source_map))
        );
        bind_map(
            &mut bindings,
            source.document().data(),
            before.document().data(),
        );
        let copied = plan.copy_instrument(id, &bindings).unwrap();
        assert_eq!(
            copied.instrument().performance.tuning,
            TuningSelection::Definition { tuning }
        );
        assert_eq!(
            copied.instrument().performance.sidechain,
            Some(AudioTap {
                owner: AudioTapOwner::Bus(before.document().data().master.id),
                position: TapPosition::PostFader
            })
        );
        assert!(destination.is_current(&before));
        let new_id = copied.instrument().id;
        let (instance, layouts) = copied.into_parts();
        let mut candidate = before.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.instruments.push(instance);
        candidate.editor.layouts.extend(layouts);
        plan.check_destination(&destination).unwrap();
        let prepared = destination
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        assert_eq!(
            publication
                .snapshot()
                .document()
                .data()
                .instruments
                .iter()
                .find(|instance| instance.id == new_id)
                .unwrap()
                .performance
                .sidechain
                .unwrap()
                .owner,
            AudioTapOwner::Bus(before.document().data().master.id)
        );
    }

    #[test]
    fn missing_and_unselected_import_policy_sources_refuse_and_keep_prior_choices() {
        use synth_project_v2::authoring::copy::CopyIdentityError;
        let (mut candidate, assets) = rich_fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        let mut sources = registry();
        let mut source_owner = open(&mut sources, 17, candidate, assets);
        let original = source_owner.snapshot();
        let first = original.document().data().instruments[0].id;
        let duplication = source_owner
            .plan_instrument_copy(original.clone(), first)
            .unwrap();
        let copied = duplication
            .copy_instrument(first, &duplication.model_bindings().unwrap())
            .unwrap();
        let unselected = copied.instrument().id;
        let (instance, layouts) = copied.into_parts();
        let mut candidate = original.document().candidate();
        candidate.allocation = duplication.candidate_allocation().clone();
        candidate.instruments.push(instance);
        candidate.editor.layouts.extend(layouts);
        duplication.check_destination(&source_owner).unwrap();
        let prepared = source_owner
            .prepare(
                original.revision().expected(),
                candidate,
                original.assets().clone(),
            )
            .unwrap();
        let publication = source_owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let source = publication.snapshot();
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let destination = open(&mut destinations, 18, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_instrument_copy(source.clone(), first)
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        bind_map(
            &mut bindings,
            source.document().data(),
            before.document().data(),
        );
        bindings
            .bind_default_tuning(first, DefaultTuningCopy::FollowDestinationDefault)
            .unwrap();
        bindings.omit_sidechain(first).unwrap();
        let expected = plan
            .copy_instrument(first, &bindings)
            .unwrap()
            .instrument()
            .performance
            .clone();
        assert!(
            matches!(bindings.omit_sidechain(unselected),Err(CopyModelError::Plan(CopyIdentityError::External(found))) if found==EntityIdentity::of(unselected))
        );
        assert!(
            matches!(bindings.bind_default_tuning(unselected,DefaultTuningCopy::FollowDestinationDefault),Err(CopyModelError::Plan(CopyIdentityError::External(found))) if found==EntityIdentity::of(unselected))
        );
        let missing = InstrumentId::try_from(u64::MAX).unwrap();
        assert!(
            matches!(bindings.omit_sidechain(missing),Err(CopyModelError::Plan(CopyIdentityError::Identity(IdentityTableError::Missing(found)))) if found==EntityIdentity::of(missing))
        );
        assert!(
            matches!(bindings.bind_default_tuning(missing,DefaultTuningCopy::FollowDestinationDefault),Err(CopyModelError::Plan(CopyIdentityError::Identity(IdentityTableError::Missing(found)))) if found==EntityIdentity::of(missing))
        );
        assert_eq!(
            plan.copy_instrument(first, &bindings)
                .unwrap()
                .instrument()
                .performance,
            expected
        );
        plan.check_destination(&destination).unwrap();
        assert!(destination.is_current(&before));
    }
}

mod copy_sampling_conformance {
    use super::*;
    use std::collections::BTreeMap;
    use synth_project_v2::{
        assets::{AssetEncoding, AssetError, AssetId},
        authoring::{
            copy::{CopyIdentityPlan, CopyModelError, CopyReferenceError},
            revision::{
                DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, RevisionError,
                SnapshotEffect,
            },
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(32))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn pcm(values: &[f32]) -> CanonicalAsset {
        CanonicalAsset::from_pcm(
            PcmShape::new(
                SourceSampleRate::try_from(DeviceSampleRate::CD_QUALITY).unwrap(),
                SourceChannelCount::try_from(1).unwrap(),
                SourceFrameCount::try_from(u64::try_from(values.len()).unwrap()).unwrap(),
            ),
            values,
        )
        .unwrap()
    }
    fn keys(assets: &CanonicalAssets) -> BTreeMap<AssetId, AssetEncoding> {
        assets
            .iter()
            .map(|asset| (asset.id(), asset.encoding()))
            .collect()
    }
    pub(super) fn rich(
        original: &[u8],
    ) -> (ProjectCandidate, CanonicalAssets, [SampleId; 2], SampleId) {
        let (mut candidate, _) = fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let sample = candidate.sampling.samples()[0].id();
        let map = candidate.sampling.maps()[0].id();
        let old_zone = candidate.sampling.maps()[0].zones()[0].id();
        let second = mint(&mut batch);
        let excluded = mint(&mut batch);
        let new_zone = mint(&mut batch);
        let mut assets = CanonicalAssets::default();
        let audio = assets
            .insert(pcm(&[0.25, -0.25, 0.0, -0.0, 0.5, -0.5, 0.75, -0.75]))
            .unwrap();
        let original = assets
            .insert(
                CanonicalAsset::from_bytes(
                    AssetEncoding::SourceBytesV1,
                    original.to_vec().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let excluded_audio = assets.insert(pcm(&[0.75; 8])).unwrap();
        let region = SampleRegion::new(SampleFrame::new(0), SampleFrame::new(8)).unwrap();
        let loop_region = SampleLoop::new(
            SampleRegion::new(SampleFrame::new(1), SampleFrame::new(6)).unwrap(),
            SampleFrameLength::new(2),
        );
        let first = SampleAsset::new(
            sample,
            "Imported audio".into(),
            "Metadata and exact original bytes".into(),
            audio,
            SampleDefaults::new(Some(MidiNote::C4), Some(region), Some(loop_region)).unwrap(),
            SampleSource::new(
                SampleOrigin::Imported {
                    path_hint: Some("../inert/not-opened.wav".into()),
                },
                Some(original),
            ),
        );
        let second_sample = SampleAsset::new(
            second,
            "Same PCM, another entity".into(),
            "Independent defaults".into(),
            audio,
            SampleDefaults::new(None, None, None).unwrap(),
            SampleSource::new(SampleOrigin::Generated {}, None),
        );
        let excluded_sample = SampleAsset::new(
            excluded,
            "Not selected".into(),
            "Must not transfer".into(),
            excluded_audio,
            SampleDefaults::new(None, None, None).unwrap(),
            SampleSource::new(SampleOrigin::Recorded {}, None),
        );
        let settings = SampleZoneSettings::new(
            KeyRange::FULL,
            VelocityRange::FULL,
            MidiNote::A4,
            ZoneFineTune::try_from(Cents::new(-12.5).unwrap()).unwrap(),
            region,
            Some(loop_region),
            ZoneGain::try_from(Gain::new(0.75).unwrap()).unwrap(),
        )
        .unwrap();
        let second_settings = SampleZoneSettings::new(
            KeyRange::FULL,
            VelocityRange::FULL,
            MidiNote::C4,
            ZoneFineTune::try_from(Cents::new(7.5).unwrap()).unwrap(),
            SampleRegion::new(SampleFrame::new(1), SampleFrame::new(7)).unwrap(),
            None,
            ZoneGain::try_from(Gain::new(0.5).unwrap()).unwrap(),
        )
        .unwrap();
        let map = SampleMap::new(
            map,
            "Ordered overlapping zones".into(),
            ZoneSelection::FirstMatch,
            vec![
                SampleZone::new(new_zone, second, second_settings),
                SampleZone::new(old_zone, sample, settings),
            ],
        )
        .unwrap();
        candidate.sampling =
            SamplingData::new(vec![first, second_sample, excluded_sample], vec![map]).unwrap();
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets, [sample, second], excluded)
    }
    fn change_pcm(mut candidate: ProjectCandidate, audio: AssetId, end: u64) -> ProjectCandidate {
        let sample = &candidate.sampling.samples()[0];
        let replacement = SampleAsset::new(
            sample.id(),
            sample.name().into(),
            sample.description().into(),
            audio,
            sample.defaults(),
            sample.source().clone(),
        );
        let maps = candidate
            .sampling
            .maps()
            .iter()
            .map(|map| {
                SampleMap::new(
                    map.id(),
                    map.name().into(),
                    map.selection(),
                    map.zones()
                        .iter()
                        .map(|zone| {
                            let settings = zone.settings();
                            SampleZone::new(
                                zone.id(),
                                zone.sample(),
                                SampleZoneSettings::new(
                                    settings.keys(),
                                    settings.velocities(),
                                    settings.root_key(),
                                    settings.fine_tune(),
                                    SampleRegion::new(SampleFrame::new(0), SampleFrame::new(end))
                                        .unwrap(),
                                    None,
                                    settings.gain(),
                                )
                                .unwrap(),
                            )
                        })
                        .collect(),
                )
                .unwrap()
            })
            .collect();
        candidate.sampling = SamplingData::new(vec![replacement], maps).unwrap();
        candidate
    }

    #[test]
    fn combined_instrument_map_and_samples_import_publishes_exact_payloads_and_survives_source_retirement()
     {
        let (candidate, assets, samples, excluded) = rich(b"original recording bytes");
        let mut sources = registry();
        let source_owner = open(&mut sources, 1, candidate, assets);
        let source = source_owner.snapshot();
        let data = source.document().data();
        let map = &data.sampling.maps()[0];
        let instrument = data.instruments[0].id;
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let mut destination = open(&mut destinations, 2, candidate, assets);
        let before = destination.snapshot();
        let selected = std::iter::once(EntityIdentity::of(instrument))
            .chain(
                data.editor
                    .layouts
                    .iter()
                    .map(|layout| EntityIdentity::of(layout.id)),
            )
            .chain([
                EntityIdentity::of(map.id()),
                EntityIdentity::of(samples[0]),
                EntityIdentity::of(samples[1]),
            ])
            .collect::<Vec<_>>();
        let plan = destination
            .plan_copy_identities(source.clone(), selected)
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        bindings
            .bind(data.default_tuning, before.document().data().default_tuning)
            .unwrap();
        bindings
            .bind(data.returns[0].id, before.document().data().returns[0].id)
            .unwrap();
        let copied = plan.copy_sampling(&bindings).unwrap();
        let mut expected = keys(before.assets());
        let expected_samples: Vec<_> = data
            .sampling
            .samples()
            .iter()
            .filter(|sample| samples.contains(&sample.id()))
            .cloned()
            .collect();
        for sample in &expected_samples {
            expected.extend(sample.asset_references());
        }
        assert_eq!(keys(copied.assets()), expected);
        assert_eq!(expected.len(), 3);
        let excluded_asset = data
            .sampling
            .samples()
            .iter()
            .find(|sample| sample.id() == excluded)
            .unwrap()
            .pcm();
        assert!(!keys(copied.assets()).contains_key(&excluded_asset));
        let new_map = mapped(&plan, map.id());
        let new_samples = [mapped(&plan, samples[0]), mapped(&plan, samples[1])];
        let copied_map = copied
            .sampling()
            .maps()
            .iter()
            .find(|map| map.id() == new_map)
            .unwrap();
        assert_eq!(copied_map.name(), map.name());
        assert_eq!(copied_map.selection(), map.selection());
        assert_eq!(
            copied_map
                .zones()
                .iter()
                .map(|zone| zone.id())
                .collect::<Vec<_>>(),
            map.zones()
                .iter()
                .map(|zone| mapped(&plan, zone.id()))
                .collect::<Vec<_>>()
        );
        for (old, new) in map.zones().iter().zip(copied_map.zones()) {
            assert_eq!(new.sample(), mapped(&plan, old.sample()));
            assert_eq!(
                serde_json::to_string(&new.settings()).unwrap(),
                serde_json::to_string(&old.settings()).unwrap()
            );
        }
        assert_eq!(
            copied_map
                .select_zone(MidiNote::C4, SampleVelocity::new(unit(0.5)))
                .unwrap()
                .sample(),
            new_samples[1]
        );
        for old in &expected_samples {
            let new = copied
                .sampling()
                .samples()
                .iter()
                .find(|sample| sample.id() == mapped(&plan, old.id()))
                .unwrap();
            assert_eq!(new.name(), old.name());
            assert_eq!(new.description(), old.description());
            assert_eq!(new.pcm(), old.pcm());
            assert_eq!(new.defaults(), old.defaults());
            assert_eq!(new.source(), old.source());
        }
        let payloads: Vec<_> = expected_samples
            .iter()
            .flat_map(SampleAsset::asset_references)
            .map(|(id, encoding)| {
                (
                    id,
                    encoding,
                    source.assets().get(id, encoding).unwrap().bytes().to_vec(),
                )
            })
            .collect();
        let instance = plan.copy_instrument(instrument, &bindings).unwrap();
        let new_instrument = instance.instrument().id;
        let (instance, layouts) = instance.into_parts();
        let (sampling, assets) = copied.into_parts();
        let mut candidate = before.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.sampling = sampling;
        candidate.instruments.push(instance);
        candidate.editor.layouts.extend(layouts);
        plan.check_destination(&destination).unwrap();
        let prepared = destination
            .prepare(before.revision().expected(), candidate, assets)
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot();
        let table = current.document().identity_table().unwrap();
        for zone in current
            .document()
            .data()
            .sampling
            .maps()
            .iter()
            .find(|map| map.id() == new_map)
            .unwrap()
            .zones()
        {
            table
                .require_owner(zone.id(), EntityOwner::Entity(EntityIdentity::of(new_map)))
                .unwrap();
        }
        let sampler = current
            .document()
            .data()
            .instruments
            .iter()
            .find(|instance| instance.id == new_instrument)
            .unwrap()
            .patch
            .graph
            .nodes
            .iter()
            .find_map(|node| {
                if let NodeDefinition::Sampler(sampler) = &node.definition {
                    Some(sampler)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(sampler.map, new_map);
        for id in new_samples {
            table.require(id).unwrap();
        }
        assert_eq!(keys(current.assets()), expected);
        drop(bindings);
        drop(plan);
        drop(source);
        drop(source_owner);
        for (id, encoding, bytes) in payloads {
            assert_eq!(
                destination
                    .snapshot()
                    .assets()
                    .get(id, encoding)
                    .unwrap()
                    .bytes(),
                bytes
            );
        }
    }

    #[test]
    fn map_only_import_requires_both_bindings_and_refuses_short_targets_without_clamping() {
        for short in [false, true] {
            let (candidate, assets, samples, _) = rich(b"source bytes");
            let mut sources = registry();
            let source_owner = open(&mut sources, 4, candidate, assets);
            let source = source_owner.snapshot();
            let map = source.document().data().sampling.maps()[0].id();
            let (mut candidate, mut assets) = fixture();
            if short {
                let audio = assets.insert(pcm(&[0.0; 2])).unwrap();
                candidate = change_pcm(candidate, audio, 2);
            }
            let mut destinations = registry();
            let mut destination = open(&mut destinations, 4, candidate, assets);
            let before = destination.snapshot();
            assert_eq!(source.revision(), before.revision());
            let plan = destination
                .plan_copy_identities(source.clone(), [EntityIdentity::of(map)])
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            assert!(
                matches!(plan.copy_sampling(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(samples[1]))
            );
            let target = before.document().data().sampling.samples()[0].id();
            bindings.bind(samples[1], target).unwrap();
            assert!(
                matches!(plan.copy_sampling(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(samples[0]))
            );
            bindings.bind(samples[0], target).unwrap();
            if short {
                assert!(matches!(
                    plan.copy_sampling(&bindings),
                    Err(CopyModelError::Sampling(SamplingError::RegionOutsideSource))
                ));
                assert!(destination.is_current(&before));
            } else {
                let copied = plan.copy_sampling(&bindings).unwrap();
                assert_eq!(keys(copied.assets()), keys(before.assets()));
                assert_eq!(
                    copied.sampling().samples(),
                    before.document().data().sampling.samples()
                );
                let new_map = mapped(&plan, map);
                assert!(
                    copied
                        .sampling()
                        .maps()
                        .iter()
                        .find(|map| map.id() == new_map)
                        .unwrap()
                        .zones()
                        .iter()
                        .all(|zone| zone.sample() == target)
                );
                let (sampling, assets) = copied.into_parts();
                let mut candidate = before.document().candidate();
                candidate.allocation = plan.candidate_allocation().clone();
                candidate.sampling = sampling;
                plan.check_destination(&destination).unwrap();
                let prepared = destination
                    .prepare(before.revision().expected(), candidate, assets)
                    .unwrap();
                let publication = destination.commit(prepared).unwrap();
                assert_eq!(publication.effect(), SnapshotEffect::Published);
            }
        }
    }

    #[test]
    fn in_document_sample_duplication_reuses_canonical_content_without_retargeting_original_maps() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 6, candidate, assets);
        let source = owner.snapshot();
        let old = &source.document().data().sampling.samples()[0];
        let plan = owner
            .plan_copy_identities(source.clone(), [EntityIdentity::of(old.id())])
            .unwrap();
        let copied = plan.copy_sampling(&plan.model_bindings().unwrap()).unwrap();
        assert_eq!(keys(copied.assets()), keys(source.assets()));
        assert_eq!(
            copied.sampling().maps(),
            source.document().data().sampling.maps()
        );
        let new_sample = copied
            .sampling()
            .samples()
            .iter()
            .find(|sample| sample.id() == mapped(&plan, old.id()))
            .unwrap();
        assert_ne!(new_sample.id(), old.id());
        assert_eq!(new_sample.pcm(), old.pcm());
        assert_eq!(new_sample.source(), old.source());
        let (sampling, assets) = copied.into_parts();
        let mut candidate = source.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.sampling = sampling;
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(source.revision().expected(), candidate, assets)
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        assert_eq!(publication.snapshot().assets().iter().count(), 1);
    }

    #[test]
    fn same_bytes_with_different_current_encoding_refuse_sampling_preparation() {
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let destination = open(&mut destinations, 8, candidate, assets);
        let before = destination.snapshot();
        let old_pcm = before.document().data().sampling.samples()[0].pcm();
        let bytes = before
            .assets()
            .get(old_pcm, AssetEncoding::PcmF32LeV1)
            .unwrap()
            .bytes()
            .to_vec();
        let (candidate, assets, samples, _) = rich(&bytes);
        let mut sources = registry();
        let source_owner = open(&mut sources, 9, candidate, assets);
        let source = source_owner.snapshot();
        let plan = destination
            .plan_copy_identities(source, [EntityIdentity::of(samples[0])])
            .unwrap();
        assert!(
            matches!(plan.copy_sampling(&plan.model_bindings().unwrap()),Err(CopyModelError::Asset(AssetError::EncodingMismatch{id,..})) if id==old_pcm)
        );
        assert!(destination.is_current(&before));
    }

    #[test]
    fn retired_only_encoding_conflict_is_refused_by_owner_lifetime_admission() {
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let mut destination = open(&mut destinations, 11, candidate, assets);
        let old = destination.snapshot();
        let old_pcm = old.document().data().sampling.samples()[0].pcm();
        let bytes = old
            .assets()
            .get(old_pcm, AssetEncoding::PcmF32LeV1)
            .unwrap()
            .bytes()
            .to_vec();
        let mut assets = old.assets().clone();
        let audio = assets.insert(pcm(&[0.75; 8])).unwrap();
        let candidate = change_pcm(old.document().candidate(), audio, 8);
        let prepared = destination
            .prepare(old.revision().expected(), candidate, assets)
            .unwrap();
        let changed = destination.commit(prepared).unwrap();
        assert_eq!(changed.effect(), SnapshotEffect::Published);
        drop(old);
        drop(changed);
        let before = destination.snapshot();
        assert!(
            before
                .assets()
                .get(old_pcm, AssetEncoding::PcmF32LeV1)
                .is_err()
        );
        let (candidate, assets, samples, _) = rich(&bytes);
        let mut sources = registry();
        let source_owner = open(&mut sources, 12, candidate, assets);
        let plan = destination
            .plan_copy_identities(source_owner.snapshot(), [EntityIdentity::of(samples[0])])
            .unwrap();
        let copied = plan.copy_sampling(&plan.model_bindings().unwrap()).unwrap();
        assert_eq!(
            copied
                .assets()
                .get(old_pcm, AssetEncoding::SourceBytesV1)
                .unwrap()
                .bytes(),
            bytes
        );
        let (sampling, assets) = copied.into_parts();
        let mut candidate = before.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.sampling = sampling;
        plan.check_destination(&destination).unwrap();
        assert!(
            matches!(destination.prepare(before.revision().expected(),candidate,assets),Err(RevisionError::Asset(AssetError::EncodingMismatch{id,..})) if id==old_pcm)
        );
        assert!(destination.is_current(&before));
    }

    #[test]
    fn zone_only_selection_refuses_while_empty_selection_and_foreign_context_stay_explicit() {
        let (candidate, assets, _, _) = rich(b"original");
        let mut sources = registry();
        let source_owner = open(&mut sources, 14, candidate, assets);
        let source = source_owner.snapshot();
        let zone = source.document().data().sampling.maps()[0].zones()[0].id();
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let destination = open(&mut destinations, 15, candidate, assets);
        let before = destination.snapshot();
        let partial = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(zone)])
            .unwrap();
        assert!(
            matches!(partial.copy_sampling(&partial.model_bindings().unwrap()),Err(CopyModelError::SamplingSelection(found)) if found==EntityIdentity::of(mapped(&partial,zone)))
        );
        let empty = destination
            .plan_copy_identities(source.clone(), [])
            .unwrap();
        let copied = empty
            .copy_sampling(&empty.model_bindings().unwrap())
            .unwrap();
        assert_eq!(copied.sampling(), &before.document().data().sampling);
        assert_eq!(keys(copied.assets()), keys(before.assets()));
        assert_eq!(
            empty.candidate_allocation(),
            &before.document().data().allocation
        );
        let other = destination.plan_copy_identities(source, []).unwrap();
        assert!(matches!(
            empty.copy_sampling(&other.model_bindings().unwrap()),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        assert!(destination.is_current(&before));
    }
    #[test]
    fn in_document_map_copy_retains_unselected_samples_and_remaps_selected_samples() {
        for select_first in [false, true] {
            let (candidate, assets, samples, _) = rich(b"original source");
            let mut registry = registry();
            let mut owner = open(&mut registry, 17, candidate, assets);
            let source = owner.snapshot();
            let original = &source.document().data().sampling.maps()[0];
            let mut selected = vec![EntityIdentity::of(original.id())];
            if select_first {
                selected.push(EntityIdentity::of(samples[0]));
            }
            let plan = owner
                .plan_copy_identities(source.clone(), selected)
                .unwrap();
            let bindings = plan.model_bindings().unwrap();
            let copied = plan.copy_sampling(&bindings).unwrap();
            let new_map = mapped(&plan, original.id());
            let map = copied
                .sampling()
                .maps()
                .iter()
                .find(|map| map.id() == new_map)
                .unwrap();
            for (old, new) in original.zones().iter().zip(map.zones()) {
                let expected = if select_first && old.sample() == samples[0] {
                    mapped(&plan, old.sample())
                } else {
                    old.sample()
                };
                assert_eq!(new.sample(), expected);
                assert_eq!(new.settings(), old.settings());
            }
            assert_eq!(map.zones().len(), original.zones().len());
            assert_eq!(keys(copied.assets()), keys(source.assets()));
            assert_eq!(
                copied.sampling().samples().len(),
                source.document().data().sampling.samples().len() + usize::from(select_first)
            );
            let expected_map = map.clone();
            let (sampling, assets) = copied.into_parts();
            let mut candidate = source.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.sampling = sampling;
            plan.check_destination(&owner).unwrap();
            let prepared = owner
                .prepare(source.revision().expected(), candidate, assets)
                .unwrap();
            let publication = owner.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let published = publication
                .snapshot()
                .document()
                .data()
                .sampling
                .maps()
                .iter()
                .find(|map| map.id() == new_map)
                .unwrap();
            assert_eq!(published.zones()[0].sample(), samples[1]);
            assert_eq!(published, &expected_map);
            assert_eq!(
                publication
                    .snapshot()
                    .document()
                    .data()
                    .sampling
                    .samples()
                    .len(),
                source.document().data().sampling.samples().len() + usize::from(select_first)
            );
            if select_first {
                publication
                    .snapshot()
                    .document()
                    .identity_table()
                    .unwrap()
                    .require(mapped(&plan, samples[0]))
                    .unwrap();
            }
        }
    }

    #[test]
    fn separately_constructed_equal_pcm_keeps_the_existing_destination_payload() {
        let (candidate, assets) = fixture();
        let mut sources = registry();
        let source_owner = open(&mut sources, 19, candidate, assets);
        let source = source_owner.snapshot();
        let sample = &source.document().data().sampling.samples()[0];
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let mut destination = open(&mut destinations, 20, candidate, assets);
        let before = destination.snapshot();
        let pcm_id = sample.pcm();
        let source_asset = source
            .assets()
            .get(pcm_id, AssetEncoding::PcmF32LeV1)
            .unwrap();
        let destination_asset = before
            .assets()
            .get(pcm_id, AssetEncoding::PcmF32LeV1)
            .unwrap();
        assert!(!std::ptr::eq(source_asset, destination_asset));
        assert_eq!(source_asset.bytes(), destination_asset.bytes());
        let plan = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(sample.id())])
            .unwrap();
        let copied = plan.copy_sampling(&plan.model_bindings().unwrap()).unwrap();
        assert_eq!(keys(copied.assets()), keys(before.assets()));
        assert!(std::ptr::eq(
            copied
                .assets()
                .get(pcm_id, AssetEncoding::PcmF32LeV1)
                .unwrap(),
            destination_asset
        ));
        assert_eq!(copied.sampling().samples().len(), 2);
        let (sampling, assets) = copied.into_parts();
        let mut candidate = before.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.sampling = sampling;
        plan.check_destination(&destination).unwrap();
        let prepared = destination
            .prepare(before.revision().expected(), candidate, assets)
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        assert_eq!(publication.snapshot().assets().iter().count(), 1);
        assert_eq!(
            publication
                .snapshot()
                .document()
                .data()
                .sampling
                .samples()
                .len(),
            2
        );
        assert!(std::ptr::eq(
            publication
                .snapshot()
                .assets()
                .get(pcm_id, AssetEncoding::PcmF32LeV1)
                .unwrap(),
            destination_asset
        ));
    }
}

mod copy_tuning_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{
            CopyIdentityError, CopyIdentityPlan, CopyModelBindings, CopyModelError,
            CopyReferenceError, DefaultTuningCopy,
        },
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn authored(
        default: bool,
        provenance: Option<TuningProvenance>,
    ) -> (ProjectCandidate, CanonicalAssets) {
        let (mut candidate, assets) = fixture();
        let tuning = candidate.tunings[0].id();
        let mapping = candidate.tunings[0].mapping().id();
        let cents = |value| ScaleInterval::Cents {
            value: ScaleCents::try_from(Cents::new(value).unwrap()).unwrap(),
        };
        let scale = ScaleDefinition::new(
            ScaleInterval::Ratio {
                numerator: 6.try_into().unwrap(),
                denominator: 3.try_into().unwrap(),
            },
            vec![
                cents(-0.0),
                ScaleInterval::Ratio {
                    numerator: 16.try_into().unwrap(),
                    denominator: 15.try_into().unwrap(),
                },
                cents(350.25),
                cents(550.5),
                ScaleInterval::Ratio {
                    numerator: 3.try_into().unwrap(),
                    denominator: 2.try_into().unwrap(),
                },
                cents(900.0),
                cents(1050.0),
            ],
        )
        .unwrap();
        let mapping = KeyboardMapping::new(
            mapping,
            std::array::from_fn(|key| {
                ScaleDegree::new(
                    i32::try_from(key).unwrap() - 60 + if key % 13 == 0 { 2 } else { 0 },
                )
            }),
        );
        candidate.tunings[0] = TuningDefinition::new(
            tuning,
            "Authored irregular scale".into(),
            scale,
            mapping,
            MidiNote::C4,
            ReferenceFrequency::try_from(Hertz::new(442.125).unwrap()).unwrap(),
            provenance,
        )
        .unwrap();
        candidate.instruments[0].performance.tuning = if default {
            TuningSelection::ProjectDefault {}
        } else {
            TuningSelection::Definition { tuning }
        };
        let ScaleInterval::Cents { value } = candidate.tunings[0].scale().degrees()[0] else {
            panic!("the signed-zero fixture must use authored cents");
        };
        assert_eq!(value.as_cents().as_f32().to_bits(), (-0.0_f32).to_bits());
        (candidate, assets)
    }
    fn selected(source: &ProjectCandidate, tuning: bool) -> Vec<EntityIdentity> {
        std::iter::once(EntityIdentity::of(source.instruments[0].id))
            .chain(
                source
                    .editor
                    .layouts
                    .iter()
                    .map(|layout| EntityIdentity::of(layout.id)),
            )
            .chain(tuning.then(|| EntityIdentity::of(source.default_tuning)))
            .collect()
    }
    fn external(
        bindings: &mut CopyModelBindings<'_>,
        source: &ProjectCandidate,
        destination: &ProjectCandidate,
    ) {
        bindings
            .bind(
                source.sampling.maps()[0].id(),
                destination.sampling.maps()[0].id(),
            )
            .unwrap();
        bindings.omit_sidechain(source.instruments[0].id).unwrap();
    }
    fn exact_interval(old: ScaleInterval, new: ScaleInterval) {
        match (old, new) {
            (ScaleInterval::Cents { value: a }, ScaleInterval::Cents { value: b }) => assert_eq!(
                a.as_cents().as_f32().to_bits(),
                b.as_cents().as_f32().to_bits()
            ),
            (
                ScaleInterval::Ratio {
                    numerator: a,
                    denominator: b,
                },
                ScaleInterval::Ratio {
                    numerator: c,
                    denominator: d,
                },
            ) => {
                assert_eq!(a, c);
                assert_eq!(b, d);
            }
            _ => panic!("authored interval representation changed"),
        }
    }
    fn preserved(old: &TuningDefinition, new: &TuningDefinition, plan: &CopyIdentityPlan) {
        let ScaleInterval::Cents { value } = old.scale().degrees()[0] else {
            panic!("the captured source must retain authored signed-zero cents");
        };
        assert_eq!(value.as_cents().as_f32().to_bits(), (-0.0_f32).to_bits());
        assert_eq!(new.id(), mapped(plan, old.id()));
        assert_ne!(new.id(), old.id());
        assert_eq!(new.mapping().id(), mapped(plan, old.mapping().id()));
        assert_ne!(new.mapping().id(), old.mapping().id());
        assert_eq!(new.name(), old.name());
        assert_eq!(new.reference_key(), old.reference_key());
        assert_eq!(
            new.reference_frequency().as_hertz().as_f32().to_bits(),
            old.reference_frequency().as_hertz().as_f32().to_bits()
        );
        assert_eq!(new.provenance(), old.provenance());
        exact_interval(old.scale().period(), new.scale().period());
        assert_eq!(old.scale().degrees().len(), new.scale().degrees().len());
        for (a, b) in old.scale().degrees().iter().zip(new.scale().degrees()) {
            exact_interval(*a, *b);
        }
        let old_table = old.derive_frequencies().unwrap();
        let new_table = new.derive_frequencies().unwrap();
        for key in 0..=127_u8 {
            let key = MidiNote::new(key).unwrap();
            assert_eq!(new.mapping().degree_at(key), old.mapping().degree_at(key));
            assert_eq!(
                new_table.frequency_at(key).as_f32().to_bits(),
                old_table.frequency_at(key).as_f32().to_bits()
            );
        }
        assert!(
            serde_json::to_value(new)
                .unwrap()
                .get("frequencies")
                .is_none()
        );
    }

    #[test]
    fn copied_authored_tuning_and_instrument_publish_for_definition_and_explicit_copied_default() {
        for default in [false, true] {
            for provenance in [
                None,
                Some(TuningProvenance::new(Some(String::new()), None).unwrap()),
                Some(TuningProvenance::new(None, Some(String::new())).unwrap()),
                Some(
                    TuningProvenance::new(
                        Some("! scala source\nexact text".into()),
                        Some("kbm original\n".into()),
                    )
                    .unwrap(),
                ),
            ] {
                let (candidate, assets) = authored(default, provenance);
                let mut sources = registry();
                let source_owner = open(&mut sources, 1, candidate, assets);
                let source = source_owner.snapshot();
                let data = source.document().data();
                let (candidate, assets) = fixture();
                let mut destinations = registry();
                let mut destination = open(&mut destinations, 2, candidate, assets);
                let before = destination.snapshot();
                let plan = destination
                    .plan_copy_identities(source.clone(), selected(data, true))
                    .unwrap();
                let mut bindings = plan.model_bindings().unwrap();
                external(&mut bindings, data, before.document().data());
                let id = data.instruments[0].id;
                if default {
                    assert!(matches!(
                        plan.copy_instrument(id, &bindings),
                        Err(CopyModelError::MissingDefaultTuning(_))
                    ));
                    bindings.bind_default_to_copied_tuning(id).unwrap();
                }
                let copied = plan.copy_tunings(&bindings).unwrap();
                let target = mapped(&plan, data.default_tuning);
                let definition = copied
                    .definitions()
                    .iter()
                    .find(|tuning| tuning.id() == target)
                    .unwrap();
                preserved(&data.tunings[0], definition, &plan);
                let instrument = plan.copy_instrument(id, &bindings).unwrap();
                assert_eq!(
                    instrument.instrument().performance.tuning,
                    TuningSelection::Definition { tuning: target }
                );
                let new_id = instrument.instrument().id;
                let (instance, layouts) = instrument.into_parts();
                let mut candidate = before.document().candidate();
                candidate.allocation = plan.candidate_allocation().clone();
                candidate.tunings = copied.into_definitions();
                candidate.instruments.push(instance);
                candidate.editor.layouts.extend(layouts);
                plan.check_destination(&destination).unwrap();
                let prepared = destination
                    .prepare(
                        before.revision().expected(),
                        candidate,
                        before.assets().clone(),
                    )
                    .unwrap();
                let publication = destination.commit(prepared).unwrap();
                assert_eq!(publication.effect(), SnapshotEffect::Published);
                let current = publication.snapshot().document();
                assert_eq!(
                    current.data().default_tuning,
                    before.document().data().default_tuning
                );
                assert_eq!(current.data().tunings.len(), 2);
                assert!(
                    current
                        .data()
                        .tunings
                        .windows(2)
                        .all(|pair| pair[0].id() < pair[1].id())
                );
                let copied = current
                    .data()
                    .tunings
                    .iter()
                    .find(|tuning| tuning.id() == target)
                    .unwrap();
                preserved(&data.tunings[0], copied, &plan);
                current
                    .identity_table()
                    .unwrap()
                    .require_owner(
                        copied.mapping().id(),
                        EntityOwner::Entity(EntityIdentity::of(target)),
                    )
                    .unwrap();
                assert_eq!(
                    current
                        .data()
                        .instruments
                        .iter()
                        .find(|instance| instance.id == new_id)
                        .unwrap()
                        .performance
                        .tuning,
                    TuningSelection::Definition { tuning: target }
                );
            }
        }
    }

    #[test]
    fn foreign_namespace_import_publishes_two_instruments_with_independent_default_policies() {
        for destination_definition in [false, true] {
            let (candidate, assets) = authored(true, None);
            let mut sources = registry();
            let mut source_owner = open(&mut sources, 12, candidate, assets);
            let original = source_owner.snapshot();
            let first = original.document().data().instruments[0].id;
            let duplication = source_owner
                .plan_instrument_copy(original.clone(), first)
                .unwrap();
            let copy = duplication
                .copy_instrument(first, &duplication.model_bindings().unwrap())
                .unwrap();
            let second = copy.instrument().id;
            let (instance, layouts) = copy.into_parts();
            let mut candidate = original.document().candidate();
            candidate.allocation = duplication.candidate_allocation().clone();
            candidate.instruments.push(instance);
            candidate.editor.layouts.extend(layouts);
            duplication.check_destination(&source_owner).unwrap();
            let prepared = source_owner
                .prepare(
                    original.revision().expected(),
                    candidate,
                    original.assets().clone(),
                )
                .unwrap();
            let publication = source_owner.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let source = publication.snapshot();
            let data = source.document().data();
            let (mut candidate, assets) = fixture();
            candidate.allocation = serde_json::from_value(json!({
                "namespace": ProjectNamespace::from_bytes([9; 16]).to_string(),
                "high_water": candidate.allocation.high_water().to_string()
            }))
            .unwrap();
            let mut destinations = registry();
            let mut destination = open(&mut destinations, 13, candidate, assets);
            let before = destination.snapshot();
            assert_ne!(
                data.allocation.namespace(),
                before.document().data().allocation.namespace()
            );
            let roots = selected(data, true)
                .into_iter()
                .chain([EntityIdentity::of(second)]);
            let plan = destination
                .plan_copy_identities(source.clone(), roots)
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            external(&mut bindings, data, before.document().data());
            bindings.omit_sidechain(second).unwrap();
            let target = before.document().data().default_tuning;
            let policy = if destination_definition {
                DefaultTuningCopy::Definition(target)
            } else {
                DefaultTuningCopy::FollowDestinationDefault
            };
            if destination_definition {
                bindings.bind_default_tuning(second, policy).unwrap();
                bindings.bind_default_to_copied_tuning(first).unwrap();
            } else {
                bindings.bind_default_to_copied_tuning(first).unwrap();
                bindings.bind_default_tuning(second, policy).unwrap();
            }
            let tunings = plan.copy_tunings(&bindings).unwrap();
            let copied_tuning = mapped(&plan, data.default_tuning);
            let expected = [
                TuningSelection::Definition {
                    tuning: copied_tuning,
                },
                if destination_definition {
                    TuningSelection::Definition { tuning: target }
                } else {
                    TuningSelection::ProjectDefault {}
                },
            ];
            let mut candidate = before.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.tunings = tunings.into_definitions();
            for (id, expected) in [first, second].into_iter().zip(expected) {
                let copy = plan.copy_instrument(id, &bindings).unwrap();
                assert_eq!(copy.instrument().performance.tuning, expected);
                let (instance, layouts) = copy.into_parts();
                candidate.instruments.push(instance);
                candidate.editor.layouts.extend(layouts);
            }
            plan.check_destination(&destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let published = publication.snapshot().document();
            assert_eq!(published.data().default_tuning, target);
            assert_eq!(published.data().instruments.len(), 3);
            assert_eq!(published.data().tunings.len(), 2);
            for (id, expected) in [first, second].into_iter().zip(expected) {
                let instance = published
                    .data()
                    .instruments
                    .iter()
                    .find(|instance| instance.id == mapped(&plan, id))
                    .unwrap();
                assert_eq!(instance.performance.tuning, expected);
            }
            let tuning = published
                .data()
                .tunings
                .iter()
                .find(|tuning| tuning.id() == copied_tuning)
                .unwrap();
            preserved(&data.tunings[0], tuning, &plan);
            published
                .identity_table()
                .unwrap()
                .require_owner(
                    tuning.mapping().id(),
                    EntityOwner::Entity(EntityIdentity::of(copied_tuning)),
                )
                .unwrap();
        }
    }

    #[test]
    fn in_document_tuning_copy_remaps_explicit_selection_and_preserves_symbolic_default() {
        for default in [false, true] {
            let (candidate, assets) = authored(default, None);
            let mut registry = registry();
            let mut owner = open(&mut registry, 4, candidate, assets);
            let source = owner.snapshot();
            let data = source.document().data();
            let id = data.instruments[0].id;
            let plan = owner
                .plan_copy_identities(source.clone(), selected(data, true))
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            assert!(matches!(
                bindings.bind_default_to_copied_tuning(id),
                Err(CopyModelError::InDocumentPolicy(_))
            ));
            let tunings = plan.copy_tunings(&bindings).unwrap();
            let copy = plan.copy_instrument(id, &bindings).unwrap();
            let expected = if default {
                TuningSelection::ProjectDefault {}
            } else {
                TuningSelection::Definition {
                    tuning: mapped(&plan, data.default_tuning),
                }
            };
            assert_eq!(copy.instrument().performance.tuning, expected);
            let new_id = copy.instrument().id;
            let (instance, layouts) = copy.into_parts();
            let mut candidate = source.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.tunings = tunings.into_definitions();
            candidate.instruments.push(instance);
            candidate.editor.layouts.extend(layouts);
            plan.check_destination(&owner).unwrap();
            let prepared = owner
                .prepare(
                    source.revision().expected(),
                    candidate,
                    source.assets().clone(),
                )
                .unwrap();
            let publication = owner.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            assert_eq!(
                publication.snapshot().document().data().default_tuning,
                data.default_tuning
            );
            assert_eq!(
                publication
                    .snapshot()
                    .document()
                    .data()
                    .instruments
                    .iter()
                    .find(|instance| instance.id == new_id)
                    .unwrap()
                    .performance
                    .tuning,
                expected
            );
            assert_eq!(
                serde_json::to_string(&publication.snapshot().document().data().tunings[0])
                    .unwrap(),
                serde_json::to_string(&data.tunings[0]).unwrap()
            );
        }
    }

    #[test]
    fn copied_default_and_destination_policies_reject_duplicates_in_both_orders() {
        let (candidate, assets) = authored(true, None);
        let mut sources = registry();
        let source_owner = open(&mut sources, 6, candidate, assets);
        let source = source_owner.snapshot();
        let data = source.document().data();
        let id = data.instruments[0].id;
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let destination = open(&mut destinations, 7, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_copy_identities(source.clone(), selected(data, true))
            .unwrap();
        let mut destination_first = plan.model_bindings().unwrap();
        external(&mut destination_first, data, before.document().data());
        destination_first
            .bind_default_tuning(id, DefaultTuningCopy::FollowDestinationDefault)
            .unwrap();
        assert!(matches!(
            destination_first.bind_default_to_copied_tuning(id),
            Err(CopyModelError::DuplicateDefaultTuning(_))
        ));
        assert_eq!(
            plan.copy_instrument(id, &destination_first)
                .unwrap()
                .instrument()
                .performance
                .tuning,
            TuningSelection::ProjectDefault {}
        );
        let mut copied_first = plan.model_bindings().unwrap();
        external(&mut copied_first, data, before.document().data());
        copied_first.bind_default_to_copied_tuning(id).unwrap();
        assert!(matches!(
            copied_first.bind_default_tuning(
                id,
                DefaultTuningCopy::Definition(before.document().data().default_tuning)
            ),
            Err(CopyModelError::DuplicateDefaultTuning(_))
        ));
        assert_eq!(
            plan.copy_instrument(id, &copied_first)
                .unwrap()
                .instrument()
                .performance
                .tuning,
            TuningSelection::Definition {
                tuning: mapped(&plan, data.default_tuning)
            }
        );
        let unselected = destination
            .plan_copy_identities(source.clone(), selected(data, false))
            .unwrap();
        let mut bindings = unselected.model_bindings().unwrap();
        external(&mut bindings, data, before.document().data());
        bindings
            .bind_default_tuning(id, DefaultTuningCopy::FollowDestinationDefault)
            .unwrap();
        assert!(
            matches!(bindings.bind_default_to_copied_tuning(id),Err(CopyModelError::Plan(CopyIdentityError::External(found))) if found==EntityIdentity::of(data.default_tuning))
        );
        assert_eq!(
            unselected
                .copy_instrument(id, &bindings)
                .unwrap()
                .instrument()
                .performance
                .tuning,
            TuningSelection::ProjectDefault {}
        );
        let (candidate, assets) = authored(false, None);
        let definition_owner = open(&mut sources, 8, candidate, assets);
        let definition = definition_owner.snapshot();
        let plan = destination
            .plan_copy_identities(
                definition.clone(),
                selected(definition.document().data(), true),
            )
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        external(
            &mut bindings,
            definition.document().data(),
            before.document().data(),
        );
        assert!(matches!(
            bindings.bind_default_to_copied_tuning(id),
            Err(CopyModelError::NotProjectDefault(_))
        ));
        assert_eq!(
            plan.copy_instrument(id, &bindings)
                .unwrap()
                .instrument()
                .performance
                .tuning,
            TuningSelection::Definition {
                tuning: mapped(&plan, definition.document().data().default_tuning)
            }
        );
        assert!(destination.is_current(&before));
    }

    #[test]
    fn mapping_only_selection_refuses_and_empty_and_foreign_contexts_are_explicit() {
        let (candidate, assets) = authored(true, None);
        let mut sources = registry();
        let source_owner = open(&mut sources, 10, candidate, assets);
        let source = source_owner.snapshot();
        let mapping = source.document().data().tunings[0].mapping().id();
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let destination = open(&mut destinations, 11, candidate, assets);
        let before = destination.snapshot();
        let partial = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(mapping)])
            .unwrap();
        assert!(
            matches!(partial.copy_tunings(&partial.model_bindings().unwrap()),Err(CopyModelError::TuningCoverage(found)) if found==EntityIdentity::of(mapped(&partial,mapping)))
        );
        let empty = destination
            .plan_copy_identities(source.clone(), [])
            .unwrap();
        assert_eq!(
            empty
                .copy_tunings(&empty.model_bindings().unwrap())
                .unwrap()
                .definitions(),
            before.document().data().tunings
        );
        assert_eq!(
            empty.candidate_allocation(),
            &before.document().data().allocation
        );
        let other = destination.plan_copy_identities(source, []).unwrap();
        assert!(matches!(
            empty.copy_tunings(&other.model_bindings().unwrap()),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        assert!(destination.is_current(&before));
    }
}

mod copy_timeline_conformance {
    use super::*;
    use synth_project_v2::{
        authoring::{
            copy::{CopiedTimeline, CopyIdentityPlan, CopyModelError, CopyReferenceError},
            revision::{
                DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
            },
        },
        note_grid::{NoteGrid, NoteGridOutput},
        timeline::*,
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn destination_allocation() -> AllocationState {
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut batch = authority.begin();
        for _ in 0..256 {
            let _padding: NoteId = mint(&mut batch);
        }
        batch.candidate_snapshot(&authority).unwrap()
    }
    fn rich() -> (ProjectCandidate, CanonicalAssets) {
        rich_with_allocation(AllocationState::new(ProjectNamespace::from_bytes([7; 16])))
    }
    fn rich_with_allocation(allocation: AllocationState) -> (ProjectCandidate, CanonicalAssets) {
        let (mut candidate, assets) = timeline_fixture_with_allocation(allocation);
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let graph = NoteGrid {
            id: mint(&mut batch),
            name: "Shared note data".into(),
            description: "Reference, not pattern-owned".into(),
            color: Some(color()),
            nodes: vec![],
            edges: vec![],
            output: NoteGridOutput::Source,
        };
        candidate.patterns[0].note_graph = Some(graph.id);
        candidate.patterns[0].notes[0].note_graph = Some(graph.id);
        let note = &mut candidate.patterns[0].notes[0];
        note.glide = Some(NoteGlide {
            from: GlideFrom::Pitch(MidiNote::C4),
            time: NoteTime::try_from(synth_core_v2::Milliseconds::new(30.0).unwrap()).unwrap(),
            interpolation: GlideInterpolation::Stepped,
        });
        note.expression = Some(NoteExpression {
            vibrato: Some(Vibrato {
                depth: PitchOffset::try_from(Semitones::new(0.25).unwrap()).unwrap(),
                rate: ModulationRate::try_from(Hertz::new(5.0).unwrap()).unwrap(),
                delay: NoteTime::try_from(synth_core_v2::Milliseconds::new(20.0).unwrap()).unwrap(),
                shape: VibratoShape::Triangle,
            }),
            accent: Some(gain(1.25)),
            gate: Some(unit(0.0)),
            ghost: true,
            probability: Some(unit(0.4)),
        });
        note.ornament = Some(Ornament {
            count: OrnamentHitCount::new(3),
            spacing: TickSpan::new(0),
            spacing_curve: OrnamentSpacing::Accelerate,
            dynamics: OrnamentDynamics::Decrescendo,
            placement: OrnamentPlacement::LeadIn,
            pitch_offset: PitchOffset::try_from(Semitones::new(-2.0).unwrap()).unwrap(),
            grace_gate: unit(0.3),
        });
        candidate.note_graphs.push(graph);
        candidate.automation_clips[0].lanes.push(ClipLane {
            id: mint(&mut batch),
            target: RelativeTarget::ThisTrackPitch,
            points: vec![ClipPoint {
                at: ClipTick::new(0),
                value: unit(0.75),
                curve: AutomationCurve::SCurve,
            }],
        });
        let Track::Instrument(track) = &mut candidate.tracks[0] else {
            panic!()
        };
        track.automation.push(TrackAutomationLane {
            id: mint(&mut batch),
            target: TrackLaneTarget::Absolute(AbsoluteTarget {
                owner: TargetOwner::Node(candidate.instruments[0].patch.graph.nodes[0].id),
                parameter: key("frequency").into(),
            }),
            points: points(),
        });
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn roots(data: &ProjectCandidate) -> Vec<EntityIdentity> {
        data.patterns
            .iter()
            .map(|p| EntityIdentity::of(p.id))
            .chain(
                data.automation_clips
                    .iter()
                    .map(|c| EntityIdentity::of(c.id)),
            )
            .chain(data.tracks.iter().map(|t| EntityIdentity::of(t.id())))
            .chain(data.placements.iter().map(|p| EntityIdentity::of(p.id())))
            .chain(data.automation.iter().map(|l| EntityIdentity::of(l.id)))
            .collect()
    }
    fn attach(candidate: &mut ProjectCandidate, copy: CopiedTimeline, plan: &CopyIdentityPlan) {
        let CopiedTimeline {
            patterns,
            automation_clips,
            tracks,
            placements,
            automation,
        } = copy;
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.patterns = patterns;
        candidate.automation_clips = automation_clips;
        candidate.tracks = tracks;
        candidate.placements = placements;
        candidate.automation = automation;
    }
    fn mapped_owner(plan: &CopyIdentityPlan, owner: &TargetOwner, bus: BusId) -> TargetOwner {
        match owner {
            TargetOwner::Track(id) => TargetOwner::Track(mapped(plan, *id)),
            TargetOwner::Channel(id) => TargetOwner::Channel(mapped(plan, *id)),
            TargetOwner::Instance(id) => TargetOwner::Instance(mapped(plan, *id)),
            TargetOwner::Patch(id) => TargetOwner::Patch(mapped(plan, *id)),
            TargetOwner::Bus(_) => TargetOwner::Bus(bus),
            TargetOwner::Node(id) => TargetOwner::Node(mapped(plan, *id)),
        }
    }
    #[test]
    fn timeline_and_independent_instrument_publish_with_owned_and_explicit_external_targets() {
        for in_document in [true, false] {
            let (candidate, assets) = rich();
            let mut registry = registry();
            let mut source_owner = open(&mut registry, 1, candidate, assets);
            let source = source_owner.snapshot();
            let data = source.document().data();
            let encoded = serde_json::to_vec(source.document()).unwrap();
            let mut other = if in_document {
                None
            } else {
                let (candidate, assets) = rich_with_allocation(destination_allocation());
                Some(open(&mut registry, 2, candidate, assets))
            };
            let destination = other.as_mut().unwrap_or(&mut source_owner);
            let before = destination.snapshot();
            let mut selected = roots(data);
            selected.push(EntityIdentity::of(data.instruments[0].id));
            selected.extend(data.editor.layouts.iter().map(|l| EntityIdentity::of(l.id)));
            let plan = destination
                .plan_copy_identities(source.clone(), selected)
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            let bus = before.document().data().returns[0].id;
            let note_graph = before.document().data().note_graphs[0].id;
            if !in_document {
                assert_ne!(data.returns[0].id, bus);
                assert_ne!(data.note_graphs[0].id, note_graph);
                assert_ne!(data.default_tuning, before.document().data().default_tuning);
                assert_ne!(
                    data.sampling.maps()[0].id(),
                    before.document().data().sampling.maps()[0].id()
                );
                bindings
                    .bind(data.default_tuning, before.document().data().default_tuning)
                    .unwrap();
                bindings.bind(data.returns[0].id, bus).unwrap();
                bindings.bind(data.note_graphs[0].id, note_graph).unwrap();
                bindings
                    .bind(
                        data.sampling.maps()[0].id(),
                        before.document().data().sampling.maps()[0].id(),
                    )
                    .unwrap();
            }
            let copy = plan.copy_timeline(&bindings).unwrap();
            let instance = plan
                .copy_instrument(data.instruments[0].id, &bindings)
                .unwrap();
            let mut candidate = before.document().candidate();
            attach(&mut candidate, copy, &plan);
            let (instance, layouts) = instance.into_parts();
            candidate.instruments.push(instance);
            candidate.editor.layouts.extend(layouts);
            plan.check_destination(destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let current = publication.snapshot().document();
            assert_eq!(current.data().instruments.len(), 2);
            assert_eq!(current.data().note_graphs.len(), 1);
            assert_eq!(current.data().tracks.len(), 6);
            assert_eq!(current.data().placements.len(), 6);
            assert_eq!(
                &current.data().tracks[..3],
                &before.document().data().tracks
            );
            assert_eq!(
                &current.data().placements[..3],
                &before.document().data().placements
            );
            let old = &data.patterns[0];
            let new = current
                .data()
                .patterns
                .iter()
                .find(|p| p.id == mapped(&plan, old.id))
                .unwrap();
            assert_eq!(
                new.note_order,
                old.note_order
                    .iter()
                    .map(|id| mapped(&plan, *id))
                    .collect::<Vec<_>>()
            );
            assert_eq!(new.name, old.name);
            assert_eq!(new.description, old.description);
            assert_eq!(new.length, old.length);
            assert_eq!(new.note_graph, Some(note_graph));
            for old in &old.notes {
                let new = new
                    .notes
                    .iter()
                    .find(|n| n.id == mapped(&plan, old.id))
                    .unwrap();
                let mut expected = old.clone();
                expected.id = new.id;
                expected.note_graph = old.note_graph.map(|_| note_graph);
                assert_eq!(new, &expected);
                assert!(new.start.as_u64() > data.patterns[0].length.as_u64());
            }
            assert_ne!(new.note_order[0], new.notes[0].id);
            assert_eq!(new.node_slots.len(), old.node_slots.len());
            for (a, b) in old.node_slots.iter().zip(&new.node_slots) {
                assert_eq!(b.id, mapped(&plan, a.id));
                assert_eq!(b.name, a.name);
            }
            assert_eq!(new.automation.len(), old.automation.len());
            for (a, b) in old.automation.iter().zip(&new.automation) {
                assert_eq!(b.id, mapped(&plan, a.id));
                assert_eq!(b.points, a.points);
                let RelativeTarget::Node { slot, parameter } = &a.target else {
                    panic!()
                };
                assert_eq!(
                    b.target,
                    RelativeTarget::Node {
                        slot: mapped(&plan, *slot),
                        parameter: parameter.clone()
                    }
                );
            }
            for (old, new) in data.tracks.iter().zip(&current.data().tracks[3..]) {
                assert_eq!(new.id(), mapped(&plan, old.id()));
                match (old, new) {
                    (Track::Instrument(a), Track::Instrument(b)) => {
                        assert_eq!(b.instrument, Some(mapped(&plan, data.instruments[0].id)));
                        assert_eq!(b.metadata, a.metadata);
                        assert_eq!(b.mix, a.mix);
                        let mut expected = a.sends.clone();
                        for send in &mut expected {
                            send.target = bus;
                        }
                        assert_eq!(b.sends, expected);
                        for (a, b) in a.automation.iter().zip(&b.automation) {
                            assert_eq!(b.id, mapped(&plan, a.id));
                            assert_eq!(b.points, a.points);
                            let TrackLaneTarget::Absolute(target) = &b.target else {
                                panic!()
                            };
                            let TrackLaneTarget::Absolute(original) = &a.target else {
                                panic!()
                            };
                            assert_eq!(target.owner, mapped_owner(&plan, &original.owner, bus));
                            assert_eq!(target.parameter, original.parameter);
                        }
                    }
                    (Track::Automation(a), Track::Automation(b)) => {
                        assert_eq!(b.enabled, a.enabled);
                        assert_eq!(b.metadata, a.metadata);
                        assert_eq!(
                            b.target,
                            Some(mapped_owner(&plan, a.target.as_ref().unwrap(), bus))
                        );
                        assert_eq!(b.automation[0].target, a.automation[0].target);
                        assert_eq!(b.automation[0].points, a.automation[0].points);
                    }
                    _ => panic!("track kind changed"),
                }
            }
            let a = &current.data().tracks[3];
            let b = &current.data().tracks[4];
            let (Track::Instrument(a), Track::Instrument(b)) = (a, b) else {
                panic!()
            };
            assert_eq!(a.instrument, b.instrument);
            assert_ne!(a.mix, b.mix);
            assert_ne!(a.sends, b.sends);
            for (old, new) in data
                .automation
                .iter()
                .zip(&current.data().automation[data.automation.len()..])
            {
                assert_eq!(new.id, mapped(&plan, old.id));
                assert_eq!(new.points, old.points);
                assert_eq!(
                    new.target.owner,
                    mapped_owner(&plan, &old.target.owner, bus)
                );
                assert_eq!(new.target.parameter, old.target.parameter);
            }
            for (old, new) in data.placements.iter().zip(&current.data().placements[3..]) {
                assert_eq!(new.id(), mapped(&plan, old.id()));
                assert_eq!(new.track(), mapped(&plan, old.track()));
                for (a, b) in old.bindings().iter().zip(new.bindings()) {
                    assert_eq!(b.slot, mapped(&plan, a.slot));
                    assert_eq!(b.node, a.node.map(|id| mapped(&plan, id)));
                }
                match (old, new) {
                    (Placement::Pattern(a), Placement::Pattern(b)) => {
                        assert_eq!(b.pattern, mapped(&plan, a.pattern));
                        assert_eq!(b.start, a.start);
                        assert_eq!(b.length_override, a.length_override);
                        assert_eq!(b.loop_mode, a.loop_mode);
                        assert_eq!(b.transpose, a.transpose);
                        assert_eq!(b.gain, a.gain);
                    }
                    (Placement::Automation(a), Placement::Automation(b)) => {
                        assert_eq!(b.clip, mapped(&plan, a.clip));
                        assert_eq!(b.start, a.start);
                        assert_eq!(b.length_override, a.length_override);
                        assert_eq!(b.loop_mode, a.loop_mode);
                    }
                    _ => panic!("placement kind changed"),
                }
            }
            let clip = current
                .data()
                .automation_clips
                .iter()
                .find(|c| c.id == mapped(&plan, data.automation_clips[0].id))
                .unwrap();
            let original = &data.automation_clips[0];
            assert_eq!(clip.name, original.name);
            assert_eq!(clip.description, original.description);
            assert_eq!(clip.length, original.length);
            assert_eq!(clip.lanes.len(), original.lanes.len());
            assert_eq!(clip.node_slots.len(), original.node_slots.len());
            for (a, b) in original.node_slots.iter().zip(&clip.node_slots) {
                assert_eq!(b.id, mapped(&plan, a.id));
                assert_eq!(b.name, a.name);
            }
            for (a, b) in original.lanes.iter().zip(&clip.lanes) {
                assert_eq!(b.id, mapped(&plan, a.id));
                assert_eq!(b.points, a.points);
                let expected = match &a.target {
                    RelativeTarget::Node { slot, parameter } => RelativeTarget::Node {
                        slot: mapped(&plan, *slot),
                        parameter: parameter.clone(),
                    },
                    other => other.clone(),
                };
                assert_eq!(b.target, expected);
            }
            assert!(
                matches!(current.resolve_clip_target(mapped(&plan,data.placements[0].id()),mapped(&plan,data.patterns[0].automation[0].id)).unwrap(), ClipTargetResolution::Resolved(ResolvedClipTarget::Node{node,..}) if node==mapped(&plan,data.placements[0].bindings()[0].node.unwrap()))
            );
            let census = current.identity_table().unwrap();
            for (_, id) in plan.mappings() {
                let closure = census.owned_closure([id]).unwrap();
                assert!(closure.entities().any(|found| found == id));
            }
            assert_eq!(serde_json::to_vec(source.document()).unwrap(), encoded);
        }
    }
    #[test]
    fn empty_foreign_and_orphan_selections_are_explicit_and_do_not_publish() {
        let (candidate, assets) = rich();
        let mut registry = registry();
        let mut owner = open(&mut registry, 3, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        for id in [
            EntityIdentity::of(data.patterns[0].notes[0].id),
            EntityIdentity::of(data.patterns[0].node_slots[0].id),
            EntityIdentity::of(data.patterns[0].automation[0].id),
        ] {
            let plan = owner.plan_copy_identities(source.clone(), [id]).unwrap();
            assert!(
                matches!(plan.copy_timeline(&plan.model_bindings().unwrap()),Err(CopyModelError::TimelineCoverage(found)) if plan.mappings().any(|(_,target)|target==found))
            );
        }
        let empty = owner.plan_copy_identities(source.clone(), []).unwrap();
        let foreign = owner.plan_copy_identities(source.clone(), []).unwrap();
        assert!(matches!(
            empty.copy_timeline(&foreign.model_bindings().unwrap()),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        let mut candidate = source.document().candidate();
        attach(
            &mut candidate,
            empty
                .copy_timeline(&empty.model_bindings().unwrap())
                .unwrap(),
            &empty,
        );
        assert_eq!(candidate, source.document().candidate());
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
    }
    #[test]
    fn placement_only_import_requires_all_bindings_and_rejects_wrong_slot_owner_atomically() {
        let (candidate, assets) = timeline_fixture();
        let mut registry = registry();
        let source_owner = open(&mut registry, 4, candidate, assets);
        let source = source_owner.snapshot();
        let data = source.document().data();
        let (candidate, assets) = timeline_fixture_with_allocation(destination_allocation());
        let mut destination = open(&mut registry, 5, candidate, assets);
        let before = destination.snapshot();
        let target = before.document().data();
        assert_ne!(data.patterns[0].id, target.patterns[0].id);
        assert_ne!(data.tracks[0].id(), target.tracks[0].id());
        assert_ne!(
            data.placements[0].bindings()[0].slot,
            target.placements[0].bindings()[0].slot
        );
        assert_ne!(
            data.placements[0].bindings()[0].node,
            target.placements[0].bindings()[0].node
        );
        let id = data.placements[0].id();
        let plan = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(id)])
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        assert!(
            matches!(plan.copy_timeline(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(data.patterns[0].id))
        );
        bindings
            .bind(data.patterns[0].id, target.patterns[0].id)
            .unwrap();
        assert!(
            matches!(plan.copy_timeline(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(data.tracks[0].id()))
        );
        bindings
            .bind(data.tracks[0].id(), target.tracks[0].id())
            .unwrap();
        assert!(
            matches!(plan.copy_timeline(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(data.patterns[0].node_slots[0].id))
        );
        bindings
            .bind(
                data.patterns[0].node_slots[0].id,
                target.automation_clips[0].node_slots[0].id,
            )
            .unwrap();
        assert!(
            matches!(plan.copy_timeline(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==EntityIdentity::of(data.placements[0].bindings()[0].node.unwrap()))
        );
        bindings
            .bind(
                data.placements[0].bindings()[0].node.unwrap(),
                target.placements[0].bindings()[0].node.unwrap(),
            )
            .unwrap();
        let mut candidate = before.document().candidate();
        attach(
            &mut candidate,
            plan.copy_timeline(&bindings).unwrap(),
            &plan,
        );
        plan.check_destination(&destination).unwrap();
        let error = destination
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap_err();
        let synth_project_v2::authoring::revision::RevisionError::Document(error) = error else {
            panic!("expected whole-root document validation to reject the slot owner")
        };
        assert!(matches!(
            *error,
            DocumentError::Reference {
                field: "placement.node_slot",
                error: IdentityTableError::OwnerMismatch { .. }
            }
        ));
        assert!(destination.is_current(&before));
        let mut bindings = plan.model_bindings().unwrap();
        bindings
            .bind(data.patterns[0].id, target.patterns[0].id)
            .unwrap();
        bindings
            .bind(data.tracks[0].id(), target.tracks[0].id())
            .unwrap();
        bindings
            .bind(
                data.patterns[0].node_slots[0].id,
                target.patterns[0].node_slots[0].id,
            )
            .unwrap();
        bindings
            .bind(
                data.placements[0].bindings()[0].node.unwrap(),
                target.placements[0].bindings()[0].node.unwrap(),
            )
            .unwrap();
        let mut candidate = before.document().candidate();
        attach(
            &mut candidate,
            plan.copy_timeline(&bindings).unwrap(),
            &plan,
        );
        plan.check_destination(&destination).unwrap();
        let prepared = destination
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let new = publication
            .snapshot()
            .document()
            .data()
            .placements
            .last()
            .unwrap();
        assert_eq!(new.id(), mapped(&plan, id));
        assert_eq!(new.bindings(), target.placements[0].bindings());
        let Placement::Pattern(new) = new else {
            panic!()
        };
        assert_eq!(new.pattern, target.patterns[0].id);
        assert_eq!(new.track, target.tracks[0].id());
    }

    #[test]
    fn unbound_tracks_and_root_automation_copy_without_creating_audio_objects() {
        let (mut candidate, assets) = fixture();
        let Track::Instrument(track) = &mut candidate.tracks[0] else {
            panic!()
        };
        track.instrument = None;
        track.sends.clear();
        track.automation.clear();
        let Track::Automation(track) = &mut candidate.tracks[2] else {
            panic!()
        };
        track.target = None;
        track.enabled = false;
        let mut registry = registry();
        let mut owner = open(&mut registry, 6, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        let selected = [
            EntityIdentity::of(data.tracks[0].id()),
            EntityIdentity::of(data.tracks[2].id()),
            EntityIdentity::of(data.automation[0].id),
        ];
        let plan = owner
            .plan_copy_identities(source.clone(), selected)
            .unwrap();
        let mut candidate = source.document().candidate();
        attach(
            &mut candidate,
            plan.copy_timeline(&plan.model_bindings().unwrap()).unwrap(),
            &plan,
        );
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot().document().data();
        assert_eq!(current.instruments, data.instruments);
        assert_eq!(current.master, data.master);
        assert_eq!(current.returns, data.returns);
        let Track::Instrument(track) = &current.tracks[3] else {
            panic!()
        };
        assert_eq!(track.instrument, None);
        assert!(track.sends.is_empty());
        let Track::Automation(track) = &current.tracks[4] else {
            panic!()
        };
        assert_eq!(track.target, None);
        assert!(!track.enabled);
        assert_eq!(
            track.automation[0].id,
            mapped(
                &plan,
                match &data.tracks[2] {
                    Track::Automation(t) => t.automation[0].id,
                    _ => panic!(),
                }
            )
        );
        let lane = current.automation.last().unwrap();
        assert_eq!(lane.id, mapped(&plan, data.automation[0].id));
        assert_eq!(
            lane.target.owner,
            TargetOwner::Track(mapped(&plan, data.tracks[0].id()))
        );
        assert_eq!(lane.points, data.automation[0].points);
    }

    #[test]
    fn missing_optional_reference_bindings_refuse_instead_of_becoming_null() {
        for case in 0..5 {
            let (mut candidate, assets) = rich();
            if case == 2 {
                for note in &mut candidate.patterns[0].notes {
                    note.note_graph = None;
                }
            }
            if case == 3 {
                candidate.patterns[0].note_graph = None;
            }
            let mut registry = registry();
            let source_owner = open(&mut registry, 7, candidate, assets);
            let source = source_owner.snapshot();
            let data = source.document().data();
            let (candidate, assets) = rich_with_allocation(destination_allocation());
            let destination = open(&mut registry, 8, candidate, assets);
            let before = destination.snapshot();
            let target = before.document().data();
            let (selected, missing) = match case {
                0 => (
                    EntityIdentity::of(data.tracks[0].id()),
                    EntityIdentity::of(data.instruments[0].id),
                ),
                1 => {
                    let Track::Automation(track) = &data.tracks[2] else {
                        panic!()
                    };
                    let Some(TargetOwner::Node(node)) = track.target else {
                        panic!()
                    };
                    (EntityIdentity::of(track.id), EntityIdentity::of(node))
                }
                2 | 3 => (
                    EntityIdentity::of(data.patterns[0].id),
                    EntityIdentity::of(data.note_graphs[0].id),
                ),
                4 => (
                    EntityIdentity::of(data.placements[0].id()),
                    EntityIdentity::of(data.placements[0].bindings()[0].node.unwrap()),
                ),
                _ => panic!(),
            };
            let plan = destination
                .plan_copy_identities(source.clone(), [selected])
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            if case == 4 {
                bindings
                    .bind(data.patterns[0].id, target.patterns[0].id)
                    .unwrap();
                bindings
                    .bind(data.tracks[0].id(), target.tracks[0].id())
                    .unwrap();
                bindings
                    .bind(
                        data.patterns[0].node_slots[0].id,
                        target.patterns[0].node_slots[0].id,
                    )
                    .unwrap();
            }
            assert!(
                matches!(plan.copy_timeline(&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(found))) if found==missing),
                "optional reference case {case} must not disappear"
            );
            assert!(destination.is_current(&before));
            assert!(source_owner.is_current(&source));
        }
    }
}

mod copy_note_grid_conformance {
    use super::*;
    use synth_project_v2::{
        authoring::{
            copy::{CopyIdentityPlan, CopyModelError, CopyReferenceError},
            revision::{
                DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
            },
        },
        note_grid::{NoteGrid, NoteGridOutput},
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn rich() -> (ProjectCandidate, CanonicalAssets) {
        let (mut candidate, assets) = note_grid_fixture();
        let synth_project_v2::note_grid::NoteGridConfig::Chord {
            intervals,
            selection,
            ..
        } = &mut candidate.note_graphs[0].nodes[1].config
        else {
            panic!()
        };
        intervals.extend(
            [127, -128, 42, -99, 7].map(synth_project_v2::note_grid::ChromaticInterval::new),
        );
        *selection = synth_project_v2::note_grid::ChordSelection::Prefix(
            synth_project_v2::note_grid::ChordPrefixCount::new(2),
        );

        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let graph = &candidate.note_graphs[0];
        let layout = candidate
            .editor
            .layouts
            .iter_mut()
            .find(|l| l.scope.graph() == Some(graph.id))
            .unwrap();
        layout.groups.push(ModuleGroup {
            id: mint(&mut batch),
            name: "Processor group".into(),
            color: Some(color()),
            position: position(-15.0),
            collapsed: true,
            members: vec![graph.nodes[1].id, graph.nodes[0].id],
            inputs: vec![ExposedPort {
                label: "Notes".into(),
                node: graph.nodes[0].id,
                port: port("notes"),
            }],
            outputs: vec![ExposedPort {
                label: "Transformed".into(),
                node: graph.nodes[1].id,
                port: port("out"),
            }],
        });
        layout.viewport = Some(Viewport {
            origin: position(22.0),
            zoom: ViewZoom::try_from(0.75).unwrap(),
        });
        candidate.note_graphs.push(NoteGrid {
            id: mint(&mut batch),
            name: "Empty source".into(),
            description: "Source terminal".into(),
            color: None,
            nodes: vec![],
            edges: vec![],
            output: NoteGridOutput::Source,
        });
        candidate.editor.layouts.push(GraphLayout {
            version: synth_project_v2::editor::EditorLayoutVersion,
            id: mint(&mut batch),
            scope: synth_project_v2::editor::EditorLayoutScope::Graph {
                graph: candidate.note_graphs[1].id,
            },
            nodes: vec![],
            groups: vec![],
            viewport: None,
        });
        // Deliberately differ from canonical graph order.
        candidate.editor.layouts.reverse();
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn selected(data: &ProjectCandidate) -> Vec<EntityIdentity> {
        data.note_graphs
            .iter()
            .map(|g| EntityIdentity::of(g.id))
            .chain(
                data.editor
                    .layouts
                    .iter()
                    .filter(|l| {
                        data.note_graphs
                            .iter()
                            .any(|g| Some(g.id) == l.scope.graph())
                    })
                    .map(|l| EntityIdentity::of(l.id)),
            )
            .chain([EntityIdentity::of(data.patterns[0].id)])
            .collect()
    }
    #[test]
    fn saved_graphs_layouts_and_pattern_references_publish_from_one_map() {
        for in_document in [true, false] {
            let (candidate, assets) = rich();
            let mut registry = registry();
            let mut source_owner = open(&mut registry, 1, candidate, assets);
            let source = source_owner.snapshot();
            let data = source.document().data();
            let original = serde_json::to_vec(source.document()).unwrap();
            let mut other = if in_document {
                None
            } else {
                let authority = AllocationAuthority::open(AllocationState::new(
                    ProjectNamespace::from_bytes([9; 16]),
                ));
                let mut batch = authority.begin();
                for _ in 0..256 {
                    let _padding: NoteId = mint(&mut batch);
                }
                let (candidate, assets) =
                    fixture_with_allocation(batch.candidate_snapshot(&authority).unwrap());
                Some(open(&mut registry, 2, candidate, assets))
            };
            let destination = other.as_mut().unwrap_or(&mut source_owner);
            let before = destination.snapshot();
            let plan = destination
                .plan_copy_identities(source.clone(), selected(data))
                .unwrap();
            let bindings = plan.model_bindings().unwrap();
            let copied = plan.copy_note_grids(&bindings).unwrap();
            let timeline = plan.copy_timeline(&bindings).unwrap();
            let mut candidate = before.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.note_graphs = copied.graphs;
            candidate.editor.layouts.extend(copied.layouts);
            candidate.patterns = timeline.patterns;
            plan.check_destination(destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let current = publication.snapshot().document();
            assert_eq!(
                current.data().note_graphs.len(),
                before.document().data().note_graphs.len() + 2
            );
            assert_eq!(
                current.data().patterns.len(),
                before.document().data().patterns.len() + 1
            );
            assert_eq!(
                current.data().instruments,
                before.document().data().instruments
            );
            assert_eq!(
                current.data().editor.note_lanes,
                before.document().data().editor.note_lanes
            );
            assert_eq!(
                &current.data().editor.layouts[..before.document().data().editor.layouts.len()],
                &before.document().data().editor.layouts
            );
            let appended =
                &current.data().editor.layouts[before.document().data().editor.layouts.len()..];
            assert_eq!(
                appended.iter().map(|l| l.id).collect::<Vec<_>>(),
                data.editor
                    .layouts
                    .iter()
                    .filter(|l| data
                        .note_graphs
                        .iter()
                        .any(|g| Some(g.id) == l.scope.graph()))
                    .map(|l| mapped(&plan, l.id))
                    .collect::<Vec<_>>()
            );
            for old in &before.document().data().patterns {
                assert_eq!(
                    current
                        .data()
                        .patterns
                        .iter()
                        .find(|p| p.id == old.id)
                        .unwrap(),
                    old
                );
            }
            for old in data.editor.layouts.iter().filter(|l| {
                data.note_graphs
                    .iter()
                    .any(|g| Some(g.id) == l.scope.graph())
            }) {
                let copied = current
                    .data()
                    .editor
                    .layouts
                    .iter()
                    .find(|l| l.id == mapped(&plan, old.id))
                    .unwrap();
                assert_ne!(copied.id, old.id);
                assert_eq!(
                    copied.scope.graph(),
                    Some(mapped(&plan, old.scope.graph().unwrap()))
                );
            }
            for old in &before.document().data().note_graphs {
                assert_eq!(
                    current
                        .data()
                        .note_graphs
                        .iter()
                        .find(|g| g.id == old.id)
                        .unwrap(),
                    old
                );
            }
            for old in &data.note_graphs {
                let graph = current
                    .data()
                    .note_graphs
                    .iter()
                    .find(|g| g.id == mapped(&plan, old.id))
                    .unwrap();
                assert_ne!(graph.id, old.id);
                assert_eq!(graph.name, old.name);
                assert_eq!(graph.description, old.description);
                assert_eq!(graph.color, old.color);
                assert_eq!(graph.nodes.len(), old.nodes.len());
                assert_eq!(graph.edges.len(), old.edges.len());
                for old in &old.nodes {
                    let node = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == mapped(&plan, old.id))
                        .unwrap();
                    assert_ne!(node.id, old.id);
                    assert_eq!(node.description, old.description);
                    assert_eq!(
                        serde_json::to_vec(&node.config).unwrap(),
                        serde_json::to_vec(&old.config).unwrap()
                    );
                    current
                        .identity_table()
                        .unwrap()
                        .require_owner(node.id, EntityOwner::Entity(EntityIdentity::of(graph.id)))
                        .unwrap();
                }
                for old in &old.edges {
                    let edge = graph
                        .edges
                        .iter()
                        .find(|e| e.id == mapped(&plan, old.id))
                        .unwrap();
                    assert_ne!(edge.id, old.id);
                    assert_eq!(edge.from, mapped(&plan, old.from));
                    assert_eq!(edge.to, mapped(&plan, old.to));
                    assert_eq!(edge.signal, old.signal);
                    assert_eq!(edge.input, old.input);
                }
                let terminal = match old.output {
                    NoteGridOutput::Source => NoteGridOutput::Source,
                    NoteGridOutput::Node(id) => NoteGridOutput::Node(mapped(&plan, id)),
                };
                assert_eq!(graph.output, terminal);
            }
            let original_layout = data
                .editor
                .layouts
                .iter()
                .find(|l| l.scope.graph() == Some(data.note_graphs[0].id))
                .unwrap();
            let layout = current
                .data()
                .editor
                .layouts
                .iter()
                .find(|l| l.id == mapped(&plan, original_layout.id))
                .unwrap();
            assert_eq!(
                layout.scope.graph(),
                Some(mapped(&plan, original_layout.scope.graph().unwrap()))
            );
            assert_eq!(layout.viewport, original_layout.viewport);
            assert_eq!(layout.nodes.len(), original_layout.nodes.len());
            for (a, b) in original_layout.nodes.iter().zip(&layout.nodes) {
                assert_eq!(b.node, mapped(&plan, a.node));
                assert_eq!(b.position, a.position);
            }
            let a = &original_layout.groups[0];
            let b = &layout.groups[0];
            assert_eq!(b.id, mapped(&plan, a.id));
            assert_ne!(b.id, a.id);
            assert_eq!(b.name, a.name);
            assert_eq!(b.color, a.color);
            assert_eq!(b.position, a.position);
            assert_eq!(b.collapsed, a.collapsed);
            assert_eq!(
                b.members,
                a.members
                    .iter()
                    .map(|id| mapped(&plan, *id))
                    .collect::<Vec<_>>()
            );
            for (original, copied) in [(&a.inputs, &b.inputs), (&a.outputs, &b.outputs)] {
                assert_eq!(copied.len(), original.len());
                for (a, b) in original.iter().zip(copied) {
                    assert_eq!(b.node, mapped(&plan, a.node));
                    assert_eq!(b.label, a.label);
                    assert_eq!(b.port, a.port);
                }
            }
            let pattern = current
                .data()
                .patterns
                .iter()
                .find(|p| p.id == mapped(&plan, data.patterns[0].id))
                .unwrap();
            assert_eq!(
                pattern.note_graph,
                Some(mapped(&plan, data.note_graphs[0].id))
            );
            for note in &data.patterns[0].notes {
                assert_eq!(
                    pattern
                        .notes
                        .iter()
                        .find(|n| n.id == mapped(&plan, note.id))
                        .unwrap()
                        .note_graph,
                    note.note_graph.map(|id| mapped(&plan, id))
                );
            }
            let census = current.identity_table().unwrap();
            for (_, id) in plan.mappings() {
                assert!(
                    census
                        .owned_closure([id])
                        .unwrap()
                        .entities()
                        .any(|found| found == id)
                );
            }
            assert_eq!(serde_json::to_vec(source.document()).unwrap(), original);
        }
    }
    #[test]
    fn missing_layout_or_orphan_graph_children_refuse_without_changing_destination() {
        let (candidate, assets) = rich();
        let mut registry = registry();
        let owner = open(&mut registry, 3, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        let graph = &data.note_graphs[0];
        let plan = owner
            .plan_copy_identities(source.clone(), [EntityIdentity::of(graph.id)])
            .unwrap();
        assert!(
            matches!(plan.copy_note_grids(&plan.model_bindings().unwrap()),Err(CopyModelError::LayoutNotSelected(id)) if id==data.editor.layouts.iter().find(|l|l.scope.graph()==Some(graph.id)).unwrap().id)
        );
        let layout = data
            .editor
            .layouts
            .iter()
            .find(|l| l.scope.graph() == Some(graph.id))
            .unwrap();
        for id in [
            EntityIdentity::of(graph.nodes[0].id),
            EntityIdentity::of(graph.edges[0].id),
            EntityIdentity::of(layout.id),
            EntityIdentity::of(layout.groups[0].id),
        ] {
            let plan = owner.plan_copy_identities(source.clone(), [id]).unwrap();
            assert!(
                matches!(plan.copy_note_grids(&plan.model_bindings().unwrap()),Err(CopyModelError::NoteGridCoverage(found)) if plan.mappings().any(|(_,target)|target==found))
            );
        }
        assert!(owner.is_current(&source));
    }
    #[test]
    fn empty_and_foreign_note_grid_copy_contexts_are_explicit() {
        let (candidate, assets) = rich();
        let mut registry = registry();
        let mut owner = open(&mut registry, 4, candidate, assets);
        let source = owner.snapshot();
        let plan = owner.plan_copy_identities(source.clone(), []).unwrap();
        let other = owner.plan_copy_identities(source.clone(), []).unwrap();
        assert!(matches!(
            plan.copy_note_grids(&other.model_bindings().unwrap()),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        let copy = plan
            .copy_note_grids(&plan.model_bindings().unwrap())
            .unwrap();
        assert_eq!(copy.graphs, source.document().data().note_graphs);
        assert!(copy.layouts.is_empty());
        assert_eq!(
            plan.candidate_allocation(),
            &source.document().data().allocation
        );
        let mut candidate = source.document().candidate();
        candidate.note_graphs = copy.graphs;
        candidate.editor.layouts.extend(copy.layouts);
        candidate.allocation = plan.candidate_allocation().clone();
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
    }
}

mod copy_bus_conformance {
    use super::*;
    use synth_project_v2::{
        authoring::{
            copy::{
                CopiedBus, CopyIdentityError, CopyIdentityPlan, CopyModelError, CopyReferenceError,
            },
            revision::{
                DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, RevisionError,
                SnapshotEffect,
            },
        },
        scripts::{ScriptDefinition, ScriptDomain, ScriptParameterHistory},
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn destination_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut batch = authority.begin();
        for _ in 0..512 {
            let _padding: NoteId = mint(&mut batch);
        }
        fixture_with_allocation(batch.candidate_snapshot(&authority).unwrap())
    }
    fn rich() -> (ProjectCandidate, CanonicalAssets) {
        let (candidate, assets) = fixture();
        enrich(candidate, assets)
    }
    pub(super) fn enrich(
        mut candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> (ProjectCandidate, CanonicalAssets) {
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        for _ in 0..2 {
            let effects = graph(&mut batch);
            let effect_order = effects.nodes.iter().map(|n| n.id).collect();
            candidate.returns.push(ReturnBus {
                id: mint(&mut batch),
                metadata: metadata(),
                mix: TrackPerformanceMix {
                    volume: unit(0.6),
                    pan: Pan::try_from(-0.25).unwrap(),
                    mute: true,
                },
                effects,
                effect_order,
                sends: vec![],
            });
        }
        candidate.returns[0].sends = vec![
            ReturnSend {
                target: candidate.returns[1].id,
                level: unit(0.3),
                enabled: false,
            },
            ReturnSend {
                target: candidate.returns[2].id,
                level: unit(0.8),
                enabled: true,
            },
        ];
        let script = GraphNode {
            id: mint(&mut batch),
            description: "Editable uncompiled bus Script".into(),
            definition: NodeDefinition::Script(ScriptDefinition::new(
                ScriptDomain::AudioStereo,
                "invalid saved Script, reserved names stay"
                    .to_owned()
                    .into(),
                mint(&mut batch),
                synth_project_v2::script_parameters::ScriptParameterState::new(
                    ScriptParameterHistory::empty()
                        .reserve([key("removed"), key("retained")])
                        .unwrap(),
                    vec![
                        script_parameter_values_conformance::row(0, -0.0),
                        script_parameter_values_conformance::row(1, -42.5),
                    ],
                )
                .unwrap(),
                synth_project_v2::script_bindings::ScriptBindingTable::empty(),
            )),
        };
        let bus = &mut candidate.returns[0];
        let first = bus.effects.nodes[0].id;
        bus.effect_order = vec![script.id, first];
        bus.effects.edges.push(GraphEdge {
            id: mint(&mut batch),
            from: GraphEndpoint {
                node: first,
                port: port("out"),
            },
            to: GraphEndpoint {
                node: script.id,
                port: port("in1"),
            },
        });
        bus.effects.output = Some(GraphEndpoint {
            node: script.id,
            port: port("out"),
        });
        bus.effects.nodes.push(script);
        let node = amplifier(&mut batch);
        candidate.master.effect_order.insert(0, node.id);
        candidate.master.effects.nodes.push(node);
        for graph in [&candidate.returns[0].effects, &candidate.master.effects] {
            candidate.editor.layouts.push(GraphLayout {
                version: synth_project_v2::editor::EditorLayoutVersion,
                id: mint(&mut batch),
                scope: synth_project_v2::editor::EditorLayoutScope::Graph { graph: graph.id },
                nodes: graph
                    .nodes
                    .iter()
                    .map(|n| NodeLayout {
                        node: n.id,
                        position: position(9.0),
                    })
                    .collect(),
                groups: vec![],
                viewport: Some(Viewport {
                    origin: position(18.0),
                    zoom: ViewZoom::try_from(1.5).unwrap(),
                }),
            });
        }
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn selection(data: &ProjectCandidate, bus: BusId) -> Vec<EntityIdentity> {
        let graph = if data.master.id == bus {
            data.master.effects.id
        } else {
            data.returns
                .iter()
                .find(|b| b.id == bus)
                .unwrap()
                .effects
                .id
        };
        std::iter::once(EntityIdentity::of(bus))
            .chain(
                data.editor
                    .layouts
                    .iter()
                    .filter(|l| l.scope.graph() == Some(graph))
                    .map(|l| EntityIdentity::of(l.id)),
            )
            .collect()
    }
    fn graph_preserved(
        plan: &CopyIdentityPlan,
        old: &GraphDefinition,
        new: &GraphDefinition,
        old_order: &[NodeId],
        new_order: &[NodeId],
    ) {
        assert_eq!(new.id, mapped(plan, old.id));
        assert_ne!(new.id, old.id);
        assert_eq!(
            new_order,
            old_order
                .iter()
                .map(|id| mapped(plan, *id))
                .collect::<Vec<_>>()
        );
        assert_eq!(new.nodes.len(), old.nodes.len());
        assert_eq!(new.edges.len(), old.edges.len());
        for old in &old.nodes {
            let node = new
                .nodes
                .iter()
                .find(|n| n.id == mapped(plan, old.id))
                .unwrap();
            assert_ne!(node.id, old.id);
            assert_eq!(node.description, old.description);
            match (&old.definition, &node.definition) {
                (NodeDefinition::Script(a), NodeDefinition::Script(b)) => {
                    assert_eq!(b.state(), mapped(plan, a.state()));
                    assert_ne!(b.state(), a.state());
                    assert_eq!(b.domain(), a.domain());
                    assert_eq!(b.source(), a.source());
                    assert_eq!(b.parameter_state(), a.parameter_state());
                }
                (a, b) => assert_eq!(a, b),
            }
        }
        for old in &old.edges {
            let edge = new
                .edges
                .iter()
                .find(|e| e.id == mapped(plan, old.id))
                .unwrap();
            assert_ne!(edge.id, old.id);
            assert_eq!(edge.from.node, mapped(plan, old.from.node));
            assert_eq!(edge.to.node, mapped(plan, old.to.node));
            assert_eq!(edge.from.port, old.from.port);
            assert_eq!(edge.to.port, old.to.port);
        }
        assert_eq!(
            new.output.as_ref().map(|p| (p.node, &p.port)),
            old.output.as_ref().map(|p| (mapped(plan, p.node), &p.port))
        );
    }
    fn layouts_preserved(
        plan: &CopyIdentityPlan,
        data: &ProjectCandidate,
        layouts: &[GraphLayout],
        graph: GraphId,
    ) {
        let source = data
            .editor
            .layouts
            .iter()
            .filter(|l| l.scope.graph() == Some(graph))
            .collect::<Vec<_>>();
        assert_eq!(source.len(), layouts.len());
        for (old, new) in source.into_iter().zip(layouts) {
            assert_eq!(new.id, mapped(plan, old.id));
            assert_ne!(new.id, old.id);
            assert_eq!(
                new.scope.graph(),
                Some(mapped(plan, old.scope.graph().unwrap()))
            );
            assert_eq!(new.viewport, old.viewport);
            assert_eq!(new.nodes.len(), old.nodes.len());
            for (a, b) in old.nodes.iter().zip(&new.nodes) {
                assert_eq!(b.node, mapped(plan, a.node));
                assert_eq!(b.position, a.position);
            }
        }
    }
    #[test]
    fn returns_and_track_send_publish_with_copied_and_explicit_external_bus_targets() {
        for in_document in [true, false] {
            let (candidate, assets) = rich();
            let mut registry = registry();
            let mut source_owner = open(&mut registry, 1, candidate, assets);
            let source = source_owner.snapshot();
            let data = source.document().data();
            let encoded = serde_json::to_vec(source.document()).unwrap();
            let mut other = if in_document {
                None
            } else {
                let (candidate, assets) = destination_fixture();
                Some(open(&mut registry, 2, candidate, assets))
            };
            let destination = other.as_mut().unwrap_or(&mut source_owner);
            let before = destination.snapshot();
            let mut roots = selection(data, data.returns[0].id);
            roots.extend(selection(data, data.returns[1].id));
            roots.push(EntityIdentity::of(data.tracks[0].id()));
            let plan = destination
                .plan_copy_identities(source.clone(), roots)
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            let external = if in_document {
                data.returns[2].id
            } else {
                let bus = before.document().data().returns[0].id;
                assert_ne!(bus, data.returns[2].id);
                bindings.bind(data.returns[2].id, bus).unwrap();
                bindings
                    .bind(
                        data.instruments[0].id,
                        before.document().data().instruments[0].id,
                    )
                    .unwrap();
                bus
            };
            let mut candidate = before.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            let timeline = plan.copy_timeline(&bindings).unwrap();
            candidate.tracks = timeline.tracks;
            for original in &data.returns[..2] {
                let CopiedBus::Return { bus, layouts } =
                    plan.copy_bus(original.id, &bindings).unwrap()
                else {
                    panic!()
                };
                assert_eq!(bus.id, mapped(&plan, original.id));
                assert_ne!(bus.id, original.id);
                assert_eq!(bus.metadata, original.metadata);
                assert_eq!(bus.mix, original.mix);
                graph_preserved(
                    &plan,
                    &original.effects,
                    &bus.effects,
                    &original.effect_order,
                    &bus.effect_order,
                );
                layouts_preserved(&plan, data, &layouts, original.effects.id);
                candidate.returns.push(bus);
                candidate.editor.layouts.extend(layouts);
            }
            plan.check_destination(destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            let current = publication.snapshot().document();
            let added = &current.data().returns[before.document().data().returns.len()..];
            assert_eq!(added.len(), 2);
            assert_eq!(
                added[0].sends,
                vec![
                    ReturnSend {
                        target: mapped(&plan, data.returns[1].id),
                        level: data.returns[0].sends[0].level,
                        enabled: data.returns[0].sends[0].enabled
                    },
                    ReturnSend {
                        target: external,
                        level: data.returns[0].sends[1].level,
                        enabled: data.returns[0].sends[1].enabled
                    }
                ]
            );
            assert!(added[1].sends.is_empty());
            assert_eq!(
                &current.data().returns[..before.document().data().returns.len()],
                &before.document().data().returns
            );
            assert_eq!(current.data().master, before.document().data().master);
            let Track::Instrument(track) = current.data().tracks.last().unwrap() else {
                panic!()
            };
            let Track::Instrument(old) = &data.tracks[0] else {
                panic!()
            };
            assert_eq!(track.id, mapped(&plan, old.id));
            assert_eq!(
                track.instrument,
                Some(before.document().data().instruments[0].id)
            );
            assert_eq!(track.mix, old.mix);
            let mut sends = old.sends.clone();
            sends[0].target = mapped(&plan, data.returns[0].id);
            assert_eq!(track.sends, sends);
            for old in &data.returns[..2] {
                let new = current
                    .data()
                    .returns
                    .iter()
                    .find(|b| b.id == mapped(&plan, old.id))
                    .unwrap();
                graph_preserved(
                    &plan,
                    &old.effects,
                    &new.effects,
                    &old.effect_order,
                    &new.effect_order,
                );
            }
            let census = current.identity_table().unwrap();
            for (_, id) in plan.mappings() {
                assert!(
                    census
                        .owned_closure([id])
                        .unwrap()
                        .entities()
                        .any(|found| found == id)
                );
            }
            assert_eq!(serde_json::to_vec(source.document()).unwrap(), encoded);
        }
    }
    #[test]
    fn master_replacement_is_explicit_and_preserves_graph_order_and_values() {
        let (candidate, assets) = rich();
        let mut registry = registry();
        let mut owner = open(&mut registry, 3, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        let plan = owner
            .plan_copy_identities(source.clone(), selection(data, data.master.id))
            .unwrap();
        let CopiedBus::Master { bus, layouts } = plan
            .copy_bus(data.master.id, &plan.model_bindings().unwrap())
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(bus.id, mapped(&plan, data.master.id));
        assert_eq!(bus.volume, data.master.volume);
        graph_preserved(
            &plan,
            &data.master.effects,
            &bus.effects,
            &data.master.effect_order,
            &bus.effect_order,
        );
        layouts_preserved(&plan, data, &layouts, data.master.effects.id);
        let mut candidate = source.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.master = bus;
        // Explicitly remove old-role layout intent before deleting its graph.
        candidate
            .editor
            .layouts
            .retain(|l| l.scope.graph() != Some(data.master.effects.id));
        candidate.editor.layouts.extend(layouts);
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot().document();
        assert_eq!(current.data().master.id, mapped(&plan, data.master.id));
        assert_eq!(current.data().returns, data.returns);
        assert_eq!(current.data().tracks, data.tracks);
        assert_eq!(current.data().instruments, data.instruments);
    }
    #[test]
    fn send_binding_failures_and_invalid_roles_refuse_without_publication() {
        let (candidate, assets) = rich();
        let mut registry = registry();
        let source_owner = open(&mut registry, 4, candidate, assets);
        let source = source_owner.snapshot();
        let data = source.document().data();
        let (candidate, assets) = destination_fixture();
        let destination = open(&mut registry, 5, candidate, assets);
        let before = destination.snapshot();
        let target = before.document().data();
        let plan = destination
            .plan_copy_identities(source.clone(), selection(data, data.returns[0].id))
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        assert!(
            matches!(plan.copy_bus(data.returns[0].id,&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(id)))if id==EntityIdentity::of(data.returns[1].id))
        );
        bindings
            .bind(data.returns[1].id, target.returns[0].id)
            .unwrap();
        assert!(
            matches!(plan.copy_bus(data.returns[0].id,&bindings),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(id)))if id==EntityIdentity::of(data.returns[2].id))
        );
        let missing_layout = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(data.returns[0].id)])
            .unwrap();
        assert!(matches!(
            missing_layout.copy_bus(
                data.returns[0].id,
                &missing_layout.model_bindings().unwrap()
            ),
            Err(CopyModelError::LayoutNotSelected(_))
        ));
        let empty = destination
            .plan_copy_identities(source.clone(), [])
            .unwrap();
        assert!(matches!(
            empty.copy_bus(data.returns[0].id, &empty.model_bindings().unwrap()),
            Err(CopyModelError::Plan(CopyIdentityError::External(_)))
        ));
        assert!(matches!(
            plan.copy_bus(data.returns[0].id, &empty.model_bindings().unwrap()),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        for duplicate in [false, true] {
            let mut bindings = plan.model_bindings().unwrap();
            bindings
                .bind(
                    data.returns[1].id,
                    if duplicate {
                        target.returns[0].id
                    } else {
                        target.master.id
                    },
                )
                .unwrap();
            bindings
                .bind(data.returns[2].id, target.returns[0].id)
                .unwrap();
            let CopiedBus::Return { bus, layouts } =
                plan.copy_bus(data.returns[0].id, &bindings).unwrap()
            else {
                panic!()
            };
            let mut candidate = before.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.returns.push(bus);
            candidate.editor.layouts.extend(layouts);
            plan.check_destination(&destination).unwrap();
            let RevisionError::Document(error) = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap_err()
            else {
                panic!()
            };
            if duplicate {
                assert!(
                    matches!(*error,DocumentError::DuplicateSend{target:bus,..}if bus==target.returns[0].id)
                );
            } else {
                assert!(matches!(*error,DocumentError::SendRole(bus)if bus==target.master.id));
            }
            assert!(destination.is_current(&before));
        }
    }
    #[test]
    fn replacing_master_does_not_retarget_existing_incoming_references() {
        let (mut candidate, assets) = rich();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let old_master = candidate.master.id;
        candidate.automation.push(ProjectAutomationLane {
            id: mint(&mut batch),
            target: AbsoluteTarget {
                owner: TargetOwner::Bus(old_master),
                parameter: key("volume").into(),
            },
            points: points(),
        });
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let mut registry = registry();
        let owner = open(&mut registry, 6, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        let plan = owner
            .plan_copy_identities(source.clone(), selection(data, old_master))
            .unwrap();
        let CopiedBus::Master { bus, layouts } = plan
            .copy_bus(old_master, &plan.model_bindings().unwrap())
            .unwrap()
        else {
            panic!()
        };
        let mut candidate = source.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.master = bus;
        candidate
            .editor
            .layouts
            .retain(|l| l.scope.graph() != Some(data.master.effects.id));
        candidate.editor.layouts.extend(layouts);
        plan.check_destination(&owner).unwrap();
        let RevisionError::Document(error) = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap_err()
        else {
            panic!()
        };
        assert!(
            matches!(*error,DocumentError::Reference{field:"target.bus",error:IdentityTableError::Missing(id)}if id==EntityIdentity::of(old_master))
        );
        assert!(owner.is_current(&source));
    }
}

mod copy_editor_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{CopyIdentityPlan, CopyModelError, CopyReferenceError, EditorProjectIntentCopy},
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn destination_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut batch = authority.begin();
        for _ in 0..512 {
            let _padding: NoteId = mint(&mut batch);
        }
        fixture_with_allocation(batch.candidate_snapshot(&authority).unwrap())
    }
    fn source_fixture() -> (ProjectCandidate, CanonicalAssets, NoteId) {
        let (mut candidate, assets) = note_grid_fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let mut note = candidate.patterns[0].notes[0].clone();
        note.id = mint(&mut batch);
        note.note_graph = None;
        let unassigned = note.id;
        candidate.patterns[0].note_order.push(note.id);
        candidate.patterns[0].notes.push(note);
        candidate.editor.row_grid = EditorRowGrid {
            rows: 32.try_into().unwrap(),
            ticks_per_row: 120.try_into().unwrap(),
        };
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets, unassigned)
    }
    #[test]
    fn aggregate_composes_instrument_note_grid_pattern_and_editor_intent_once() {
        for imported in [false, true] {
            for policy in [
                EditorProjectIntentCopy::KeepDestination,
                EditorProjectIntentCopy::CopySource,
            ] {
                let (candidate, assets, unassigned) = source_fixture();
                let mut registry = registry();
                let mut source_owner = open(&mut registry, 1, candidate, assets);
                let source = source_owner.snapshot();
                let data = source.document().data();
                let mut other = if imported {
                    let (candidate, assets) = destination_fixture();
                    Some(open(&mut registry, 2, candidate, assets))
                } else {
                    None
                };
                let destination = other.as_mut().unwrap_or(&mut source_owner);
                let before = destination.snapshot();
                let roots = [
                    EntityIdentity::of(data.instruments[0].id),
                    EntityIdentity::of(data.patterns[0].id),
                    EntityIdentity::of(data.note_graphs[0].id),
                ]
                .into_iter()
                .chain(data.editor.layouts.iter().map(|l| EntityIdentity::of(l.id)));
                let plan = destination
                    .plan_copy_identities(source.clone(), roots)
                    .unwrap();
                let mut bindings = plan.model_bindings().unwrap();
                if imported {
                    bindings
                        .bind(data.default_tuning, before.document().data().default_tuning)
                        .unwrap();
                    bindings
                        .bind(data.returns[0].id, before.document().data().returns[0].id)
                        .unwrap();
                    bindings
                        .bind(
                            data.sampling.maps()[0].id(),
                            before.document().data().sampling.maps()[0].id(),
                        )
                        .unwrap();
                }
                let instrument = plan
                    .copy_instrument(data.instruments[0].id, &bindings)
                    .unwrap();
                let grids = plan.copy_note_grids(&bindings).unwrap();
                let timeline = plan.copy_timeline(&bindings).unwrap();
                let editor = plan.copy_editor(&bindings, policy).unwrap();
                let expected_layouts = instrument
                    .layouts()
                    .iter()
                    .chain(&grids.layouts)
                    .cloned()
                    .collect::<Vec<_>>();
                let (instrument, _associated_layout_delta) = instrument.into_parts();
                // The aggregate alone owns this shared section; do not append either delta.
                let mut candidate = before.document().candidate();
                candidate.allocation = plan.candidate_allocation().clone();
                candidate.instruments.push(instrument);
                candidate.note_graphs = grids.graphs;
                candidate.patterns = timeline.patterns;
                candidate.editor = editor;
                plan.check_destination(destination).unwrap();
                let prepared = destination
                    .prepare(
                        before.revision().expected(),
                        candidate,
                        before.assets().clone(),
                    )
                    .unwrap();
                let publication = destination.commit(prepared).unwrap();
                assert_eq!(publication.effect(), SnapshotEffect::Published);
                let current = publication.snapshot().document();
                let editor = &current.data().editor;
                assert_eq!(
                    editor.layouts.len(),
                    before.document().data().editor.layouts.len() + data.editor.layouts.len()
                );
                assert_eq!(
                    &editor.layouts[..before.document().data().editor.layouts.len()],
                    &before.document().data().editor.layouts
                );
                assert_eq!(
                    editor.layouts[before.document().data().editor.layouts.len()..]
                        .iter()
                        .map(|l| l.id)
                        .collect::<Vec<_>>(),
                    data.editor
                        .layouts
                        .iter()
                        .map(|l| mapped(&plan, l.id))
                        .collect::<Vec<_>>()
                );
                for expected in &expected_layouts {
                    assert_eq!(
                        editor.layouts.iter().find(|l| l.id == expected.id).unwrap(),
                        expected
                    );
                }
                match policy {
                    EditorProjectIntentCopy::KeepDestination => {
                        assert_eq!(
                            editor.focused_instrument,
                            before.document().data().editor.focused_instrument
                        );
                        assert_eq!(editor.row_grid, before.document().data().editor.row_grid);
                    }
                    EditorProjectIntentCopy::CopySource => {
                        assert_eq!(
                            editor.focused_instrument,
                            Some(mapped(&plan, data.instruments[0].id))
                        );
                        assert_eq!(editor.row_grid, data.editor.row_grid);
                    }
                }
                assert_eq!(
                    editor.note_lanes.len(),
                    before.document().data().editor.note_lanes.len() + 2
                );
                for old in &before.document().data().editor.note_lanes {
                    assert!(editor.note_lanes.contains(old));
                }
                for old in &data.editor.note_lanes {
                    assert!(editor.note_lanes.contains(&NoteLaneIntent {
                        note: mapped(&plan, old.note),
                        lane: old.lane
                    }));
                }
                assert!(data.editor.note_lanes.iter().any(|i| i.lane.as_u8() == 0));
                assert!(data.editor.note_lanes.iter().any(|i| i.lane.as_u8() == 255));
                assert!(
                    editor
                        .note_lanes
                        .iter()
                        .all(|i| i.note != mapped(&plan, unassigned))
                );
                let census = current.identity_table().unwrap();
                for (_, id) in plan.mappings() {
                    assert!(
                        census
                            .owned_closure([id])
                            .unwrap()
                            .entities()
                            .any(|found| found == id)
                    );
                }
            }
        }
    }
    #[test]
    fn source_project_intent_requires_explicit_some_focus_binding_and_preserves_null() {
        for has_focus in [false, true] {
            let (mut candidate, assets) = fixture();
            candidate.editor.row_grid = EditorRowGrid {
                rows: 32.try_into().unwrap(),
                ticks_per_row: 120.try_into().unwrap(),
            };
            if !has_focus {
                candidate.editor.focused_instrument = None;
            }
            let mut registry = registry();
            let source_owner = open(&mut registry, 3, candidate, assets);
            let source = source_owner.snapshot();
            let data = source.document().data();
            let (candidate, assets) = destination_fixture();
            let mut destination = open(&mut registry, 4, candidate, assets);
            let before = destination.snapshot();
            let target = before.document().data();
            let plan = destination
                .plan_copy_identities(source.clone(), [EntityIdentity::of(data.patterns[0].id)])
                .unwrap();
            let mut bindings = plan.model_bindings().unwrap();
            let retained = plan
                .copy_editor(&bindings, EditorProjectIntentCopy::KeepDestination)
                .unwrap();
            assert_eq!(
                retained.focused_instrument,
                target.editor.focused_instrument
            );
            assert_eq!(retained.row_grid, target.editor.row_grid);
            if has_focus {
                assert!(
                    matches!(plan.copy_editor(&bindings,EditorProjectIntentCopy::CopySource),Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(id)))if id==EntityIdentity::of(data.instruments[0].id))
                );
                assert!(destination.is_current(&before));
                assert_ne!(data.instruments[0].id, target.instruments[0].id);
                bindings
                    .bind(data.instruments[0].id, target.instruments[0].id)
                    .unwrap();
            }
            let editor = plan
                .copy_editor(&bindings, EditorProjectIntentCopy::CopySource)
                .unwrap();
            assert_eq!(
                editor.focused_instrument,
                has_focus.then_some(target.instruments[0].id)
            );
            assert_eq!(editor.row_grid, data.editor.row_grid);
            assert_ne!(editor.row_grid, target.editor.row_grid);
            let timeline = plan.copy_timeline(&bindings).unwrap();
            let mut candidate = before.document().candidate();
            candidate.allocation = plan.candidate_allocation().clone();
            candidate.patterns = timeline.patterns;
            candidate.editor = editor;
            plan.check_destination(&destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            assert_eq!(
                publication
                    .snapshot()
                    .document()
                    .data()
                    .editor
                    .focused_instrument,
                has_focus.then_some(target.instruments[0].id)
            );
            assert!(source_owner.is_current(&source));
        }
    }
    #[test]
    fn layout_coverage_reattachment_and_context_refusals_are_explicit() {
        let (candidate, assets) = note_grid_fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 5, candidate, assets);
        let source = owner.snapshot();
        let data = source.document().data();
        let layout = &data.editor.layouts[0];
        let group = layout.groups[0].id;
        let orphan = owner
            .plan_copy_identities(source.clone(), [EntityIdentity::of(group)])
            .unwrap();
        assert!(
            matches!(orphan.copy_editor(&orphan.model_bindings().unwrap(),EditorProjectIntentCopy::KeepDestination),Err(CopyModelError::EditorCoverage(id))if id==EntityIdentity::of(mapped(&orphan,group)))
        );
        let reattach = owner
            .plan_copy_identities(source.clone(), [EntityIdentity::of(layout.id)])
            .unwrap();
        assert!(
            matches!(reattach.copy_editor(&reattach.model_bindings().unwrap(),EditorProjectIntentCopy::KeepDestination),Err(CopyModelError::EditorGraphNotSelected{layout:id,graph})if id==layout.id&&Some(graph)==layout.scope.graph())
        );
        let missing = owner
            .plan_copy_identities(
                source.clone(),
                [EntityIdentity::of(layout.scope.graph().unwrap())],
            )
            .unwrap();
        assert!(
            matches!(missing.copy_editor(&missing.model_bindings().unwrap(),EditorProjectIntentCopy::KeepDestination),Err(CopyModelError::LayoutNotSelected(id))if id==layout.id)
        );
        let empty = owner.plan_copy_identities(source.clone(), []).unwrap();
        let foreign = owner.plan_copy_identities(source.clone(), []).unwrap();
        assert!(matches!(
            empty.copy_editor(
                &foreign.model_bindings().unwrap(),
                EditorProjectIntentCopy::KeepDestination
            ),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        let editor = empty
            .copy_editor(
                &empty.model_bindings().unwrap(),
                EditorProjectIntentCopy::KeepDestination,
            )
            .unwrap();
        assert_eq!(editor, data.editor);
        let mut candidate = source.document().candidate();
        candidate.editor = editor;
        candidate.allocation = empty.candidate_allocation().clone();
        empty.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
    }
}

mod copy_transport_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{CopyIdentityPlan, CopyModelError, CopyReferenceError, TransportClockCopy},
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(16))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn source_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let (mut candidate, assets) = fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let first = candidate.transport.sections[0].clone();
        for (name, start) in [
            ("First authored tie", 0),
            ("Unselected tie", 0),
            ("Later section", 960),
        ] {
            let mut section = first.clone();
            section.id = mint(&mut batch);
            section.name = name.into();
            section.start = SongTick::new(start);
            section.length = SectionLength::try_from(960).unwrap();
            section.kind = SectionKind::Custom;
            candidate.transport.sections.push(section);
        }
        candidate.transport.sections[1].color = ProjectColor::new([255, 9, 24, 201]);
        candidate.transport.sections.swap(0, 1);
        candidate.transport.default_tempo = TempoBpm::try_from(66.5).unwrap();
        candidate.transport.tempo_changes = vec![
            TempoChange {
                at: SongTick::new(0),
                bpm: TempoBpm::try_from(99.25).unwrap(),
                shape: TempoShape::LinearPeriod,
            },
            TempoChange {
                at: SongTick::new(960),
                bpm: TempoBpm::try_from(189.75).unwrap(),
                shape: TempoShape::Step,
            },
        ];
        candidate.transport.default_meter = Meter {
            numerator: 3.try_into().unwrap(),
            denominator: 4.try_into().unwrap(),
        };
        candidate.transport.meter_changes = vec![MeterChange {
            at: SongTick::new(480),
            meter: Meter {
                numerator: 7.try_into().unwrap(),
                denominator: 8.try_into().unwrap(),
            },
        }];
        candidate.transport.loop_region = Some(TransportLoop {
            start: SongTick::new(120),
            end: SongTick::new(1700),
            enabled: false,
        });
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn destination_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut batch = authority.begin();
        for _ in 0..512 {
            let _padding: NoteId = mint(&mut batch);
        }
        let (mut candidate, assets) =
            fixture_with_allocation(batch.candidate_snapshot(&authority).unwrap());
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let mut section = candidate.transport.sections[0].clone();
        section.id = mint(&mut batch);
        section.name = "Destination tie".into();
        candidate.transport.sections.push(section);
        candidate.transport.loop_region = None;
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn clock_equal(actual: &Transport, expected: &Transport) {
        assert_eq!(
            actual.default_tempo.as_f64().to_bits(),
            expected.default_tempo.as_f64().to_bits()
        );
        assert_eq!(actual.tempo_changes, expected.tempo_changes);
        assert_eq!(actual.default_meter, expected.default_meter);
        assert_eq!(actual.meter_changes, expected.meter_changes);
        assert_eq!(actual.loop_region, expected.loop_region);
    }
    #[test]
    fn copied_sections_publish_with_stable_ties_and_explicit_clock_policy() {
        for imported in [false, true] {
            for policy in [
                TransportClockCopy::KeepDestination,
                TransportClockCopy::CopySource,
            ] {
                let (candidate, assets) = source_fixture();
                let mut registry = registry();
                let mut source_owner = open(&mut registry, 1, candidate, assets);
                let source = source_owner.snapshot();
                let data = source.document().data();
                let source_sections = &data.transport.sections;
                assert!(source_sections[0].id > source_sections[1].id);
                let mut other = if imported {
                    let (candidate, assets) = destination_fixture();
                    Some(open(&mut registry, 2, candidate, assets))
                } else {
                    None
                };
                let destination = other.as_mut().unwrap_or(&mut source_owner);
                let before = destination.snapshot();
                let target = &before.document().data().transport;
                if imported {
                    assert_ne!(source_sections[0].id, target.sections[0].id);
                    assert_ne!(
                        data.allocation.namespace(),
                        before.document().data().allocation.namespace()
                    );
                }
                let selected = [
                    source_sections[1].id,
                    source_sections[3].id,
                    source_sections[0].id,
                ];
                let plan = destination
                    .plan_copy_identities(source.clone(), selected.map(EntityIdentity::of))
                    .unwrap();
                let transport = plan
                    .copy_transport(&plan.model_bindings().unwrap(), policy)
                    .unwrap();
                let mut candidate = before.document().candidate();
                candidate.allocation = plan.candidate_allocation().clone();
                candidate.transport = transport;
                plan.check_destination(destination).unwrap();
                let prepared = destination
                    .prepare(
                        before.revision().expected(),
                        candidate,
                        before.assets().clone(),
                    )
                    .unwrap();
                let publication = destination.commit(prepared).unwrap();
                assert_eq!(publication.effect(), SnapshotEffect::Published);
                let current = publication.snapshot().document();
                let transport = &current.data().transport;
                assert_eq!(transport.sections.len(), target.sections.len() + 3);
                clock_equal(
                    transport,
                    match policy {
                        TransportClockCopy::KeepDestination => target,
                        TransportClockCopy::CopySource => &data.transport,
                    },
                );
                for old in &target.sections {
                    assert_eq!(
                        transport.sections.iter().find(|s| s.id == old.id).unwrap(),
                        old
                    );
                }
                for old in source_sections.iter().filter(|s| selected.contains(&s.id)) {
                    let new = transport
                        .sections
                        .iter()
                        .find(|s| s.id == mapped(&plan, old.id))
                        .unwrap();
                    assert_ne!(new.id, old.id);
                    assert_eq!(new.name, old.name);
                    assert_eq!(new.kind, old.kind);
                    assert_eq!(new.start, old.start);
                    assert_eq!(new.length, old.length);
                    assert_eq!(new.color, old.color);
                }
                for start in [0, 960] {
                    let expected = target
                        .sections
                        .iter()
                        .filter(|s| s.start.as_u64() == start)
                        .map(|s| s.id)
                        .chain(
                            source_sections
                                .iter()
                                .filter(|s| selected.contains(&s.id) && s.start.as_u64() == start)
                                .map(|s| mapped(&plan, s.id)),
                        )
                        .collect::<Vec<_>>();
                    assert_eq!(
                        transport
                            .sections
                            .iter()
                            .filter(|s| s.start.as_u64() == start)
                            .map(|s| s.id)
                            .collect::<Vec<_>>(),
                        expected
                    );
                }
                assert!(transport.sections.iter().all(|s| s.name != "Unselected tie"
                    || target.sections.iter().any(|old| old.id == s.id)));
                for id in selected {
                    current
                        .identity_table()
                        .unwrap()
                        .require(mapped(&plan, id))
                        .unwrap();
                }
                assert!(
                    current
                        .data()
                        .transport
                        .sections
                        .windows(2)
                        .all(|pair| pair[0].start <= pair[1].start)
                );
                if imported {
                    assert!(source_owner.is_current(&source));
                }
            }
        }
    }
    #[test]
    fn empty_keep_destination_is_unchanged_and_foreign_bindings_refuse() {
        let (candidate, assets) = source_fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 3, candidate, assets);
        let source = owner.snapshot();
        let plan = owner.plan_copy_identities(source.clone(), []).unwrap();
        let other = owner.plan_copy_identities(source.clone(), []).unwrap();
        assert!(matches!(
            plan.copy_transport(
                &other.model_bindings().unwrap(),
                TransportClockCopy::KeepDestination
            ),
            Err(CopyModelError::Reference(
                CopyReferenceError::ForeignBindings
            ))
        ));
        let transport = plan
            .copy_transport(
                &plan.model_bindings().unwrap(),
                TransportClockCopy::KeepDestination,
            )
            .unwrap();
        assert_eq!(transport, source.document().data().transport);
        assert_eq!(
            plan.candidate_allocation(),
            &source.document().data().allocation
        );
        let mut candidate = source.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.transport = transport;
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
        // CopySource is a value replacement, not a forced revision change.
        let mut candidate = source.document().candidate();
        candidate.transport = plan
            .copy_transport(
                &plan.model_bindings().unwrap(),
                TransportClockCopy::CopySource,
            )
            .unwrap();
        candidate.allocation = plan.candidate_allocation().clone();
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
    }
    #[test]
    fn empty_copy_source_is_an_explicit_clock_edit_preserving_destination_sections() {
        for absent_loop in [false, true] {
            let (mut candidate, assets) = source_fixture();
            if absent_loop {
                candidate.transport.loop_region = None;
            }
            let mut registry = registry();
            let source_owner = open(&mut registry, 4, candidate, assets);
            let source = source_owner.snapshot();
            let (mut candidate, assets) = destination_fixture();
            if absent_loop {
                candidate.transport.loop_region = Some(TransportLoop {
                    start: SongTick::new(0),
                    end: SongTick::new(960),
                    enabled: true,
                });
            }
            let mut destination = open(&mut registry, 5, candidate, assets);
            let before = destination.snapshot();
            let plan = destination
                .plan_copy_identities(source.clone(), [])
                .unwrap();
            let bindings = plan.model_bindings().unwrap();
            let retained = plan
                .copy_transport(&bindings, TransportClockCopy::KeepDestination)
                .unwrap();
            assert_eq!(retained, before.document().data().transport);
            let transport = plan
                .copy_transport(&bindings, TransportClockCopy::CopySource)
                .unwrap();
            clock_equal(&transport, &source.document().data().transport);
            assert_eq!(
                transport.sections,
                before.document().data().transport.sections
            );
            assert_ne!(transport, before.document().data().transport);
            assert_eq!(
                plan.candidate_allocation(),
                &before.document().data().allocation
            );
            let mut candidate = before.document().candidate();
            candidate.transport = transport;
            candidate.allocation = plan.candidate_allocation().clone();
            plan.check_destination(&destination).unwrap();
            let prepared = destination
                .prepare(
                    before.revision().expected(),
                    candidate,
                    before.assets().clone(),
                )
                .unwrap();
            let publication = destination.commit(prepared).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            clock_equal(
                &publication.snapshot().document().data().transport,
                &source.document().data().transport,
            );
            assert_eq!(
                publication.snapshot().document().data().transport.sections,
                before.document().data().transport.sections
            );
            assert!(source_owner.is_current(&source));
        }
    }
}

mod complete_copy_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{
            CopyAdmissionError, CopyByteCount, CopyChoiceCount, CopyEntityCount, CopyIdentityError,
            CopyIdentityPlan, CopyLimits, CopyModelBindings, CopyModelError, CopyPolicies,
            DefaultTuningCopy, EditorProjectIntentCopy, MasterBusCopy, RootProjectIntentCopy,
            TransportClockCopy,
        },
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(32))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    pub(super) fn limits() -> CopyLimits {
        CopyLimits {
            selected_entities: CopyEntityCount::new(10000),
            binding_choices: CopyChoiceCount::new(10000),
            captured_document_bytes: CopyByteCount::new(10_000_000),
            prepared_document_bytes: CopyByteCount::new(10_000_000),
            referenced_asset_bytes: CopyByteCount::new(10_000_000),
        }
    }
    fn policies() -> CopyPolicies {
        CopyPolicies {
            project: RootProjectIntentCopy::KeepDestination,
            master: MasterBusCopy::KeepDestination,
            clock: TransportClockCopy::KeepDestination,
            editor: EditorProjectIntentCopy::KeepDestination,
        }
    }
    fn destination_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut batch = authority.begin();
        for _ in 0..512 {
            let _padding: NoteId = mint(&mut batch);
        }
        fixture_with_allocation(batch.candidate_snapshot(&authority).unwrap())
    }
    pub(super) fn all_roots(data: &ProjectCandidate) -> Vec<EntityIdentity> {
        data.tunings
            .iter()
            .map(|t| EntityIdentity::of(t.id()))
            .chain(
                data.sampling
                    .samples()
                    .iter()
                    .map(|s| EntityIdentity::of(s.id())),
            )
            .chain(
                data.sampling
                    .maps()
                    .iter()
                    .map(|m| EntityIdentity::of(m.id())),
            )
            .chain(data.patterns.iter().map(|p| EntityIdentity::of(p.id)))
            .chain(data.note_graphs.iter().map(|g| EntityIdentity::of(g.id)))
            .chain(
                data.mod_grids
                    .iter()
                    .map(|g| EntityIdentity::of(g.data().id)),
            )
            .chain(
                data.automation_clips
                    .iter()
                    .map(|c| EntityIdentity::of(c.id)),
            )
            .chain(data.placements.iter().map(|p| EntityIdentity::of(p.id())))
            .chain(
                data.transport
                    .sections
                    .iter()
                    .map(|s| EntityIdentity::of(s.id)),
            )
            .chain(data.instruments.iter().map(|i| EntityIdentity::of(i.id)))
            .chain(data.tracks.iter().map(|t| EntityIdentity::of(t.id())))
            .chain([EntityIdentity::of(data.master.id)])
            .chain(data.returns.iter().map(|b| EntityIdentity::of(b.id)))
            .chain(data.automation.iter().map(|l| EntityIdentity::of(l.id)))
            .chain(data.editor.layouts.iter().map(|l| EntityIdentity::of(l.id)))
            .collect()
    }
    pub(super) fn all_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let (candidate, assets, _, _) = copy_sampling_conformance::rich(b"exact original source");
        let (candidate, assets) = copy_bus_conformance::enrich(candidate, assets);
        let (candidate, assets) = add_timeline_fixture(candidate, assets);
        add_note_grid_fixture(candidate, assets)
    }
    fn instance_roots(data: &ProjectCandidate) -> Vec<EntityIdentity> {
        let graphs = [
            data.instruments[0].patch.graph.id,
            data.instruments[0].channel.inserts.id,
        ];
        std::iter::once(EntityIdentity::of(data.instruments[0].id))
            .chain(
                data.editor
                    .layouts
                    .iter()
                    .filter(|l| l.scope.graph().is_some_and(|graph| graphs.contains(&graph)))
                    .map(|l| EntityIdentity::of(l.id)),
            )
            .collect()
    }
    fn partial_bindings<'a>(plan: &'a CopyIdentityPlan) -> CopyModelBindings<'a> {
        let source = plan.source().document().data();
        let destination = plan.destination().document().data();
        let mut bindings = plan.model_bindings().unwrap();
        bindings
            .bind(
                source.sampling.maps()[0].id(),
                destination.sampling.maps()[0].id(),
            )
            .unwrap();
        bindings
            .bind_default_tuning(
                source.instruments[0].id,
                DefaultTuningCopy::FollowDestinationDefault,
            )
            .unwrap();
        bindings.omit_sidechain(source.instruments[0].id).unwrap();
        bindings
    }
    #[test]
    fn complete_current_schema_import_publishes_all_sections_and_survives_source_teardown() {
        let (mut candidate, assets) = all_fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        candidate.instruments[0].performance.glide_override = None;
        candidate.metadata.name = "Imported root intent".into();
        candidate.editor.row_grid = EditorRowGrid {
            rows: 32.try_into().unwrap(),
            ticks_per_row: 120.try_into().unwrap(),
        };
        candidate.transport.default_tempo = TempoBpm::try_from(67.25).unwrap();
        candidate.transport.tempo_changes = vec![
            TempoChange {
                at: SongTick::new(0),
                bpm: TempoBpm::try_from(89.5).unwrap(),
                shape: TempoShape::Step,
            },
            TempoChange {
                at: SongTick::new(3840),
                bpm: TempoBpm::try_from(177.25).unwrap(),
                shape: TempoShape::LinearPeriod,
            },
        ];
        candidate.transport.default_meter = Meter {
            numerator: 3.try_into().unwrap(),
            denominator: 8.try_into().unwrap(),
        };
        candidate.transport.meter_changes = vec![MeterChange {
            at: SongTick::new(960),
            meter: Meter {
                numerator: 5.try_into().unwrap(),
                denominator: 4.try_into().unwrap(),
            },
        }];
        candidate.transport.loop_region = Some(TransportLoop {
            start: SongTick::new(240),
            end: SongTick::new(4000),
            enabled: false,
        });

        candidate.seed = None;
        candidate.default_glide = GlideTime::try_from(Seconds::new(0.45).unwrap()).unwrap();
        let mut registry = registry();
        let source_owner = open(&mut registry, 1, candidate, assets);
        let source = source_owner.snapshot();
        let data = source.document().data();
        let expected_assets = source
            .assets()
            .iter()
            .map(|a| (a.id(), a.encoding(), a.bytes().to_vec()))
            .collect::<Vec<_>>();
        let (candidate, assets) = destination_fixture();
        let (candidate, assets) = copy_bus_conformance::enrich(candidate, assets);
        let mut destination = open(&mut registry, 2, candidate, assets);
        let before = destination.snapshot();
        let old = before.document().data();
        assert_ne!(data.editor.row_grid, old.editor.row_grid);
        assert_ne!(data.transport.default_tempo, old.transport.default_tempo);
        assert_ne!(data.transport.tempo_changes, old.transport.tempo_changes);
        assert_ne!(data.transport.default_meter, old.transport.default_meter);
        assert_ne!(data.transport.meter_changes, old.transport.meter_changes);
        assert_ne!(data.transport.loop_region, old.transport.loop_region);

        let old_master = old.master.id;
        let old_master_graph = old.master.effects.id;
        let plan = destination
            .plan_copy_identities(source.clone(), all_roots(data))
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        bindings
            .bind_default_tuning(
                data.instruments[0].id,
                DefaultTuningCopy::FollowDestinationDefault,
            )
            .unwrap();
        let policies = CopyPolicies {
            project: RootProjectIntentCopy::CopySource,
            master: MasterBusCopy::ReplaceSelectedSource,
            clock: TransportClockCopy::CopySource,
            editor: EditorProjectIntentCopy::CopySource,
        };
        let prepared = destination
            .prepare_copy(&plan, &bindings, policies, limits())
            .unwrap();
        assert!(destination.is_current(&before));
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot().document();
        let new = current.data();
        assert_eq!(new.metadata, data.metadata);
        assert_eq!(new.editor.row_grid, data.editor.row_grid);
        assert_eq!(
            new.transport.default_tempo.as_f64().to_bits(),
            data.transport.default_tempo.as_f64().to_bits()
        );
        assert_eq!(new.transport.tempo_changes, data.transport.tempo_changes);
        assert_eq!(new.transport.default_meter, data.transport.default_meter);
        assert_eq!(new.transport.meter_changes, data.transport.meter_changes);
        assert_eq!(new.transport.loop_region, data.transport.loop_region);

        assert_eq!(new.seed, None);
        assert_eq!(new.default_glide, data.default_glide);
        assert_eq!(new.default_tuning, mapped(&plan, data.default_tuning));
        assert_eq!(new.master.id, mapped(&plan, data.master.id));
        assert_ne!(new.master.id, old_master);
        assert_eq!(
            new.instruments.len(),
            old.instruments.len() + data.instruments.len()
        );
        assert_eq!(new.returns.len(), old.returns.len() + data.returns.len());
        assert_eq!(new.tracks.len(), old.tracks.len() + data.tracks.len());
        assert_eq!(new.patterns.len(), old.patterns.len() + data.patterns.len());
        assert_eq!(new.note_graphs.len(), data.note_graphs.len());
        assert_eq!(new.automation_clips.len(), data.automation_clips.len());
        assert_eq!(new.placements.len(), data.placements.len());
        assert_eq!(
            new.automation.len(),
            old.automation.len() + data.automation.len()
        );
        assert_eq!(
            new.transport.sections.len(),
            old.transport.sections.len() + data.transport.sections.len()
        );
        assert_eq!(new.tunings.len(), old.tunings.len() + data.tunings.len());
        assert_eq!(
            new.sampling.samples().len(),
            old.sampling.samples().len() + data.sampling.samples().len()
        );
        assert_eq!(
            new.sampling.maps().len(),
            old.sampling.maps().len() + data.sampling.maps().len()
        );
        assert_eq!(&new.instruments[..old.instruments.len()], &old.instruments);
        assert_eq!(&new.returns[..old.returns.len()], &old.returns);
        assert_eq!(&new.tracks[..old.tracks.len()], &old.tracks);
        assert_eq!(&new.automation[..old.automation.len()], &old.automation);
        assert!(
            new.editor
                .layouts
                .iter()
                .all(|l| l.scope.graph() != Some(old_master_graph))
        );
        assert_eq!(
            new.editor.layouts.len(),
            old.editor.layouts.len() - 1 + data.editor.layouts.len()
        );
        assert_eq!(
            new.editor.focused_instrument,
            Some(mapped(&plan, data.instruments[0].id))
        );
        assert_eq!(
            new.editor.note_lanes.len(),
            old.editor.note_lanes.len() + data.editor.note_lanes.len()
        );
        let instrument = new
            .instruments
            .iter()
            .find(|i| i.id == mapped(&plan, data.instruments[0].id))
            .unwrap();
        assert_eq!(
            instrument.performance.tuning,
            TuningSelection::ProjectDefault {}
        );
        assert_eq!(
            instrument.performance.glide_override,
            data.instruments[0].performance.glide_override
        );
        let census = current.identity_table().unwrap();
        for (source_id, destination_id) in plan.mappings() {
            assert_ne!(source_id, destination_id);
            assert!(
                census
                    .owned_closure([destination_id])
                    .unwrap()
                    .entities()
                    .any(|id| id == destination_id)
            );
        }
        assert!(matches!(
            census.require(old_master),
            Err(IdentityTableError::Missing(_))
        ));
        assert!(source_owner.is_current(&source));
        drop(bindings);
        drop(plan);
        drop(source);
        drop(source_owner);
        for (id, encoding, bytes) in expected_assets {
            assert_eq!(
                publication
                    .snapshot()
                    .assets()
                    .get(id, encoding)
                    .unwrap()
                    .bytes(),
                bytes
            );
        }
    }
    #[test]
    fn binding_consumption_is_operation_local_and_reusable_after_refusal() {
        let (mut candidate, assets) = fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        let mut registry = registry();
        let source_owner = open(&mut registry, 3, candidate, assets);
        let source = source_owner.snapshot();
        let data = source.document().data();
        let (candidate, assets) = destination_fixture();
        let mut destination = open(&mut registry, 4, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_copy_identities(source.clone(), instance_roots(data))
            .unwrap();
        let mut bindings = partial_bindings(&plan);
        bindings
            .bind(data.default_tuning, before.document().data().default_tuning)
            .unwrap();
        let mut source_policy = policies();
        source_policy.project = RootProjectIntentCopy::CopySource;
        let mut too_small = limits();
        too_small.prepared_document_bytes = CopyByteCount::new(0);
        assert!(matches!(
            destination.prepare_copy(&plan, &bindings, source_policy, too_small),
            Err(CopyModelError::Admission(
                CopyAdmissionError::PreparedDocumentBytes { .. }
            ))
        ));
        assert!(destination.is_current(&before));
        assert!(
            matches!(destination.prepare_copy(&plan,&bindings,policies(),limits()),Err(CopyModelError::UnusedReferenceBinding(id))if id==EntityIdentity::of(data.default_tuning))
        );
        assert!(destination.is_current(&before));
        let prepared = destination
            .prepare_copy(&plan, &bindings, source_policy, limits())
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let new = publication
            .snapshot()
            .document()
            .data()
            .instruments
            .last()
            .unwrap();
        assert_eq!(new.performance.tuning, TuningSelection::ProjectDefault {});
        assert_eq!(new.performance.sidechain, None);
    }

    fn unchanged(
        owner: &DocumentRevisionOwner,
        before: &synth_project_v2::authoring::revision::ProjectSnapshot,
    ) {
        let current = owner.snapshot();
        assert_eq!(current.revision(), before.revision());
        assert!(owner.is_current(before));
        assert!(std::ptr::eq(current.document(), before.document()));
        assert!(std::ptr::eq(current.assets(), before.assets()));
        assert_eq!(
            current.document().data().allocation,
            before.document().data().allocation
        );
    }
    fn captured_bytes(plan: &CopyIdentityPlan) -> u64 {
        u64::try_from(
            serde_json::to_vec(plan.source().document()).unwrap().len()
                + serde_json::to_vec(plan.destination().document())
                    .unwrap()
                    .len(),
        )
        .unwrap()
    }
    fn referenced_bytes(plan: &CopyIdentityPlan, candidate: &ProjectDocument) -> u64 {
        let mut refs = std::collections::BTreeMap::new();
        for (id, encoding) in candidate.data().sampling.asset_references() {
            if let Some(previous) = refs.insert(id, encoding) {
                assert_eq!(previous, encoding);
            }
        }
        refs.into_iter()
            .map(|(id, encoding)| {
                let asset = match plan.source().assets().get(id, encoding) {
                    Ok(asset) => asset,
                    Err(synth_project_v2::assets::AssetError::Missing(_)) => {
                        plan.destination().assets().get(id, encoding).unwrap()
                    }
                    Err(error) => panic!("unexpected validated asset error: {error}"),
                };
                u64::try_from(asset.bytes().len()).unwrap()
            })
            .sum()
    }
    #[test]
    fn every_measured_limit_passes_exactly_and_refuses_one_over_without_publication() {
        let (mut candidate, assets) = fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        let mut registry = registry();
        let source_owner = open(&mut registry, 5, candidate, assets);
        let source = source_owner.snapshot();
        let (candidate, assets) = destination_fixture();
        let destination = open(&mut registry, 6, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_copy_identities(source.clone(), instance_roots(source.document().data()))
            .unwrap();
        let bindings = partial_bindings(&plan);
        let measured = destination
            .prepare_copy(&plan, &bindings, policies(), limits())
            .unwrap();
        let exact = CopyLimits {
            selected_entities: CopyEntityCount::new(plan.mappings().count()),
            binding_choices: CopyChoiceCount::new(3),
            captured_document_bytes: CopyByteCount::new(captured_bytes(&plan)),
            prepared_document_bytes: CopyByteCount::new(
                u64::try_from(serde_json::to_vec(measured.candidate()).unwrap().len()).unwrap(),
            ),
            referenced_asset_bytes: CopyByteCount::new(referenced_bytes(
                &plan,
                measured.candidate(),
            )),
        };
        drop(measured);
        let admitted = destination
            .prepare_copy(&plan, &bindings, policies(), exact)
            .unwrap();
        drop(admitted);
        unchanged(&destination, &before);
        for quantity in 0..5 {
            let mut limited = exact;
            match quantity {
                0 => {
                    limited.selected_entities =
                        CopyEntityCount::new(exact.selected_entities.as_usize() - 1)
                }
                1 => limited.binding_choices = CopyChoiceCount::new(2),
                2 => {
                    limited.captured_document_bytes =
                        CopyByteCount::new(exact.captured_document_bytes.as_u64() - 1)
                }
                3 => {
                    limited.prepared_document_bytes =
                        CopyByteCount::new(exact.prepared_document_bytes.as_u64() - 1)
                }
                4 => {
                    limited.referenced_asset_bytes =
                        CopyByteCount::new(exact.referenced_asset_bytes.as_u64() - 1)
                }
                _ => panic!(),
            };
            let CopyModelError::Admission(error) = destination
                .prepare_copy(&plan, &bindings, policies(), limited)
                .unwrap_err()
            else {
                panic!()
            };
            assert!(matches!(
                (quantity, error),
                (0, CopyAdmissionError::SelectedEntities { .. })
                    | (1, CopyAdmissionError::BindingChoices { .. })
                    | (2, CopyAdmissionError::CapturedDocumentBytes { .. })
                    | (3, CopyAdmissionError::PreparedDocumentBytes { .. })
                    | (4, CopyAdmissionError::ReferencedAssetBytes { .. })
            ));
            unchanged(&destination, &before);
        }
    }
    #[test]
    fn custody_and_required_bindings_do_not_infer_equal_namespace_or_raw_tokens() {
        let (candidate, assets) = fixture();
        let mut sources = registry();
        let source_owner = open(&mut sources, 7, candidate, assets);
        let source = source_owner.snapshot();
        let (candidate, assets) = fixture();
        let mut destinations = registry();
        let mut destination = open(&mut destinations, 7, candidate, assets);
        let before = destination.snapshot();
        assert_eq!(source.revision(), before.revision());
        assert_eq!(
            source.document().data().allocation,
            before.document().data().allocation
        );
        let plan = destination
            .plan_copy_identities(source.clone(), instance_roots(source.document().data()))
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        assert!(
            matches!(destination.prepare_copy(&plan,&bindings,policies(),limits()),Err(CopyModelError::Reference(synth_project_v2::authoring::copy::CopyReferenceError::MissingBinding(id)))if id==EntityIdentity::of(source.document().data().default_tuning))
        );
        unchanged(&destination, &before);
        let empty = destination
            .plan_copy_identities(source.clone(), [])
            .unwrap();
        let empty_bindings = empty.model_bindings().unwrap();
        assert!(matches!(
            source_owner.prepare_copy(&empty, &empty_bindings, policies(), limits()),
            Err(CopyModelError::Plan(
                CopyIdentityError::DestinationNotCurrent
            ))
        ));
        let current = destination.snapshot();
        let mut candidate = current.document().candidate();
        candidate.metadata.description = "Concurrent canary".into();
        let prepared = destination
            .prepare(
                current.revision().expected(),
                candidate,
                current.assets().clone(),
            )
            .unwrap();
        let canary = destination.commit(prepared).unwrap();
        assert!(matches!(
            destination.prepare_copy(&empty, &empty_bindings, policies(), limits()),
            Err(CopyModelError::Plan(
                CopyIdentityError::DestinationNotCurrent
            ))
        ));
        unchanged(&destination, canary.snapshot());
    }
    #[test]
    fn unsupported_child_and_master_policy_mismatch_never_advance_allocation() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let source_owner = open(&mut registry, 8, candidate, assets);
        let source = source_owner.snapshot();
        let (candidate, assets) = destination_fixture();
        let destination = open(&mut registry, 9, candidate, assets);
        let before = destination.snapshot();
        let data = source.document().data();
        let node = data.instruments[0].patch.graph.nodes[0].id;
        let orphan = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(node)])
            .unwrap();
        assert!(
            matches!(destination.prepare_copy(&orphan,&orphan.model_bindings().unwrap(),policies(),limits()),Err(CopyModelError::MissingCopiedEntity(id))if id==EntityIdentity::of(mapped(&orphan,node)))
        );
        unchanged(&destination, &before);
        let master = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(data.master.id)])
            .unwrap();
        assert!(
            matches!(destination.prepare_copy(&master,&master.model_bindings().unwrap(),policies(),limits()),Err(CopyModelError::MasterReplacementRequired(id))if id==data.master.id)
        );
        let empty = destination
            .plan_copy_identities(source.clone(), [])
            .unwrap();
        let mut replacement = policies();
        replacement.master = MasterBusCopy::ReplaceSelectedSource;
        assert!(
            matches!(destination.prepare_copy(&empty,&empty.model_bindings().unwrap(),replacement,limits()),Err(CopyModelError::MasterNotSelected(id))if id==data.master.id)
        );
        unchanged(&destination, &before);
    }
    #[test]
    fn huge_single_script_content_is_bounded_before_resolution_not_by_entity_count() {
        let (candidate, assets) = note_grid_fixture();
        let mut huge = candidate.clone();
        let script = huge.note_graphs[0]
            .nodes
            .iter_mut()
            .find_map(|node| match &mut node.config {
                synth_project_v2::note_grid::NoteGridConfig::Script { source } => Some(source),
                _ => None,
            })
            .unwrap();
        *script = "x".repeat(100_000);
        let mut registry = registry();
        let small_owner = open(&mut registry, 10, candidate, assets.clone());
        let huge_owner = open(&mut registry, 11, huge, assets);
        let small = small_owner.snapshot();
        let huge = huge_owner.snapshot();
        let (candidate, assets) = destination_fixture();
        let destination = open(&mut registry, 12, candidate, assets);
        let before = destination.snapshot();
        let roots = |data: &ProjectCandidate| {
            let graph = data.note_graphs[0].id;
            std::iter::once(EntityIdentity::of(graph))
                .chain(
                    data.editor
                        .layouts
                        .iter()
                        .filter(|l| l.scope.graph() == Some(graph))
                        .map(|l| EntityIdentity::of(l.id)),
                )
                .collect::<Vec<_>>()
        };
        let small_plan = destination
            .plan_copy_identities(small.clone(), roots(small.document().data()))
            .unwrap();
        let huge_plan = destination
            .plan_copy_identities(huge.clone(), roots(huge.document().data()))
            .unwrap();
        assert_eq!(small_plan.mappings().count(), huge_plan.mappings().count());
        let mut constrained = limits();
        constrained.selected_entities = CopyEntityCount::new(small_plan.mappings().count());
        constrained.captured_document_bytes = CopyByteCount::new(captured_bytes(&small_plan));
        drop(
            destination
                .prepare_copy(
                    &small_plan,
                    &small_plan.model_bindings().unwrap(),
                    policies(),
                    constrained,
                )
                .unwrap(),
        );
        assert!(matches!(
            destination.prepare_copy(
                &huge_plan,
                &huge_plan.model_bindings().unwrap(),
                policies(),
                constrained
            ),
            Err(CopyModelError::Admission(
                CopyAdmissionError::CapturedDocumentBytes { .. }
            ))
        ));
        let missing = destination
            .plan_copy_identities(huge.clone(), instance_roots(huge.document().data()))
            .unwrap();
        assert!(
            matches!(destination.prepare_copy(&missing,&missing.model_bindings().unwrap(),policies(),limits()),Err(CopyModelError::Reference(synth_project_v2::authoring::copy::CopyReferenceError::MissingBinding(id)))if id==EntityIdentity::of(huge.document().data().default_tuning))
        );
        constrained.selected_entities = limits().selected_entities;
        assert!(matches!(
            destination.prepare_copy(
                &missing,
                &missing.model_bindings().unwrap(),
                policies(),
                constrained
            ),
            Err(CopyModelError::Admission(
                CopyAdmissionError::CapturedDocumentBytes { .. }
            ))
        ));
        unchanged(&destination, &before);
    }
    #[test]
    fn decimal_width_growth_can_pass_captured_input_and_fail_final_document_budget() {
        let (candidate, assets) = all_fixture();
        let mut registry = registry();
        let source_owner = open(&mut registry, 13, candidate, assets);
        let source = source_owner.snapshot();
        let (mut candidate, assets) = destination_fixture();
        candidate.allocation=serde_json::from_value(json!({"namespace":candidate.allocation.namespace().to_string(),"high_water":"10000000000000000000"})).unwrap();
        let destination = open(&mut registry, 14, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_copy_identities(source.clone(), all_roots(source.document().data()))
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        let mut policy = policies();
        policy.master = MasterBusCopy::ReplaceSelectedSource;
        let prepared = destination
            .prepare_copy(&plan, &bindings, policy, limits())
            .unwrap();
        let input = captured_bytes(&plan);
        let output =
            u64::try_from(serde_json::to_vec(prepared.candidate()).unwrap().len()).unwrap();
        assert!(
            output > input,
            "decimal ID widening must exceed captured JSON volume in this fixture"
        );
        drop(prepared);
        let mut constrained = limits();
        constrained.captured_document_bytes = CopyByteCount::new(input);
        constrained.prepared_document_bytes = CopyByteCount::new(input);
        assert!(
            matches!(destination.prepare_copy(&plan,&bindings,policy,constrained),Err(CopyModelError::Admission(CopyAdmissionError::PreparedDocumentBytes{actual,..}))if actual.as_u64()==output)
        );
        unchanged(&destination, &before);
    }
    #[test]
    fn final_asset_budget_deduplicates_shared_payloads_and_excludes_unselected_source_assets() {
        let (mut candidate, mut assets, samples, excluded) =
            copy_sampling_conformance::rich(b"original");
        let big = assets
            .insert(
                CanonicalAsset::from_bytes(
                    synth_project_v2::assets::AssetEncoding::SourceBytesV1,
                    vec![42; 100_000].into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let old = candidate
            .sampling
            .samples()
            .iter()
            .find(|s| s.id() == excluded)
            .unwrap();
        let replacement = SampleAsset::new(
            old.id(),
            old.name().into(),
            old.description().into(),
            old.pcm(),
            old.defaults(),
            SampleSource::new(SampleOrigin::Recorded {}, Some(big)),
        );
        let replacement_samples = candidate
            .sampling
            .samples()
            .iter()
            .map(|s| {
                if s.id() == excluded {
                    replacement.clone()
                } else {
                    s.clone()
                }
            })
            .collect();
        candidate.sampling =
            SamplingData::new(replacement_samples, candidate.sampling.maps().to_vec()).unwrap();
        let mut registry = registry();
        let source_owner = open(&mut registry, 15, candidate, assets);
        let source = source_owner.snapshot();
        let (candidate, assets) = destination_fixture();
        let mut destination = open(&mut registry, 16, candidate, assets);
        let before = destination.snapshot();
        let plan = destination
            .plan_copy_identities(source.clone(), samples.map(EntityIdentity::of))
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        let measured = destination
            .prepare_copy(&plan, &bindings, policies(), limits())
            .unwrap();
        let expected = referenced_bytes(&plan, measured.candidate());
        assert!(expected < 100_000);
        drop(measured);
        let mut cap = limits();
        cap.referenced_asset_bytes = CopyByteCount::new(expected - 1);
        assert!(
            matches!(destination.prepare_copy(&plan,&bindings,policies(),cap),Err(CopyModelError::Admission(CopyAdmissionError::ReferencedAssetBytes{actual,..}))if actual.as_u64()==expected)
        );
        unchanged(&destination, &before);
        cap.referenced_asset_bytes = CopyByteCount::new(expected);
        let prepared = destination
            .prepare_copy(&plan, &bindings, policies(), cap)
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot();
        assert_eq!(
            current
                .assets()
                .iter()
                .map(|a| u64::try_from(a.bytes().len()).unwrap())
                .sum::<u64>(),
            expected
        );
        assert_eq!(current.assets().iter().count(), 3);
        assert!(matches!(
            current
                .assets()
                .get(big, synth_project_v2::assets::AssetEncoding::SourceBytesV1),
            Err(synth_project_v2::assets::AssetError::Missing(_))
        ));
    }

    #[test]
    fn all_current_entities_can_duplicate_within_the_same_document() {
        let (candidate, assets) = all_fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 17, candidate, assets);
        let before = owner.snapshot();
        let old = before.document().data();
        let plan = owner
            .plan_copy_identities(before.clone(), all_roots(old))
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        let mut policy = policies();
        policy.master = MasterBusCopy::ReplaceSelectedSource;
        let prepared = owner
            .prepare_copy(&plan, &bindings, policy, limits())
            .unwrap();
        unchanged(&owner, &before);
        let publication = owner.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let current = publication.snapshot().document();
        assert_eq!(
            current.data().allocation.namespace(),
            old.allocation.namespace()
        );
        assert_eq!(current.data().instruments.len(), 2 * old.instruments.len());
        assert_eq!(current.data().patterns.len(), 2 * old.patterns.len());
        assert_eq!(current.data().note_graphs.len(), 2 * old.note_graphs.len());
        assert_eq!(
            current.data().editor.layouts.len(),
            2 * old.editor.layouts.len() - 1
        );
        assert_eq!(current.data().master.id, mapped(&plan, old.master.id));
        assert_eq!(current.data().default_tuning, old.default_tuning);
        let census = current.identity_table().unwrap();
        for (source, target) in plan.mappings() {
            assert_ne!(source, target);
            assert!(
                census
                    .owned_closure([target])
                    .unwrap()
                    .entities()
                    .any(|id| id == target)
            );
        }
    }
    #[test]
    fn empty_equal_value_policies_remain_unchanged_and_prepared_commits_check_epoch() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, 18, candidate, assets);
        let before = owner.snapshot();
        let plan = owner.plan_copy_identities(before.clone(), []).unwrap();
        let bindings = plan.model_bindings().unwrap();
        for source_values in [false, true] {
            let mut policy = policies();
            if source_values {
                policy.project = RootProjectIntentCopy::CopySource;
                policy.clock = TransportClockCopy::CopySource;
                policy.editor = EditorProjectIntentCopy::CopySource;
            }
            let prepared = owner
                .prepare_copy(&plan, &bindings, policy, limits())
                .unwrap();
            assert_eq!(
                owner.commit(prepared).unwrap().effect(),
                SnapshotEffect::Unchanged
            );
            unchanged(&owner, &before);
        }
        let prepared_copy = owner
            .prepare_copy(&plan, &bindings, policies(), limits())
            .unwrap();
        let mut candidate = before.document().candidate();
        candidate.metadata.description = "Commit-epoch canary".into();
        let canary = owner
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap();
        let publication = owner.commit(canary).unwrap();
        assert!(matches!(
            owner.commit(prepared_copy),
            Err(synth_project_v2::authoring::revision::RevisionError::StaleRevision { .. })
        ));
        unchanged(&owner, publication.snapshot());
    }
    #[test]
    fn master_replacement_leaves_unrelated_incoming_references_to_validate() {
        let (candidate, assets) = all_fixture();
        let mut registry = registry();
        let source_owner = open(&mut registry, 19, candidate, assets);
        let source = source_owner.snapshot();
        let (candidate, assets) = destination_fixture();
        let (mut candidate, assets) = copy_bus_conformance::enrich(candidate, assets);
        let old_master = candidate.master.id;
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        candidate.automation.push(ProjectAutomationLane {
            id: mint(&mut batch),
            target: AbsoluteTarget {
                owner: TargetOwner::Bus(old_master),
                parameter: key("volume").into(),
            },
            points: points(),
        });
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let destination = open(&mut registry, 20, candidate, assets);
        let before = destination.snapshot();
        let data = source.document().data();
        let roots = std::iter::once(EntityIdentity::of(data.master.id)).chain(
            data.editor
                .layouts
                .iter()
                .filter(|l| l.scope.graph() == Some(data.master.effects.id))
                .map(|l| EntityIdentity::of(l.id)),
        );
        let plan = destination
            .plan_copy_identities(source.clone(), roots)
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        let mut policy = policies();
        policy.master = MasterBusCopy::ReplaceSelectedSource;
        let CopyModelError::Publication(error) = destination
            .prepare_copy(&plan, &bindings, policy, limits())
            .unwrap_err()
        else {
            panic!()
        };
        let synth_project_v2::authoring::revision::RevisionError::Document(error) = *error else {
            panic!()
        };
        assert!(
            matches!(*error,DocumentError::Reference{field:"target.bus",error:IdentityTableError::Missing(id)}if id==EntityIdentity::of(old_master))
        );
        unchanged(&destination, &before);
    }
    #[test]
    fn asset_encoding_conflict_refuses_the_complete_path_without_retaining_partial_data() {
        let (candidate, assets) = destination_fixture();
        let old_pcm = assets
            .iter()
            .find(|a| a.encoding() == synth_project_v2::assets::AssetEncoding::PcmF32LeV1)
            .unwrap()
            .bytes()
            .to_vec();
        let (mut source_candidate, source_assets, samples, _) =
            copy_sampling_conformance::rich(&old_pcm);
        source_candidate.metadata.name =
            "Valid source bytes conflict with destination PCM role".into();
        let mut registry = registry();
        let source_owner = open(&mut registry, 21, source_candidate, source_assets);
        let source = source_owner.snapshot();
        let mut destination = open(&mut registry, 22, candidate, assets);
        let before = destination.snapshot();
        let conflicting = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(samples[0])])
            .unwrap();
        assert!(matches!(
            destination.prepare_copy(
                &conflicting,
                &conflicting.model_bindings().unwrap(),
                policies(),
                limits()
            ),
            Err(CopyModelError::Asset(
                synth_project_v2::assets::AssetError::EncodingMismatch { .. }
            ))
        ));
        unchanged(&destination, &before);
        let clean = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(samples[1])])
            .unwrap();
        let prepared = destination
            .prepare_copy(
                &clean,
                &clean.model_bindings().unwrap(),
                policies(),
                limits(),
            )
            .unwrap();
        assert_eq!(
            destination.commit(prepared).unwrap().effect(),
            SnapshotEffect::Published
        );
    }
}

mod independent_copy_conformance {
    use super::*;
    use complete_copy_conformance::{all_fixture, all_roots, limits};
    use std::collections::BTreeMap;
    use synth_project_v2::authoring::{
        NamespaceGenerationError,
        copy::{
            CopyAdmissionError, CopyByteCount, CopyChoiceCount, CopyEntityCount, CopyModelError,
            IndependentCopyError,
        },
        revision::{
            DocumentRevisionOwner, InstanceMintError, OpenInstanceCount, OpenInstanceRegistry,
            ProjectSnapshot, RevisionError,
        },
    };
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(32))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |b| {
                b.fill(1);
                Ok(())
            })
            .unwrap()
    }
    fn duplicate(
        registry: &mut OpenInstanceRegistry,
        source: ProjectSnapshot,
    ) -> DocumentRevisionOwner {
        registry
            .copy_independent_with(
                source,
                &[],
                limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap()
    }
    // Independent serialized-field oracle: only named identity fields may change.
    // Script parameter-local identities, seed strings and every other value stay exact.
    fn compare_fields(
        source: &serde_json::Value,
        target: &serde_json::Value,
        path: &str,
        key: &str,
        map: &BTreeMap<String, String>,
    ) {
        use serde_json::Value;
        match (source, target) {
            (Value::Object(a), Value::Object(b)) => {
                assert_eq!(
                    a.keys().collect::<Vec<_>>(),
                    b.keys().collect::<Vec<_>>(),
                    "{path}"
                );
                for (k, v) in a {
                    compare_fields(v, &b[k], &format!("{path}.{k}"), k, map);
                }
            }
            (Value::Array(a), Value::Array(b)) => {
                assert_eq!(a.len(), b.len(), "{path}");
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    compare_fields(a, b, &format!("{path}[{i}]"), key, map);
                }
            }
            (Value::String(a), Value::String(b)) => {
                let identity_key = [
                    "id",
                    "channel",
                    "patch",
                    "note_graph",
                    "from",
                    "to",
                    "node",
                    "graph",
                    "instrument",
                    "instance",
                    "tuning",
                    "default_tuning",
                    "map",
                    "sample",
                    "bus",
                    "pattern",
                    "track",
                    "clip",
                    "slot",
                    "focused_instrument",
                    "note",
                    "note_order",
                    "effect_order",
                    "insert_order",
                    "members",
                    "state",
                    "target",
                ]
                .contains(&key)
                    && !path.contains("parameter_state")
                    && map.contains_key(a);
                if identity_key {
                    assert_eq!(map.get(a), Some(b), "{path}");
                } else {
                    assert_eq!(a, b, "{path}");
                }
            }
            (Value::Number(a), Value::Number(b)) => {
                assert_eq!(a, b, "{path}");
                if a.is_f64() || b.is_f64() {
                    assert_eq!(
                        a.as_f64().map(f64::to_bits),
                        b.as_f64().map(f64::to_bits),
                        "{path}"
                    );
                }
            }
            _ => assert_eq!(source, target, "{path}"),
        }
    }
    #[test]
    fn complete_copy_preserves_every_field_modulo_fresh_ids_and_exact_asset_leases() {
        for symbolic in [false, true] {
            let (mut candidate, assets) = all_fixture();
            if symbolic {
                candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
            }
            if symbolic {
                candidate.seed = None;
            }
            candidate.instruments[0].performance.glide_override = None;
            let mut registry = registry();
            let owner = open(&mut registry, candidate, assets);
            let source = owner.snapshot();
            let source_census = source.document().identity_table().unwrap();
            let entities: Vec<_> = source_census
                .owned_closure(all_roots(source.document().data()))
                .unwrap()
                .entities()
                .collect();
            let expected_assets: Vec<_> = source
                .assets()
                .iter()
                .map(|a| (a.id(), a.encoding(), a.bytes().to_vec()))
                .collect();
            let before = source.revision();
            let copied = duplicate(&mut registry, source.clone());
            let snapshot = copied.snapshot();
            assert_eq!(snapshot.revision().ordinal().as_u64(), 0);
            assert_ne!(snapshot.revision().instance(), before.instance());
            assert_ne!(
                snapshot.document().data().allocation.namespace(),
                source.document().data().allocation.namespace()
            );
            assert_eq!(
                snapshot.document().data().allocation.high_water().as_u64(),
                u64::try_from(entities.len()).unwrap() + 4
            );
            let new_census = snapshot.document().identity_table().unwrap();
            let new_entities: Vec<_> = new_census
                .owned_closure(all_roots(snapshot.document().data()))
                .unwrap()
                .entities()
                .collect();
            assert_eq!(new_entities.len(), entities.len());
            let mut map = BTreeMap::new();
            for (i, (old, new)) in entities.iter().zip(&new_entities).enumerate() {
                assert_eq!(new.ordinal().as_u64(), u64::try_from(i).unwrap() + 5);
                assert_eq!(old.kind(), new.kind());
                map.insert(old.ordinal().to_string(), new.ordinal().to_string());
            }
            let mut old_json = serde_json::to_value(source.document()).unwrap();
            let mut new_json = serde_json::to_value(snapshot.document()).unwrap();
            old_json.as_object_mut().unwrap().remove("allocation");
            new_json.as_object_mut().unwrap().remove("allocation");
            compare_fields(&old_json, &new_json, "root", "", &map);
            assert!(owner.is_current(&source));
            assert_eq!(registry.registered_count().get(), 2);
            drop(source);
            drop(owner);
            for (id, encoding, bytes) in expected_assets {
                let lease = snapshot.assets().iter().find(|a| a.id() == id).unwrap();
                assert_eq!(lease.encoding(), encoding);
                assert_eq!(lease.bytes(), bytes);
            }
        }
    }
    #[test]
    fn source_exhausted_cursor_does_not_exhaust_a_fresh_project() {
        let (mut candidate, assets) = all_fixture();
        candidate.allocation=serde_json::from_value(json!({"namespace":candidate.allocation.namespace().to_string(),"high_water":u64::MAX.to_string()})).unwrap();
        let mut registry = registry();
        let source = open(&mut registry, candidate, assets);
        let copied = duplicate(&mut registry, source.snapshot());
        assert!(
            copied
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64()
                < 1000
        );
        assert_eq!(
            source
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            u64::MAX
        );
    }
    #[test]
    fn historical_snapshot_is_copied_even_after_source_metadata_changes() {
        let (candidate, assets) = all_fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, candidate, assets);
        let captured = owner.snapshot();
        let mut changed = captured.document().candidate();
        changed.metadata.name = "Later source".into();
        let draft = owner
            .prepare(
                captured.revision().expected(),
                changed,
                captured.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner
                .commit(draft)
                .unwrap()
                .snapshot()
                .revision()
                .ordinal()
                .as_u64(),
            1
        );
        let copied = duplicate(&mut registry, captured.clone());
        assert_eq!(
            copied.snapshot().document().data().metadata,
            captured.document().data().metadata
        );
        assert_ne!(
            copied.snapshot().document().data().metadata,
            owner.snapshot().document().data().metadata
        );
    }
    #[test]
    fn historical_script_parameter_history_does_not_inherit_later_owner_floors() {
        use synth_project_v2::scripts::ScriptDefinition;
        let (candidate, assets, node) = saved_script_fixture();
        let mut registry = registry();
        let mut owner = open(&mut registry, candidate, assets);
        let captured = owner.snapshot();
        let definition = script_definition(captured.document().data(), node);
        let later = definition
            .parameters()
            .reserve([ParameterKey::try_from("later_only".to_owned()).unwrap()])
            .unwrap();
        assert_ne!(&later, definition.parameters());
        let mut changed = captured.document().candidate();
        replace_script(
            &mut changed,
            node,
            ScriptDefinition::new(
                definition.domain(),
                definition.source().clone(),
                definition.state(),
                synth_project_v2::script_parameters::ScriptParameterState::new(
                    later.clone(),
                    Vec::new(),
                )
                .unwrap(),
                synth_project_v2::script_bindings::ScriptBindingTable::empty(),
            ),
        );
        let draft = owner
            .prepare(
                captured.revision().expected(),
                changed,
                captured.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            script_definition(
                owner.commit(draft).unwrap().snapshot().document().data(),
                node
            )
            .parameters(),
            &later
        );
        let copied = duplicate(&mut registry, captured.clone());
        let snapshot = copied.snapshot();
        let copied_node = snapshot.document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Script(_)))
            .unwrap();
        assert_eq!(
            script_definition(snapshot.document().data(), copied_node.id).parameters(),
            definition.parameters()
        );
        assert_ne!(
            script_definition(snapshot.document().data(), copied_node.id).parameters(),
            &later
        );
        assert_ne!(
            snapshot.document().data().allocation.namespace(),
            captured.document().data().allocation.namespace()
        );
    }
    #[test]
    fn source_and_caller_exclusions_retry_and_collision_never_mints_an_instance() {
        let (candidate, assets) = all_fixture();
        let mut registry = registry();
        let owner = open(&mut registry, candidate, assets);
        let source = owner.snapshot();
        let excluded = ProjectNamespace::from_bytes([88; 16]);
        let mut draws = 0;
        let mut final_draws = 0;
        let copied = registry
            .copy_independent_with(
                source.clone(),
                &[excluded],
                limits(),
                |b| {
                    draws += 1;
                    b.copy_from_slice(&match draws {
                        1 => *source.document().data().allocation.namespace().as_bytes(),
                        2 => *excluded.as_bytes(),
                        _ => [42; 16],
                    });
                    Ok(())
                },
                |b| {
                    final_draws += 1;
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(draws, 3);
        assert_eq!(final_draws, 1);
        assert_eq!(
            copied
                .snapshot()
                .document()
                .data()
                .allocation
                .namespace()
                .as_bytes(),
            &[42; 16]
        );
        let mut draws = 0;
        let count = registry.registered_count();
        let result = registry.copy_independent_with(
            source.clone(),
            &[],
            limits(),
            |b| {
                draws += 1;
                b.copy_from_slice(source.document().data().allocation.namespace().as_bytes());
                Ok(())
            },
            |_| panic!("instance minted before namespace admission"),
        );
        assert!(matches!(
            result,
            Err(IndependentCopyError::Namespace(
                NamespaceGenerationError::CollisionLimit
            ))
        ));
        assert_eq!(draws, 8);
        assert_eq!(registry.registered_count(), count);
        assert!(owner.is_current(&source));
    }
    #[test]
    fn namespace_entropy_and_final_instance_failures_leave_registry_and_source_unchanged() {
        let (candidate, assets) = all_fixture();
        let mut registry = registry();
        let owner = open(&mut registry, candidate, assets);
        let source = owner.snapshot();
        let error = getrandom::Error::UNSUPPORTED;
        assert!(matches!(
            registry.copy_independent_with(
                source.clone(),
                &[],
                limits(),
                |_| Err(error),
                |_| panic!("instance entropy requested")
            ),
            Err(IndependentCopyError::Namespace(
                NamespaceGenerationError::Entropy(_)
            ))
        ));
        assert!(matches!(
            registry.copy_independent_with(
                source.clone(),
                &[],
                limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |_| Err(error)
            ),
            Err(IndependentCopyError::Open(RevisionError::Mint(
                InstanceMintError::Entropy(_)
            )))
        ));
        let mut draws = 0;
        assert!(matches!(
            registry.copy_independent_with(
                source.clone(),
                &[],
                limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    draws += 1;
                    b.fill(1);
                    Ok(())
                }
            ),
            Err(IndependentCopyError::Open(RevisionError::Mint(
                InstanceMintError::CollisionLimit
            )))
        ));
        assert_eq!(draws, 8);
        assert_eq!(registry.registered_count().get(), 1);
        assert!(owner.is_current(&source));
        let mut full = OpenInstanceRegistry::new(OpenInstanceCount::new(0));
        assert!(matches!(
            full.copy_independent_with(
                source.clone(),
                &[],
                limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |_| panic!("full registry requests entropy")
            ),
            Err(IndependentCopyError::Open(RevisionError::Mint(
                InstanceMintError::Capacity
            )))
        ));
        assert_eq!(full.registered_count().get(), 0);
        assert!(owner.is_current(&source));
    }
    #[test]
    fn each_resource_refusal_precedes_final_mint_and_zero_source_limit_precedes_namespace() {
        let (mut candidate, assets) = all_fixture();
        candidate.instruments[0].performance.tuning = TuningSelection::ProjectDefault {};
        let mut registry = registry();
        let owner = open(&mut registry, candidate, assets);
        let source = owner.snapshot();
        for kind in 0..5 {
            let mut limited = limits();
            match kind {
                0 => limited.selected_entities = CopyEntityCount::new(0),
                1 => limited.binding_choices = CopyChoiceCount::new(0),
                2 => limited.captured_document_bytes = CopyByteCount::new(0),
                3 => limited.prepared_document_bytes = CopyByteCount::new(0),
                _ => limited.referenced_asset_bytes = CopyByteCount::new(0),
            }
            let mut draws = 0;
            let result = registry.copy_independent_with(
                source.clone(),
                &[],
                limited,
                |b| {
                    draws += 1;
                    b.fill(42);
                    Ok(())
                },
                |_| panic!("mint before quota"),
            );
            let Err(IndependentCopyError::Model(CopyModelError::Admission(error))) = result else {
                panic!("unexpected quota result: {result:?}")
            };
            assert!(matches!(
                (kind, error),
                (0, CopyAdmissionError::SelectedEntities { .. })
                    | (1, CopyAdmissionError::BindingChoices { .. })
                    | (2, CopyAdmissionError::CapturedDocumentBytes { .. })
                    | (3, CopyAdmissionError::PreparedDocumentBytes { .. })
                    | (4, CopyAdmissionError::ReferencedAssetBytes { .. })
            ));
            assert_eq!(draws, usize::from(kind != 2));
            assert_eq!(registry.registered_count().get(), 1);
            assert!(owner.is_current(&source));
        }
        let copied = duplicate(&mut registry, source.clone());
        assert_eq!(copied.snapshot().revision().ordinal().as_u64(), 0);
        assert!(owner.is_current(&source));
    }
}

mod native_configuration_conformance {
    use super::*;
    use synth_project_v2::authoring::{
        copy::{
            CopyPolicies, DefaultTuningCopy, EditorProjectIntentCopy, MasterBusCopy,
            RootProjectIntentCopy, TransportClockCopy,
        },
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
    };
    fn definitions() -> Vec<NodeDefinition> {
        native_configurations::cases()
            .into_iter()
            .map(|(kind, body)| {
                let value = Value::Object([(kind.to_owned(), body)].into_iter().collect());
                serde_json::from_str(&value.to_string()).unwrap()
            })
            .collect()
    }
    fn is_native(definition: &NodeDefinition) -> bool {
        match definition {
            NodeDefinition::Script(_)
            | NodeDefinition::Oscillator(_)
            | NodeDefinition::Amplifier(_)
            | NodeDefinition::Sampler(_)
            | NodeDefinition::ModMatrix(_) => false,
            NodeDefinition::AudioInput(_)
            | NodeDefinition::Chorus(_)
            | NodeDefinition::Compressor(_)
            | NodeDefinition::Delay(_)
            | NodeDefinition::Waveshaper(_)
            | NodeDefinition::Phaser(_)
            | NodeDefinition::Univibe(_)
            | NodeDefinition::Flanger(_)
            | NodeDefinition::EnsembleChorus(_)
            | NodeDefinition::TransientShaper(_)
            | NodeDefinition::CrossoverSplitter(_)
            | NodeDefinition::FrequencyShifter(_)
            | NodeDefinition::ModalResonator(_)
            | NodeDefinition::BbdDelay(_)
            | NodeDefinition::ReverseGateReverb(_)
            | NodeDefinition::GranularFx(_)
            | NodeDefinition::ShimmerReverb(_)
            | NodeDefinition::Vocoder(_)
            | NodeDefinition::SubOscillator(_)
            | NodeDefinition::AdditiveOsc(_)
            | NodeDefinition::AmFormant(_)
            | NodeDefinition::MechanicalNoise(_)
            | NodeDefinition::RingMod(_)
            | NodeDefinition::LadderFilter(_)
            | NodeDefinition::FormantFilter(_)
            | NodeDefinition::BodyResonance(_)
            | NodeDefinition::EnvelopeFollower(_)
            | NodeDefinition::DriftGenerator(_)
            | NodeDefinition::BeatDetector(_)
            | NodeDefinition::ChaoticOsc(_)
            | NodeDefinition::Convolver(_)
            | NodeDefinition::Euclidean(_)
            | NodeDefinition::Fof(_)
            | NodeDefinition::Fooglers(_)
            | NodeDefinition::FractalOsc(_)
            | NodeDefinition::GranularOsc(_)
            | NodeDefinition::KeyboardPanner(_)
            | NodeDefinition::KineticModulator(_)
            | NodeDefinition::LaSynth(_)
            | NodeDefinition::MathOscillator(_)
            | NodeDefinition::PadSynth(_)
            | NodeDefinition::PhaseVocoder(_)
            | NodeDefinition::PitchTracker(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::SidOscillator(_)
            | NodeDefinition::SpatialPanner(_)
            | NodeDefinition::SpectralBlur(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::VectorMixer(_)
            | NodeDefinition::VocalTract(_)
            | NodeDefinition::VoiceSynth(_)
            | NodeDefinition::MidSide(_)
            | NodeDefinition::TiltEq(_)
            | NodeDefinition::Distortion(_)
            | NodeDefinition::Envelope(_)
            | NodeDefinition::Eq(_)
            | NodeDefinition::Filter(_)
            | NodeDefinition::Lfo(_)
            | NodeDefinition::Limiter(_)
            | NodeDefinition::Mixer(_)
            | NodeDefinition::Mseg(_)
            | NodeDefinition::Noise(_)
            | NodeDefinition::Reverb(_)
            | NodeDefinition::StereoOutput(_)
            | NodeDefinition::LevelMeter(_)
            | NodeDefinition::Oscilloscope(_)
            | NodeDefinition::SignalMonitor(_)
            | NodeDefinition::SpectrumAnalyzer(_)
            | NodeDefinition::WavetableOscillator(_) => true,
        }
    }
    fn append(
        graph: &mut GraphDefinition,
        order: Option<&mut Vec<NodeId>>,
        batch: &mut AllocationBatch,
        definitions: &[NodeDefinition],
    ) {
        let mut added = Vec::new();
        for (i, definition) in definitions.iter().enumerate() {
            let id = mint(batch);
            added.push(id);
            graph.nodes.push(GraphNode {
                id,
                description: format!("Reference-free authored configuration {i}"),
                definition: definition.clone(),
            });
        }
        if let Some(order) = order {
            order.extend(added);
        }
    }
    fn fixture() -> (ProjectCandidate, CanonicalAssets) {
        let (candidate, assets) = complete_copy_conformance::all_fixture();
        enrich(candidate, assets)
    }
    pub(super) fn enrich(
        mut candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> (ProjectCandidate, CanonicalAssets) {
        let definitions = definitions();
        assert_eq!(definitions.len(), 69);
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        append(
            &mut candidate.instruments[0].patch.graph,
            None,
            &mut batch,
            &definitions,
        );
        let channel = &mut candidate.instruments[0].channel;
        append(
            &mut channel.inserts,
            Some(&mut channel.insert_order),
            &mut batch,
            &definitions,
        );
        append(
            &mut candidate.master.effects,
            Some(&mut candidate.master.effect_order),
            &mut batch,
            &definitions,
        );
        let bus = &mut candidate.returns[0];
        append(
            &mut bus.effects,
            Some(&mut bus.effect_order),
            &mut batch,
            &definitions,
        );
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(8))
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |b| {
                b.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn graphs(data: &ProjectCandidate) -> [&GraphDefinition; 4] {
        [
            &data.instruments[0].patch.graph,
            &data.instruments[0].channel.inserts,
            &data.master.effects,
            &data.returns[0].effects,
        ]
    }
    #[test]
    fn all_reference_free_configs_duplicate_in_each_captured_dsp_role() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 1, candidate, assets);
        let source = owner.snapshot();
        let mut copy = registry
            .copy_independent_with(
                source.clone(),
                &[],
                complete_copy_conformance::limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap();
        let current = copy.snapshot();
        let source_data = source.document().data();
        let copied_data = current.document().data();
        assert_ne!(
            copied_data.allocation.namespace(),
            source_data.allocation.namespace()
        );
        let source_census = source.document().identity_table().unwrap();
        let source_count = source_census
            .owned_closure(complete_copy_conformance::all_roots(source_data))
            .unwrap()
            .entities()
            .count();
        assert_eq!(
            copied_data.allocation.high_water().as_u64(),
            u64::try_from(source_count).unwrap() + 4
        );
        for (old, new) in graphs(source_data).into_iter().zip(graphs(copied_data)) {
            let old_values: Vec<_> = old
                .nodes
                .iter()
                .filter(|n| is_native(&n.definition))
                .map(|n| (&n.description, &n.definition))
                .collect();
            let new_values: Vec<_> = new
                .nodes
                .iter()
                .filter(|n| is_native(&n.definition))
                .map(|n| (&n.description, &n.definition))
                .collect();
            assert_eq!(old_values.len(), 69);
            assert_eq!(new_values, old_values);
            assert_eq!(
                serde_json::to_vec(&new_values).unwrap(),
                serde_json::to_vec(&old_values).unwrap()
            );
        }
        // Equal re-preparation is a no-op even with all new configuration kinds.
        let no_op = copy
            .prepare(
                current.revision().expected(),
                current.document().candidate(),
                current.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            copy.commit(no_op).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
        assert!(owner.is_current(&source));
    }
    #[test]
    fn aggregate_import_remaps_each_native_node_and_preserves_exact_config_values() {
        let (candidate, assets) = fixture();
        let mut registry = registry();
        let owner = open(&mut registry, 1, candidate, assets);
        let source = owner.snapshot();
        let (candidate, assets) =
            fixture_with_allocation(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut destination = open(&mut registry, 2, candidate, assets);
        let plan = destination
            .plan_copy_identities(
                source.clone(),
                complete_copy_conformance::all_roots(source.document().data()),
            )
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        for instrument in &source.document().data().instruments {
            if matches!(
                instrument.performance.tuning,
                TuningSelection::ProjectDefault {}
            ) {
                bindings
                    .bind_default_tuning(instrument.id, DefaultTuningCopy::FollowDestinationDefault)
                    .unwrap();
            }
        }
        let prepared = destination
            .prepare_copy(
                &plan,
                &bindings,
                CopyPolicies {
                    project: RootProjectIntentCopy::CopySource,
                    master: MasterBusCopy::ReplaceSelectedSource,
                    clock: TransportClockCopy::CopySource,
                    editor: EditorProjectIntentCopy::CopySource,
                },
                complete_copy_conformance::limits(),
            )
            .unwrap();
        let publication = destination.commit(prepared).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        let copied = publication.snapshot().document();
        let census = copied.identity_table().unwrap();
        for old in graphs(source.document().data()) {
            let graph_id = plan
                .remap_owned(&plan.qualify_owned(old.id).unwrap())
                .unwrap();
            let new = copied
                .data()
                .instruments
                .iter()
                .flat_map(|i| [&i.patch.graph, &i.channel.inserts])
                .chain([&copied.data().master.effects])
                .chain(copied.data().returns.iter().map(|b| &b.effects))
                .find(|g| g.id == graph_id)
                .unwrap();
            for source_node in old.nodes.iter().filter(|n| is_native(&n.definition)) {
                let node_id = plan
                    .remap_owned(&plan.qualify_owned(source_node.id).unwrap())
                    .unwrap();
                let target = new.nodes.iter().find(|n| n.id == node_id).unwrap();
                assert_eq!(
                    serde_json::to_vec(&target.definition).unwrap(),
                    serde_json::to_vec(&source_node.definition).unwrap()
                );
                census
                    .require_owner(node_id, EntityOwner::Entity(EntityIdentity::of(graph_id)))
                    .unwrap();
            }
        }
        assert!(owner.is_current(&source));
    }
    #[test]
    fn every_new_kind_keeps_retained_script_floors_when_a_script_node_is_restored() {
        use synth_project_v2::scripts::{ScriptDefinition, ScriptParameterHistory};
        for definition in definitions() {
            let (candidate, assets, node) = saved_script_fixture();
            let mut registry = registry();
            let mut owner = open(&mut registry, 1, candidate, assets);
            let original = owner.snapshot();
            let script = script_definition(original.document().data(), node);
            let mut changed = original.document().candidate();
            changed.instruments[0]
                .patch
                .graph
                .nodes
                .iter_mut()
                .find(|n| n.id == node)
                .unwrap()
                .definition = definition;
            let prepared = owner
                .prepare(
                    original.revision().expected(),
                    changed,
                    original.assets().clone(),
                )
                .unwrap();
            let interim = owner.commit(prepared).unwrap().snapshot().clone();
            assert_eq!(
                interim.document().data().allocation,
                original.document().data().allocation
            );
            let mut restored = original.document().candidate();
            replace_script(
                &mut restored,
                node,
                ScriptDefinition::new(
                    script.domain(),
                    script.source().clone(),
                    script.state(),
                    synth_project_v2::script_parameters::ScriptParameterState::new(
                        ScriptParameterHistory::empty(),
                        Vec::new(),
                    )
                    .unwrap(),
                    synth_project_v2::script_bindings::ScriptBindingTable::empty(),
                ),
            );
            let prepared = owner
                .prepare(
                    interim.revision().expected(),
                    restored,
                    original.assets().clone(),
                )
                .unwrap();
            let publication = owner.commit(prepared).unwrap();
            assert_eq!(
                script_definition(publication.snapshot().document().data(), node).parameters(),
                script.parameters()
            );
            assert_eq!(
                publication.snapshot().document().data().allocation,
                original.document().data().allocation
            );
        }
    }
}

mod mod_matrix_conformance {
    use super::*;
    use synth_project_v2::choices::{MacroSource, ModMatrixGridSize};
    use synth_project_v2::{
        authoring::{
            copy::{
                CopyPolicies, DefaultTuningCopy, EditorProjectIntentCopy, MasterBusCopy,
                RootProjectIntentCopy, TransportClockCopy,
            },
            revision::{
                DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, RevisionError,
                SnapshotEffect,
            },
        },
        mod_matrix::*,
        scripts::{ScriptDefinition, ScriptDomain, ScriptParameterHistory},
    };
    fn graphs(data: &ProjectCandidate) -> [&GraphDefinition; 4] {
        [
            &data.instruments[0].patch.graph,
            &data.instruments[0].channel.inserts,
            &data.master.effects,
            &data.returns[0].effects,
        ]
    }
    fn history(reverse: bool) -> ScriptParameterHistory {
        let names = if reverse { ["b", "a"] } else { ["a", "b"] };
        ScriptParameterHistory::empty()
            .reserve(names.map(|s| ParameterKey::try_from(s.to_owned()).unwrap()))
            .unwrap()
    }
    fn matrix(graph: &GraphDefinition) -> (&GraphNode, &ModMatrixDefinition) {
        graph
            .nodes
            .iter()
            .find_map(|n| match &n.definition {
                NodeDefinition::ModMatrix(m) => Some((n, m.as_ref())),
                _ => None,
            })
            .unwrap()
    }
    fn edit(graph: &mut GraphDefinition, change: impl FnOnce(&mut Vec<ModMatrixSlot>)) {
        let n = graph
            .nodes
            .iter_mut()
            .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
            .unwrap();
        let NodeDefinition::ModMatrix(m) = &n.definition else {
            panic!("matrix fixture")
        };
        let mut slots = m.slots().to_vec();
        change(&mut slots);
        n.definition = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(m.grid_size(), slots).unwrap(),
        ));
    }
    fn fixture() -> (ProjectCandidate, CanonicalAssets) {
        let (candidate, assets) = complete_copy_conformance::all_fixture();
        enrich(candidate, assets)
    }
    pub(super) fn enrich(
        mut candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> (ProjectCandidate, CanonicalAssets) {
        fn append(
            graph: &mut GraphDefinition,
            order: Option<&mut Vec<NodeId>>,
            batch: &mut AllocationBatch,
        ) {
            let target = graph.nodes[0].id;
            let parent = mint(batch);
            let slots = (0..16)
                .map(|i| {
                    let source = match i % 3 {
                        0 => Some(ModulationSource::Signal {
                            node: target,
                            port: PortKey::try_from("out".to_owned()).unwrap(),
                        }),
                        1 => Some(ModulationSource::Parameter {
                            address: ModulationParameter {
                                node: target,
                                parameter: ParameterKey::try_from("level".to_owned())
                                    .unwrap()
                                    .into(),
                            },
                            layer: ModulationParameterLayer::PreviousResolved,
                        }),
                        _ => Some(ModulationSource::Macro(MacroSource::Velocity)),
                    };
                    ModMatrixSlot {
                        position: ModMatrixPosition::try_from(i).unwrap(),
                        source: if i == 15 { None } else { source },
                        destination: Some(ModulationParameter {
                            node: target,
                            parameter: ParameterKey::try_from("level".to_owned()).unwrap().into(),
                        }),
                        amount: serde_json::from_str("-0.75").unwrap(),
                        enabled: i % 2 == 0,
                        script: Some(
                            ControlScriptNode::new(
                                mint(batch),
                                format!("slot {i}"),
                                ScriptDefinition::new(
                                    ScriptDomain::Control,
                                    format!("Uncompilable source {i}, retained for editing").into(),
                                    mint(batch),
                                    synth_project_v2::script_parameters::ScriptParameterState::new(
                                        history(i % 2 != 0),
                                        vec![
                                            script_parameter_values_conformance::row(
                                                0,
                                                if i % 2 == 0 { 0.125 } else { -0.25 },
                                            ),
                                            script_parameter_values_conformance::row(1, -0.0),
                                        ],
                                    )
                                    .unwrap(),
                                    synth_project_v2::script_bindings::ScriptBindingTable::empty(),
                                ),
                            )
                            .unwrap(),
                        ),
                    }
                })
                .collect();
            graph.nodes.push(GraphNode {
                id: parent,
                description: "Owned ModMatrix".into(),
                definition: NodeDefinition::ModMatrix(Box::new(
                    ModMatrixDefinition::new(ModMatrixGridSize::Grid1x1, slots).unwrap(),
                )),
            });
            if let Some(order) = order {
                order.push(parent);
            }
        }
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        append(&mut candidate.instruments[0].patch.graph, None, &mut batch);
        let channel = &mut candidate.instruments[0].channel;
        append(
            &mut channel.inserts,
            Some(&mut channel.insert_order),
            &mut batch,
        );
        append(
            &mut candidate.master.effects,
            Some(&mut candidate.master.effect_order),
            &mut batch,
        );
        let bus = &mut candidate.returns[0];
        append(&mut bus.effects, Some(&mut bus.effect_order), &mut batch);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |b| {
                b.fill(token);
                Ok(())
            })
            .unwrap()
    }
    #[test]
    fn child_nodes_have_real_owners_and_cannot_escape_into_graph_or_automation_roles() {
        let (candidate, assets) = fixture();
        let doc = candidate.clone().validate(&assets).unwrap();
        let census = doc.identity_table().unwrap();
        for graph in graphs(doc.data()) {
            let (parent, matrix) = matrix(graph);
            assert_eq!(matrix.slots().len(), 16);
            assert_eq!(
                census
                    .owned_closure([EntityIdentity::of(parent.id)])
                    .unwrap()
                    .entities()
                    .count(),
                33
            );
            for slot in matrix.slots() {
                let child = slot.script.as_ref().unwrap();
                census
                    .require_owner(
                        child.id(),
                        EntityOwner::Entity(EntityIdentity::of(parent.id)),
                    )
                    .unwrap();
                census
                    .require_owner(
                        child.definition().state(),
                        EntityOwner::Entity(EntityIdentity::of(child.id())),
                    )
                    .unwrap();
                assert_ne!(child.id(), parent.id);
                let core_node = synth_engine_v2::logical::LogicalNodeIdentity::new(
                    synth_engine_v2::logical::ProjectNamespace::from_bytes(
                        *doc.data().allocation.namespace().as_bytes(),
                    ),
                    child.id().ordinal().as_u64(),
                )
                .unwrap();
                let identity = synth_engine_v2::script::CanonicalScriptIdentity::new(
                    core_node,
                    synth_engine_v2::script::ScriptStateId::new(
                        child.definition().state().ordinal().as_u64(),
                    ),
                )
                .unwrap();
                assert_eq!(identity.node().ordinal(), child.id().ordinal().as_u64());
            }
        }
        let child = matrix(&candidate.instruments[0].patch.graph).1.slots()[15]
            .script
            .as_ref()
            .unwrap()
            .id();
        let mut bad = candidate.clone();
        bad.instruments[0].patch.graph.output = Some(GraphEndpoint {
            node: child,
            port: PortKey::try_from("out".to_owned()).unwrap(),
        });
        assert!(matches!(
            bad.validate(&assets),
            Err(DocumentError::Reference {
                error: IdentityTableError::OwnerMismatch { .. },
                ..
            })
        ));
        let mut bad = candidate.clone();
        bad.automation[0].target.owner = TargetOwner::Node(child);
        assert!(matches!(
            bad.validate(&assets),
            Err(DocumentError::NodeRole { .. })
        ));
        let child = matrix(&candidate.instruments[0].channel.inserts).1.slots()[0]
            .script
            .as_ref()
            .unwrap()
            .id();
        let mut bad = candidate;
        bad.instruments[0].channel.insert_order.push(child);
        assert!(bad.validate(&assets).is_err());
    }
    #[test]
    fn hidden_disabled_and_script_unused_references_still_validate_graph_role_and_identity() {
        let (candidate, assets) = fixture();
        let child = matrix(&candidate.instruments[0].patch.graph).1.slots()[15]
            .script
            .as_ref()
            .unwrap()
            .id();
        let foreign = candidate.instruments[0].channel.inserts.nodes[0].id;
        let note = candidate.note_graphs[0].nodes[0].id;
        for target in [child, foreign, note, NodeId::try_from(u64::MAX).unwrap()] {
            for mode in 0..3 {
                let mut bad = candidate.clone();
                edit(&mut bad.instruments[0].patch.graph, |slots| {
                    let slot = &mut slots[15];
                    slot.enabled = false;
                    match mode {
                        0 => {
                            slot.source = Some(ModulationSource::Signal {
                                node: target,
                                port: PortKey::try_from("out".to_owned()).unwrap(),
                            });
                            slot.destination = None;
                        }
                        1 => {
                            slot.source = Some(ModulationSource::Parameter {
                                address: ModulationParameter {
                                    node: target,
                                    parameter: ParameterKey::try_from("level".to_owned())
                                        .unwrap()
                                        .into(),
                                },
                                layer: ModulationParameterLayer::Base,
                            });
                            slot.destination = None;
                        }
                        _ => {
                            slot.destination.as_mut().unwrap().node = target;
                        }
                    }
                });
                assert!(matches!(
                    bad.validate(&assets),
                    Err(DocumentError::Reference { .. }) | Err(DocumentError::NodeRole { .. })
                ));
            }
        }
        for reuse_state in [true, false] {
            let mut bad = candidate.clone();
            edit(&mut bad.instruments[0].patch.graph, |slots| {
                let old = slots[0].script.as_ref().unwrap();
                let duplicate = slots[1].script.as_ref().unwrap();
                let definition = old.definition();
                slots[0].script = Some(
                    ControlScriptNode::new(
                        if reuse_state {
                            old.id()
                        } else {
                            duplicate.id()
                        },
                        old.description().into(),
                        ScriptDefinition::new(
                            definition.domain(),
                            definition.source().clone(),
                            if reuse_state {
                                duplicate.definition().state()
                            } else {
                                definition.state()
                            },
                            synth_project_v2::script_parameters::ScriptParameterState::new(
                                definition.parameters().clone(),
                                Vec::new(),
                            )
                            .unwrap(),
                            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
                        ),
                    )
                    .unwrap(),
                );
            });
            assert!(matches!(
                bad.validate(&assets),
                Err(DocumentError::Identity(
                    IdentityTableError::Duplicate { .. }
                ))
            ));
        }
    }
    fn assert_values(old: &ModMatrixDefinition, new: &ModMatrixDefinition) {
        assert_eq!(old.grid_size(), new.grid_size());
        for (a, b) in old.slots().iter().zip(new.slots()) {
            assert_eq!(a.position, b.position);
            assert_eq!(a.amount, b.amount);
            assert_eq!(a.enabled, b.enabled);
            let a = a.script.as_ref().unwrap();
            let b = b.script.as_ref().unwrap();
            assert_eq!(a.description(), b.description());
            assert_eq!(a.definition().source(), b.definition().source());
            assert_eq!(a.definition().parameters(), b.definition().parameters());
            assert_eq!(
                a.definition().parameter_state(),
                b.definition().parameter_state()
            );
        }
    }
    #[test]
    fn aggregate_import_rewrites_every_slot_reference_and_owned_child_through_one_plan() {
        let (candidate, assets) = fixture();
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(8));
        let source_owner = open(&mut registry, 1, candidate, assets);
        let source = source_owner.snapshot();
        let (candidate, assets) =
            fixture_with_allocation(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let mut destination = open(&mut registry, 2, candidate, assets);
        let plan = destination
            .plan_copy_identities(
                source.clone(),
                complete_copy_conformance::all_roots(source.document().data()),
            )
            .unwrap();
        let mut bindings = plan.model_bindings().unwrap();
        for instrument in &source.document().data().instruments {
            if matches!(
                instrument.performance.tuning,
                TuningSelection::ProjectDefault {}
            ) {
                bindings
                    .bind_default_tuning(instrument.id, DefaultTuningCopy::FollowDestinationDefault)
                    .unwrap();
            }
        }
        let prepared = destination
            .prepare_copy(
                &plan,
                &bindings,
                CopyPolicies {
                    project: RootProjectIntentCopy::CopySource,
                    master: MasterBusCopy::ReplaceSelectedSource,
                    clock: TransportClockCopy::CopySource,
                    editor: EditorProjectIntentCopy::CopySource,
                },
                complete_copy_conformance::limits(),
            )
            .unwrap();
        let result = destination.commit(prepared).unwrap();
        let target = result.snapshot().document().data();
        let mut checked_root_scripts = 0;
        let mut checked_root_scripts_with_values = 0;
        for old in graphs(source.document().data()) {
            let graph_id = plan
                .remap_owned(&plan.qualify_owned(old.id).unwrap())
                .unwrap();
            let new = target
                .instruments
                .iter()
                .flat_map(|i| [&i.patch.graph, &i.channel.inserts])
                .chain([&target.master.effects])
                .chain(target.returns.iter().map(|b| &b.effects))
                .find(|g| g.id == graph_id)
                .unwrap();
            for node in &old.nodes {
                if let NodeDefinition::Script(a) = &node.definition {
                    let id = plan
                        .remap_owned(&plan.qualify_owned(node.id).unwrap())
                        .unwrap();
                    let b = new.nodes.iter().find(|node| node.id == id).unwrap();
                    let NodeDefinition::Script(b) = &b.definition else {
                        panic!("root Script kind changed")
                    };
                    assert_eq!(a.parameter_state(), b.parameter_state());
                    checked_root_scripts += 1;
                    if !a.parameter_state().values().is_empty() {
                        checked_root_scripts_with_values += 1;
                    }
                }
            }
            let old = matrix(old).1;
            let new = matrix(new).1;
            assert_values(old, new);
            for (a, b) in old.slots().iter().zip(new.slots()) {
                let remap =
                    |id: NodeId| plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap();
                assert_eq!(
                    b.destination.as_ref().unwrap().node,
                    remap(a.destination.as_ref().unwrap().node)
                );
                match (&a.source, &b.source) {
                    (
                        Some(ModulationSource::Signal { node: a, port: ap }),
                        Some(ModulationSource::Signal { node: b, port: bp }),
                    ) => {
                        assert_eq!(*b, remap(*a));
                        assert_eq!(ap, bp);
                    }
                    (
                        Some(ModulationSource::Parameter {
                            address: a,
                            layer: al,
                        }),
                        Some(ModulationSource::Parameter {
                            address: b,
                            layer: bl,
                        }),
                    ) => {
                        assert_eq!(b.node, remap(a.node));
                        assert_eq!(a.parameter, b.parameter);
                        assert_eq!(al, bl);
                    }
                    (Some(ModulationSource::Macro(a)), Some(ModulationSource::Macro(b))) => {
                        assert_eq!(a, b)
                    }
                    (None, None) => {}
                    _ => panic!("source kind changed"),
                }
                let a = a.script.as_ref().unwrap();
                let b = b.script.as_ref().unwrap();
                assert_eq!(b.id(), remap(a.id()));
                assert_eq!(
                    b.definition().state(),
                    plan.remap_owned(&plan.qualify_owned(a.definition().state()).unwrap())
                        .unwrap()
                );
            }
        }
        assert!(checked_root_scripts > 0);
        assert!(checked_root_scripts_with_values > 0);
        assert!(source_owner.is_current(&source));
    }
    #[test]
    fn independent_copy_allocates_all_hidden_children_and_preserves_their_histories() {
        let (candidate, assets) = fixture();
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(8));
        let source_owner = open(&mut registry, 1, candidate, assets);
        let source = source_owner.snapshot();
        let copied = registry
            .copy_independent_with(
                source.clone(),
                &[],
                complete_copy_conformance::limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap();
        let result = copied.snapshot();
        assert_ne!(
            source.document().data().allocation.namespace(),
            result.document().data().allocation.namespace()
        );
        let census = result.document().identity_table().unwrap();
        for (old, new) in graphs(source.document().data())
            .into_iter()
            .zip(graphs(result.document().data()))
        {
            let (_, old) = matrix(old);
            let (parent, new) = matrix(new);
            assert_values(old, new);
            for slot in new.slots() {
                let child = slot.script.as_ref().unwrap();
                census
                    .require_owner(
                        child.id(),
                        EntityOwner::Entity(EntityIdentity::of(parent.id)),
                    )
                    .unwrap();
                census
                    .require_owner(
                        child.definition().state(),
                        EntityOwner::Entity(EntityIdentity::of(child.id())),
                    )
                    .unwrap();
            }
        }
        assert!(source_owner.is_current(&source));
    }
    #[test]
    fn absent_and_repositioned_child_histories_restore_by_node_not_parent_or_position() {
        fn remove(graph: &mut GraphDefinition, order: Option<&mut Vec<NodeId>>) {
            let id = matrix(graph).0.id;
            graph.nodes.retain(|n| n.id != id);
            if let Some(order) = order {
                order.retain(|n| *n != id);
            }
        }
        let (candidate, assets) = fixture();
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(8));
        let mut owner = open(&mut registry, 1, candidate, assets);
        let original = owner.snapshot();
        let mut removed = original.document().candidate();
        remove(&mut removed.instruments[0].patch.graph, None);
        let channel = &mut removed.instruments[0].channel;
        remove(&mut channel.inserts, Some(&mut channel.insert_order));
        remove(
            &mut removed.master.effects,
            Some(&mut removed.master.effect_order),
        );
        let bus = &mut removed.returns[0];
        remove(&mut bus.effects, Some(&mut bus.effect_order));
        let prepared = owner
            .prepare(
                original.revision().expected(),
                removed,
                original.assets().clone(),
            )
            .unwrap();
        let empty = owner.commit(prepared).unwrap().snapshot().clone();
        let mut restored = original.document().candidate();
        let reset = |slots: &mut Vec<ModMatrixSlot>| {
            for slot in slots.iter_mut() {
                let old = slot.script.as_ref().unwrap();
                let definition = old.definition();
                slot.script = Some(
                    ControlScriptNode::new(
                        old.id(),
                        old.description().into(),
                        ScriptDefinition::new(
                            definition.domain(),
                            definition.source().clone(),
                            definition.state(),
                            synth_project_v2::script_parameters::ScriptParameterState::new(
                                ScriptParameterHistory::empty(),
                                Vec::new(),
                            )
                            .unwrap(),
                            synth_project_v2::script_bindings::ScriptBindingTable::empty(),
                        ),
                    )
                    .unwrap(),
                );
            }
            let a = slots[0].position;
            let b = slots[1].position;
            slots.swap(0, 1);
            slots[0].position = a;
            slots[1].position = b;
        };
        edit(&mut restored.instruments[0].patch.graph, reset);
        edit(&mut restored.instruments[0].channel.inserts, reset);
        edit(&mut restored.master.effects, reset);
        edit(&mut restored.returns[0].effects, reset);
        let prepared = owner
            .prepare(
                empty.revision().expected(),
                restored,
                original.assets().clone(),
            )
            .unwrap();
        let restored = owner.commit(prepared).unwrap().snapshot().clone();
        for (old, new) in graphs(original.document().data())
            .into_iter()
            .zip(graphs(restored.document().data()))
        {
            let old = matrix(old).1;
            let new = matrix(new).1;
            for slot in new.slots() {
                let child = slot.script.as_ref().unwrap();
                let previous = old
                    .slots()
                    .iter()
                    .filter_map(|s| s.script.as_ref())
                    .find(|s| s.id() == child.id())
                    .unwrap();
                assert_eq!(
                    child.definition().parameters(),
                    previous.definition().parameters()
                );
                assert!(child.definition().parameter_state().values().is_empty());
                assert!(!previous.definition().parameter_state().values().is_empty());
            }
        }
        let mut bad = restored.document().candidate();
        edit(&mut bad.instruments[0].patch.graph, |slots| {
            let old = slots[0].script.as_ref().unwrap();
            let d = old.definition();
            slots[0].script = Some(
                ControlScriptNode::new(
                    old.id(),
                    old.description().into(),
                    ScriptDefinition::new(
                        d.domain(),
                        d.source().clone(),
                        d.state(),
                        synth_project_v2::script_parameters::ScriptParameterState::new(
                            history(false),
                            Vec::new(),
                        )
                        .unwrap(),
                        synth_project_v2::script_bindings::ScriptBindingTable::empty(),
                    ),
                )
                .unwrap(),
            );
        });
        assert!(matches!(
            owner.prepare(
                restored.revision().expected(),
                bad,
                restored.assets().clone()
            ),
            Err(RevisionError::Script(_))
        ));
        assert!(owner.is_current(&restored));
        let noop = owner
            .prepare(
                restored.revision().expected(),
                restored.document().candidate(),
                restored.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(noop).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
    }

    #[test]
    fn child_values_restore_historical_content_by_identity_after_delete_and_exchange() {
        let (candidate, assets) = fixture();
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(8));
        let mut owner = open(&mut registry, 1, candidate, assets);
        let original = owner.snapshot();
        let mut later = original.document().candidate();
        for graph in [
            &mut later.instruments[0].patch.graph,
            &mut later.master.effects,
        ] {
            edit(graph, |slots| {
                let child = slots[0].script.as_ref().unwrap();
                slots[0].script = Some(
                    ControlScriptNode::new(
                        child.id(),
                        child.description().into(),
                        child
                            .definition()
                            .with_values(vec![script_parameter_values_conformance::row(0, 0.875)])
                            .unwrap(),
                    )
                    .unwrap(),
                );
            });
        }
        let prepared = owner
            .prepare(
                original.revision().expected(),
                later,
                original.assets().clone(),
            )
            .unwrap();
        let later = owner.commit(prepared).unwrap().snapshot().clone();
        let mut removed = later.document().candidate();
        for graph in [
            &mut removed.instruments[0].patch.graph,
            &mut removed.master.effects,
        ] {
            let parent = matrix(graph).0.id;
            graph.nodes.retain(|node| node.id != parent);
            removed.master.effect_order.retain(|id| *id != parent);
        }
        let prepared = owner
            .prepare(later.revision().expected(), removed, later.assets().clone())
            .unwrap();
        let removed = owner.commit(prepared).unwrap().snapshot().clone();
        let mut historical = original.document().candidate();
        for graph in [
            &mut historical.instruments[0].patch.graph,
            &mut historical.master.effects,
        ] {
            edit(graph, |slots| {
                let a = slots[0].position;
                let b = slots[1].position;
                slots.swap(0, 1);
                slots[0].position = a;
                slots[1].position = b;
            });
        }
        let prepared = owner
            .prepare(
                removed.revision().expected(),
                historical,
                original.assets().clone(),
            )
            .unwrap();
        let restored = owner.commit(prepared).unwrap().snapshot().clone();
        for (old, new) in graphs(original.document().data())
            .into_iter()
            .zip(graphs(restored.document().data()))
        {
            let old = matrix(old).1;
            for slot in matrix(new).1.slots() {
                let child = slot.script.as_ref().unwrap();
                let previous = old
                    .slots()
                    .iter()
                    .filter_map(|slot| slot.script.as_ref())
                    .find(|previous| previous.id() == child.id())
                    .unwrap();
                assert_eq!(
                    child.definition().parameter_state(),
                    previous.definition().parameter_state()
                );
            }
        }
    }
}

mod script_parameter_values_conformance {
    use synth_project_v2::{
        script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
        scripts::{ScriptParameterHistory, ScriptParameterId},
        values::ParameterKey,
    };
    fn key(name: &str) -> ParameterKey {
        ParameterKey::try_from(name.to_owned()).unwrap()
    }
    pub(super) fn row(id: u16, value: f32) -> ScriptStoredValue {
        ScriptStoredValue {
            id: ScriptParameterId::new(id),
            value: ScriptKnobValue::try_from(value).unwrap(),
        }
    }
    fn history() -> ScriptParameterHistory {
        ScriptParameterHistory::empty()
            .reserve([key("knob"), key("other"), key("retired")])
            .unwrap()
    }
    #[derive(Clone, Copy)]
    pub(super) enum Mode {
        Control,
        Mono,
        Stereo,
    }
    impl Mode {
        fn layout(self) -> synth_engine_v2::quantities::ChannelLayout {
            use synth_engine_v2::quantities::ChannelLayout;
            match self {
                Self::Control | Self::Mono => ChannelLayout::Mono,
                Self::Stereo => ChannelLayout::Stereo,
            }
        }
    }

    // Test-only standalone state probe; saved Project preparation is tested separately.
    fn prepare(
        state: &ScriptParameterState,
        declarations: &str,
        expression: &str,
        mode: Mode,
    ) -> Result<synth_engine_v2::plan::CompiledPlan, String> {
        use synth_engine_v2::{
            ir::{NodeId, ParameterId},
            logical::{LogicalNodeIdentity, ProjectNamespace},
            quantities::{ParameterValue, SampleRate},
            script::{
                CanonicalScriptIdentity, ProjectSeed, ScriptIdentity,
                ScriptParameterHistory as CoreHistory, ScriptParameterName, ScriptStateId,
            },
        };
        let script = NodeId::new(10);
        let canonical = CanonicalScriptIdentity::new(
            LogicalNodeIdentity::new(ProjectNamespace::from_bytes([17; 16]), 7).unwrap(),
            ScriptStateId::new(8),
        )
        .unwrap();
        let history = CoreHistory::new(
            state
                .history()
                .next()
                .map(|id| ParameterId::new(id.as_u16())),
            state
                .history()
                .entries()
                .iter()
                .map(|row| {
                    (
                        ScriptParameterName::try_from(row.name.as_str().to_owned()).unwrap(),
                        ParameterId::new(row.id.as_u16()),
                    )
                })
                .collect(),
        )
        .unwrap();
        let mut identity = ScriptIdentity::new_canonical_with_history(
            script,
            canonical,
            ProjectSeed::new(42),
            history.clone(),
        );
        let rate = SampleRate::new(48_000.0).unwrap();
        let source = match mode {
            Mode::Stereo => {
                format!("{declarations}\nout.left = {expression}\nout.right = {expression}")
            }
            Mode::Control | Mode::Mono => format!("{declarations}\nout = {expression}"),
        };
        let program = match mode {
            Mode::Control => identity.compile_control(&source, rate, &[]),
            Mode::Mono | Mode::Stereo => identity.compile_audio(&source, rate, mode.layout(), &[]),
        }
        .map_err(|errors| format!("{errors:?}"))?;
        assert_eq!(identity.parameter_history(), history);
        assert_eq!(program.canonical_identity(), Some(canonical));
        let values: Vec<_> = program
            .parameters()
            .iter()
            .filter_map(|parameter| {
                state
                    .value(ScriptParameterId::new(parameter.id.as_raw()))
                    .map(|value| (parameter.id, ParameterValue::new(value.as_f32()).unwrap()))
            })
            .collect();
        let program = program
            .with_initial_values(&values)
            .map_err(|error| error.to_string())?;
        admit(program, mode)
    }

    pub(super) fn admit(
        program: synth_engine_v2::script::ScriptProgram,
        mode: Mode,
    ) -> Result<synth_engine_v2::plan::CompiledPlan, String> {
        use synth_engine_v2::{
            compile::{RenderConfig, compile},
            ir::{ExecutionScope, GraphIr, IrNodeKind, NodeId, PortId, SignalDomain},
            node::AMPLIFIER_CONTROL,
            profile::HostProfile,
            quantities::{Amplitude, SampleRate},
            time::FrameCount,
        };
        let script = program.node();
        let one = NodeId::new(20);
        let amp = NodeId::new(30);
        let output = NodeId::new(100);
        let rate = SampleRate::new(48_000.0).unwrap();
        let mut builder = GraphIr::builder()
            .script(program, ExecutionScope::Global)
            .node(output, IrNodeKind::Output, ExecutionScope::Global);
        if matches!(mode, Mode::Control) {
            builder = builder
                .node(
                    one,
                    IrNodeKind::Constant {
                        level: Amplitude::UNITY,
                    },
                    ExecutionScope::Global,
                )
                .node(amp, IrNodeKind::Amplifier, ExecutionScope::Global)
                .connect(
                    (one, PortId::FIRST),
                    (amp, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (script, PortId::FIRST),
                    (amp, AMPLIFIER_CONTROL),
                    SignalDomain::Control,
                )
                .connect(
                    (amp, PortId::FIRST),
                    (output, PortId::FIRST),
                    SignalDomain::Audio,
                );
        } else {
            builder = builder.connect(
                (script, PortId::FIRST),
                (output, PortId::FIRST),
                SignalDomain::Audio,
            );
        }
        let ir = builder.build().unwrap();
        let profile = HostProfile::harness(rate, FrameCount::new(512), mode.layout()).unwrap();
        compile(&ir, &RenderConfig::new(profile))
            .into_plan()
            .map_err(|error| format!("{error:?}"))
    }

    pub(super) fn assert_render(plan: &synth_engine_v2::plan::CompiledPlan, value: f32) {
        use synth_engine_v2::{
            render::{AudioBlockMut, Renderer, TimedEvents},
            stream::StreamControl,
            time::{PlanPosition, SampleTime, StreamAnchor},
        };
        let layout = plan.channel_layout();
        let expected: Vec<_> = (0..512)
            .flat_map(|frame| {
                std::iter::repeat_n(
                    if frame < 64 { 0 } else { value.to_bits() },
                    layout.channels(),
                )
            })
            .collect();
        for blocks in [vec![512], vec![7, 59, 1, 128, 317], vec![1; 512]] {
            let (_, mut renderer) = StreamControl::open(
                plan.clone(),
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut actual = Vec::new();
            for frames in blocks {
                let mut block = vec![0.0; frames * layout.channels()];
                renderer
                    .render(
                        AudioBlockMut::new(&mut block, frames, layout).unwrap(),
                        TimedEvents::EMPTY,
                    )
                    .unwrap();
                actual.extend(block.into_iter().map(f32::to_bits));
            }
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn reloaded_retained_values_reach_actual_core_by_id_after_reorder_and_retirement() {
        let state =
            ScriptParameterState::new(history(), vec![row(2, -42.5), row(1, 0.375), row(0, 0.75)])
                .unwrap();
        let encoded = serde_json::to_string(&state).unwrap();
        let reloaded: ScriptParameterState = serde_json::from_str(&encoded).unwrap();
        for mode in [Mode::Control, Mode::Mono, Mode::Stereo] {
            for declarations in [
                "param knob = 0.25 [0, 1]\nparam other = 0.5 [0, 1]",
                "param other = 0.5 [0, 1]\nparam knob = 0.25 [0, 1]",
            ] {
                let plan = prepare(&reloaded, declarations, "knob + 0.25 * other", mode).unwrap();
                assert_render(&plan, 0.84375);
            }
            // Both absent declarations retain stored rows but have no active Core slot.
            let plan = prepare(&reloaded, "param knob = 0.25 [0, 1]", "knob", mode).unwrap();
            assert_render(&plan, 0.75);
            let sparse = reloaded.with_values(vec![row(1, 0.375)]).unwrap();
            let plan = prepare(
                &sparse,
                "param other = 0.5 [0, 1]\nparam knob = 0.25 [0, 1]",
                "knob + 0.25 * other",
                mode,
            )
            .unwrap();
            assert_render(&plan, 0.34375);
            // Authored content can outlive source range changes; preparation refuses it.
            let error = prepare(&reloaded, "param knob = 0.25 [0, 0.5]", "knob", mode).unwrap_err();
            assert!(error.contains("outside its declared range"), "{error}");
        }
        assert_eq!(reloaded, state);
        assert_eq!(serde_json::to_string(&reloaded).unwrap(), encoded);
    }

    #[test]
    fn full_saved_project_values_round_trip_into_actual_core_output() {
        use super::{
            compile_saved_script_probe, replace_script, saved_script_fixture, script_definition,
        };
        use synth_project_v2::{
            document::ProjectCandidate,
            scripts::{ScriptDefinition, ScriptDomain},
        };
        for mode in [Mode::Control, Mode::Mono, Mode::Stereo] {
            let (mut candidate, assets, node) = saved_script_fixture();
            let old = script_definition(&candidate, node);
            let state = ScriptParameterState::new(
                old.parameters().reserve([key("retired")]).unwrap(),
                vec![row(2, -42.5), row(0, 0.75), row(1, 0.375)],
            )
            .unwrap();
            let expression = "b * 0.25 + a";
            let source = match mode {
                Mode::Control | Mode::Mono => {
                    format!("param b = 0.5 [0, 1]\nparam a = 0.25 [0, 1]\nout = {expression}")
                }
                Mode::Stereo => format!(
                    "param b = 0.5 [0, 1]\nparam a = 0.25 [0, 1]\nout.left = {expression}\nout.right = {expression}"
                ),
            };
            let domain = match mode {
                Mode::Control => ScriptDomain::Control,
                Mode::Mono => ScriptDomain::AudioMono,
                Mode::Stereo => ScriptDomain::AudioStereo,
            };
            let definition = ScriptDefinition::new(
                domain,
                source.into(),
                old.state(),
                state,
                synth_project_v2::script_bindings::ScriptBindingTable::empty(),
            );
            replace_script(&mut candidate, node, definition);
            let document = candidate.validate(&assets).unwrap();
            let encoded = serde_json::to_vec(&document).unwrap();
            let reloaded = serde_json::from_slice::<ProjectCandidate>(&encoded)
                .unwrap()
                .validate(&assets)
                .unwrap();
            assert_eq!(serde_json::to_vec(&reloaded).unwrap(), encoded);
            let (identity, program) =
                compile_saved_script_probe(&reloaded, node, synth_engine_v2::ir::NodeId::new(10))
                    .unwrap();
            assert_eq!(
                program.canonical_identity().unwrap().node().ordinal(),
                node.as_u64()
            );
            assert_render(&admit(program, mode).unwrap(), 0.84375);
            let mut edited = reloaded.candidate();
            let changed = script_definition(&edited, node)
                .with_values(vec![row(0, 0.5), row(1, 0.375), row(2, -42.5)])
                .unwrap();
            replace_script(&mut edited, node, changed);
            let edited = edited.validate(&assets).unwrap();
            assert_eq!(edited.data().allocation, reloaded.data().allocation);
            assert_eq!(edited.data().seed, reloaded.data().seed);
            let (edited_identity, edited_program) =
                compile_saved_script_probe(&edited, node, synth_engine_v2::ir::NodeId::new(10))
                    .unwrap();
            assert_eq!(edited_identity, identity);
            assert_eq!(
                script_definition(edited.data(), node).state(),
                script_definition(reloaded.data(), node).state()
            );
            assert_render(&admit(edited_program, mode).unwrap(), 0.59375);
            let mut bad = reloaded.candidate();
            let changed = script_definition(&bad, node)
                .with_values(vec![row(0, 2.0)])
                .unwrap();
            replace_script(&mut bad, node, changed);
            let editable = bad.validate(&assets).unwrap();
            let error =
                compile_saved_script_probe(&editable, node, synth_engine_v2::ir::NodeId::new(10))
                    .unwrap_err();
            assert!(error.contains("outside its declared range"), "{error}");
            assert_eq!(serde_json::to_vec(&reloaded).unwrap(), encoded);
        }
    }

    #[test]
    fn root_value_undo_retains_only_history_floor_after_later_edit_and_deletion() {
        use super::{replace_script, saved_script_fixture, script_definition};
        use synth_project_v2::authoring::revision::{
            OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        };
        let (mut candidate, assets, node) = saved_script_fixture();
        let definition = script_definition(&candidate, node)
            .with_values(vec![row(0, 0.75), row(1, -0.0)])
            .unwrap();
        replace_script(&mut candidate, node, definition);
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(8));
        let mut owner = registry
            .open_with(candidate, assets, |bytes| {
                bytes.fill(17);
                Ok(())
            })
            .unwrap();
        let original = owner.snapshot();
        let mut value_edit = original.document().candidate();
        let changed = script_definition(&value_edit, node)
            .with_values(vec![row(0, 0.5), row(1, -0.0)])
            .unwrap();
        replace_script(&mut value_edit, node, changed);
        let prepared = owner
            .prepare(
                original.revision().expected(),
                value_edit,
                original.assets().clone(),
            )
            .unwrap();
        let edited = owner.commit(prepared).unwrap().snapshot().clone();
        assert_eq!(
            edited.document().data().seed,
            original.document().data().seed
        );
        assert_eq!(
            edited.document().data().allocation,
            original.document().data().allocation
        );
        let compact = synth_engine_v2::ir::NodeId::new(10);
        let (before_identity, _) =
            super::compile_saved_script_probe(original.document(), node, compact).unwrap();
        let (after_identity, _) =
            super::compile_saved_script_probe(edited.document(), node, compact).unwrap();
        assert_eq!(after_identity, before_identity);
        let mut later = original.document().candidate();
        let definition = script_definition(&later, node)
            .stage_source(
                "invalid source, still editable".to_owned().into(),
                [key("future")],
            )
            .unwrap()
            .with_values(vec![row(0, 0.875), row(2, 0.625)])
            .unwrap();
        replace_script(&mut later, node, definition);
        let prepared = owner
            .prepare(
                edited.revision().expected(),
                later,
                original.assets().clone(),
            )
            .unwrap();
        let later = owner.commit(prepared).unwrap().snapshot().clone();
        let mut removed = later.document().candidate();
        removed.instruments[0]
            .patch
            .graph
            .nodes
            .retain(|entry| entry.id != node);
        let prepared = owner
            .prepare(later.revision().expected(), removed, later.assets().clone())
            .unwrap();
        let removed = owner.commit(prepared).unwrap().snapshot().clone();
        let prepared = owner
            .prepare(
                removed.revision().expected(),
                original.document().candidate(),
                original.assets().clone(),
            )
            .unwrap();
        let restored = owner.commit(prepared).unwrap().snapshot().clone();
        let definition = script_definition(restored.document().data(), node);
        let old = script_definition(original.document().data(), node);
        assert_eq!(
            definition.parameter_state().values(),
            old.parameter_state().values()
        );
        assert_eq!(definition.state(), old.state());
        assert_eq!(
            definition.parameters().get(&key("future")),
            Some(ScriptParameterId::new(2))
        );
        assert_eq!(
            definition
                .parameter_state()
                .value(ScriptParameterId::new(2)),
            None
        );
        let prepared = owner
            .prepare(
                restored.revision().expected(),
                restored.document().candidate(),
                restored.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Unchanged
        );
    }
}

mod script_binding_constant_conformance {
    use synth_project_v2::{script_bindings::*, values::ParameterKey};
    use synth_script_v2::compile::{CompileOptions, compile};

    fn constant(module: &str, instance: u32, member: &str, value: f32) -> ScriptBinding {
        ScriptBinding {
            selector: ScriptModuleSelector::new(
                ParameterKey::try_from(module.to_owned()).unwrap(),
                ScriptModuleInstance::new(instance),
                ParameterKey::try_from(member.to_owned()).unwrap(),
            )
            .unwrap(),
            target: ScriptBindingTarget::Constant(ScriptBindingConstant::try_from(value).unwrap()),
        }
    }
    // Constant-only test adapter. Production providers for parameter/signal reads
    // and intrinsic inputs remain unqualified; no unsupported source becomes zero.
    fn constant_plan(
        table: &ScriptBindingTable,
        audio: bool,
        stereo: bool,
    ) -> synth_engine_v2::plan::CompiledPlan {
        use synth_engine_v2::{
            compile::{RenderConfig, compile as compile_ir},
            ir::{ExecutionScope, GraphIr, IrNodeKind, NodeId as CoreNode, PortId, SignalDomain},
            node::AMPLIFIER_CONTROL,
            profile::HostProfile,
            quantities::{Amplitude, ChannelLayout, ParameterValue, SampleRate},
            script::{
                ProjectSeed, ScriptBinding as CoreBinding, ScriptIdentity, ScriptSource,
                ScriptStateId,
            },
            time::FrameCount,
        };
        let header =
            "src a = beta-17.out\nsrc b = beta-0.state\nsrc c = z.param\nsrc unused = ghost.out\n";
        let source = if stereo {
            format!("{header}out.left = a + b * 0.5 + c\nout.right = a - b * 0.5 + c")
        } else {
            format!("{header}out = a + b * 0.5 + c")
        };
        let (compiled, diagnostics) = compile(
            &source,
            &CompileOptions {
                audio_rate: audio,
                control_ports: !audio,
                ..CompileOptions::default()
            },
        );
        let inputs = compiled.unwrap_or_else(|| panic!("{diagnostics:?}")).inputs;
        let bindings: Vec<_> = table
            .resolve_compiled_modules(&inputs)
            .unwrap()
            .into_iter()
            .map(|row| {
                let ScriptBindingTarget::Constant(value) = row.target else {
                    panic!("constant-only test adapter")
                };
                CoreBinding {
                    input: row.input.clone(),
                    source: ScriptSource::Constant(ParameterValue::new(value.as_f32()).unwrap()),
                }
            })
            .collect();
        let script = CoreNode::new(10);
        let one = CoreNode::new(20);
        let amp = CoreNode::new(30);
        let output = CoreNode::new(100);
        let rate = SampleRate::new(48_000.0).unwrap();
        let layout = if stereo {
            ChannelLayout::Stereo
        } else {
            ChannelLayout::Mono
        };
        let mut identity =
            ScriptIdentity::new(script, ScriptStateId::new(53), ProjectSeed::new(91));
        let program = if audio {
            identity.compile_audio(&source, rate, layout, &bindings)
        } else {
            identity.compile_control(&source, rate, &bindings)
        }
        .unwrap();
        let mut builder = GraphIr::builder()
            .script(program, ExecutionScope::Global)
            .node(output, IrNodeKind::Output, ExecutionScope::Global);
        if audio {
            builder = builder.connect(
                (script, PortId::FIRST),
                (output, PortId::FIRST),
                SignalDomain::Audio,
            );
        } else {
            builder = builder
                .node(
                    one,
                    IrNodeKind::Constant {
                        level: Amplitude::UNITY,
                    },
                    ExecutionScope::Global,
                )
                .node(amp, IrNodeKind::Amplifier, ExecutionScope::Global)
                .connect(
                    (one, PortId::FIRST),
                    (amp, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (script, PortId::FIRST),
                    (amp, AMPLIFIER_CONTROL),
                    SignalDomain::Control,
                )
                .connect(
                    (amp, PortId::FIRST),
                    (output, PortId::FIRST),
                    SignalDomain::Audio,
                );
        }
        let ir = builder.build().unwrap();
        let profile = HostProfile::harness(rate, FrameCount::new(512), layout).unwrap();
        compile_ir(&ir, &RenderConfig::new(profile))
            .into_plan()
            .unwrap()
    }

    #[test]
    fn reloaded_bindings_reach_actual_core_control_mono_and_asymmetric_stereo_output() {
        use synth_engine_v2::{
            render::{AudioBlockMut, Renderer, TimedEvents},
            stream::StreamControl,
            time::{PlanPosition, SampleTime, StreamAnchor},
        };
        let table = ScriptBindingTable::new(vec![
            constant("z", 1, "param", -0.28125),
            constant("beta", 0, "state", 0.375),
            constant("beta", 17, "out", 0.625),
        ])
        .unwrap();
        let table: ScriptBindingTable =
            serde_json::from_slice(&serde_json::to_vec(&table).unwrap()).unwrap();
        for (audio, stereo) in [(false, false), (true, false), (true, true)] {
            let plan = constant_plan(&table, audio, stereo);
            let layout = plan.channel_layout();
            let expected: Vec<_> = (0..512)
                .flat_map(|frame| {
                    (0..layout.channels()).map(move |channel| {
                        if frame < 64 {
                            0.0_f32.to_bits()
                        } else if channel == 0 {
                            0.53125_f32.to_bits()
                        } else {
                            0.15625_f32.to_bits()
                        }
                    })
                })
                .collect();
            for blocks in [vec![512], vec![7, 59, 1, 128, 317], vec![1; 512]] {
                let (_, mut renderer) = StreamControl::open(
                    plan.clone(),
                    StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
                )
                .unwrap();
                let mut actual = vec![];
                for frames in blocks {
                    let mut buffer = vec![0.0; frames * layout.channels()];
                    renderer
                        .render(
                            AudioBlockMut::new(&mut buffer, frames, layout).unwrap(),
                            TimedEvents::EMPTY,
                        )
                        .unwrap();
                    actual.extend(buffer.into_iter().map(f32::to_bits));
                }
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn full_saved_root_and_child_bindings_reload_into_canonical_core_rendering() {
        use super::script_parameter_values_conformance::{Mode, admit, assert_render};
        use super::{compile_saved_script_probe, replace_script, saved_script_definition};
        use synth_project_v2::scripts::{ScriptDefinition, ScriptDomain};
        let header =
            "src a = beta-17.out\nsrc b = beta-0.state\nsrc c = z.param\nsrc unused = ghost.out\n";
        let table = ScriptBindingTable::new(vec![
            constant("z", 1, "param", -0.28125),
            constant("beta", 0, "state", 0.375),
            constant("beta", 17, "out", 0.625),
        ])
        .unwrap();
        for mode in [Mode::Control, Mode::Mono, Mode::Stereo] {
            let f = super::script_binding_targets::binding_fixture();
            let mut candidate = f.document.candidate();
            let old = saved_script_definition(&candidate, f.root);
            let source = match mode {
                Mode::Control | Mode::Mono => format!("{header}out = a + b * 0.5 + c"),
                Mode::Stereo => {
                    format!("{header}out.left = a + b * 0.5 + c\nout.right = a + b * 0.5 + c")
                }
            };
            let domain = match mode {
                Mode::Control => ScriptDomain::Control,
                Mode::Mono => ScriptDomain::AudioMono,
                Mode::Stereo => ScriptDomain::AudioStereo,
            };
            let changed = ScriptDefinition::new(
                domain,
                source.into(),
                old.state(),
                old.parameter_state().clone(),
                table.clone(),
            );
            replace_script(&mut candidate, f.root, changed);
            super::script_binding_targets::edit_child(&mut candidate, f.child, |old| {
                ScriptDefinition::new(
                    ScriptDomain::Control,
                    format!("{header}out = a + b * 0.5 + c").into(),
                    old.state(),
                    old.parameter_state().clone(),
                    table.clone(),
                )
            });
            let document = candidate.validate(&f.assets).unwrap();
            let bytes = serde_json::to_vec(&document).unwrap();
            let document =
                serde_json::from_slice::<synth_project_v2::document::ProjectCandidate>(&bytes)
                    .unwrap()
                    .validate(&f.assets)
                    .unwrap();
            for (node, render_mode) in [(f.root, mode), (f.child, Mode::Control)] {
                let (_, program) = compile_saved_script_probe(
                    &document,
                    node,
                    synth_engine_v2::ir::NodeId::new(10),
                )
                .unwrap();
                assert_eq!(
                    program.canonical_identity().unwrap().node().ordinal(),
                    node.as_u64()
                );
                assert_render(&admit(program, render_mode).unwrap(), 0.53125);
                assert_eq!(
                    saved_script_definition(document.data(), node).bindings(),
                    &table
                );
            }
            assert_eq!(serde_json::to_vec(&document).unwrap(), bytes);
        }
    }
}

mod saved_logical_parameter_sources {
    use super::*;
    use synth_project_v2::{
        mod_matrix::ModulationParameterLayer,
        script_bindings::{
            ScriptBinding, ScriptBindingTable, ScriptBindingTarget, ScriptModuleInstance,
            ScriptModuleSelector, ScriptParameterAddress, ScriptParameterRepresentation,
        },
        script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
        scripts::{ScriptDefinition, ScriptDomain, ScriptParameterId},
    };

    fn put(
        candidate: &mut ProjectCandidate,
        root: NodeId,
        node: NodeId,
        definition: ScriptDefinition,
    ) {
        if root == node {
            replace_script(candidate, node, definition);
        } else {
            script_binding_targets::edit_child(candidate, node, |_| definition.clone());
        }
    }

    fn physical_parameter(
        map: &synth_engine_v2::logical::LogicalNodeMap<'_>,
        namespace: synth_engine_v2::logical::ProjectNamespace,
        target: &ScriptBindingTarget,
    ) -> Result<synth_engine_v2::logical::LogicalScriptSource, String> {
        use synth_engine_v2::{
            ir::ParameterId, logical::LogicalNodeIdentity as CoreLogical, script::ParameterRead,
        };
        let ScriptBindingTarget::Parameter {
            address: ScriptParameterAddress::Script { node, parameter },
            layer,
            representation: ScriptParameterRepresentation::Physical,
        } = target
        else {
            return Err("this saved probe qualifies physical Script parameters only".to_owned());
        };
        let read = match layer {
            ModulationParameterLayer::Base => ParameterRead::Base,
            ModulationParameterLayer::Automated => ParameterRead::Automated,
            ModulationParameterLayer::PreviousResolved => ParameterRead::PreviousResolved,
        };
        map.parameter_source(
            CoreLogical::new(namespace, node.as_u64()).map_err(|e| e.to_string())?,
            ParameterId::new(parameter.as_u16()),
            read,
        )
        .map_err(|e| e.to_string())
    }

    #[test]
    fn reloaded_root_and_child_parameter_bindings_resolve_actual_local_ids_and_saved_values() {
        use synth_engine_v2::{
            ir::{
                ExecutionScope, GraphIr, IrNodeKind, NodeId as CoreNode, ParameterId, PortId,
                SignalDomain,
            },
            logical::{
                LogicalNodeIdentity as CoreLogical, LogicalNodeMap,
                ProjectNamespace as CoreNamespace,
            },
            node::AMPLIFIER_CONTROL,
            quantities::{Amplitude, ChannelLayout},
        };
        for provider_is_child in [false, true] {
            let f = script_binding_targets::binding_fixture();
            let (provider, consumer, name) = if provider_is_child {
                (f.child, f.root, "active")
            } else {
                (f.root, f.child, "b")
            };
            let mut candidate = f.document.candidate();
            let old = saved_script_definition(&candidate, provider);
            let key = ParameterKey::try_from(name.to_owned()).unwrap();
            let history = old.parameters().reserve([key.clone()]).unwrap();
            assert_eq!(history.get(&key), Some(ScriptParameterId::new(1)));
            let definition = ScriptDefinition::new(
                ScriptDomain::Control,
                format!("param {name} = 0.125 [-1, 2]\nout = {name}").into(),
                old.state(),
                ScriptParameterState::new(
                    history,
                    vec![ScriptStoredValue {
                        id: ScriptParameterId::new(1),
                        value: ScriptKnobValue::try_from(0.375).unwrap(),
                    }],
                )
                .unwrap(),
                ScriptBindingTable::empty(),
            );
            put(&mut candidate, f.root, provider, definition);
            let old = saved_script_definition(&candidate, consumer);
            let definition = ScriptDefinition::new(
                ScriptDomain::Control,
                "src p = alias.out\nout = p".to_owned().into(),
                old.state(),
                old.parameter_state().clone(),
                ScriptBindingTable::new(vec![ScriptBinding {
                    selector: ScriptModuleSelector::new(
                        ParameterKey::try_from("alias".to_owned()).unwrap(),
                        ScriptModuleInstance::new(1),
                        ParameterKey::try_from("out".to_owned()).unwrap(),
                    )
                    .unwrap(),
                    target: ScriptBindingTarget::Parameter {
                        address: ScriptParameterAddress::Script {
                            node: provider,
                            parameter: ScriptParameterId::new(1),
                        },
                        layer: ModulationParameterLayer::Base,
                        representation: ScriptParameterRepresentation::Physical,
                    },
                }])
                .unwrap(),
            );
            put(&mut candidate, f.root, consumer, definition);
            let document = candidate.validate(&f.assets).unwrap();
            let bytes = serde_json::to_vec(&document).unwrap();
            let document = serde_json::from_slice::<ProjectCandidate>(&bytes)
                .unwrap()
                .validate(&f.assets)
                .unwrap();
            let core_provider = CoreNode::new(10);
            let core_consumer = CoreNode::new(20);
            let (_, provider_program) =
                compile_saved_script_probe(&document, provider, core_provider).unwrap();
            assert_eq!(provider_program.parameters()[0].id, ParameterId::new(1));
            let source_graph = GraphIr::builder()
                .script(provider_program.clone(), ExecutionScope::Global)
                .build()
                .unwrap();
            let namespace =
                CoreNamespace::from_bytes(*document.data().allocation.namespace().as_bytes());
            let map = LogicalNodeMap::new(
                &source_graph,
                ChannelLayout::Mono,
                [(
                    CoreLogical::new(namespace, provider.as_u64()).unwrap(),
                    core_provider,
                )],
            )
            .unwrap();
            let (_, consumer_program) = compile_saved_script_probe_with_provider(
                &document,
                consumer,
                core_consumer,
                |target| physical_parameter(&map, namespace, target),
            )
            .unwrap();
            let one = CoreNode::new(30);
            let amp = CoreNode::new(40);
            let out = CoreNode::new(50);
            let graph = GraphIr::builder()
                .script(consumer_program, ExecutionScope::Global)
                .script(provider_program, ExecutionScope::Global)
                .node(
                    one,
                    IrNodeKind::Constant {
                        level: Amplitude::UNITY,
                    },
                    ExecutionScope::Global,
                )
                .node(amp, IrNodeKind::Amplifier, ExecutionScope::Global)
                .node(out, IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (one, PortId::FIRST),
                    (amp, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (core_consumer, PortId::FIRST),
                    (amp, AMPLIFIER_CONTROL),
                    SignalDomain::Control,
                )
                .connect(
                    (amp, PortId::FIRST),
                    (out, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .build()
                .unwrap();
            let plan = synth_engine_v2::compile::compile(
                &graph,
                &synth_engine_v2::compile::RenderConfig::new(
                    synth_engine_v2::profile::HostProfile::harness(
                        synth_engine_v2::quantities::SampleRate::new(48_000.0).unwrap(),
                        synth_engine_v2::time::FrameCount::new(512),
                        ChannelLayout::Mono,
                    )
                    .unwrap(),
                ),
            )
            .into_plan()
            .unwrap();
            script_parameter_values_conformance::assert_render(&plan, 0.375);
            assert_eq!(serde_json::to_vec(&document).unwrap(), bytes);
            // Unsupported descriptor normalization must retain a source diagnostic,
            // rather than silently selecting the physical path.
            let mut normalized = document.candidate();
            let old = saved_script_definition(&normalized, consumer);
            let mut row = old.bindings().rows()[0].clone();
            let ScriptBindingTarget::Parameter { representation, .. } = &mut row.target else {
                panic!("parameter fixture")
            };
            *representation = ScriptParameterRepresentation::NormalizedDescriptor;
            let changed = old
                .clone()
                .with_bindings(ScriptBindingTable::new(vec![row]).unwrap());
            put(&mut normalized, f.root, consumer, changed);
            let normalized = normalized.validate(&f.assets).unwrap();
            let error = compile_saved_script_probe_with_provider(
                &normalized,
                consumer,
                core_consumer,
                |target| physical_parameter(&map, namespace, target),
            )
            .unwrap_err();
            assert!(error.contains("physical Script parameters only"), "{error}");
            assert!(
                error.contains(&format!("Script {consumer}, source Some(Span")),
                "{error}"
            );
        }
    }
}

// Requested-graph conformance only: Scripts, native LFOs and output all run Global.
// This module is not a production compiler or an owner-scope/gain-stage lowerer.
mod saved_script_graph {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use synth_engine_v2::{
        compile::{RenderConfig, compile},
        ir::{
            ExecutionScope, GraphIr, IrNodeKind, NodeId as CoreNode, ParameterId, PortId,
            SignalDomain,
        },
        logical::{
            DerivedNodeIdentity, DerivedNodeRole, LogicalGraphIdentity,
            LogicalNodeIdentity as CoreLogical, LogicalNodeMap, LogicalScriptBinding,
            LogicalScriptSource, ProjectNamespace as CoreNamespace,
        },
        node::InstalledParameterDescription,
        plan::CompiledPlan,
        profile::HostProfile,
        quantities::{ChannelLayout, ParameterValue},
        script::{
            CanonicalScriptIdentity, ParameterRead, ScriptBinding as CoreBinding, ScriptChannel,
            ScriptDomain as CoreDomain, ScriptSource,
        },
        validate::{PortDirection, PortSpec},
    };
    use synth_project_v2::{
        mod_matrix::ModulationParameterLayer,
        script_bindings::{
            ScriptAudioChannel, ScriptAudioLayout, ScriptBindingError, ScriptBindingTarget,
            ScriptParameterAddress, ScriptParameterRepresentation,
        },
    };
    use synth_script_v2::{compile::SourceInput, span::Span, symbols::Context};

    #[derive(Debug, thiserror::Error)]
    enum Fault {
        #[error("graph {graph}: {reason}")]
        Graph {
            graph: GraphId,
            reason: &'static str,
        },
        #[error(
            "graph {graph}: authored processing order for {role:?} is unqualified in this graph oracle"
        )]
        Ordered { graph: GraphId, role: DspGraphRole },
        #[error("node {owner:?}, source {span:?}: {reason}")]
        Node {
            owner: LogicalNodeIdentity,
            span: Option<Span>,
            reason: String,
        },
        #[error("node {owner:?}: {error}")]
        Preparation {
            owner: LogicalNodeIdentity,
            error: SavedScriptProbeError,
        },
        #[error("node {owner:?}: {diagnostics:?}")]
        Script {
            owner: LogicalNodeIdentity,
            diagnostics: Vec<synth_script_v2::diag::Diagnostic>,
        },
        #[error("graph {graph}: {error}")]
        Associations {
            graph: GraphId,
            error: synth_engine_v2::logical::LogicalNodeMapError,
        },
        #[error("graph {graph}: structural cable {edge} is unqualified in this graph oracle")]
        Cable { graph: GraphId, edge: EdgeId },
        #[error("graph {graph}: {error}")]
        Ir {
            graph: GraphId,
            error: synth_engine_v2::ir::IrError,
        },
        #[error("graph {graph}: {error}")]
        Core {
            graph: GraphId,
            error: synth_engine_v2::diagnostics::CompileError,
            report: Box<synth_engine_v2::report::ResourceReport>,
            warnings: Box<Warnings>,
        },
    }
    struct InterfaceOnly(GraphIr);
    struct ActualGraph(GraphIr);
    #[derive(Debug)]
    struct SourceWarning {
        owner: LogicalNodeIdentity,
        diagnostic: synth_script_v2::diag::Diagnostic,
    }
    #[derive(Debug)]
    struct Warnings {
        core: Vec<synth_engine_v2::diagnostics::CompileWarning>,
        source: Vec<SourceWarning>,
    }
    #[derive(Debug)]
    struct AdmittedGraph {
        plan: CompiledPlan,
        derived: Vec<(CoreNode, DerivedNodeIdentity)>,
        report: synth_engine_v2::report::ResourceReport,
        warnings: Warnings,
    }
    #[derive(Debug, PartialEq)]
    struct Interface<'a> {
        identity: Option<CanonicalScriptIdentity>,
        domain: CoreDomain,
        rate: synth_engine_v2::quantities::SampleRate,
        outputs: Vec<PortSpec>,
        // Extra bits make signed-zero comparison exact; these are representation internals.
        parameters: Vec<(
            ParameterId,
            InstalledParameterDescription<'a>,
            u32,
            Option<u32>,
        )>,
    }
    fn interface<'a>(
        graph: &'a GraphIr,
        node: CoreNode,
        layout: ChannelLayout,
    ) -> Option<Interface<'a>> {
        let installed = graph.node(node)?;
        let program = graph
            .scripts()
            .iter()
            .find(|program| program.node() == node)?;
        let parameters = program
            .parameters()
            .iter()
            .map(|parameter| {
                let description = graph.parameter_description(node, parameter.id)?;
                Some((
                    parameter.id,
                    description,
                    description.declaration().default.as_f32().to_bits(),
                    description
                        .script_initial()
                        .map(|value| value.as_f32().to_bits()),
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Interface {
            identity: program.canonical_identity(),
            domain: program.domain(),
            rate: program.rate(),
            outputs: graph
                .ports_of(installed.kind(), layout)
                .into_iter()
                .filter(|port| port.direction() == PortDirection::Output)
                .collect(),
            parameters,
        })
    }
    fn unsupported(definition: &NodeDefinition) -> Option<&'static str> {
        match definition {
            NodeDefinition::Script(_) | NodeDefinition::Lfo(_) => None,
            NodeDefinition::Oscillator(_) => Some("oscillator"),
            NodeDefinition::Amplifier(_) => Some("amplifier"),
            NodeDefinition::Sampler(_) => Some("sampler"),
            NodeDefinition::ModMatrix(_) => Some("ModMatrix and owned child execution"),
            NodeDefinition::LevelMeter(_) => Some("authored observation"),
            NodeDefinition::Oscilloscope(_) => Some("authored observation"),
            NodeDefinition::SignalMonitor(_) => Some("authored observation"),
            NodeDefinition::SpectrumAnalyzer(_) => Some("authored observation"),
            NodeDefinition::AudioInput(_) => Some("audio input"),
            NodeDefinition::Chorus(_) => Some("chorus"),
            NodeDefinition::Compressor(_) => Some("compressor"),
            NodeDefinition::Delay(_) => Some("delay"),
            NodeDefinition::Waveshaper(_) => Some("waveshaper"),
            NodeDefinition::Phaser(_) => Some("phaser"),
            NodeDefinition::Univibe(_) => Some("univibe"),
            NodeDefinition::Flanger(_) => Some("flanger"),
            NodeDefinition::EnsembleChorus(_) => Some("ensemble chorus"),
            NodeDefinition::TransientShaper(_) => Some("transient shaper"),
            NodeDefinition::CrossoverSplitter(_) => Some("crossover splitter"),
            NodeDefinition::FrequencyShifter(_) => Some("frequency shifter"),
            NodeDefinition::ModalResonator(_) => Some("modal resonator"),
            NodeDefinition::BbdDelay(_) => Some("BBD delay"),
            NodeDefinition::ReverseGateReverb(_) => Some("reverse gate reverb"),
            NodeDefinition::GranularFx(_) => Some("granular FX"),
            NodeDefinition::ShimmerReverb(_) => Some("shimmer reverb"),
            NodeDefinition::Vocoder(_) => Some("vocoder"),
            NodeDefinition::SubOscillator(_) => Some("sub oscillator"),
            NodeDefinition::AdditiveOsc(_) => Some("additive osc"),
            NodeDefinition::AmFormant(_) => Some("am formant"),
            NodeDefinition::MechanicalNoise(_) => Some("mechanical noise"),
            NodeDefinition::RingMod(_) => Some("ring mod"),
            NodeDefinition::LadderFilter(_) => Some("ladder filter"),
            NodeDefinition::FormantFilter(_) => Some("formant filter"),
            NodeDefinition::BodyResonance(_) => Some("body resonance"),
            NodeDefinition::EnvelopeFollower(_) => Some("envelope follower"),
            NodeDefinition::DriftGenerator(_) => Some("drift generator"),
            NodeDefinition::BeatDetector(_) => Some("beat detector"),
            NodeDefinition::ChaoticOsc(_) => Some("chaotic osc"),
            NodeDefinition::Convolver(_) => Some("convolver"),
            NodeDefinition::Euclidean(_) => Some("euclidean"),
            NodeDefinition::Fof(_) => Some("fof"),
            NodeDefinition::Fooglers(_) => Some("fooglers"),
            NodeDefinition::FractalOsc(_) => Some("fractal osc"),
            NodeDefinition::GranularOsc(_) => Some("granular osc"),
            NodeDefinition::KeyboardPanner(_) => Some("keyboard panner"),
            NodeDefinition::KineticModulator(_) => Some("kinetic modulator"),
            NodeDefinition::LaSynth(_) => Some("la synth"),
            NodeDefinition::MathOscillator(_) => Some("math oscillator"),
            NodeDefinition::PadSynth(_) => Some("pad synth"),
            NodeDefinition::PhaseVocoder(_) => Some("phase vocoder"),
            NodeDefinition::PitchTracker(_) => Some("pitch tracker"),
            NodeDefinition::RandomGates(_) => Some("random gates"),
            NodeDefinition::SidOscillator(_) => Some("sid oscillator"),
            NodeDefinition::SpatialPanner(_) => Some("spatial panner"),
            NodeDefinition::SpectralBlur(_) => Some("spectral blur"),
            NodeDefinition::TuringMachine(_) => Some("turing machine"),
            NodeDefinition::VectorMixer(_) => Some("vector mixer"),
            NodeDefinition::VocalTract(_) => Some("vocal tract"),
            NodeDefinition::VoiceSynth(_) => Some("voice synth"),
            NodeDefinition::MidSide(_) => Some("mid/side"),
            NodeDefinition::TiltEq(_) => Some("tilt EQ"),
            NodeDefinition::Distortion(_) => Some("distortion"),
            NodeDefinition::Envelope(_) => Some("envelope"),
            NodeDefinition::Eq(_) => Some("EQ"),
            NodeDefinition::Filter(_) => Some("filter"),
            NodeDefinition::Limiter(_) => Some("limiter"),
            NodeDefinition::Mixer(_) => Some("mixer"),
            NodeDefinition::Mseg(_) => Some("MSEG"),
            NodeDefinition::Noise(_) => Some("noise"),
            NodeDefinition::Reverb(_) => Some("reverb"),
            NodeDefinition::StereoOutput(_) => Some("stereo output"),
            NodeDefinition::WavetableOscillator(_) => Some("wavetable oscillator"),
        }
    }
    fn native_kind(
        document: &ProjectDocument,
        node: &GraphNode,
    ) -> Result<Option<IrNodeKind>, Fault> {
        if let Some(kind) = unsupported(&node.definition) {
            return Err(node_fault(
                document,
                node.id,
                None,
                format!("{kind} execution is unqualified in this graph oracle"),
            ));
        }
        let NodeDefinition::Lfo(lfo) = &node.definition else {
            return Ok(None);
        };
        if lfo.tempo_sync {
            return Err(node_fault(
                document,
                node.id,
                None,
                "tempo-synced LFO execution is unqualified",
            ));
        }
        if lfo.retrigger {
            return Err(node_fault(
                document,
                node.id,
                None,
                "retrigger-enabled LFO execution is unqualified",
            ));
        }
        use synth_engine_v2::ir::{LfoPolarity, LfoWaveform as Core};
        use synth_engine_v2::quantities::{
            Hertz as EngineHertz, NormalizedValue as EngineNormalized, PhaseOffset,
        };
        use synth_project_v2::choices::LfoWaveform as Saved;
        let waveform = match lfo.waveform {
            Saved::Sine => Core::Sine,
            Saved::Triangle => Core::Triangle,
            Saved::Sawtooth => Core::Sawtooth,
            Saved::Square => Core::Square,
            Saved::SampleAndHold | Saved::SmoothRandom => {
                return Err(node_fault(
                    document,
                    node.id,
                    None,
                    "random LFO seed execution is unqualified",
                ));
            }
        };
        let unit = |error| node_fault(document, node.id, None, error);
        let quantity = |error| node_fault(document, node.id, None, error);
        Ok(Some(IrNodeKind::Lfo {
            restart_on_assignment: false,
            waveform,
            rate: EngineHertz::new(lfo.rate.as_hertz().as_f32()).map_err(unit)?,
            depth: EngineNormalized::new(lfo.depth.as_normalized().as_f32()).map_err(unit)?,
            phase_offset: PhaseOffset::new(lfo.phase.as_f32()).map_err(quantity)?,
            polarity: LfoPolarity::Bipolar,
            tempo_sync: None,
            seed: None,
        }))
    }
    // Closed canonical key translation. Core display names and declaration positions
    // are discovery metadata and never resolve an authored native address.
    fn native_parameter(
        document: &ProjectDocument,
        node: NodeId,
        map: &LogicalNodeMap<'_>,
        key: &ParameterKey,
    ) -> Result<ParameterId, String> {
        use synth_engine_v2::ir::parameters;
        let installed = map
            .node(logical(document, node))
            .map_err(|error| error.to_string())?;
        match (installed.kind(), key.as_str()) {
            (IrNodeKind::Lfo { .. }, "rate") => Ok(parameters::LFO_RATE),
            (IrNodeKind::Lfo { .. }, "depth") => Ok(parameters::LFO_DEPTH),
            _ => Err(format!("unqualified native parameter key {key:?}")),
        }
    }
    fn logical(document: &ProjectDocument, node: NodeId) -> CoreLogical {
        CoreLogical::new(
            CoreNamespace::from_bytes(*document.data().allocation.namespace().as_bytes()),
            node.as_u64(),
        )
        .unwrap()
    }
    fn node_fault(
        document: &ProjectDocument,
        node: NodeId,
        span: Option<Span>,
        reason: impl ToString,
    ) -> Fault {
        Fault::Node {
            owner: LogicalNodeIdentity::new(document.data().allocation.namespace(), node),
            span,
            reason: reason.to_string(),
        }
    }
    fn resolve(
        document: &ProjectDocument,
        map: &LogicalNodeMap<'_>,
        target: &ScriptBindingTarget,
    ) -> Result<Option<LogicalScriptSource>, String> {
        let port = |key: &PortKey| {
            if key.as_str() == "out" {
                Ok(PortId::FIRST)
            } else {
                Err(format!("unqualified Script output key {key:?}"))
            }
        };
        let result = match target {
            ScriptBindingTarget::Constant(_) => return Ok(None),
            ScriptBindingTarget::Signal { node, port: key } => {
                map.control_source(logical(document, *node), port(key)?)
            }
            ScriptBindingTarget::AudioSignal {
                node,
                port: key,
                layout,
                channel,
            } => {
                let layout = match layout {
                    ScriptAudioLayout::Mono => ChannelLayout::Mono,
                    ScriptAudioLayout::Stereo => ChannelLayout::Stereo,
                };
                let channel = match channel {
                    ScriptAudioChannel::Mono | ScriptAudioChannel::Left => ScriptChannel::Left,
                    ScriptAudioChannel::Right => ScriptChannel::Right,
                };
                map.audio_source(logical(document, *node), port(key)?, layout, channel)
            }
            ScriptBindingTarget::Parameter {
                address,
                layer,
                representation,
            } => {
                if *representation != ScriptParameterRepresentation::Physical {
                    return Err(
                        "descriptor normalization is unqualified in this graph oracle".to_owned(),
                    );
                }
                let (node, parameter) = match address {
                    ScriptParameterAddress::Script { node, parameter } => {
                        (*node, ParameterId::new(parameter.as_u16()))
                    }
                    ScriptParameterAddress::Native { node, parameter } => {
                        (*node, native_parameter(document, *node, map, parameter)?)
                    }
                };
                let read = match layer {
                    ModulationParameterLayer::Base => ParameterRead::Base,
                    ModulationParameterLayer::Automated => ParameterRead::Automated,
                    ModulationParameterLayer::PreviousResolved => ParameterRead::PreviousResolved,
                };
                map.parameter_source(logical(document, node), parameter, read)
            }
        };
        result.map(Some).map_err(|error| error.to_string())
    }
    fn address_table(
        graph: &GraphDefinition,
        rows: &[(NodeId, CoreNode)],
        output: CoreNode,
    ) -> Result<BTreeMap<NodeId, CoreNode>, Fault> {
        let fault = |reason| Fault::Graph {
            graph: graph.id,
            reason,
        };
        let mut table = BTreeMap::new();
        let mut slots = BTreeSet::new();
        for &(node, compact) in rows {
            if !graph.nodes.iter().any(|installed| installed.id == node) {
                return Err(fault("extra compact association outside requested graph"));
            }
            if table.insert(node, compact).is_some() {
                return Err(fault("duplicate canonical node association"));
            }
            if compact == output {
                return Err(fault(
                    "renderer output collides with an authored node address",
                ));
            }
            if !slots.insert(compact) {
                return Err(fault("duplicate compact node association"));
            }
        }
        if graph.nodes.iter().any(|node| !table.contains_key(&node.id)) {
            return Err(fault("missing compact node association"));
        }
        Ok(table)
    }
    fn admit(
        graph: GraphId,
        ir: ActualGraph,
        profile: HostProfile,
        source: Vec<SourceWarning>,
    ) -> Result<AdmittedGraph, Fault> {
        let derived =
            ir.0.nodes()
                .iter()
                .filter_map(|node| {
                    node.derived_identity()
                        .map(|identity| (node.id(), identity))
                })
                .collect();
        let outcome = compile(&ir.0, &RenderConfig::new(profile));
        let report = outcome.report().clone();
        let warnings = Warnings {
            core: outcome.warnings().to_vec(),
            source,
        };
        match outcome.into_plan() {
            Ok(plan) => Ok(AdmittedGraph {
                plan,
                derived,
                report,
                warnings,
            }),
            Err(error) => Err(Fault::Core {
                graph,
                error,
                report: Box::new(report),
                warnings: Box::new(warnings),
            }),
        }
    }
    fn prepare(
        document: &ProjectDocument,
        graph_id: GraphId,
        rows: &[(NodeId, CoreNode)],
        output: CoreNode,
        profile: HostProfile,
    ) -> Result<AdmittedGraph, Fault> {
        let capture = document.dsp_graph_capture(graph_id).ok_or(Fault::Graph {
            graph: graph_id,
            reason: "requested graph is not captured",
        })?;
        if capture.processing_order().is_some() {
            return Err(Fault::Ordered {
                graph: graph_id,
                role: capture.role(),
            });
        }
        let graph = capture.graph();
        let table = address_table(graph, rows, output)?;
        if let Some(edge) = graph.edges.first() {
            return Err(Fault::Cable {
                graph: graph_id,
                edge: edge.id,
            });
        }
        if graph.nodes.is_empty() && graph.output.is_none() {
            return admit(graph_id, ActualGraph(GraphIr::empty()), profile, vec![]);
        }
        let endpoint = graph.output.as_ref().ok_or(Fault::Graph {
            graph: graph_id,
            reason: "nonempty graph has no explicit output",
        })?;
        if endpoint.port.as_str() != "out" {
            return Err(node_fault(
                document,
                endpoint.node,
                None,
                "unqualified Script graph output key",
            ));
        }
        let rate = profile.capabilities().sample_rate();
        let layout = profile.capabilities().channel_layout();
        let mut prepared = BTreeMap::new();
        let mut native = BTreeMap::new();
        for node in &graph.nodes {
            if let Some(kind) = native_kind(document, node)? {
                native.insert(node.id, kind);
                continue;
            }
            let capture = prepare_saved_script_probe(document, node.id, table[&node.id], rate)
                .map_err(|error| Fault::Preparation {
                    owner: LogicalNodeIdentity::new(
                        document.data().allocation.namespace(),
                        node.id,
                    ),
                    error,
                })?;
            for input in capture.source.inputs() {
                if !matches!(
                    input,
                    SourceInput::Module { .. }
                        | SourceInput::LocalParam(_)
                        | SourceInput::Context(Context::Sr | Context::Cr | Context::FirstSample)
                ) {
                    return Err(node_fault(
                        document,
                        node.id,
                        capture.source.input_span(input),
                        format!("intrinsic provider is unqualified: {input:?}"),
                    ));
                }
            }
            prepared.insert(node.id, capture);
        }
        // Scratch programs supply only fixed metadata. This graph is never admitted.
        let mut source_builder = GraphIr::builder();
        for (&node, &kind) in &native {
            source_builder = source_builder.logical_node(
                table[&node],
                logical(document, node),
                kind,
                ExecutionScope::Global,
            );
        }
        for (&node, capture) in &prepared {
            let scratch: Vec<_> = capture
                .source
                .inputs()
                .iter()
                .filter(|input| matches!(input, SourceInput::Module { .. }))
                .map(|input| CoreBinding {
                    input: input.clone(),
                    source: ScriptSource::Constant(ParameterValue::new(0.0).unwrap()),
                })
                .collect();
            let program = capture
                .source
                .clone()
                .bind(&mut capture.identity.clone(), &scratch)
                .map_err(|diagnostics| Fault::Script {
                    owner: LogicalNodeIdentity::new(document.data().allocation.namespace(), node),
                    diagnostics,
                })?;
            let program =
                apply_saved_script_values(capture.definition, program).map_err(|error| {
                    Fault::Preparation {
                        owner: LogicalNodeIdentity::new(
                            document.data().allocation.namespace(),
                            node,
                        ),
                        error,
                    }
                })?;
            source_builder = source_builder.script(program, ExecutionScope::Global);
        }
        let interfaces = InterfaceOnly(source_builder.build().map_err(|error| Fault::Ir {
            graph: graph_id,
            error,
        })?);
        let associations = rows
            .iter()
            .map(|&(node, compact)| (logical(document, node), compact));
        let map = LogicalNodeMap::new(&interfaces.0, layout, associations).map_err(|error| {
            Fault::Associations {
                graph: graph_id,
                error,
            }
        })?;
        // Build a distinct graph solely from fully resolved actual programs.
        let mut final_builder = GraphIr::builder();
        for (&node, &kind) in &native {
            final_builder = final_builder.logical_node(
                table[&node],
                logical(document, node),
                kind,
                ExecutionScope::Global,
            );
        }
        let mut source_warnings = Vec::new();
        for (&node, capture) in &prepared {
            for row in capture.definition.bindings().rows() {
                let input = SourceInput::Module {
                    module: row.selector.module().as_str().to_owned(),
                    instance: row.selector.instance().as_u32(),
                    member: row.selector.member().as_str().to_owned(),
                };
                resolve(document, &map, &row.target).map_err(|error| {
                    node_fault(
                        document,
                        node,
                        capture.source.input_span(&input),
                        format!("{:?}: {error}", row.selector),
                    )
                })?;
            }
            let active = capture
                .definition
                .bindings()
                .resolve_compiled_modules(capture.source.inputs())
                .map_err(|error| {
                    let span = match &error {
                        ScriptBindingError::MissingSelector { selector } => {
                            capture.source.input_span(&SourceInput::Module {
                                module: selector.module().as_str().to_owned(),
                                instance: selector.instance().as_u32(),
                                member: selector.member().as_str().to_owned(),
                            })
                        }
                        _ => None,
                    };
                    node_fault(document, node, span, error)
                })?;
            let mut constants = Vec::new();
            let mut bindings = Vec::new();
            for row in active {
                match row.target {
                    ScriptBindingTarget::Constant(value) => constants.push(CoreBinding {
                        input: row.input.clone(),
                        source: ScriptSource::Constant(
                            ParameterValue::new(value.as_f32()).unwrap(),
                        ),
                    }),
                    target => {
                        let source = resolve(document, &map, target)
                            .map_err(|error| {
                                node_fault(
                                    document,
                                    node,
                                    capture.source.input_span(row.input),
                                    error,
                                )
                            })?
                            .ok_or_else(|| {
                                node_fault(
                                    document,
                                    node,
                                    capture.source.input_span(row.input),
                                    "nonconstant target lost its logical source",
                                )
                            })?;
                        bindings.push(LogicalScriptBinding {
                            input: row.input.clone(),
                            source,
                        });
                    }
                }
            }
            let program = capture
                .source
                .clone()
                .bind_with_logical(&mut capture.identity.clone(), &constants, &bindings)
                .map_err(|diagnostics| Fault::Script {
                    owner: LogicalNodeIdentity::new(document.data().allocation.namespace(), node),
                    diagnostics,
                })?;
            let program =
                apply_saved_script_values(capture.definition, program).map_err(|error| {
                    Fault::Preparation {
                        owner: LogicalNodeIdentity::new(
                            document.data().allocation.namespace(),
                            node,
                        ),
                        error,
                    }
                })?;
            source_warnings.extend(program.warnings().iter().cloned().map(|diagnostic| {
                SourceWarning {
                    owner: LogicalNodeIdentity::new(document.data().allocation.namespace(), node),
                    diagnostic,
                }
            }));
            final_builder = final_builder.script(program, ExecutionScope::Global);
        }
        let out = table.get(&endpoint.node).copied().ok_or(Fault::Graph {
            graph: graph_id,
            reason: "output is not a requested root node",
        })?;
        let capture = prepared.get(&endpoint.node).ok_or(Fault::Graph {
            graph: graph_id,
            reason: "standalone audio graph output is not a prepared audio Script",
        })?;
        if !matches!(capture.source.domain(), CoreDomain::Audio(_)) {
            return Err(node_fault(
                document,
                endpoint.node,
                None,
                "standalone audio graph output is not audio",
            ));
        }
        let graph_owner = LogicalGraphIdentity::new(
            CoreNamespace::from_bytes(*document.data().allocation.namespace().as_bytes()),
            graph_id.as_u64(),
        )
        .unwrap();
        let output_identity =
            DerivedNodeIdentity::new(DerivedNodeRole::GraphOutput { owner: graph_owner }).unwrap();
        let final_graph = final_builder
            .derived_node(
                output,
                output_identity,
                IrNodeKind::Output,
                ExecutionScope::Global,
            )
            .connect(
                (out, PortId::FIRST),
                (output, PortId::FIRST),
                SignalDomain::Audio,
            )
            .build()
            .map_err(|error| Fault::Ir {
                graph: graph_id,
                error,
            })?;
        for (&node, &compact) in &table {
            if native.contains_key(&node) {
                if interfaces.0.node(compact) != final_graph.node(compact) {
                    return Err(Fault::Graph {
                        graph: graph_id,
                        reason: "interface and actual native nodes disagree",
                    });
                }
                continue;
            }
            match (
                interface(&interfaces.0, compact, layout),
                interface(&final_graph, compact, layout),
            ) {
                (Some(before), Some(after)) if before == after => {}
                _ => {
                    return Err(Fault::Graph {
                        graph: graph_id,
                        reason: "scratch and actual Script interfaces disagree",
                    });
                }
            }
        }
        admit(graph_id, ActualGraph(final_graph), profile, source_warnings)
    }
    use synth_engine_v2::time::FrameCount;
    use synth_project_v2::{
        script_bindings::{
            ScriptBinding, ScriptBindingConstant, ScriptBindingTable, ScriptModuleInstance,
            ScriptModuleSelector,
        },
        script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
        scripts::{ScriptDefinition, ScriptDomain, ScriptParameterHistory, ScriptParameterId},
    };

    struct Fixture {
        document: ProjectDocument,
        assets: CanonicalAssets,
        graph: GraphId,
    }
    fn fixture_with<T>(
        make: impl FnOnce(&mut AllocationBatch) -> (GraphDefinition, T),
    ) -> (Fixture, T) {
        let (mut candidate, assets) = super::fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let (graph, result) = make(&mut batch);
        let id = graph.id;
        let template = &candidate.instruments[0];
        let instrument = InstrumentInstance {
            id: mint(&mut batch),
            name: "Graph oracle fixture".to_owned(),
            description: "Global graph-content oracle only".to_owned(),
            category: template.category,
            color: template.color,
            performance: template.performance.clone(),
            trim: template.trim,
            patch: PatchDefinition {
                id: mint(&mut batch),
                metadata: template.patch.metadata.clone(),
                graph,
                output_trim: template.patch.output_trim,
            },
            channel: ChannelStrip {
                id: mint(&mut batch),
                mix: template.channel.mix.clone(),
                inserts: GraphDefinition {
                    id: mint(&mut batch),
                    nodes: vec![],
                    edges: vec![],
                    output: None,
                },
                insert_order: vec![],
            },
        };
        candidate.instruments.push(instrument);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (
            Fixture {
                document: candidate.validate(&assets).unwrap(),
                assets,
                graph: id,
            },
            result,
        )
    }
    fn definition(
        batch: &mut AllocationBatch,
        domain: ScriptDomain,
        text: &str,
        keys: &[&str],
        values: &[(u16, f32)],
        rows: Vec<ScriptBinding>,
    ) -> ScriptDefinition {
        let history = ScriptParameterHistory::empty()
            .reserve(keys.iter().map(|name| key(name)))
            .unwrap();
        ScriptDefinition::new(
            domain,
            text.to_owned().into(),
            mint(batch),
            ScriptParameterState::new(
                history,
                values
                    .iter()
                    .map(|&(id, value)| ScriptStoredValue {
                        id: ScriptParameterId::new(id),
                        value: ScriptKnobValue::try_from(value).unwrap(),
                    })
                    .collect(),
            )
            .unwrap(),
            ScriptBindingTable::new(rows).unwrap(),
        )
    }
    fn row(alias: &str, target: ScriptBindingTarget) -> ScriptBinding {
        ScriptBinding {
            selector: ScriptModuleSelector::new(
                key(alias),
                ScriptModuleInstance::new(1),
                key("out"),
            )
            .unwrap(),
            target,
        }
    }
    fn node(id: NodeId, definition: ScriptDefinition) -> GraphNode {
        GraphNode {
            id,
            description: "Same display label".to_owned(),
            definition: NodeDefinition::Script(definition),
        }
    }
    fn parameter(target: NodeId, read: ModulationParameterLayer) -> ScriptBindingTarget {
        ScriptBindingTarget::Parameter {
            address: ScriptParameterAddress::Script {
                node: target,
                parameter: ScriptParameterId::new(1),
            },
            layer: read,
            representation: ScriptParameterRepresentation::Physical,
        }
    }
    fn full_fixture() -> (Fixture, (NodeId, NodeId, NodeId)) {
        fixture_with(|batch| {
            let graph = mint(batch);
            let control = mint(batch);
            let audio = mint(batch);
            let sink = mint(batch);
            let controls = definition(
                batch,
                ScriptDomain::Control,
                "param knob = 0.125 [0, 1]\nout = knob",
                &["retired", "knob"],
                &[(0, -42.5), (1, 0.375)],
                vec![],
            );
            let audio_source = definition(
                batch,
                ScriptDomain::AudioStereo,
                "out.left = accum(0.0009765625)\nout.right = -accum(0.0009765625)",
                &[],
                &[],
                vec![],
            );
            let sink_definition = definition(
                batch,
                ScriptDomain::AudioStereo,
                "src c = pulse.out\nsrc l = left.out\nsrc r = right.out\nsrc p = knob.out\nsrc k = offset.out\nsrc unused = ghost.out\nout.left = l + c + p + k\nout.right = r - c - p - k",
                &[],
                &[],
                vec![
                    row(
                        "pulse",
                        ScriptBindingTarget::Signal {
                            node: control,
                            port: port("out"),
                        },
                    ),
                    row(
                        "left",
                        ScriptBindingTarget::AudioSignal {
                            node: audio,
                            port: port("out"),
                            layout: ScriptAudioLayout::Stereo,
                            channel: ScriptAudioChannel::Left,
                        },
                    ),
                    row(
                        "right",
                        ScriptBindingTarget::AudioSignal {
                            node: audio,
                            port: port("out"),
                            layout: ScriptAudioLayout::Stereo,
                            channel: ScriptAudioChannel::Right,
                        },
                    ),
                    row("knob", parameter(control, ModulationParameterLayer::Base)),
                    row(
                        "offset",
                        ScriptBindingTarget::Constant(
                            ScriptBindingConstant::try_from(0.125).unwrap(),
                        ),
                    ),
                ],
            );
            (
                GraphDefinition {
                    id: graph,
                    nodes: vec![
                        node(sink, sink_definition),
                        node(audio, audio_source),
                        node(control, controls),
                    ],
                    edges: vec![],
                    output: Some(GraphEndpoint {
                        node: sink,
                        port: port("out"),
                    }),
                },
                (control, audio, sink),
            )
        })
    }
    fn single(domain: ScriptDomain, source: &str) -> (Fixture, NodeId) {
        fixture_with(|batch| {
            let graph = mint(batch);
            let id = mint(batch);
            let value = definition(batch, domain, source, &[], &[], vec![]);
            (
                GraphDefinition {
                    id: graph,
                    nodes: vec![node(id, value)],
                    edges: vec![],
                    output: Some(GraphEndpoint {
                        node: id,
                        port: port("out"),
                    }),
                },
                id,
            )
        })
    }
    fn profile(rate: f32, layout: ChannelLayout) -> HostProfile {
        HostProfile::harness(
            synth_engine_v2::quantities::SampleRate::new(rate).unwrap(),
            FrameCount::new(512),
            layout,
        )
        .unwrap()
    }
    fn graph_mut(candidate: &mut ProjectCandidate, id: GraphId) -> &mut GraphDefinition {
        &mut candidate
            .instruments
            .iter_mut()
            .find(|instance| instance.patch.graph.id == id)
            .unwrap()
            .patch
            .graph
    }
    fn change_script(
        candidate: &mut ProjectCandidate,
        graph: GraphId,
        id: NodeId,
        edit: impl FnOnce(&ScriptDefinition) -> ScriptDefinition,
    ) {
        let entry = graph_mut(candidate, graph)
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .unwrap();
        let NodeDefinition::Script(old) = &entry.definition else {
            panic!("Script fixture")
        };
        entry.definition = NodeDefinition::Script(edit(old));
    }
    fn reload(fixture: &Fixture, candidate: ProjectCandidate) -> ProjectDocument {
        let validated = candidate.validate(&fixture.assets).unwrap();
        serde_json::from_slice::<ProjectCandidate>(&serde_json::to_vec(&validated).unwrap())
            .unwrap()
            .validate(&fixture.assets)
            .unwrap()
    }
    fn render(plan: &CompiledPlan, blocks: &[usize]) -> Vec<u32> {
        use synth_engine_v2::{
            render::{AudioBlockMut, Renderer, TimedEvents},
            stream::StreamControl,
            time::{PlanPosition, SampleTime, StreamAnchor},
        };
        let (_, mut renderer) = StreamControl::open(
            plan.clone(),
            StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
        )
        .unwrap();
        let layout = plan.channel_layout();
        let mut actual = Vec::new();
        for &frames in blocks {
            let mut samples = vec![0.0; frames * layout.channels()];
            renderer
                .render(
                    AudioBlockMut::new(&mut samples, frames, layout).unwrap(),
                    TimedEvents::EMPTY,
                )
                .unwrap();
            actual.extend(samples.into_iter().map(f32::to_bits));
        }
        actual
    }
    fn partitions(plan: &CompiledPlan, expected: &[u32]) {
        for blocks in [vec![256], vec![7, 59, 1, 128, 61], vec![1; 256]] {
            assert_eq!(render(plan, &blocks), expected);
        }
    }

    #[test]
    fn reloaded_whole_script_graph_uses_actual_bindings_at_two_rates_and_arbitrary_compact_addresses()
     {
        let (f, (control, audio, sink)) = full_fixture();
        let expected: Vec<_> = (0..256_u16)
            .flat_map(|frame| {
                if frame < 64 {
                    [0_u32, 0]
                } else {
                    let value = f32::from(frame - 64 + 1) / 1024.0 + 0.875;
                    [value.to_bits(), (-value).to_bits()]
                }
            })
            .collect();
        for extra in [false, true] {
            let mut candidate = f.document.candidate();
            graph_mut(&mut candidate, f.graph).nodes.reverse();
            let extra_node = if extra {
                let authority = AllocationAuthority::open(candidate.allocation.clone());
                let mut batch = authority.begin();
                let id = mint(&mut batch);
                let value = definition(
                    &mut batch,
                    ScriptDomain::Control,
                    "out = -0.25",
                    &[],
                    &[],
                    vec![],
                );
                graph_mut(&mut candidate, f.graph)
                    .nodes
                    .insert(0, node(id, value));
                candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
                Some(id)
            } else {
                None
            };
            let document = reload(&f, candidate);
            let before = serde_json::to_vec(&document).unwrap();
            for rate in [48_000.0, 96_000.0] {
                for [c, a, s] in [[10, 20, 30], [0, 73, u32::MAX]] {
                    let mut rows = vec![
                        (sink, CoreNode::new(s)),
                        (control, CoreNode::new(c)),
                        (audio, CoreNode::new(a)),
                    ];
                    if let Some(id) = extra_node {
                        rows.insert(0, (id, CoreNode::new(45)));
                    }
                    let plan = prepare(
                        &document,
                        f.graph,
                        &rows,
                        CoreNode::new(44),
                        profile(rate, ChannelLayout::Stereo),
                    )
                    .unwrap();
                    assert_eq!(
                        plan.plan.sample_rate(),
                        profile(rate, ChannelLayout::Stereo)
                            .capabilities()
                            .sample_rate()
                    );
                    let actual: BTreeSet<_> = plan
                        .plan
                        .prepared_scripts()
                        .iter()
                        .map(|program| program.canonical_identity().unwrap().node())
                        .collect();
                    let expected_nodes: BTreeSet<_> =
                        rows.iter().map(|&(id, _)| logical(&document, id)).collect();
                    assert_eq!(actual, expected_nodes);
                    assert_eq!(plan.plan.prepared_scripts().len(), rows.len());
                    let expected_output = DerivedNodeIdentity::new(DerivedNodeRole::GraphOutput {
                        owner: LogicalGraphIdentity::new(
                            CoreNamespace::from_bytes(
                                *document.data().allocation.namespace().as_bytes(),
                            ),
                            f.graph.as_u64(),
                        )
                        .unwrap(),
                    })
                    .unwrap();
                    assert_eq!(plan.derived, vec![(CoreNode::new(44), expected_output)]);
                    partitions(&plan.plan, &expected);
                    assert_eq!(serde_json::to_vec(&document).unwrap(), before);
                }
            }
        }
    }

    #[test]
    fn actual_profile_intrinsics_first_sample_and_mono_duplication_are_callback_independent() {
        let (f, id) = single(
            ScriptDomain::AudioMono,
            "out = sr / 384000 + cr / 6000 + first_sample / 8",
        );
        for rate in [48_000.0, 96_000.0] {
            for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
                let plan = prepare(
                    &f.document,
                    f.graph,
                    &[(id, CoreNode::new(17))],
                    CoreNode::new(18),
                    profile(rate, layout),
                )
                .unwrap();
                let expected: Vec<_> = (0..256)
                    .flat_map(|frame| {
                        std::iter::repeat_n(
                            if frame < 64 {
                                0_u32
                            } else if frame == 64 {
                                (rate / 192000.0 + 0.125_f32).to_bits()
                            } else {
                                (rate / 192000.0).to_bits()
                            },
                            layout.channels(),
                        )
                    })
                    .collect();
                assert_eq!(
                    plan.report.rows().len(),
                    synth_engine_v2::report::ResourceField::COUNT
                );
                assert!(plan.warnings.source.is_empty());
                let widens = plan.warnings.core.iter().any(|warning| {
                    matches!(
                        warning,
                        synth_engine_v2::diagnostics::CompileWarning::ConversionInserted {
                            conversion: synth_engine_v2::validate::Conversion::MonoToStereo,
                            ..
                        }
                    )
                });
                assert_eq!(widens, layout == ChannelLayout::Stereo);
                partitions(&plan.plan, &expected);
            }
        }
    }

    #[test]
    fn self_previous_and_cross_parameter_reads_do_not_need_topological_program_order() {
        for self_read in [false, true] {
            let (f, (a, b)) = fixture_with(|batch| {
                let graph = mint(batch);
                let a = mint(batch);
                let b = mint(batch);
                let a_definition = definition(
                    batch,
                    ScriptDomain::AudioMono,
                    "param knob = 0.125 [0, 1]\nsrc p = alias.out\nout = p",
                    &["retired", "knob"],
                    &[(1, 0.25)],
                    vec![row(
                        "alias",
                        parameter(
                            if self_read { a } else { b },
                            if self_read {
                                ModulationParameterLayer::PreviousResolved
                            } else {
                                ModulationParameterLayer::Base
                            },
                        ),
                    )],
                );
                let b_definition = definition(
                    batch,
                    ScriptDomain::AudioMono,
                    "param knob = 0.125 [0, 1]\nsrc p = alias.out\nout = p",
                    &["retired", "knob"],
                    &[(1, 0.375)],
                    vec![row("alias", parameter(a, ModulationParameterLayer::Base))],
                );
                (
                    GraphDefinition {
                        id: graph,
                        nodes: vec![node(b, b_definition), node(a, a_definition)],
                        edges: vec![],
                        output: Some(GraphEndpoint {
                            node: a,
                            port: port("out"),
                        }),
                    },
                    (a, b),
                )
            });
            let document = reload(&f, f.document.candidate());
            let plan = prepare(
                &document,
                f.graph,
                &[(b, CoreNode::new(0)), (a, CoreNode::new(73))],
                CoreNode::new(74),
                profile(48_000.0, ChannelLayout::Mono),
            )
            .unwrap();
            let value = if self_read { 0.25_f32 } else { 0.375_f32 };
            partitions(
                &plan.plan,
                &(0..256)
                    .map(|frame| if frame < 64 { 0 } else { value.to_bits() })
                    .collect::<Vec<_>>(),
            );
        }
    }

    #[test]
    fn compact_associations_must_be_exact_and_bijective_and_output_is_separate() {
        let (f, (control, audio, sink)) = full_fixture();
        let base = vec![
            (control, CoreNode::new(10)),
            (audio, CoreNode::new(20)),
            (sink, CoreNode::new(30)),
        ];
        let extra = f.document.data().master.effects.nodes[0].id;
        for (rows, output, message) in [
            (base[..2].to_vec(), CoreNode::new(44), "missing compact"),
            (
                [base.clone(), vec![(extra, CoreNode::new(40))]].concat(),
                CoreNode::new(44),
                "extra compact",
            ),
            (
                [base.clone(), vec![base[0]]].concat(),
                CoreNode::new(44),
                "duplicate canonical",
            ),
            (
                vec![base[0], (audio, CoreNode::new(10)), base[2]],
                CoreNode::new(44),
                "duplicate compact",
            ),
            (base.clone(), CoreNode::new(10), "renderer output collides"),
        ] {
            let error = prepare(
                &f.document,
                f.graph,
                &rows,
                output,
                profile(48_000.0, ChannelLayout::Stereo),
            )
            .unwrap_err();
            assert!(
                matches!(error, Fault::Graph { reason, .. } if reason.contains(message)),
                "{error:?}"
            );
        }
        assert!(matches!(
            prepare(
                &f.document,
                GraphId::try_from(u64::MAX).unwrap(),
                &base,
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Stereo)
            ),
            Err(Fault::Graph {
                reason: "requested graph is not captured",
                ..
            })
        ));
    }

    #[test]
    fn active_and_unused_bad_rows_and_missing_selectors_keep_owners_and_available_spans() {
        let (f, (control, audio, sink)) = full_fixture();
        let rows = [
            (control, CoreNode::new(10)),
            (audio, CoreNode::new(20)),
            (sink, CoreNode::new(30)),
        ];
        for (alias, unused) in [("left", false), ("future", true)] {
            let mut candidate = f.document.candidate();
            change_script(&mut candidate, f.graph, sink, |old| {
                let mut bindings: Vec<_> = old
                    .bindings()
                    .rows()
                    .iter()
                    .filter(|row| row.selector.module().as_str() != alias)
                    .cloned()
                    .collect();
                bindings.push(row(
                    alias,
                    ScriptBindingTarget::Signal {
                        node: control,
                        port: port("absent"),
                    },
                ));
                old.clone()
                    .with_bindings(ScriptBindingTable::new(bindings).unwrap())
            });
            let document = reload(&f, candidate);
            let error = prepare(
                &document,
                f.graph,
                &rows,
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Stereo),
            )
            .unwrap_err();
            assert!(
                matches!(&error, Fault::Node { owner, span, reason } if owner.node() == sink && span.is_none() == unused && reason.contains(alias)),
                "{error:?}"
            );
        }
        let mut candidate = f.document.candidate();
        change_script(&mut candidate, f.graph, sink, |old| {
            old.clone().with_bindings(
                ScriptBindingTable::new(
                    old.bindings()
                        .rows()
                        .iter()
                        .filter(|row| row.selector.module().as_str() != "pulse")
                        .cloned()
                        .collect(),
                )
                .unwrap(),
            )
        });
        let document = reload(&f, candidate);
        assert!(
            matches!(prepare(&document, f.graph, &rows, CoreNode::new(44), profile(48_000.0, ChannelLayout::Stereo)), Err(Fault::Node { owner, span: Some(span), .. }) if owner.node() == sink && span.start > 0 && span.end > span.start)
        );
    }

    #[test]
    fn unqualified_intrinsics_native_nodes_normalization_and_cables_are_named_refusals() {
        for (domain, source) in [
            (ScriptDomain::AudioMono, "out = tempo"),
            (ScriptDomain::AudioMono, "out = in"),
            (ScriptDomain::Control, "out = in1"),
            (ScriptDomain::Control, "out = velocity"),
        ] {
            let (f, id) = single(domain, source);
            let error = prepare(
                &f.document,
                f.graph,
                &[(id, CoreNode::new(10))],
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Mono),
            )
            .unwrap_err();
            assert!(
                matches!(error, Fault::Node { reason, .. } if reason.contains("intrinsic provider is unqualified"))
            );
        }
        let (f, id) = single(ScriptDomain::AudioMono, "out = 0.375");
        let mut candidate = f.document.candidate();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let native = amplifier(&mut batch);
        let native_id = native.id;
        graph_mut(&mut candidate, f.graph).nodes.push(native);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let document = reload(&f, candidate);
        assert!(
            matches!(prepare(&document, f.graph, &[(id, CoreNode::new(10)), (native_id, CoreNode::new(20))], CoreNode::new(44), profile(48_000.0, ChannelLayout::Mono)), Err(Fault::Node { reason, .. }) if reason.contains("amplifier execution is unqualified"))
        );
        let (f, (control, audio, sink)) = full_fixture();
        let mut candidate = f.document.candidate();
        change_script(&mut candidate, f.graph, sink, |old| {
            let mut rows = old.bindings().rows().to_vec();
            let target = &mut rows
                .iter_mut()
                .find(|row| row.selector.module().as_str() == "knob")
                .unwrap()
                .target;
            let ScriptBindingTarget::Parameter { representation, .. } = target else {
                panic!("parameter row")
            };
            *representation = ScriptParameterRepresentation::NormalizedDescriptor;
            old.clone()
                .with_bindings(ScriptBindingTable::new(rows).unwrap())
        });
        let document = reload(&f, candidate);
        assert!(
            matches!(prepare(&document, f.graph, &[(control, CoreNode::new(10)), (audio, CoreNode::new(20)), (sink, CoreNode::new(30))], CoreNode::new(44), profile(48_000.0, ChannelLayout::Stereo)), Err(Fault::Node { reason, .. }) if reason.contains("descriptor normalization is unqualified"))
        );
        let (f, id) = single(ScriptDomain::AudioMono, "out = 0.375");
        let mut candidate = f.document.candidate();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let edge = mint(&mut batch);
        graph_mut(&mut candidate, f.graph).edges.push(GraphEdge {
            id: edge,
            from: GraphEndpoint {
                node: id,
                port: port("out"),
            },
            to: GraphEndpoint {
                node: id,
                port: port("in1"),
            },
        });
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let document = reload(&f, candidate);
        assert!(
            matches!(prepare(&document, f.graph, &[(id, CoreNode::new(10))], CoreNode::new(44), profile(48_000.0, ChannelLayout::Mono)), Err(Fault::Cable { edge: actual, .. }) if actual == edge)
        );
    }

    #[test]
    fn output_absence_key_domain_layout_and_seed_fail_explicitly_while_empty_is_silent() {
        let (f, id) = single(
            ScriptDomain::AudioStereo,
            "out.left = 0.25\nout.right = -0.5",
        );
        assert!(matches!(
            prepare(
                &f.document,
                f.graph,
                &[(id, CoreNode::new(10))],
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Mono)
            ),
            Err(Fault::Core { .. })
        ));
        for missing in [false, true] {
            let mut candidate = f.document.candidate();
            graph_mut(&mut candidate, f.graph).output = if missing {
                None
            } else {
                Some(GraphEndpoint {
                    node: id,
                    port: port("wrong"),
                })
            };
            let document = reload(&f, candidate);
            let error = prepare(
                &document,
                f.graph,
                &[(id, CoreNode::new(10))],
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Stereo),
            )
            .unwrap_err();
            if missing {
                assert!(
                    matches!(error, Fault::Graph { graph, reason: "nonempty graph has no explicit output" } if graph == f.graph)
                );
            } else {
                assert!(
                    matches!(error, Fault::Node { owner, span: None, reason } if owner.node() == id && reason == "unqualified Script graph output key")
                );
            }
        }
        let mut candidate = f.document.candidate();
        candidate.seed = None;
        let document = reload(&f, candidate);
        assert!(matches!(
            prepare(
                &document,
                f.graph,
                &[(id, CoreNode::new(10))],
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Stereo)
            ),
            Err(Fault::Preparation {
                error: SavedScriptProbeError::MissingSeed,
                ..
            })
        ));
        let (f, id) = single(ScriptDomain::Control, "out = 0.375");
        assert!(
            matches!(prepare(&f.document, f.graph, &[(id, CoreNode::new(10))], CoreNode::new(44), profile(48_000.0, ChannelLayout::Mono)), Err(Fault::Node { reason, .. }) if reason.contains("not audio"))
        );
        let (f, ()) = fixture_with(|batch| {
            (
                GraphDefinition {
                    id: mint(batch),
                    nodes: vec![],
                    edges: vec![],
                    output: None,
                },
                (),
            )
        });
        let plan = prepare(
            &f.document,
            f.graph,
            &[],
            CoreNode::new(44),
            profile(48_000.0, ChannelLayout::Stereo),
        )
        .unwrap();
        partitions(&plan.plan, &vec![0; 512]);
    }

    #[test]
    fn actual_signal_cycles_and_actual_plan_resource_limits_keep_core_diagnostics_and_report() {
        use synth_engine_v2::{
            diagnostics::CompileError,
            profile::{GraphLimits, RenderLimits},
            quantities::NodeCount,
            report::{ResourceAmount, ResourceField},
            script::ScriptBindingFault,
        };
        let (f, (control, audio, sink)) = full_fixture();
        let rows = [
            (control, CoreNode::new(10)),
            (audio, CoreNode::new(20)),
            (sink, CoreNode::new(30)),
        ];
        let mut candidate = f.document.candidate();
        change_script(&mut candidate, f.graph, control, |old| {
            ScriptDefinition::new(
                ScriptDomain::Control,
                "param knob = 0.125 [0,1]\nsrc self = alias.out\nout = self"
                    .to_owned()
                    .into(),
                old.state(),
                old.parameter_state().clone(),
                ScriptBindingTable::new(vec![row(
                    "alias",
                    ScriptBindingTarget::Signal {
                        node: control,
                        port: port("out"),
                    },
                )])
                .unwrap(),
            )
        });
        let document = reload(&f, candidate);
        let error = prepare(
            &document,
            f.graph,
            &rows,
            CoreNode::new(44),
            profile(48_000.0, ChannelLayout::Stereo),
        )
        .unwrap_err();
        assert!(
            matches!(error, Fault::Core { error: CompileError::ScriptBinding { reason: ScriptBindingFault::Cycle { .. }, span, .. }, .. } if span.start > 0)
        );
        let baseline = profile(48_000.0, ChannelLayout::Stereo);
        let limits = baseline.limits();
        let graph = limits.graph();
        let limits = RenderLimits::new(
            limits.stream(),
            GraphLimits::new(
                NodeCount::limit(1).unwrap(),
                graph.max_edges(),
                graph.max_fan_out_per_port(),
                graph.max_mod_graph_nodes(),
                graph.max_note_graph_nodes(),
            )
            .unwrap(),
            limits.voices(),
            limits.events(),
            limits.observation(),
            limits.mixing(),
            limits.memory(),
            limits.script(),
            limits.recording(),
            limits.cost(),
        )
        .unwrap();
        let constrained = HostProfile::new(baseline.capabilities(), limits).unwrap();
        let error =
            prepare(&f.document, f.graph, &rows, CoreNode::new(44), constrained).unwrap_err();
        let Fault::Core {
            graph,
            error:
                CompileError::LimitExceeded {
                    field: ResourceField::MaxNodes,
                    requested: ResourceAmount::Nodes(count),
                    ..
                },
            report,
            warnings,
        } = error
        else {
            panic!("{error:?}")
        };
        assert_eq!(graph, f.graph);
        assert_eq!(
            count.get(),
            4,
            "the final actual graph includes the renderer boundary"
        );
        assert_eq!(report.rows().len(), ResourceField::COUNT);
        assert!(warnings.source.is_empty());
        let warned: BTreeSet<_> = warnings
            .core
            .iter()
            .filter_map(|warning| {
                if let synth_engine_v2::diagnostics::CompileWarning::AudioScriptWork { estimate } =
                    warning
                {
                    assert!(estimate.per_quantum.get() > estimate.warning_threshold.get());
                    assert_eq!(estimate.voices.get(), 1);
                    Some(estimate.node)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            warned,
            BTreeSet::from([CoreNode::new(20), CoreNode::new(30)])
        );
    }
    #[test]
    fn retired_targets_and_active_values_outside_source_ranges_refuse_without_mutating_content() {
        let (f, (control, audio, sink)) = full_fixture();
        let rows = [
            (control, CoreNode::new(10)),
            (audio, CoreNode::new(20)),
            (sink, CoreNode::new(30)),
        ];
        for unused in [false, true] {
            let mut candidate = f.document.candidate();
            change_script(&mut candidate, f.graph, sink, |old| {
                let mut bindings = old.bindings().rows().to_vec();
                let retired = ScriptBindingTarget::Parameter {
                    address: ScriptParameterAddress::Script {
                        node: control,
                        parameter: ScriptParameterId::new(0),
                    },
                    layer: ModulationParameterLayer::Base,
                    representation: ScriptParameterRepresentation::Physical,
                };
                if unused {
                    bindings.push(row("future", retired));
                } else {
                    bindings
                        .iter_mut()
                        .find(|binding| binding.selector.module().as_str() == "knob")
                        .unwrap()
                        .target = retired;
                }
                old.clone()
                    .with_bindings(ScriptBindingTable::new(bindings).unwrap())
            });
            let document = reload(&f, candidate);
            assert!(
                matches!(prepare(&document, f.graph, &rows, CoreNode::new(44), profile(48_000.0, ChannelLayout::Stereo)),
                Err(Fault::Node { owner, span, reason }) if owner.node() == sink && span.is_none() == unused && reason.contains("no addressable installed parameter"))
            );
        }
        let mut candidate = f.document.candidate();
        change_script(&mut candidate, f.graph, control, |old| {
            old.clone()
                .with_values(vec![ScriptStoredValue {
                    id: ScriptParameterId::new(1),
                    value: ScriptKnobValue::try_from(2.0).unwrap(),
                }])
                .unwrap()
        });
        let document = reload(&f, candidate);
        let before = serde_json::to_vec(&document).unwrap();
        assert!(
            matches!(prepare(&document, f.graph, &rows, CoreNode::new(44), profile(48_000.0, ChannelLayout::Stereo)),
            Err(Fault::Preparation { owner, error: SavedScriptProbeError::Initial(synth_engine_v2::script::ScriptInitialValueError::OutsideRange { parameter, .. }) })
                if owner.node() == control && parameter == ParameterId::new(1))
        );
        assert_eq!(serde_json::to_vec(&document).unwrap(), before);
    }

    #[test]
    fn only_actual_program_warnings_and_final_conversion_report_are_returned() {
        let (f, id) = single(ScriptDomain::AudioMono, "arr t = [0.375]\nout = t[2]");
        let result = prepare(
            &f.document,
            f.graph,
            &[(id, CoreNode::new(10))],
            CoreNode::new(44),
            profile(48_000.0, ChannelLayout::Stereo),
        )
        .unwrap();
        assert_eq!(
            result.warnings.source.len(),
            1,
            "interface-pass warnings are not reported twice"
        );
        let warning = &result.warnings.source[0];
        assert_eq!(
            warning.owner,
            LogicalNodeIdentity::new(f.document.data().allocation.namespace(), id)
        );
        assert!(!warning.diagnostic.is_error());
        assert!(warning.diagnostic.message.contains("out of bounds"));
        assert!(warning.diagnostic.span.end > warning.diagnostic.span.start);
        assert!(result.warnings.core.iter().any(|warning| matches!(
            warning,
            synth_engine_v2::diagnostics::CompileWarning::ConversionInserted {
                conversion: synth_engine_v2::validate::Conversion::MonoToStereo,
                ..
            }
        )));
        let row = result
            .report
            .rows()
            .iter()
            .find(|row| row.field() == synth_engine_v2::report::ResourceField::MaxNodes)
            .unwrap();
        assert!(
            matches!(row.requested(), synth_engine_v2::report::ResourceAmount::Nodes(count) if count.get() == 2)
        );
        partitions(
            &result.plan,
            &(0..256)
                .flat_map(|frame| {
                    std::iter::repeat_n(
                        if frame < 64 {
                            0_u32
                        } else {
                            0.375_f32.to_bits()
                        },
                        2,
                    )
                })
                .collect::<Vec<_>>(),
        );
    }
    #[test]
    fn validated_lookup_uses_the_central_capture_for_every_dsp_graph_role() {
        let (f, _) = full_fixture();
        let data = f.document.data();
        let all: Vec<_> = data
            .instruments
            .iter()
            .flat_map(|instance| [&instance.patch.graph, &instance.channel.inserts])
            .chain([&data.master.effects])
            .chain(data.returns.iter().map(|bus| &bus.effects))
            .collect();
        for graph in all {
            assert!(std::ptr::eq(f.document.dsp_graph(graph.id).unwrap(), graph));
            let capture = f.document.dsp_graph_capture(graph.id).unwrap();
            assert!(std::ptr::eq(capture.graph(), graph));
            assert_eq!(
                capture.processing_order().is_none(),
                capture.role() == DspGraphRole::Patch
            );
        }
        assert!(
            f.document
                .dsp_graph(GraphId::try_from(u64::MAX).unwrap())
                .is_none()
        );
        let node = data.instruments[0].patch.graph.nodes[0].id;
        assert!(
            f.document
                .dsp_graph(GraphId::try_from(node.as_u64()).unwrap())
                .is_none()
        );
    }
    #[test]
    fn every_ordered_owner_role_refuses_before_any_processing_order_can_be_dropped() {
        let (f, _) = full_fixture();
        let data = f.document.data();
        let ordered: Vec<_> = data
            .instruments
            .iter()
            .map(|instance| &instance.channel.inserts)
            .chain([&data.master.effects])
            .chain(data.returns.iter().map(|bus| &bus.effects))
            .collect();
        let mut roles = Vec::new();
        for graph in ordered {
            let capture = f.document.dsp_graph_capture(graph.id).unwrap();
            assert!(capture.processing_order().is_some());
            let mut next = 100_u32;
            let rows: Vec<_> = graph
                .nodes
                .iter()
                .map(|node| {
                    let address = CoreNode::new(next);
                    next += 17;
                    (node.id, address)
                })
                .collect();
            let error = prepare(
                &f.document,
                graph.id,
                &rows,
                CoreNode::new(99),
                profile(48_000.0, ChannelLayout::Stereo),
            )
            .unwrap_err();
            assert!(
                matches!(error, Fault::Ordered { graph: id, role } if id == graph.id && role == capture.role())
            );
            roles.push(capture.role());
        }
        for role in [
            DspGraphRole::Channel,
            DspGraphRole::Master,
            DspGraphRole::Return,
        ] {
            assert!(roles.contains(&role));
        }
        assert!(!roles.contains(&DspGraphRole::Patch));
    }

    #[test]
    fn unused_valid_output_keys_still_check_actual_signal_domain_and_audio_layout() {
        let (f, (control, audio, sink)) = full_fixture();
        let rows = [
            (control, CoreNode::new(10)),
            (audio, CoreNode::new(20)),
            (sink, CoreNode::new(30)),
        ];
        for target in [
            ScriptBindingTarget::Signal {
                node: audio,
                port: port("out"),
            },
            ScriptBindingTarget::AudioSignal {
                node: control,
                port: port("out"),
                layout: ScriptAudioLayout::Mono,
                channel: ScriptAudioChannel::Mono,
            },
            ScriptBindingTarget::AudioSignal {
                node: audio,
                port: port("out"),
                layout: ScriptAudioLayout::Mono,
                channel: ScriptAudioChannel::Mono,
            },
        ] {
            let mut candidate = f.document.candidate();
            change_script(&mut candidate, f.graph, sink, |old| {
                let mut bindings = old.bindings().rows().to_vec();
                bindings.push(row("future", target));
                old.clone()
                    .with_bindings(ScriptBindingTable::new(bindings).unwrap())
            });
            let document = reload(&f, candidate);
            assert!(
                matches!(prepare(&document, f.graph, &rows, CoreNode::new(44), profile(48_000.0, ChannelLayout::Stereo)),
                Err(Fault::Node { owner, span: None, reason }) if owner.node() == sink && reason.contains("must output") && reason.contains("future"))
            );
        }
    }

    fn render_events(
        plan: &CompiledPlan,
        events: &[synth_engine_v2::schedule::PlanEvent],
        blocks: &[usize],
    ) -> Vec<u32> {
        use synth_engine_v2::{
            publish::PublicationArbiter,
            render::AudioBlockMut,
            schedule::{AdmittedCompiledStream, CompiledEventScheduler},
            stream::StreamControl,
            time::{PlanPosition, SampleTime, StreamAnchor},
        };
        let (mut control, mut renderer) = StreamControl::open(
            plan.clone(),
            StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
        )
        .unwrap();
        let admitted = AdmittedCompiledStream::admit(plan, events).unwrap();
        let mut scheduler = CompiledEventScheduler::prepare(&mut control, &admitted).unwrap();
        let mut arbiter = PublicationArbiter::prepare(&profile(
            plan.sample_rate().as_f32(),
            plan.channel_layout(),
        ))
        .unwrap();
        let mut output = Vec::new();
        for &frames in blocks {
            let mut samples = vec![0.0; frames * plan.channel_layout().channels()];
            scheduler
                .render(
                    &mut renderer,
                    &mut arbiter,
                    AudioBlockMut::new(&mut samples, frames, plan.channel_layout()).unwrap(),
                )
                .unwrap();
            output.extend(samples.into_iter().map(f32::to_bits));
        }
        output
    }

    #[test]
    fn saved_layer_selection_survives_actual_automation_with_previous_quantum_timing() {
        use synth_engine_v2::{
            schedule::{CompiledPayload, PlanEvent},
            time::PlanPosition,
        };
        for layer in [
            ModulationParameterLayer::Base,
            ModulationParameterLayer::Automated,
            ModulationParameterLayer::PreviousResolved,
        ] {
            let (f, (source, sink)) = fixture_with(|batch| {
                let graph = mint(batch);
                let source = mint(batch);
                let sink = mint(batch);
                let source_definition = definition(
                    batch,
                    ScriptDomain::AudioMono,
                    "param knob = 0.125 [0,1]\nout = knob",
                    &["retired", "knob"],
                    &[(1, 0.375)],
                    vec![],
                );
                let sink_definition = definition(
                    batch,
                    ScriptDomain::AudioMono,
                    "src p = alias.out\nout = p",
                    &[],
                    &[],
                    vec![row("alias", parameter(source, layer))],
                );
                (
                    GraphDefinition {
                        id: graph,
                        nodes: vec![node(sink, sink_definition), node(source, source_definition)],
                        edges: vec![],
                        output: Some(GraphEndpoint {
                            node: sink,
                            port: port("out"),
                        }),
                    },
                    (source, sink),
                )
            });
            let document = reload(&f, f.document.candidate());
            let result = prepare(
                &document,
                f.graph,
                &[(sink, CoreNode::new(30)), (source, CoreNode::new(10))],
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Mono),
            )
            .unwrap();
            let events = [PlanEvent::new(
                PlanPosition::new(64),
                CompiledPayload::SetParameter {
                    slot: result
                        .plan
                        .resolve_parameter(CoreNode::new(10), ParameterId::new(1))
                        .unwrap(),
                    value: ParameterValue::new(0.75).unwrap(),
                },
            )];
            let expected: Vec<_> = (0..256)
                .map(|frame| {
                    if frame < 64 {
                        return 0_u32;
                    }
                    let changed = match layer {
                        ModulationParameterLayer::Base => false,
                        ModulationParameterLayer::Automated => frame >= 128,
                        ModulationParameterLayer::PreviousResolved => frame >= 192,
                    };
                    if changed {
                        0.75_f32.to_bits()
                    } else {
                        0.375_f32.to_bits()
                    }
                })
                .collect();
            for blocks in [vec![256], vec![7, 59, 1, 128, 61], vec![1; 256]] {
                assert_eq!(
                    render_events(&result.plan, &events, &blocks),
                    expected,
                    "{layer:?}"
                );
            }
        }
    }

    fn lfo_definition() -> synth_project_v2::native::LfoDefinition {
        use synth_project_v2::native::{AuthoredBeatDivision, PhaseCycle};
        synth_project_v2::native::LfoDefinition {
            waveform: synth_project_v2::choices::LfoWaveform::Square,
            rate: ModulationRate::try_from(Hertz::new(375.0).unwrap()).unwrap(),
            depth: UnitValue::try_from(0.25).unwrap(),
            phase: PhaseCycle::try_from(0.125).unwrap(),
            tempo_sync: false,
            sync_division: AuthoredBeatDivision::try_from(0.25).unwrap(),
            retrigger: false,
        }
    }
    fn native_target(
        node: NodeId,
        name: &str,
        layer: ModulationParameterLayer,
    ) -> ScriptBindingTarget {
        ScriptBindingTarget::Parameter {
            address: ScriptParameterAddress::Native {
                node,
                parameter: ParameterKey::try_from(name.to_owned()).unwrap(),
            },
            layer,
            representation: ScriptParameterRepresentation::Physical,
        }
    }
    fn lfo_fixture(
        lfo: synth_project_v2::native::LfoDefinition,
        source: &str,
        layer: ModulationParameterLayer,
    ) -> (Fixture, (NodeId, NodeId)) {
        fixture_with(|batch| {
            let graph = mint(batch);
            let native = mint(batch);
            let sink = mint(batch);
            let script = definition(
                batch,
                ScriptDomain::AudioMono,
                source,
                &[],
                &[],
                vec![
                    row(
                        "wave",
                        ScriptBindingTarget::Signal {
                            node: native,
                            port: port("out"),
                        },
                    ),
                    row("speed", native_target(native, "rate", layer)),
                    row("peak", native_target(native, "depth", layer)),
                ],
            );
            (
                GraphDefinition {
                    id: graph,
                    nodes: vec![
                        node(sink, script),
                        GraphNode {
                            id: native,
                            description: "Same display label".to_owned(),
                            definition: NodeDefinition::Lfo(lfo),
                        },
                    ],
                    edges: vec![],
                    output: Some(GraphEndpoint {
                        node: sink,
                        port: port("out"),
                    }),
                },
                (native, sink),
            )
        })
    }
    #[test]
    fn saved_native_lfo_shapes_phase_depth_and_rate_survive_reload_address_order_and_callbacks() {
        use synth_project_v2::choices::LfoWaveform as Shape;
        for shape in [Shape::Sine, Shape::Triangle, Shape::Sawtooth, Shape::Square] {
            let mut lfo = lfo_definition();
            lfo.waveform = shape;
            let (f, (native, sink)) = lfo_fixture(
                lfo,
                "src s = wave.out\nout = s",
                ModulationParameterLayer::Base,
            );
            for rate in [48_000.0, 96_000.0] {
                // The bridge adds one quantum. The native shape is sampled at
                // canonical phase + elapsed quantum time, independently of node order.
                let expected: Vec<_> = (0..256_u16)
                    .map(|frame| {
                        if frame < 64 {
                            return 0_u32;
                        }
                        let elapsed = f64::from((frame - 64) / 64) * 64.0 / f64::from(rate);
                        let phase = (0.125 + 375.0 * elapsed).fract();
                        let raw = match shape {
                            Shape::Sine => (std::f64::consts::TAU * phase).sin(),
                            Shape::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                            Shape::Sawtooth => 2.0 * phase - 1.0,
                            Shape::Square => {
                                if phase < 0.5 {
                                    1.0
                                } else {
                                    -1.0
                                }
                            }
                            Shape::SampleAndHold | Shape::SmoothRandom => unreachable!(),
                        };
                        // A bounded waveform times a unit depth fits binary32.
                        #[allow(clippy::cast_possible_truncation)]
                        let sample = (raw * 0.25) as f32;
                        sample.to_bits()
                    })
                    .collect();
                let mut reference = None;
                for reverse in [false, true] {
                    let mut candidate = f.document.candidate();
                    if reverse {
                        graph_mut(&mut candidate, f.graph).nodes.reverse();
                    }
                    let document = reload(&f, candidate);
                    let before = serde_json::to_vec(&document).unwrap();
                    for [n, s] in [[10, 20], [u32::MAX, 0]] {
                        let result = prepare(
                            &document,
                            f.graph,
                            &[(native, CoreNode::new(n)), (sink, CoreNode::new(s))],
                            CoreNode::new(44),
                            profile(rate, ChannelLayout::Mono),
                        )
                        .unwrap();
                        // Analytic sine/phase arithmetic may differ by a final rounding bit.
                        let actual = render(&result.plan, &[256]);
                        assert_eq!(actual.len(), expected.len());
                        for (actual, expected) in actual.iter().zip(&expected) {
                            assert!(
                                (f32::from_bits(*actual) - f32::from_bits(*expected)).abs() <= 1e-6,
                                "{shape:?} at {rate}: {actual:?} versus {expected:?}"
                            );
                        }
                        if let Some(reference) = &reference {
                            assert_eq!(&actual, reference);
                        } else {
                            reference = Some(actual.clone());
                        }
                        partitions(&result.plan, &actual);
                    }
                    assert_eq!(serde_json::to_vec(&document).unwrap(), before);
                }
            }
        }
    }
    #[test]
    fn saved_native_static_keys_use_authored_bases_and_preserve_all_three_automation_layers() {
        use synth_engine_v2::{
            ir::parameters,
            schedule::{CompiledPayload, PlanEvent},
            time::PlanPosition,
        };
        for layer in [
            ModulationParameterLayer::Base,
            ModulationParameterLayer::Automated,
            ModulationParameterLayer::PreviousResolved,
        ] {
            let (f, (native, sink)) = lfo_fixture(
                lfo_definition(),
                "src r = speed.out\nsrc d = peak.out\nout = r / 1000 + d",
                layer,
            );
            let document = reload(&f, f.document.candidate());
            for rate in [48_000.0, 96_000.0] {
                let result = prepare(
                    &document,
                    f.graph,
                    &[(native, CoreNode::new(u32::MAX)), (sink, CoreNode::new(0))],
                    CoreNode::new(44),
                    profile(rate, ChannelLayout::Mono),
                )
                .unwrap();
                let events = [PlanEvent::new(
                    PlanPosition::new(64),
                    CompiledPayload::SetParameter {
                        slot: result
                            .plan
                            .resolve_parameter(CoreNode::new(u32::MAX), parameters::LFO_DEPTH)
                            .unwrap(),
                        value: ParameterValue::new(0.75).unwrap(),
                    },
                )];
                let expected: Vec<_> = (0..256)
                    .map(|frame| {
                        if frame < 64 {
                            return 0_u32;
                        }
                        let changed = match layer {
                            ModulationParameterLayer::Base => false,
                            ModulationParameterLayer::Automated => frame >= 128,
                            ModulationParameterLayer::PreviousResolved => frame >= 192,
                        };
                        if changed {
                            1.125_f32.to_bits()
                        } else {
                            0.625_f32.to_bits()
                        }
                    })
                    .collect();
                for blocks in [vec![256], vec![7, 59, 1, 128, 61], vec![1; 256]] {
                    assert_eq!(
                        render_events(&result.plan, &events, &blocks),
                        expected,
                        "{layer:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn saved_native_invalid_keys_ports_and_domains_keep_exact_reasons_owners_and_active_spans() {
        let (f, (native, sink)) = lfo_fixture(
            lfo_definition(),
            "src s = wave.out\nout = s",
            ModulationParameterLayer::Base,
        );
        for (target, expected) in [
            (
                native_target(native, "missing", ModulationParameterLayer::Base),
                "unqualified native parameter key ParameterKey(\"missing\")",
            ),
            (
                native_target(native, "phase", ModulationParameterLayer::Base),
                "unqualified native parameter key ParameterKey(\"phase\")",
            ),
            (
                ScriptBindingTarget::Signal {
                    node: native,
                    port: port("missing"),
                },
                "unqualified Script output key",
            ),
            (
                ScriptBindingTarget::AudioSignal {
                    node: native,
                    port: port("out"),
                    layout: ScriptAudioLayout::Mono,
                    channel: ScriptAudioChannel::Mono,
                },
                "must output Audio/Mono",
            ),
        ] {
            for active in [false, true] {
                let alias = if active { "wave" } else { "unused" };
                let mut candidate = f.document.candidate();
                change_script(&mut candidate, f.graph, sink, |old| {
                    let mut rows: Vec<_> = old
                        .bindings()
                        .rows()
                        .iter()
                        .filter(|row| row.selector.module().as_str() != alias)
                        .cloned()
                        .collect();
                    rows.push(row(alias, target.clone()));
                    old.clone()
                        .with_bindings(ScriptBindingTable::new(rows).unwrap())
                });
                let document = reload(&f, candidate);
                let error = prepare(
                    &document,
                    f.graph,
                    &[(native, CoreNode::new(10)), (sink, CoreNode::new(20))],
                    CoreNode::new(44),
                    profile(48_000.0, ChannelLayout::Mono),
                )
                .unwrap_err();
                assert!(
                    matches!(&error, Fault::Node { owner, span, reason }
                    if owner.node() == sink && span.is_some() == active
                    && reason.contains(alias) && reason.contains(expected)),
                    "{error:?}"
                );
                if let Fault::Node {
                    span: Some(span), ..
                } = error
                {
                    assert!(span.end > span.start);
                }
            }
        }
    }
    #[test]
    fn saved_native_zero_rate_freezes_the_authored_phase_without_v1_minimum_substitution() {
        let mut lfo = lfo_definition();
        lfo.waveform = synth_project_v2::choices::LfoWaveform::Sawtooth;
        lfo.rate = ModulationRate::try_from(Hertz::new(0.0).unwrap()).unwrap();
        let (f, (native, sink)) = lfo_fixture(
            lfo,
            "src s = wave.out\nout = s",
            ModulationParameterLayer::Base,
        );
        let document = reload(&f, f.document.candidate());
        for rate in [48_000.0, 96_000.0] {
            let result = prepare(
                &document,
                f.graph,
                &[(native, CoreNode::new(10)), (sink, CoreNode::new(20))],
                CoreNode::new(44),
                profile(rate, ChannelLayout::Mono),
            )
            .unwrap();
            let expected: Vec<_> = (0..256)
                .map(|frame| {
                    if frame < 64 {
                        0_u32
                    } else {
                        (-0.1875_f32).to_bits()
                    }
                })
                .collect();
            partitions(&result.plan, &expected);
        }
    }
    #[test]
    fn saved_native_lfo_unqualified_modes_refuse_with_native_owner_even_when_unused() {
        use synth_project_v2::choices::LfoWaveform as Shape;
        for mode in 0..4 {
            let mut lfo = lfo_definition();
            let reason = match mode {
                0 => {
                    lfo.tempo_sync = true;
                    "tempo-synced"
                }
                1 => {
                    lfo.retrigger = true;
                    "retrigger-enabled"
                }
                2 => {
                    lfo.waveform = Shape::SampleAndHold;
                    "random LFO seed"
                }
                _ => {
                    lfo.waveform = Shape::SmoothRandom;
                    "random LFO seed"
                }
            };
            let (f, (native, sink)) =
                lfo_fixture(lfo, "out = 0.375", ModulationParameterLayer::Base);
            let error = prepare(
                &f.document,
                f.graph,
                &[(native, CoreNode::new(10)), (sink, CoreNode::new(20))],
                CoreNode::new(44),
                profile(48_000.0, ChannelLayout::Mono),
            )
            .unwrap_err();
            assert!(
                matches!(error, Fault::Node { owner, span: None, reason: actual } if owner.node() == native && actual.contains(reason))
            );
        }
    }
}

mod mod_grid_root_conformance {
    use super::*;
    use synth_project_v2::{
        authoring::{copy::*, revision::*},
        automation::AbsoluteTarget,
        mod_grid::*,
        timeline::{MixParameter, RelativeTarget},
    };
    fn open(
        registry: &mut OpenInstanceRegistry,
        token: u8,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> DocumentRevisionOwner {
        registry
            .open_with(candidate, assets, |b| {
                b.fill(token);
                Ok(())
            })
            .unwrap()
    }
    fn registry() -> OpenInstanceRegistry {
        OpenInstanceRegistry::new(OpenInstanceCount::new(32))
    }
    fn limits() -> CopyLimits {
        complete_copy_conformance::limits()
    }
    fn policies() -> CopyPolicies {
        CopyPolicies {
            project: RootProjectIntentCopy::KeepDestination,
            master: MasterBusCopy::KeepDestination,
            clock: TransportClockCopy::KeepDestination,
            editor: EditorProjectIntentCopy::KeepDestination,
        }
    }
    fn mapped<I: PersistentId>(plan: &CopyIdentityPlan, id: I) -> I {
        plan.remap_owned(&plan.qualify_owned(id).unwrap()).unwrap()
    }
    fn patch_sampler(data: &ProjectCandidate) -> NodeId {
        data.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find(|node| matches!(node.definition, NodeDefinition::Sampler(_)))
            .unwrap()
            .id
    }
    fn grid_fixture() -> (ProjectCandidate, CanonicalAssets) {
        let (candidate, assets) = super::fixture();
        enrich(candidate, assets)
    }
    pub(super) fn enrich(
        mut candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> (ProjectCandidate, CanonicalAssets) {
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let grid: GraphId = mint(&mut batch);
        let lfo: NodeId = mint(&mut batch);
        let sampler: NodeId = mint(&mut batch);
        let knob: NodeId = mint(&mut batch);
        let clock: NodeId = mint(&mut batch);
        let midi: NodeId = mint(&mut batch);
        let track_tap: NodeId = mint(&mut batch);
        let channel_tap: NodeId = mint(&mut batch);
        let bus_tap: NodeId = mint(&mut batch);
        let local_target: NodeId = mint(&mut batch);
        let track_target: NodeId = mint(&mut batch);
        let instance_target: NodeId = mint(&mut batch);
        let patch_target: NodeId = mint(&mut batch);
        let bus_target: NodeId = mint(&mut batch);
        let relative: NodeId = mint(&mut batch);
        let tracks: Vec<_> = candidate
            .tracks
            .iter()
            .filter_map(|t| {
                if let Track::Instrument(t) = t {
                    Some(t.id)
                } else {
                    None
                }
            })
            .collect();
        let instance = &candidate.instruments[0];
        let module: NodeDefinition = serde_json::from_value(
            json!({"lfo":{"waveform":"Triangle","rate":0.5,"depth":0.625,
            "phase":0.125,"tempo_sync":false,"sync_division":0.25,"retrigger":false}}),
        )
        .unwrap();
        let sampler_definition = instance
            .patch
            .graph
            .nodes
            .iter()
            .find_map(|n| {
                if let NodeDefinition::Sampler(value) = &n.definition {
                    Some(NodeDefinition::Sampler(value.clone()))
                } else {
                    None
                }
            })
            .unwrap();
        let target = |owner, parameter: &str| ModGridConfig::Target {
            target: ModGridTarget::Absolute(AbsoluteTarget {
                owner,
                parameter: ParameterKey::try_from(parameter.to_owned()).unwrap().into(),
            }),
            amount: TargetRelativeDepth::try_from(-12.5).unwrap(),
            combine: ModCombine::Add,
        };
        let configs = vec![
            (
                lfo,
                ModGridConfig::Module {
                    definition: Box::new(module),
                    seed: Some(ModModuleSeed::new(u64::MAX)),
                },
            ),
            (
                sampler,
                ModGridConfig::Module {
                    definition: Box::new(sampler_definition),
                    seed: None,
                },
            ),
            (
                knob,
                ModGridConfig::Macro {
                    name: grid.as_u64().to_string(),
                    value: UnitValue::try_from(0.375).unwrap(),
                },
            ),
            (
                clock,
                ModGridConfig::Transport {
                    source: ModTransportSource::BeatPhase,
                },
            ),
            (
                midi,
                ModGridConfig::MidiCc {
                    version: ModMidiCcVersion,
                    cc: synth_core_v2::MidiCcNumber::new(127).unwrap(),
                    channel: ModMidiChannelSelection::ChannelRequest(ModMidiChannelRequest::new(
                        255,
                    )),
                },
            ),
            (
                track_tap,
                ModGridConfig::AudioTap {
                    source: ModGridAudioTap::TrackSourceChannel {
                        track: tracks[1],
                        position: TapPosition::PreFader,
                    },
                },
            ),
            (
                channel_tap,
                ModGridConfig::AudioTap {
                    source: ModGridAudioTap::Point(AudioTap {
                        owner: AudioTapOwner::Channel(instance.channel.id),
                        position: TapPosition::PostEffects,
                    }),
                },
            ),
            (
                bus_tap,
                ModGridConfig::AudioTap {
                    source: ModGridAudioTap::Point(AudioTap {
                        owner: AudioTapOwner::Bus(candidate.returns[0].id),
                        position: TapPosition::PreFader,
                    }),
                },
            ),
            (
                local_target,
                target(TargetOwner::Node(patch_sampler(&candidate)), "start_offset"),
            ),
            (
                track_target,
                target(TargetOwner::Track(tracks[1]), "volume"),
            ),
            (
                instance_target,
                target(TargetOwner::Instance(instance.id), "trim"),
            ),
            (
                patch_target,
                target(TargetOwner::Patch(instance.patch.id), "output_trim"),
            ),
            (
                bus_target,
                target(TargetOwner::Bus(candidate.master.id), "volume"),
            ),
            (
                relative,
                ModGridConfig::Target {
                    target: ModGridTarget::Relative(RelativeTarget::ThisTrackPerformanceMix(
                        MixParameter::Pan,
                    )),
                    amount: TargetRelativeDepth::try_from(0.25).unwrap(),
                    combine: ModCombine::Add,
                },
            ),
        ];
        let nodes: Vec<_> = configs
            .into_iter()
            .map(|(id, config)| ModGridNode {
                id,
                description: "Same display label".to_owned(),
                config,
            })
            .collect();
        let layout = GraphLayout {
            version: synth_project_v2::editor::EditorLayoutVersion,
            id: mint(&mut batch),
            scope: synth_project_v2::editor::EditorLayoutScope::Graph { graph: grid },
            nodes: (0_i16..)
                .zip(nodes.iter())
                .map(|(index, node)| NodeLayout {
                    node: node.id,
                    position: CanvasPosition {
                        x: CanvasCoordinate::try_from(f32::from(index) * 1.25).unwrap(),
                        y: CanvasCoordinate::try_from(-3.5).unwrap(),
                    },
                })
                .collect(),
            groups: vec![],
            viewport: None,
        };
        let mut edge = |from, to| ModGridEdge {
            id: mint(&mut batch),
            from: GraphEndpoint {
                node: from,
                port: port("out"),
            },
            to: GraphEndpoint {
                node: to,
                port: port("in"),
            },
        };
        let edges = vec![
            edge(lfo, local_target),
            edge(knob, track_target),
            edge(clock, relative),
        ];
        candidate.mod_grids.push(
            ModGridDefinition::try_from(ModGridCandidate {
                version: synth_project_v2::mod_grid::ModGridVersion,
                id: grid,
                name: "Canonical modulation".to_owned(),
                description: "Every reference role".to_owned(),
                color: Some(ProjectColor::new([1, 2, 3, 255])),
                scope: ModGridScope::Track,
                assigned_tracks: vec![tracks[0]],
                nodes,
                edges,
            })
            .unwrap(),
        );
        candidate.editor.layouts.push(layout);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        (candidate, assets)
    }
    fn change_grid(candidate: &mut ProjectCandidate, change: impl FnOnce(&mut ModGridCandidate)) {
        let mut grid = candidate.mod_grids[0].candidate();
        change(&mut grid);
        candidate.mod_grids[0] = ModGridDefinition::try_from(grid).unwrap();
    }
    #[test]
    fn saved_root_pool_is_required_round_trips_and_joins_global_identity_and_editor_census() {
        let (candidate, assets) = grid_fixture();
        let document = candidate.validate(&assets).unwrap();
        let saved = serde_json::to_vec(&document).unwrap();
        let restored = serde_json::from_slice::<ProjectCandidate>(&saved)
            .unwrap()
            .validate(&assets)
            .unwrap();
        assert_eq!(restored, document);
        let grid = &restored.data().mod_grids[0];
        assert!(grid.data().nodes.iter().any(|node| matches!(
            node.config,
            ModGridConfig::MidiCc {
                version: ModMidiCcVersion,
                channel: ModMidiChannelSelection::ChannelRequest(request),
                ..
            } if request.as_u8() == 255
        )));
        let census = restored.identity_table().unwrap();
        census
            .require_owner(grid.data().id, EntityOwner::Document)
            .unwrap();
        for node in &grid.data().nodes {
            census
                .require_owner(
                    node.id,
                    EntityOwner::Entity(EntityIdentity::of(grid.data().id)),
                )
                .unwrap();
        }
        for edge in &grid.data().edges {
            census
                .require_owner(
                    edge.id,
                    EntityOwner::Entity(EntityIdentity::of(grid.data().id)),
                )
                .unwrap();
        }
        assert!(restored.dsp_graph(grid.data().id).is_none());
        let mut json: Value = serde_json::from_slice(&saved).unwrap();
        json.as_object_mut().unwrap().remove("mod_grids");
        assert!(
            serde_json::from_str::<ProjectCandidate>(&json.to_string())
                .unwrap_err()
                .to_string()
                .contains("missing field `mod_grids`")
        );
        let mut reversed = restored.candidate();
        change_grid(&mut reversed, |g| {
            g.nodes.reverse();
            g.edges.reverse();
            g.assigned_tracks.reverse();
        });
        assert_ne!(
            serde_json::to_vec(&reversed.validate(&assets).unwrap()).unwrap(),
            saved
        );
        let mut duplicate = restored.candidate();
        let authority = AllocationAuthority::open(duplicate.allocation.clone());
        let mut batch = authority.begin();
        let mut second = grid.candidate();
        second.id = mint(&mut batch);
        duplicate
            .mod_grids
            .push(ModGridDefinition::try_from(second).unwrap());
        duplicate.allocation = batch.candidate_snapshot(&authority).unwrap();
        assert!(matches!(
            duplicate.validate(&assets),
            Err(DocumentError::Identity(
                IdentityTableError::Duplicate { .. }
            ))
        ));
        let mut layout = restored.candidate();
        let foreign = layout.instruments[0].patch.graph.nodes[0].id;
        layout
            .editor
            .layouts
            .iter_mut()
            .find(|l| l.scope.graph() == Some(grid.data().id))
            .unwrap()
            .nodes[0]
            .node = foreign;
        assert!(matches!(
            layout.validate(&assets),
            Err(DocumentError::Reference {
                error: IdentityTableError::OwnerMismatch { .. },
                ..
            })
        ));
    }
    #[test]
    fn dormant_external_references_and_tap_roles_are_validated_before_snapshot_creation() {
        let (candidate, assets) = grid_fixture();
        let original = candidate.validate(&assets).unwrap();
        for case in 0..8 {
            let mut candidate = original.candidate();
            let wrong = NodeId::try_from(candidate.patterns[0].notes[0].id.as_u64()).unwrap();
            let wrong_track = TrackId::try_from(candidate.master.id.as_u64()).unwrap();
            let wrong_channel = ChannelId::try_from(candidate.master.id.as_u64()).unwrap();
            let missing =
                TrackId::try_from(candidate.allocation.high_water().as_u64() + 1).unwrap();
            let automation = candidate
                .tracks
                .iter()
                .find_map(|t| {
                    if let Track::Automation(t) = t {
                        Some(t.id)
                    } else {
                        None
                    }
                })
                .unwrap();
            let map = SampleMapId::try_from(candidate.master.id.as_u64()).unwrap();
            change_grid(&mut candidate, |g| {
                g.scope = ModGridScope::Global;
                match case {
                    0 => g.assigned_tracks = vec![wrong_track],
                    1 => g.assigned_tracks = vec![missing],
                    2 => {
                        let ModGridConfig::AudioTap {
                            source: ModGridAudioTap::TrackSourceChannel { track, .. },
                        } = &mut g.nodes[5].config
                        else {
                            panic!()
                        };
                        *track = wrong_track;
                    }
                    3 => {
                        let ModGridConfig::AudioTap {
                            source: ModGridAudioTap::Point(tap),
                        } = &mut g.nodes[6].config
                        else {
                            panic!()
                        };
                        tap.owner = AudioTapOwner::Channel(wrong_channel);
                    }
                    4 => {
                        let ModGridConfig::Target {
                            target: ModGridTarget::Absolute(target),
                            ..
                        } = &mut g.nodes[8].config
                        else {
                            panic!()
                        };
                        target.owner = TargetOwner::Node(wrong);
                    }
                    5 => {
                        let ModGridConfig::AudioTap {
                            source: ModGridAudioTap::TrackSourceChannel { track, .. },
                        } = &mut g.nodes[5].config
                        else {
                            panic!()
                        };
                        *track = automation;
                    }
                    6 => {
                        let ModGridConfig::Module { definition, .. } = &mut g.nodes[1].config
                        else {
                            panic!()
                        };
                        let NodeDefinition::Sampler(s) = definition.as_mut() else {
                            panic!()
                        };
                        s.map = map;
                    }
                    _ => {
                        let ModGridConfig::Target {
                            target: ModGridTarget::Absolute(target),
                            ..
                        } = &mut g.nodes[12].config
                        else {
                            panic!()
                        };
                        target.owner = TargetOwner::Bus(BusId::try_from(99999).unwrap());
                    }
                }
            });
            let error = candidate.validate(&assets).unwrap_err();
            if case == 5 {
                assert!(matches!(error, DocumentError::ModGridTapRole { .. }));
            } else {
                assert!(
                    matches!(error, DocumentError::Reference { .. }),
                    "{case}: {error:?}"
                );
            }
        }
        let mut unbound = original.candidate();
        let track = match unbound.mod_grids[0].data().nodes[5].config {
            ModGridConfig::AudioTap {
                source: ModGridAudioTap::TrackSourceChannel { track, .. },
            } => track,
            _ => panic!(),
        };
        let Track::Instrument(value) = unbound.tracks.iter_mut().find(|t| t.id() == track).unwrap()
        else {
            panic!()
        };
        value.instrument = None;
        let unbound = unbound.validate(&assets).unwrap();
        assert!(
            matches!(unbound.data().tracks.iter().find(|t| t.id() == track), Some(Track::Instrument(value)) if value.instrument.is_none())
        );
    }
    fn bind_external(
        bindings: &mut CopyModelBindings<'_>,
        source: &ProjectCandidate,
        target: &ProjectCandidate,
    ) {
        for (a, b) in source
            .tracks
            .iter()
            .filter(|t| matches!(t, Track::Instrument(_)))
            .zip(
                target
                    .tracks
                    .iter()
                    .filter(|t| matches!(t, Track::Instrument(_))),
            )
        {
            bindings.bind(a.id(), b.id()).unwrap();
        }
        bindings
            .bind(source.instruments[0].id, target.instruments[0].id)
            .unwrap();
        bindings
            .bind(
                source.instruments[0].patch.id,
                target.instruments[0].patch.id,
            )
            .unwrap();
        bindings
            .bind(
                source.instruments[0].channel.id,
                target.instruments[0].channel.id,
            )
            .unwrap();
        bindings
            .bind(patch_sampler(source), patch_sampler(target))
            .unwrap();
        bindings.bind(source.master.id, target.master.id).unwrap();
        bindings
            .bind(source.returns[0].id, target.returns[0].id)
            .unwrap();
        bindings
            .bind(
                source.sampling.maps()[0].id(),
                target.sampling.maps()[0].id(),
            )
            .unwrap();
    }
    // Independent serialization oracle. Only declared identity-valued fields may
    // change; names, seed strings and all physical/scalar values remain exact.
    fn remap_serialized_ids(
        value: &mut Value,
        key: &str,
        mapping: &std::collections::BTreeMap<String, String>,
    ) {
        match value {
            Value::Object(fields) => {
                for (name, value) in fields {
                    remap_serialized_ids(value, name, mapping);
                }
            }
            Value::Array(values) => {
                for value in values {
                    remap_serialized_ids(value, key, mapping);
                }
            }
            Value::String(id)
                if [
                    "id",
                    "node",
                    "track",
                    "channel",
                    "bus",
                    "instance",
                    "patch",
                    "map",
                    "assigned_tracks",
                ]
                .contains(&key) =>
            {
                *id = mapping
                    .get(id)
                    .unwrap_or_else(|| panic!("unmapped identity field {key}: {id}"))
                    .clone();
            }
            Value::String(_) | Value::Number(_) | Value::Null | Value::Bool(_) => {}
        }
    }
    #[test]
    fn version_two_pool_node_cable_and_repeated_assignment_order_survives_reload_and_copy() {
        let (candidate, assets) = grid_fixture();
        let (mut candidate, assets) = enrich(candidate, assets);
        let tracks: Vec<_> = candidate
            .tracks
            .iter()
            .filter_map(|t| match t {
                Track::Instrument(t) => Some(t.id),
                Track::Automation(_) => None,
            })
            .collect();
        for (index, grid) in candidate.mod_grids.iter_mut().enumerate() {
            let mut data = grid.candidate();
            data.name = format!("Graph {index}");
            data.assigned_tracks = vec![tracks[1], tracks[0], tracks[1]];
            for (index, node) in data.nodes.iter_mut().enumerate() {
                node.description = format!("Node {index}");
            }
            data.nodes.reverse();
            data.edges.reverse();
            *grid = ModGridDefinition::try_from(data).unwrap();
        }
        candidate.mod_grids.reverse();
        let mut registry = registry();
        let source_owner = open(&mut registry, 1, candidate, assets.clone());
        let source = source_owner.snapshot();
        let old = source.document().data();
        assert!(old.mod_grids[0].data().id > old.mod_grids[1].data().id);
        assert!(old.mod_grids[0].data().nodes[0].id > old.mod_grids[0].data().nodes[1].id);
        assert!(old.mod_grids[0].data().edges[0].id > old.mod_grids[0].data().edges[1].id);
        let text = serde_json::to_string(source.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &text,
            &assets,
            synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(text.len()),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), old);
        let copied = registry
            .copy_independent_with(
                source.clone(),
                &[],
                limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap();
        let after = copied.snapshot();
        let new = after.document().data();
        let new_tracks: Vec<_> = new
            .tracks
            .iter()
            .filter_map(|t| match t {
                Track::Instrument(t) => Some(t.id),
                Track::Automation(_) => None,
            })
            .collect();
        assert_eq!(new.mod_grids.len(), 2);
        for (old, new) in old.mod_grids.iter().zip(&new.mod_grids) {
            let old = old.data();
            let new = new.data();
            assert_eq!(new.name, old.name);
            assert_eq!(
                new.assigned_tracks,
                vec![new_tracks[1], new_tracks[0], new_tracks[1]]
            );
            assert_eq!(
                old.nodes.iter().map(|n| &n.description).collect::<Vec<_>>(),
                new.nodes.iter().map(|n| &n.description).collect::<Vec<_>>()
            );
            let endpoint_order = |grid: &ModGridCandidate| {
                grid.edges
                    .iter()
                    .map(|edge| {
                        (
                            grid.nodes
                                .iter()
                                .find(|n| n.id == edge.from.node)
                                .unwrap()
                                .description
                                .clone(),
                            grid.nodes
                                .iter()
                                .find(|n| n.id == edge.to.node)
                                .unwrap()
                                .description
                                .clone(),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(endpoint_order(old), endpoint_order(new));
        }
        let mut old_input: Value = serde_json::from_str(&text).unwrap();
        old_input["mod_grids"][0]
            .as_object_mut()
            .unwrap()
            .remove("version");
        assert!(
            serde_json::from_str::<ProjectCandidate>(&old_input.to_string())
                .unwrap_err()
                .to_string()
                .contains("missing field `version`")
        );
    }

    #[test]
    fn ordinary_selected_copy_appends_source_order_after_existing_destination_grids() {
        let (candidate, assets) = grid_fixture();
        let (mut candidate, assets) = enrich(candidate, assets);
        let tracks: Vec<_> = candidate
            .tracks
            .iter()
            .filter_map(|track| match track {
                Track::Instrument(track) => Some(track.id),
                Track::Automation(_) => None,
            })
            .collect();
        for grid in &mut candidate.mod_grids {
            let mut ordered = grid.candidate();
            ordered.nodes.reverse();
            ordered.edges.reverse();
            ordered.assigned_tracks = vec![tracks[1], tracks[0], tracks[1]];
            *grid = ModGridDefinition::try_from(ordered).unwrap();
        }
        candidate.mod_grids.reverse();
        let mut registry = registry();
        let mut destination = open(&mut registry, 1, candidate, assets);
        let source = destination.snapshot();
        let before = destination.snapshot();
        let data = source.document().data();
        let original = serde_json::to_vec(source.document()).unwrap();
        assert_eq!(data.mod_grids.len(), 2);
        assert!(data.mod_grids[0].data().id > data.mod_grids[1].data().id);
        for grid in &data.mod_grids {
            assert!(grid.data().nodes[0].id > grid.data().nodes[1].id);
            assert!(grid.data().edges[0].id > grid.data().edges[1].id);
        }
        let selected: Vec<_> = data
            .mod_grids
            .iter()
            .flat_map(|grid| {
                let layout = data
                    .editor
                    .layouts
                    .iter()
                    .find(|layout| layout.scope.graph() == Some(grid.data().id))
                    .unwrap();
                [
                    EntityIdentity::of(grid.data().id),
                    EntityIdentity::of(layout.id),
                ]
            })
            .collect();
        let plan = destination
            .plan_copy_identities(source.clone(), selected)
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        let prepared = destination
            .prepare_copy(&plan, &bindings, policies(), limits())
            .unwrap();
        assert!(destination.is_current(&before));
        assert_eq!(
            serde_json::to_vec(destination.snapshot().document()).unwrap(),
            original
        );
        assert_eq!(
            destination.commit(prepared).unwrap().effect(),
            SnapshotEffect::Published
        );
        let after = destination.snapshot();
        let pool = &after.document().data().mod_grids;
        assert_eq!(pool.len(), 4);
        assert_eq!(&pool[..2], data.mod_grids.as_slice());
        assert_eq!(
            pool[2..]
                .iter()
                .map(|grid| grid.data().id)
                .collect::<Vec<_>>(),
            data.mod_grids
                .iter()
                .map(|grid| mapped(&plan, grid.data().id))
                .collect::<Vec<_>>()
        );
        // Identity-valued fields are rewritten through the actual copy plan;
        // retained references remain the same concrete owners in this root.
        let mut mapping = std::collections::BTreeMap::new();
        for retained in [
            tracks[0].as_u64(),
            tracks[1].as_u64(),
            data.instruments[0].id.as_u64(),
            data.instruments[0].patch.id.as_u64(),
            data.instruments[0].channel.id.as_u64(),
            patch_sampler(data).as_u64(),
            data.master.id.as_u64(),
            data.returns[0].id.as_u64(),
            data.sampling.maps()[0].id().as_u64(),
        ] {
            let text = retained.to_string();
            mapping.insert(text.clone(), text);
        }
        for (src, dst) in plan.mappings() {
            mapping.insert(
                src.ordinal().as_u64().to_string(),
                dst.ordinal().as_u64().to_string(),
            );
        }
        for (source, copied) in data.mod_grids.iter().zip(&pool[2..]) {
            let mut expected = serde_json::to_value(source).unwrap();
            remap_serialized_ids(&mut expected, "", &mapping);
            assert_eq!(serde_json::to_value(copied).unwrap(), expected);
            assert_eq!(
                copied.data().assigned_tracks,
                vec![tracks[1], tracks[0], tracks[1]]
            );
            for (old, new) in source.data().nodes.iter().zip(&copied.data().nodes) {
                assert_eq!(new.id, mapped(&plan, old.id));
            }
            for (old, new) in source.data().edges.iter().zip(&copied.data().edges) {
                assert_eq!(new.id, mapped(&plan, old.id));
                assert_eq!(new.from.node, mapped(&plan, old.from.node));
                assert_eq!(new.to.node, mapped(&plan, old.to.node));
            }
        }
        let text = serde_json::to_string(after.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &text,
            after.assets(),
            synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(text.len()),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), after.document().data());
        assert_eq!(serde_json::to_vec(source.document()).unwrap(), original);
    }

    #[test]
    fn selected_graph_copy_requires_deliberate_bindings_and_atomically_rewrites_owned_and_editor_ids()
     {
        let (candidate, assets) = grid_fixture();
        let mut registry = registry();
        let source_owner = open(&mut registry, 1, candidate, assets);
        let source = source_owner.snapshot();
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([9; 16])));
        let (candidate, assets) = fixture_with_allocation(authority.snapshot().clone());
        let mut destination = open(&mut registry, 2, candidate, assets);
        let before = destination.snapshot();
        let data = source.document().data();
        let graph = &data.mod_grids[0];
        let layout = data
            .editor
            .layouts
            .iter()
            .find(|l| l.scope.graph() == Some(graph.data().id))
            .unwrap();
        let plan = destination
            .plan_copy_identities(
                source.clone(),
                [
                    EntityIdentity::of(graph.data().id),
                    EntityIdentity::of(layout.id),
                ],
            )
            .unwrap();
        assert!(
            matches!(destination.prepare_copy(&plan, &plan.model_bindings().unwrap(), policies(), limits()),
            Err(CopyModelError::Reference(CopyReferenceError::MissingBinding(id)))
                if id == EntityIdentity::of(data.tracks[0].id()))
        );
        assert!(destination.is_current(&before));
        assert_eq!(destination.snapshot().document(), before.document());
        let mut bindings = plan.model_bindings().unwrap();
        bind_external(&mut bindings, data, before.document().data());
        let incomplete = destination
            .plan_copy_identities(source.clone(), [EntityIdentity::of(graph.data().id)])
            .unwrap();
        let mut complete_bindings = incomplete.model_bindings().unwrap();
        bind_external(&mut complete_bindings, data, before.document().data());
        assert!(matches!(
            destination.prepare_copy(&incomplete, &complete_bindings, policies(), limits()),
            Err(CopyModelError::LayoutNotSelected(_))
        ));
        let partial = destination
            .plan_copy_identities(
                source.clone(),
                [EntityIdentity::of(graph.data().nodes[0].id)],
            )
            .unwrap();
        assert!(matches!(
            destination.prepare_copy(
                &partial,
                &partial.model_bindings().unwrap(),
                policies(),
                limits()
            ),
            Err(CopyModelError::ModGridCoverage(_))
        ));
        let mut unused = plan.model_bindings().unwrap();
        bind_external(&mut unused, data, before.document().data());
        unused
            .bind(data.default_tuning, before.document().data().default_tuning)
            .unwrap();
        assert!(
            matches!(destination.prepare_copy(&plan, &unused, policies(), limits()), Err(CopyModelError::UnusedReferenceBinding(id)) if id == EntityIdentity::of(data.default_tuning))
        );
        let cap = CopyLimits {
            selected_entities: CopyEntityCount::new(0),
            ..limits()
        };
        assert!(matches!(
            destination.prepare_copy(&plan, &bindings, policies(), cap),
            Err(CopyModelError::Admission(
                CopyAdmissionError::SelectedEntities { .. }
            ))
        ));
        assert!(destination.is_current(&before));
        assert_eq!(
            destination.snapshot().document().data().allocation,
            before.document().data().allocation
        );
        let prepared = destination
            .prepare_copy(&plan, &bindings, policies(), limits())
            .unwrap();
        assert_eq!(
            destination.commit(prepared).unwrap().effect(),
            SnapshotEffect::Published
        );
        let current = destination.snapshot();
        let copied = &current.document().data().mod_grids[0];
        assert_eq!(copied.data().id, mapped(&plan, graph.data().id));
        let mut id_map: std::collections::BTreeMap<_, _> = plan
            .mappings()
            .map(|(src, dst)| {
                (
                    src.ordinal().as_u64().to_string(),
                    dst.ordinal().as_u64().to_string(),
                )
            })
            .collect();
        let target = before.document().data();
        for (src, dst) in [
            (data.tracks[0].id().as_u64(), target.tracks[0].id().as_u64()),
            (data.tracks[1].id().as_u64(), target.tracks[1].id().as_u64()),
            (
                data.instruments[0].id.as_u64(),
                target.instruments[0].id.as_u64(),
            ),
            (
                data.instruments[0].patch.id.as_u64(),
                target.instruments[0].patch.id.as_u64(),
            ),
            (
                data.instruments[0].channel.id.as_u64(),
                target.instruments[0].channel.id.as_u64(),
            ),
            (patch_sampler(data).as_u64(), patch_sampler(target).as_u64()),
            (data.master.id.as_u64(), target.master.id.as_u64()),
            (data.returns[0].id.as_u64(), target.returns[0].id.as_u64()),
            (
                data.sampling.maps()[0].id().as_u64(),
                target.sampling.maps()[0].id().as_u64(),
            ),
        ] {
            id_map.insert(src.to_string(), dst.to_string());
        }
        let mut expected = serde_json::to_value(graph).unwrap();
        remap_serialized_ids(&mut expected, "", &id_map);
        assert_eq!(serde_json::to_value(copied).unwrap(), expected);

        assert_eq!(
            copied.data().assigned_tracks,
            vec![before.document().data().tracks[0].id()]
        );
        for (old, new) in graph.data().nodes.iter().zip(&copied.data().nodes) {
            assert_eq!(new.id, mapped(&plan, old.id));
            assert_eq!(new.description, old.description);
        }
        for (old, new) in graph.data().edges.iter().zip(&copied.data().edges) {
            assert_eq!(new.id, mapped(&plan, old.id));
            assert_eq!(new.from.node, mapped(&plan, old.from.node));
            assert_eq!(new.to.node, mapped(&plan, old.to.node));
            assert_eq!(new.from.port, old.from.port);
            assert_eq!(new.to.port, old.to.port);
        }
        let ModGridConfig::Target {
            target: ModGridTarget::Absolute(target),
            ..
        } = &copied.data().nodes[8].config
        else {
            panic!()
        };
        assert_eq!(
            target.owner,
            TargetOwner::Node(patch_sampler(before.document().data()))
        );
        let copied_layout = current
            .document()
            .data()
            .editor
            .layouts
            .iter()
            .find(|l| l.scope.graph() == Some(copied.data().id))
            .unwrap();
        assert_eq!(copied_layout.id, mapped(&plan, layout.id));
        for (old, new) in layout.nodes.iter().zip(&copied_layout.nodes) {
            assert_eq!(new.node, mapped(&plan, old.node));
            assert_eq!(new.position, old.position);
        }
        assert!(source_owner.is_current(&source));
    }
    #[test]
    fn independent_copy_rebinds_every_pool_reference_into_the_new_namespace() {
        let (candidate, assets) = grid_fixture();
        let mut registry = registry();
        let source_owner = open(&mut registry, 1, candidate, assets);
        let source = source_owner.snapshot();
        let copied = registry
            .copy_independent_with(
                source.clone(),
                &[],
                limits(),
                |b| {
                    b.fill(42);
                    Ok(())
                },
                |b| {
                    b.fill(2);
                    Ok(())
                },
            )
            .unwrap();
        let target = copied.snapshot();
        let data = target.document().data();
        assert_ne!(
            data.allocation.namespace(),
            source.document().data().allocation.namespace()
        );
        let graph = &data.mod_grids[0];
        let original = &source.document().data().mod_grids[0];
        assert_eq!(graph.data().name, original.data().name);
        let track0 = data
            .tracks
            .iter()
            .find(|t| matches!(t, Track::Instrument(_)))
            .unwrap()
            .id();
        let track1 = data
            .tracks
            .iter()
            .filter(|t| matches!(t, Track::Instrument(_)))
            .nth(1)
            .unwrap()
            .id();
        assert_eq!(graph.data().assigned_tracks, vec![track0]);
        assert!(
            matches!(graph.data().nodes[5].config,ModGridConfig::AudioTap {source:ModGridAudioTap::TrackSourceChannel {track,..}} if track==track1)
        );
        assert!(
            matches!(graph.data().nodes[6].config,ModGridConfig::AudioTap {source:ModGridAudioTap::Point(AudioTap {owner:AudioTapOwner::Channel(channel),..})} if channel==data.instruments[0].channel.id)
        );
        assert!(
            matches!(graph.data().nodes[7].config,ModGridConfig::AudioTap {source:ModGridAudioTap::Point(AudioTap {owner:AudioTapOwner::Bus(bus),..})} if bus==data.returns[0].id)
        );
        let ModGridConfig::Module { definition, seed } = &graph.data().nodes[1].config else {
            panic!()
        };
        assert!(seed.is_none());
        let NodeDefinition::Sampler(sampler) = definition.as_ref() else {
            panic!()
        };
        assert_eq!(sampler.map, data.sampling.maps()[0].id());
        for (index, owner) in [
            (8, TargetOwner::Node(patch_sampler(data))),
            (9, TargetOwner::Track(track1)),
            (10, TargetOwner::Instance(data.instruments[0].id)),
            (11, TargetOwner::Patch(data.instruments[0].patch.id)),
            (12, TargetOwner::Bus(data.master.id)),
        ] {
            let ModGridConfig::Target {
                target: ModGridTarget::Absolute(target),
                ..
            } = &graph.data().nodes[index].config
            else {
                panic!()
            };
            assert_eq!(target.owner, owner);
        }
        let ModGridConfig::Module {
            seed: Some(seed), ..
        } = graph.data().nodes[0].config
        else {
            panic!()
        };
        assert_eq!(seed.as_u64(), u64::MAX);
        assert_eq!(
            graph.data().nodes[13].config,
            original.data().nodes[13].config
        );
        let layout = data
            .editor
            .layouts
            .iter()
            .find(|l| l.scope.graph() == Some(graph.data().id))
            .unwrap();
        assert_eq!(layout.nodes.len(), graph.data().nodes.len());
        for (position, node) in layout.nodes.iter().zip(&graph.data().nodes) {
            assert_eq!(position.node, node.id);
            let old_position = source
                .document()
                .data()
                .editor
                .layouts
                .iter()
                .find(|layout| layout.scope.graph() == Some(original.data().id))
                .unwrap()
                .nodes
                .iter()
                .find(|old| old.position == position.position)
                .unwrap();
            let old_index = original
                .data()
                .nodes
                .iter()
                .position(|old| old.id == old_position.node)
                .unwrap();
            assert_eq!(position.node, graph.data().nodes[old_index].id);
        }
        let census = target.document().identity_table().unwrap();
        assert_eq!(census.namespace(), data.allocation.namespace());
        census.require(graph.data().id).unwrap();
        assert!(source_owner.is_current(&source));
    }
    #[test]
    fn mod_grid_nodes_cannot_widen_existing_automation_or_placement_roles() {
        use synth_project_v2::timeline::{
            LoopMode, NodeBinding, NodeBindingSlot, PatternPlacement, Placement,
        };
        let (mut candidate, assets) = grid_fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let slot = mint(&mut batch);
        candidate.patterns[0].node_slots.push(NodeBindingSlot {
            id: slot,
            name: "Slot".into(),
        });
        candidate
            .placements
            .push(Placement::Pattern(PatternPlacement {
                id: mint(&mut batch),
                pattern: candidate.patterns[0].id,
                track: candidate.tracks[0].id(),
                start: SongTick::new(0),
                length_override: None,
                loop_mode: LoopMode::Clip,
                transpose: Transpose::try_from(Semitones::new(0.0).unwrap()).unwrap(),
                gain: gain(1.0),
                node_bindings: vec![NodeBinding {
                    slot,
                    node: Some(candidate.instruments[0].patch.graph.nodes[0].id),
                }],
            }));
        let lane = TrackAutomationLane {
            id: mint(&mut batch),
            target: TrackLaneTarget::Absolute(candidate.automation[0].target.clone()),
            points: vec![],
        };
        let Track::Instrument(track) = &mut candidate.tracks[0] else {
            panic!()
        };
        track.automation.push(lane);
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        assert_eq!(
            candidate
                .clone()
                .validate(&assets)
                .unwrap()
                .data()
                .mod_grids
                .len(),
            1
        );
        for node in &candidate.mod_grids[0].data().nodes {
            for context in 0..5 {
                let mut bad = candidate.clone();
                match context {
                    0 => bad.automation[0].target.owner = TargetOwner::Node(node.id),
                    1 => {
                        let Track::Instrument(track) = &mut bad.tracks[0] else {
                            panic!()
                        };
                        let TrackLaneTarget::Absolute(target) = &mut track.automation[0].target
                        else {
                            panic!()
                        };
                        target.owner = TargetOwner::Node(node.id);
                    }
                    2 => {
                        let track = bad
                            .tracks
                            .iter_mut()
                            .find_map(|track| {
                                if let Track::Automation(track) = track {
                                    Some(track)
                                } else {
                                    None
                                }
                            })
                            .unwrap();
                        track.target = Some(TargetOwner::Node(node.id));
                    }
                    3 => {
                        let Placement::Pattern(placement) = &mut bad.placements[0] else {
                            panic!()
                        };
                        placement.node_bindings[0].node = Some(node.id);
                    }
                    4 => change_grid(&mut bad, |grid| {
                        let ModGridConfig::Target {
                            target: ModGridTarget::Absolute(target),
                            ..
                        } = &mut grid.nodes[8].config
                        else {
                            panic!()
                        };
                        target.owner = TargetOwner::Node(node.id);
                    }),
                    _ => unreachable!(),
                }
                assert!(
                    matches!(bad.validate(&assets), Err(DocumentError::NodeRole { target, .. }) if target == EntityIdentity::of(node.id)),
                    "node {:?}, context {context}",
                    node.id
                );
            }
        }
    }
    #[test]
    fn mod_grids_cannot_fill_pattern_or_note_grid_reference_roles() {
        let (candidate, assets) = grid_fixture();
        let graph = candidate.mod_grids[0].data().id;
        for field in ["pattern.note_graph", "note.note_graph"] {
            let mut bad = candidate.clone();
            if field == "pattern.note_graph" {
                bad.patterns[0].note_graph = Some(graph);
            } else {
                bad.patterns[0].notes[0].note_graph = Some(graph);
            }
            assert!(
                matches!(bad.validate(&assets), Err(DocumentError::GraphRole { field: actual, target }) if actual == field && target == EntityIdentity::of(graph))
            );
        }
    }
    #[test]
    fn mod_grid_nodes_do_not_allow_script_bindings_to_escape_their_dsp_graph() {
        let (mut candidate, assets) = grid_fixture();
        let target = candidate.mod_grids[0].data().nodes[0].id;
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let node: NodeId = mint(&mut batch);
        let state: ScriptStateId = mint(&mut batch);
        let definition = serde_json::from_value(
            json!({"version":2,"domain":"control","source":"out = 0","state":state,
            "parameter_state":{"history":{"next":"0","entries":[]},"values":[]},
            "bindings":{"rows":[{"selector":{"module":"outside","instance":1,"member":"out"},
                "target":{"signal":{"node":target,"port":"out"}}}]}}),
        )
        .unwrap();
        candidate.instruments[0].patch.graph.nodes.push(GraphNode {
            id: node,
            description: String::new(),
            definition: NodeDefinition::Script(definition),
        });
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        assert!(
            matches!(candidate.validate(&assets),Err(DocumentError::ScriptBinding { owner, .. }) if owner == node)
        );
    }
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/mod_grid_reference_models.rs"
    ));
}

#[path = "support/reference_copy_cases.rs"]
mod reference_copy_cases;

#[test]
fn note_delay_request_copy_retains_maximum_raw_values_and_checked_version() {
    use synth_project_v2::{
        authoring::revision::{OpenInstanceCount, OpenInstanceRegistry},
        note_grid::*,
    };
    let (mut candidate, assets) = note_grid_fixture();
    candidate.note_graphs[0].nodes[10].config = NoteGridConfig::Delay {
        version: NoteDelayVersion,
        delay: DelayTickRequest::new(u32::MAX),
        repeats: DelayRepeatRequest::new(255),
        feedback: unit(0.5),
    };
    let document = candidate.validate(&assets).unwrap();
    let bytes = serde_json::to_vec(&document).unwrap();
    let restored = serde_json::from_slice::<ProjectCandidate>(&bytes)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(document, restored);
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(3));
    let owner = registry
        .open_with(restored.candidate(), assets, |bytes| {
            bytes.fill(1);
            Ok(())
        })
        .unwrap();
    let source = owner.snapshot();
    let copied = registry
        .copy_independent_with(
            source.clone(),
            &[],
            complete_copy_conformance::limits(),
            |bytes| {
                bytes.fill(42);
                Ok(())
            },
            |bytes| {
                bytes.fill(2);
                Ok(())
            },
        )
        .unwrap();
    let copied = copied.snapshot();
    assert_ne!(
        source.document().data().allocation.namespace(),
        copied.document().data().allocation.namespace()
    );
    for document in [source.document(), copied.document()] {
        let NoteGridConfig::Delay {
            version: NoteDelayVersion,
            delay,
            repeats,
            ..
        } = document.data().note_graphs[0].nodes[10].config
        else {
            panic!()
        };
        assert_eq!(delay.requested(), u32::MAX);
        assert_eq!(repeats.requested(), 255);
        assert_eq!(delay.effective_spacing(), None);
        assert_eq!(repeats.effective().get(), 16);
    }
    assert!(owner.is_current(&source));
}

#[test]
fn delay_occurrence_ordinals_use_effective_entitlement_instead_of_raw_request() {
    use synth_project_v2::{note_grid::*, occurrence::*};
    for raw_spacing in [0, 1, 7680, 7681, u32::MAX] {
        let (document, assets, placement) = occurrence_fixture();
        let mut candidate = document.candidate();
        let node = candidate.note_graphs[0].nodes[10].id;
        candidate.note_graphs[0].nodes[10].config = NoteGridConfig::Delay {
            version: NoteDelayVersion,
            delay: DelayTickRequest::new(raw_spacing),
            repeats: DelayRepeatRequest::new(255),
            feedback: unit(1.0),
        };
        let document = candidate.validate(&assets).unwrap();
        let pattern = &document.data().patterns[0];
        let source = document
            .note_occurrence(
                placement,
                pattern.notes[0].id,
                PlacementPass::new(0),
                TransportPass::new(0),
            )
            .unwrap();
        for index in [0, 1, 16, 17, 255] {
            let step = EmissionStep::Node {
                host: NoteHost::Pattern(pattern.id),
                node,
                role: EmissionRole::DelayEcho(EmissionOrdinal::new(index)),
            };
            let emitted = document.append_note_emission(&source, step);
            if (1..=7680).contains(&raw_spacing) && (1..=16).contains(&index) {
                assert!(emitted.is_ok());
            } else {
                assert_eq!(emitted, Err(OccurrenceError::Ordinal));
            }
        }
    }
}

#[path = "support/note_grid_storage.rs"]
mod note_grid_storage;
