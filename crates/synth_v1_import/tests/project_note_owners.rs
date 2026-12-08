//! Original-batch reservations of raw pattern-local note declarations.
use serde_json::{Value, json};
use std::sync::Arc;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    format::FormatReadLimits,
    identity::{AllocationError, PersistentId, ProjectNamespace},
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyTrackCount,
                song::{
                    LegacySectionCount,
                    timeline::{
                        LegacyLocalNoteKey, LegacyNoteCount, LegacyPatternCount, LegacyPatternKey,
                        LegacyScopedNoteKey,
                    },
                },
            },
        },
        saved_mod_pool::LegacyModGraphCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{project::*, source::*},
};
fn input(patterns: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"patterns":patterns,"tracks":[]}})
}
fn setup(value: Value) -> (ReservedProjectOwners, AllocationBatch, AllocationAuthority) {
    let capture = SourceCapture::plain(
        value.to_string().as_bytes(),
        CaptureLimits {
            members: SourceMemberCount::new(1),
            names: SourceNameBytes::new(100),
            payload: SourcePayloadBytes::new(100_000),
            values: JsonValueCount::new(10_000),
            pointers: JsonPointerBytes::new(1_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    let root = prepare_fresh_project_root(ProjectNamespace::from_bytes([78; 16])).unwrap();
    let census = ProjectOwnerCensus::capture(
        capture.primary().clone(),
        ProjectCensusLimits {
            instruments: LegacyInstrumentCount::new(100),
            tracks: LegacyTrackCount::new(100),
            patterns: LegacyPatternCount::new(100),
            returns: LegacyReturnCount::new(100),
            sections: LegacySectionCount::new(100),
            note_graphs: LegacyNotePoolGraphCount::new(100),
            mod_graphs: LegacyModGraphCount::new(100),
            total: ProjectOwnerCount::new(100),
        },
    )
    .unwrap();
    let (owners, allocation) = reserve_project_owners(census, root.allocation, &root.authority)
        .unwrap()
        .into_parts();
    (owners, allocation, root.authority)
}
fn limits() -> ProjectNoteOwnerLimits {
    ProjectNoteOwnerLimits {
        fields: SourceRecordFieldCount::new(100),
        notes: LegacyNoteCount::new(100),
        notes_per_pattern: LegacyNoteCount::new(100),
    }
}
fn key(pattern: u32, note: u64) -> LegacyScopedNoteKey {
    LegacyScopedNoteKey {
        pattern: LegacyPatternKey::new(pattern),
        note: LegacyLocalNoteKey::new(note),
    }
}
#[test]
fn local_ids_are_scoped_to_patterns_and_reserved_in_the_original_uncommitted_batch() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let patterns = if positional {
                json!([
                    [9, "B", "", 960, [[5, 0, null, 60, 0.5]], [], [], null, 0],
                    [
                        2,
                        "A",
                        "",
                        960,
                        [[5, 0, null, 60, 0.5], [u64::MAX, 0, null, 60, 0.5]],
                        [],
                        [],
                        null,
                        0
                    ],
                ])
            } else {
                json!([
                    {"id":9,"notes":[{"id":5}]},
                    {"id":2,"notes":[{"id":5},{"id":u64::MAX}]},
                ])
            };
            let mut data = input(patterns);
            data["version"] = json!(version);
            let (owners, allocation, authority) = setup(data);
            let before = allocation
                .candidate_snapshot(&authority)
                .unwrap()
                .high_water()
                .as_u64();
            let (owners, allocation) =
                reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
            let book = owners.note_owners().unwrap();
            assert_eq!(
                allocation
                    .candidate_snapshot(&authority)
                    .unwrap()
                    .high_water()
                    .as_u64(),
                before + 3
            );
            let mut ids = std::collections::BTreeSet::new();
            for source_key in [key(9, 5), key(2, 5), key(2, u64::MAX)] {
                let ProjectNoteOwnerResolution::Reserved { pattern, note } = book
                    .resolve(&owners, &allocation, &authority, source_key)
                    .unwrap()
                else {
                    panic!("reserved");
                };
                let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(expected)) =
                    owners
                        .resolve(
                            owners.census().source(),
                            &allocation,
                            &authority,
                            ProjectOwnerKey::Pattern(source_key.pattern),
                        )
                        .unwrap()
                else {
                    panic!("pattern");
                };
                assert_eq!(pattern, *expected);
                assert!(note.ordinal().as_u64() > before);
                assert!(ids.insert(note));
            }
            assert_eq!(
                book.pools()[0].entries()[0]
                    .identity_path()
                    .unwrap()
                    .as_str(),
                if positional {
                    "/song/patterns/0/4/0/0"
                } else {
                    "/song/patterns/0/notes/0/id"
                }
            );
            assert_eq!(authority.snapshot().high_water().as_u64(), 0);
            assert!(matches!(
                book.resolve(&owners, &allocation, &authority, key(2, 99))
                    .unwrap(),
                ProjectNoteOwnerResolution::Undeclared
            ));
        }
    }
}
#[test]
fn all_colliding_notes_and_parents_remain_visible_without_allocating_a_winner() {
    let (owners, allocation, authority) = setup(input(json!([
        {"id":1,"notes":[{"id":8},{"id":8},{"id":9},{},{"id":-1},false]},
        {"id":2,"notes":[{"id":9}]}, {"id":2,"notes":[{"id":10}]},
        {"id":"bad","notes":[{"id":11}]},
    ])));
    let before = allocation
        .candidate_snapshot(&authority)
        .unwrap()
        .high_water()
        .as_u64();
    let (owners, allocation) =
        reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
    let book = owners.note_owners().unwrap();
    assert_eq!(book.pools().len(), 4);
    assert_eq!(
        book.pools()[0]
            .entries()
            .iter()
            .map(ProjectNoteOwnerEntry::disposition)
            .collect::<Vec<_>>(),
        [
            ProjectOwnerDisposition::Ambiguous,
            ProjectOwnerDisposition::Ambiguous,
            ProjectOwnerDisposition::Unique,
            ProjectOwnerDisposition::MissingIdentity,
            ProjectOwnerDisposition::InvalidIdentity,
            ProjectOwnerDisposition::InvalidOwner,
        ]
    );
    let ProjectNoteOwnerResolution::Ambiguous(paths) = book
        .resolve(&owners, &allocation, &authority, key(1, 8))
        .unwrap()
    else {
        panic!("ambiguous");
    };
    assert_eq!(paths.len(), 2);
    assert!(
        matches!(book.resolve(&owners,&allocation,&authority,key(2,9)).unwrap(),ProjectNoteOwnerResolution::AmbiguousPattern(paths) if paths.len()==2)
    );
    assert_eq!(
        allocation
            .candidate_snapshot(&authority)
            .unwrap()
            .high_water()
            .as_u64(),
        before + 1
    );
    assert_eq!(authority.snapshot().high_water().as_u64(), 0);
}
#[test]
fn unavailable_note_pools_are_distinct_from_authored_empty_arrays() {
    let (owners, allocation, authority) = setup(input(json!([
        {"id":1}, {"id":2,"notes":null}, {"id":3,"notes":[]}, 12,
    ])));
    let before = allocation.candidate_snapshot(&authority).unwrap();
    let (owners, allocation) =
        reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
    let book = owners.note_owners().unwrap();
    assert_eq!(
        book.pools()
            .iter()
            .map(ProjectNoteOwnerPool::disposition)
            .collect::<Vec<_>>(),
        [
            ProjectPoolDisposition::MissingRequired,
            ProjectPoolDisposition::Invalid,
            ProjectPoolDisposition::Present,
            ProjectPoolDisposition::InvalidParent,
        ]
    );
    assert!(matches!(
        book.resolve(&owners, &allocation, &authority, key(1, 0))
            .unwrap(),
        ProjectNoteOwnerResolution::UnavailablePool(_)
    ));
    assert!(matches!(
        book.resolve(&owners, &allocation, &authority, key(3, 0))
            .unwrap(),
        ProjectNoteOwnerResolution::Undeclared
    ));
    assert!(matches!(
        book.resolve(&owners, &allocation, &authority, key(99, 0))
            .unwrap(),
        ProjectNoteOwnerResolution::Undeclared
    ));
    assert_eq!(allocation.candidate_snapshot(&authority).unwrap(), before);
}
#[test]
fn raw_limits_apply_before_invalid_parent_or_note_identity_filtering() {
    for patterns in [
        json!([{"id":"bad","notes":[{},{}]}]),
        json!([{"id":1,"notes":[{}]},{"id":1,"notes":[{}]}]),
    ] {
        let (owners, allocation, authority) = setup(input(patterns));
        let mut bounded = limits();
        bounded.notes = LegacyNoteCount::new(1);
        assert!(matches!(
            reserve_project_note_owners(owners, allocation, &authority, bounded),
            Err(ProjectNoteOwnerError::Limit)
        ));
        assert_eq!(authority.snapshot().high_water().as_u64(), 0);
    }
    let (owners, allocation, authority) = setup(input(
        json!([{"id":"bad","notes":[{"id":1,"a":2,"b":3,"c":4,"d":5}]}]),
    ));
    let mut bounded = limits();
    bounded.fields = SourceRecordFieldCount::new(4);
    assert!(matches!(
        reserve_project_note_owners(owners, allocation, &authority, bounded),
        Err(ProjectNoteOwnerError::Record(SourceRecordError::Limit))
    ));
    let (owners, allocation, authority) = setup(input(
        json!([{"id":"bad","notes":[{"id":1,"a":2,"b":3,"c":4}]}]),
    ));
    let before = allocation.candidate_snapshot(&authority).unwrap();
    let (owners, allocation) =
        reserve_project_note_owners(owners, allocation, &authority, bounded).unwrap();
    assert_eq!(owners.note_owners().unwrap().pools()[0].entries().len(), 1);
    assert_eq!(allocation.candidate_snapshot(&authority).unwrap(), before);
    let (owners, allocation, authority) = setup(input(json!([{"id":"bad","notes":[{},{}]}])));
    let mut bounded = limits();
    bounded.notes_per_pattern = LegacyNoteCount::new(1);
    assert!(matches!(
        reserve_project_note_owners(owners, allocation, &authority, bounded),
        Err(ProjectNoteOwnerError::Limit)
    ));
}
#[test]
fn foreign_source_sibling_batch_and_stale_authority_are_rejected_even_for_empty_pools() {
    for patterns in [json!([]), json!([{"id":1,"notes":[{"id":2}]}])] {
        let (owners, allocation, mut authority) = setup(input(patterns.clone()));
        let (sibling_owners, _, sibling_authority) = setup(input(patterns.clone()));
        let sibling = sibling_authority.begin();
        assert!(matches!(
            reserve_project_note_owners(sibling_owners, sibling, &sibling_authority, limits()),
            Err(ProjectNoteOwnerError::Reservation(
                ProjectReservationError::BatchContext
            ))
        ));
        let (owners, allocation) =
            reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
        let book = owners.note_owners().unwrap();
        let (other, _, _) = setup(input(patterns));
        assert!(!Arc::ptr_eq(
            owners.census().source(),
            other.census().source()
        ));
        assert!(matches!(
            book.resolve(&other, &allocation, &authority, key(1, 2)),
            Err(ProjectNoteOwnerError::Context)
        ));
        assert!(matches!(
            book.resolve(&owners, &authority.begin(), &authority, key(1, 2)),
            Err(ProjectNoteOwnerError::Context)
        ));
        authority.begin().commit(&mut authority).unwrap();
        assert!(matches!(
            book.resolve(&owners, &allocation, &authority, key(1, 2)),
            Err(ProjectNoteOwnerError::Reservation(
                ProjectReservationError::Allocation(AllocationError::StaleBatch)
            ))
        ));
        assert!(matches!(
            reserve_project_note_owners(owners, allocation, &authority, limits()),
            Err(ProjectNoteOwnerError::Reservation(
                ProjectReservationError::Allocation(AllocationError::StaleBatch)
            ))
        ));
    }
}

