//! Cross-family conformance of the application-owned editing vocabulary.
use super::*;
use synth_project_v2::{
    automation::{AbsoluteTarget, AutomationCurve, AutomationPoint, TargetOwner, TrackLaneTarget},
    graph::GraphEndpoint,
    parameter_reference::ParameterSelector,
    timeline::{ClipPoint, RelativeTarget},
    values::{ParameterKey, PortKey},
};
fn key(value: &str) -> ParameterKey {
    ParameterKey::try_from(value.to_owned()).unwrap()
}
fn port(value: &str) -> PortKey {
    PortKey::try_from(value.to_owned()).unwrap()
}
fn pair() -> (ApplicationCore, GraphId, NodeId, NodeId) {
    let (mut candidate, assets, first, _) = fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let second = batch.allocate().unwrap();
    let definition = candidate.master.effects.nodes[0].definition.clone();
    candidate.master.effects.nodes.push(GraphNode {
        id: second,
        description: "Second amplifier".into(),
        definition,
    });
    candidate.master.effect_order.push(second);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let graph = candidate.master.effects.id;
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    (
        ApplicationCore::new(owner, limits()).unwrap(),
        graph,
        first,
        second,
    )
}
fn connection(graph: GraphId, from: NodeId, to: NodeId) -> GraphConnection {
    GraphConnection {
        graph,
        from: GraphEndpoint {
            node: from,
            port: port("out"),
        },
        to: GraphEndpoint {
            node: to,
            port: port("in"),
        },
    }
}
fn absolute(node: NodeId) -> AbsoluteTarget {
    AbsoluteTarget {
        owner: TargetOwner::Node(node),
        parameter: ParameterSelector::Native(key("level")),
    }
}
fn points() -> Vec<AutomationPoint> {
    vec![
        AutomationPoint {
            at: SongTick::new(0),
            value: UnitValue::try_from(0.25).unwrap(),
            curve: AutomationCurve::Linear,
        },
        AutomationPoint {
            at: SongTick::new(960),
            value: UnitValue::try_from(0.75).unwrap(),
            curve: AutomationCurve::Step,
        },
    ]
}
fn clip_points() -> Vec<ClipPoint> {
    vec![ClipPoint {
        at: synth_project_v2::notes::ClipTick::new(0),
        value: UnitValue::try_from(0.25).unwrap(),
        curve: AutomationCurve::Linear,
    }]
}
#[test]
fn connection_preview_and_real_admission_share_structural_ownership_and_revision_rules() {
    let (mut core, graph, first, second) = pair();
    let before = core.snapshot();
    let intent = connection(graph, first, second);
    let preview = core
        .preview_connection(before.revision().expected(), intent.clone())
        .unwrap();
    assert_eq!(preview.revision(), before.revision());
    assert_eq!(preview.connection(), &intent);
    assert_eq!(core.snapshot().document(), before.document());
    assert!(core.history().is_empty());
    let mut missing = intent.clone();
    missing.to.node = NodeId::try_from(1_000_000).unwrap();
    let preview_error = core
        .preview_connection(before.revision().expected(), missing.clone())
        .unwrap_err();
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Graph(GraphEdit::Connect(missing))),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(refused.diagnostics(), &[preview_error]);
    let committed = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Graph(GraphEdit::Connect(intent.clone()))),
        )
        .unwrap();
    assert_eq!(committed.effect(), OperationEffect::Complete);
    assert_eq!(committed.created().len(), 1);
    assert_eq!(committed.compile_impact(), CompileImpact::Plan);
    let after = core.snapshot();
    let edge = &after.document().data().master.effects.edges[0];
    assert_eq!(edge.from, intent.from);
    assert_eq!(edge.to, intent.to);
    let mut affected = vec![EntityIdentity::of(graph), EntityIdentity::of(edge.id)];
    affected.sort();
    assert_eq!(committed.affected(), affected);
    let stale = core
        .preview_connection(before.revision().expected(), intent)
        .unwrap_err();
    assert_eq!(stale.code, DiagnosticCode::StaleRevision);
}
#[test]
fn parallel_connections_keep_distinct_edge_identity_without_silent_deduplication() {
    let (mut core, graph, first, second) = pair();
    let before = core.snapshot();
    let intent = connection(graph, first, second);
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::Connect(intent.clone())),
                ProjectOperation::Graph(GraphEdit::Connect(intent)),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.created().len(), 2);
    let after = core.snapshot();
    let edges = &after.document().data().master.effects.edges;
    assert_eq!(edges.len(), 2);
    assert_ne!(edges[0].id, edges[1].id);
    assert_eq!(edges[0].from, edges[1].from);
    assert_eq!(edges[0].to, edges[1].to);
    assert_eq!(core.history().len(), 1);
}
#[test]
fn a_noop_graph_output_edit_does_not_hide_a_child_only_control_change() {
    let (mut core, graph, first, _) = pair();
    let before = core.snapshot();
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::SetOutput {
                    graph,
                    output: None,
                }),
                level(&before, first, 0.5),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.affected(), &[EntityIdentity::of(first)]);
    assert_eq!(result.compile_impact(), CompileImpact::Controls);
}
#[test]
fn node_deletion_refuses_retained_references_and_explicit_compound_cleanup_is_atomic() {
    let (mut core, graph, first, second) = pair();
    let initial = core.snapshot();
    let prepared = core
        .execute(
            initial.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::Connect(connection(graph, first, second))),
                ProjectOperation::Graph(GraphEdit::SetOutput {
                    graph,
                    output: Some(GraphEndpoint {
                        node: second,
                        port: port("out"),
                    }),
                }),
            ]),
        )
        .unwrap();
    assert_eq!(prepared.effect(), OperationEffect::Complete);
    let before = core.snapshot();
    let edge = before.document().data().master.effects.edges[0].id;
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Node {
                graph,
                node: second,
            })),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceInUse
    );
    assert_eq!(
        refused.diagnostics()[0].path,
        DiagnosticPath::Entity(EntityIdentity::of(second))
    );
    assert_eq!(core.history().len(), 1);
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::Disconnect { graph, edge }),
                ProjectOperation::Graph(GraphEdit::SetOutput {
                    graph,
                    output: None,
                }),
                ProjectOperation::Graph(GraphEdit::SetEffectOrder {
                    graph,
                    order: vec![first],
                }),
                ProjectOperation::Delete(DeleteEntity::Node {
                    graph,
                    node: second,
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert!(result.created().is_empty());
    let after = core.snapshot();
    assert_eq!(after.document().data().master.effects.nodes.len(), 1);
    assert!(after.document().data().master.effects.edges.is_empty());
    assert_eq!(after.document().data().master.effect_order, vec![first]);
    assert_eq!(
        after.document().data().allocation,
        before.document().data().allocation
    );
    let mut affected = vec![
        EntityIdentity::of(graph),
        EntityIdentity::of(edge),
        EntityIdentity::of(second),
    ];
    affected.sort();
    assert_eq!(result.affected(), affected);
    assert_eq!(core.history().len(), 2);
}
#[test]
fn ordinary_node_deletion_never_silently_discards_editor_memberships_or_exposed_ports() {
    let (core, graph, _, second) = pair();
    let captured = core.snapshot();
    let mut candidate = captured.document().candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let layout: EditorLayoutId = batch.allocate().unwrap();
    let group: GroupId = batch.allocate().unwrap();
    candidate.editor.layouts.push(serde_json::from_value(serde_json::json!({
        "id":layout,"version":2,"scope":{"kind":"graph","graph":graph},
        "nodes":[{"node":second,"position":{"x":0.0,"y":0.0}}],
        "groups":[{"id":group,"name":"Retained group","color":null,"position":{"x":0.0,"y":0.0},"collapsed":false,
            "members":[second],"inputs":[{"label":"Input","node":second,"port":"in"}],"outputs":[]}],"viewport":null
    })).unwrap());
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, captured.assets().clone())
        .unwrap();
    let mut core = ApplicationCore::new(owner, limits()).unwrap();
    let before = core.snapshot();
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::SetEffectOrder {
                    graph,
                    order: vec![before.document().data().master.effects.nodes[0].id],
                }),
                ProjectOperation::Delete(DeleteEntity::Node {
                    graph,
                    node: second,
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &result);
    assert_eq!(result.diagnostics()[0].code, DiagnosticCode::ReferenceInUse);
    assert!(core.history().is_empty());
}
#[test]
fn track_deletion_requires_explicit_placement_removal_and_never_lowers_the_id_floor() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let track = before.document().data().tracks[0].id();
    let placement = before.document().data().placements[0].id();
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Track(track))),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceInUse
    );
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Delete(DeleteEntity::Placement(placement)),
                ProjectOperation::Delete(DeleteEntity::Track(track)),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert!(result.created().is_empty());
    let after = core.snapshot();
    assert!(after.document().data().tracks.is_empty());
    assert!(after.document().data().placements.is_empty());
    assert_eq!(
        after.document().data().allocation,
        before.document().data().allocation
    );
    let new_track = core
        .execute(
            after.revision().expected(),
            AtomicEdit::single(create_track()),
        )
        .unwrap();
    assert_eq!(
        new_track.created()[0].ordinal().as_u64(),
        before.document().data().allocation.high_water().as_u64() + 1
    );
}
#[test]
fn metadata_mix_and_master_volume_have_truthful_none_controls_and_noop_effects() {
    let (mut core, node, _) = core(limits());
    let before = core.snapshot();
    let track = before.document().data().tracks[0].id();
    let mut metadata = metadata();
    metadata.name = "Changed label".into();
    let label = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Track(TrackEdit::SetMetadata {
                track,
                metadata: metadata.clone(),
            })),
        )
        .unwrap();
    assert_eq!(label.effect(), OperationEffect::Complete);
    assert_eq!(label.compile_impact(), CompileImpact::None);
    assert_eq!(label.affected(), &[EntityIdentity::of(track)]);
    let current = core.snapshot();
    let mix = TrackPerformanceMix {
        volume: UnitValue::try_from(0.375).unwrap(),
        pan: Pan::try_from(0.5).unwrap(),
        mute: true,
    };
    let controls = core
        .execute(
            current.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Track(TrackEdit::SetMetadata { track, metadata }),
                ProjectOperation::Track(TrackEdit::SetMix {
                    track,
                    mix: mix.clone(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetMasterVolume {
                    master: current.document().data().master.id,
                    volume: LinearGain::try_from(Gain::from(0.25)).unwrap(),
                }),
            ]),
        )
        .unwrap();
    assert_eq!(controls.effect(), OperationEffect::Complete);
    assert_eq!(controls.compile_impact(), CompileImpact::Controls);
    let current = core.snapshot();
    let noop = core
        .execute(
            current.revision().expected(),
            AtomicEdit::single(ProjectOperation::Track(TrackEdit::SetMix { track, mix })),
        )
        .unwrap();
    assert_unchanged(&core, &current, &noop);
    assert!(noop.diagnostics().is_empty());
    let real = core
        .execute(
            current.revision().expected(),
            AtomicEdit::single(level(&current, node, 0.5)),
        )
        .unwrap();
    assert_eq!(real.effect(), OperationEffect::Complete);
}

