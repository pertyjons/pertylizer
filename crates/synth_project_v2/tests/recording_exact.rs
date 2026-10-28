//! Exact native capture/projection feeds the same canonical application service.
#![cfg(feature = "mixed-source-rehearsal")]
#[path = "support/exact_recording_backend.rs"]
mod exact;
#[path = "support/recording_context.rs"]
mod fixture;
use synth_engine_v2::time::SampleTime;
use synth_project_v2::{
    authoring::{
        operations::{NoteCommitMode, OperationEffect},
        recording::*,
    },
    notes::{ClipTick, TickSpan},
};

#[test]
fn exact_recorder_pairs_overlaps_maps_original_ticks_and_keeps_signed_native_errors() {
    let mut owner = RecordingOwner::new(
        fixture::service::<()>(8),
        exact::Backend::new(),
        fixture::limits(),
    )
    .unwrap();
    let arm = fixture::context(owner.read().snapshot().clone(), NoteCommitMode::Overdub);
    let draft = arm.first_draft();
    let attempt = owner.arm(arm, ()).unwrap();
    owner.input(attempt.capture(), exact::Input::Start).unwrap();
    // 120 BPM at 48 kHz maps one tick to 25 frames. The offset of one
    // frame is retained as native residual, independently of audition.
    for (frame, bytes) in [
        (3001, [0x90, 64, 100]),
        (4001, [0x90, 64, 90]),
        (6001, [0x80, 64, 0]),
        (8001, [0x80, 64, 0]),
    ] {
        owner
            .input(
                attempt.capture(),
                exact::Input::Midi {
                    at: SampleTime::new(frame),
                    bytes,
                },
            )
            .unwrap();
    }
    owner
        .input(attempt.capture(), exact::Input::Finish)
        .unwrap();
    let reply = owner.commit(&attempt, draft.clone()).unwrap();
    assert_eq!(reply.historical.effect(), OperationEffect::Complete);
    assert_eq!(reply.projection.unwrap().notes.len(), 2);
    assert!(
        reply
            .projection
            .unwrap()
            .notes
            .iter()
            .all(|n| n.onset_error.as_i64() == -1 && n.release_error.as_i64() == -1)
    );
    let binding = reply.binding.clone();
    let read = owner.read();
    let notes = &read.snapshot().document().data().patterns[0].notes;
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[1].start, ClipTick::new(120));
    assert_eq!(notes[1].duration, Some(TickSpan::new(120)));
    assert_eq!(notes[2].start, ClipTick::new(160));
    assert_eq!(notes[2].duration, Some(TickSpan::new(160)));
    assert_eq!(owner.commit(&attempt, draft).unwrap().binding, binding);
    assert_eq!(owner.history().len(), 1);
}
