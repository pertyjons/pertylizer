//! Integration tests for `LoopClock` and `PatternLoopPlayback` (Tracker T4 & T5 Core).
//!
//! Exercises project-tempo mapping (non-120 BPM & mid-window tempo changes) at 44.1 kHz
//! and 48 kHz across 10 passes and varied buffer sizes, consumed-frame audible clock
//! separation with single calibrated offset auditing, stop/panic -> resume stream sync,
//! stale post-seek timestamp refusal, editor-only updates (`SetNoteLane`) without clock
//! reset, full-pattern reading with rich fields and zero-duration diagnostics, exact
//! same-key retrigger timing (gap 0, < Q, == Q, > Q), mid-pass updates with render-deadline
//! reporting, live monitoring while looping, stop/panic cleanup, and atomic overlay handoff.

use synth_core_v2::{DeviceSampleRate, MidiNote, Semitones};
use synth_engine_v2::{
    tempo::{Bpm, MusicalTick, TempoChange as EngineTempoChange, TempoMap},
    time::{FrameCount, FrameDelta, QUANTUM_FRAMES, SampleTime},
};
use synth_native_render::owned_patch::jobs::pattern_loop::{
    LoopClock, LoopPassIndex, LoopWrapCount, MonitorDispatchOutcome, MonitorRefusalReason,
    OverlayNote, OverlayTakeId, PatternLoopPlayback, PatternLoopWindow, PatternPlaybackDiagnostic,
    PatternUpdateClassification, PatternUpdateOutcome, RenderDeadlineCheck,
    classify_pattern_update,
};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::{
        application::ApplicationService,
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::{
            ApplicationCore, ApplicationLimits, AtomicEdit, DocumentByteCount, EditorEdit,
            HistoryByteCount, HistoryUnitCount, NoteDraft, OperationCount, OperationEffect,
            PatternTarget, PreparationByteCount, ProjectOperation, RetainedAssetByteCount,
            RoutingEdit,
        },
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    automation::SongTick,
    editor::{EditorRowCount, EditorRowGrid, EditorTicksPerRow, VoiceLaneIndex},
    identity::{InstrumentId, PatternId},
    notes::{
        ClipTick, NoteExpression, NoteVelocity, Ornament, OrnamentDynamics, OrnamentHitCount,
        OrnamentPlacement, OrnamentSpacing, TickSpan,
    },
    patterns::ClipLength,
    sampling::UnitValue,
    transport::{TempoBpm, TempoChange, TempoShape},
    values::PitchOffset,
};

fn open_subtractive_service_with_changes(
    bpm: f64,
    pattern_ticks: u64,
    tempo_changes: Vec<TempoChange>,
) -> (ApplicationService<()>, PatternId, InstrumentId) {
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut std::io::Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("native project");
    };
    let mut candidate = document.into_candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(bpm).unwrap();
    candidate.transport.tempo_changes = tempo_changes;
    let pattern = &mut candidate.patterns[0];
    pattern.length = ClipLength::try_from(pattern_ticks).unwrap();
    pattern.notes.clear();
    pattern.note_order.clear();
    let pattern_id = pattern.id;
    candidate.editor.note_lanes.clear();
    let instrument_id = candidate.instruments[0].id;
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    let service = ApplicationService::new(
        ApplicationCore::new(
            owner,
            ApplicationLimits {
                operations: OperationCount::new(64),
                document_bytes: DocumentByteCount::new(10_000_000),
                history_units: HistoryUnitCount::new(64),
                history_bytes: HistoryByteCount::new(1 << 28),
                restoration_bytes: HistoryByteCount::new(1 << 28),
                retained_asset_bytes: RetainedAssetByteCount::new(10_000_000),
                preparation_bytes: PreparationByteCount::new(10_000_000),
                copy_entities: CopyEntityCount::new(4096),
                copy_choices: CopyChoiceCount::new(4096),
            },
        )
        .unwrap(),
    );
    (service, pattern_id, instrument_id)
}

fn open_subtractive_service(
    bpm: f64,
    pattern_ticks: u64,
) -> (ApplicationService<()>, PatternId, InstrumentId) {
    open_subtractive_service_with_changes(bpm, pattern_ticks, Vec::new())
}

