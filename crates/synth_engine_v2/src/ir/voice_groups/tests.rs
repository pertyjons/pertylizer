use super::*;
use crate::{
    compile::{RenderConfig, compile},
    diagnostics::CompileError,
    ir::{IrNodeKind, NodeId, NoteProducerDeclaration, PlanDeclarations, PortId, SignalDomain},
    logical::ProjectNamespace,
    profile::{HostProfile, RenderLimits, VoiceLimits},
    quantities::{Amplitude, ChannelLayout, EventCount, SampleRate},
    report::{Fit, ResourceAmount, ResourceField},
    time::FrameCount,
};
fn instrument(ordinal: u64) -> LogicalInstrumentIdentity {
    LogicalInstrumentIdentity::new(ProjectNamespace::from_bytes([23; 16]), ordinal).unwrap()
}
fn declarations(first: u32, second: u32) -> PlanDeclarations {
    let group = |id, voices| VoiceGroup::new(instrument(id), VoiceCount::measured(voices)).unwrap();
    let grant = |id, notes| {
        VoiceGroupGrant::new(
            instrument(id),
            ProducerId::new(0),
            HeldNoteCount::measured(notes),
        )
        .unwrap()
    };
    PlanDeclarations {
        voice_groups: vec![group(1, first), group(2, second)],
        voice_group_grants: vec![grant(1, first), grant(2, second)],
        note_producers: vec![NoteProducerDeclaration {
            compiled: true,
            simultaneous_notes: HeldNoteCount::measured(first + second),
            simultaneous_holds: EventCount::NONE,
        }],
        voices_per_instrument: VoiceCount::measured(first.max(second)),
        held_notes: HeldNoteCount::measured(first + second),
        ..PlanDeclarations::default()
    }
}
fn graph(declarations: PlanDeclarations) -> GraphIr {
    GraphIr::builder()
        .node(
            NodeId::new(1),
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            ExecutionScope::InstrumentVoice(instrument(1)),
        )
        .node(
            NodeId::new(2),
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            ExecutionScope::InstrumentVoice(instrument(2)),
        )
        .node(NodeId::new(3), IrNodeKind::Mix, ExecutionScope::Global)
        .node(NodeId::new(4), IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (NodeId::new(1), PortId::FIRST),
            (NodeId::new(3), PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (NodeId::new(2), PortId::FIRST),
            (NodeId::new(3), PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (NodeId::new(3), PortId::FIRST),
            (NodeId::new(4), PortId::FIRST),
            SignalDomain::Audio,
        )
        .declaring(declarations)
        .build()
        .unwrap()
}
fn profile(minimum: u32, maximum: u32) -> HostProfile {
    let base = HostProfile::harness(
        SampleRate::new(48_000.0).unwrap(),
        FrameCount::new(256),
        ChannelLayout::Stereo,
    )
    .unwrap();
    let limits = base.limits();
    let voices = limits.voices();
    let voices = VoiceLimits::new(
        VoiceCount::measured(minimum),
        VoiceCount::measured(maximum),
        voices.max_active_voices(),
        voices.max_held_notes(),
        voices.retirement_crossfade(),
    )
    .unwrap();
    let limits = RenderLimits::new(
        limits.stream(),
        limits.graph(),
        voices,
        limits.events(),
        limits.observation(),
        limits.mixing(),
        limits.memory(),
        limits.script(),
        limits.recording(),
        limits.cost(),
    )
    .unwrap();
    HostProfile::new(base.capabilities(), limits).unwrap()
}
#[test]
fn zero_group_and_grant_refuse_before_allocating_or_entering_an_ir() {
    let count = crate::render_allocation::count_allocs(|| {
        assert_eq!(
            VoiceGroup::new(instrument(1), VoiceCount::NONE),
            Err(VoiceGroupError::ZeroMaximum {
                instrument: instrument(1)
            })
        );
        assert_eq!(
            VoiceGroupGrant::new(instrument(1), ProducerId::new(0), HeldNoteCount::NONE),
            Err(VoiceGroupError::ZeroGrant {
                instrument: instrument(1),
                producer: ProducerId::new(0)
            })
        );
        assert!(
            VoiceGroupStorageQuote::for_shape(
                IrStorageEntries::new(usize::MAX),
                IrStorageEntries::new(1)
            )
            .is_err()
        );
    });
    assert_eq!(count, 0);
}
#[test]
fn profile_minimum_is_checked_for_each_group_and_refusal_names_the_real_instrument() {
    for reverse in [false, true] {
        let mut declarations = declarations(8, 2);
        if reverse {
            declarations.voice_groups.reverse();
            declarations.voice_group_grants.reverse();
        }
        let ir = graph(declarations);
        let outcome = compile(&ir, &RenderConfig::new(profile(4, 16)));
        let row = outcome
            .report()
            .row(ResourceField::VoicesPerInstrument)
            .unwrap();
        assert_eq!(
            row.requested(),
            ResourceAmount::Voices(VoiceCount::measured(2))
        );
        assert_eq!(row.contributor(), IrObject::Instrument(instrument(2)));
        assert_eq!(row.fit(), Fit::Exceeds);
        assert!(matches!(
            outcome.into_plan(),
            Err(CompileError::LimitExceeded {
                field: ResourceField::VoicesPerInstrument,
                ..
            })
        ));
    }
}
#[test]
fn grouped_live_only_and_mixed_sources_remain_explicitly_unavailable() {
    let mut live = declarations(1, 1);
    live.note_producers[0].compiled = false;
    live.note_producers[0].simultaneous_holds = EventCount::measured(2);
    let mut mixed = declarations(1, 1);
    mixed.note_producers[0].simultaneous_notes = HeldNoteCount::measured(1);
    mixed.note_producers.push(NoteProducerDeclaration {
        compiled: false,
        simultaneous_notes: HeldNoteCount::measured(1),
        simultaneous_holds: EventCount::measured(1),
    });
    mixed.voice_group_grants[1] = VoiceGroupGrant::new(
        instrument(2),
        ProducerId::new(1),
        HeldNoteCount::measured(1),
    )
    .unwrap();
    for declarations in [live, mixed] {
        assert!(matches!(
            compile(&graph(declarations), &RenderConfig::new(profile(1, 2))).into_plan(),
            Err(CompileError::VoiceGroupExecutionUnavailable)
        ));
    }
}

#[test]
fn exclusive_compiled_groups_admit_at_the_exact_instrument_limit() {
    for (first, second) in [(4, 8), (8, 4)] {
        let ir = graph(declarations(first, second));
        let outcome = compile(&ir, &RenderConfig::new(profile(4, 8)));
        let row = outcome
            .report()
            .row(ResourceField::VoicesPerInstrument)
            .unwrap();
        assert_eq!(row.fit(), Fit::Within);
        assert_eq!(
            row.requested(),
            ResourceAmount::Voices(VoiceCount::measured(8))
        );
        let plan = outcome.into_plan().unwrap();
        assert!(plan.has_voice_group_policy());
        assert_eq!(plan.voice_group_grants().len(), 2);
        assert_eq!(plan.note_producer_ranges().len(), 1);
    }
    let outcome = compile(
        &graph(declarations(9, 4)),
        &RenderConfig::new(profile(4, 8)),
    );
    assert_eq!(
        outcome
            .report()
            .row(ResourceField::VoicesPerInstrument)
            .unwrap()
            .requested(),
        ResourceAmount::Voices(VoiceCount::measured(9))
    );
    assert_eq!(
        outcome
            .report()
            .row(ResourceField::VoicesPerInstrument)
            .unwrap()
            .contributor(),
        IrObject::Instrument(instrument(1))
    );
    assert!(matches!(
        outcome.into_plan(),
        Err(CompileError::LimitExceeded {
            field: ResourceField::VoicesPerInstrument,
            ..
        })
    ));
}
#[test]
fn malformed_groups_and_producer_partitions_never_validate() {
    for case in 0..8 {
        let mut d = declarations(8, 2);
        let expected = match case {
            0 => {
                d.voice_groups.push(d.voice_groups[0]);
                VoiceGroupError::DuplicateGroup {
                    instrument: instrument(1),
                }
            }
            1 => {
                d.voice_groups[0] =
                    VoiceGroup::new(instrument(3), VoiceCount::measured(8)).unwrap();
                VoiceGroupError::ForeignGroup {
                    instrument: instrument(3),
                }
            }
            2 => {
                assert_eq!(d.voice_groups.remove(0).instrument(), instrument(1));
                VoiceGroupError::MissingGroup {
                    node: NodeId::new(1),
                }
            }
            3 => {
                d.voice_group_grants.push(d.voice_group_grants[0]);
                VoiceGroupError::DuplicateGrant {
                    instrument: instrument(1),
                    producer: ProducerId::new(0),
                }
            }
            4 => {
                d.voice_group_grants[0] = VoiceGroupGrant::new(
                    instrument(1),
                    ProducerId::new(1),
                    HeldNoteCount::measured(8),
                )
                .unwrap();
                VoiceGroupError::ForeignGrant {
                    instrument: instrument(1),
                    producer: ProducerId::new(1),
                }
            }
            5 => {
                d.voice_group_grants[1] = VoiceGroupGrant::new(
                    instrument(2),
                    ProducerId::new(0),
                    HeldNoteCount::measured(3),
                )
                .unwrap();
                VoiceGroupError::GroupCapacity {
                    instrument: instrument(2),
                }
            }
            6 => {
                d.note_producers[0].simultaneous_notes = HeldNoteCount::measured(11);
                VoiceGroupError::ProducerCapacity {
                    producer: ProducerId::new(0),
                }
            }
            _ => {
                d.voices_per_instrument = VoiceCount::measured(7);
                VoiceGroupError::MaximumMismatch {
                    declared: VoiceCount::measured(7),
                    maximum: VoiceCount::measured(8),
                }
            }
        };
        let ir = graph(d);
        let mut observed = None;
        assert_eq!(
            crate::render_allocation::count_allocs(|| observed = Some(validate(&ir))),
            0
        );
        assert_eq!(observed.unwrap(), Err(expected));
    }
}

#[test]
fn compiled_and_live_grants_partition_one_group_instead_of_each_claiming_its_maximum() {
    let mut d = declarations(8, 2);
    d.note_producers[0].simultaneous_notes = HeldNoteCount::measured(6);
    d.note_producers.push(NoteProducerDeclaration {
        compiled: false,
        simultaneous_notes: HeldNoteCount::measured(4),
        simultaneous_holds: EventCount::measured(4),
    });
    d.voice_group_grants = vec![
        VoiceGroupGrant::new(
            instrument(1),
            ProducerId::new(0),
            HeldNoteCount::measured(6),
        )
        .unwrap(),
        VoiceGroupGrant::new(
            instrument(1),
            ProducerId::new(1),
            HeldNoteCount::measured(2),
        )
        .unwrap(),
        VoiceGroupGrant::new(
            instrument(2),
            ProducerId::new(1),
            HeldNoteCount::measured(2),
        )
        .unwrap(),
    ];
    assert_eq!(validate(&graph(d.clone())), Ok(()));
    d.voice_group_grants[1] = VoiceGroupGrant::new(
        instrument(1),
        ProducerId::new(1),
        HeldNoteCount::measured(3),
    )
    .unwrap();
    d.note_producers[1].simultaneous_notes = HeldNoteCount::measured(5);
    d.held_notes = HeldNoteCount::measured(11);
    assert_eq!(
        validate(&graph(d)),
        Err(VoiceGroupError::GroupCapacity {
            instrument: instrument(1)
        })
    );
}

#[test]
fn declaration_quote_covers_actual_reserved_array_construction_and_retention() {
    for (group_count, grant_count) in [(0, 0), (1, 1), (2, 3), (17, 29)] {
        let quote = VoiceGroupStorageQuote::for_shape(
            IrStorageEntries::new(group_count),
            IrStorageEntries::new(grant_count),
        )
        .unwrap();
        let (mut groups, mut grants) = (Vec::new(), Vec::new());
        let info = crate::render_allocation::measure_allocations(|| {
            groups.try_reserve_exact(group_count).unwrap();
            grants.try_reserve_exact(grant_count).unwrap();
            assert_eq!(groups.capacity(), group_count);
            assert_eq!(grants.capacity(), grant_count);
            for index in 0..group_count {
                groups.push(
                    VoiceGroup::new(
                        instrument(u64::try_from(index).unwrap() + 1),
                        VoiceCount::measured(1),
                    )
                    .unwrap(),
                );
            }
            for index in 0..grant_count {
                grants.push(
                    VoiceGroupGrant::new(
                        instrument(u64::try_from(index).unwrap() + 1),
                        ProducerId::new(0),
                        HeldNoteCount::measured(1),
                    )
                    .unwrap(),
                );
            }
        });
        assert!(info.bytes_max <= quote.backing_bound().get());
        assert!(u64::try_from(info.bytes_current).unwrap() <= quote.backing_bound().get());
        assert_eq!(groups.len(), group_count);
        assert_eq!(grants.len(), grant_count);
    }
}

#[test]
fn multiple_offenders_and_valid_ties_select_stable_identity_in_both_declaration_orders() {
    for (first, second, minimum, maximum, expected, fit) in [
        (2, 3, 4, 8, 2, Fit::Exceeds),
        (9, 10, 4, 8, 9, Fit::Exceeds),
        (8, 8, 4, 8, 8, Fit::Within),
    ] {
        for reverse in [false, true] {
            let mut d = declarations(first, second);
            if reverse {
                d.voice_groups.reverse();
                d.voice_group_grants.reverse();
            }
            let outcome = compile(&graph(d), &RenderConfig::new(profile(minimum, maximum)));
            let row = outcome
                .report()
                .row(ResourceField::VoicesPerInstrument)
                .unwrap();
            assert_eq!(
                row.requested(),
                ResourceAmount::Voices(VoiceCount::measured(expected))
            );
            assert_eq!(row.contributor(), IrObject::Instrument(instrument(1)));
            assert_eq!(row.fit(), fit);
        }
    }
}

#[test]
fn real_compilation_checks_malformed_groups_and_grants_without_any_groups() {
    let mut d = declarations(8, 4);
    d.voice_groups.push(d.voice_groups[0]);
    let outcome = compile(&graph(d), &RenderConfig::new(profile(4, 8)));
    assert!(
        matches!(outcome.into_plan(),Err(CompileError::VoiceGroup(VoiceGroupError::DuplicateGroup {instrument:actual})) if actual==instrument(1))
    );
    let d = PlanDeclarations {
        voice_group_grants: vec![
            VoiceGroupGrant::new(
                instrument(1),
                ProducerId::new(0),
                HeldNoteCount::measured(1),
            )
            .unwrap(),
        ],
        note_producers: vec![NoteProducerDeclaration {
            compiled: true,
            simultaneous_notes: HeldNoteCount::measured(1),
            simultaneous_holds: EventCount::NONE,
        }],
        ..PlanDeclarations::default()
    };
    let ir = GraphIr::builder()
        .node(
            NodeId::new(1),
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            ExecutionScope::Global,
        )
        .node(NodeId::new(2), IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (NodeId::new(1), PortId::FIRST),
            (NodeId::new(2), PortId::FIRST),
            SignalDomain::Audio,
        )
        .declaring(d)
        .build()
        .unwrap();
    let outcome = compile(&ir, &RenderConfig::new(profile(4, 8)));
    assert!(
        matches!(outcome.into_plan(),Err(CompileError::VoiceGroup(VoiceGroupError::ForeignGrant {instrument:actual,producer})) if actual==instrument(1) && producer==ProducerId::new(0))
    );
}

#[test]
fn fenced_group_compilation_preserves_actual_structural_warnings() {
    let ir = GraphIr::builder()
        .node(
            NodeId::new(1),
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            ExecutionScope::InstrumentVoice(instrument(1)),
        )
        .node(
            NodeId::new(2),
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            ExecutionScope::InstrumentVoice(instrument(2)),
        )
        .node(NodeId::new(3), IrNodeKind::Output, ExecutionScope::Global)
        .declaring(declarations(4, 8))
        .build()
        .unwrap();
    let outcome = compile(&ir, &RenderConfig::new(profile(4, 8)));
    assert!(
        outcome
            .warnings()
            .contains(&crate::diagnostics::CompileWarning::OutputNotReached {
                output: NodeId::new(3)
            })
    );
    let plan = outcome.into_plan().unwrap();
    assert!(plan.has_voice_group_policy());
}
