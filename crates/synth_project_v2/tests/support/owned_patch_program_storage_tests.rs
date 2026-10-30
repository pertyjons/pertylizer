use super::*;
use crate::owned_patch::{ManagedNativeProgram, NativeProgramStorageQuote, ProgramStorageError};
use crate::owned_patch_cases::{
    capture, effect_storage_fixture, fixture, limits, modulation_storage_fixture, profile, render,
    requests,
};
use synth_project_v2::authoring::recording::{
    RuntimeProgramLimit, RuntimeProgramStage, RuntimeStorageLimits,
};
fn ledger(bytes: u64, programs: u8) -> RuntimeStorage {
    RuntimeStorage::new(RuntimeStorageLimits {
        bytes: RuntimeBytes::new(bytes),
        programs: RuntimeProgramLimit::try_new(programs).unwrap(),
    })
}
fn snapshots() -> Vec<ProjectSnapshot> {
    let (data, assets) = fixture();
    vec![
        capture(data, assets),
        expanded_sampler(),
        modulation_storage_fixture(),
        effect_storage_fixture(),
    ]
}
fn expanded_sampler() -> ProjectSnapshot {
    use synth_project_v2::{
        authoring::AllocationAuthority,
        sampling::{SampleMap, SampleZone, SamplingData},
    };
    let (mut data, assets) = fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let map = &data.sampling.maps()[0];
    let first = map.zones()[0];
    let mut zones = vec![first];
    for _ in 1..16 {
        zones.push(SampleZone::new(
            batch.allocate().unwrap(),
            first.sample(),
            first.settings(),
        ));
    }
    data.sampling = SamplingData::new(
        data.sampling.samples().to_vec(),
        vec![SampleMap::new(map.id(), map.name().into(), map.selection(), zones).unwrap()],
    )
    .unwrap();
    // A separate authored sampler shares the whole map but remains inactive.
    // Quoting it must overcharge rather than decode or clone it during pricing.
    let mut inactive = data.instruments[0].patch.graph.nodes[0].clone();
    inactive.id = batch.allocate().unwrap();
    data.instruments[0].patch.graph.nodes.push(inactive);
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    capture(data, assets)
}

#[test]
fn managed_program_price_is_pure_and_dominates_actual_compiler_peak_and_retention() {
    for snapshot in snapshots() {
        let selected = requests(&snapshot);
        for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
            let mut quote = None;
            let info = allocation_counter::measure(|| {
                quote = Some(
                    NativeProgramStorageQuote::for_input(&snapshot, &selected, limits(), policy)
                        .unwrap(),
                );
            });
            assert_eq!(info.count_total, 0);
            let quote = quote.unwrap();
            assert!(
                quote.construction_backing_bound().as_u64()
                    >= quote.retained_backing_bound().as_u64()
            );
            let storage = ledger(quote.reservation_bytes().unwrap().as_u64(), 3);
            let mut managed = None;
            let info = allocation_counter::measure(|| {
                managed = Some(
                    ManagedNativeProgram::compile(
                        &storage,
                        &snapshot,
                        &selected,
                        profile(),
                        limits(),
                        policy,
                    )
                    .unwrap(),
                );
            });
            assert!(info.bytes_max <= quote.construction_backing_bound().as_u64());
            assert!(
                u64::try_from(info.bytes_current).unwrap()
                    <= quote.retained_backing_bound().as_u64()
            );
            let managed = managed.unwrap();
            assert_eq!(managed.charged_bytes(), quote.reservation_bytes().unwrap());
            assert_eq!(managed.requests(), selected);
            assert_eq!(managed.capture().revision(), snapshot.revision());
            let actual = managed.outcome().as_ref().unwrap();
            let parent = compile(&snapshot, &selected, profile(), limits(), policy).unwrap();
            source_storage::tests::compare(actual, &parent);
            let a = render(actual, 512);
            let b = render(&parent, 512);
            assert!(a.iter().all(|sample| sample.is_finite()));
            assert!(a.iter().any(|sample| *sample != 0.0));
            assert_eq!(
                a.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                b.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
            drop(managed);
            assert!(storage.snapshot().is_empty());
        }
    }
}