#[test]
fn automation_creation_update_and_deletion_share_history_and_truthful_affected_records() {
    let (mut core, node, _) = core(limits());
    let initial = core.snapshot();
    let track = initial.document().data().tracks[0].id();
    let draft = AutomationLaneDraft::Track {
        track: TrackTarget::Existing(track),
        target: TrackLaneTarget::Absolute(absolute(node)),
        points: points(),
    };
    let created = core
        .execute(
            initial.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Create(
                draft.clone(),
            ))),
        )
        .unwrap();
    assert_eq!(created.effect(), OperationEffect::Complete);
    assert_eq!(created.created().len(), 1);
    assert_eq!(created.compile_impact(), CompileImpact::Plan);
    let before = core.snapshot();
    let Track::Instrument(instrument_track) = &before.document().data().tracks[0] else {
        panic!()
    };
    let lane = instrument_track.automation[0].id;
    let mut affected = vec![EntityIdentity::of(track), EntityIdentity::of(lane)];
    affected.sort();
    assert_eq!(created.affected(), affected);
    let unchanged = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Update {
                lane,
                draft: draft.clone(),
            })),
        )
        .unwrap();
    assert_unchanged(&core, &before, &unchanged);
    assert!(unchanged.diagnostics().is_empty());
    let mut changed = draft;
    if let AutomationLaneDraft::Track { points, .. } = &mut changed {
        points[0].value = UnitValue::try_from(0.5).unwrap();
    }
    let changed = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Track(TrackEdit::SetMetadata {
                    track,
                    metadata: instrument_track.metadata.clone(),
                }),
                ProjectOperation::Automation(AutomationEdit::Update {
                    lane,
                    draft: changed,
                }),
            ]),
        )
        .unwrap();
    assert_eq!(changed.effect(), OperationEffect::Complete);
    assert_eq!(changed.affected(), &[EntityIdentity::of(lane)]);
    assert!(changed.created().is_empty());
    let before = core.snapshot();
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::AutomationLane {
                owner: AutomationLaneOwner::Project,
                lane,
            })),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    let deleted = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::AutomationLane {
                owner: AutomationLaneOwner::Track(track),
                lane,
            })),
        )
        .unwrap();
    assert_eq!(deleted.effect(), OperationEffect::Complete);
    assert!(deleted.created().is_empty());
    assert_eq!(deleted.affected(), affected);
    assert_eq!(core.history().len(), 3);
}
#[test]
fn invalid_automation_rolls_back_its_fresh_id_and_all_preceding_edits() {
    let (mut core, node, _) = core(limits());
    let before = core.snapshot();
    let mut invalid = points();
    invalid[1].at = invalid[0].at;
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                level(&before, node, 0.5),
                ProjectOperation::Automation(AutomationEdit::Create(
                    AutomationLaneDraft::Project {
                        target: absolute(node),
                        points: invalid,
                    },
                )),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::InvalidOperation
    );
    assert!(core.history().is_empty());
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Create(
                AutomationLaneDraft::Project {
                    target: absolute(node),
                    points: points(),
                },
            ))),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(
        result.created()[0].ordinal().as_u64(),
        before.document().data().allocation.high_water().as_u64() + 1
    );
}
#[test]
fn relative_pattern_and_clip_automation_remain_instrument_neutral_and_owned() {
    let (mut core, _, clip) = core(limits());
    let before = core.snapshot();
    let pattern = before.document().data().patterns[0].id;
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Automation(AutomationEdit::Create(
                    AutomationLaneDraft::Pattern {
                        pattern,
                        target: RelativeTarget::ThisTrackPitch,
                        points: clip_points(),
                    },
                )),
                ProjectOperation::Automation(AutomationEdit::Create(AutomationLaneDraft::Clip {
                    clip,
                    target: RelativeTarget::ThisTrackPitch,
                    points: clip_points(),
                })),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.created().len(), 2);
    assert_eq!(core.history().len(), 1);
    let current = core.snapshot();
    let lane = current.document().data().patterns[0].automation[0].id;
    let wrong_owner = core
        .execute(
            current.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Update {
                lane,
                draft: AutomationLaneDraft::Clip {
                    clip,
                    target: RelativeTarget::ThisTrackPitch,
                    points: clip_points(),
                },
            })),
        )
        .unwrap();
    assert_unchanged(&core, &current, &wrong_owner);
    assert_eq!(
        wrong_owner.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    let invalid_role = core
        .execute(
            current.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Create(
                AutomationLaneDraft::Pattern {
                    pattern,
                    target: RelativeTarget::ThisTarget(ParameterSelector::Native(key("volume"))),
                    points: clip_points(),
                },
            ))),
        )
        .unwrap();
    assert_unchanged(&core, &current, &invalid_role);
    assert_eq!(
        invalid_role.diagnostics()[0].code,
        DiagnosticCode::InvalidOperation
    );
}
#[test]
fn automation_on_a_created_track_uses_explicit_local_identity_and_refuses_guesses() {
    let (mut core, node, _) = core(limits());
    let before = core.snapshot();
    let prospective =
        TrackId::try_from(before.document().data().allocation.high_water().as_u64() + 1).unwrap();
    let draft = |track| AutomationLaneDraft::Track {
        track,
        target: TrackLaneTarget::Absolute(absolute(node)),
        points: points(),
    };
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                create_track(),
                ProjectOperation::Automation(AutomationEdit::Create(draft(TrackTarget::Existing(
                    prospective,
                )))),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    assert!(core.history().is_empty());
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                create_track(),
                ProjectOperation::Automation(AutomationEdit::Create(draft(
                    TrackTarget::CreatedBy(OperationPosition::new(0)),
                ))),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.created().len(), 2);
    assert_eq!(result.created()[0], EntityIdentity::of(prospective));
}
#[test]
fn automation_target_roles_and_predicted_target_ids_never_gain_authority() {
    let (mut core, node, _) = core(limits());
    let before = core.snapshot();
    let track = before.document().data().tracks[0].id();
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Create(
                AutomationLaneDraft::Track {
                    track: TrackTarget::Existing(track),
                    target: TrackLaneTarget::ThisTarget(ParameterSelector::Native(key("volume"))),
                    points: points(),
                },
            ))),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    let prospective =
        TrackId::try_from(before.document().data().allocation.high_water().as_u64() + 1).unwrap();
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                create_track(),
                ProjectOperation::Automation(AutomationEdit::Create(
                    AutomationLaneDraft::Project {
                        target: AbsoluteTarget {
                            owner: TargetOwner::Track(prospective),
                            parameter: ParameterSelector::Native(key("volume")),
                        },
                        points: points(),
                    },
                )),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    let _checked_node = node;
}
#[test]
fn note_pitch_edits_require_exact_pattern_ownership_and_preserve_other_note_values() {
    let (mut candidate, assets, _, _) = fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let other_pattern = batch.allocate().unwrap();
    let mut other = candidate.patterns[0].clone();
    other.id = other_pattern;
    other.notes.clear();
    other.note_order.clear();
    candidate.patterns.push(other);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    let mut core = ApplicationCore::new(owner, limits()).unwrap();
    let before = core.snapshot();
    let pattern = before.document().data().patterns[0].id;
    let note = before.document().data().patterns[0].notes[0].id;
    let pitch = synth_core::MidiNote::from(72_u8);
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern: other_pattern,
                note,
                pitch,
            }),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    assert_eq!(
        refused.diagnostics()[0].path,
        DiagnosticPath::Entity(EntityIdentity::of(note))
    );
    let changed = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern,
                note,
                pitch,
            }),
        )
        .unwrap();
    assert_eq!(changed.effect(), OperationEffect::Complete);
    assert_eq!(changed.compile_impact(), CompileImpact::Plan);
    assert_eq!(changed.affected(), &[EntityIdentity::of(note)]);
    assert!(changed.created().is_empty());
    let after = core.snapshot();
    let mut restored = after.document().data().patterns[0].notes[0].clone();
    restored.pitch = before.document().data().patterns[0].notes[0].pitch;
    assert_eq!(restored, before.document().data().patterns[0].notes[0]);
    assert_eq!(
        after.document().data().patterns[0].note_order,
        before.document().data().patterns[0].note_order
    );
    let unchanged = core
        .execute(
            after.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern,
                note,
                pitch,
            }),
        )
        .unwrap();
    assert_unchanged(&core, &after, &unchanged);
    assert!(unchanged.diagnostics().is_empty());
}