fn note_draft(start: u64, duration: u64, pitch: u8, velocity: f32) -> NoteDraft {
    NoteDraft {
        start: ClipTick::new(start),
        duration: Some(TickSpan::new(duration)),
        pitch: MidiNote::new(pitch).unwrap(),
        velocity: vel(velocity),
        legato: false,
        glide: None,
        expression: None,
        ornament: None,
        note_graph: None,
    }
}

fn vel(v: f32) -> NoteVelocity {
    NoteVelocity::new(UnitValue::try_from(v).unwrap())
}

fn peak_abs(samples: &[f32]) -> f32 {
    samples.iter().copied().map(f32::abs).fold(0.0f32, f32::max)
}

#[test]
fn loop_clock_ten_passes_zero_drift_at_44100_and_48000_across_tempos_and_block_sizes() {
    for rate_hz in [44_100u32, 48_000u32] {
        let rate = DeviceSampleRate::new(rate_hz).unwrap();
        for bpm in [93.0_f64, 120.0_f64, 137.5_f64] {
            let (service, pattern_id, instrument_id) = open_subtractive_service(bpm, 3840);
            let snapshot = service.read().snapshot().clone();
            let mut player =
                PatternLoopPlayback::prepare_pattern(&snapshot, pattern_id, instrument_id, rate)
                    .unwrap();

            let ref_tempo = TempoMap::new(
                Bpm::new(bpm).unwrap(),
                &[],
                synth_engine_v2::quantities::SampleRate::new(rate.as_f32()).unwrap(),
            )
            .unwrap();
            let expected_loop_frames = ref_tempo
                .position_of(MusicalTick::new(3840))
                .unwrap()
                .as_u64();
            assert_eq!(player.clock().loop_frames().as_u64(), expected_loop_frames);

            // Check input timestamp mapping across 10 full passes for known tick positions.
            for pass in 0..10u64 {
                for tick in [0u64, 480, 960, 1440, 2880, 3600] {
                    let ref_frame = ref_tempo
                        .position_of(MusicalTick::new(tick))
                        .unwrap()
                        .as_u64();
                    let engine_time = SampleTime::new(pass * expected_loop_frames + ref_frame);
                    let mapped = player.clock().map_input_timestamp(engine_time).unwrap();
                    assert_eq!(mapped.capture_pass(), LoopPassIndex::new(pass));
                    assert_eq!(mapped.projected_pass(), LoopPassIndex::new(pass));
                    assert_eq!(mapped.frame_in_pass(), FrameCount::new(ref_frame));
                    assert_eq!(mapped.tick(), ClipTick::new(tick));
                    assert_eq!(mapped.frame_error(), FrameDelta::ZERO);
                    assert_eq!(mapped.applied_offset(), FrameDelta::ZERO);
                }
            }

            // Drive actual rendering across odd block sizes for 2 full passes and verify exact wrap count.
            let total_target = expected_loop_frames * 2;
            let block_sizes = [37usize, 64, 128, 256, 513];
            let mut rendered = 0u64;
            let mut wraps = LoopWrapCount::ZERO;
            let mut idx = 0usize;
            while rendered < total_target {
                let want = block_sizes[idx % block_sizes.len()]
                    .min(usize::try_from(total_target - rendered).unwrap());
                idx += 1;
                let mut buf = vec![0.0f32; want * 2];
                let progress = player.render(&mut buf).unwrap();
                wraps = wraps.checked_add(progress.wraps_completed).unwrap();
                rendered += want as u64;
            }
            assert_eq!(wraps, LoopWrapCount::new(2));
            assert_eq!(
                player.clock().rendered_frames(),
                FrameCount::new(total_target)
            );
            let prod = player.clock().producer_position().unwrap();
            assert_eq!(prod.pass(), LoopPassIndex::new(2));
            assert_eq!(prod.frame_in_pass(), FrameCount::ZERO);
            player.interrupt().unwrap();
        }
    }
}

