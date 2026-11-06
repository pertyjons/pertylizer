//! Captured canonical one/two-zone maps rendered by the common Core player.
#[path = "support/note_rack_fixture.rs"]
mod canonical_fixture;
#[path = "support/history_owner_conformance.rs"]
mod history_owner_conformance;
#[path = "support/sample_map_fixture.rs"]
mod sample_map_fixture;
#[path = "support/sampler_core_bridge.rs"]
mod sampler_core_bridge;
use synth_core::MidiNote;
use synth_engine_v2::{
    compile::{RenderConfig, compile},
    profile::HostProfile,
    publish::PublicationArbiter,
    quantities::{ChannelLayout, KeyIdentity, NoteVelocity, PreparedBytes, SampleRate},
    render::AudioBlockMut,
    schedule::{AdmittedCompiledStream, CompiledEventScheduler, CompiledPayload, PlanEvent},
    stream::StreamControl,
    time::{FrameCount, PlanPosition, QUANTUM_FRAMES, SampleTime, StreamAnchor},
};
use synth_project_v2::{
    authoring::{
        AllocationAuthority,
        revision::{OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot},
    },
    graph::{NodeDefinition, SamplerDefinition},
    sampling::{
        KeyRange, SampleFrame, SampleMap, SampleRegion, SampleZone, SampleZoneSettings,
        SamplingData,
    },
};
fn node(snapshot: &ProjectSnapshot) -> &SamplerDefinition {
    let NodeDefinition::Sampler(node) =
        &snapshot.document().data().master.effects.nodes[0].definition
    else {
        panic!("sampler fixture")
    };
    node
}
fn host() -> HostProfile {
    HostProfile::harness(
        SampleRate::new(44_100.0).unwrap(),
        FrameCount::new(256),
        ChannelLayout::Mono,
    )
    .unwrap()
}
fn settings(original: SampleZoneSettings, key: u8, start: u64) -> SampleZoneSettings {
    SampleZoneSettings::new(
        KeyRange::new(MidiNote::new(key), MidiNote::new(key)).unwrap(),
        original.velocities(),
        MidiNote::new(key),
        original.fine_tune(),
        SampleRegion::new(SampleFrame::new(start), original.region().end()).unwrap(),
        None,
        original.gain(),
    )
    .unwrap()
}
fn render(snapshot: &ProjectSnapshot, keys: &[u8]) -> Vec<f32> {
    let data = snapshot.document().data();
    let (ir, host) = sampler_core_bridge::lower(
        snapshot,
        node(snapshot),
        &data.tunings[0],
        host(),
        PreparedBytes::measured(32),
    )
    .unwrap();
    let plan = compile(&ir, &RenderConfig::new(host)).into_plan().unwrap();
    assert_eq!(plan.prepared_sampler_maps()[0].zones().len(), keys.len());
    assert_eq!(
        plan.prepared_samples().len(),
        1,
        "shared canonical PCM is prepared once"
    );
    let slot = plan
        .resolve_note(synth_engine_v2::ir::NodeId::new(2))
        .unwrap();
    let events: Vec<_> = keys
        .iter()
        .enumerate()
        .flat_map(|(index, key)| {
            let at = u64::try_from(index).unwrap() * 16;
            [
                PlanEvent::new(
                    PlanPosition::new(at),
                    CompiledPayload::NoteOn {
                        slot,
                        key: KeyIdentity::new(*key).unwrap(),
                        velocity: NoteVelocity::FULL,
                    },
                ),
                PlanEvent::new(
                    PlanPosition::new(at + 8),
                    CompiledPayload::NoteOff {
                        slot,
                        key: KeyIdentity::new(*key).unwrap(),
                    },
                ),
            ]
        })
        .collect();
    let stream = AdmittedCompiledStream::admit(&plan, &events).unwrap();
    let (mut control, mut renderer) = StreamControl::open(
        plan,
        StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
    )
    .unwrap();
    let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
    let mut arbiter = PublicationArbiter::prepare(&host).unwrap();
    let mut samples = vec![0.0; 3 * QUANTUM_FRAMES as usize];
    let block = AudioBlockMut::new(
        &mut samples,
        3 * QUANTUM_FRAMES as usize,
        ChannelLayout::Mono,
    )
    .unwrap();
    scheduler
        .render(&mut renderer, &mut arbiter, block)
        .unwrap();
    samples.split_off(QUANTUM_FRAMES as usize)
}
#[test]
fn the_same_captured_map_grows_one_to_two_zones_and_renders_both_without_new_player_types() {
    let (mut data, assets) = sample_map_fixture::fixture();
    let map = &data.sampling.maps()[0];
    let original = map.zones()[0];
    let first = SampleZone::new(
        original.id(),
        original.sample(),
        settings(original.settings(), 69, 0),
    );
    data.sampling = SamplingData::new(
        data.sampling.samples().to_vec(),
        vec![SampleMap::new(map.id(), map.name().into(), map.selection(), vec![first]).unwrap()],
    )
    .unwrap();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let mut owner = registry
        .open_with(data, assets, |bytes| {
            bytes.fill(89);
            Ok(())
        })
        .unwrap();
    let before = owner.snapshot();
    let pcm = [0.125, -0.25, 0.5, -0.75, 0.0, 0.25, -0.5, 1.0];
    assert_eq!(&render(&before, &[69])[..8], &pcm);
    let mut candidate = before.document().candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let second = SampleZone::new(
        batch.allocate().unwrap(),
        first.sample(),
        settings(first.settings(), 70, 2),
    );
    let map = &candidate.sampling.maps()[0];
    candidate.sampling = SamplingData::new(
        candidate.sampling.samples().to_vec(),
        vec![
            SampleMap::new(
                map.id(),
                map.name().into(),
                map.selection(),
                vec![first, second],
            )
            .unwrap(),
        ],
    )
    .unwrap();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let prepared = owner
        .prepare(
            before.revision().expected(),
            candidate,
            before.assets().clone(),
        )
        .unwrap();
    let after = owner.commit(prepared).unwrap().snapshot().clone();
    assert_eq!(
        before.document().data().master,
        after.document().data().master
    );
    assert_eq!(
        before.document().data().editor,
        after.document().data().editor
    );
    assert_eq!(
        before.document().data().sampling.maps()[0].id(),
        after.document().data().sampling.maps()[0].id()
    );
    let output = render(&after, &[69, 70]);
    assert_eq!(&output[..8], &pcm);
    assert_eq!(&output[16..22], &pcm[2..]);
    assert!(output[22..].iter().all(|value| *value == 0.0));
    // The old immutable capture remains usable after the authored edit commits.
    assert_eq!(&render(&before, &[69])[..8], &pcm);
}
#[test]
fn bridge_refuses_before_decode_when_pcm_budget_or_supported_cents_fail() {
    let (data, assets) = sample_map_fixture::fixture();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let owner = registry
        .open_with(data, assets, |bytes| {
            bytes.fill(90);
            Ok(())
        })
        .unwrap();
    let snapshot = owner.snapshot();
    let tuning = &snapshot.document().data().tunings[0];
    let mut sampler = node(&snapshot).clone();
    let error = sampler_core_bridge::lower(
        &snapshot,
        &sampler,
        tuning,
        host(),
        PreparedBytes::measured(31),
    )
    .unwrap_err();
    assert!(error.to_string().contains("PCM decode budget"));
    sampler.fine_tune =
        synth_project_v2::values::AuthoredCents::try_from(synth_core::Cents::new(12_001.0))
            .unwrap();
    let error = sampler_core_bridge::lower(
        &snapshot,
        &sampler,
        tuning,
        host(),
        PreparedBytes::measured(32),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("node fine tuning outside Core domain")
    );
}

