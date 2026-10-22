//! Phase 9: arrangement lowering held against V1's own sequencer and voice allocator.
//!
//! Every comparison here runs **actual current V1** as its oracle rather than a model of it:
//! `SequencerEngine` walks the song tick by tick and emits its note events — placement
//! repetition and clipping through `pattern_tick_at`, the same-key tie it coalesces, the
//! release at the song's end — and `VoiceAllocator` receives them exactly as
//! `route_sequencer_events` delivers them, so a voice's gate ends where V1's polyphonic
//! `note_off` moves it out of `Active`. That allocator releases **every** active voice on the
//! released pitch, so a first release does end a later overlapping note of the same key in
//! V1; the lowering must reproduce that, not an own-occurrence rule V1 does not have.
//!
//! The lowered side is paired the way the compiled stream pairs it — a release closes the
//! newest open note on the slot with its key — so a lowering that emitted each note's own
//! authored release would be caught swapping two same-key occurrences.
//!
//! The oracle's allocator holds 64 voices and is never processed, so no voice returns to
//! idle and none is stolen: the release law is independent of the voice count, and the
//! voice limit itself is held by a separate refusal test. Ticks are mapped to frames through
//! the lowerer's own tempo map; that mapping is its own law and is not what these tests judge.

use std::sync::Arc;

use super::*;
use synth_engine_v2::schedule::CompiledPayload;
use synth_sequencer::{
    Duration, PatternId, PatternTick, Pitch, PlacementLoopMode, Song, Tick, TrackId, Velocity,
};

/// One voice gate: onset frame, key, release frame, velocity bits.
type Gate = (u64, u8, u64, u32);

/// One authored note: start, duration and MIDI key.
type Authored = (u32, u32, u8);

/// A one-track song at `bpm` holding one pattern of `length` ticks and `notes`, in storage
/// order, unplaced.
fn pattern_song(bpm: f32, length: u32, notes: &[Authored]) -> (Song, PatternId, TrackId) {
    let mut song = Song::default();
    song.default_tempo = synth_core::Bpm::new(bpm);
    let pattern = song.create_pattern(Duration(length));
    let track = song.create_track("track");
    let target = song.pattern_mut(pattern).expect("the pattern resolves");
    for (index, (start, duration, key)) in notes.iter().enumerate() {
        // Distinct velocities, so a lowering that swapped two same-key occurrences' onsets
        // would be seen in the velocity column too.
        let velocity = 0.5 + 0.03 * index as f32;
        let id = target.add_note(
            PatternTick(*start),
            Pitch::new(*key).expect("a valid key"),
            Velocity::new(velocity),
        );
        target.note_mut(id).expect("the note resolves").duration = Some(Duration(*duration));
    }
    (song, pattern, track)
}

/// Place `pattern` on `track` at `start` with an override and a mode.
fn place(
    song: &mut Song,
    pattern: PatternId,
    track: TrackId,
    start: u64,
    length: Option<u32>,
    mode: PlacementLoopMode,
) {
    assert!(song.place_pattern(pattern, track, Tick(start)));
    assert!(song.set_placement_length(pattern, track, Tick(start), length.map(Duration)));
    assert!(song.set_placement_loop_mode(pattern, track, Tick(start), mode));
}

/// Every event V1's sequencer emits for `song`, from play to its own stop at the song's end.
fn v1_events(song: &Song) -> Vec<synth_sequencer::SequencerEvent> {
    use synth_engine::{PlayState, SequencerEngine};
    let shared = Arc::new(synth_sequencer::SharedSong::new(song.clone()));
    let mut sequencer = SequencerEngine::with_song(shared, synth_core::SampleRate::new(48_000.0));
    sequencer.play();
    let mut events = Vec::new();
    let mut blocks = 0_u32;
    while sequencer.play_state() == PlayState::Playing {
        sequencer.process(synth_core::SampleCount::new(512), &mut events);
        blocks += 1;
        assert!(blocks < 1_000_000, "V1 must reach its song end");
    }
    events
}

