//! Exact-limit and overrun controls for the combined assessment, independent of a switch.
use super::super::admission::CaptureMonitorAdmission;
use super::*;
use MixedAssessmentOccasion as Occasion;
use MixedResourceOwner as Owner;
use synth_engine_v2::{
    ir::IrObject,
    profile::HostProfile,
    quantities::{ChannelLayout, SampleRate, ScriptWorkPerQuantum},
    report::{LatencyAccounting, ReportedQuantities},
    time::FrameCount,
};

const MIB: u64 = 1024 * 1024;

fn profile() -> HostProfile {
    HostProfile::harness(
        SampleRate::new(48_000.0).unwrap(),
        FrameCount::new(4096),
        ChannelLayout::Stereo,
    )
    .unwrap()
}
fn bytes(value: u64) -> PreparedBytes {
    PreparedBytes::measured(value)
}
fn ratio(value: f32) -> CostRatio {
    CostRatio::measured(value).unwrap()
}
/// Unequal rows, so a line that dropped or repeated one would not sum to `total`.
fn sound(total: u64, predicted: f32) -> MixedSoundCharge {
    let third = total / 3;
    MixedSoundCharge {
        immutable: bytes(third),
        mutable: bytes(third / 2),
        scratch: bytes(total - third - third / 2),
        predicted: ratio(predicted),
    }
}
fn retained(recording: u64, pcm: Option<u64>) -> MixedHeldOwner {
    MixedHeldOwner::Retained {
        recording: bytes(recording),
        observers: true,
        pcm: pcm.map(bytes),
        pcm_live: false,
    }
}
fn held(owners: Vec<MixedHeldOwner>) -> MixedHeldOwners {
    MixedHeldOwners::new(MixedOwnerCount::new(4), owners)
}
fn supplement() -> PreparedBytes {
    CaptureMonitorAdmission::prepare().unwrap().reserved()
}
fn live(
    profile: &HostProfile,
    active: MixedSoundCharge,
    successor: Option<Successor>,
    pcm: bool,
) -> LiveOwner<'_> {
    LiveOwner {
        profile,
        active,
        successor,
        capture_monitor: supplement(),
        pcm,
    }
}
fn derived(profile: &HostProfile) -> Budget {
    Budget::derive(profile, MixedOwnerCount::new(4)).unwrap()
}
fn owners(assessment: &MixedResourceAssessment) -> Vec<Owner> {
    assessment
        .lines()
        .iter()
        .map(MixedResourceLine::owner)
        .collect()
}
fn count(assessment: &MixedResourceAssessment, owner: Owner) -> usize {
    assessment
        .lines()
        .iter()
        .filter(|line| line.owner() == owner)
        .count()
}

#[test]
fn preparation_charges_each_live_owner_once_and_sums_every_line() {
    let profile = profile();
    let assessment = assess(
        Occasion::Preparation,
        &live(&profile, sound(10 * MIB, 0.01), None, true),
        &held(Vec::new()),
    )
    .unwrap();
    assert!(assessment.admitted());
    assert_eq!(
        owners(&assessment),
        [
            Owner::ActiveSound,
            Owner::ActiveTransfer,
            Owner::CaptureMonitor,
            Owner::PcmCapture
        ]
    );
    let active = assessment.line(Owner::ActiveSound).unwrap();
    assert_eq!(active.charged(), bytes(10 * MIB));
    assert_eq!(active.basis(), MixedChargeBasis::CompilerReported);
    assert_eq!(
        assessment.line(Owner::CaptureMonitor).unwrap().charged(),
        supplement()
    );
    assert_eq!(
        assessment.line(Owner::PcmCapture).unwrap().charged(),
        pcm::BYTES
    );
    let sum: u64 = assessment
        .lines()
        .iter()
        .map(|line| line.charged().get())
        .sum();
    assert_eq!(assessment.charged(), bytes(sum));
    assert_eq!(assessment.live_charge(), Some(bytes(sum)));
    assert_eq!(assessment.owners(), MixedOwnerCount::new(1));
    assert_eq!(assessment.budget(), derived(&profile).total);
}