#[test]
fn captured_pcm_bank_reuses_unique_audio_and_refuses_foreign_source_rates() {
    let (data, assets) = sample_map_fixture::fixture();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let owner = registry
        .open_with(data, assets, |bytes| {
            bytes.fill(91);
            Ok(())
        })
        .unwrap();
    let snapshot = owner.snapshot();
    let mut bank =
        sampler_core_bridge::SamplerResourceBank::new(&snapshot, PreparedBytes::measured(32));
    let tuning = &snapshot.document().data().tunings[0];
    let first = bank.prepare(node(&snapshot), tuning, host()).unwrap();
    let second = bank.prepare(node(&snapshot), tuning, host()).unwrap();
    assert_eq!(bank.samples().len(), 1);
    assert_eq!(bank.used(), PreparedBytes::measured(32));
    assert_eq!(
        first.map.zones()[0].sample(),
        second.map.zones()[0].sample()
    );
    let wrong = HostProfile::harness(
        SampleRate::new(48_000.0).unwrap(),
        FrameCount::new(256),
        ChannelLayout::Mono,
    )
    .unwrap();
    assert!(
        bank.prepare(node(&snapshot), tuning, wrong)
            .unwrap_err()
            .to_string()
            .contains("source rate mismatch")
    );
    assert_eq!(bank.samples().len(), 1);
    assert_eq!(bank.used(), PreparedBytes::measured(32));
}