/// What V1 sounds for the fixture instrument: every voice gate, in ticks, sorted.
///
/// A note-on reaches the allocator with its legato flag, as `route_sequencer_events` passes
/// it; glide and vibrato move a voice's pitch, not its gate, and are left out.
fn v1_gates_in_ticks(song: &Song) -> Vec<Gate> {
    use synth_engine::VoiceState;
    use synth_engine::voice_allocator::{AllocatorConfig, VoiceAllocator};
    use synth_sequencer::SequencerEvent;

    let mut allocator = VoiceAllocator::new(AllocatorConfig {
        max_voices: synth_core::VoiceCount::new(64),
        ..AllocatorConfig::default()
    });
    let events = v1_events(song);

    let mut open: Vec<(synth_engine::VoiceId, u64, u8, u32)> = Vec::new();
    let mut gates = Vec::new();
    for event in events {
        match event {
            SequencerEvent::NoteOn {
                tick,
                pitch,
                velocity,
                instrument: id,
                legato,
                ..
            } if id == instrument() => {
                let voice = allocator
                    .note_on_expr(
                        synth_core::MidiNote::new(pitch.as_midi()),
                        velocity,
                        synth_engine::voice::NoteTrigger {
                            legato,
                            ..synth_engine::voice::NoteTrigger::default()
                        },
                    )
                    .expect("the oracle never runs out of voices");
                open.push((voice, tick.0, pitch.as_midi(), velocity.as_f32().to_bits()));
            }
            SequencerEvent::NoteOff {
                tick,
                pitch,
                instrument: id,
            } if id == instrument() => {
                allocator.note_off(synth_core::MidiNote::new(pitch.as_midi()));
                // Every voice this release moved out of `Active` ends its gate here.
                open.retain(|(voice, on, key, velocity)| {
                    let held = allocator.voices().iter().any(|candidate| {
                        candidate.id == *voice
                            && matches!(candidate.state, VoiceState::Active { .. })
                    });
                    if !held {
                        gates.push((*on, *key, tick.0, *velocity));
                    }
                    held
                });
            }
            _ => {}
        }
    }
    assert!(
        open.is_empty(),
        "V1 releases every voice by its stop: {open:?}"
    );
    gates.sort_unstable();
    gates
}

/// [`v1_gates_in_ticks`] with both edges mapped to frames through the lowerer's tempo map.
fn v1_gates(song: &Song) -> Vec<Gate> {
    let mut ignored = Vec::new();
    let tempo = crate::lowering::performance::lower_tempo(
        song,
        SampleRate::new(48_000.0).expect("a real rate"),
        &mut ignored,
    )
    .expect("the fixture's tempo map builds");
    let frame = |tick: u64| {
        tempo
            .position_of(synth_engine_v2::tempo::MusicalTick::new(tick))
            .expect("the fixture's ticks fit")
            .as_u64()
    };
    let mut gates: Vec<Gate> = v1_gates_in_ticks(song)
        .into_iter()
        .map(|(on, key, off, velocity)| (frame(on), key, frame(off), velocity))
        .collect();
    gates.sort_unstable();
    gates
}

/// The lowering's note edges, paired as the compiled stream pairs them: a release closes the
/// newest open note with its key. Panics on a release with nothing to close, which the
/// stamper would refuse.
fn paired(events: &[synth_engine_v2::offline::OfflineEvent]) -> Vec<Gate> {
    let mut open: Vec<(u64, u8, u32)> = Vec::new();
    let mut gates = Vec::new();
    for event in events {
        let frame = event.time().as_u64();
        match event.payload() {
            CompiledPayload::NoteOn { key, velocity, .. } => {
                open.push((frame, key.as_u8(), velocity.as_f32().to_bits()));
            }
            CompiledPayload::NoteOff { key, .. } => {
                let index = open
                    .iter()
                    .rposition(|(_, open_key, _)| *open_key == key.as_u8())
                    .unwrap_or_else(|| panic!("a release at {frame} with nothing open"));
                let (on, key, velocity) = open.remove(index);
                gates.push((on, key, frame, velocity));
            }
            CompiledPayload::Bend { .. } | CompiledPayload::Expression { .. } => {
                panic!("the arrangement lowers no per-note expression event, got one at {frame}")
            }
            CompiledPayload::SetParameter { .. } | CompiledPayload::Controller(_) => {}
        }
    }
    assert!(
        open.is_empty(),
        "every lowered note-on is released: {open:?}"
    );
    gates.sort_unstable();
    gates
}

/// The lowering of `song`, which must not be refused.
fn lowered(song: &Song) -> super::super::performance::LoweredPerformance {
    let (modules, connections) = corpus_patch("sine");
    let (_, performance) = lowered_performance(&modules, &connections, song);
    assert!(!performance.refused(), "{:?}", performance.diagnostics);
    performance
}

