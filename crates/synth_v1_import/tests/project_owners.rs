//! Provisional owner IDs, allocation provenance and atomic reservation failure.
use std::{collections::BTreeSet, sync::Arc};
use synth_core::InstrumentId as SourceInstrument;
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    identity::{AllocationError, AllocationState, NodeId, PersistentId, ProjectNamespace},
    identity_table::EntityIdentity,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyTrackCount, LegacyTrackKey,
                song::{LegacySectionCount, timeline::LegacyPatternCount},
            },
        },
        saved_mod_pool::LegacyModGraphCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{project::*, source::*},
};
fn census(fields: &str) -> ProjectOwnerCensus {
    let source = Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"1.1",{fields}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(10_000),
                pointer_bytes: JsonPointerBytes::new(1_000_000),
            },
        )
        .unwrap(),
    );
    ProjectOwnerCensus::capture(
        source,
        ProjectCensusLimits {
            instruments: LegacyInstrumentCount::new(100),
            tracks: LegacyTrackCount::new(100),
            patterns: LegacyPatternCount::new(100),
            returns: LegacyReturnCount::new(100),
            sections: LegacySectionCount::new(100),
            note_graphs: LegacyNotePoolGraphCount::new(100),
            mod_graphs: LegacyModGraphCount::new(100),
            total: ProjectOwnerCount::new(700),
        },
    )
    .unwrap()
}
fn authority() -> AllocationAuthority {
    AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([41; 16])))
}
fn instrument() -> ProjectOwnerCensus {
    census(r#""instruments":[{"id":0}],"song":{"patterns":[],"tracks":[]}"#)
}
fn identities(owner: ReservedProjectOwner) -> Vec<EntityIdentity> {
    match owner {
        ReservedProjectOwner::Instrument(owner) => vec![
            EntityIdentity::of(owner.instrument()),
            EntityIdentity::of(owner.patch()),
            EntityIdentity::of(owner.channel()),
            EntityIdentity::of(owner.graphs().voice()),
            EntityIdentity::of(owner.graphs().effects()),
        ],
        ReservedProjectOwner::ReturnBus(owner) => vec![
            EntityIdentity::of(owner.bus()),
            EntityIdentity::of(owner.effects()),
        ],
        ReservedProjectOwner::Track(id) => vec![EntityIdentity::of(id)],
        ReservedProjectOwner::Pattern(id) => vec![EntityIdentity::of(id)],
        ReservedProjectOwner::Section(id) => vec![EntityIdentity::of(id)],
        ReservedProjectOwner::NoteGraph(id) | ReservedProjectOwner::ModGraph(id) => {
            vec![EntityIdentity::of(id)]
        }
    }
}
#[test]
fn all_domains_reserve_distinct_typed_owners_in_one_batch_without_committing() {
    let mut authority = authority();
    let mut initial = authority.begin();
    let marker: NodeId = initial.allocate().unwrap();
    initial.commit(&mut authority).unwrap();
    let before = authority.snapshot().clone();
    let raw = census(
        r#""instruments":[{"id":18446744073709551615}],"song":{"tracks":[{"id":1}],"patterns":[{"id":1,"next_note_id":18446744073709551615}],"return_busses":[{"id":1}],"sections":[{"id":1}],"note_graphs":[{"id":1}],"mod_graphs":[{"id":1}],"next_track_id":65535,"next_pattern_id":4294967295}"#,
    );
    let reservation = reserve_project_owners(raw, authority.begin(), &authority).unwrap();
    let owners = reservation.owners();
    let mut ordinals = BTreeSet::new();
    for (kind, pool) in owners.census().pools() {
        let key = pool.entries()[0].key().unwrap();
        let ReservedOwnerResolution::Reserved(target) = owners
            .resolve(
                owners.census().source(),
                reservation.allocation_batch(),
                &authority,
                key,
            )
            .unwrap()
        else {
            panic!("reserved owner")
        };
        assert_eq!(target.kind(), kind);
        for identity in identities(*target) {
            assert!(identity.ordinal() > marker.ordinal());
            assert!(ordinals.insert(identity.ordinal()));
            assert!(identity.ordinal().as_u64() <= owners.allocation().high_water().as_u64());
        }
    }
    assert_eq!(ordinals.len(), 12);
    assert_eq!(
        owners.allocation().high_water().as_u64(),
        before.high_water().as_u64() + 12
    );
    assert_eq!(authority.snapshot(), &before);
}
#[test]
fn ambiguous_invalid_absent_and_unreadable_owners_do_not_acquire_targets() {
    let authority = authority();
    let raw = census(
        r#""instruments":[{"id":1},{"id":1},{},{"id":8},null,{"id":-1}],"song":{"tracks":[{"id":2},{"id":2},{"id":3}]}"#,
    );
    let reservation = reserve_project_owners(raw, authority.begin(), &authority).unwrap();
    let owners = reservation.owners();
    assert_eq!(owners.allocation().high_water().as_u64(), 6);
    assert_eq!(
        owners
            .census()
            .pools()
            .find(|(kind, _)| *kind == ProjectOwnerKind::Instrument)
            .unwrap()
            .1
            .entries()
            .len(),
        6
    );
    let resolve = |key| {
        owners
            .resolve(
                owners.census().source(),
                reservation.allocation_batch(),
                &authority,
                key,
            )
            .unwrap()
    };
    assert!(
        matches!(resolve(ProjectOwnerKey::Instrument(SourceInstrument::new(1))), ReservedOwnerResolution::Ambiguous(paths) if paths.len()==2)
    );
    assert!(
        matches!(resolve(ProjectOwnerKey::Track(LegacyTrackKey::new(2))), ReservedOwnerResolution::Ambiguous(paths) if paths.len()==2)
    );
    assert!(matches!(
        resolve(ProjectOwnerKey::Track(LegacyTrackKey::new(99))),
        ReservedOwnerResolution::Undeclared
    ));
    for (kind, pool) in owners.census().pools() {
        if kind == ProjectOwnerKind::Pattern {
            assert_eq!(pool.disposition(), ProjectPoolDisposition::MissingRequired);
        }
    }
    let absent = owners
        .census()
        .pools()
        .find(|(kind, _)| *kind == ProjectOwnerKind::Section)
        .unwrap()
        .1;
    assert_eq!(absent.disposition(), ProjectPoolDisposition::Absent);
    let pattern = ProjectOwnerKey::Pattern(synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyPatternKey::new(0));
    let section = ProjectOwnerKey::Section(synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::LegacySectionKey::new(0));
    assert!(matches!(
        resolve(pattern),
        ReservedOwnerResolution::UnavailablePool(_)
    ));
    assert!(matches!(
        resolve(section),
        ReservedOwnerResolution::AbsentPool(_)
    ));
}
#[test]
fn lookup_requires_source_and_original_batch_but_accepts_later_staging() {
    let authority = authority();
    let foreign_source = instrument();
    let (owners, mut batch) = reserve_project_owners(instrument(), authority.begin(), &authority)
        .unwrap()
        .into_parts();
    let key = ProjectOwnerKey::Instrument(SourceInstrument::FIRST);
    assert!(matches!(
        owners.resolve(foreign_source.source(), &batch, &authority, key),
        Err(ProjectReservationError::Census(
            ProjectCensusError::SourceContext
        ))
    ));
    let mut sibling = authority.begin();
    for _ in 0..5 {
        let _id: NodeId = sibling.allocate().unwrap();
    }
    assert_eq!(
        sibling.candidate_snapshot(&authority).unwrap(),
        *owners.allocation()
    );
    assert!(matches!(
        owners.resolve(owners.census().source(), &sibling, &authority, key),
        Err(ProjectReservationError::BatchContext)
    ));
    let foreign =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([42; 16])));
    let foreign_batch = foreign.begin();
    assert!(matches!(
        owners.resolve(owners.census().source(), &foreign_batch, &foreign, key),
        Err(ProjectReservationError::BatchContext)
    ));
    assert!(matches!(
        owners.resolve(owners.census().source(), &batch, &foreign, key),
        Err(ProjectReservationError::Allocation(
            AllocationError::StaleBatch
        ))
    ));
    let _later: NodeId = batch.allocate().unwrap();
    assert!(matches!(
        owners
            .resolve(owners.census().source(), &batch, &authority, key)
            .unwrap(),
        ReservedOwnerResolution::Reserved(_)
    ));
    drop(batch);
    assert!(matches!(
        owners.resolve(owners.census().source(), &sibling, &authority, key),
        Err(ProjectReservationError::BatchContext)
    ));
    let mut after_drop = authority.begin();
    for _ in 0..5 {
        let _id: NodeId = after_drop.allocate().unwrap();
    }
    assert_eq!(
        after_drop.candidate_snapshot(&authority).unwrap(),
        *owners.allocation()
    );
    assert!(matches!(
        owners.resolve(owners.census().source(), &after_drop, &authority, key),
        Err(ProjectReservationError::BatchContext)
    ));
}
#[test]
fn restore_and_unrelated_commits_invalidate_retained_batch_lookups() {
    for restore in [true, false] {
        let mut authority = authority();
        let (owners, batch) = reserve_project_owners(instrument(), authority.begin(), &authority)
            .unwrap()
            .into_parts();
        if restore {
            let state = authority.snapshot().clone();
            authority.restore(&state).unwrap();
        } else {
            let mut unrelated = authority.begin();
            for _ in 0..5 {
                let _id: NodeId = unrelated.allocate().unwrap();
            }
            unrelated.commit(&mut authority).unwrap();
            assert_eq!(authority.snapshot(), owners.allocation());
        }
        assert!(matches!(
            owners.resolve(
                owners.census().source(),
                &batch,
                &authority,
                ProjectOwnerKey::Instrument(SourceInstrument::FIRST)
            ),
            Err(ProjectReservationError::Allocation(
                AllocationError::StaleBatch
            ))
        ));
    }
}
#[test]
fn stale_preflight_precedes_exhaustion_and_failed_batches_cannot_succeed() {
    let state: AllocationState = serde_json::from_value(
        serde_json::json!({"namespace":"29".repeat(16),"high_water":(u64::MAX-3).to_string()}),
    )
    .unwrap();
    let mut authority = AllocationAuthority::open(state);
    let stale = authority.begin();
    let unchanged = authority.snapshot().clone();
    authority.restore(&unchanged).unwrap();
    assert!(matches!(
        reserve_project_owners(instrument(), stale, &authority),
        Err(ProjectReservationError::Allocation(
            AllocationError::StaleBatch
        ))
    ));
    assert_eq!(authority.snapshot(), &unchanged);
    let foreign = AllocationAuthority::open(unchanged);
    assert!(matches!(
        reserve_project_owners(instrument(), authority.begin(), &foreign),
        Err(ProjectReservationError::Allocation(
            AllocationError::StaleBatch
        ))
    ));
    let state: AllocationState = serde_json::from_value(
        serde_json::json!({"namespace":"29".repeat(16),"high_water":u64::MAX.to_string()}),
    )
    .unwrap();
    let exhausted = AllocationAuthority::open(state.clone());
    let mut failed = exhausted.begin();
    assert!(matches!(
        failed.allocate::<NodeId>(),
        Err(AllocationError::Exhausted)
    ));
    assert!(matches!(
        reserve_project_owners(
            census(r#""instruments":[],"song":{"patterns":[],"tracks":[]}"#),
            failed,
            &exhausted
        ),
        Err(ProjectReservationError::Allocation(
            AllocationError::AbortedBatch
        ))
    ));
    assert_eq!(exhausted.snapshot(), &state);
}
#[test]
fn exhaustion_inside_an_owned_instrument_returns_no_partial_book_or_committed_floor() {
    let state: AllocationState = serde_json::from_value(
        serde_json::json!({"namespace":"29".repeat(16),"high_water":(u64::MAX-3).to_string()}),
    )
    .unwrap();
    let authority = AllocationAuthority::open(state.clone());
    assert!(matches!(
        reserve_project_owners(instrument(), authority.begin(), &authority),
        Err(ProjectReservationError::Allocation(
            AllocationError::Exhausted
        ))
    ));
    assert_eq!(authority.snapshot(), &state);
}
