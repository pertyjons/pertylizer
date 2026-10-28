//! Private counter control through the real staged application path.
use super::*;
use crate::authoring::operations::ProjectOperation;

#[test]
fn scheduling_exhaustion_cannot_rewrite_the_previously_retained_canonical_receipt() {
    let core = crate::authoring::operations::tests::core();
    let mut service = ApplicationService::<()>::new(core);
    service.compilation.exhaust_request_counter_for_test();
    let before = service.read().snapshot().clone();
    let pattern = &before.document().data().patterns[0];
    let prepared = service
        .prepare(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern: pattern.id,
                note: pattern.note_order[0],
                pitch: synth_core::MidiNote::from(61),
            }),
        )
        .unwrap();
    let ApplicationReservation::Ready(reserved) = service.reserve(prepared) else {
        panic!("runtime counter exhaustion refused canonical preparation");
    };
    let (operation, scheduling) = reserved.publish().into_parts();
    let mut retained_cell = None;
    assert!(retained_cell.replace(operation).is_none());
    let outcome = scheduling.schedule();
    assert_eq!(
        outcome.scheduling_failure(),
        Some(&CoordinatorError::CounterExhausted)
    );
    let retained = retained_cell.unwrap();
    assert_eq!(retained.effect(), OperationEffect::Complete);
    assert_eq!(
        retained.result_revision(),
        service.read().snapshot().revision()
    );
    assert_eq!(service.history().len(), 1);
    assert_eq!(service.history()[0].operation(), retained.id());
    assert_eq!(outcome.runtime().editing(), retained.result_revision());
    assert!(service.begin_compilation().unwrap().is_none());
}