/// The lowered gates equal V1's, and the V2 render accepts the stream: stamping pairs every
/// release and the render is audible.
fn assert_v1_gates(song: &Song) -> Vec<Gate> {
    let performance = lowered(song);
    let gates = paired(&performance.events);
    assert_eq!(gates, v1_gates(song), "lowered gates against V1's");
    let times: Vec<u64> = performance
        .events
        .iter()
        .map(|event| event.time().as_u64())
        .collect();
    assert!(times.is_sorted(), "events ascend in time");

    let (modules, connections) = corpus_patch("sine");
    let rendered = super::super::render::smoke_render(
        &saved_instrument(modules, connections),
        song,
        &crate::project::GlobalProjectState::default(),
        harness_profile(),
        FrameCount::new(4_800),
    );
    assert!(
        !rendered
            .diagnostics
            .iter()
            .any(|d| d.severity() == Severity::Refused),
        "{:?}",
        rendered.diagnostics
    );
    // A stream of zero-length gates is near-silent in both engines; anything longer sounds.
    if gates.iter().any(|(on, _, off, _)| off > on) {
        assert!(rendered.is_audible(), "{:?}", rendered.diagnostics);
    }
    gates
}

/// The capability a lowering's first refusal names.
fn refusal(performance: &super::super::performance::LoweredPerformance) -> Option<&'static str> {
    performance
        .diagnostics
        .iter()
        .find_map(|d| match (d.severity(), d.reason()) {
            (Severity::Refused, LoweringReason::OwnedByLaterPhase { capability, .. }) => {
                Some(*capability)
            }
            _ => None,
        })
}

/// The refusal the lowering of `song` records, from its note walk.
fn refused_capability(song: &Song) -> &'static str {
    let (modules, connections) = corpus_patch("sine");
    let (_, performance) = lowered_performance(&modules, &connections, song);
    assert!(performance.refused(), "{:?}", performance.diagnostics);
    assert!(performance.events.is_empty());
    refusal(&performance).unwrap_or_else(|| panic!("{:?}", performance.diagnostics))
}

/// Ticks as frames at the fixtures' 120 BPM and 48 kHz: 25 frames to a tick.
fn frames(ticks: u64) -> u64 {
    ticks * 25
}

/// V1's polyphonic release names a pitch and ends **every** active voice on it: the second of
/// two overlapping same-key notes ends at the first one's release, not at its own. The
/// lowering reproduces that, and the release a naive own-occurrence lowering would emit —
/// which the newest-first pairing would hand to the wrong occurrence — is not emitted. A
/// different key between them rings to its own end.
#[test]
fn a_same_key_overlap_releases_as_v1_releases_it() {
    let (mut song, pattern, track) = pattern_song(
        120.0,
        3_840,
        &[(0, 1_000, 60), (100, 2_000, 64), (500, 1_500, 60)],
    );
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );

    let ticks: Vec<(u64, u8, u64)> = v1_gates_in_ticks(&song)
        .into_iter()
        .map(|(on, key, off, _)| (on, key, off))
        .collect();
    assert_eq!(
        ticks,
        [(0, 60, 1_000), (100, 64, 2_100), (500, 60, 1_000)],
        "V1's own law, which the lowering must follow"
    );
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 3);
}

