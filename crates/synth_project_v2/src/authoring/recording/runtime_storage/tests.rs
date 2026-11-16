use super::*;
use std::{
    cell::Cell,
    sync::atomic::{AtomicBool, Ordering},
};
fn storage(bytes: u64, programs: u8) -> RuntimeStorage {
    RuntimeStorage::new(RuntimeStorageLimits {
        bytes: RuntimeBytes::new(bytes),
        programs: RuntimeProgramLimit::try_new(programs).unwrap(),
    })
}
fn payload_bytes<T>(heap: u64) -> u64 {
    u64::try_from(size_of::<RetainedRuntimeProgram<T>>()).unwrap() + heap
}
fn native_bytes(payload: u64) -> u64 {
    u64::try_from(size_of::<RuntimeMemoryReservation>()).unwrap() + payload
}

#[test]
fn independent_backing_owners_outlive_multiple_program_promotions_without_pinning_roles() {
    let s = storage(100_000, 3);
    let mut loans = Vec::with_capacity(8);
    let measured = allocation_counter::measure(|| {
        for _ in 0..8 {
            loans.push(s.reserve_backing(RuntimeBytes::new(32)).unwrap());
        }
    });
    assert_eq!(measured.count_total, 0);
    assert_eq!(s.snapshot().backing_loans.get(), 8);
    let backing = s.snapshot().charged;
    assert_eq!(s.snapshot().backing, backing);
    assert!(!s.snapshot().programs_released());
    let mut active = s.build_program(RuntimeBytes::new(0), |_| ()).unwrap();
    active.promote_live().unwrap();
    for _ in 0..4 {
        let mut next = s.build_program(RuntimeBytes::new(0), |_| ()).unwrap();
        next.promote_live().unwrap();
        assert!(s.snapshot().retiring);
        drop(active);
        assert!(!s.snapshot().retiring);
        active = next;
    }
    drop(active);
    assert!(!s.snapshot().pending);
    assert!(!s.snapshot().live);
    assert!(!s.snapshot().retiring);
    assert_eq!(s.snapshot().charged, backing);
    // Releasing an arbitrary subset refunds only those owners, not a generation.
    let one = loans.remove(3);
    let charged = one.charged_bytes().as_u64();
    drop(one);
    assert_eq!(s.snapshot().charged.as_u64(), backing.as_u64() - charged);
    assert_eq!(s.snapshot().backing_loans.get(), 7);
    drop(loans);
    assert!(s.snapshot().is_empty());
}

#[test]
fn backing_shares_the_total_budget_without_becoming_an_allowed_reader_leftover() {
    let backing = RuntimeBackingReservation::required_bytes(RuntimeBytes::new(128)).unwrap();
    let diagnostic = 64 + u64::try_from(size_of::<RuntimeDiagnosticReservation>()).unwrap();
    let confirmation = 96 + u64::try_from(size_of::<RuntimeConfirmationReservation>()).unwrap();
    let program = payload_bytes::<()>(0);
    let s = storage(backing.as_u64() + diagnostic + confirmation + program, 1);
    let owner = s.reserve_backing(RuntimeBytes::new(128)).unwrap();
    assert_eq!(owner.payload_bytes(), RuntimeBytes::new(128));
    assert_eq!(owner.charged_bytes(), backing);
    assert_eq!(
        owner.charged_bytes().as_u64() - owner.payload_bytes().as_u64(),
        u64::try_from(size_of::<RuntimeBackingReservation>()).unwrap()
    );
    let diagnostic = s.reserve_diagnostic(RuntimeBytes::new(64)).unwrap();
    let confirmation = s.reserve_confirmation(RuntimeBytes::new(96)).unwrap();
    let program = s.build_program(RuntimeBytes::new(0), |_| ()).unwrap();
    assert_eq!(s.snapshot().charged, s.limits().bytes);
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Bytes { .. })
    ));
    assert_eq!(s.snapshot(), before);
    let clone = s.clone();
    let foreign = storage(s.limits().bytes.as_u64(), 1);
    assert!(s.owns_backing(&owner));
    assert!(clone.owns_backing(&owner));
    assert!(!foreign.owns_backing(&owner));
    drop(program);
    assert!(!s.snapshot().programs_released());
    assert_eq!(s.snapshot().backing, backing);
    assert_eq!(s.snapshot().diagnostic_loans.get(), 1);
    assert_eq!(s.snapshot().confirmation_loans.get(), 1);
    drop(owner);
    assert_eq!(s.snapshot().backing, RuntimeBytes::new(0));
    assert_eq!(s.snapshot().backing_loans.get(), 0);
    assert!(s.snapshot().programs_released());
    assert!(!s.snapshot().is_empty());
    drop(diagnostic);
    drop(confirmation);
    assert!(s.snapshot().is_empty());
}