#[test]
fn audible_clock_tracks_consumed_frames_and_records_single_calibrated_offset() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let snapshot = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snapshot, pattern_id, instrument_id, rate).unwrap();

    // Render 4096 frames ahead into the output buffer; device has consumed 0 frames.
    let mut buf = vec![0.0f32; 4096 * 2];
    let progress = player.render(&mut buf).unwrap();
    assert_eq!(progress.producer.frame_in_pass(), FrameCount::new(4096));
    assert_eq!(progress.audible.unwrap().frame_in_pass(), FrameCount::ZERO);
    assert_eq!(player.clock().queue_delay_frames(), FrameCount::new(4096));

    // Advance consumed frames to 1000; audible playhead moves to 1000 (not 4096).
    player
        .clock_mut()
        .record_consumed_frames(FrameCount::new(1000))
        .unwrap();
    assert_eq!(
        player
            .clock()
            .audible_position()
            .unwrap()
            .unwrap()
            .frame_in_pass(),
        FrameCount::new(1000)
    );
    assert_eq!(player.clock().queue_delay_frames(), FrameCount::new(3096));

    // Retreating or exceeding rendered frames is refused.
    assert!(
        player
            .clock_mut()
            .record_consumed_frames(FrameCount::new(500))
            .is_err()
    );
    assert!(
        player
            .clock_mut()
            .record_consumed_frames(FrameCount::new(5000))
            .is_err()
    );

    // Single calibrated offset shifts audible time and is recorded on MappedInputPosition.
    let offset = FrameDelta::new(-250);
    player.clock_mut().set_calibrated_offset(offset).unwrap();
    assert_eq!(
        player.clock().audible_engine_time().unwrap(),
        Some(SampleTime::new(750))
    );
    let mapped = player
        .clock()
        .map_input_timestamp(SampleTime::new(1250))
        .unwrap();
    assert_eq!(mapped.frame_in_pass(), FrameCount::new(1000));
    assert_eq!(mapped.tick(), ClipTick::new(40));
    assert_eq!(mapped.applied_offset(), offset);

    // Pre-roll before stream frame 0 is explicit None, not silently clamped to 0.
    player
        .clock_mut()
        .set_calibrated_offset(FrameDelta::new(-1500))
        .unwrap();
    assert_eq!(player.clock().audible_engine_time().unwrap(), None);
    assert_eq!(player.clock().audible_position().unwrap(), None);
    player.interrupt().unwrap();
}

#[test]
fn stop_panic_and_resume_keep_stream_consumption_and_reject_stopped_input_mapping() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    // 120 BPM @ 48 kHz -> 25 frames per tick, 960 ticks = 24,000 frames.
    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let snapshot = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snapshot, pattern_id, instrument_id, rate).unwrap();

    // Play 1000 frames -> loop is at frame 1000 (tick 40).
    let mut b1 = vec![0.0f32; 1000 * 2];
    assert!(player.render(&mut b1).unwrap().event_diagnostics.is_empty());
    assert_eq!(player.clock().rendered_frames(), FrameCount::new(1000));
    assert_eq!(
        player.clock().producer_position().unwrap().frame_in_pass(),
        FrameCount::new(1000)
    );

    // Stop and render 2000 silent/monitored frames: stream clock advances to 3000 while loop holds at 1000!
    player.stop_playback().unwrap();
    let mut b2 = vec![0.0f32; 2000 * 2];
    assert!(player.render(&mut b2).unwrap().event_diagnostics.is_empty());
    assert_eq!(player.clock().rendered_frames(), FrameCount::new(3000));
    assert_eq!(
        player.clock().producer_position().unwrap().frame_in_pass(),
        FrameCount::new(1000)
    );
    // Device consumption across the stopped period succeeds without diverging!
    player
        .clock_mut()
        .record_consumed_frames(FrameCount::new(2500))
        .unwrap();
    // Input stamped during the stopped interval [1000, 3000) MUST refuse mapping.
    assert!(
        player
            .clock()
            .map_input_timestamp(SampleTime::new(2000))
            .is_err()
    );

    // Resume at stream frame 3000 and render 500 frames -> stream is at 3500, loop is at 1500 (tick 60)!
    player.resume_playback().unwrap();
    let mut b3 = vec![0.0f32; 500 * 2];
    assert!(player.render(&mut b3).unwrap().event_diagnostics.is_empty());
    assert_eq!(player.clock().rendered_frames(), FrameCount::new(3500));
    assert_eq!(
        player.clock().producer_position().unwrap().frame_in_pass(),
        FrameCount::new(1500)
    );
    player
        .clock_mut()
        .record_consumed_frames(FrameCount::new(3500))
        .unwrap();
    // Input at stream frame 3250 maps to loop frame 1000 + 250 = 1250 (tick 50)!
    let mapped = player
        .clock()
        .map_input_timestamp(SampleTime::new(3250))
        .unwrap();
    assert_eq!(mapped.capture_pass(), LoopPassIndex::ZERO);
    assert_eq!(mapped.projected_pass(), LoopPassIndex::ZERO);
    assert_eq!(mapped.frame_in_pass(), FrameCount::new(1250));
    assert_eq!(mapped.tick(), ClipTick::new(50));
    player.interrupt().unwrap();
}