/// A longer `Repeat` override emits further passes: every onset `pattern_tick_at` resolves
/// inside the placement, none past it, and a note crossing a pass boundary keeps ringing.
#[test]
fn a_longer_repeat_override_repeats_onsets_as_v1() {
    let (mut song, pattern, track) =
        pattern_song(120.0, 960, &[(0, 240, 60), (480, 240, 62), (900, 240, 64)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(2_400),
        PlacementLoopMode::Repeat,
    );

    let gates = assert_v1_gates(&song);
    let onsets: Vec<u64> = gates.iter().map(|gate| gate.0).collect();
    assert_eq!(
        onsets,
        [0, 480, 900, 960, 1_440, 1_860, 1_920].map(frames),
        "three passes, the third cut by the placement's end"
    );
    // The first pass's note at 900 crosses into the second pass and is not cut there.
    assert!(gates.contains(&(frames(900), 64, frames(1_140), gates[2].3)));
    assert_eq!(lowered(&song).frames, FrameCount::new(frames(2_400)));
}

/// A longer `Clip` override plays the source once and leaves the rest silent — but the song
/// still ends where the placement does.
#[test]
fn a_longer_clip_override_plays_once_as_v1() {
    let (mut song, pattern, track) =
        pattern_song(120.0, 960, &[(0, 240, 60), (480, 240, 62), (900, 240, 64)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(2_400),
        PlacementLoopMode::Clip,
    );

    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 3);
    assert_eq!(lowered(&song).frames, FrameCount::new(frames(2_400)));
}

/// A shorter override clips the onsets past it in both modes, but a note that started inside
/// rings past the placement's end, which V1 never releases at.
#[test]
fn a_shorter_override_clips_onsets_not_the_note_that_rings() {
    for mode in [PlacementLoopMode::Repeat, PlacementLoopMode::Clip] {
        let (mut song, pattern, track) =
            pattern_song(120.0, 960, &[(0, 240, 60), (480, 240, 62), (900, 240, 64)]);
        place(&mut song, pattern, track, 0, Some(600), mode);
        // A second, ordinary placement keeps the song running past the first's end.
        place(&mut song, pattern, track, 1_920, None, mode);

        let gates = assert_v1_gates(&song);
        let onsets: Vec<u64> = gates.iter().map(|gate| gate.0).collect();
        assert_eq!(
            onsets,
            [0, 480, 1_920, 2_400, 2_820].map(frames),
            "{mode:?}"
        );
        assert!(
            gates
                .iter()
                .any(|gate| gate.0 == frames(480) && gate.2 == frames(720)),
            "{mode:?}: the note at 480 rings to 720, past the placement's end at 600"
        );
    }
}

/// A note as long as its pattern meets its own next pass at the same key, and V1 ties the two
/// into one voice rather than releasing and retriggering: one note-on, one release at the
/// song's end. The same holds for two adjacent placements of the pattern without an override.
#[test]
fn a_full_length_note_ties_across_passes_and_placements() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 960, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(2_880),
        PlacementLoopMode::Repeat,
    );
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 1, "{gates:?}");
    assert_eq!((gates[0].0, gates[0].2), (0, frames(2_880)));
    assert_eq!(lowered(&song).events.len(), 2);

    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 960, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    place(
        &mut song,
        pattern,
        track,
        960,
        None,
        PlacementLoopMode::Repeat,
    );
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 1, "{gates:?}");
}

/// Passes of one placement are separate occurrences. A note longer than its pattern overlaps
/// its own next pass, and V1's release law then ends a later pass's voice at an earlier
/// pass's release — the second pass at the first's, the third at the second's. A lowering
/// that aliased the passes onto one occurrence, or released each at its own authored end,
/// would differ.
#[test]
fn repeated_passes_are_separate_occurrences_under_v1s_release_law() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 1_500, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(2_880),
        PlacementLoopMode::Repeat,
    );

    let ticks: Vec<(u64, u64)> = v1_gates_in_ticks(&song)
        .into_iter()
        .map(|(on, _, off, _)| (on, off))
        .collect();
    assert_eq!(ticks, [(0, 1_500), (960, 1_500), (1_920, 2_460)]);
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 3);
}

/// Two placements of one instrument on two tracks are V1's notes on one allocator, so the
/// release law crosses placements exactly as V1 crosses them — and nowhere V1 does not.
#[test]
fn placements_on_two_tracks_of_one_instrument_follow_v1() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 1_500, 60), (240, 240, 67)]);
    let second = song.create_track("second");
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    place(
        &mut song,
        pattern,
        second,
        960,
        None,
        PlacementLoopMode::Repeat,
    );
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 4);
}

