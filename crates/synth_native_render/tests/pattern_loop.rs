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
use synth_native_render::owned_patch::jobs::arrangement_playback::{
    ReplaceAttempt, ReplacementStatus,
};
use synth_native_render::owned_patch::jobs::audition::CutoffControls;
use synth_native_render::owned_patch::jobs::loop_record::{
    CaptureEventDisposition, CaptureSourceEvent, CaptureSourceInitialState, LoopRecordConfig,
    LoopRecordSealReason,
};
use synth_native_render::owned_patch::jobs::observation::ObservationTarget;
use synth_native_render::owned_patch::jobs::pattern_loop::{
    ArticulationRejectionReason, LoopClock, LoopPassIndex, LoopWrapCount, MonitorDispatchOutcome,
    MonitorRefusalReason, OverlayNote, OverlayTakeId, PatternLoopPlayback, PatternLoopWindow,
    PatternPlaybackDiagnostic, PatternReplaceCompiledAttempt, PatternUpdateClassification,
    PatternUpdateOutcome, PreparedPatternLoopProgram, RenderDeadlineCheck, classify_pattern_update,
};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::{
        application::ApplicationService,
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::{
            ApplicationCore, ApplicationLimits, AtomicEdit, DocumentByteCount, EditorEdit,
            GridEdit, HistoryByteCount, HistoryUnitCount, MusicalEdit, NoteDraft, OperationCount,
            OperationEffect, PatternProperties, PatternTarget, PreparationByteCount,
            ProjectOperation, RetainedAssetByteCount, RoutingEdit,
        },
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    automation::SongTick,
    editor::{EditorRowCount, EditorRowGrid, EditorTicksPerRow, VoiceLaneIndex},
    identity::{EntityKind, GraphId, InstrumentId, NodeId, PatternId},
    note_grid::{
        ChordSelection, ChromaticInterval, EuclideanPulseCount, EuclideanRotation,
        EuclideanStepCount, NoteGridConfig, NoteGridOutput, NoteInput, NoteSignal, StrumDirection,
    },
    notes::{
        ClipTick, GlideFrom, GlideInterpolation, NoteExpression, NoteGlide, NoteVelocity, Ornament,
        OrnamentDynamics, OrnamentHitCount, OrnamentPlacement, OrnamentSpacing, TickSpan, Vibrato,
        VibratoShape,
    },
    patterns::ClipLength,
    sampling::UnitValue,
    transport::{TempoBpm, TempoChange, TempoShape},
    values::{LinearGain, ModulationRate, NoteTime, PitchOffset, ProjectSeed, Transpose},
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
        PatternPlaybackDiagnostic::ImplicitDurationUntilLoopEnd { note: Some(n), end }
            if *n == n1_id && *end == ClipTick::new(960)
    )));
    // Ornaments, expression shaping, Note Grids, and per-note articulation (`legato`, `glide`,
    // `vibrato`) are all executed canonically without unsupported-field diagnostics.
    assert!(
        !diags
            .iter()
            .any(|d| matches!(d, PatternPlaybackDiagnostic::InvalidArticulation { .. }))
    );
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

