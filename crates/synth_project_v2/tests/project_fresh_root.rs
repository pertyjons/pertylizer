//! Production conversion root: actual 12-TET, unpublished central allocation.
use synth_core::MidiNote;
use synth_project_v2::{
    assets::CanonicalAssets,
    conversion::project::prepare_fresh_project_root,
    identity::{PersistentId, ProjectNamespace, TrackId},
};

#[test]
fn fresh_root_has_twelve_degrees_and_correct_pitch_across_every_midi_key() {
    let root = prepare_fresh_project_root(ProjectNamespace::from_bytes([71; 16])).unwrap();
    let native = root
        .candidate
        .validate(&CanonicalAssets::default())
        .unwrap();
    assert_eq!(
        native.data().allocation.namespace(),
        ProjectNamespace::from_bytes([71; 16])
    );
    assert_eq!(native.data().tunings.len(), 1);
    assert_eq!(native.data().allocation.high_water().as_u64(), 4);
    let tuning = &native.data().tunings[0];
    let synth_project_v2::tuning::ScaleInterval::Cents { value: period } = tuning.scale().period()
    else {
        panic!("cents period")
    };
    assert_eq!(period.as_cents().as_f32(), 1200.0);
    assert_eq!(native.data().default_tuning, tuning.id());
    assert_eq!(tuning.scale().degrees().len(), 12);
    for (index, interval) in tuning.scale().degrees().iter().enumerate() {
        let synth_project_v2::tuning::ScaleInterval::Cents { value } = interval else {
            panic!("cents degree")
        };
        assert_eq!(
            value.as_cents().as_f32(),
            f32::from(u16::try_from(index).unwrap()) * 100.0
        );
    }
    assert_eq!(tuning.reference_key(), MidiNote::A4);
    assert_eq!(tuning.reference_frequency().as_hertz().as_f32(), 440.0);
    for key in 0_u8..128 {
        let note = MidiNote::new(key);
        assert_eq!(
            tuning.mapping().degree_at(note).as_i32(),
            i32::from(key) - 69
        );
        let actual = f64::from(tuning.frequency_at(note).unwrap().as_f32());
        let expected = 440.0 * 2_f64.powf((f64::from(key) - 69.0) / 12.0);
        assert!(
            (actual / expected - 1.0).abs() < 0.000_001,
            "key {key}: {actual} != {expected}"
        );
    }
    assert!(native.data().seed.is_none());
    assert!(native.data().editor.focused_instrument.is_none());
    assert!(native.data().instruments.is_empty());
    assert!(native.data().tracks.is_empty());
    assert!(native.data().patterns.is_empty());
}

#[test]
fn root_allocations_are_unique_and_the_original_uncommitted_batch_continues() {
    let mut root = prepare_fresh_project_root(ProjectNamespace::from_bytes([72; 16])).unwrap();
    let ids = [
        root.candidate.default_tuning.ordinal(),
        root.candidate.tunings[0].mapping().id().ordinal(),
        root.candidate.master.id.ordinal(),
        root.candidate.master.effects.id.ordinal(),
    ];
    assert_eq!(
        ids.into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        4
    );
    assert_eq!(root.authority.snapshot().high_water().as_u64(), 0);
    let next: TrackId = root.allocation.allocate().unwrap();
    assert!(ids.iter().all(|id| *id < next.ordinal()));
    root.candidate.allocation = root.allocation.candidate_snapshot(&root.authority).unwrap();
    assert_eq!(root.authority.snapshot().high_water().as_u64(), 0);
    let native = root
        .candidate
        .validate(&CanonicalAssets::default())
        .unwrap();
    assert_eq!(
        native.data().allocation.high_water().as_u64(),
        next.ordinal().as_u64()
    );
    root.allocation.commit(&mut root.authority).unwrap();
    assert_eq!(root.authority.snapshot(), &native.data().allocation);
}

#[test]
fn source_owner_reservation_continues_the_root_batch_without_reusing_root_ids() {
    use std::sync::Arc;
    use synth_project_v2::{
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
        format::FormatReadLimits,
        json::CanonicalJsonDepth,
    };
    let mut root = prepare_fresh_project_root(ProjectNamespace::from_bytes([73; 16])).unwrap();
    let original_floor = root.candidate.allocation.high_water();
    let capture = Arc::new(SourceCapture::plain(br#"{"file_type":"project","version":"1.1","instruments":[{"id":0}],"song":{"tracks":[],"patterns":[]}}"#, CaptureLimits {
        members: SourceMemberCount::new(1), names: SourceNameBytes::new(100), payload: SourcePayloadBytes::new(10_000),
        values: JsonValueCount::new(1000), pointers: JsonPointerBytes::new(10_000), depth: CanonicalJsonDepth::MAX, primary: FormatReadLimits::DEFAULT,
    }).unwrap());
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