#[test]
fn managed_program_byte_and_role_refusals_precede_native_compiler_entry() {
    let (data, assets) = fixture();
    let snapshot = capture(data, assets);
    let selected = requests(&snapshot);
    let policy = MixPolicy::FloatHeadroom;
    let quote =
        NativeProgramStorageQuote::for_input(&snapshot, &selected, limits(), policy).unwrap();
    let requirement = quote.reservation_bytes().unwrap().as_u64();
    let storage = ledger(requirement - 1, 3);
    let mut attempt = None;
    let info = allocation_counter::measure(|| {
        attempt = Some(core_storage::hooks::with(None, false, || {
            ManagedNativeProgram::compile(
                &storage,
                &snapshot,
                &selected,
                profile(),
                limits(),
                policy,
            )
        }));
    });
    assert_eq!(info.count_total, 0);
    let (refusal, entries) = attempt.unwrap();
    assert_eq!(entries, 0);
    assert!(matches!(
        refusal,
        Err(ProgramStorageError::Reservation(
            RuntimeStorageError::Bytes { .. }
        ))
    ));
    assert!(storage.snapshot().is_empty());
    let storage = ledger(requirement * 3, 3);
    let mut first =
        ManagedNativeProgram::compile(&storage, &snapshot, &selected, profile(), limits(), policy)
            .unwrap();
    let before = storage.snapshot();
    let (refusal, entries) = core_storage::hooks::with(None, false, || {
        ManagedNativeProgram::compile(&storage, &snapshot, &selected, profile(), limits(), policy)
    });
    assert_eq!(entries, 0);
    assert!(matches!(
        refusal,
        Err(ProgramStorageError::Reservation(
            RuntimeStorageError::RoleBusy(RuntimeProgramStage::Pending)
        ))
    ));
    assert_eq!(storage.snapshot(), before);
    first.check_activation_slot().unwrap();
    first.promote_live().unwrap();
    let mut second =
        ManagedNativeProgram::compile(&storage, &snapshot, &selected, profile(), limits(), policy)
            .unwrap();
    second.promote_live().unwrap();
    let third =
        ManagedNativeProgram::compile(&storage, &snapshot, &selected, profile(), limits(), policy)
            .unwrap();
    let before = storage.snapshot();
    assert!(before.pending && before.live && before.retiring);
    assert!(third.check_activation_slot().is_err());
    assert_eq!(storage.snapshot(), before);
    drop(first);
    third.check_activation_slot().unwrap();
    drop(second);
    assert!(storage.snapshot().pending);
    drop(third);
    assert!(storage.snapshot().is_empty());
}

#[cfg(feature = "mixed-source-rehearsal")]
#[test]
fn managed_program_mixed_compiler_uses_the_same_ledger_and_actual_voice_split() {
    let (data, assets) = fixture();
    let snapshot = capture(data, assets);
    let selected = requests(&snapshot);
    let split =
        MixedVoiceSplit::new(HeldNoteCount::measured(1), HeldNoteCount::measured(1)).unwrap();
    let ownership = VoiceOwnership::Mixed(split);
    let policy = MixPolicy::FloatHeadroom;
    let priced = price(&snapshot, &selected, limits(), policy, ownership).unwrap();
    let storage = ledger(priced.quote.reservation_bytes().unwrap().as_u64(), 3);
    let managed = ManagedNativeProgram::compile_with_ownership(
        &storage,
        &snapshot,
        &selected,
        profile(),
        limits(),
        policy,
        ownership,
    )
    .unwrap();
    let raw = compile_mixed(&snapshot, &selected, profile(), limits(), policy, split).unwrap();
    source_storage::tests::compare(managed.outcome().as_ref().unwrap(), &raw);
    assert_eq!(
        managed.charged_bytes(),
        priced.quote.reservation_bytes().unwrap()
    );
    drop(managed);
    assert!(storage.snapshot().is_empty());
}