#[test]
fn backing_exact_limit_zero_payload_and_overflow_refusals_are_atomic() {
    let header = RuntimeBackingReservation::required_bytes(RuntimeBytes::new(0)).unwrap();
    assert!(header.as_u64() > 0);
    let s = storage(header.as_u64() - 1, 1);
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Bytes { .. })
    ));
    assert_eq!(s.snapshot(), before);
    let s = storage(header.as_u64(), 1);
    let loan = s.reserve_backing(RuntimeBytes::new(0)).unwrap();
    assert_eq!(loan.charged_bytes(), header);
    assert_eq!(loan.payload_bytes(), RuntimeBytes::new(0));
    assert_eq!(s.snapshot().backing_loans.get(), 1);
    drop(loan);
    assert!(s.snapshot().is_empty());

    let s = storage(u64::MAX, 3);
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    let diagnostic = s.reserve_diagnostic(RuntimeBytes::new(0)).unwrap();
    let before = s.snapshot();
    // The new category would fit by itself; the aggregate would overflow.
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(u64::MAX - header.as_u64())),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    drop(diagnostic);
    let loan = s.reserve_backing(RuntimeBytes::new(0)).unwrap();
    s.shared.state.lock().unwrap().backing_members = RuntimeBackingLoanCount(usize::MAX);
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    // Undo only the injected test corruption before dropping the real loan.
    s.shared.state.lock().unwrap().backing_members = RuntimeBackingLoanCount(1);
    drop(loan);
    assert!(s.snapshot().is_empty());
}

#[test]
fn backing_owner_destroys_real_output_before_refunding_and_last_loan_keeps_ledger_alive() {
    struct Output<'a> {
        storage: RuntimeStorage,
        bytes: Vec<u8>,
        destroyed: &'a AtomicBool,
    }
    impl Drop for Output<'_> {
        fn drop(&mut self) {
            assert_eq!(self.bytes.len(), 128);
            assert_eq!(self.storage.snapshot().backing_loans.get(), 1);
            assert!(!self.storage.snapshot().programs_released());
            self.destroyed.store(true, Ordering::SeqCst);
        }
    }
    struct OwnedOutput<'a> {
        _data: Output<'a>,
        _loan: RuntimeBackingReservation,
    }
    let s = storage(100_000, 1);
    let program = s.build_program(RuntimeBytes::new(0), |_| ()).unwrap();
    let loan = s
        .reserve_backing(RuntimeBytes::new(
            128 + u64::try_from(size_of::<Output<'_>>()).unwrap(),
        ))
        .unwrap();
    let destroyed = AtomicBool::new(false);
    let output = OwnedOutput {
        _data: Output {
            storage: s.clone(),
            bytes: vec![1; 128],
            destroyed: &destroyed,
        },
        _loan: loan,
    };
    drop(program);
    assert!(!s.snapshot().programs_released());
    drop(output);
    assert!(destroyed.load(Ordering::SeqCst));
    assert!(s.snapshot().is_empty());

    let loan = s.reserve_backing(RuntimeBytes::new(16)).unwrap();
    let charged = loan.charged_bytes().as_u64();
    let weak = Arc::downgrade(&s.shared);
    drop(s);
    assert_eq!(weak.strong_count(), 1);
    assert_eq!(weak.upgrade().unwrap().state.lock().unwrap().bytes, charged);
    drop(loan);
    assert!(weak.upgrade().is_none());
}