struct RoutingFixture {
    core: ApplicationCore,
    instrument: InstrumentId,
    other_instrument: InstrumentId,
    patch: PatchId,
    channel: ChannelId,
    other_channel: ChannelId,
    bus: BusId,
    other_bus: BusId,
}
fn routed() -> RoutingFixture {
    let (mut candidate, assets, _, _) = fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    for index in 0..2 {
        let instrument: InstrumentId = batch.allocate().unwrap();
        let patch: PatchId = batch.allocate().unwrap();
        let channel: ChannelId = batch.allocate().unwrap();
        let patch_graph: GraphId = batch.allocate().unwrap();
        let channel_graph: GraphId = batch.allocate().unwrap();
        candidate.instruments.push(serde_json::from_value(serde_json::json!({
            "id":instrument,"name":format!("Instrument {index}"),"description":"Canonical routing witness","category":"keys","color":null,
            "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":2,
                "allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,
                "velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
            "trim":1.0,"patch":{"id":patch,"metadata":{"name":"Owned","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]},
                "graph":{"id":patch_graph,"nodes":[],"edges":[],"output":null},"output_trim":1.0},
            "channel":{"id":channel,"mix":{"volume":1.0,"pan":0.0,"mute":false},"inserts":{"id":channel_graph,"nodes":[],"edges":[],"output":null},"insert_order":[]}
        })).unwrap());
    }
    for _ in 0..2 {
        let bus = batch.allocate().unwrap();
        let graph = batch.allocate().unwrap();
        candidate
            .returns
            .push(synth_project_v2::document::ReturnBus {
                id: bus,
                metadata: metadata(),
                mix: TrackPerformanceMix {
                    volume: UnitValue::try_from(1.0).unwrap(),
                    pan: Pan::CENTER,
                    mute: false,
                },
                effects: synth_project_v2::graph::GraphDefinition {
                    id: graph,
                    nodes: vec![],
                    edges: vec![],
                    output: None,
                },
                effect_order: vec![],
                sends: vec![],
            });
    }
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let instrument = candidate.instruments[0].id;
    let other_instrument = candidate.instruments[1].id;
    let patch = candidate.instruments[0].patch.id;
    let channel = candidate.instruments[0].channel.id;
    let other_channel = candidate.instruments[1].channel.id;
    let bus = candidate.returns[0].id;
    let other_bus = candidate.returns[1].id;
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    RoutingFixture {
        core: ApplicationCore::new(owner, limits()).unwrap(),
        instrument,
        other_instrument,
        patch,
        channel,
        other_channel,
        bus,
        other_bus,
    }
}
#[test]
fn track_channel_instance_patch_sidechain_and_return_routing_commit_one_revision() {
    let mut f = routed();
    let before = f.core.snapshot();
    let track = before.document().data().tracks[0].id();
    let mix = synth_project_v2::document::ChannelMix {
        volume: UnitValue::try_from(0.625).unwrap(),
        pan: Pan::try_from(-0.5).unwrap(),
        mute: true,
    };
    let tap = synth_project_v2::document::AudioTap {
        owner: synth_project_v2::document::AudioTapOwner::Bus(before.document().data().master.id),
        position: synth_project_v2::document::TapPosition::PreEffects,
    };
    let send = synth_project_v2::document::TrackSendBinding {
        target: f.bus,
        level: UnitValue::try_from(0.5).unwrap(),
        pre_fader: true,
        enabled: true,
    };
    let return_mix = TrackPerformanceMix {
        volume: UnitValue::try_from(0.25).unwrap(),
        pan: Pan::try_from(0.5).unwrap(),
        mute: false,
    };
    let return_send = synth_project_v2::document::ReturnSend {
        target: f.other_bus,
        level: UnitValue::try_from(0.125).unwrap(),
        enabled: true,
    };
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Track(TrackEdit::BindInstrument {
                    track,
                    instrument: Some(f.instrument),
                }),
                ProjectOperation::Track(TrackEdit::SetSends {
                    track,
                    sends: vec![send.clone()],
                }),
                ProjectOperation::Routing(RoutingEdit::SetChannelMix {
                    instrument: f.instrument,
                    channel: f.channel,
                    mix: mix.clone(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetInstanceTrim {
                    instrument: f.instrument,
                    trim: LinearGain::try_from(Gain::from(0.5)).unwrap(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetPatchTrim {
                    instrument: f.instrument,
                    patch: f.patch,
                    trim: LinearGain::try_from(Gain::from(0.75)).unwrap(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetSidechain {
                    instrument: f.instrument,
                    tap: Some(tap),
                }),
                ProjectOperation::Routing(RoutingEdit::SetReturnMix {
                    bus: f.bus,
                    mix: return_mix.clone(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetReturnSends {
                    bus: f.bus,
                    sends: vec![return_send.clone()],
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
    assert!(result.created().is_empty());
    assert_eq!(f.core.history().len(), 1);
    let after = f.core.snapshot();
    let data = after.document().data();
    assert_eq!(
        after.revision().ordinal().as_u64(),
        before.revision().ordinal().as_u64() + 1
    );
    assert_eq!(data.allocation, before.document().data().allocation);
    let Track::Instrument(t) = &data.tracks[0] else {
        panic!()
    };
    assert_eq!(t.instrument, Some(f.instrument));
    assert_eq!(t.sends, vec![send]);
    assert_eq!(data.instruments[0].channel.mix, mix);
    assert_eq!(data.instruments[0].trim.as_gain(), Gain::from(0.5));
    assert_eq!(
        data.instruments[0].patch.output_trim.as_gain(),
        Gain::from(0.75)
    );
    assert_eq!(data.instruments[0].performance.sidechain, Some(tap));
    assert_eq!(data.returns[0].mix, return_mix);
    assert_eq!(data.returns[0].sends, vec![return_send]);
    assert_eq!(
        data.instruments.iter().find(|i| i.id == f.other_instrument),
        before
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == f.other_instrument)
    );
    let mut affected = vec![
        EntityIdentity::of(track),
        EntityIdentity::of(f.instrument),
        EntityIdentity::of(f.patch),
        EntityIdentity::of(f.channel),
        EntityIdentity::of(f.bus),
    ];
    affected.sort();
    assert_eq!(result.affected(), affected);
}
#[test]
fn wrong_owned_channel_and_invalid_send_roles_refuse_the_whole_routing_edit() {
    let mut f = routed();
    let before = f.core.snapshot();
    let track = before.document().data().tracks[0].id();
    let mix = synth_project_v2::document::ChannelMix {
        volume: UnitValue::try_from(0.5).unwrap(),
        pan: Pan::CENTER,
        mute: false,
    };
    let refused = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Routing(RoutingEdit::SetInstanceTrim {
                    instrument: f.instrument,
                    trim: LinearGain::try_from(Gain::from(0.5)).unwrap(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetChannelMix {
                    instrument: f.instrument,
                    channel: f.other_channel,
                    mix,
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    assert_eq!(
        refused.diagnostics()[0].path,
        DiagnosticPath::Entity(EntityIdentity::of(f.other_channel))
    );
    let refused = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Track(TrackEdit::SetSends {
                track,
                sends: vec![synth_project_v2::document::TrackSendBinding {
                    target: before.document().data().master.id,
                    level: UnitValue::try_from(1.0).unwrap(),
                    pre_fader: false,
                    enabled: true,
                }],
            })),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    assert!(f.core.history().is_empty());
}
#[test]
fn an_unchanged_instance_edit_does_not_claim_its_changed_child_channel() {
    let mut f = routed();
    let before = f.core.snapshot();
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Routing(RoutingEdit::SetInstanceTrim {
                    instrument: f.instrument,
                    trim: before.document().data().instruments[0].trim,
                }),
                ProjectOperation::Routing(RoutingEdit::SetChannelMix {
                    instrument: f.instrument,
                    channel: f.channel,
                    mix: synth_project_v2::document::ChannelMix {
                        volume: UnitValue::try_from(0.5).unwrap(),
                        pan: Pan::CENTER,
                        mute: false,
                    },
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.affected(), &[EntityIdentity::of(f.channel)]);
    assert_eq!(result.compile_impact(), CompileImpact::Controls);
}
#[test]
fn invalid_effect_order_and_guessed_new_edge_targets_publish_nothing() {
    let (mut core, graph, first, second) = pair();
    let before = core.snapshot();
    let prospective =
        EdgeId::try_from(before.document().data().allocation.high_water().as_u64() + 1).unwrap();
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::Connect(connection(graph, first, second))),
                ProjectOperation::Graph(GraphEdit::Disconnect {
                    graph,
                    edge: prospective,
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    assert!(core.history().is_empty());
    let refused = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Graph(GraphEdit::SetEffectOrder {
                graph,
                order: vec![first],
            })),
        )
        .unwrap();
    assert_unchanged(&core, &before, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::InvalidOperation
    );
}

#[test]
fn unchanged_bus_control_does_not_claim_the_graphs_changed_effect_order() {
    let (mut core, graph, first, second) = pair();
    let before = core.snapshot();
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Routing(RoutingEdit::SetMasterVolume {
                    master: before.document().data().master.id,
                    volume: before.document().data().master.volume,
                }),
                ProjectOperation::Graph(GraphEdit::SetEffectOrder {
                    graph,
                    order: vec![second, first],
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.affected(), &[EntityIdentity::of(graph)]);
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
}

#[test]
fn track_creation_targets_cannot_guess_another_staged_creation() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let prospective =
        TrackId::try_from(before.document().data().allocation.high_water().as_u64() + 1).unwrap();
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                create_track(),
                ProjectOperation::CreateTrack(CreateTrack::Automation {
                    metadata: metadata(),
                    enabled: true,
                    target: Some(TargetOwner::Track(prospective)),
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &result);
    assert_eq!(
        result.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    assert_eq!(
        result.diagnostics()[0].path,
        DiagnosticPath::Entity(EntityIdentity::of(prospective))
    );
    assert!(core.history().is_empty());
}

#[test]
fn instrument_fork_copies_owned_nodes_and_layouts_and_rebinds_selected_track_in_one_commit() {
    let f = routed();
    let mut candidate = f.core.snapshot().document().candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let node = batch.allocate().unwrap();
    let layout: synth_project_v2::identity::EditorLayoutId = batch.allocate().unwrap();
    candidate.instruments[0].patch.graph.nodes.push(GraphNode {
        id: node,
        description: "Copied native node".into(),
        definition: candidate.master.effects.nodes[0].definition.clone(),
    });
    let graph = candidate.instruments[0].patch.graph.id;
    candidate.instruments[0].patch.graph.output = Some(GraphEndpoint {
        node,
        port: port("out"),
    });
    candidate.editor.layouts.push(serde_json::from_value(serde_json::json!({"id":layout,"version":2,"scope":{"kind":"graph","graph":graph},"nodes":[{"node":node,"position":{"x":13.0,"y":21.0}}],"groups":[],"viewport":null})).unwrap());
    let Track::Instrument(track) = &mut candidate.tracks[0] else {
        panic!()
    };
    track.instrument = Some(f.instrument);
    let track_id = track.id;
    let selected_before = track.clone();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, f.core.snapshot().assets().clone())
        .unwrap();
    let mut core = ApplicationCore::new(owner, limits()).unwrap();
    let before = core.snapshot();
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::ForkInstrument(ForkInstrument {
                source: f.instrument,
                rebind_tracks: vec![track_id],
            })),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
    assert_eq!(core.history().len(), 1);
    let after = core.snapshot();
    let copy = after
        .document()
        .data()
        .instruments
        .iter()
        .find(|i| {
            !before
                .document()
                .data()
                .instruments
                .iter()
                .any(|old| old.id == i.id)
        })
        .unwrap();
    let source = &before.document().data().instruments[0];
    assert_ne!(copy.id, source.id);
    assert_ne!(copy.patch.id, source.patch.id);
    assert_ne!(copy.patch.graph.id, source.patch.graph.id);
    assert_ne!(copy.channel.id, source.channel.id);
    assert_ne!(copy.channel.inserts.id, source.channel.inserts.id);
    assert_ne!(copy.patch.graph.nodes[0].id, node);
    assert_eq!(
        copy.patch.graph.nodes[0].definition,
        source.patch.graph.nodes[0].definition
    );
    assert_eq!(copy.performance, source.performance);
    assert_eq!(copy.trim, source.trim);
    assert_eq!(copy.channel.mix, source.channel.mix);
    assert_eq!(
        after
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == source.id),
        Some(source)
    );
    let Track::Instrument(selected_after) = &after.document().data().tracks[0] else {
        panic!()
    };
    let mut expected = selected_before;
    expected.instrument = Some(copy.id);
    assert_eq!(selected_after, &expected);
    let new_layout = after.document().data().editor.layouts.iter().find(|l| l.id != layout && matches!(l.scope,synth_project_v2::editor::EditorLayoutScope::Graph {graph} if graph == copy.patch.graph.id)).unwrap();
    assert_eq!(new_layout.nodes[0].node, copy.patch.graph.nodes[0].id);
    assert_eq!(
        new_layout.nodes[0].position,
        before
            .document()
            .data()
            .editor
            .layouts
            .iter()
            .find(|l| l.id == layout)
            .unwrap()
            .nodes[0]
            .position
    );
    for id in result.created() {
        assert!(id.ordinal().as_u64() > before.document().data().allocation.high_water().as_u64());
    }
    assert!(result.affected().contains(&EntityIdentity::of(track_id)));
    assert!(
        result
            .created()
            .iter()
            .all(|id| result.affected().contains(id))
    );
}
#[test]
fn standalone_fork_repeated_empty_selection_duplicates_and_mixed_compounds_refuse_atomically() {
    let mut f = routed();
    let before = f.core.snapshot();
    let fork = ProjectOperation::ForkInstrument(ForkInstrument {
        source: f.instrument,
        rebind_tracks: vec![],
    });
    let denied = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![create_track(), fork.clone()]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &denied);
    assert_eq!(
        denied.diagnostics()[0].code,
        DiagnosticCode::InvalidOperation
    );
    let first = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(fork.clone()),
        )
        .unwrap();
    assert_eq!(first.effect(), OperationEffect::Complete);
    let first_after = f.core.snapshot();
    assert_eq!(
        first_after.document().data().tracks,
        before.document().data().tracks
    );
    let second = f
        .core
        .execute(first_after.revision().expected(), AtomicEdit::single(fork))
        .unwrap();
    assert_eq!(second.effect(), OperationEffect::Complete);
    assert!(
        first
            .created()
            .iter()
            .all(|id| !second.created().contains(id))
    );
    assert_eq!(f.core.history().len(), 2);
}
#[test]
fn fork_refuses_unbound_or_duplicate_track_selection_without_allocating_or_publishing() {
    let mut f = routed();
    let before = f.core.snapshot();
    let track = before.document().data().tracks[0].id();
    let denied = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::ForkInstrument(ForkInstrument {
                source: f.instrument,
                rebind_tracks: vec![track],
            })),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &denied);
    assert_eq!(
        denied.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
    let bound = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Track(TrackEdit::BindInstrument {
                track,
                instrument: Some(f.instrument),
            })),
        )
        .unwrap();
    assert_eq!(bound.effect(), OperationEffect::Complete);
    let before = f.core.snapshot();
    let denied = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::ForkInstrument(ForkInstrument {
                source: f.instrument,
                rebind_tracks: vec![track, track],
            })),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &denied);
    assert_eq!(
        denied.diagnostics()[0].code,
        DiagnosticCode::InvalidOperation
    );
}
#[test]
fn fork_host_budgets_and_stale_revision_refuse_the_complete_prepared_copy() {
    let f = routed();
    for limits in [
        ApplicationLimits {
            copy_entities: synth_project_v2::authoring::copy::CopyEntityCount::new(0),
            ..limits()
        },
        ApplicationLimits {
            history_units: HistoryUnitCount::new(0),
            ..limits()
        },
        ApplicationLimits {
            preparation_bytes: PreparationByteCount::new(0),
            copy_entities: synth_project_v2::authoring::copy::CopyEntityCount::new(4096),
            copy_choices: synth_project_v2::authoring::copy::CopyChoiceCount::new(4096),
            ..limits()
        },
    ] {
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(
                f.core.snapshot().document().candidate(),
                f.core.snapshot().assets().clone(),
            )
            .unwrap();
        let mut core = ApplicationCore::new(owner, limits).unwrap();
        let before = core.snapshot();
        let denied = core
            .execute(
                before.revision().expected(),
                AtomicEdit::single(ProjectOperation::ForkInstrument(ForkInstrument {
                    source: f.instrument,
                    rebind_tracks: vec![],
                })),
            )
            .unwrap();
        assert_unchanged(&core, &before, &denied);
        assert_eq!(denied.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
        assert_eq!(core.history().len(), 0);
    }
    let mut core = f.core;
    let before = core.snapshot();
    let changed = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(create_track()),
        )
        .unwrap();
    assert_eq!(changed.effect(), OperationEffect::Complete);
    let after = core.snapshot();
    let denied = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::ForkInstrument(ForkInstrument {
                source: f.instrument,
                rebind_tracks: vec![],
            })),
        )
        .unwrap();
    assert_unchanged(&core, &after, &denied);
    assert_eq!(denied.diagnostics()[0].code, DiagnosticCode::StaleRevision);
}
