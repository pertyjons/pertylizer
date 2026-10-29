use super::*;
use crate::{host, sample_map_fixture};
use synth_project_v2::{
    assets::{CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate},
    authoring::{
        AllocationAuthority,
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    identity::{SampleId, SampleMapId, SampleZoneId},
    sampling::{SampleAsset, SampleMap as AuthoredMap, SampleZone as AuthoredZone, SamplingData},
};
fn fixture(channels: u32) -> (ProjectSnapshot, SamplerDefinition, SamplerDefinition) {
    let (mut data, mut assets) = sample_map_fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let sample = &data.sampling.samples()[0];
    let map = &data.sampling.maps()[0];
    let pcm = assets
        .insert(
            CanonicalAsset::from_pcm(
                PcmShape::new(
                    SourceSampleRate::try_from(synth_core::audio::DeviceSampleRate::CD_QUALITY)
                        .unwrap(),
                    SourceChannelCount::try_from(channels).unwrap(),
                    SourceFrameCount::try_from(8).unwrap(),
                ),
                &vec![0.375; usize::try_from(channels * 8).unwrap()],
            )
            .unwrap(),
        )
        .unwrap();
    let second = SampleAsset::new(
        batch.allocate::<SampleId>().unwrap(),
        "Second PCM".into(),
        "Bank transaction".into(),
        pcm,
        sample.defaults(),
        sample.source().clone(),
    );
    let map2 = AuthoredMap::new(
        batch.allocate::<SampleMapId>().unwrap(),
        "Second map".into(),
        map.selection(),
        vec![AuthoredZone::new(
            batch.allocate::<SampleZoneId>().unwrap(),
            second.id(),
            map.zones()[0].settings(),
        )],
    )
    .unwrap();
    let second_map = map2.id();
    data.sampling =
        SamplingData::new(vec![sample.clone(), second], vec![map.clone(), map2]).unwrap();
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let owner = registry
        .open_with(data, assets, |bytes| {
            bytes.fill(41);
            Ok(())
        })
        .unwrap();
    let snapshot = owner.snapshot();
    let first = crate::node(&snapshot).clone();
    let mut second = first.clone();
    second.map = second_map;
    (snapshot, first, second)
}
fn compare(bank: &SamplerResourceBank, old: &original::OriginalSamplerResourceBank) {
    assert_eq!(bank.used(), old.used());
    assert_eq!(bank.samples(), old.samples());
    assert_eq!(bank.assets, old.cache_records().collect::<Vec<_>>());
}
#[test]
fn bank_quotes_arrays_and_pcm_overlap_match_allocator_for_cold_warm_and_successive_assets() {
    for channels in [1, 2] {
        let (snapshot, first, second) = fixture(channels);
        let tuning = &snapshot.document().data().tunings[0];
        let mut bank = SamplerResourceBank::new(&snapshot, PreparedBytes::measured(1024));
        let mut old =
            original::OriginalSamplerResourceBank::new(&snapshot, PreparedBytes::measured(1024));
        let info = allocation_counter::measure(|| {
            let _bank = SamplerResourceBank::new(&snapshot, PreparedBytes::measured(1024));
        });
        assert_eq!(info.count_total, 0);
        for node in [&first, &first, &second, &second, &first] {
            let mut quote = None;
            let info =
                allocation_counter::measure(|| quote = Some(bank.storage_quote(node).unwrap()));
            assert_eq!(info.count_total, 0);
            let quote = quote.unwrap();
            assert_eq!(quote.bank_entries().get(), 2);
            assert_eq!(quote.zone_entries().get(), 1);
            assert_eq!(
                quote.inherited_bank_backing(),
                bank.storage_backing_bytes().unwrap()
            );
            assert!(quote.source_lease_backing_bound().get() > 0);
            assert!(quote.new_pcm_backing_bound().get() > 0);
            assert!(quote.scalar_staging_backing_bound().get() > 0);
            let mut arrays = None;
            let info = allocation_counter::measure(|| {
                arrays = Some((
                    storage::reserve::<PreparedSample>(quote.bank_entries(), "bank").unwrap(),
                    storage::reserve::<(AssetId, SampleRef)>(quote.bank_entries(), "cache")
                        .unwrap(),
                    storage::reserve::<(AssetId, SampleRef)>(quote.zone_entries(), "staged")
                        .unwrap(),
                    storage::reserve::<synth_project_v2::assets::CanonicalAssetLease>(
                        quote.zone_entries(),
                        "leases",
                    )
                    .unwrap(),
                    storage::reserve::<SampleZone>(quote.zone_entries(), "zones").unwrap(),
                    storage::reserve::<PreparedSample>(quote.zone_entries(), "decoded").unwrap(),
                ))
            });
            assert_eq!(info.bytes_max, quote.array_backing_bound().get());
            assert_eq!(
                u64::try_from(info.bytes_current).unwrap(),
                quote.array_backing_bound().get()
            );
            drop(arrays);
            let before = bank.storage_backing_bytes().unwrap();
            let mut content = None;
            let info = allocation_counter::measure(|| {
                content = Some(bank.prepare(node, tuning, host()).unwrap())
            });
            let content = content.unwrap();
            let expected = old.prepare(node, tuning, host()).unwrap();
            compare(&bank, &old);
            assert_eq!(content.map, expected.map);
            assert_eq!(content.kind, expected.kind);
            assert_eq!(content.tuning, expected.tuning);
            assert_eq!(
                (
                    content.requirements.zones(),
                    content.requirements.work(),
                    content.requirements.scratch(),
                    content.requirements.prepared()
                ),
                (
                    expected.requirements.zones(),
                    expected.requirements.work(),
                    expected.requirements.scratch(),
                    expected.requirements.prepared()
                )
            );
            let retained = storage::add(
                bank.storage_backing_bytes().unwrap(),
                content.map_backing_bytes().unwrap(),
            )
            .unwrap();
            assert!(info.bytes_max + before.get() <= quote.construction_backing_bound().get());
            assert_eq!(
                info.bytes_current + i64::try_from(before.get()).unwrap(),
                i64::try_from(retained.get()).unwrap()
            );
            assert!(retained.get() <= quote.retained_backing_bound().get());
            assert_eq!(bank.samples.capacity(), 2);
            assert_eq!(bank.assets.capacity(), 2);
        }
    }
}
#[test]
fn every_fallible_bank_path_and_semantic_refusal_preserves_cache_capacities_and_payload() {
    let (snapshot, first, second) = fixture(1);
    let tuning = &snapshot.document().data().tunings[0];
    for warm in [false, true] {
        for after in 0..7 {
            let mut bank = SamplerResourceBank::new(&snapshot, PreparedBytes::measured(1024));
            if warm {
                let _content = bank.prepare(&first, tuning, host()).unwrap();
            }
            let node = if warm { &second } else { &first };
            let old_samples = bank.samples.clone();
            let old_assets = bank.assets.clone();
            let old_used = bank.used;
            let old_caps = (bank.samples.capacity(), bank.assets.capacity());
            let info = allocation_counter::measure(|| {
                assert!(matches!(
                    storage::faults::after(after, || bank.prepare(node, tuning, host())),
                    Err(BridgeError::Allocation { .. })
                ))
            });
            assert_eq!(info.bytes_current, 0);
            assert_eq!(bank.samples, old_samples);
            assert_eq!(bank.assets, old_assets);
            assert_eq!(bank.used, old_used);
            assert_eq!((bank.samples.capacity(), bank.assets.capacity()), old_caps);
        }
        let mut bank = SamplerResourceBank::new(&snapshot, PreparedBytes::measured(1024));
        let mut old =
            original::OriginalSamplerResourceBank::new(&snapshot, PreparedBytes::measured(1024));
        if warm {
            let _a = bank.prepare(&first, tuning, host()).unwrap();
            let _b = old.prepare(&first, tuning, host()).unwrap();
        }
        let mut bad = if warm { second.clone() } else { first.clone() };
        bad.direction = synth_core::params::PlayDirection::Reverse;
        let before = bank.storage_backing_bytes().unwrap();
        let mut error = None;
        let info = allocation_counter::measure(|| {
            error = Some(bank.prepare(&bad, tuning, host()).unwrap_err())
        });
        let expected = old.prepare(&bad, tuning, host()).unwrap_err();
        assert_eq!(error.unwrap().to_string(), expected.to_string());
        assert_eq!(info.bytes_current, 0);
        assert_eq!(bank.storage_backing_bytes().unwrap(), before);
        compare(&bank, &old);
    }
    let mut bank = SamplerResourceBank::new(&snapshot, PreparedBytes::measured(31));
    let mut old =
        original::OriginalSamplerResourceBank::new(&snapshot, PreparedBytes::measured(31));
    assert_eq!(
        bank.prepare(&first, tuning, host())
            .unwrap_err()
            .to_string(),
        old.prepare(&first, tuning, host()).unwrap_err().to_string()
    );
    compare(&bank, &old);
}
#[test]
fn bounded_cache_order_grants_and_full_refusals_do_not_grow_or_leak() {
    let (snapshot, first, second) = fixture(1);
    let a = first.map.as_u64();
    let b = second.map.as_u64();
    assert_ne!(a, b);
    let ids: Vec<_> = snapshot
        .document()
        .data()
        .sampling
        .samples()
        .iter()
        .map(|s| s.pcm())
        .collect();
    let mut cache = storage::reserve(SamplerBankEntries::new(2), "cache").unwrap();
    storage::insert(&mut cache, ids[1], SampleRef::new(1), "cache").unwrap();
    storage::insert(&mut cache, ids[0], SampleRef::new(0), "cache").unwrap();
    assert_eq!(storage::get(&cache, ids[0]), Some(SampleRef::new(0)));
    let mut full = storage::reserve(SamplerBankEntries::new(1), "full").unwrap();
    storage::insert(&mut full, ids[0], SampleRef::new(0), "full").unwrap();
    let info = allocation_counter::measure(|| {
        assert!(matches!(
            storage::insert(&mut full, ids[1], SampleRef::new(1), "full"),
            Err(BridgeError::Capacity("full"))
        ))
    });
    assert_eq!(info.count_total, 0);
    assert_eq!(full, [(ids[0], SampleRef::new(0))]);
    let info = allocation_counter::measure(|| {
        assert!(matches!(
            storage::reserve_with::<u64>(SamplerBankEntries::new(1), "excess", |out, n| out
                .try_reserve_exact(n + 1)),
            Err(BridgeError::Capacity("excess"))
        ))
    });
    assert_eq!(info.bytes_current, 0);
    assert!(storage::bytes::<PreparedSample>(SamplerBankEntries::new(usize::MAX)).is_err());
}
#[test]
fn aliased_definitions_reuse_pcm_with_metadata_only_warm_preparation() {
    let (snapshot, first, second) = fixture(1);
    let mut data = snapshot.document().candidate();
    let first_sample = &data.sampling.samples()[0];
    let second_sample = &data.sampling.samples()[1];
    let alias = SampleAsset::new(
        second_sample.id(),
        second_sample.name().into(),
        second_sample.description().into(),
        first_sample.pcm(),
        second_sample.defaults(),
        second_sample.source().clone(),
    );
    data.sampling = SamplingData::new(
        vec![first_sample.clone(), alias],
        data.sampling.maps().to_vec(),
    )
    .unwrap();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let owner = registry
        .open_with(data, snapshot.assets().clone(), |bytes| {
            bytes.fill(43);
            Ok(())
        })
        .unwrap();
    let snapshot = owner.snapshot();
    let tuning = &snapshot.document().data().tunings[0];
    let mut bank = SamplerResourceBank::new(&snapshot, PreparedBytes::measured(32));
    let mut old =
        original::OriginalSamplerResourceBank::new(&snapshot, PreparedBytes::measured(32));
    let _a = bank.prepare(&first, tuning, host()).unwrap();
    let _b = old.prepare(&first, tuning, host()).unwrap();
    let retained = bank.samples()[0].clone();
    let mut content = None;
    let info = allocation_counter::measure(|| {
        content = Some(bank.prepare(&second, tuning, host()).unwrap())
    });
    let content = content.unwrap();
    let expected = old.prepare(&second, tuning, host()).unwrap();
    compare(&bank, &old);
    assert_eq!(content.map, expected.map);
    assert_eq!(bank.samples().len(), 1);
    assert_eq!(bank.used(), PreparedBytes::measured(32));
    assert_eq!(content.map.zones()[0].sample(), SampleRef::new(0));
    assert!(std::ptr::eq(retained.frames(), bank.samples()[0].frames()));
    let entries = SamplerBankEntries::new(1);
    let metadata = storage::add(
        storage::add(
            storage::bytes::<(AssetId, SampleRef)>(entries).unwrap(),
            storage::bytes::<synth_project_v2::assets::CanonicalAssetLease>(entries).unwrap(),
        )
        .unwrap(),
        content.map_backing_bytes().unwrap(),
    )
    .unwrap();
    assert!(info.bytes_max <= metadata.get());
    assert!(info.count_total <= 3);
}