#[test]
fn overdub_pass_selection_replaces_the_layer_and_preserves_the_raw_take() {
    use synth_project_v2::authoring::{operations::NoteCommitMode, recording::*};
    let (service, pattern, instrument) = open_subtractive_service(120., 960);
    let base = service.read().snapshot().clone();
    let mut player = PatternLoopPlayback::prepare_pattern(
        &base,
        pattern,
        instrument,
        DeviceSampleRate::DVD_QUALITY,
    )
    .unwrap();
    let limits = RecordingLimits {
        rows: CaptureRowCount::new(2),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(64),
        projection_bytes: RecordingBytes::new(16384),
        receipt_bytes: RecordingBytes::new(32768),
        pinned_bytes: RecordingBytes::new(1_000_000),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let arm = LoopNoteArmContext {
        base,
        pattern,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Grid(TickSpan::new(120)),
        max_passes: RecordedPassCount::try_new(2).unwrap(),
    };
    let first = RecordedPassId::try_new(11).unwrap();
    let last = RecordedPassId::try_new(25).unwrap();
    let segment = |pass, ordinal, pitch| ProjectedLoopSegment {
        pass,
        occurrence: RecordedOccurrence::new(
            RecordedSourceGeneration::try_new(4).unwrap(),
            RecordedOccurrenceOrdinal::try_new(ordinal).unwrap(),
        ),
        start: SongTick::new(60),
        end: SongTick::new(540),
        pitch: MidiNote::new(pitch).unwrap(),
        velocity: vel(0.9),
        onset_error: NativeFrameError::new(-1),
        release_error: NativeFrameError::new(2),
        attack: true,
        continues: false,
        ending: LoopSegmentEnding::KeyRelease,
    };
    let take = OwnedLoopNoteProjection {
        passes: vec![first, last],
        segments: vec![segment(first, 1, 60), segment(last, 2, 64)],
    };
    let original = take.clone();
    let overlay = OverlayTakeId::try_new(1).unwrap();
    let draft = |passes| {
        arm.draft(
            LoopPassSelection::try_new(passes).unwrap(),
            CarryOutPolicy::Refuse,
        )
    };
    let (preview, report) = player
        .preview_overdub(overlay, &draft(vec![first, last]), &take, limits)
        .unwrap();
    assert_eq!(report.deadlines.len(), 2);
    assert_eq!(preview.inserted_notes[0].draft.start, ClipTick::new(0));
    assert_eq!(preview.inserted_notes[0].draft.duration, TickSpan::new(480));
    let mut audio = [0.; 512];
    let _progress = player.render(&mut audio).unwrap();
    assert_eq!(player.active_sequenced_notes(), 2);
    let (preview, _report) = player
        .preview_overdub(overlay, &draft(vec![first]), &take, limits)
        .unwrap();
    assert_eq!(preview.inserted_notes.len(), 1);
    assert_eq!(player.active_sequenced_notes(), 1);
    let mut replace = draft(vec![first]);
    replace.mode = NoteCommitMode::Replace;
    assert!(
        player
            .preview_overdub(overlay, &replace, &take, limits)
            .is_err()
    );
    assert_eq!(player.active_sequenced_notes(), 1);
    player.clear_take_overlay(overlay).unwrap();
    assert_eq!(player.active_sequenced_notes(), 0);
    assert_eq!(take, original);
    assert_eq!(player.snapshot_revision(), arm.base.revision());
}

#[test]
fn completed_take_reaches_the_next_attack_only_before_the_render_frontier() {
    // At 48 kHz and 120 BPM the audible release is at tick 956 in pass zero.
    // The next onset is tick 4 in pass one, exactly 200 frames later.
    let (service, pattern, instrument) = open_subtractive_service(120., 960);
    let snapshot = service.read().snapshot().clone();
    for depth in [128usize, 200, 256] {
        let mut player = PatternLoopPlayback::prepare_pattern(
            &snapshot,
            pattern,
            instrument,
            DeviceSampleRate::DVD_QUALITY,
        )
        .unwrap();
        let mut before = vec![0.; (23900 + depth) * 2];
        let progress = player.render(&mut before).unwrap();
        assert!(progress.event_diagnostics.is_empty());
        player
            .clock_mut()
            .record_consumed_frames(FrameCount::new(23900))
            .unwrap();
        let clock = player.clock();
        let release = clock
            .map_input_timestamp(SampleTime::new(clock.consumed_frames().as_u64()))
            .unwrap();
        assert_eq!(release.capture_pass(), LoopPassIndex::ZERO);
        assert_eq!(release.tick(), ClipTick::new(956));
        assert_eq!(
            clock.producer_position().unwrap().pass(),
            LoopPassIndex::new(1)
        );
        let take = OverlayTakeId::try_new(12).unwrap();
        let note = OverlayNote {
            start: ClipTick::new(4),
            duration: TickSpan::new(952),
            pitch: MidiNote::C4,
            velocity: vel(0.9),
        };
        let report = player.set_take_overlay(take, vec![note]).unwrap();
        let mut after = [0.; 2048];
        let progress = player.render(&mut after).unwrap();
        assert!(progress.event_diagnostics.is_empty());
        if depth <= 200 {
            assert!(
                matches!(report.deadlines.as_slice(),[RenderDeadlineCheck::ReachableInCurrentPass{pass,..}] if *pass==LoopPassIndex::new(1))
            );
            assert!(peak_abs(&after) > 0.01);
        } else {
            assert!(
                matches!(report.deadlines.as_slice(),[RenderDeadlineCheck::MissedCurrentPass{next_pass,..}] if *next_pass==LoopPassIndex::new(2))
            );
            assert_eq!(peak_abs(&after), 0.);
            let mut retained = vec![0.; 48000];
            let progress = player.render(&mut retained).unwrap();
            assert!(progress.event_diagnostics.is_empty());
            assert!(peak_abs(&retained) > 0.01);
        }
    }
}

#[test]
fn live_lane_rejects_channel_mute_and_unmatched_monitor_release() {
    let (mut service, pattern, instrument) = open_subtractive_service(120., 960);
    let base = service.read().snapshot().clone();
    let mut player = PatternLoopPlayback::prepare_pattern(
        &base,
        pattern,
        instrument,
        DeviceSampleRate::DVD_QUALITY,
    )
    .unwrap();
    let channel = &base.document().data().instruments[0].channel;
    let mut mix = channel.mix.clone();
    mix.mute = !mix.mute;
    let _result = service
        .execute(
            base.revision().expected(),
            AtomicEdit::single(ProjectOperation::Routing(RoutingEdit::SetChannelMix {
                instrument,
                channel: channel.id,
                mix,
            })),
        )
        .unwrap();
    let report = player
        .apply_sequencer_update(&base, service.read().snapshot())
        .unwrap();
    assert!(matches!(
        report.outcome,
        PatternUpdateOutcome::RequiresRecompile { .. }
    ));
    assert_eq!(player.snapshot_revision(), base.revision());
    assert_eq!(
        player.monitor_note_off(MidiNote::C4),
        MonitorDispatchOutcome::Refused(MonitorRefusalReason::UnmatchedRelease)
    );
    assert!(
        player
            .render(&mut [0.; 512])
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
}

#[test]
fn seek_chase_reserves_quota_before_later_edges() {
    let (service, pattern, instrument) = open_subtractive_service(120., 960);
    let base = service.read().snapshot().clone();
    let mut player = PatternLoopPlayback::prepare_pattern(
        &base,
        pattern,
        instrument,
        DeviceSampleRate::DVD_QUALITY,
    )
    .unwrap();
    let mut notes = vec![OverlayNote {
        start: ClipTick::new(0),
        duration: TickSpan::new(500),
        pitch: MidiNote::C4,
        velocity: vel(0.9),
    }];
    for start in [101, 105, 109, 113] {
        for key in 61..=68 {
            notes.push(OverlayNote {
                start: ClipTick::new(start),
                duration: TickSpan::new(1),
                pitch: MidiNote::new(key).unwrap(),
                velocity: vel(0.9),
            });
        }
    }
    let _report = player
        .set_take_overlay(OverlayTakeId::try_new(1).unwrap(), notes)
        .unwrap();
    player.seek(ClipTick::new(100)).unwrap();
    let progress = player.render(&mut [0.; 1024]).unwrap();
    assert!(progress.event_diagnostics.iter().all(|d| d.reason
        != synth_native_render::owned_patch::jobs::LoopEventReason::SameFrameQuotaReached));
    assert_eq!(player.active_sequenced_notes(), 1);
}

#[test]
fn over_quota_seek_reports_excess_gates_and_keeps_playing() {
    let (service, pattern, instrument) = open_subtractive_service(120., 960);
    let base = service.read().snapshot().clone();
    let mut player = PatternLoopPlayback::prepare_pattern(
        &base,
        pattern,
        instrument,
        DeviceSampleRate::DVD_QUALITY,
    )
    .unwrap();
    let notes = (24..=100)
        .map(|key| OverlayNote {
            start: ClipTick::new(0),
            duration: TickSpan::new(480),
            pitch: MidiNote::new(key).unwrap(),
            velocity: vel(0.7),
        })
        .collect();
    let _report = player
        .set_take_overlay(OverlayTakeId::try_new(1).unwrap(), notes)
        .unwrap();
    player.seek(ClipTick::new(240)).unwrap();
    let progress = player.render(&mut [0.; 512]).unwrap();
    assert!(progress.event_diagnostics.iter().any(|d| d.reason
        == synth_native_render::owned_patch::jobs::LoopEventReason::SameFrameQuotaReached));
    let _progress = player.render(&mut [0.; 512]).unwrap();
    assert!(player.is_playing());
}

#[test]
fn live_script_value_can_change_but_removing_it_requires_recompile() {
    use synth_project_v2::{
        authoring::{
            application::ApplicationReservation,
            operations::{GraphTarget, HistoryDirection, NativeNodeFactory, NodeDraft},
            parameter_fields::{ParameterOwner, nodes},
        },
        scripts::ScriptDomain,
        values::ParameterKey,
    };
    let (mut service, pattern, instrument) = open_subtractive_service(120., 960);
    let initial = service.read().snapshot().clone();
    let graph = initial.document().data().instruments[0].patch.graph.id;
    let add = ProjectOperation::AddNode {
        graph: GraphTarget::Existing(graph),
        draft: NodeDraft {
            description: "Loop test".into(),
            factory: NativeNodeFactory::Script {
                domain: ScriptDomain::Control,
                source: "param a = 0.1 [0, 1]\nout = a".to_owned().into(),
                reserve_names: vec![ParameterKey::try_from("a".to_owned()).unwrap()],
            },
        },
    };
    let _added = service
        .execute(initial.revision().expected(), AtomicEdit::single(add))
        .unwrap();
    let base = service.read().snapshot().clone();
    let (_, node, owner) = nodes(base.document())
        .find(|(id, _, owner)| *id == graph && matches!(owner, ParameterOwner::Script { .. }))
        .unwrap();
    let edit = owner.operation(node, "/parameters/0", "0.5").unwrap();
    let mut player = PatternLoopPlayback::prepare_pattern(
        &base,
        pattern,
        instrument,
        DeviceSampleRate::DVD_QUALITY,
    )
    .unwrap();
    let _applied = service
        .execute(base.revision().expected(), AtomicEdit::single(edit))
        .unwrap();
    let after = service.read().snapshot().clone();
    let report = player.apply_sequencer_update(&base, &after).unwrap();
    assert_eq!(report.outcome, PatternUpdateOutcome::EditorOnlyNoOp);
    let undo = service
        .prepare_history(after.revision().expected(), HistoryDirection::Undo)
        .unwrap();
    let ApplicationReservation::Ready(reserved) = service.reserve(undo) else {
        panic!("undo unavailable")
    };
    let (operation, _) = reserved.publish().into_parts();
    assert_eq!(operation.effect(), OperationEffect::Complete);
    let report = player
        .apply_sequencer_update(&after, service.read().snapshot())
        .unwrap();
    assert!(matches!(
        report.outcome,
        PatternUpdateOutcome::RequiresRecompile { .. }
    ));
    assert_eq!(player.snapshot_revision(), after.revision());
}

#[path = "support/exact_loop.rs"]
mod exact;

#[test]
fn loop_take_projection_rejects_each_exhausted_budget_and_keeps_the_take() {
    use synth_engine_v2::recording::notes::{CaptureDisposition, Midi1Input};
    use synth_project_v2::authoring::{operations::NoteCommitMode, recording::*};
    let (service, pattern, instrument) = open_subtractive_service(120., 960);
    let arm = LoopNoteArmContext {
        base: service.read().snapshot().clone(),
        pattern,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(1).unwrap(),
    };
    let (mut source, mut producer) =
        exact::exact_loop_source(instrument, DeviceSampleRate::DVD_QUALITY);
    source.prepare(&arm).unwrap();
    let (stream, _, _) = synth_native_render::owned_patch::jobs::loop_take::prepare_capture_stream(
        &arm,
        instrument,
        DeviceSampleRate::DVD_QUALITY,
        synth_engine_v2::quantities::PreparedBytes::limit(32 << 20).unwrap(),
    )
    .unwrap();
    let minimum = (17 << 20) + stream.retained_backing_bound().unwrap().get();
    assert!(source.reserved_bytes() >= RecordingBytes::new(minimum));
    source.activate().unwrap();
    for (at, status) in [(0, 0x90), (200, 0x80)] {
        let input = Midi1Input::from_bytes([status, 64, 100]).unwrap();
        assert_eq!(
            producer
                .publish(SampleTime::new(at), input)
                .unwrap()
                .capture,
            CaptureDisposition::Recorded
        );
    }
    producer.render(&mut [0.; 512]).unwrap();
    producer.fence(SampleTime::new(256)).unwrap();
    assert_eq!(producer.finish().unwrap(), CaptureState::Complete);
    assert_eq!(source.poll().unwrap().state(), CaptureState::Complete);
    let bytes =
        u64::try_from(size_of::<RecordedPassId>() + size_of::<ProjectedLoopSegment>()).unwrap();
    let exact = RecordingLimits {
        rows: CaptureRowCount::new(1),
        total_bytes: RecordingBytes::new(128 << 20),
        projection_notes: RecordedNoteCount::new(1),
        projection_bytes: RecordingBytes::new(bytes),
        receipt_bytes: RecordingBytes::new(1 << 20),
        pinned_bytes: RecordingBytes::new(8 << 20),
        preparation_bytes: RecordingBytes::new(32 << 20),
    };
    for insufficient in [
        RecordingLimits {
            projection_notes: RecordedNoteCount::new(0),
            ..exact
        },
        RecordingLimits {
            projection_bytes: RecordingBytes::new(bytes - 1),
            ..exact
        },
    ] {
        assert!(matches!(
            source.project(insufficient),
            Err(BackendError::State("Loop projection exceeds budget"))
        ));
    }
    let take = source.project(exact).unwrap();
    assert_eq!(take.passes.len(), 1);
    assert_eq!(take.segments.len(), 1);
    assert_eq!(take.segments[0].end, SongTick::new(8));
}

fn open_seeded_subtractive_service(
    bpm: f64,
    pattern_ticks: u64,
    seed: u64,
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
    candidate.seed = Some(ProjectSeed::new(seed));
    candidate.placements.clear(); // Explicitly unplaced!
    candidate.transport.default_tempo = TempoBpm::try_from(bpm).unwrap();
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

#[test]
fn note_grid_euclidean_and_chord_play_and_hot_edit_without_clock_reset() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_seeded_subtractive_service(120.0, 960, 7);

    // Create two Note Grids: one attached to the unplaced pattern, one unrelated.
    let rev = service.read().snapshot().revision().expected();
    let r = service
        .execute(
            rev,
            AtomicEdit::new(vec![
                ProjectOperation::Grid(GridEdit::CreateNote),
                ProjectOperation::Grid(GridEdit::CreateNote),
            ]),
        )
        .unwrap();
    let created = r.operation().created();
    assert_eq!(created[0].kind(), EntityKind::Graph);
    assert_eq!(created[1].kind(), EntityKind::Graph);
    let grid_id = GraphId::try_from(created[0].ordinal().as_u64()).unwrap();
    let unrelated_grid_id = GraphId::try_from(created[1].ordinal().as_u64()).unwrap();

    // Populate `grid_id` with Euclidean(steps=4, pulses=2, step_length=240) -> Chord([0, 7]).
    let rev = service.read().snapshot().revision().expected();
    let r = service
        .execute(
            rev,
            AtomicEdit::new(vec![
                ProjectOperation::Grid(GridEdit::AddNote {
                    graph: grid_id,
                    config: NoteGridConfig::Euclidean {
                        steps: EuclideanStepCount::new(4),
                        pulses: EuclideanPulseCount::new(2),
                        rotation: EuclideanRotation::new(0),
                        step_length: TickSpan::new(240),
                        pitch: MidiNote::new(60).unwrap(),
                        velocity: vel(0.85),
                    },
                    position: None,
                }),
                ProjectOperation::Grid(GridEdit::AddNote {
                    graph: grid_id,
                    config: NoteGridConfig::Chord {
                        intervals: vec![ChromaticInterval::new(0), ChromaticInterval::new(7)],
                        strum: TickSpan::new(0),
                        direction: StrumDirection::Up,
                        selection: ChordSelection::All,
                    },
                    position: None,
                }),
            ]),
        )
        .unwrap();
    assert_eq!(r.operation().created()[0].kind(), EntityKind::Node);
    assert_eq!(r.operation().created()[1].kind(), EntityKind::Node);
    let euclid_node = NodeId::try_from(r.operation().created()[0].ordinal().as_u64()).unwrap();
    let chord_node = NodeId::try_from(r.operation().created()[1].ordinal().as_u64()).unwrap();

    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::Grid(GridEdit::NoteCable {
                        graph: grid_id,
                        from: euclid_node,
                        to: chord_node,
                        signal: NoteSignal::Notes,
                        input: NoteInput::Notes,
                    }),
                    ProjectOperation::Grid(GridEdit::Output {
                        graph: grid_id,
                        output: NoteGridOutput::Node(chord_node),
                    }),
                    ProjectOperation::Musical(MusicalEdit::SetPatternProperties {
                        pattern: PatternTarget::Existing(pattern_id),
                        properties: PatternProperties {
                            name: "Euclid Pattern".to_owned(),
                            description: String::new(),
                            length: ClipLength::try_from(960).unwrap(),
                            note_graph: Some(grid_id),
                        },
                    }),
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );

    let snap0 = service.read().snapshot().clone();
    // Pattern has ZERO authored notes, yet Euclidean + Chord must generate real audio!
    assert!(snap0.document().data().patterns[0].notes.is_empty());
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap0, pattern_id, instrument_id, rate).unwrap();
    assert!(
        !player
            .diagnostics()
            .iter()
            .any(|d| matches!(d, PatternPlaybackDiagnostic::InvalidArticulation { .. }))
    );

    let mut pcm0 = vec![0.0f32; 6_000 * 2];
    let p0 = player.render(&mut pcm0).unwrap();
    assert!(p0.event_diagnostics.is_empty());
    assert!(peak_abs(&pcm0) > 0.01, "Euclidean+Chord must sound");
    let frame_before_edit = player.clock().rendered_frames();

    // Editing an UNRELATED Note Grid must classify as EditorOnly and not touch playback.
    let rev = snap0.revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::Grid(GridEdit::AddNote {
                    graph: unrelated_grid_id,
                    config: NoteGridConfig::Chord {
                        intervals: vec![
                            ChromaticInterval::new(0),
                            ChromaticInterval::new(4),
                            ChromaticInterval::new(7),
                        ],
                        strum: TickSpan::new(0),
                        direction: StrumDirection::Up,
                        selection: ChordSelection::All,
                    },
                    position: None,
                })),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap1 = service.read().snapshot().clone();
    assert_eq!(
        classify_pattern_update(&snap0, &snap1, pattern_id, instrument_id),
        PatternUpdateClassification::EditorOnly
    );
    let r_unrelated = player.apply_snapshot_update(&snap0, &snap1).unwrap();
    assert_eq!(r_unrelated.outcome, PatternUpdateOutcome::EditorOnlyNoOp);

    // Hot-editing the REFERENCED Note Grid (adding a 3rd chord tone via a second Chord node)
    // must classify as PatternNotesChanged and hot-update mid-pass WITHOUT resetting clock!
    let rev = snap1.revision().expected();
    let added = service
        .execute(
            rev,
            AtomicEdit::single(ProjectOperation::Grid(GridEdit::AddNote {
                graph: grid_id,
                config: NoteGridConfig::Chord {
                    intervals: vec![
                        ChromaticInterval::new(0),
                        ChromaticInterval::new(4),
                        ChromaticInterval::new(7),
                        ChromaticInterval::new(12),
                    ],
                    strum: TickSpan::new(0),
                    direction: StrumDirection::Up,
                    selection: ChordSelection::All,
                },
                position: None,
            })),
        )
        .unwrap();
    assert_eq!(added.operation().created()[0].kind(), EntityKind::Node);
    let richer_chord = NodeId::try_from(added.operation().created()[0].ordinal().as_u64()).unwrap();
    let rev = service.read().snapshot().revision().expected();
    let old_edge = service
        .read()
        .snapshot()
        .document()
        .data()
        .note_graphs
        .iter()
        .find(|g| g.id == grid_id)
        .unwrap()
        .edges[0]
        .id;
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::Grid(GridEdit::Disconnect {
                        graph: grid_id,
                        edge: old_edge,
                    }),
                    ProjectOperation::Grid(GridEdit::NoteCable {
                        graph: grid_id,
                        from: euclid_node,
                        to: richer_chord,
                        signal: NoteSignal::Notes,
                        input: NoteInput::Notes,
                    }),
                    ProjectOperation::Grid(GridEdit::Output {
                        graph: grid_id,
                        output: NoteGridOutput::Node(richer_chord),
                    }),
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap2 = service.read().snapshot().clone();
    assert_eq!(
        classify_pattern_update(&snap1, &snap2, pattern_id, instrument_id),
        PatternUpdateClassification::PatternNotesChanged {
            length_changed: false
        }
    );
    let report = player.apply_snapshot_update(&snap1, &snap2).unwrap();
    assert_eq!(report.outcome, PatternUpdateOutcome::AppliedMidPass);
    // Clock did NOT reset!
    assert_eq!(player.clock().rendered_frames(), frame_before_edit);
    // Newly added chord tones at tick 0 (missed) and tick 480 (reachable) both reported!
    assert!(
        report
            .deadlines
            .iter()
            .any(|d| matches!(d, RenderDeadlineCheck::ReachableInCurrentPass { .. }))
    );
    assert!(
        report
            .deadlines
            .iter()
            .any(|d| matches!(d, RenderDeadlineCheck::MissedCurrentPass { .. }))
    );

    let mut pcm1 = vec![0.0f32; 18_000 * 2];
    assert!(
        player
            .render(&mut pcm1)
            .unwrap()
            .event_diagnostics
            .is_empty()
    );
    assert!(peak_abs(&pcm1) > 0.01);
    player.interrupt().unwrap();
}