/// Within one tick V1 collects a placement's notes in storage order, and a zero-length note
/// joins a same-key note that follows it but is ended by one that precedes it. Both orders
/// are V1's, and they differ.
#[test]
fn storage_order_within_a_tick_decides_a_zero_length_tie() {
    let (mut joined, pattern, track) = pattern_song(120.0, 960, &[(100, 0, 60), (100, 200, 60)]);
    place(
        &mut joined,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    let (mut ended, pattern, track) = pattern_song(120.0, 960, &[(100, 200, 60), (100, 0, 60)]);
    place(
        &mut ended,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );

    let joined = assert_v1_gates(&joined);
    let ended = assert_v1_gates(&ended);
    assert_eq!(joined.len(), 1, "{joined:?}");
    assert_eq!((joined[0].0, joined[0].2), (frames(100), frames(300)));
    assert_eq!(ended.len(), 2, "{ended:?}");
    assert!(ended.iter().all(|gate| gate.2 == frames(100)), "{ended:?}");
}

/// Placements starting at one tick retain their arrangement order independently of track
/// creation order. A zero-length onset ties into the following placement's long note, while
/// reversing only the placements releases both gates immediately, as V1's oracle observes.
#[test]
fn placement_order_within_a_tick_decides_a_zero_length_tie() {
    let gates = |zero_first| {
        let (mut song, zero, first_track) = pattern_song(120.0, 960, &[(100, 0, 60)]);
        let second_track = song.create_track("second");
        let long = song.create_pattern(Duration(960));
        let pattern = song.pattern_mut(long).expect("the long pattern resolves");
        let note = pattern.add_note(
            PatternTick(100),
            Pitch::new(60).expect("a valid key"),
            Velocity::new(0.8),
        );
        pattern
            .note_mut(note)
            .expect("the long note resolves")
            .duration = Some(Duration(200));
        let placements = if zero_first {
            [(zero, first_track), (long, second_track)]
        } else {
            [(long, second_track), (zero, first_track)]
        };
        for (pattern, track) in placements {
            place(
                &mut song,
                pattern,
                track,
                0,
                None,
                PlacementLoopMode::Repeat,
            );
        }
        assert_v1_gates(&song)
    };
    let joined = gates(true);
    let ended = gates(false);
    assert_eq!(joined.len(), 1, "{joined:?}");
    assert_eq!((joined[0].0, joined[0].2), (frames(100), frames(300)));
    assert_eq!(joined[0].3, 0.5_f32.to_bits());
    assert_eq!(ended.len(), 2, "{ended:?}");
    assert!(
        ended
            .iter()
            .all(|gate| gate.0 == frames(100) && gate.2 == frames(100))
    );
}

/// Repetition is in ticks and the tempo map places it: a step change partway through a
/// repeated placement moves every later pass by the map, at a rate where ticks are not whole
/// frames.
#[test]
fn a_tempo_change_moves_repeated_onsets_by_the_map() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 1_500, 60), (480, 200, 62)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(4_000),
        PlacementLoopMode::Repeat,
    );
    song.set_tempo_at(Tick(1_000), synth_core::Bpm::new(97.0));
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 9);
}

/// A note running past the song's end is released where V1's transport stops, in the last
/// pass as anywhere.
#[test]
fn the_last_pass_is_released_at_the_songs_end() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(600, 900, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(1_700),
        PlacementLoopMode::Repeat,
    );
    let gates = assert_v1_gates(&song);
    assert_eq!(
        gates
            .iter()
            .map(|gate| (gate.0, gate.2))
            .collect::<Vec<_>>(),
        [(frames(600), frames(1_500)), (frames(1_560), frames(1_700))]
    );
}

/// Lowered twice, one arrangement gives one event list.
#[test]
fn the_lowering_is_deterministic() {
    let (mut song, pattern, track) =
        pattern_song(120.0, 960, &[(0, 1_500, 60), (240, 240, 67), (480, 0, 60)]);
    let second = song.create_track("second");
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(2_000),
        PlacementLoopMode::Repeat,
    );
    place(
        &mut song,
        pattern,
        second,
        960,
        Some(1_200),
        PlacementLoopMode::Clip,
    );
    // Each lowering compiles its own plan, so the slots differ by plan identity; everything
    // else must be identical, in the same order.
    let projection = |song: &Song| -> Vec<String> {
        lowered(song)
            .events
            .iter()
            .map(|event| {
                let payload = match event.payload() {
                    CompiledPayload::NoteOn { key, velocity, .. } => {
                        format!("on {} {}", key.as_u8(), velocity.as_f32().to_bits())
                    }
                    CompiledPayload::NoteOff { key, .. } => format!("off {}", key.as_u8()),
                    other => format!("{other:?}"),
                };
                format!("{} {payload}", event.time().as_u64())
            })
            .collect()
    };
    assert_eq!(projection(&song), projection(&song));
    assert_v1_gates(&song);
}