#[test]
fn note_reservations_are_single_assignment_even_when_no_note_ids_are_minted() {
    for patterns in [json!([]), json!([{"id":1,"notes":[{"id":2}]}])] {
        let (owners, allocation, authority) = setup(input(patterns));
        let (owners, allocation) =
            reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
        assert!(owners.note_owners().is_some());
        assert!(matches!(
            reserve_project_note_owners(owners, allocation, &authority, limits()),
            Err(ProjectNoteOwnerError::AlreadyReserved)
        ));
        assert_eq!(authority.snapshot().high_water().as_u64(), 0);
    }
}

#[test]
fn unavailable_parent_pattern_pools_remain_distinct_from_undeclared_pattern_ids() {
    for song in [
        None,
        Some(Value::Null),
        Some(json!({"tracks":[]})),
        Some(json!({"tracks":[],"patterns":null})),
    ] {
        let mut data = input(json!([]));
        data.as_object_mut().unwrap().remove("song");
        if let Some(song) = song {
            data["song"] = song;
        }
        let (owners, allocation, authority) = setup(data);
        let expected = owners
            .census()
            .pools()
            .find_map(|(kind, pool)| {
                (kind == ProjectOwnerKind::Pattern).then_some(pool.disposition())
            })
            .unwrap();
        let (owners, allocation) =
            reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
        let book = owners.note_owners().unwrap();
        assert!(book.pools().is_empty());
        let ProjectNoteOwnerResolution::UnavailablePatternPool(pool) = book
            .resolve(&owners, &allocation, &authority, key(1, 2))
            .unwrap()
        else {
            panic!("unavailable parent");
        };
        assert_eq!(pool.disposition(), expected);
    }
    let (owners, allocation, authority) = setup(input(json!([])));
    let (owners, allocation) =
        reserve_project_note_owners(owners, allocation, &authority, limits()).unwrap();
    assert!(matches!(
        owners
            .note_owners()
            .unwrap()
            .resolve(&owners, &allocation, &authority, key(1, 2))
            .unwrap(),
        ProjectNoteOwnerResolution::Undeclared
    ));
}
