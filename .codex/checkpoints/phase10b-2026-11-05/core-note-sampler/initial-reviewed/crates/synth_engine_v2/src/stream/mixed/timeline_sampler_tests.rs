//! The direct sampler address through the real mixed Stop/seek/start owner.
use super::*;
use crate::{
    quantities::SampleRate,
    sample::{
        PitchTracking, PlayDirection, PlayMode, PlaybackRegion, PreparedSample, SampleFrame,
        SampleMap, SampleMapRef, SampleRef, SampleZone,
    },
};

fn prepared(compiled_first: bool, mode: PlayMode) -> MixedJoinedPrepared {
    let compiled = NoteProducerDeclaration {
        compiled: true,
        simultaneous_notes: HeldNoteCount::measured(2),
        simultaneous_holds: EventCount::NONE,
    };
    let live = NoteProducerDeclaration {
        compiled: false,
        simultaneous_holds: EventCount::measured(2),
        ..compiled
    };
    let sample = PreparedSample::prepare(
        vec![0.25; 4096],
        ChannelLayout::Mono,
        SampleRate::new(48_000.0).unwrap(),
    )
    .unwrap();
    let zone = SampleZone::new(
        SampleRef::new(0),
        key(60),
        PlaybackRegion::new(SampleFrame::new(0), SampleFrame::new(4096)).unwrap(),
    );
    let ir = GraphIr::builder()
        .sample(sample)
        .sample_map(SampleMap::new(vec![zone]))
        .node(
            SOURCE,
            IrNodeKind::NoteSampler {
                pitch_tracking: PitchTracking::Fixed,
                fine_tune: crate::quantities::Cents::ZERO,
                map: SampleMapRef::new(0),
                level: Amplitude::UNITY,
                velocity_sensitivity: NormalizedLevel::ZERO,
                start_offset: NormalizedLevel::ZERO,
                play_mode: mode,
                direction: PlayDirection::Reverse,
            },
            ExecutionScope::Voice,
        )
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .tuning(
            ExecutionScope::Voice,
            crate::tuning::PreparedTuning::equal_temperament().unwrap(),
        )
        .declaring(PlanDeclarations {
            note_producers: if compiled_first {
                vec![compiled, live]
            } else {
                vec![live, compiled]
            },
            held_notes: HeldNoteCount::measured(4),
            ..PlanDeclarations::default()
        })
        .build()
        .unwrap();
    let plan = compile(&ir, &RenderConfig::new(mixed_profile()))
        .into_plan()
        .unwrap();
    bound_address(plan, SOURCE)
}

#[test]
fn direct_reverse_sampler_compiled_stop_cuts_only_compiled_rows_and_start_restores_its_context() {
    for compiled_first in [false, true] {
        for mode in [PlayMode::OneShot, PlayMode::Sustain] {
            let mut reference = None;
            for pattern in PARTITIONS {
                let mut driver = Driver::new(prepared(compiled_first, mode), pattern);
                let live = driver
                    .audio
                    .offer_test_note_on(SampleTime::ZERO, key(48), NoteVelocity::FULL)
                    .unwrap();
                driver
                    .audio
                    .offer_live_note_off(SampleTime::new(560), live)
                    .unwrap();
                let (driver, held) = driver.run(Script::StopStart);
                assert_eq!(held, vec![Some(PlanPosition::new(HELD))]);
                assert!(driver.samples[..64].iter().all(|v| *v == 0.0));
                // The initial schedule already starts the compiled note at
                // plan frame 10, before the later armed adoption at engine 64.
                assert_eq!(&driver.samples[64..74], &[0.25; 10]);
                assert_eq!(&driver.samples[74..256], &[0.5; 182]);
                // No fading compiled tail and no accidental live cut at Stop.
                assert_eq!(&driver.samples[256..384], &[0.25; 128]);
                assert_eq!(&driver.samples[384..450], &[0.5; 66]);
                if let Some(previous) = &reference {
                    assert_eq!(&driver.samples, previous);
                } else {
                    reference = Some(driver.samples);
                }
            }
        }
    }
}

#[test]
fn direct_sampler_seek_while_stopped_keeps_live_playback_and_no_old_compiled_zone_restarts() {
    for compiled_first in [false, true] {
        for pattern in PARTITIONS {
            let mut driver = Driver::new(prepared(compiled_first, PlayMode::OneShot), pattern);
            let live = driver
                .audio
                .offer_test_note_on(SampleTime::ZERO, key(48), NoteVelocity::FULL)
                .unwrap();
            driver
                .audio
                .offer_live_note_off(SampleTime::new(560), live)
                .unwrap();
            let (driver, held) = driver.run(Script::StoppedSeekStart);
            assert_eq!(
                held,
                vec![
                    Some(PlanPosition::new(HELD)),
                    Some(PlanPosition::new(SEEK_TO))
                ]
            );
            assert_eq!(&driver.samples[256..], &[0.25; FRAMES - 256]);
        }
    }
}