/// A `Repeat` override is persisted and has no ceiling of its own: a one-tick pattern with a
/// note repeated over `u32::MAX` ticks is four billion occurrences. It is refused by name
/// before anything is expanded, rather than walked.
#[test]
fn a_runaway_repeat_is_refused_before_it_expands() {
    let (mut song, pattern, track) = pattern_song(120.0, 1, &[(0, 1, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(u32::MAX),
        PlacementLoopMode::Repeat,
    );
    assert!(
        refused_capability(&song).contains("note occurrences"),
        "the bound must be named"
    );
}

/// More notes starting at one tick of one placement than V1's per-tick expansion buffer
/// holds: V1 drops the excess, which is a note-set change and is refused by name.
#[test]
fn more_onsets_at_one_tick_than_v1_expands_are_refused() {
    let notes: Vec<Authored> = (0..=synth_sequencer::MAX_EXPANSION_EVENTS_PER_TICK)
        .map(|_| (0, 0, 60))
        .collect();
    let (mut song, pattern, track) = pattern_song(120.0, 960, &notes);
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    assert!(refused_capability(&song).contains("expansion buffer"));
}

/// More voices held at once than the instrument has stays refused when repetition is what
/// stacks them: nine passes of one long note, all held to the song's end by V1's law.
#[test]
fn repetition_past_the_voice_count_stays_refused() {
    let (mut song, pattern, track) = pattern_song(120.0, 100, &[(0, 5_000, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(900),
        PlacementLoopMode::Repeat,
    );
    assert!(refused_capability(&song).contains("than the instrument's voices"));

    // Eight is the voice count, and lowers.
    let (mut song, pattern, track) = pattern_song(120.0, 100, &[(0, 5_000, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(800),
        PlacementLoopMode::Repeat,
    );
    assert_v1_gates(&song);
}

/// A per-note expression stays refused on a same-key overlap, so nothing addressed by key can
/// reach the wrong occurrence; and no lowering here emits a bend or expression event at all,
/// which [`paired`] asserts on every comparison above.
#[test]
fn a_same_key_expression_stays_refused() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 900, 60), (300, 900, 60)]);
    let first = song
        .pattern(pattern)
        .and_then(|pattern| pattern.notes().first().map(|note| note.id))
        .expect("the note resolves");
    song.pattern_mut(pattern)
        .and_then(|pattern| pattern.note_mut(first))
        .expect("the note resolves")
        .expression = Some(synth_sequencer::NoteExpression::default());
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(1_920),
        PlacementLoopMode::Repeat,
    );
    assert!(refused_capability(&song).contains("note expression"));
}

/// A placement whose onsets do not fit after its start is refused by name, not wrapped.
#[test]
fn an_unrepresentable_repeated_release_is_refused() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, u32::MAX, 60)]);
    place(
        &mut song,
        pattern,
        track,
        u64::MAX - 2_000,
        Some(1_920),
        PlacementLoopMode::Repeat,
    );
    let (modules, connections) = corpus_patch("sine");
    let (_, performance) = lowered_performance(&modules, &connections, &song);
    assert!(performance.refused(), "{:?}", performance.diagnostics);
    assert!(performance.events.is_empty());
}

/// No diagnostic still claims the two lifted limits, and the lowering keeps naming what it
/// does not carry: V1 keeps a voice per note through its release, which the island marker
/// states for any lowering of more than one note.
#[test]
fn the_lifted_refusals_are_gone_and_the_island_marker_stays() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 1_500, 60)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(2_880),
        PlacementLoopMode::Repeat,
    );
    let performance = lowered(&song);
    let text = format!("{:?}", performance.diagnostics);
    assert!(!text.contains("length override"), "{text}");
    assert!(!text.contains("one gate at one key"), "{text}");
    assert!(
        text.contains("keeps a voice per note through its release"),
        "{text}"
    );
    assert_eq!(performance.fidelity(), Fidelity::UnsupportedScope);
}

// ---------------------------------------------------------------------------------------------
// Note-set changes the lowering does not model are refused by name: legato.
// ---------------------------------------------------------------------------------------------

/// `pattern_song` with the note at `index` in storage order edited by `edit`.
fn edit_note(
    song: &mut Song,
    pattern: PatternId,
    index: usize,
    edit: impl FnOnce(&mut synth_sequencer::Note),
) {
    let id = song
        .pattern(pattern)
        .and_then(|pattern| pattern.notes().get(index).map(|note| note.id))
        .expect("the note resolves");
    edit(
        song.pattern_mut(pattern)
            .and_then(|pattern| pattern.note_mut(id))
            .expect("the note resolves"),
    );
}

/// Legato changes **which voices V1 sounds**: its sequencer joins a legato onset onto a held
/// note of another key ending at that tick, and its allocator glides that voice onto the new
/// key, so the first note sounds to the second's end instead of being released. The V1 oracle
/// shows the difference against the same song without the flag, and the lowering, which does
/// not model it, refuses the note by name rather than sounding the unjoined stream.
#[test]
fn legato_changes_v1s_note_set_and_is_refused_by_name() {
    let (mut plain, pattern, track) = pattern_song(120.0, 960, &[(0, 480, 60), (480, 480, 64)]);
    place(
        &mut plain,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    let mut joined = plain.clone();
    edit_note(&mut joined, pattern, 1, |note| note.legato = true);

    let ends = |song: &Song| -> Vec<(u64, u8, u64)> {
        v1_gates_in_ticks(song)
            .into_iter()
            .map(|(on, key, off, _)| (on, key, off))
            .collect()
    };
    assert_eq!(ends(&plain), [(0, 60, 480), (480, 64, 960)]);
    assert_eq!(
        ends(&joined),
        [(0, 60, 960), (480, 64, 960)],
        "V1 keeps the first voice and glides it onto the legato note"
    );
    assert_v1_gates(&plain);
    assert!(refused_capability(&joined).contains("a legato note"));
}

/// Legato is read only on a note V1 plays: one hidden past a shorter override, or on a muted
/// track, refuses nothing and lowers as V1 plays the rest.
#[test]
fn a_legato_note_v1_never_plays_refuses_nothing() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 480, 60), (600, 240, 64)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        Some(600),
        PlacementLoopMode::Repeat,
    );
    edit_note(&mut song, pattern, 1, |note| note.legato = true);
    let gates = assert_v1_gates(&song);
    assert_eq!(gates.len(), 1);

    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 480, 60), (480, 480, 64)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    edit_note(&mut song, pattern, 1, |note| note.legato = true);
    song.track_mut(track).expect("the track resolves").mute = true;
    let performance = lowered(&song);
    assert!(performance.events.is_empty());
}