#[test]
fn expression_shaping_and_pass_varying_probability_are_deterministic_across_wraps() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_seeded_subtractive_service(120.0, 480, 123);

    // Add a note with 50% probability + accent(1.6) + gate(0.5).
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: NoteDraft {
                        start: ClipTick::new(0),
                        duration: Some(TickSpan::new(240)),
                        pitch: MidiNote::new(60).unwrap(),
                        velocity: vel(0.5),
                        legato: false,
                        glide: None,
                        expression: Some(NoteExpression {
                            vibrato: None,
                            accent: Some(
                                LinearGain::try_from(synth_core_v2::Gain::new(1.6).unwrap())
                                    .unwrap(),
                            ),
                            gate: Some(UnitValue::try_from(0.5).unwrap()),
                            ghost: false,
                            probability: Some(UnitValue::try_from(0.5).unwrap()),
                        }),
                        ornament: None,
                        note_graph: None,
                    },
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap = service.read().snapshot().clone();

    let mut player_a =
        PatternLoopPlayback::prepare_pattern(&snap, pattern_id, instrument_id, rate).unwrap();
    let mut player_b =
        PatternLoopPlayback::prepare_pattern(&snap, pattern_id, instrument_id, rate).unwrap();

    // Render 8 passes (~4s at 120 BPM, 480 ticks = 24,000 frames/pass) and inspect per-pass peaks.
    let pass_frames = usize::try_from(player_a.clock().loop_frames().as_u64()).unwrap();
    let mut peaks_a = Vec::new();
    let mut peaks_b = Vec::new();
    for _ in 0..8 {
        let mut buf_a = vec![0.0f32; pass_frames * 2];
        let mut buf_b = vec![0.0f32; pass_frames * 2];
        assert!(
            player_a
                .render(&mut buf_a)
                .unwrap()
                .event_diagnostics
                .is_empty()
        );
        assert!(
            player_b
                .render(&mut buf_b)
                .unwrap()
                .event_diagnostics
                .is_empty()
        );
        assert_eq!(buf_a, buf_b, "pass-varying playback must be bit-identical");
        peaks_a.push(peak_abs(&buf_a));
        peaks_b.push(peak_abs(&buf_b));
    }
    // Across 8 passes at p=0.5, we must see BOTH sounding passes AND gated passes!
    let sounded = peaks_a.iter().filter(|&&p| p > 0.01).count();
    assert!(
        (1..8).contains(&sounded),
        "expected pass-varying probability across 8 passes, got peaks {peaks_a:?}"
    );
    player_a.interrupt().unwrap();
    player_b.interrupt().unwrap();
}