#[test]
fn seek_pruning_refuses_stale_input_timestamps_instead_of_mismapping() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let snapshot = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snapshot, pattern_id, instrument_id, rate).unwrap();

    let mut b1 = vec![0.0f32; 1000 * 2];
    assert!(player.render(&mut b1).unwrap().event_diagnostics.is_empty());
    // Seek to tick 480 (frame 12,000) at rendered_origin = 1000.
    player.seek(ClipTick::new(480)).unwrap();
    let mut b2 = vec![0.0f32; 500 * 2];
    assert!(player.render(&mut b2).unwrap().event_diagnostics.is_empty());

    // Advance consumed frames past the seek boundary (1200 >= 1000), pruning the pre-seek segment.
    player
        .clock_mut()
        .record_consumed_frames(FrameCount::new(1200))
        .unwrap();

    // A stale timestamp from before the pruned seek (e.g., frame 500 < 1000) MUST refuse!
    assert!(
        player
            .clock()
            .map_input_timestamp(SampleTime::new(500))
            .is_err()
    );
    // Changing calibrated_offset so audible time falls before pruned history (1200 - 300 = 900 < 1000) refuses!
    assert!(
        player
            .clock_mut()
            .set_calibrated_offset(FrameDelta::new(-300))
            .is_err()
    );
    // A valid post-seek timestamp (frame 1250) maps accurately to 12,000 + 250 = 12,250 (tick 490)!
    let mapped = player
        .clock()
        .map_input_timestamp(SampleTime::new(1250))
        .unwrap();
    assert_eq!(mapped.frame_in_pass(), FrameCount::new(12_250));
    assert_eq!(mapped.tick(), ClipTick::new(490));
    player.interrupt().unwrap();
}