#[test]
fn every_share_admits_its_exact_limit_and_refuses_one_byte_more() {
    let profile = profile();
    let budget = derived(&profile);
    let share = |owner, charged, share| {
        vec![MixedResourceRefusal::Share {
            owner,
            charged: bytes(charged),
            share,
        }]
    };
    let none = held(Vec::new());
    let sound_limit = budget.sound.get();

    let exact = live(&profile, sound(sound_limit, 0.01), None, false);
    assert!(
        assess(Occasion::Preparation, &exact, &none)
            .unwrap()
            .admitted()
    );
    let over = live(&profile, sound(sound_limit + 1, 0.01), None, false);
    assert_eq!(
        assess(Occasion::Preparation, &over, &none)
            .unwrap()
            .refusals(),
        share(Owner::ActiveSound, sound_limit + 1, budget.sound)
    );

    let successor = |total| {
        live(
            &profile,
            sound(MIB, 0.01),
            Some(Successor::Continuation(sound(total, 0.01))),
            false,
        )
    };
    let exact = successor(sound_limit);
    assert!(
        assess(Occasion::Continuation, &exact, &none)
            .unwrap()
            .admitted()
    );
    let over = successor(sound_limit + 1);
    assert_eq!(
        assess(Occasion::Continuation, &over, &none)
            .unwrap()
            .refusals(),
        share(Owner::SuccessorSound, sound_limit + 1, budget.sound)
    );

    let supplement = |charged| LiveOwner {
        capture_monitor: bytes(charged),
        ..live(&profile, sound(MIB, 0.01), None, false)
    };
    let exact = supplement(SUPPLEMENT_LIMIT.get());
    assert!(
        assess(Occasion::Preparation, &exact, &none)
            .unwrap()
            .admitted()
    );
    let over = supplement(SUPPLEMENT_LIMIT.get() + 1);
    assert_eq!(
        assess(Occasion::Preparation, &over, &none)
            .unwrap()
            .refusals(),
        share(
            Owner::CaptureMonitor,
            SUPPLEMENT_LIMIT.get() + 1,
            SUPPLEMENT_LIMIT
        )
    );

    let small = live(&profile, sound(MIB, 0.01), None, false);
    let grant = pcm::BYTES.get();
    let exact = held(vec![retained(RECORDING_BYTES.get(), Some(grant))]);
    assert!(
        assess(Occasion::Preparation, &small, &exact)
            .unwrap()
            .admitted()
    );
    let recording = held(vec![retained(RECORDING_BYTES.get() + 1, Some(grant))]);
    assert_eq!(
        assess(Occasion::Preparation, &small, &recording)
            .unwrap()
            .refusals(),
        share(
            Owner::RetainedRecording,
            RECORDING_BYTES.get() + 1,
            RECORDING_BYTES
        )
    );
    let pcm = held(vec![retained(RECORDING_BYTES.get(), Some(grant + 1))]);
    assert_eq!(
        assess(Occasion::Preparation, &small, &pcm)
            .unwrap()
            .refusals(),
        share(Owner::RetainedPcm, grant + 1, pcm::BYTES)
    );
}

#[test]
fn owner_places_admit_four_owners_and_refuse_a_fifth() {
    let profile = profile();
    let owner = live(&profile, sound(MIB, 0.01), None, true);
    let full = || retained(RECORDING_BYTES.get(), Some(pcm::BYTES.get()));
    let three = held(vec![full(), full(), full()]);
    let admitted = assess(Occasion::Preparation, &owner, &three).unwrap();
    assert!(admitted.admitted());
    assert_eq!(admitted.owners(), MixedOwnerCount::new(4));
    assert_eq!(count(&admitted, Owner::RetainedRecording), 3);
    assert_eq!(count(&admitted, Owner::RetainedObservers), 3);
    assert_eq!(count(&admitted, Owner::RetainedPcm), 3);
    let four = held(vec![full(), full(), full(), full()]);
    let refused = assess(Occasion::Preparation, &owner, &four).unwrap();
    assert_eq!(
        refused.refusals(),
        [MixedResourceRefusal::Owners {
            requested: MixedOwnerCount::new(5),
            available: MixedOwnerCount::new(4),
        }]
    );
    assert!(
        refused
            .to_string()
            .contains("take or discard a retained result")
    );
}