/// Glide alone moves a voice's pitch and starts no other, so it is a mark — reported as
/// unrepresented and never as legato — and the gates are V1's.
#[test]
fn glide_alone_is_a_mark_and_not_a_legato_refusal() {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 480, 60), (480, 480, 64)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    edit_note(&mut song, pattern, 1, |note| {
        note.glide = Some(synth_sequencer::Glide {
            from: synth_sequencer::GlideFrom::Semitones(synth_core::Semitones::new(-2.0)),
            time: synth_core::Milliseconds::new(50.0),
            interp: synth_sequencer::GlideInterp::Continuous,
        });
    });
    assert_v1_gates(&song);
    let performance = lowered(&song);
    assert!(performance.diagnostics.iter().any(|d| {
        d.severity() == Severity::Unrepresented
            && matches!(d.reason(), LoweringReason::OwnedByLaterPhase { capability, .. }
                if *capability == "per-note glide")
    }));
    assert!(!format!("{:?}", performance.diagnostics).contains("legato"));
}

// ---------------------------------------------------------------------------------------------
// A track naming an instrument the project does not hold.
// ---------------------------------------------------------------------------------------------

/// The absent instrument the fixtures' second track names.
fn absent() -> synth_engine::instrument::InstrumentId {
    synth_engine::instrument::InstrumentId::new(9)
}

/// The fixture instrument's two notes on its own track, and a second track naming
/// [`absent`] that places `notes` with `length` override; `adjust` edits that track.
fn with_absent_track(
    notes: &[Authored],
    length: Option<u32>,
    adjust: impl FnOnce(&mut synth_sequencer::SequencerTrack),
) -> (Song, TrackId) {
    let (mut song, pattern, track) = pattern_song(120.0, 960, &[(0, 480, 60), (480, 480, 62)]);
    place(
        &mut song,
        pattern,
        track,
        0,
        None,
        PlacementLoopMode::Repeat,
    );
    let other = song.create_pattern(Duration(960));
    for (start, duration, key) in notes {
        let target = song.pattern_mut(other).expect("the pattern resolves");
        let id = target.add_note(
            PatternTick(*start),
            Pitch::new(*key).expect("a valid key"),
            Velocity::new(0.7),
        );
        target.note_mut(id).expect("the note resolves").duration = Some(Duration(*duration));
    }
    let second = song.create_track("absent instrument");
    {
        let track = song.track_mut(second).expect("the track resolves");
        track.instrument = absent();
        adjust(track);
    }
    place(
        &mut song,
        other,
        second,
        0,
        length,
        PlacementLoopMode::Repeat,
    );
    (song, second)
}

/// The whole project's lowering of the fixture instrument against `song`.
fn project(
    instruments: &[crate::patch::InstrumentState],
    song: &Song,
) -> super::super::render::LoweredProject {
    super::super::render::lower_project(
        instruments,
        song,
        &crate::project::GlobalProjectState::default(),
        harness_profile(),
        super::super::render::OutputPolicy::Parity,
    )
}

/// The fixture instrument as the project's one saved instrument.
fn fixture_instrument() -> crate::patch::InstrumentState {
    let (modules, connections) = corpus_patch("sine");
    saved_instrument(modules, connections)
}

/// Whether the project was refused for the absent instrument, at `track`.
fn refused_for_absence(lowered: &super::super::render::LoweredProject, track: TrackId) -> bool {
    lowered.diagnostics.iter().any(|d| {
        d.severity() == Severity::Refused
            && matches!(d.subject(), ProjectSubject::Track { track: subject, .. } if *subject == track)
            && matches!(d.reason(), LoweringReason::UnresolvedEndpoint { spelling }
                if spelling.contains("instrument 9 named by the track is absent"))
    })
}