#[test]
fn editor_only_set_note_lane_and_row_grid_do_not_reset_clock() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(128.0, 1920);
    let rev0 = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev0,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(0, 480, 60, 0.8),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap_before = service.read().snapshot().clone();
    let note_id = snap_before.document().data().patterns[0].notes[0].id;

    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap_before, pattern_id, instrument_id, rate)
            .unwrap();
    let mut buf = vec![0.0f32; 512 * 2];
    assert!(
        player
            .render(&mut buf)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    let before_pos = player.clock().producer_position().unwrap();

    // Perform editor-only SetNoteLane + SetRowGrid mutations.
    let rev1 = snap_before.revision().expected();
    assert_eq!(
        service
            .execute(
                rev1,
                AtomicEdit::new(vec![
                    ProjectOperation::Editor(EditorEdit::SetNoteLane {
                        note: note_id,
                        lane: Some(VoiceLaneIndex::new(2)),
                    }),
                    ProjectOperation::Editor(EditorEdit::SetRowGrid(EditorRowGrid {
                        rows: EditorRowCount::try_from(16).unwrap(),
                        ticks_per_row: EditorTicksPerRow::try_from(120).unwrap(),
                    })),
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap_after = service.read().snapshot().clone();

    assert_eq!(
        classify_pattern_update(&snap_before, &snap_after, pattern_id, instrument_id),
        PatternUpdateClassification::EditorOnly
    );
    let report = player
        .apply_snapshot_update(&snap_before, &snap_after)
        .unwrap();
    assert_eq!(report.outcome, PatternUpdateOutcome::EditorOnlyNoOp);
    assert_eq!(player.clock().producer_position().unwrap(), before_pos);
    player.interrupt().unwrap();
}

#[test]
fn full_pattern_reader_preserves_rich_notes_zero_duration_implicit_duration_and_overhangs() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: NoteDraft {
                            start: ClipTick::new(0),
                            duration: None, // implicit duration
                            pitch: MidiNote::new(60).unwrap(),
                            velocity: vel(0.85),
                            legato: true,
                            glide: None,
                            expression: Some(NoteExpression {
                                vibrato: None,
                                accent: None,
                                gate: None,
                                ghost: true,
                                probability: None,
                            }),
                            ornament: Some(Ornament {
                                count: OrnamentHitCount::new(2),
                                spacing: TickSpan::new(30),
                                spacing_curve: OrnamentSpacing::Even,
                                dynamics: OrnamentDynamics::Flat,
                                placement: OrnamentPlacement::OnBeat,
                                pitch_offset: PitchOffset::try_from(Semitones::new(2.0).unwrap())
                                    .unwrap(),
                                grace_gate: UnitValue::try_from(0.5).unwrap(),
                            }),
                            note_graph: None,
                        },
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(720, 600, 64, 0.85), // overhangs 960!
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(480, 0, 67, 0.85), // explicit zero duration!
                    },
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let rich_snapshot = service.read().snapshot().clone();
    let pat = &rich_snapshot.document().data().patterns[0];
    let n1_id = pat
        .notes
        .iter()
        .find(|n| n.start == ClipTick::new(0))
        .unwrap()
        .id;
    let n2_id = pat
        .notes
        .iter()
        .find(|n| n.start == ClipTick::new(720))
        .unwrap()
        .id;
    let n3_id = pat
        .notes
        .iter()
        .find(|n| n.start == ClipTick::new(480))
        .unwrap()
        .id;

    let mut player =
        PatternLoopPlayback::prepare_pattern(&rich_snapshot, pattern_id, instrument_id, rate)
            .unwrap();
    let diags = player.diagnostics();
    assert!(diags.iter().any(|d| matches!(
        d,
        PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd { note, end }
            if *note == n1_id && *end == ClipTick::new(960)
    )));
    assert!(diags.iter().any(|d| matches!(
        d,
        PatternPlaybackDiagnostic::UnsupportedRichField { note, field: "legato" } if *note == n1_id
    )));
    assert!(diags.iter().any(|d| matches!(
        d,
        PatternPlaybackDiagnostic::UnsupportedRichField { note, field: "ornament" } if *note == n1_id
    )));
    assert!(diags.iter().any(|d| matches!(
        d,
        PatternPlaybackDiagnostic::UnsupportedRichField { note, field: "expression" } if *note == n1_id
    )));
    assert!(diags.iter().any(|d| matches!(
        d,
        PatternPlaybackDiagnostic::OverhangClippedAtLoopEnd { note: Some(n), .. } if *n == n2_id
    )));
    assert!(diags.iter().any(|d| matches!(
        d,
        PatternPlaybackDiagnostic::ZeroDuration { note: Some(n) } if *n == n3_id
    )));

    let mut pcm = vec![0.0f32; 2048 * 2];
    assert!(
        player
            .render(&mut pcm)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert!(peak_abs(&pcm) > 0.01);
    player.interrupt().unwrap();
}

#[test]
fn repeated_keys_and_wrap_preserve_exact_timing_for_gaps_below_at_and_above_quantum() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let bpm = 187.5; // 16 frames per tick -> 4 ticks = 64 frames == QUANTUM_FRAMES
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(bpm, 256);

    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(0, 32, 60, 0.9),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(32, 32, 60, 0.9),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(65, 31, 60, 0.9),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(100, 40, 60, 0.9),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(148, 108, 60, 0.9),
                    },
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );

    let snap = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap, pattern_id, instrument_id, rate).unwrap();
    let sub_q: Vec<_> = player
        .diagnostics()
        .iter()
        .filter_map(|d| match d {
            PatternPlaybackDiagnostic::RetriggerWithinQuantum {
                gap_frames,
                across_wrap,
                ..
            } => Some((*gap_frames, *across_wrap)),
            _ => None,
        })
        .collect();
    assert!(sub_q.contains(&(FrameCount::ZERO, false)));
    assert!(sub_q.contains(&(FrameCount::new(16), false)));
    assert!(sub_q.contains(&(FrameCount::ZERO, true)));
    assert_eq!(sub_q.len(), 3);
    assert_eq!(QUANTUM_FRAMES, 64);

    let two_passes = usize::try_from(player.clock().loop_frames().as_u64() * 2).unwrap();
    let mut pcm = vec![0.0f32; two_passes * 2];
    let progress = player.render(&mut pcm).unwrap();
    assert_eq!(progress.wraps_completed, LoopWrapCount::new(2));
    assert!(peak_abs(&pcm) > 0.01);
    player.interrupt().unwrap();
}