#[test]
fn the_aggregate_refuses_retiring_pressure_that_every_share_and_place_admits() {
    let profile = profile();
    let budget = derived(&profile);
    let owner = live(&profile, sound(MIB, 0.01), None, true);
    let pressure = held(vec![
        MixedHeldOwner::Retiring {
            charge: budget.live,
            pcm: false,
        },
        retained(RECORDING_BYTES.get(), Some(pcm::BYTES.get())),
        retained(RECORDING_BYTES.get(), Some(pcm::BYTES.get())),
    ]);
    let refused = assess(Occasion::Preparation, &owner, &pressure).unwrap();
    assert_eq!(refused.owners(), MixedOwnerCount::new(4));
    assert!(
        refused
            .lines()
            .iter()
            .all(|line| line.charged() <= line.share())
    );
    assert_eq!(
        refused.refusals(),
        [MixedResourceRefusal::Budget {
            charged: refused.charged(),
            budget: budget.total,
        }]
    );
    let charged = refused.charged();
    let exact = with_test_budget(charged, || {
        assess(Occasion::Preparation, &owner, &pressure).unwrap()
    });
    assert!(exact.admitted());
    let below = bytes(charged.get() - 1);
    let over = with_test_budget(below, || {
        assess(Occasion::Preparation, &owner, &pressure).unwrap()
    });
    assert_eq!(
        over.refusals(),
        [MixedResourceRefusal::Budget {
            charged,
            budget: below,
        }]
    );
    // The override is scoped; the derived budget applies again afterwards.
    assert_eq!(
        assess(Occasion::Preparation, &owner, &pressure)
            .unwrap()
            .budget(),
        budget.total
    );
}

#[test]
fn a_transition_charges_only_the_successor_it_prepares() {
    let profile = profile();
    let none = held(Vec::new());
    let continuation = assess(
        Occasion::Continuation,
        &live(
            &profile,
            sound(MIB, 0.05),
            Some(Successor::Continuation(sound(2 * MIB, 0.07))),
            false,
        ),
        &none,
    )
    .unwrap();
    assert_eq!(
        owners(&continuation),
        [
            Owner::ActiveSound,
            Owner::ActiveTransfer,
            Owner::ContinuationMetadata,
            Owner::SuccessorSound,
            Owner::CaptureMonitor
        ]
    );
    let metadata = continuation.line(Owner::ContinuationMetadata).unwrap();
    assert_eq!(metadata.charged(), CONTINUATION_BYTES);
    assert_eq!(metadata.basis(), MixedChargeBasis::Grant);
    // A continuation rebinds one owner; both plans never render in one quantum.
    assert_eq!(continuation.cost().modelled_peak(), ratio(0.07));

    let reset = assess(
        Occasion::Reset,
        &live(
            &profile,
            sound(MIB, 0.05),
            Some(Successor::Reset(sound(2 * MIB, 0.07))),
            false,
        ),
        &none,
    )
    .unwrap();
    assert_eq!(
        owners(&reset),
        [
            Owner::ActiveSound,
            Owner::ActiveTransfer,
            Owner::ResetTransfer,
            Owner::SuccessorSound,
            Owner::CaptureMonitor
        ]
    );
    let rings = reset.line(Owner::ResetTransfer).unwrap();
    assert_eq!(rings.basis(), MixedChargeBasis::Layout);
    assert!(rings.charged() < CONTINUATION_BYTES);
    assert!(reset.charged() < continuation.charged());
    // The crossfade and the discarded quantum render both owners.
    assert_eq!(reset.cost().modelled_peak(), ratio(0.05 + 0.07));
}

#[test]
fn retained_results_are_charged_what_they_keep_and_not_the_live_supplement() {
    let profile = profile();
    let owner = live(&profile, sound(MIB, 0.01), None, false);
    let mut destroyed = retained(MIB, None);
    if let MixedHeldOwner::Retained { observers, .. } = &mut destroyed {
        *observers = false;
    }
    let assessment = assess(
        Occasion::Preparation,
        &owner,
        &held(vec![retained(2 * MIB, None), destroyed]),
    )
    .unwrap();
    assert_eq!(count(&assessment, Owner::CaptureMonitor), 1);
    assert_eq!(count(&assessment, Owner::RetainedRecording), 2);
    assert_eq!(count(&assessment, Owner::RetainedObservers), 1);
    assert_eq!(count(&assessment, Owner::RetainedPcm), 0);
    let held_bytes: u64 = assessment
        .lines()
        .iter()
        .filter(|line| line.owner().is_held())
        .map(|line| line.charged().get())
        .sum();
    assert_eq!(
        held_bytes,
        3 * MIB + derived(&profile).retained_observers.get()
    );
    assert_eq!(
        assessment.live_charge().unwrap().get() + held_bytes,
        assessment.charged().get()
    );
}