#[test]
fn refused_tuning_does_not_publish_staged_sample_references() {
    let (data, assets) = sample_map_fixture::fixture();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let owner = registry
        .open_with(data, assets, |bytes| {
            bytes.fill(92);
            Ok(())
        })
        .unwrap();
    let snapshot = owner.snapshot();
    let tuning = &snapshot.document().data().tunings[0];
    let mut bank =
        sampler_core_bridge::SamplerResourceBank::new(&snapshot, PreparedBytes::measured(32));
    // A valid authored tuning can exceed Core's finite f32 frequency domain.
    // Tuning is checked after source-reference staging and before PCM decoding.
    let mut invalid_for_core = serde_json::to_value(tuning).unwrap();
    invalid_for_core["scale"]["period"]["numerator"] = serde_json::json!(16);
    let invalid_for_core = serde_json::from_value(invalid_for_core).unwrap();
    assert!(
        bank.prepare(node(&snapshot), &invalid_for_core, host())
            .unwrap_err()
            .to_string()
            .contains("tuning")
    );
    assert!(bank.samples().is_empty());
    assert_eq!(bank.used(), PreparedBytes::NONE);
    let valid = bank.prepare(node(&snapshot), tuning, host()).unwrap();
    assert_eq!(bank.samples().len(), 1);
    assert_eq!(
        valid.map.zones()[0].sample(),
        synth_engine_v2::sample::SampleRef::new(0)
    );
}

#[test]
fn sampler_descriptor_preserves_each_authored_direction_without_claiming_core_admission() {
    let (data, assets) = sample_map_fixture::fixture();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let owner = registry
        .open_with(data, assets, |bytes| {
            bytes.fill(93);
            Ok(())
        })
        .unwrap();
    let snapshot = owner.snapshot();
    let tuning = &snapshot.document().data().tunings[0];
    let mut bank =
        sampler_core_bridge::SamplerResourceBank::new(&snapshot, PreparedBytes::measured(32));
    for (authored, expected) in [
        (
            synth_core::params::PlayDirection::Forward,
            synth_engine_v2::sample::PlayDirection::Forward,
        ),
        (
            synth_core::params::PlayDirection::Reverse,
            synth_engine_v2::sample::PlayDirection::Reverse,
        ),
        (
            synth_core::params::PlayDirection::PingPong,
            synth_engine_v2::sample::PlayDirection::PingPong,
        ),
    ] {
        let mut sampler = node(&snapshot).clone();
        sampler.direction = authored;
        let content = bank.prepare(&sampler, tuning, host()).unwrap();
        assert!(
            matches!(content.kind, synth_engine_v2::ir::IrNodeKind::Sampler { direction, .. } if direction == expected)
        );
        assert_eq!(bank.samples().len(), 1);
        assert_eq!(bank.used().get(), 32);
    }
}

#[path = "support/owned_patch.rs"]
mod owned_patch;
#[path = "support/owned_patch_cases.rs"]
mod owned_patch_cases;