#[test]
fn mid_pass_update_reports_reachable_vs_missed_deadline_and_plays_in_correct_pass() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let snap0 = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap0, pattern_id, instrument_id, rate).unwrap();

    // Advance producer to frame 12,000 (halfway through pass 0, tick 480).
    let mut half = vec![0.0f32; 12_000 * 2];
    assert!(
        player
            .render(&mut half)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert_eq!(peak_abs(&half), 0.0);
    assert_eq!(
        player.clock().producer_position().unwrap().frame_in_pass(),
        FrameCount::new(12_000)
    );

    let rev = snap0.revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(100, 100, 60, 0.9),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(600, 100, 67, 0.9),
                    },
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap1 = service.read().snapshot().clone();
    let report = player.apply_snapshot_update(&snap0, &snap1).unwrap();
    assert_eq!(report.outcome, PatternUpdateOutcome::AppliedMidPass);
    assert_eq!(report.deadlines.len(), 2);
    assert!(matches!(
        report.deadlines[0],
        RenderDeadlineCheck::MissedCurrentPass {
            missed_pass,
            next_pass,
            onset_frame,
            producer_frame,
            late_by_frames,
        } if missed_pass == LoopPassIndex::new(0)
            && next_pass == LoopPassIndex::new(1)
            && onset_frame == FrameCount::new(2500)
            && producer_frame == FrameCount::new(12_000)
            && late_by_frames == FrameCount::new(9500)
    ));
    assert!(matches!(
        report.deadlines[1],
        RenderDeadlineCheck::ReachableInCurrentPass {
            pass,
            onset_frame,
            margin_frames,
        } if pass == LoopPassIndex::new(0)
            && onset_frame == FrameCount::new(15_000)
            && margin_frames == FrameCount::new(3000)
    ));

    let mut pre_future = vec![0.0f32; 2800 * 2];
    assert!(
        player
            .render(&mut pre_future)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert_eq!(peak_abs(&pre_future), 0.0);

    let mut rest_of_pass0 = vec![0.0f32; 9200 * 2];
    let p0 = player.render(&mut rest_of_pass0).unwrap();
    assert_eq!(p0.wraps_completed, LoopWrapCount::new(1));
    assert!(peak_abs(&rest_of_pass0) > 0.01);

    let mut pass1_early = vec![0.0f32; 6000 * 2];
    assert!(
        player
            .render(&mut pass1_early)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert!(peak_abs(&pass1_early[5000..]) > 0.01);
    player.interrupt().unwrap();
}

#[test]
fn live_monitoring_stop_panic_and_atomic_overlay_commit_prevent_double_playback() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let snap0 = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap0, pattern_id, instrument_id, rate).unwrap();

    assert_eq!(
        player.monitor_note_on(MidiNote::new(60).unwrap(), vel(0.0)),
        MonitorDispatchOutcome::Refused(MonitorRefusalReason::SilentVelocity)
    );
    assert_eq!(
        player.monitor_note_on(MidiNote::new(60).unwrap(), vel(0.8)),
        MonitorDispatchOutcome::Queued
    );
    assert_eq!(player.active_monitored_notes(), 1);
    let mut mon_buf = vec![0.0f32; 1024 * 2];
    assert!(
        player
            .render(&mut mon_buf)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert!(peak_abs(&mon_buf) > 0.01);
    assert_eq!(
        player.monitor_note_off(MidiNote::new(60).unwrap()),
        MonitorDispatchOutcome::Queued
    );
    assert_eq!(player.active_monitored_notes(), 0);

    let overlay_id = OverlayTakeId::try_new(1).unwrap();
    let overlay_report = player
        .set_take_overlay(
            overlay_id,
            vec![OverlayNote {
                start: ClipTick::new(200),
                duration: TickSpan::new(400),
                pitch: MidiNote::new(64).unwrap(),
                velocity: vel(0.85),
            }],
        )
        .unwrap();
    assert!(matches!(
        overlay_report.deadlines.as_slice(),
        [RenderDeadlineCheck::ReachableInCurrentPass { .. }]
    ));

    // Render to frame 8000 (inside the sounding overlay note!).
    let mut into_note = vec![0.0f32; (8000 - 1024) * 2];
    assert!(
        player
            .render(&mut into_note)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert_eq!(player.active_sequenced_notes(), 1);

    // Atomically commit the exact same note to the project pattern and replace the overlay!
    let rev = snap0.revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(200, 400, 64, 0.85),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap1 = service.read().snapshot().clone();
    let commit_report = player
        .commit_overlay_revision(&snap0, &snap1, overlay_id)
        .unwrap();
    assert_eq!(commit_report.outcome, PatternUpdateOutcome::AppliedMidPass);
    // Adopted sounding overlay note is reported honestly as AdoptedFromOverlay, NOT MissedCurrentPass!
    assert_eq!(
        commit_report.deadlines,
        vec![RenderDeadlineCheck::AdoptedFromOverlay {
            pass: LoopPassIndex::ZERO,
            onset_frame: FrameCount::new(5000),
        }]
    );
    assert_eq!(player.active_sequenced_notes(), 1);

    // Render past frame 15,000: note releases ONCE cleanly.
    let mut past_end = vec![0.0f32; 8000 * 2];
    assert!(
        player
            .render(&mut past_end)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert_eq!(player.active_sequenced_notes(), 0);

    // Stop releases sequenced notes while keeping monitoring alive; Panic releases BOTH.
    player.seek(ClipTick::new(200)).unwrap();
    let mut start_again = vec![0.0f32; 512 * 2];
    assert!(
        player
            .render(&mut start_again)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert_eq!(player.active_sequenced_notes(), 1);
    assert_eq!(
        player.monitor_note_on(MidiNote::new(67).unwrap(), vel(0.8)),
        MonitorDispatchOutcome::Queued
    );
    player.stop_playback().unwrap();
    assert_eq!(player.active_sequenced_notes(), 0);
    assert_eq!(player.active_monitored_notes(), 1);

    player.panic().unwrap();
    assert_eq!(player.active_sequenced_notes(), 0);
    assert_eq!(player.active_monitored_notes(), 0);
    let mut drain = vec![0.0f32; 256 * 2];
    assert!(
        player
            .render(&mut drain)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    player.interrupt().unwrap();
}

#[test]
fn loop_clock_custom_sub_window_and_anchor_respect_real_tempo_changes_and_rate_mismatch() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    // Anchor = 960, sub-window = [960, 1920) -> song ticks [1920, 2880).
    // Default tempo 120 BPM; step to 240 BPM at song tick 2400 (mid-window!).
    let (service, _, _) = open_subtractive_service_with_changes(
        120.0,
        3840,
        vec![TempoChange {
            at: SongTick::new(2400),
            bpm: TempoBpm::try_from(240.0).unwrap(),
            shape: TempoShape::Step,
        }],
    );
    let snap = service.read().snapshot().clone();
    let window = PatternLoopWindow::new(ClipTick::new(960), ClipTick::new(1920)).unwrap();
    let clock = LoopClock::prepare(&snap, rate, SongTick::new(960), window).unwrap();

    // Verify against independent reference TempoMap:
    // First half [1920, 2400) = 480 ticks @ 120 BPM = 12,000 frames.
    // Second half [2400, 2880) = 480 ticks @ 240 BPM = 6,000 frames.
    // Total loop_frames = 18,000 frames!
    let ref_map = TempoMap::new(
        Bpm::new(120.0).unwrap(),
        &[EngineTempoChange::step(
            MusicalTick::new(2400),
            Bpm::new(240.0).unwrap(),
        )],
        synth_engine_v2::quantities::SampleRate::new(48_000.0).unwrap(),
    )
    .unwrap();
    let ref_len = ref_map
        .position_of(MusicalTick::new(2880))
        .unwrap()
        .as_u64()
        - ref_map
            .position_of(MusicalTick::new(1920))
            .unwrap()
            .as_u64();
    assert_eq!(clock.loop_frames(), FrameCount::new(ref_len));
    assert_eq!(clock.loop_frames(), FrameCount::new(18_000));

    // Frame 12,000 is the exact tempo change point -> local tick 1440.
    let at_change = clock.map_input_timestamp(SampleTime::new(12_000)).unwrap();
    assert_eq!(at_change.tick(), ClipTick::new(1440));
    // Frame 15,000 is halfway through the 240 BPM half -> local tick 1440 + 240 = 1680!
    let in_fast_half = clock.map_input_timestamp(SampleTime::new(15_000)).unwrap();
    assert_eq!(in_fast_half.tick(), ClipTick::new(1680));

    // Mismatched DeviceSampleRate vs TempoMap rate is explicitly refused!
    assert!(
        LoopClock::from_tempo_map(
            ref_map,
            DeviceSampleRate::new(44_100).unwrap(),
            SongTick::new(960),
            window,
        )
        .is_err()
    );

    // Final half-tick of pass 0 keeps `(capture_pass=0, frame_in_pass=17_999)` exact while
    // wrapping `(projected_pass=1, tick=window.start)` with positive `frame_error`!
    let near_end_mapped = clock.map_input_timestamp(SampleTime::new(17_999)).unwrap();
    assert_eq!(near_end_mapped.capture_pass(), LoopPassIndex::ZERO);
    assert_eq!(near_end_mapped.frame_in_pass(), FrameCount::new(17_999));
    assert_eq!(near_end_mapped.projected_pass(), LoopPassIndex::new(1));
    assert_eq!(near_end_mapped.tick(), ClipTick::new(960));
    assert_eq!(near_end_mapped.frame_error(), FrameDelta::new(1));
}

#[test]
fn apply_snapshot_update_rejects_mismatched_base_revision_and_skips_unplayable_deadlines() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let snap0 = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap0, pattern_id, instrument_id, rate).unwrap();

    // Advance snapshot to snap1 with an unplayable zero-duration note -> deadlines must be empty!
    let rev0 = snap0.revision().expected();
    assert_eq!(
        service
            .execute(
                rev0,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(480, 0, 60, 0.8),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap1 = service.read().snapshot().clone();
    let r1 = player.apply_snapshot_update(&snap0, &snap1).unwrap();
    assert_eq!(r1.outcome, PatternUpdateOutcome::AppliedMidPass);
    assert!(r1.deadlines.is_empty());

    // Passing stale `snap0` as `before` now that player holds `snap1` MUST refuse!
    assert!(player.apply_snapshot_update(&snap0, &snap1).is_err());

    // Editing `master.volume` on the SAME open instance MUST return RequiresRecompile
    // (GraphRoute::Audition consumes `master`) and MUST NOT advance `snapshot_revision`.
    let master_id = snap1.document().data().master.id;
    assert_eq!(
        service
            .execute(
                snap1.revision().expected(),
                AtomicEdit::single(ProjectOperation::Routing(RoutingEdit::SetMasterVolume {
                    master: master_id,
                    volume: synth_project_v2::values::LinearGain::try_from(
                        synth_core_v2::Gain::new(0.5).unwrap(),
                    )
                    .unwrap(),
                })),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap2 = service.read().snapshot().clone();
    assert!(matches!(
        classify_pattern_update(&snap1, &snap2, pattern_id, instrument_id),
        PatternUpdateClassification::RequiresRecompile { reason } if reason.contains("master")
    ));
    let master_report = player.apply_snapshot_update(&snap1, &snap2).unwrap();
    assert!(matches!(
        master_report.outcome,
        PatternUpdateOutcome::RequiresRecompile { .. }
    ));
    assert_eq!(player.snapshot_revision(), snap1.revision());
    player.interrupt().unwrap();
}