#[test]
fn unmodelled_work_keeps_production_unqualified_and_an_advisory_excess_only_warns() {
    let profile = profile();
    let none = held(Vec::new());
    let with_pcm = assess(
        Occasion::Preparation,
        &live(&profile, sound(MIB, 0.5), None, true),
        &none,
    )
    .unwrap();
    assert!(with_pcm.admitted());
    assert!(with_pcm.cost().exceeds_advisory());
    let unmodelled: Vec<_> = with_pcm.cost().unmodelled().collect();
    assert_eq!(
        unmodelled,
        [
            MixedCpuComponent::SourceTransfer,
            MixedCpuComponent::NoteCapture,
            MixedCpuComponent::ObserverTaps,
            MixedCpuComponent::TransportOperations,
            MixedCpuComponent::PcmMonitor,
            MixedCpuComponent::PcmInput,
        ]
    );
    let standing = with_pcm.production();
    assert!(!standing.is_qualified());
    for reason in [
        MixedUnqualified::ProvisionalBudget,
        MixedUnqualified::AdvisoryCostModel,
        MixedUnqualified::PhysicalTiming,
        MixedUnqualified::DeclaredCapabilities(CapabilitySource::Harness),
        MixedUnqualified::UnmodelledCost(MixedCpuComponent::PcmMonitor),
        MixedUnqualified::UnmodelledCost(MixedCpuComponent::PcmInput),
        MixedUnqualified::MemoryExclusion(MixedMemoryExclusion::DeviceBuffers),
        MixedUnqualified::MemoryExclusion(MixedMemoryExclusion::RendererInternals),
    ] {
        assert!(standing.reasons().contains(&reason), "{reason:?}");
    }

    let software = assess(
        Occasion::Preparation,
        &live(&profile, sound(MIB, 0.01), None, false),
        &none,
    )
    .unwrap();
    assert!(!software.cost().exceeds_advisory());
    assert!(!software.production().is_qualified());
    assert!(
        !software
            .cost()
            .unmodelled()
            .any(|component| component == MixedCpuComponent::PcmMonitor)
    );
    assert!(
        !software
            .exclusions()
            .contains(&MixedMemoryExclusion::DeviceBuffers)
    );

    // A retained capture whose source is still live keeps PCM input work reachable.
    let mut source = retained(MIB, Some(MIB));
    if let MixedHeldOwner::Retained { pcm_live, .. } = &mut source {
        *pcm_live = true;
    }
    let retained_source = assess(
        Occasion::Preparation,
        &live(&profile, sound(MIB, 0.01), None, false),
        &held(vec![source]),
    )
    .unwrap();
    assert!(
        retained_source
            .cost()
            .unmodelled()
            .any(|component| component == MixedCpuComponent::PcmInput)
    );
}

#[test]
fn the_sound_charge_requires_and_sums_the_compiler_rows() {
    let row = |field, amount| ResourceRow::new(field, amount, amount, IrObject::Plan);
    let rows = vec![
        row(
            ResourceField::PreparedImmutableBytes,
            ResourceAmount::Bytes(bytes(3)),
        ),
        row(
            ResourceField::MutableStateBytes,
            ResourceAmount::Bytes(bytes(5)),
        ),
        row(
            ResourceField::BufferScratchBytes,
            ResourceAmount::Bytes(bytes(7)),
        ),
        row(
            ResourceField::PredictedQuantumCostRatio,
            ResourceAmount::Ratio(ratio(0.02)),
        ),
    ];
    let report = |rows| {
        ResourceReport::new(
            rows,
            LatencyAccounting::default(),
            ReportedQuantities::new(ScriptWorkPerQuantum::NONE, IrObject::Plan, None),
            CapabilitySource::Harness,
        )
    };
    let charge = MixedSoundCharge::from_report(&report(rows.clone())).unwrap();
    assert_eq!(charge.total(), Some(bytes(15)));
    assert_eq!(charge.predicted(), ratio(0.02));
    for missing in 0..rows.len() {
        let mut partial = rows.clone();
        let _removed_row = partial.remove(missing);
        assert!(MixedSoundCharge::from_report(&report(partial)).is_err());
    }
}