#[test]
fn backing_drop_cannot_hide_corrupt_credit_or_heal_a_poisoned_ledger() {
    let s = storage(100_000, 1);
    let loan = s.reserve_backing(RuntimeBytes::new(16)).unwrap();
    s.shared.state.lock().unwrap().backing_bytes = 0;
    assert_eq!(s.snapshot().health, RuntimeStorageHealth::Inconsistent);
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Inconsistent)
    ));
    drop(loan);
    assert_eq!(s.snapshot().health, RuntimeStorageHealth::Inconsistent);
    assert!(!s.snapshot().programs_released());

    let s = storage(100_000, 1);
    let loan = s.reserve_backing(RuntimeBytes::new(16)).unwrap();
    let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = s.shared.state.lock().unwrap();
        panic!("injected cold backing ledger poison");
    }));
    assert!(unwind.is_err());
    assert!(matches!(
        s.reserve_backing(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Poisoned)
    ));
    drop(loan);
    assert_eq!(s.snapshot().charged, RuntimeBytes::new(0));
    assert_eq!(s.snapshot().health, RuntimeStorageHealth::Poisoned);
    assert!(!s.snapshot().is_empty());
}

#[test]
fn last_confirmation_reader_alone_keeps_the_ledger_allocation_alive() {
    use crate::authoring::compilation::{CompilationCoordinator, ConfirmationGrant};
    let s = storage(1_000_000, 3);
    let weak = Arc::downgrade(&s.shared);
    let mut coordinator =
        CompilationCoordinator::new(crate::authoring::operations::tests::core().snapshot());
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    let _completion = coordinator.finish_compilation(ticket, Ok(())).unwrap();
    let ((), token) = coordinator.take_activation().unwrap().unwrap().into_parts();
    let notice = coordinator.confirm_bound_activation(token).unwrap();
    let active = ConfirmationGrant::reserve(&s)
        .unwrap()
        .bind(notice, &s)
        .unwrap();
    let view = active.view().clone();
    let charged = s.snapshot().charged.as_u64();
    drop(active);
    drop(coordinator);
    drop(s);
    // No observing RuntimeStorage handle remains. Only the read body's loan
    // owns Shared; this weak probe grants no authority and extends no lifetime.
    assert_eq!(weak.strong_count(), 1);
    assert_eq!(weak.upgrade().unwrap().state.lock().unwrap().bytes, charged);
    drop(view);
    assert_eq!(weak.strong_count(), 0);
    assert!(weak.upgrade().is_none());
}

#[test]
fn confirmation_and_diagnostic_loans_share_budget_and_refund_independently() {
    let s = storage(4096, 3);
    let diagnostic = s.reserve_diagnostic(RuntimeBytes::new(64)).unwrap();
    let confirmation = s.reserve_confirmation(RuntimeBytes::new(128)).unwrap();
    let other = storage(4096, 3);
    assert!(s.owns_confirmation(&confirmation));
    assert!(!other.owns_confirmation(&confirmation));
    assert!(s.snapshot().programs_released());
    assert_eq!(
        s.snapshot().charged.as_u64(),
        diagnostic.charged_bytes().as_u64() + confirmation.charged_bytes().as_u64()
    );
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_confirmation(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    let remaining = s.limits().bytes.as_u64() - before.charged.as_u64();
    assert!(matches!(
        s.reserve_confirmation(RuntimeBytes::new(remaining)),
        Err(RuntimeStorageError::Bytes { .. })
    ));
    assert_eq!(s.snapshot(), before);
    drop(diagnostic);
    assert_eq!(s.snapshot().charged, confirmation.charged_bytes());
    assert_eq!(s.snapshot().diagnostic_loans.get(), 0);
    assert_eq!(s.snapshot().confirmation_loans.get(), 1);
    assert!(s.snapshot().programs_released());
    drop(confirmation);
    assert!(s.snapshot().is_empty());
}

#[test]
fn diagnostic_bytes_share_the_total_limit_without_holding_program_roles() {
    let diagnostic = 64 + u64::try_from(size_of::<RuntimeDiagnosticReservation>()).unwrap();
    let program = payload_bytes::<()>(0);
    let s = storage(diagnostic + program, 1);
    let loan = s.reserve_diagnostic(RuntimeBytes::new(64)).unwrap();
    assert_eq!(loan.charged_bytes(), RuntimeBytes::new(diagnostic));
    assert_eq!(s.snapshot().diagnostics, RuntimeBytes::new(diagnostic));
    assert_eq!(s.snapshot().diagnostic_loans.get(), 1);
    assert!(s.snapshot().programs_released());
    assert!(!s.snapshot().is_empty());
    let p = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    assert!(!s.snapshot().programs_released());
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_diagnostic(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Bytes { .. })
    ));
    assert_eq!(s.snapshot(), before);
    drop(p);
    assert!(s.snapshot().programs_released());
    let next = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    drop(loan);
    assert_eq!(s.snapshot().diagnostic_loans.get(), 0);
    assert_eq!(s.snapshot().diagnostics, RuntimeBytes::new(0));
    assert_eq!(s.snapshot().charged, next.charged_bytes());
    drop(next);
    assert!(s.snapshot().is_empty());
}

