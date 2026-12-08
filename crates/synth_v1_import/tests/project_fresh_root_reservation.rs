//! V1 source-owner reservation continues a native fresh project root's allocation batch.
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::save::prepare_fresh_project_root,
    format::FormatReadLimits,
    identity::{PersistentId, ProjectNamespace},
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyTrackCount,
                song::{LegacySectionCount, timeline::LegacyPatternCount},
            },
        },
        saved_mod_pool::LegacyModGraphCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{project::*, source::*},
};

#[test]
fn source_owner_reservation_continues_the_root_batch_without_reusing_root_ids() {
    let mut root = prepare_fresh_project_root(ProjectNamespace::from_bytes([73; 16])).unwrap();
    let original_floor = root.candidate.allocation.high_water();
    let capture = Arc::new(
        SourceCapture::plain(
            br#"{"file_type":"project","version":"1.1","instruments":[{"id":0}],"song":{"tracks":[],"patterns":[]}}"#,
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(10_000),
                values: JsonValueCount::new(1000),
                pointers: JsonPointerBytes::new(10_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    );
    let census = ProjectOwnerCensus::capture(
        capture.primary().clone(),
        ProjectCensusLimits {
            instruments: LegacyInstrumentCount::new(1),
            tracks: LegacyTrackCount::new(0),
            patterns: LegacyPatternCount::new(0),
            returns: LegacyReturnCount::new(0),
            sections: LegacySectionCount::new(0),
            note_graphs: LegacyNotePoolGraphCount::new(0),
            mod_graphs: LegacyModGraphCount::new(0),
            total: ProjectOwnerCount::new(1),
        },
    )
    .unwrap();
    let (owners, batch) = reserve_project_owners(census, root.allocation, &root.authority)
        .unwrap()
        .into_parts();
    let key = ProjectOwnerKey::Instrument(synth_core::InstrumentId::new(0));
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = owners
        .resolve(capture.primary(), &batch, &root.authority, key)
        .unwrap()
    else {
        panic!("reserved instrument")
    };
    for id in [
        owner.instrument().ordinal(),
        owner.patch().ordinal(),
        owner.channel().ordinal(),
        owner.graphs().voice().ordinal(),
        owner.graphs().effects().ordinal(),
    ] {
        assert!(id.as_u64() > original_floor.as_u64());
    }
    assert!(
        owners
            .resolve(
                capture.primary(),
                &root.authority.begin(),
                &root.authority,
                key
            )
            .is_err()
    );
    root.candidate.allocation = batch.candidate_snapshot(&root.authority).unwrap();
    assert_eq!(
        root.candidate.allocation.high_water().as_u64(),
        original_floor.as_u64() + 5
    );
    assert_eq!(root.authority.snapshot().high_water().as_u64(), 0);
    let native = root
        .candidate
        .validate(&CanonicalAssets::default())
        .unwrap();
    assert_eq!(
        native.data().allocation.namespace(),
        root.authority.snapshot().namespace()
    );
}