#[test]
fn managed_program_retains_original_prefix_and_late_errors_until_cold_drop() {
    let (data, assets) = fixture();
    let snapshot = capture(data, assets);
    let selected = requests(&snapshot);
    let policy = MixPolicy::FloatHeadroom;
    let mut early = limits();
    early.passes = SourcePassCount::new(0);
    let mut late = limits();
    late.clock = NoteClockSegmentCount::new(0);
    for limits in [early, late] {
        let expected = compile(&snapshot, &selected, profile(), limits, policy)
            .err()
            .unwrap();
        let quote =
            NativeProgramStorageQuote::for_input(&snapshot, &selected, limits, policy).unwrap();
        let native_bytes = u64::try_from(size_of::<RuntimeMemoryReservation>()).unwrap() + 1;
        let storage = ledger(
            quote.reservation_bytes().unwrap().as_u64() + native_bytes,
            3,
        );
        let managed = ManagedNativeProgram::compile(
            &storage,
            &snapshot,
            &selected,
            profile(),
            limits,
            policy,
        )
        .unwrap();
        assert_eq!(
            managed.outcome().as_ref().err().unwrap().to_string(),
            expected.to_string()
        );
        assert!(!storage.snapshot().is_empty());
        // The supplemental native owner keeps the same role alive even after P
        // is cold-dropped. This is ledger custody, not actual native adoption.
        let native = managed.reserve_native(RuntimeBytes::new(1)).unwrap();
        drop(managed);
        assert_eq!(storage.snapshot().charged, native.charged_bytes());
        assert_eq!(native.charged_bytes(), RuntimeBytes::new(native_bytes));
        assert!(storage.snapshot().pending);
        drop(native);
        assert!(storage.snapshot().is_empty());
    }
}

#[test]
fn managed_program_empty_duplicate_and_request_allocation_failures_keep_bounded_custody() {
    for empty in [false, true] {
        let (mut data, assets) = fixture();
        if empty {
            data.patterns[0].notes.clear();
            data.patterns[0].note_order.clear();
        }
        let snapshot = capture(data, assets);
        let base = requests(&snapshot);
        for count in [0, 1, 2, 4] {
            let selected: Vec<_> = base.iter().copied().cycle().take(count).collect();
            let policy = MixPolicy::FloatHeadroom;
            let mut quote = None;
            assert_eq!(
                allocation_counter::measure(|| {
                    quote = Some(
                        NativeProgramStorageQuote::for_input(
                            &snapshot,
                            &selected,
                            limits(),
                            policy,
                        )
                        .unwrap(),
                    );
                })
                .count_total,
                0
            );
            let quote = quote.unwrap();
            let storage = ledger(quote.reservation_bytes().unwrap().as_u64(), 3);
            let mut managed = None;
            let info = allocation_counter::measure(|| {
                managed = Some(
                    ManagedNativeProgram::compile(
                        &storage,
                        &snapshot,
                        &selected,
                        profile(),
                        limits(),
                        policy,
                    )
                    .unwrap(),
                );
            });
            assert!(info.bytes_max <= quote.construction_backing_bound().as_u64());
            assert!(
                u64::try_from(info.bytes_current).unwrap()
                    <= quote.retained_backing_bound().as_u64()
            );
            let managed = managed.unwrap();
            let parent = compile(&snapshot, &selected, profile(), limits(), policy);
            match (managed.outcome(), &parent) {
                (Ok(a), Ok(b)) => source_storage::tests::compare(a, b),
                (Err(a), Err(b)) => assert_eq!(a.to_string(), b.to_string()),
                _ => panic!("managed compiler changed ordinary success or refusal"),
            }
            drop(managed);
            assert!(storage.snapshot().is_empty());
        }
    }
    let (data, assets) = fixture();
    let snapshot = capture(data, assets);
    let selected = requests(&snapshot);
    let quote = NativeProgramStorageQuote::for_input(
        &snapshot,
        &selected,
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap();
    let storage = ledger(quote.reservation_bytes().unwrap().as_u64(), 3);
    let managed = source_storage::faults::after(0, || {
        ManagedNativeProgram::compile(
            &storage,
            &snapshot,
            &selected,
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap()
    });
    assert!(matches!(
        managed.outcome(),
        Err(Fault::SourceStorage(
            source_storage::SourceStorageError::Allocation {
                name: "managed requests",
                ..
            }
        ))
    ));
    assert_eq!(managed.charged_bytes(), quote.reservation_bytes().unwrap());
    assert!(managed.requests().is_empty());
    drop(managed);
    assert!(storage.snapshot().is_empty());
    let overflow = allocation_counter::measure(|| {
        assert!(
            bytes::<PlacementSourceRequest>(SourceStorageEntries::new(usize::MAX), "overflow")
                .is_err()
        );
        assert!(add(RuntimeBytes::new(u64::MAX), RuntimeBytes::new(1)).is_err());
    });
    assert_eq!(overflow.count_total, 0);
}