/// V1 plays an audible track naming an absent instrument — its sequencer emits the notes and
/// `route_sequencer_events` sends them to the first instrument — so the project lowering
/// refuses the reference by name, with no plan and no events, rather than admitting a plan
/// that silently lacks them. Each instrument's own lowering still takes none of them.
#[test]
fn an_audible_track_naming_an_absent_instrument_refuses_the_project() {
    let (song, second) = with_absent_track(&[(0, 480, 67)], None, |_| {});
    assert!(
        v1_events(&song).iter().any(|event| matches!(
            event,
            synth_sequencer::SequencerEvent::NoteOn { instrument, .. } if *instrument == absent()
        )),
        "V1's sequencer plays the absent instrument's track"
    );
    let lowered = project(&[fixture_instrument()], &song);
    assert!(
        refused_for_absence(&lowered, second),
        "{:?}",
        lowered.diagnostics
    );
    assert!(lowered.plan.is_none() && lowered.events.is_empty());
    assert_eq!(
        lowered
            .diagnostics
            .iter()
            .filter(|d| d.severity() == Severity::Refused)
            .count(),
        1
    );
    // The only soloed track is the absent instrument's: it is the one that sounds.
    let (song, second) = with_absent_track(&[(0, 480, 67)], None, |track| track.solo = true);
    assert!(refused_for_absence(
        &project(&[fixture_instrument()], &song),
        second
    ));
    // A construct its own walk refuses still names the absence, because V1 plays it too.
    let (mut song, second) = with_absent_track(&[(0, 480, 67)], None, |_| {});
    let other = song
        .arrangement()
        .iter()
        .find(|p| p.track_id == second)
        .expect("placed")
        .pattern_id;
    edit_note(&mut song, other, 0, |note| note.legato = true);
    assert!(refused_for_absence(
        &project(&[fixture_instrument()], &song),
        second
    ));
    // Smoke-rendered through the same lowering, it produces no audio.
    let rendered = super::super::render::smoke_render(
        &fixture_instrument(),
        &with_absent_track(&[(0, 480, 67)], None, |_| {}).0,
        &crate::project::GlobalProjectState::default(),
        harness_profile(),
        FrameCount::new(4_800),
    );
    assert!(rendered.samples.is_empty(), "{:?}", rendered.diagnostics);
}

/// A track naming an absent instrument that sounds nothing in V1 refuses nothing: muted,
/// soloed out, a placement that is never active, a pattern with no note or only a hidden one.
/// Each project lowers exactly the fixture instrument's own four edges. And a project holding
/// no instrument is V1's other branch — nothing to fall back to — so nothing names the
/// absence there either.
#[test]
fn a_track_naming_an_absent_instrument_that_sounds_nothing_refuses_nothing() {
    let cases: Vec<(&str, Song)> = vec![
        (
            "muted",
            with_absent_track(&[(0, 480, 67)], None, |track| track.mute = true).0,
        ),
        (
            "never active",
            with_absent_track(&[(0, 480, 67)], Some(0), |_| {}).0,
        ),
        ("no note", with_absent_track(&[], None, |_| {}).0),
        (
            "only a hidden note",
            with_absent_track(&[(960, 480, 67)], None, |_| {}).0,
        ),
        (
            "hidden past a shorter override",
            with_absent_track(&[(600, 120, 67)], Some(600), |_| {}).0,
        ),
        ("soloed out", {
            let (mut song, second) = with_absent_track(&[(0, 480, 67)], None, |_| {});
            for track in song.tracks_mut() {
                track.solo = track.id != second;
            }
            song
        }),
    ];
    for (case, song) in cases {
        let lowered = project(&[fixture_instrument()], &song);
        assert!(lowered.plan.is_some(), "{case}: {:?}", lowered.diagnostics);
        assert!(
            !lowered
                .diagnostics
                .iter()
                .any(|d| d.severity() == Severity::Refused),
            "{case}: {:?}",
            lowered.diagnostics
        );
        let edges = lowered
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event.payload(),
                    CompiledPayload::NoteOn { .. } | CompiledPayload::NoteOff { .. }
                )
            })
            .count();
        assert_eq!(edges, 4, "{case}");
    }
    let (song, _) = with_absent_track(&[(0, 480, 67)], None, |_| {});
    let empty = project(&[], &song);
    assert!(
        !format!("{:?}", empty.diagnostics).contains("named by the track is absent"),
        "{:?}",
        empty.diagnostics
    );
}