#[test]
fn seedless_project_refuses_probability_transactional_without_mutating_running_player() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    // Base snapshot has `seed: None` and a plain note -> prepares and plays fine!
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(0, 240, 60, 0.85),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap0 = service.read().snapshot().clone();
    assert!(snap0.document().data().seed.is_none());
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap0, pattern_id, instrument_id, rate).unwrap();

    // Adding a probability-gated note on a seedless project refuses explicitly (never fabricates
    // a seed), AND leaves the running player intact at snap0!
    let rev = snap0.revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: NoteDraft {
                        start: ClipTick::new(480),
                        duration: Some(TickSpan::new(240)),
                        pitch: MidiNote::new(64).unwrap(),
                        velocity: vel(0.85),
                        legato: false,
                        glide: None,
                        expression: Some(NoteExpression {
                            vibrato: None,
                            accent: None,
                            gate: None,
                            ghost: false,
                            probability: Some(UnitValue::try_from(0.5).unwrap()),
                        }),
                        ornament: None,
                        note_graph: None,
                    },
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap1 = service.read().snapshot().clone();
    assert!(PatternLoopPlayback::prepare_pattern(&snap1, pattern_id, instrument_id, rate).is_err());
    assert!(player.apply_snapshot_update(&snap0, &snap1).is_err());
    assert_eq!(player.snapshot_revision(), snap0.revision());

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
fn hot_edit_after_loop_wrap_reports_only_newly_added_onsets_not_existing_notes() {
    let rate = DeviceSampleRate::new(48_000).unwrap();
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);

    // Start with two existing notes on pass 0.
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(0, 120, 60, 0.85),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(480, 120, 64, 0.85),
                    },
                ]),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap0 = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap0, pattern_id, instrument_id, rate).unwrap();

    // Render 1 full pass + 4,000 frames into pass 1 (past the first wrap!).
    let pass_frames = usize::try_from(player.clock().loop_frames().as_u64()).unwrap();
    let mut buf = vec![0.0f32; (pass_frames + 4_000) * 2];
    let progress = player.render(&mut buf).unwrap();
    assert_eq!(progress.wraps_completed, LoopWrapCount::new(1));
    assert_eq!(progress.producer.pass(), LoopPassIndex::new(1));
    assert!(progress.pass_diagnostics.is_empty());

    // Now add ONE new note at tick 720 (frame 18,000) during pass 1.
    let rev = snap0.revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(720, 120, 67, 0.85),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap1 = service.read().snapshot().clone();
    let report = player.apply_snapshot_update(&snap0, &snap1).unwrap();
    assert_eq!(report.outcome, PatternUpdateOutcome::AppliedMidPass);
    // ONLY the 1 newly added note must appear in deadlines — NOT the 2 unchanged notes from pass 0!
    assert_eq!(report.deadlines.len(), 1);
    assert!(matches!(
        report.deadlines[0],
        RenderDeadlineCheck::ReachableInCurrentPass {
            pass,
            onset_frame,
            ..
        } if pass == LoopPassIndex::new(1) && onset_frame == FrameCount::new(18_000)
    ));
    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_executes_glide_vibrato_and_surfaces_invalid_transposed_glide_pitch() {
    let rate = DeviceSampleRate::new(48_000).unwrap();

    let render_single = |glide: Option<NoteGlide>, vibrato: Option<Vibrato>, chunk: usize| {
        let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 480);
        let rev = service.read().snapshot().revision().expected();
        assert_eq!(
            service
                .execute(
                    rev,
                    AtomicEdit::single(ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: NoteDraft {
                            start: ClipTick::new(0),
                            duration: Some(TickSpan::new(360)),
                            pitch: MidiNote::new(69).unwrap(),
                            velocity: vel(0.85),
                            legato: false,
                            glide,
                            expression: vibrato.map(|v| NoteExpression {
                                vibrato: Some(v),
                                accent: None,
                                gate: None,
                                ghost: false,
                                probability: None,
                            }),
                            ornament: None,
                            note_graph: None,
                        },
                    }),
                )
                .unwrap()
                .operation()
                .effect(),
            OperationEffect::Complete
        );
        let snap = service.read().snapshot().clone();
        let mut player =
            PatternLoopPlayback::prepare_pattern(&snap, pattern_id, instrument_id, rate).unwrap();
        assert!(
            player.diagnostics().is_empty(),
            "{:?}",
            player.diagnostics()
        );
        let mut pcm = vec![0.0f32; 8_192 * 2];
        for block in pcm.chunks_mut(chunk * 2) {
            let p = player.render(block).unwrap();
            assert!(p.event_diagnostics.is_empty(), "{:?}", p.event_diagnostics);
        }
        player.interrupt().unwrap();
        pcm
    };

    let dry = render_single(None, None, 256);
    let glide_rel = Some(NoteGlide {
        from: GlideFrom::Semitones(PitchOffset::try_from(Semitones::new(-12.0).unwrap()).unwrap()),
        time: NoteTime::try_from(synth_core_v2::Milliseconds::new(80.0).unwrap()).unwrap(),
        interpolation: GlideInterpolation::Continuous,
    });
    let glide_pitch = Some(NoteGlide {
        from: GlideFrom::Pitch(MidiNote::new(57).unwrap()),
        time: NoteTime::try_from(synth_core_v2::Milliseconds::new(80.0).unwrap()).unwrap(),
        interpolation: GlideInterpolation::Continuous,
    });
    let vibrato = Some(Vibrato {
        depth: PitchOffset::try_from(Semitones::new(1.5).unwrap()).unwrap(),
        rate: ModulationRate::try_from(synth_core_v2::Hertz::new(7.5).unwrap()).unwrap(),
        delay: NoteTime::try_from(synth_core_v2::Milliseconds::new(0.0).unwrap()).unwrap(),
        shape: VibratoShape::Sine,
    });

    let pcm_glide_rel_256 = render_single(glide_rel.clone(), None, 256);
    let pcm_glide_rel_73 = render_single(glide_rel, None, 73);
    let pcm_glide_pitch = render_single(glide_pitch, None, 256);
    let pcm_vibrato_256 = render_single(None, vibrato.clone(), 256);
    let pcm_vibrato_73 = render_single(None, vibrato, 73);

    assert!(peak_abs(&dry) > 0.01);
    assert_eq!(pcm_glide_rel_256, pcm_glide_rel_73);
    assert_eq!(pcm_vibrato_256, pcm_vibrato_73);
    assert_ne!(dry, pcm_glide_rel_256, "glide must audibly change pitch");
    assert_ne!(dry, pcm_vibrato_256, "vibrato must audibly modulate pitch");
    let max_diff = pcm_glide_rel_256
        .iter()
        .zip(&pcm_glide_pitch)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_diff < 1e-5,
        "GlideFrom::Pitch(57) and GlideFrom::Semitones(-12) to pitch 69 must match, diff={max_diff}"
    );

    // An authored GlideFrom::Pitch that transposes out of MIDI 0..=127 under instrument
    // transpose must surface InvalidArticulation rather than silently dropping glide!
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut std::io::Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("native project");
    };
    let mut candidate = document.into_candidate();
    candidate.transport.default_tempo = TempoBpm::try_from(120.0).unwrap();
    candidate.instruments[0].performance.transpose =
        Transpose::try_from(Semitones::new(-24.0).unwrap()).unwrap();
    let pattern_id = candidate.patterns[0].id;
    let instrument_id = candidate.instruments[0].id;
    candidate.patterns[0].length = ClipLength::try_from(480).unwrap();
    candidate.patterns[0].notes.clear();
    candidate.patterns[0].note_order.clear();
    candidate.editor.note_lanes.clear();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    let mut service: ApplicationService<()> = ApplicationService::new(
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
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: NoteDraft {
                        start: ClipTick::new(0),
                        duration: Some(TickSpan::new(240)),
                        pitch: MidiNote::new(60).unwrap(),
                        velocity: vel(0.85),
                        legato: false,
                        glide: Some(NoteGlide {
                            from: GlideFrom::Pitch(MidiNote::new(12).unwrap()),
                            time: NoteTime::try_from(
                                synth_core_v2::Milliseconds::new(50.0).unwrap(),
                            )
                            .unwrap(),
                            interpolation: GlideInterpolation::Continuous,
                        }),
                        expression: None,
                        ornament: Some(Ornament {
                            count: OrnamentHitCount::new(3),
                            spacing: TickSpan::new(20),
                            spacing_curve: OrnamentSpacing::Even,
                            dynamics: OrnamentDynamics::Flat,
                            placement: OrnamentPlacement::OnBeat,
                            pitch_offset: PitchOffset::try_from(Semitones::new(0.0).unwrap())
                                .unwrap(),
                            grace_gate: UnitValue::try_from(0.5).unwrap(),
                        }),
                        note_graph: None,
                    },
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap = service.read().snapshot().clone();
    let note_id = snap.document().data().patterns[0].notes[0].id;
    let player =
        PatternLoopPlayback::prepare_pattern(&snap, pattern_id, instrument_id, rate).unwrap();
    // Deduplicated to one typed InvalidArticulation diagnostic even though the ornament
    // expanded the note into 3 hits, and the unplayable intervals are omitted.
    let invalid: Vec<_> = player
        .diagnostics()
        .iter()
        .filter(|d| {
            matches!(
                d,
                PatternPlaybackDiagnostic::InvalidArticulation {
                    note: Some(n),
                    reason: ArticulationRejectionReason::GlideSourcePitchOutOfRange,
                } if *n == note_id
            )
        })
        .collect();
    assert_eq!(
        invalid.len(),
        1,
        "expected exactly one deduplicated InvalidArticulation diagnostic, got {:?}",
        player.diagnostics()
    );
    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_executes_abutting_and_overlapping_legato_without_stealing_live_monitor() {
    let rate = DeviceSampleRate::new(48_000).unwrap();

    let render_two_notes = |second_start: u64, legato: bool, hold_monitor: bool| -> Vec<f32> {
        let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
        let rev = service.read().snapshot().revision().expected();
        assert_eq!(
            service
                .execute(
                    rev,
                    AtomicEdit::new(vec![
                        ProjectOperation::AddNote {
                            pattern: PatternTarget::Existing(pattern_id),
                            draft: note_draft(0, 240, 60, 0.85),
                        },
                        ProjectOperation::AddNote {
                            pattern: PatternTarget::Existing(pattern_id),
                            draft: NoteDraft {
                                start: ClipTick::new(second_start),
                                duration: Some(TickSpan::new(240)),
                                pitch: MidiNote::new(67).unwrap(),
                                velocity: vel(0.85),
                                legato,
                                glide: None,
                                expression: None,
                                ornament: None,
                                note_graph: None,
                            },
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
        assert!(
            player.diagnostics().is_empty(),
            "{:?}",
            player.diagnostics()
        );
        if hold_monitor {
            assert_eq!(
                player.monitor_note_on(MidiNote::new(48).unwrap(), vel(0.85)),
                MonitorDispatchOutcome::Queued
            );
        }
        // Render 16,000 frames (covers both notes [0, 6000) and [second_start, +6000) at 25 frames/tick).
        let mut pcm = vec![0.0f32; 16_000 * 2];
        for block in pcm.chunks_mut(256 * 2) {
            let p = player.render(block).unwrap();
            assert!(
                p.event_diagnostics.is_empty(),
                "legato must never emit VoiceLimitNotSounded or UnmatchedRelease: {:?}",
                p.event_diagnostics
            );
        }
        if hold_monitor {
            assert_eq!(player.active_monitored_notes(), 1);
            assert_eq!(
                player.monitor_note_off(MidiNote::new(48).unwrap()),
                MonitorDispatchOutcome::Queued
            );
        }
        player.interrupt().unwrap();
        pcm
    };

    // Abutting phrase: note 1 [0, 240), note 2 [240, 480).
    let abutting_legato = render_two_notes(240, true, false);
    let abutting_retrig = render_two_notes(240, false, false);
    assert!(peak_abs(&abutting_legato) > 0.01);
    // Legato continues the voice without retriggering attack/filter envelope, producing a
    // measurably distinct waveform at the boundary compared to non-legato retrigger!
    assert_ne!(
        &abutting_legato[6000 * 2..8000 * 2],
        &abutting_retrig[6000 * 2..8000 * 2],
        "abutting legato must continue live voice rather than retriggering"
    );

    // Overlapping phrase: note 1 [0, 240), note 2 [180, 420).
    let overlap_legato = render_two_notes(180, true, false);
    let overlap_retrig = render_two_notes(180, false, false);
    assert_ne!(
        &overlap_legato[4500 * 2..7000 * 2],
        &overlap_retrig[4500 * 2..7000 * 2],
        "overlapping legato must transfer predecessor voice instead of allocating a second voice"
    );

    // Monitor isolation: live monitor key remains active and audible past sequenced phrase end
    // (frame 12,000..16,000, well past note 2's end at frame 12,000).
    let with_monitor = render_two_notes(240, true, true);
    assert!(
        peak_abs(&with_monitor[14_000 * 2..16_000 * 2]) > 0.01,
        "live monitor voice must remain sounding after sequenced legato phrase ends"
    );

    // Overlapping same-key legato: A=[0, 720) key 60, B=[120, 240) key 60 legato.
    // Releasing B at tick 240 (frame 6,000) must release the transferred voice cleanly instead
    // of letting it hang until tick 720 (frame 18,000).
    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::new(vec![
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: note_draft(0, 720, 60, 0.85),
                    },
                    ProjectOperation::AddNote {
                        pattern: PatternTarget::Existing(pattern_id),
                        draft: NoteDraft {
                            start: ClipTick::new(120),
                            duration: Some(TickSpan::new(120)),
                            pitch: MidiNote::new(60).unwrap(),
                            velocity: vel(0.85),
                            legato: true,
                            glide: None,
                            expression: None,
                            ornament: None,
                            note_graph: None,
                        },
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
    let mut pcm = vec![0.0f32; 20_000 * 2];
    for block in pcm.chunks_mut(256 * 2) {
        let p = player.render(block).unwrap();
        assert!(p.event_diagnostics.is_empty(), "{:?}", p.event_diagnostics);
    }
    // Voice sounds strongly during [0, 6000) and decays far below a held sustain note well
    // before tick 720 (frame 18,000), proving B's release at frame 6,000 ended the voice.
    let early_peak = peak_abs(&pcm[1_000 * 2..5_500 * 2]);
    let late_peak = peak_abs(&pcm[15_000 * 2..17_500 * 2]);
    assert!(early_peak > 0.01);
    assert!(
        late_peak < early_peak * 0.25,
        "overlapping same-key legato voice must enter release at B's end (early={early_peak}, late={late_peak})"
    );
    player.interrupt().unwrap();
}

// ============================================================================
// Slice 1: Seamless structural live hot-reload on PatternLoopPlayback
// ============================================================================

#[test]
fn pattern_loop_structural_hot_reload_crossfades_preserves_clock_overlay_telemetry_and_last_valid_plan()
 {
    use std::collections::BTreeMap;
    use synth_engine_v2::observe::Decimation;
    use synth_engine_v2::quantities::TapCount;
    use synth_project_v2::authoring::operations::{InstrumentEdit, InstrumentProperty};

    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(0, 840, 60, 0.85),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );

    let rate = DeviceSampleRate::DVD_QUALITY;
    let base_snap = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();

    // Add a take overlay and arm cross-thread telemetry on the instrument's channel output.
    let overlay_id = OverlayTakeId::try_new(7).unwrap();
    let _ = player
        .set_take_overlay(
            overlay_id,
            vec![OverlayNote {
                start: ClipTick::new(480),
                duration: TickSpan::new(240),
                pitch: MidiNote::new(67).unwrap(),
                velocity: vel(0.75),
            }],
        )
        .unwrap();

    let channel_id = base_snap.document().data().instruments[0].channel.id;
    let channel_target = ObservationTarget::InstrumentChannel {
        channel: channel_id,
    };
    let mut consumer = player
        .enable_telemetry(TapCount::limit(4).unwrap())
        .unwrap();
    let old_plan = player.plan().clone();
    let old_slot = player
        .observation()
        .resolve(&channel_target)
        .expect("instrument channel tap");
    let handle = consumer
        .subscribe(&old_plan, old_slot, Decimation::Raw)
        .unwrap();

    // Render 512 frames and set a calibrated clock offset so we verify full clock continuity.
    let mut warmup = vec![0.0_f32; 512 * 2];
    let p0 = player.render(&mut warmup).unwrap();
    assert!(p0.replacement.is_none());
    assert!(peak_abs(&warmup) > 0.01);
    player
        .clock_mut()
        .record_consumed_frames(FrameCount::new(256))
        .unwrap();
    player
        .clock_mut()
        .set_calibrated_offset(FrameDelta::new(-16))
        .unwrap();

    // Verify last-valid-plan guarantee: a broken snapshot (disconnecting all patch cables)
    // opens as a valid document but fails compilation cleanly without disturbing the running player.
    let broken_snap = {
        let mut candidate = base_snap.document().clone().into_candidate();
        candidate.instruments[0].patch.graph.edges.clear();
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(candidate, base_snap.assets().clone())
            .unwrap();
        owner.snapshot()
    };
    assert!(
        player
            .replace_running(&broken_snap, &BTreeMap::new())
            .is_err(),
        "uncompilable patch must refuse structural hot-reload"
    );
    assert!(!player.is_replacing());
    assert_eq!(player.plan().id(), old_plan.id());

    // Perform a structural edit: transpose instrument up +12 semitones (RequiresRecompile).
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::Instrument(InstrumentEdit::SetProperty {
                    instrument: instrument_id,
                    property: InstrumentProperty::Transpose(
                        Transpose::try_from(Semitones::new(12.0).unwrap()).unwrap(),
                    ),
                })),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let next_snap = service.read().snapshot().clone();
    assert!(matches!(
        classify_pattern_update(&base_snap, &next_snap, pattern_id, instrument_id),
        PatternUpdateClassification::RequiresRecompile { .. }
    ));

    // Pre-compile off-audio and queue replacement.
    let compiled = PreparedPatternLoopProgram::compile(
        &next_snap,
        pattern_id,
        instrument_id,
        rate,
        SongTick::new(0),
        None,
        CutoffControls::Available,
    )
    .unwrap();
    let new_plan_id = compiled.plan().id();
    assert!(matches!(
        player
            .replace_running_compiled(compiled, &BTreeMap::new())
            .unwrap(),
        PatternReplaceCompiledAttempt::Queued
    ));
    assert!(player.is_replacing());

    // A second replacement while one is in flight returns Busy without dropping the candidate.
    let compiled2 = PreparedPatternLoopProgram::compile(
        &next_snap,
        pattern_id,
        instrument_id,
        rate,
        SongTick::new(0),
        None,
        CutoffControls::Available,
    )
    .unwrap();
    assert!(matches!(
        player
            .replace_running_compiled(compiled2, &BTreeMap::new())
            .unwrap(),
        PatternReplaceCompiledAttempt::Busy(_)
    ));
    assert_eq!(
        player
            .replace_running(&next_snap, &BTreeMap::new())
            .unwrap(),
        ReplaceAttempt::Busy
    );

    // Render the 64-sample crossfade split across odd chunk sizes: 17 + 29 + 37 = 83 frames.
    let mut fade_audio = Vec::new();
    let mut installed_count = 0usize;
    for frames in [17usize, 29, 37] {
        let mut block = vec![0.0_f32; frames * 2];
        let progress = player.render(&mut block).unwrap();
        assert!(block.iter().all(|s| s.is_finite()));
        if progress.replacement == Some(ReplacementStatus::Installed) {
            installed_count += 1;
        }
        fade_audio.extend_from_slice(&block);
    }
    assert_eq!(
        installed_count, 1,
        "replacement must install once after 64 fade frames"
    );
    assert!(!player.is_replacing());
    assert_eq!(player.plan().id(), new_plan_id);
    assert_eq!(player.snapshot_revision(), next_snap.revision());
    assert!(
        peak_abs(&fade_audio) > 0.01,
        "crossfade must maintain continuous audible signal with zero dropout"
    );

    // LoopClock timeline & calibrated offset must remain unbroken.
    assert_eq!(player.clock().rendered_frames(), FrameCount::new(512 + 83));
    assert_eq!(player.clock().calibrated_offset(), FrameDelta::new(-16));
    assert!(player.clock().audible_position().unwrap().is_some());

    // Render additional audio and confirm telemetry consumer survived the plan handoff cleanly.
    let mut post = vec![0.0_f32; 512 * 2];
    let p_post = player.render(&mut post).unwrap();
    assert!(p_post.replacement.is_none());
    assert!(peak_abs(&post) > 0.01);

    let mut tap_buf = vec![0.0_f32; 1024 * 2];
    let read = consumer
        .read(handle, &mut tap_buf)
        .expect("telemetry active");
    assert_eq!(read.plan, new_plan_id);
    assert!(
        !read.ended,
        "channel tap subscription must survive plan swap"
    );
    assert!(read.frames.as_u64() > 0);
    assert!(peak_abs(&tap_buf[..read.frames.as_u64() as usize * 2]) > 0.001);

    // Confirm overlay survived across structural hot-reload (clearing it succeeds cleanly).
    player.clear_take_overlay(overlay_id).unwrap();
    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_structural_hot_reload_retargets_pattern_length_and_interrupts_mid_fade() {
    use std::collections::BTreeMap;

    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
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

    let rate = DeviceSampleRate::DVD_QUALITY;
    let snap1 = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap1, pattern_id, instrument_id, rate).unwrap();
    let mut buf = vec![0.0_f32; 512 * 2];
    let _ = player.render(&mut buf).unwrap();
    player
        .clock_mut()
        .record_consumed_frames(FrameCount::new(256))
        .unwrap();

    // Double the pattern length (960 -> 1920 ticks).
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::Musical(
                    MusicalEdit::SetPatternProperties {
                        pattern: PatternTarget::Existing(pattern_id),
                        properties: PatternProperties {
                            name: "Extended".to_owned(),
                            description: String::new(),
                            length: ClipLength::try_from(1920).unwrap(),
                            note_graph: None,
                        },
                    },
                )),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap2 = service.read().snapshot().clone();
    assert_eq!(
        player.replace_running(&snap2, &BTreeMap::new()).unwrap(),
        ReplaceAttempt::Queued
    );
    let mut swap_buf = vec![0.0_f32; 128 * 2];
    let p = player.render(&mut swap_buf).unwrap();
    assert_eq!(p.replacement, Some(ReplacementStatus::Installed));
    assert_eq!(player.clock().window().end(), ClipTick::new(1920));
    assert_eq!(player.clock().rendered_frames(), FrameCount::new(512 + 128));
    assert!(player.clock().audible_position().unwrap().is_some());

    // Queue another replacement and interrupt mid-fade (after 20 of 64 fade frames).
    assert_eq!(
        player.replace_running(&snap2, &BTreeMap::new()).unwrap(),
        ReplaceAttempt::Queued
    );
    let mut partial = vec![0.0_f32; 20 * 2];
    let p_mid = player.render(&mut partial).unwrap();
    assert!(p_mid.replacement.is_none());
    assert!(player.is_replacing());
    player.interrupt().unwrap();
}

// ============================================================================
// Slice 2: Concurrent live input capture, source fences, and loop recording
// ============================================================================

#[test]
fn pattern_loop_live_recording_concurrent_sources_fences_wraps_and_commits_cleanly() {
    use synth_project_v2::authoring::operations::NoteCommitMode;
    use synth_project_v2::authoring::recording::{
        CaptureRowCount, CarryOutPolicy, LoopNoteArmContext, LoopPassSelection, LoopSegmentEnding,
        MappingEvidence, NoteDestination, RecordedNoteCount, RecordedPassCount, RecordedPassId,
        RecordingBytes, RecordingLimits, RecordingQuantization, SourceInterval,
        preview_loop_commit,
    };

    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rate = DeviceSampleRate::DVD_QUALITY; // 48 kHz -> 960 ticks (1 quarter @ 120 BPM) = 24,000 frames/pass (25 frames/tick)
    let base_snap = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    let pass_frames = player.clock().loop_frames().as_u64();
    assert_eq!(pass_frames, 24_000);

    let limits = RecordingLimits {
        rows: CaptureRowCount::new(4),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(256),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let arm = LoopNoteArmContext {
        base: base_snap.clone(),
        pattern: pattern_id,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(4).unwrap(),
    };
    player
        .arm_recording(LoopRecordConfig {
            arm: arm.clone(),
            limits,
            lateness_allowance: FrameCount::new(4096),
            monitor_input: true,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();
    assert!(player.is_recording_armed());

    // Unknown initial held-key/pedal state must be refused explicitly.
    assert!(
        player
            .bind_recording_source(CaptureSourceInitialState::Unknown)
            .is_err()
    );

    // Bind two concurrent input sources (e.g. physical MIDI + QWERTY keyboard).
    let src_midi = player
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    let src_qwerty = player
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    assert_ne!(src_midi, src_qwerty);

    // Advance into pass 1 (frame 6,000 = tick 240).
    let mut pcm = vec![0.0_f32; 256 * 2];
    while player.clock().rendered_frames().as_u64() < 6_000 {
        let _ = player.render(&mut pcm).unwrap();
    }

    // Concurrent out-of-order arrivals within lateness_allowance:
    // Source A arrives first with frame 5,750 (tick 230), Source B arrives second with earlier frame 5,500 (tick 220).
    let out_a = player
        .push_recording_input(
            src_midi,
            SampleTime::new(5_750),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert!(matches!(
        out_a.capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    assert_eq!(out_a.monitor, Some(MonitorDispatchOutcome::Queued));

    let out_b = player
        .push_recording_input(
            src_qwerty,
            SampleTime::new(5_500),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(64).unwrap(),
                velocity: vel(0.75),
            },
        )
        .unwrap();
    assert!(matches!(
        out_b.capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    assert_eq!(out_b.monitor, Some(MonitorDispatchOutcome::Queued));

    // Press sustain pedal on src_midi, then release key 60 at frame 12,000 (tick 480):
    // physical key duration must end at tick 480 regardless of sustain pedal!
    while player.clock().rendered_frames().as_u64() < 12_000 {
        let _ = player.render(&mut pcm).unwrap();
    }
    let _ = player
        .push_recording_input(
            src_midi,
            SampleTime::new(10_000),
            CaptureSourceEvent::SustainPedal { pressed: true },
        )
        .unwrap();
    let _ = player
        .push_recording_input(
            src_midi,
            SampleTime::new(12_000),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(60).unwrap(),
            },
        )
        .unwrap();

    // Unsupported MIDI CC message is refused explicitly while retaining the take intact.
    let unsup = player
        .push_recording_input(
            src_midi,
            SampleTime::new(12_010),
            CaptureSourceEvent::UnsupportedMidi {
                status: 0xB0,
                data1: 1,
                data2: 64,
            },
        )
        .unwrap();
    assert!(matches!(
        unsup.capture,
        CaptureEventDisposition::RefusedUnsupportedData { .. }
    ));

    // Hold key 64 on src_qwerty ACROSS the pass 1 -> pass 2 wrap (frame 24,000), and
    // release it at the EXACT pass 2 -> pass 3 wrap (frame 48,000)!
    while player.clock().rendered_frames().as_u64() < 48_000 {
        let _ = player.render(&mut pcm).unwrap();
    }
    let rel_at_wrap = player
        .push_recording_input(
            src_qwerty,
            SampleTime::new(48_000),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(64).unwrap(),
            },
        )
        .unwrap();
    assert!(matches!(
        rel_at_wrap.capture,
        CaptureEventDisposition::Recorded { .. }
    ));

    // Fence src_qwerty at frame 48,064: any later event on src_qwerty must be refused!
    assert!(
        !player
            .fence_recording_source(src_qwerty, SampleTime::new(48_064))
            .unwrap()
    );
    let fenced_attempt = player
        .push_recording_input(
            src_qwerty,
            SampleTime::new(48_100),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(67).unwrap(),
                velocity: vel(0.9),
            },
        )
        .unwrap();
    assert_eq!(
        fenced_attempt.capture,
        CaptureEventDisposition::RefusedSourceFenced
    );
    assert!(fenced_attempt.monitor.is_none());

    // Start a note on src_midi at EXACT pass 3 wrap boundary (frame 48,000) and leave it held
    // until disarm -> must belong to pass 3 (attack=true, start=0) and close synthetically!
    let at_wrap = player
        .push_recording_input(
            src_midi,
            SampleTime::new(48_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(67).unwrap(),
                velocity: vel(0.9),
            },
        )
        .unwrap();
    assert!(matches!(
        at_wrap.capture,
        CaptureEventDisposition::Recorded {
            pass,
            occurrence: Some(_),
        } if pass == RecordedPassId::try_new(3).unwrap()
    ));

    // Advance slightly into pass 3 and check live preview shows held note + completed segments.
    while player.clock().rendered_frames().as_u64() < 54_000 {
        let _ = player.render(&mut pcm).unwrap();
    }
    let preview = player
        .live_recording_preview()
        .unwrap()
        .expect("live preview while armed");
    assert_eq!(preview.passes.len(), 3);
    assert_eq!(preview.held_notes.len(), 1);
    assert_eq!(preview.held_notes[0].pitch, MidiNote::new(67).unwrap());
    assert_eq!(preview.unsupported_events_refused, 1);

    // Disarm: must seal cleanly with playback STILL running continuously!
    let sealed = player.disarm_recording().unwrap();
    assert!(!player.is_recording_armed());
    assert!(player.is_playing(), "disarm must leave playback running");
    assert_eq!(sealed.sealed_by(), LoopRecordSealReason::Disarmed);
    assert_eq!(sealed.passes().len(), 3);

    // Project into canonical OwnedLoopNoteProjection and verify every segment invariant:
    let projection = sealed.project(limits).unwrap();
    let pass1 = RecordedPassId::try_new(1).unwrap();
    let pass2 = RecordedPassId::try_new(2).unwrap();
    let pass3 = RecordedPassId::try_new(3).unwrap();

    // Key 60 (src_midi): pass 1, ticks [230, 480), KeyRelease (sustain pedal did not extend it).
    let seg_60 = projection
        .segments
        .iter()
        .find(|s| s.pitch == MidiNote::new(60).unwrap())
        .expect("key 60 segment");
    assert_eq!(seg_60.pass, pass1);
    assert_eq!(seg_60.start, SongTick::new(230));
    assert_eq!(seg_60.end, SongTick::new(480));
    assert_eq!(seg_60.ending, LoopSegmentEnding::KeyRelease);

    // Key 64 (src_qwerty): carried from pass 1 [220, 960) LoopContinuation into pass 2 [0, 960)
    // KeyRelease (released at exact pass 2->3 wrap, so NO carry-in in pass 3!).
    let segs_64: Vec<_> = projection
        .segments
        .iter()
        .filter(|s| s.pitch == MidiNote::new(64).unwrap())
        .collect();
    assert_eq!(segs_64.len(), 2);
    assert_eq!(segs_64[0].pass, pass1);
    assert!(segs_64[0].attack && segs_64[0].continues);
    assert_eq!(segs_64[0].ending, LoopSegmentEnding::LoopContinuation);
    assert_eq!(segs_64[1].pass, pass2);
    assert!(!segs_64[1].attack && !segs_64[1].continues);
    assert_eq!(segs_64[1].start, SongTick::new(0));
    assert_eq!(segs_64[1].end, SongTick::new(960));
    assert_eq!(segs_64[1].ending, LoopSegmentEnding::KeyRelease);
    assert_eq!(segs_64[0].occurrence, segs_64[1].occurrence);

    // Key 67 (src_midi): attack at exact pass 3 wrap, held at disarm -> SyntheticClosure with pedal_held = Some(true).
    let seg_67 = projection
        .segments
        .iter()
        .find(|s| s.pitch == MidiNote::new(67).unwrap())
        .expect("key 67 segment");
    assert_eq!(seg_67.pass, pass3);
    assert!(seg_67.attack && !seg_67.continues);
    assert_eq!(seg_67.start, SongTick::new(0));
    assert_eq!(
        seg_67.ending,
        LoopSegmentEnding::SyntheticClosure {
            key_held: true,
            pedal_held: Some(true),
        }
    );

    // Feed directly into preview_loop_commit AND PatternLoopPlayback::preview_overdub!
    let draft = arm.draft(
        LoopPassSelection::try_new(vec![pass1, pass2, pass3]).unwrap(),
        CarryOutPolicy::Refuse,
    );
    let commit_preview = preview_loop_commit(&draft, &projection, limits).unwrap();
    assert_eq!(commit_preview.inserted_notes.len(), 3);

    let overlay_id = OverlayTakeId::try_new(42).unwrap();
    let (overdub_preview, _) = player
        .preview_overdub(overlay_id, &draft, &projection, limits)
        .unwrap();
    assert_eq!(overdub_preview.inserted_notes.len(), 3);

    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_live_recording_count_in_monitor_isolation_and_stop_panic_retention() {
    use synth_project_v2::authoring::operations::NoteCommitMode;
    use synth_project_v2::authoring::recording::{
        CaptureRowCount, LoopNoteArmContext, LoopSegmentEnding, MappingEvidence, NoteDestination,
        RecordedNoteCount, RecordedPassCount, RecordingBytes, RecordingLimits,
        RecordingQuantization, SourceInterval,
    };

    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rate = DeviceSampleRate::DVD_QUALITY;
    let base_snap = service.read().snapshot().clone();

    // Restrict instrument key range to C4..C5 so an out-of-range key triggers monitor refusal
    // while proving raw capture still succeeds (capture-before-monitoring isolation).
    let restricted_snap = {
        let mut candidate = base_snap.document().clone().into_candidate();
        candidate.instruments[0].performance.key_range = synth_project_v2::sampling::KeyRange::new(
            MidiNote::new(60).unwrap(),
            MidiNote::new(72).unwrap(),
        )
        .unwrap();
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(candidate, base_snap.assets().clone())
            .unwrap();
        owner.snapshot()
    };

    let mut player =
        PatternLoopPlayback::prepare_pattern(&restricted_snap, pattern_id, instrument_id, rate)
            .unwrap();
    let limits = RecordingLimits {
        rows: CaptureRowCount::new(4),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(64),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let arm = LoopNoteArmContext {
        base: restricted_snap.clone(),
        pattern: pattern_id,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(2).unwrap(),
    };

    // Arm with a 1024-frame count-in.
    player
        .arm_recording(LoopRecordConfig {
            arm,
            limits,
            lateness_allowance: FrameCount::new(4096),
            monitor_input: true,
            count_in_frames: FrameCount::new(1024),
        })
        .unwrap();
    let src = player
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();

    // Input during count-in is ignored for capture but still monitored!
    let mut pcm = vec![0.0_f32; 512 * 2];
    let _ = player.render(&mut pcm).unwrap();
    let count_in_ev = player
        .push_recording_input(
            src,
            SampleTime::new(256),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert_eq!(count_in_ev.capture, CaptureEventDisposition::CountInIgnored);
    assert_eq!(count_in_ev.monitor, Some(MonitorDispatchOutcome::Queued));
    let _ = player
        .push_recording_input(
            src,
            SampleTime::new(512),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(60).unwrap(),
            },
        )
        .unwrap();

    // Advance past count-in into pass 1.
    let _ = player.render(&mut pcm).unwrap();
    let _ = player.render(&mut pcm).unwrap();

    // Out-of-range key (MIDI 48 < 60): monitoring refuses, raw capture STILL succeeds!
    let isolated = player
        .push_recording_input(
            src,
            SampleTime::new(1_200),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(48).unwrap(),
                velocity: vel(0.85),
            },
        )
        .unwrap();
    assert!(matches!(
        isolated.capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    assert!(matches!(
        isolated.monitor,
        Some(MonitorDispatchOutcome::Refused(
            MonitorRefusalReason::KeyOutsideInstrumentRange(_)
        ))
    ));

    // Trigger Panic while key 48 is still held -> releases all voices and seals/retains the take!
    let _ = player.render(&mut pcm).unwrap();
    player.panic().unwrap();
    assert!(!player.is_recording_armed());
    assert_eq!(player.active_sequenced_notes(), 0);
    assert_eq!(player.active_monitored_notes(), 0);

    let sealed = player
        .take_sealed_recording()
        .expect("panic must retain sealed take");
    assert_eq!(sealed.sealed_by(), LoopRecordSealReason::Panic);
    assert_eq!(sealed.segments().len(), 1);
    assert_eq!(sealed.segments()[0].pitch, MidiNote::new(48).unwrap());
    assert_eq!(
        sealed.segments()[0].ending,
        LoopSegmentEnding::SyntheticClosure {
            key_held: true,
            pedal_held: Some(false),
        }
    );
    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_transport_guards_and_release_during_queued_and_fading_replacement() {
    use std::collections::BTreeMap;
    use synth_project_v2::authoring::operations::NoteCommitMode;
    use synth_project_v2::authoring::recording::{
        CaptureRowCount, LoopNoteArmContext, MappingEvidence, NoteDestination, RecordedNoteCount,
        RecordedPassCount, RecordingBytes, RecordingLimits, RecordingQuantization, SourceInterval,
    };

    let (mut service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern_id),
                    draft: note_draft(0, 840, 60, 0.85),
                }),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );

    let rate = DeviceSampleRate::DVD_QUALITY;
    let snap1 = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&snap1, pattern_id, instrument_id, rate).unwrap();
    let mut buf = vec![0.0_f32; 512 * 2];
    let _ = player.render(&mut buf).unwrap();

    // Queue a pattern-length-changing replacement (960 -> 1920 ticks).
    let rev = service.read().snapshot().revision().expected();
    assert_eq!(
        service
            .execute(
                rev,
                AtomicEdit::single(ProjectOperation::Musical(
                    MusicalEdit::SetPatternProperties {
                        pattern: PatternTarget::Existing(pattern_id),
                        properties: PatternProperties {
                            name: "Longer".to_owned(),
                            description: String::new(),
                            length: ClipLength::try_from(1920).unwrap(),
                            note_graph: None,
                        },
                    },
                )),
            )
            .unwrap()
            .operation()
            .effect(),
        OperationEffect::Complete
    );
    let snap2 = service.read().snapshot().clone();
    assert_eq!(
        player.replace_running(&snap2, &BTreeMap::new()).unwrap(),
        ReplaceAttempt::Queued
    );

    // B2 & B4: seek and arm_recording are refused while replacement is queued.
    assert!(player.seek(ClipTick::new(120)).is_err());
    let dummy_arm = LoopNoteArmContext {
        base: snap1.clone(),
        pattern: pattern_id,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(2).unwrap(),
    };
    let dummy_limits = RecordingLimits {
        rows: CaptureRowCount::new(2),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(16),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    assert!(
        player
            .arm_recording(LoopRecordConfig {
                arm: dummy_arm,
                limits: dummy_limits,
                lateness_allowance: FrameCount::new(4096),
                monitor_input: true,
                count_in_frames: FrameCount::ZERO,
            })
            .is_err()
    );

    // B2: Intervening consumption, calibrated offset, and stop_playback BEFORE render must
    // survive lazy retargeting at fade start (never overwritten by stale queue-time clock).
    player.record_consumed_frames(FrameCount::new(256)).unwrap();
    player
        .clock_mut()
        .set_calibrated_offset(FrameDelta::new(-12))
        .unwrap();
    player.stop_playback().unwrap();
    assert!(!player.is_playing());

    let mut swap_buf = vec![0.0_f32; 128 * 2];
    let p = player.render(&mut swap_buf).unwrap();
    assert_eq!(p.replacement, Some(ReplacementStatus::Installed));
    assert!(!player.is_playing());
    assert_eq!(player.clock().consumed_frames(), FrameCount::new(256));
    assert_eq!(player.clock().calibrated_offset(), FrameDelta::new(-12));
    assert_eq!(player.clock().window().end(), ClipTick::new(1920));

    // B2: Resume, start a second replacement, trigger panic MID-FADE with active sequenced &
    // monitored voices on pending.stream -> zero stuck notes after fade finishes!
    player.resume_playback().unwrap();
    assert_eq!(
        player.replace_running(&snap2, &BTreeMap::new()).unwrap(),
        ReplaceAttempt::Queued
    );
    let mut partial = vec![0.0_f32; 20 * 2];
    let p_mid = player.render(&mut partial).unwrap();
    assert!(p_mid.replacement.is_none());
    assert_eq!(
        player.monitor_note_on(MidiNote::new(64).unwrap(), vel(0.8)),
        MonitorDispatchOutcome::Queued
    );
    player.panic().unwrap();
    assert!(!player.is_playing());

    let mut finish_buf = vec![0.0_f32; 64 * 2];
    let p_done = player.render(&mut finish_buf).unwrap();
    assert_eq!(p_done.replacement, Some(ReplacementStatus::Installed));
    assert_eq!(player.active_sequenced_notes(), 0);
    assert_eq!(player.active_monitored_notes(), 0);
    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_live_recording_fence_releases_monitor_honors_fence_tick_and_allows_earlier_release()
{
    use synth_project_v2::authoring::operations::NoteCommitMode;
    use synth_project_v2::authoring::recording::{
        CaptureRowCount, LoopNoteArmContext, LoopSegmentEnding, MappingEvidence, NoteDestination,
        RecordedNoteCount, RecordedPassCount, RecordingBytes, RecordingLimits,
        RecordingQuantization, SourceInterval,
    };

    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rate = DeviceSampleRate::DVD_QUALITY; // 24,000 frames/pass, 25 frames/tick
    let base_snap = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();

    let limits = RecordingLimits {
        rows: CaptureRowCount::new(4),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(64),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let arm = LoopNoteArmContext {
        base: base_snap.clone(),
        pattern: pattern_id,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(2).unwrap(),
    };
    player
        .arm_recording(LoopRecordConfig {
            arm,
            limits,
            lateness_allowance: FrameCount::new(16_000),
            monitor_input: true,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();

    // B4: seek is refused while armed.
    assert!(player.seek(ClipTick::new(120)).is_err());

    let src_a = player
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    let _src_b = player
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();

    let mut pcm = vec![0.0_f32; 256 * 2];
    while player.clock().rendered_frames().as_u64() < 14_000 {
        let _ = player.render(&mut pcm).unwrap();
    }

    // Press key 60 at tick 100 (frame 2,500) and key 64 at tick 200 (frame 5,000).
    let _ = player
        .push_recording_input(
            src_a,
            SampleTime::new(2_500),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    let _ = player
        .push_recording_input(
            src_a,
            SampleTime::new(5_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(64).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert_eq!(player.active_monitored_notes(), 2);

    // B7: fence earlier than an already-captured event must be refused!
    assert!(
        player
            .fence_recording_source(src_a, SampleTime::new(4_000))
            .is_err()
    );

    // Fence src_a at tick 480 (frame 12,000):
    // B3: monitored voices for src_a must be released immediately (zero stranded voices!).
    assert!(
        !player
            .fence_recording_source(src_a, SampleTime::new(12_000))
            .unwrap()
    );
    assert_eq!(
        player.active_monitored_notes(),
        0,
        "B3: fencing a source must release its monitored voices immediately"
    );

    // B7: live_preview must NOT show fenced key 64 as still held, and must close it at tick 480.
    let preview = player.live_recording_preview().unwrap().unwrap();
    assert!(
        preview.held_notes.is_empty(),
        "B7: fenced source notes must not remain in live_preview held_notes"
    );

    // B7: a legitimately earlier delayed NoteOff (`at < fence`, tick 300 = frame 7,500) for
    // key 60 must still be accepted and project as KeyRelease at tick 300!
    let delayed_off = player
        .push_recording_input(
            src_a,
            SampleTime::new(7_500),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(60).unwrap(),
            },
        )
        .unwrap();
    assert!(matches!(
        delayed_off.capture,
        CaptureEventDisposition::Recorded { .. }
    ));

    // Advance further to frame 18,000 (tick 720) and disarm; key 64 must STILL close at fence
    // tick 480 (NOT seal tick 720!).
    while player.clock().rendered_frames().as_u64() < 18_000 {
        let _ = player.render(&mut pcm).unwrap();
    }
    let sealed = player.disarm_recording().unwrap();
    let seg_60 = sealed
        .segments()
        .iter()
        .find(|s| s.pitch == MidiNote::new(60).unwrap())
        .unwrap();
    assert_eq!(seg_60.start, SongTick::new(100));
    assert_eq!(seg_60.end, SongTick::new(300));
    assert_eq!(seg_60.ending, LoopSegmentEnding::KeyRelease);

    let seg_64 = sealed
        .segments()
        .iter()
        .find(|s| s.pitch == MidiNote::new(64).unwrap())
        .unwrap();
    assert_eq!(seg_64.start, SongTick::new(200));
    assert_eq!(
        seg_64.end,
        SongTick::new(480),
        "B7: fenced note in final pass must close at fence tick 480, not seal tick"
    );
    assert_eq!(
        seg_64.ending,
        LoopSegmentEnding::SyntheticClosure {
            key_held: true,
            pedal_held: Some(false),
        }
    );
    player.interrupt().unwrap();
}

#[test]
fn pattern_loop_live_recording_audible_tail_and_reserved_release_capacity() {
    use synth_project_v2::authoring::operations::NoteCommitMode;
    use synth_project_v2::authoring::recording::{
        CaptureRowCount, LoopNoteArmContext, LoopSegmentEnding, MappingEvidence, NoteDestination,
        RecordedNoteCount, RecordedPassCount, RecordingBytes, RecordingLimits,
        RecordingQuantization, SourceInterval,
    };

    // Part A (B5): Audible-frontier auto-seal allows inputs in the final queue-delay tail!
    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rate = DeviceSampleRate::DVD_QUALITY; // 24,000 frames/pass
    let base_snap = service.read().snapshot().clone();
    let mut player =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();

    let limits = RecordingLimits {
        rows: CaptureRowCount::new(4),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(16),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let arm = LoopNoteArmContext {
        base: base_snap.clone(),
        pattern: pattern_id,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(1).unwrap(),
    };
    player
        .arm_recording(LoopRecordConfig {
            arm: arm.clone(),
            limits,
            lateness_allowance: FrameCount::new(8_192),
            monitor_input: true,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();
    let src = player
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();

    // Device consumption trails producer by 4,000 frames; producer renders PAST pass 1 end
    // (25,600 > 24,000), while audible frontier is still at 20,000!
    let mut pcm = vec![0.0_f32; 256 * 2];
    while player.clock().rendered_frames().as_u64() < 20_000 {
        let _ = player.render(&mut pcm).unwrap();
    }
    player
        .record_consumed_frames(FrameCount::new(20_000))
        .unwrap();
    while player.clock().rendered_frames().as_u64() < 25_600 {
        let _ = player.render(&mut pcm).unwrap();
    }
    assert!(
        player.is_recording_armed(),
        "B5: take must NOT prematurely auto-seal while audible frontier is still inside pass 1"
    );

    // Audible-stamped NoteOn at frame 20,000 and exact-final-wrap NoteOff at frame 24,000!
    let on = player
        .push_recording_input(
            src,
            SampleTime::new(20_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert!(matches!(
        on.capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    let off = player
        .push_recording_input(
            src,
            SampleTime::new(24_000),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(60).unwrap(),
            },
        )
        .unwrap();
    assert!(matches!(
        off.capture,
        CaptureEventDisposition::Recorded { .. }
    ));

    // Once device consumption crosses pass 1 end, auto-seal fires cleanly!
    player
        .record_consumed_frames(FrameCount::new(24_064))
        .unwrap();
    assert!(!player.is_recording_armed());
    let sealed = player.take_sealed_recording().unwrap();
    assert_eq!(sealed.sealed_by(), LoopRecordSealReason::MaxPassesReached);
    assert_eq!(sealed.segments().len(), 1);
    assert_eq!(sealed.segments()[0].end, SongTick::new(960));
    assert_eq!(sealed.segments()[0].ending, LoopSegmentEnding::KeyRelease);

    // Part B (B6): Capacity exhaustion reserves NoteOff slots so already-captured notes close cleanly!
    let tiny_limits = RecordingLimits {
        rows: CaptureRowCount::new(2),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(2),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let mut player2 =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    player2
        .arm_recording(LoopRecordConfig {
            arm,
            limits: tiny_limits,
            lateness_allowance: FrameCount::new(8_192),
            monitor_input: false,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();
    let src2 = player2
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    while player2.clock().rendered_frames().as_u64() < 6_000 {
        let _ = player2.render(&mut pcm).unwrap();
    }
    // Admit 2 NoteOns (filling projection_notes = 2 and reserving 2 release slots).
    for (frame, pitch) in [(1_000, 60), (2_000, 64)] {
        let out = player2
            .push_recording_input(
                src2,
                SampleTime::new(frame),
                CaptureSourceEvent::NoteOn {
                    key: MidiNote::new(pitch).unwrap(),
                    velocity: vel(0.8),
                },
            )
            .unwrap();
        assert!(matches!(
            out.capture,
            CaptureEventDisposition::Recorded { .. }
        ));
    }
    // 3rd NoteOn must hit RefusedCapacityExhausted.
    let overflow = player2
        .push_recording_input(
            src2,
            SampleTime::new(3_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(67).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert_eq!(
        overflow.capture,
        CaptureEventDisposition::RefusedCapacityExhausted
    );
    // B6: Releases for the 2 already-captured notes MUST still succeed as KeyRelease!
    for (frame, pitch) in [(4_000, 60), (5_000, 64)] {
        let off = player2
            .push_recording_input(
                src2,
                SampleTime::new(frame),
                CaptureSourceEvent::NoteOff {
                    key: MidiNote::new(pitch).unwrap(),
                },
            )
            .unwrap();
        assert!(
            matches!(off.capture, CaptureEventDisposition::Recorded { .. }),
            "B6: reserved NoteOff slot must never be dropped on capacity exhaustion"
        );
    }
    let sealed2 = player2.disarm_recording().unwrap();
    assert!(sealed2.capacity_exhausted());
    let proj2 = sealed2.project(tiny_limits).unwrap();
    assert_eq!(proj2.segments.len(), 2);
    assert!(
        proj2
            .segments
            .iter()
            .all(|s| s.ending == LoopSegmentEnding::KeyRelease),
        "B6: earlier captured notes must project as exact KeyRelease, not SyntheticClosure"
    );

    player.interrupt().unwrap();
    player2.interrupt().unwrap();
}

#[test]
fn pattern_loop_live_recording_reread_regressions_audible_seal_multipass_budget_exact_wrap_fence_and_delayed_fenced_onset()
 {
    use synth_project_v2::authoring::operations::NoteCommitMode;
    use synth_project_v2::authoring::recording::{
        CaptureRowCount, LoopNoteArmContext, LoopSegmentEnding, MappingEvidence, NoteDestination,
        RecordedNoteCount, RecordedPassCount, RecordedPassId, RecordingBytes, RecordingLimits,
        RecordingQuantization, SourceInterval,
    };

    let (service, pattern_id, instrument_id) = open_subtractive_service(120.0, 960);
    let rate = DeviceSampleRate::DVD_QUALITY; // 24,000 frames/pass, 25 frames/tick
    let base_snap = service.read().snapshot().clone();
    let mut pcm = vec![0.0_f32; 256 * 2];

    let make_limits = |notes: usize| RecordingLimits {
        rows: CaptureRowCount::new(4),
        total_bytes: RecordingBytes::new(16_000_000),
        projection_notes: RecordedNoteCount::new(notes),
        projection_bytes: RecordingBytes::new(1 << 20),
        receipt_bytes: RecordingBytes::new(65_536),
        pinned_bytes: RecordingBytes::new(1 << 24),
        preparation_bytes: RecordingBytes::new(4_000_000),
    };
    let make_arm = |passes: usize| LoopNoteArmContext {
        base: base_snap.clone(),
        pattern: pattern_id,
        source: SourceInterval::new(SongTick::new(0), SongTick::new(960)).unwrap(),
        destination: NoteDestination {
            origin: ClipTick::new(0),
            evidence: MappingEvidence::ExplicitPatternOrigin,
        },
        mode: NoteCommitMode::Overdub,
        quantization: RecordingQuantization::Off,
        max_passes: RecordedPassCount::try_new(passes).unwrap(),
    };

    // 1. B5: Held note at tick 800 when producer is in pass 2 (25,600) and consumed crosses pass 1
    //    (24,064) must seal at source.end() = 960, NOT truncated [800, 801)!
    let mut p_b5 =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    p_b5.arm_recording(LoopRecordConfig {
        arm: make_arm(1),
        limits: make_limits(16),
        lateness_allowance: FrameCount::new(8_192),
        monitor_input: true,
        count_in_frames: FrameCount::ZERO,
    })
    .unwrap();
    let src_b5 = p_b5
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    while p_b5.clock().rendered_frames().as_u64() < 20_000 {
        let _ = p_b5.render(&mut pcm).unwrap();
    }
    p_b5.record_consumed_frames(FrameCount::new(20_000))
        .unwrap();
    while p_b5.clock().rendered_frames().as_u64() < 25_600 {
        let _ = p_b5.render(&mut pcm).unwrap();
    }
    let _ = p_b5
        .push_recording_input(
            src_b5,
            SampleTime::new(20_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    p_b5.record_consumed_frames(FrameCount::new(24_064))
        .unwrap();
    let sealed_b5 = p_b5.take_sealed_recording().unwrap();
    assert_eq!(sealed_b5.segments().len(), 1);
    assert_eq!(sealed_b5.segments()[0].start, SongTick::new(800));
    assert_eq!(
        sealed_b5.segments()[0].end,
        SongTick::new(960),
        "B5: held note on MaxPassesReached must close at source.end()=960, not producer tick"
    );
    p_b5.interrupt().unwrap();

    // 2. B6: Multi-pass segment reservation prevents sealed take from exceeding projection_notes,
    //    and releasing a note reclaims unused future-pass reservations immediately.
    let mut p_b6 =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    let b6_limits = make_limits(4);
    p_b6.arm_recording(LoopRecordConfig {
        arm: make_arm(4),
        limits: b6_limits,
        lateness_allowance: FrameCount::new(8_192),
        monitor_input: false,
        count_in_frames: FrameCount::ZERO,
    })
    .unwrap();
    let src_b6 = p_b6
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    while p_b6.clock().rendered_frames().as_u64() < 4_000 {
        let _ = p_b6.render(&mut pcm).unwrap();
    }
    // 1st note in pass 1 reserves 4 segments (passes 1..=4).
    assert!(matches!(
        p_b6.push_recording_input(
            src_b6,
            SampleTime::new(1_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap()
        .capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    // 2nd simultaneous note in pass 1 would require 8 > 4 segments -> RefusedCapacityExhausted!
    assert_eq!(
        p_b6.push_recording_input(
            src_b6,
            SampleTime::new(1_500),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(64).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap()
        .capture,
        CaptureEventDisposition::RefusedCapacityExhausted
    );
    // Releasing note 1 in pass 1 reclaims 3 unused pass reservations!
    assert!(matches!(
        p_b6.push_recording_input(
            src_b6,
            SampleTime::new(2_000),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(60).unwrap(),
            },
        )
        .unwrap()
        .capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    // In pass 2 (3 remaining passes <= 3 remaining budget), a new held note now succeeds AND
    // projects within b6_limits even if held to the end of pass 4!
    while p_b6.clock().rendered_frames().as_u64() < 26_000 {
        let _ = p_b6.render(&mut pcm).unwrap();
    }
    assert!(matches!(
        p_b6.push_recording_input(
            src_b6,
            SampleTime::new(25_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(64).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap()
        .capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    while p_b6.is_recording_armed() {
        let _ = p_b6.render(&mut pcm).unwrap();
    }
    let sealed_b6 = p_b6.take_sealed_recording().unwrap();
    let proj_b6 = sealed_b6.project(b6_limits).unwrap();
    assert_eq!(proj_b6.segments.len(), 4);
    p_b6.interrupt().unwrap();

    // 3. B7 & B3: Exact-wrap fence (frame 24,000), rounded legato ordering (NoteOn @ 23,990
    //    before NoteOff @ 23,995), and delayed historical NoteOn (`at < fence`) on fenced source.
    let mut p_b7 =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    p_b7.arm_recording(LoopRecordConfig {
        arm: make_arm(3),
        limits: make_limits(32),
        lateness_allowance: FrameCount::new(16_000),
        monitor_input: true,
        count_in_frames: FrameCount::ZERO,
    })
    .unwrap();
    let src_fence = p_b7
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    let src_legato = p_b7
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();

    while p_b7.clock().rendered_frames().as_u64() < 26_000 {
        let _ = p_b7.render(&mut pcm).unwrap();
    }

    // Held note on src_fence started in pass 1, fenced at EXACT pass 1->2 wrap (frame 24,000).
    let _ = p_b7
        .push_recording_input(
            src_fence,
            SampleTime::new(12_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(60).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert!(
        !p_b7
            .fence_recording_source(src_fence, SampleTime::new(24_000))
            .unwrap()
    );
    assert_eq!(p_b7.active_monitored_notes(), 0);

    // B3: Delayed historical NoteOn (`at = 15,000 < fence = 24,000`) on already-fenced src_fence
    //     is captured cleanly WITHOUT opening a new stranded monitor voice!
    let hist = p_b7
        .push_recording_input(
            src_fence,
            SampleTime::new(15_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(62).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert!(matches!(
        hist.capture,
        CaptureEventDisposition::Recorded { .. }
    ));
    assert!(hist.monitor.is_none());
    assert_eq!(p_b7.active_monitored_notes(), 0);

    // B7: Rounded NoteOn in pass 2 (frame 23,990 -> rounds to pass 2 tick 0) with smaller `at`
    //     than rounded NoteOff for pass-1 note (frame 23,995 -> rounds to pass 2 tick 0).
    let _ = p_b7
        .push_recording_input(
            src_legato,
            SampleTime::new(12_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(64).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    let _ = p_b7
        .push_recording_input(
            src_legato,
            SampleTime::new(23_990),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(67).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    let _ = p_b7
        .push_recording_input(
            src_legato,
            SampleTime::new(23_995),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(64).unwrap(),
            },
        )
        .unwrap();
    let _ = p_b7
        .push_recording_input(
            src_legato,
            SampleTime::new(25_000),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(67).unwrap(),
            },
        )
        .unwrap();

    let sealed_b7 = p_b7.disarm_recording().unwrap();
    let pass1 = RecordedPassId::try_new(1).unwrap();
    let pass2 = RecordedPassId::try_new(2).unwrap();

    // Key 60 (fenced at exact wrap 24,000): ONLY 1 segment in pass 1 [480, 960), ZERO carry-in in pass 2!
    let segs_60: Vec<_> = sealed_b7
        .segments()
        .iter()
        .filter(|s| s.pitch == MidiNote::new(60).unwrap())
        .collect();
    assert_eq!(
        segs_60.len(),
        1,
        "B7: exact-wrap fence must not fabricate pass-2 carry-in"
    );
    assert_eq!(segs_60[0].pass, pass1);
    assert_eq!(segs_60[0].end, SongTick::new(960));

    // Key 64 (rounded NoteOff @ 23,995 after rounded NoteOn @ 23,990): ONLY 1 segment in pass 1!
    let segs_64: Vec<_> = sealed_b7
        .segments()
        .iter()
        .filter(|s| s.pitch == MidiNote::new(64).unwrap())
        .collect();
    assert_eq!(
        segs_64.len(),
        1,
        "B7: rounded NoteOff behind earlier rounded NoteOn must still close pass 1 cleanly"
    );
    assert_eq!(segs_64[0].pass, pass1);
    assert_eq!(segs_64[0].end, SongTick::new(960));
    assert_eq!(segs_64[0].ending, LoopSegmentEnding::KeyRelease);

    // Key 67 (rounded NoteOn @ 23,990): starts in pass 2 at tick 0.
    let seg_67 = sealed_b7
        .segments()
        .iter()
        .find(|s| s.pitch == MidiNote::new(67).unwrap())
        .unwrap();
    assert_eq!(seg_67.pass, pass2);
    assert_eq!(seg_67.start, SongTick::new(0));
    assert_eq!(seg_67.ending, LoopSegmentEnding::KeyRelease);

    // 4. B7-a / B7-b / B5-residual:
    //    - Same-wrap-frame NoteOn + NoteOff pair (both at exact frame 24,000) closes cleanly in
    //      pass 2 as a 1-tick KeyRelease (never orphaned as a multi-pass held note).
    //    - Half-tick-rounded NoteOn (23,995 -> pass 2 tick 0) disarmed while frontier is still in
    //      pass 1 (frame 23,996) closes at 1 tick [0, 1), NOT a full pass [0, 960).
    let mut p_wrap =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    p_wrap
        .arm_recording(LoopRecordConfig {
            arm: make_arm(3),
            limits: make_limits(16),
            lateness_allowance: FrameCount::new(8_192),
            monitor_input: false,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();
    let src_wrap = p_wrap
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    while p_wrap.clock().rendered_frames().as_u64() < 24_064 {
        let _ = p_wrap.render(&mut pcm).unwrap();
    }
    let _ = p_wrap
        .push_recording_input(
            src_wrap,
            SampleTime::new(24_000),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(72).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    let _ = p_wrap
        .push_recording_input(
            src_wrap,
            SampleTime::new(24_000),
            CaptureSourceEvent::NoteOff {
                key: MidiNote::new(72).unwrap(),
            },
        )
        .unwrap();
    let sealed_wrap = p_wrap.disarm_recording().unwrap();
    let segs_72: Vec<_> = sealed_wrap
        .segments()
        .iter()
        .filter(|s| s.pitch == MidiNote::new(72).unwrap())
        .collect();
    assert_eq!(segs_72.len(), 1);
    assert_eq!(segs_72[0].pass, pass2);
    assert_eq!(segs_72[0].start, SongTick::new(0));
    assert_eq!(segs_72[0].end, SongTick::new(1));
    assert_eq!(segs_72[0].ending, LoopSegmentEnding::KeyRelease);

    // B5 residual: half-tick-rounded NoteOn at frame 23,995 (rounds to pass 2 tick 0) disarmed
    // while frontier is still in pass 1 (frame 23,996) must close at [0, 1), NOT [0, 960).
    let mut p_round_disarm =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    p_round_disarm
        .arm_recording(LoopRecordConfig {
            arm: make_arm(3),
            limits: make_limits(16),
            lateness_allowance: FrameCount::new(8_192),
            monitor_input: false,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();
    let src_rd = p_round_disarm
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    while p_round_disarm.clock().rendered_frames().as_u64() < 23_996 {
        let step = (23_996 - p_round_disarm.clock().rendered_frames().as_u64()).min(256) as usize;
        let mut small = vec![0.0_f32; step * 2];
        let _ = p_round_disarm.render(&mut small).unwrap();
    }
    let _ = p_round_disarm
        .push_recording_input(
            src_rd,
            SampleTime::new(23_995),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(74).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    let sealed_rd = p_round_disarm.disarm_recording().unwrap();
    assert_eq!(sealed_rd.segments().len(), 1);
    assert_eq!(sealed_rd.segments()[0].pass, pass2);
    assert_eq!(sealed_rd.segments()[0].start, SongTick::new(0));
    assert_eq!(
        sealed_rd.segments()[0].end,
        SongTick::new(1),
        "B5: disarm while frontier is in pass 1 must close rounded pass-2 note at [0, 1)"
    );

    // B7-b: half-tick-rounded NoteOn at frame 23,995 fenced at exact wrap 24,000 must close at
    // [0, 1) (not a full-pass phantom [0, 960)).
    let mut p_round_fence =
        PatternLoopPlayback::prepare_pattern(&base_snap, pattern_id, instrument_id, rate).unwrap();
    p_round_fence
        .arm_recording(LoopRecordConfig {
            arm: make_arm(3),
            limits: make_limits(16),
            lateness_allowance: FrameCount::new(8_192),
            monitor_input: false,
            count_in_frames: FrameCount::ZERO,
        })
        .unwrap();
    let src_rf = p_round_fence
        .bind_recording_source(CaptureSourceInitialState::all_released())
        .unwrap();
    while p_round_fence.clock().rendered_frames().as_u64() < 24_064 {
        let _ = p_round_fence.render(&mut pcm).unwrap();
    }
    let _ = p_round_fence
        .push_recording_input(
            src_rf,
            SampleTime::new(23_995),
            CaptureSourceEvent::NoteOn {
                key: MidiNote::new(76).unwrap(),
                velocity: vel(0.8),
            },
        )
        .unwrap();
    assert!(
        p_round_fence
            .fence_recording_source(src_rf, SampleTime::new(24_000))
            .unwrap()
    );
    let sealed_rf = p_round_fence.take_sealed_recording().unwrap();
    assert_eq!(sealed_rf.segments().len(), 1);
    assert_eq!(sealed_rf.segments()[0].pass, pass2);
    assert_eq!(sealed_rf.segments()[0].start, SongTick::new(0));
    assert_eq!(
        sealed_rf.segments()[0].end,
        SongTick::new(1),
        "B7-b: wrap fence over rounded pass-2 note must close at [0, 1), not [0, 960)"
    );

    p_b7.interrupt().unwrap();
    p_wrap.interrupt().unwrap();
    p_round_disarm.interrupt().unwrap();
    p_round_fence.interrupt().unwrap();
}