#[test]
fn diagnostic_overflow_refuses_without_ledger_mutation() {
    let s = storage(u64::MAX, 3);
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_diagnostic(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    let loan = s.reserve_diagnostic(RuntimeBytes::new(1)).unwrap();
    let before = s.snapshot();
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    drop(loan);
    assert!(s.snapshot().is_empty());
}
#[test]
fn exact_header_quote_and_one_byte_short_refuse_before_builder() {
    let required = payload_bytes::<Vec<u8>>(32);
    let s = storage(required - 1, 3);
    let invoked = Cell::new(false);
    let result = s.build_program(RuntimeBytes::new(32), |_| {
        invoked.set(true);
        Vec::<u8>::new()
    });
    assert!(matches!(result, Err(RuntimeStorageError::Bytes { .. })));
    assert!(!invoked.get());
    assert!(s.snapshot().is_empty());
    let s = storage(required, 3);
    let p = s
        .build_program(RuntimeBytes::new(32), |_| {
            assert!(s.snapshot().pending); // user code is outside the lock
            let mut v = Vec::<u8>::new();
            v.try_reserve_exact(32).unwrap();
            assert_eq!(v.capacity(), 32);
            v.extend_from_slice(&[1; 32]);
            v
        })
        .unwrap();
    assert_eq!(p.payload().len(), 32);
    assert_eq!(p.charged_bytes().0, required);
    assert_eq!(s.snapshot().charged.0, required);
    drop(p);
    assert!(s.snapshot().is_empty());
}
#[test]
fn roles_follow_promotion_and_failed_transition_is_atomic() {
    let s = storage(100_000, 3);
    let mut first = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Pending))
    ));
    first.promote_live().unwrap();
    assert!(matches!(
        first.promote_live(),
        Err(RuntimeStorageError::NotPending)
    ));
    let mut second = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    second.promote_live().unwrap();
    let mut third = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    let before = s.snapshot();
    assert!(matches!(
        third.promote_live(),
        Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Retiring))
    ));
    assert_eq!(s.snapshot(), before);
    drop(first);
    third.promote_live().unwrap();
    assert!(!s.snapshot().pending);
    assert!(s.snapshot().live);
    assert!(s.snapshot().retiring);
    drop(second);
    drop(third);
    assert!(s.snapshot().is_empty());
}
#[test]
fn native_ownership_keeps_slot_and_bytes_after_program_destruction() {
    let s = storage(100_000, 1);
    let p = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    let native = p.reserve_native(RuntimeBytes::new(80)).unwrap();
    drop(p);
    assert!(s.snapshot().pending);
    assert_eq!(s.snapshot().charged.0, native_bytes(80));
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Pending))
    ));
    drop(native);
    assert!(s.snapshot().is_empty());
    let mut p = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    p.promote_live().unwrap();
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Programs)
    ));
}
#[test]
fn native_retirement_member_blocks_next_promotion_until_its_actual_cold_drop() {
    let s = storage(100_000, 3);
    let mut first = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    first.promote_live().unwrap();
    let native = first.reserve_native(RuntimeBytes::new(80)).unwrap();
    let mut second = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    second.promote_live().unwrap();
    drop(first);
    assert!(s.snapshot().retiring);
    let mut third = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    assert!(matches!(
        third.promote_live(),
        Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Retiring))
    ));
    drop(native);
    third.promote_live().unwrap();
    drop(second);
    drop(third);
    assert!(s.snapshot().is_empty());
}
#[test]
fn aggregate_native_and_program_growth_refusals_preserve_all_existing_credit() {
    let initial = payload_bytes::<()>(40);
    let extra = native_bytes(50);
    let s = storage(initial + extra + 20, 3);
    let mut grant = s.reserve_program::<()>(RuntimeBytes::new(40)).unwrap();
    grant.reserve_more_heap(RuntimeBytes::new(10)).unwrap();
    let p = grant.retain(());
    let mut native = p.reserve_native(RuntimeBytes::new(50)).unwrap();
    let before = s.snapshot();
    let own = native.charged_bytes();
    assert!(matches!(
        native.reserve_more(RuntimeBytes::new(11)),
        Err(RuntimeStorageError::Bytes { .. })
    ));
    assert_eq!(native.charged_bytes(), own);
    assert_eq!(s.snapshot(), before);
    native.reserve_more(RuntimeBytes::new(10)).unwrap();
    assert_eq!(s.snapshot().charged.0, s.limits().bytes.0);
    assert!(matches!(
        p.reserve_native(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Bytes { .. })
    ));
    drop(p);
    assert_eq!(s.snapshot().charged, native.charged_bytes());
    drop(native);
    assert!(s.snapshot().is_empty());
}
struct Probe<'a> {
    storage: RuntimeStorage,
    destroyed: &'a AtomicBool,
    heap: Vec<u8>,
}
impl Drop for Probe<'_> {
    fn drop(&mut self) {
        assert!(self.storage.snapshot().pending);
        assert!(self.storage.snapshot().charged.0 >= payload_bytes::<Self>(32));
        assert_eq!(self.heap.len(), 32);
        self.destroyed.store(true, Ordering::SeqCst);
    }
}
#[test]
fn payload_destructor_runs_while_its_full_entitlement_is_still_held() {
    let s = storage(payload_bytes::<Probe<'_>>(32), 3);
    let destroyed = AtomicBool::new(false);
    let p = s
        .build_program(RuntimeBytes::new(32), |_| Probe {
            storage: s.clone(),
            destroyed: &destroyed,
            heap: vec![1; 32],
        })
        .unwrap();
    drop(p);
    assert!(destroyed.load(Ordering::SeqCst));
    assert!(s.snapshot().is_empty());
}
#[test]
fn cloned_handles_share_limit_and_cold_worker_drop_returns_the_same_credit() {
    let s = storage(100_000, 3);
    let other = s.clone();
    let p = s
        .reserve_program::<Vec<u8>>(RuntimeBytes::new(16))
        .unwrap()
        .retain(vec![1; 16]);
    assert!(matches!(
        other.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Pending))
    ));
    std::thread::spawn(move || drop(p)).join().unwrap();
    assert!(other.snapshot().is_empty());
    assert_eq!(s.limits(), other.limits());
}
#[test]
fn concurrent_native_grants_cannot_both_spend_the_last_bytes() {
    let native = native_bytes(40);
    let s = storage(payload_bytes::<()>(0) + native, 3);
    let p = Arc::new(
        s.reserve_program::<()>(RuntimeBytes::new(0))
            .unwrap()
            .retain(()),
    );
    let barrier = Arc::new(std::sync::Barrier::new(3));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let p = Arc::clone(&p);
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            let grant = p.reserve_native(RuntimeBytes::new(40));
            barrier.wait();
            grant
        }));
    }
    barrier.wait();
    barrier.wait();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(s.snapshot().charged.0, payload_bytes::<()>(0) + native);
    drop(results);
    drop(p);
    assert!(s.snapshot().is_empty());
}
#[test]
fn poison_is_reported_and_never_reinitializes_existing_program_or_native_credit() {
    let s = storage(100_000, 3);
    let p = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    let native = p.reserve_native(RuntimeBytes::new(40)).unwrap();
    let before = s.snapshot();
    let shared = Arc::clone(&s.shared);
    assert!(
        std::panic::catch_unwind(move || {
            let _guard = shared.state.lock().unwrap();
            panic!("inject private ledger poison");
        })
        .is_err()
    );
    assert_eq!(s.snapshot().health, RuntimeStorageHealth::Poisoned);
    assert_eq!(s.snapshot().charged, before.charged);
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Poisoned)
    ));
    drop(p);
    assert_eq!(s.snapshot().charged, native.charged_bytes());
    drop(native);
    assert_eq!(s.snapshot().charged.0, 0);
    assert!(!s.snapshot().is_empty());
    assert_eq!(s.snapshot().health, RuntimeStorageHealth::Poisoned);
}
#[test]
fn overflow_and_exhausted_generation_refuse_without_partial_admission() {
    let s = storage(u64::MAX, 3);
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert!(s.snapshot().is_empty());
    s.shared.state.lock().unwrap().slots[0].generation = u64::MAX;
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert!(s.snapshot().is_empty());
}
#[test]
fn corrupt_credit_fails_closed_instead_of_panicking_or_forgiving_missing_bytes() {
    let s = storage(100_000, 3);
    let p = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    s.shared.state.lock().unwrap().bytes = 0;
    drop(p);
    assert_eq!(s.snapshot().health, RuntimeStorageHealth::Inconsistent);
    assert!(!s.snapshot().is_empty());
    assert!(matches!(
        s.reserve_program::<()>(RuntimeBytes::new(0)),
        Err(RuntimeStorageError::Inconsistent)
    ));
}
#[test]
fn program_limit_domain_and_fixed_header_accounting_are_explicit() {
    assert!(RuntimeProgramLimit::try_new(0).is_err());
    assert!(RuntimeProgramLimit::try_new(4).is_err());
    for n in 1..=3 {
        assert_eq!(RuntimeProgramLimit::try_new(n).unwrap().get(), n);
    }
    assert_eq!(
        RuntimeStorage::fixed_bytes().unwrap().0,
        u64::try_from(
            size_of::<Shared>() + 2 * size_of::<Arc<Shared>>() + size_of::<RuntimeStorage>()
        )
        .unwrap()
    );
}

#[test]
fn failed_compiler_result_payload_keeps_credit_until_error_storage_is_destroyed() {
    let required = payload_bytes::<Result<(), Vec<u8>>>(24);
    let s = storage(required, 3);
    let p = s
        .build_program(RuntimeBytes::new(24), |_| Err::<(), _>(vec![7_u8; 24]))
        .unwrap();
    assert!(p.payload().is_err());
    assert_eq!(s.snapshot().charged.0, required);
    drop(p);
    assert!(s.snapshot().is_empty());
}
#[test]
fn builder_unwind_releases_only_after_its_partial_payload_destructors() {
    let s = storage(100_000, 3);
    let destroyed = AtomicBool::new(false);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _p = s.build_program::<Probe<'_>, _>(RuntimeBytes::new(32), |_| {
            let _partial = Probe {
                storage: s.clone(),
                destroyed: &destroyed,
                heap: vec![1; 32],
            };
            panic!("inject cold compiler unwind");
        });
    }));
    assert!(result.is_err());
    assert!(destroyed.load(Ordering::SeqCst));
    assert!(s.snapshot().is_empty());
}

#[test]
fn growth_and_native_header_overflow_preserve_the_existing_reservation() {
    let s = storage(u64::MAX, 3);
    let mut grant = s.reserve_program::<()>(RuntimeBytes::new(0)).unwrap();
    let before = s.snapshot();
    let owned = grant.charged_bytes();
    assert!(matches!(
        grant.reserve_more_heap(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(grant.charged_bytes(), owned);
    assert_eq!(s.snapshot(), before);
    let p = grant.retain(());
    assert!(matches!(
        p.reserve_native(RuntimeBytes::new(u64::MAX)),
        Err(RuntimeStorageError::Overflow)
    ));
    assert_eq!(s.snapshot(), before);
    drop(p);
    assert!(s.snapshot().is_empty());
}

#[test]
fn identical_limit_labels_do_not_merge_independent_ledger_capabilities() {
    let s = storage(100_000, 3);
    let clone = s.clone();
    let foreign = storage(100_000, 3);
    assert_eq!(s.limits(), foreign.limits());
    let grant = s.reserve_program::<()>(RuntimeBytes::new(0)).unwrap();
    assert!(s.owns_reservation(&grant));
    assert!(clone.owns_reservation(&grant));
    assert!(!foreign.owns_reservation(&grant));
    let p = grant.retain(());
    assert!(clone.owns_program(&p));
    assert!(!foreign.owns_program(&p));
    assert!(foreign.snapshot().is_empty());
    drop(p);
    assert!(s.snapshot().is_empty());
}
#[test]
fn activation_preflight_is_readonly_and_uses_the_same_role_guard_as_promotion() {
    let s = storage(100_000, 3);
    let mut first = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    let before = s.snapshot();
    first.check_activation_slot().unwrap();
    assert_eq!(s.snapshot(), before);
    first.promote_live().unwrap();
    assert!(matches!(
        first.check_activation_slot(),
        Err(RuntimeStorageError::NotPending)
    ));
    let mut second = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    second.promote_live().unwrap();
    let third = s
        .reserve_program::<()>(RuntimeBytes::new(0))
        .unwrap()
        .retain(());
    let before = s.snapshot();
    assert!(matches!(
        third.check_activation_slot(),
        Err(RuntimeStorageError::RoleBusy(RuntimeProgramStage::Retiring))
    ));
    assert_eq!(s.snapshot(), before);
    drop(first);
    third.check_activation_slot().unwrap();
}

#[test]
fn ledger_identity_tracks_shared_custody_instead_of_equal_limits_or_balances() {
    let first = storage(100_000, 3);
    let clone = first.clone();
    let independent = storage(100_000, 3);
    assert!(first.shares_ledger(&clone));
    assert!(clone.shares_ledger(&first));
    assert!(!first.shares_ledger(&independent));
    assert_eq!(first.snapshot(), independent.snapshot());
}

#[test]
fn project_overlap_refuses_actual_poisoned_or_inconsistent_ledgers_on_either_side() {
    use crate::authoring::recording::owner::project::check_project_ledgers;
    use crate::authoring::recording::{ProjectOverlapBytes, RecordingBytes, RecordingError};
    for poisoned in [false, true] {
        for bad_incumbent in [false, true] {
            let healthy = storage(100_000, 3);
            let bad = storage(100_000, 3);
            if poisoned {
                let shared = Arc::clone(&bad.shared);
                assert!(
                    std::thread::spawn(move || {
                        let _guard = shared.state.lock().unwrap();
                        panic!("injected project overlap ledger poison");
                    })
                    .join()
                    .is_err()
                );
            } else {
                bad.shared.state.lock().unwrap().inconsistent = true;
            }
            let (old, new) = if bad_incumbent {
                (&bad, &healthy)
            } else {
                (&healthy, &bad)
            };
            assert!(matches!(
                check_project_ledgers(
                    old,
                    new,
                    RecordingBytes::new(100_000),
                    RecordingBytes::new(200_000),
                    ProjectOverlapBytes::new(500_000)
                ),
                Err(RecordingError::Intent(
                    "project runtime ledger is not healthy"
                ))
            ));
        }
    }
}
