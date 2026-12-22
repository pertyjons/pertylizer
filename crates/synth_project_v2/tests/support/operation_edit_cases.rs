//! Cross-family conformance of the application-owned editing vocabulary.
#[path = "operation_instrument_cases.rs"]
mod instrument_cases;
use super::*;
use std::collections::BTreeSet;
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
    let mut affected = [EntityIdentity::of(graph), EntityIdentity::of(edge.id)];
    affected.sort();
    assert_eq!(
        committed.affected(),
        affected
            .iter()
            .copied()
            .map(AffectedReference::Entity)
            .collect::<Vec<_>>()
    );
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
    assert_eq!(
        result.affected(),
        &[AffectedReference::Entity(EntityIdentity::of(first))]
    );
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
    let mut affected = [
        EntityIdentity::of(graph),
        EntityIdentity::of(edge),
        EntityIdentity::of(second),
    ];
    affected.sort();
    assert_eq!(
        result.affected(),
        affected
            .iter()
            .copied()
            .map(AffectedReference::Entity)
            .collect::<Vec<_>>()
    );
    assert_eq!(core.history().len(), 2);
    assert_compound_history_round_trip(&mut core, &before, &after);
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
    let repaired = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Editor(EditorEdit::RemoveNodeReferences {
                    layout,
                    node: second,
                }),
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
    assert_eq!(repaired.effect(), OperationEffect::Complete);
    let after = core.snapshot();
    let retained = after
        .document()
        .data()
        .editor
        .layouts
        .iter()
        .find(|l| l.id == layout)
        .unwrap();
    assert!(retained.nodes.is_empty());
    assert_eq!(retained.groups.len(), 1);
    assert_eq!(retained.groups[0].id, group);
    assert_eq!(retained.groups[0].name, "Retained group");
    assert!(retained.groups[0].members.is_empty());
    assert!(retained.groups[0].inputs.is_empty());
    assert!(
        repaired
            .affected()
            .contains(&AffectedReference::Entity(EntityIdentity::of(group)))
    );
    assert!(
        repaired
            .affected()
            .contains(&AffectedReference::Entity(EntityIdentity::of(layout)))
    );
    assert!(
        !repaired
            .affected()
            .contains(&AffectedReference::ProjectEditor)
    );
    assert_compound_history_round_trip(&mut core, &before, &after);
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
    assert_eq!(
        label.affected(),
        &[AffectedReference::Entity(EntityIdentity::of(track))]
    );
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
                    volume: LinearGain::try_from(Gain::new(0.25).unwrap()).unwrap(),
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
    let mut affected = [EntityIdentity::of(track), EntityIdentity::of(lane)];
    affected.sort();
    assert_eq!(
        created.affected(),
        affected
            .iter()
            .copied()
            .map(AffectedReference::Entity)
            .collect::<Vec<_>>()
    );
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
    assert_eq!(
        changed.affected(),
        &[AffectedReference::Entity(EntityIdentity::of(lane))]
    );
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
    assert_eq!(
        deleted.affected(),
        affected
            .iter()
            .copied()
            .map(AffectedReference::Entity)
            .collect::<Vec<_>>()
    );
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
    let pitch = synth_core_v2::MidiNote::new(72_u8).unwrap();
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
    assert_eq!(
        changed.affected(),
        &[AffectedReference::Entity(EntityIdentity::of(note))]
    );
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
                    trim: LinearGain::try_from(Gain::new(0.5).unwrap()).unwrap(),
                }),
                ProjectOperation::Routing(RoutingEdit::SetPatchTrim {
                    instrument: f.instrument,
                    patch: f.patch,
                    trim: LinearGain::try_from(Gain::new(0.75).unwrap()).unwrap(),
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
    assert_eq!(data.instruments[0].trim.as_gain(), Gain::new(0.5).unwrap());
    assert_eq!(
        data.instruments[0].patch.output_trim.as_gain(),
        Gain::new(0.75).unwrap()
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
    let mut affected = [
        EntityIdentity::of(track),
        EntityIdentity::of(f.instrument),
        EntityIdentity::of(f.patch),
        EntityIdentity::of(f.channel),
        EntityIdentity::of(f.bus),
    ];
    affected.sort();
    assert_eq!(
        result.affected(),
        affected
            .iter()
            .copied()
            .map(AffectedReference::Entity)
            .collect::<Vec<_>>()
    );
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
                    trim: LinearGain::try_from(Gain::new(0.5).unwrap()).unwrap(),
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
    assert_eq!(
        result.affected(),
        &[AffectedReference::Entity(EntityIdentity::of(f.channel))]
    );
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
    assert_eq!(
        refused.diagnostics()[0].message,
        format!("effect order for graph {graph} omits node {second}")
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
    assert_eq!(
        result.affected(),
        &[AffectedReference::Entity(EntityIdentity::of(graph))]
    );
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
    assert!(
        result
            .affected()
            .contains(&AffectedReference::Entity(EntityIdentity::of(track_id)))
    );
    assert!(
        result
            .created()
            .iter()
            .all(|id| result.affected().contains(&AffectedReference::Entity(*id)))
    );
    assert_compound_history_round_trip(&mut core, &before, &after);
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
            history_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
            restoration_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(
                1 << 30,
            ),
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

fn factory_graph(nodes: usize) -> GraphDraft {
    GraphDraft {
        nodes: (0..nodes)
            .map(|_| NodeDraft {
                description: "Factory amplifier".into(),
                factory: NativeNodeFactory::Amplifier(AmplifierDefinition {
                    level: LinearGain::try_from(Gain::new(0.75).unwrap()).unwrap(),
                    pan: Pan::CENTER,
                    cv_bipolar: false,
                }),
            })
            .collect(),
        connections: if nodes > 1 {
            vec![FactoryConnection {
                from: FactoryEndpoint {
                    node: FactoryNodePosition::new(0),
                    port: port("out"),
                },
                to: FactoryEndpoint {
                    node: FactoryNodePosition::new(1),
                    port: port("in"),
                },
            }]
        } else {
            vec![]
        },
        output: if nodes > 0 {
            Some(FactoryEndpoint {
                node: FactoryNodePosition::new(nodes - 1),
                port: port("out"),
            })
        } else {
            None
        },
    }
}
fn instrument_factory(f: &RoutingFixture) -> InstrumentDraft {
    let snapshot = f.core.snapshot();
    let source = &snapshot.document().data().instruments[0];
    let Track::Instrument(track) = &snapshot.document().data().tracks[0] else {
        panic!()
    };
    InstrumentDraft {
        name: "New independent instrument".into(),
        description: "Complete authored native factory".into(),
        category: source.category,
        color: source.color,
        performance: source.performance.clone(),
        trim: source.trim,
        patch: PatchDraft {
            metadata: source.patch.metadata.clone(),
            output_trim: source.patch.output_trim,
            graph: factory_graph(2),
        },
        channel: ChannelDraft {
            mix: source.channel.mix.clone(),
            graph: factory_graph(1),
            order: vec![FactoryNodePosition::new(0)],
        },
        track: Some(BoundTrackDraft {
            metadata: track.metadata.clone(),
            mix: track.mix.clone(),
            sends: track.sends.clone(),
        }),
    }
}
fn note_factory(note: &synth_project_v2::notes::Note) -> NoteDraft {
    NoteDraft {
        start: note.start,
        duration: note.duration,
        pitch: note.pitch,
        velocity: note.velocity,
        legato: note.legato,
        glide: note.glide.clone(),
        expression: note.expression.clone(),
        ornament: note.ornament.clone(),
        note_graph: note.note_graph,
    }
}
fn pattern_factory(snapshot: &ProjectSnapshot) -> PatternDraft {
    let pattern = &snapshot.document().data().patterns[0];
    PatternDraft {
        name: "Factory pattern".into(),
        description: "Retained complete notes".into(),
        length: pattern.length,
        note_graph: pattern.note_graph,
        notes: vec![note_factory(&pattern.notes[0])],
    }
}
#[test]
fn instrument_pattern_notes_and_placement_factory_publish_one_complete_atomic_revision() {
    let mut f = routed();
    let before = f.core.snapshot();
    let instrument = instrument_factory(&f);
    let note = before.document().data().patterns[0].notes[0].clone();
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::CreateInstrument(Box::new(instrument.clone())),
                ProjectOperation::CreatePattern(pattern_factory(&before)),
                ProjectOperation::AddNote {
                    pattern: PatternTarget::CreatedBy(OperationPosition::new(1)),
                    draft: note_factory(&note),
                },
                ProjectOperation::PlaceClip(PlaceClip {
                    source: ClipSource::LocalPattern {
                        pattern: OperationPosition::new(1),
                        transpose: Transpose::try_from(synth_core_v2::Semitones::ZERO).unwrap(),
                        gain: LinearGain::try_from(Gain::UNITY).unwrap(),
                    },
                    track: TrackTarget::CreatedBy(OperationPosition::new(0)),
                    start: SongTick::new(960),
                    length_override: None,
                    loop_mode: LoopMode::Clip,
                    node_bindings: vec![],
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(f.core.history().len(), 1);
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
    let after = f.core.snapshot();
    let data = after.document().data();
    let created = data
        .instruments
        .iter()
        .find(|i| i.name == instrument.name)
        .unwrap();
    assert_eq!(created.description, instrument.description);
    assert_eq!(created.performance, instrument.performance);
    assert_eq!(created.patch.metadata, instrument.patch.metadata);
    assert_eq!(created.channel.mix, instrument.channel.mix);
    assert_eq!(created.patch.graph.nodes.len(), 2);
    assert_eq!(created.patch.graph.edges.len(), 1);
    assert_eq!(
        created.patch.graph.edges[0].from.node,
        created.patch.graph.nodes[0].id
    );
    assert_eq!(
        created.patch.graph.edges[0].to.node,
        created.patch.graph.nodes[1].id
    );
    assert_eq!(
        created.channel.insert_order,
        vec![created.channel.inserts.nodes[0].id]
    );
    let pattern = data
        .patterns
        .iter()
        .find(|p| p.name == "Factory pattern")
        .unwrap();
    assert_eq!(pattern.notes.len(), 2);
    assert_eq!(
        pattern.note_order,
        pattern.notes.iter().map(|n| n.id).collect::<Vec<_>>()
    );
    for actual in &pattern.notes {
        let mut expected = note.clone();
        expected.id = actual.id;
        assert_eq!(&expected, actual);
    }
    let placement = data.placements.last().unwrap();
    let synth_project_v2::timeline::Placement::Pattern(placement) = placement else {
        panic!()
    };
    assert_eq!(placement.pattern, pattern.id);
    let Track::Instrument(track) = data.tracks.last().unwrap() else {
        panic!()
    };
    assert_eq!(track.instrument, Some(created.id));
    assert_eq!(placement.track, track.id);
    assert!(result.created().iter().all(
        |id| id.ordinal().as_u64() > before.document().data().allocation.high_water().as_u64()
    ));
}
#[test]
fn final_invalid_factory_note_and_local_endpoint_roll_back_every_created_object() {
    let mut f = routed();
    let before = f.core.snapshot();
    let instrument = instrument_factory(&f);
    let mut bad_note = note_factory(&before.document().data().patterns[0].notes[0]);
    bad_note.start = synth_project_v2::notes::ClipTick::new(u64::MAX);
    bad_note.duration = Some(synth_project_v2::notes::TickSpan::new(1));
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::CreateInstrument(Box::new(instrument.clone())),
                ProjectOperation::CreatePattern(pattern_factory(&before)),
                ProjectOperation::AddNote {
                    pattern: PatternTarget::CreatedBy(OperationPosition::new(1)),
                    draft: bad_note,
                },
            ]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &result);
    assert_eq!(f.core.history().len(), 0);
    let mut invalid = instrument;
    invalid.patch.graph.output.as_mut().unwrap().node = FactoryNodePosition::new(100);
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::CreateInstrument(Box::new(invalid))),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &result);
}
#[test]
fn factories_never_authorize_predicted_graph_node_or_pattern_ids() {
    let mut f = routed();
    let before = f.core.snapshot();
    let high = before.document().data().allocation.high_water().as_u64();
    let graph = GraphId::try_from(high + 4).unwrap();
    let node = NodeId::try_from(high + 5).unwrap();
    for operation in [
        ProjectOperation::AddNode {
            graph: GraphTarget::Existing(graph),
            draft: factory_graph(1).nodes.remove(0),
        },
        ProjectOperation::SetParameterBase {
            graph,
            node,
            value: ParameterBaseValue::AmplifierPan(Pan::CENTER),
        },
    ] {
        let result = f
            .core
            .execute(
                before.revision().expected(),
                AtomicEdit::new(vec![
                    ProjectOperation::CreateInstrument(Box::new(instrument_factory(&f))),
                    operation,
                ]),
            )
            .unwrap();
        assert_unchanged(&f.core, &before, &result);
        assert_eq!(
            result.diagnostics()[0].code,
            DiagnosticCode::ReferenceMissing
        );
    }
    let pattern = PatternId::try_from(high + 1).unwrap();
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::CreatePattern(pattern_factory(&before)),
                ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern),
                    draft: note_factory(&before.document().data().patterns[0].notes[0]),
                },
            ]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &result);
}
#[test]
fn script_bindings_replace_the_table_and_must_name_nodes_of_the_scripts_graph() {
    use synth_project_v2::{
        authoring::presentation,
        script_bindings::{
            ScriptBinding, ScriptBindingTable, ScriptBindingTarget, ScriptModuleInstance,
            ScriptModuleSelector,
        },
        scripts::ScriptDomain,
        values::{ParameterKey, PortKey},
    };
    let mut f = routed();
    let before = f.core.snapshot();
    let data = before.document().data();
    let voice = data.instruments[0].patch.graph.id;
    let elsewhere = data.master.effects.nodes[0].id;
    let add = |factory| ProjectOperation::AddNode {
        graph: GraphTarget::Existing(voice),
        draft: NodeDraft {
            description: String::new(),
            factory,
        },
    };
    let created = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                add(NativeNodeFactory::Lfo(
                    presentation::lfo::creation_preset().unwrap(),
                )),
                add(NativeNodeFactory::Script {
                    domain: ScriptDomain::Control,
                    source: "src wobble = lfo-1.out\nout1 = wobble".to_owned().into(),
                    reserve_names: Vec::new(),
                }),
            ]),
        )
        .unwrap();
    assert_eq!(created.effect(), OperationEffect::Complete);
    let snapshot = f.core.snapshot();
    let nodes = &snapshot.document().data().instruments[0].patch.graph.nodes;
    let find =
        |wanted: fn(&NodeDefinition) -> bool| nodes.iter().find(|n| wanted(&n.definition)).unwrap();
    let lfo = find(|d| matches!(d, NodeDefinition::Lfo(_))).id;
    let script = find(|d| matches!(d, NodeDefinition::Script(_))).id;
    let table = |node: NodeId| {
        ScriptBindingTable::new(vec![ScriptBinding {
            selector: ScriptModuleSelector::new(
                ParameterKey::try_from("lfo".to_owned()).unwrap(),
                ScriptModuleInstance::new(1),
                ParameterKey::try_from("out".to_owned()).unwrap(),
            )
            .unwrap(),
            target: ScriptBindingTarget::Signal {
                node,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
        }])
        .unwrap()
    };
    let bind = |node: NodeId, target: NodeId| ProjectOperation::SetScriptBindings {
        graph: GraphTarget::Existing(voice),
        node: NodeTarget::Existing(node),
        bindings: table(target),
    };
    // Source and bindings change together in one edit.
    let bound = f
        .core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::SetScriptSource {
                    graph: GraphTarget::Existing(voice),
                    node: NodeTarget::Existing(script),
                    source: "src wobble = lfo-1.out\nout1 = wobble * 0.5"
                        .to_owned()
                        .into(),
                    reserve_names: Vec::new(),
                },
                bind(script, lfo),
            ]),
        )
        .unwrap();
    assert_eq!(bound.effect(), OperationEffect::Complete);
    let current = f.core.snapshot();
    let NodeDefinition::Script(definition) = &current.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| n.id == script)
        .unwrap()
        .definition
    else {
        unreachable!()
    };
    assert_eq!(definition.bindings(), &table(lfo));
    assert!(definition.source().as_str().ends_with("* 0.5"));
    // A target in another graph, or a node that is no Script, refuses the edit.
    for operation in [bind(script, elsewhere), bind(lfo, lfo)] {
        let refused = f
            .core
            .execute(current.revision().expected(), AtomicEdit::single(operation))
            .unwrap();
        assert_unchanged(&f.core, &current, &refused);
    }
}

#[test]
fn set_script_bindings_validates_target_ports_and_parameter_keys() {
    use synth_project_v2::{
        authoring::presentation,
        choices::ModMatrixGridSize,
        mod_matrix::ModulationParameterLayer,
        script_bindings::{
            ScriptAudioChannel, ScriptAudioLayout, ScriptBinding, ScriptBindingTable,
            ScriptBindingTarget, ScriptModuleInstance, ScriptModuleSelector,
            ScriptParameterAddress, ScriptParameterRepresentation,
        },
        scripts::ScriptDomain,
        values::{ParameterKey, PortKey},
    };

    let mut f = routed();
    let before = f.core.snapshot();
    let voice = before.document().data().instruments[0].patch.graph.id;
    let add = |factory| ProjectOperation::AddNode {
        graph: GraphTarget::Existing(voice),
        draft: NodeDraft {
            description: String::new(),
            factory,
        },
    };
    let created = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                add(NativeNodeFactory::Script {
                    domain: ScriptDomain::Control,
                    source: "out1 = 0".to_owned().into(),
                    reserve_names: Vec::new(),
                }),
                add(NativeNodeFactory::Script {
                    domain: ScriptDomain::AudioStereo,
                    source: "out_l = 0\nout_r = 0".to_owned().into(),
                    reserve_names: Vec::new(),
                }),
                add(NativeNodeFactory::Lfo(
                    presentation::lfo::creation_preset().unwrap(),
                )),
                add(NativeNodeFactory::Filter(
                    presentation::filter::creation_preset().unwrap(),
                )),
                add(NativeNodeFactory::Oscillator(
                    presentation::oscillator_preset().unwrap(),
                )),
                add(NativeNodeFactory::ModMatrix(ModMatrixGridSize::Grid2x2)),
            ]),
        )
        .unwrap();
    assert_eq!(created.effect(), OperationEffect::Complete);

    let snap = f.core.snapshot();
    let nodes = &snap.document().data().instruments[0].patch.graph.nodes;
    let find =
        |pred: fn(&NodeDefinition) -> bool| nodes.iter().find(|n| pred(&n.definition)).unwrap().id;
    let script =
        find(|d| matches!(d, NodeDefinition::Script(s) if s.domain() == ScriptDomain::Control));
    let audio_script =
        find(|d| matches!(d, NodeDefinition::Script(s) if s.domain() == ScriptDomain::AudioStereo));
    let lfo = find(|d| matches!(d, NodeDefinition::Lfo(_)));
    let filter = find(|d| matches!(d, NodeDefinition::Filter(_)));
    let osc = find(|d| matches!(d, NodeDefinition::Oscillator(_)));
    let matrix = find(|d| matches!(d, NodeDefinition::ModMatrix(_)));

    let selector = |m: &str, k: &str| {
        ScriptModuleSelector::new(
            ParameterKey::try_from(m.to_owned()).unwrap(),
            ScriptModuleInstance::new(1),
            ParameterKey::try_from(k.to_owned()).unwrap(),
        )
        .unwrap()
    };
    let bind_target = |sel: ScriptModuleSelector, target: ScriptBindingTarget| {
        ProjectOperation::SetScriptBindings {
            graph: GraphTarget::Existing(voice),
            node: NodeTarget::Existing(script),
            bindings: ScriptBindingTable::new(vec![ScriptBinding {
                selector: sel,
                target,
            }])
            .unwrap(),
        }
    };
    let param = |node: NodeId, key: &str| ScriptBindingTarget::Parameter {
        address: ScriptParameterAddress::Native {
            node,
            parameter: ParameterKey::try_from(key.to_owned()).unwrap(),
        },
        layer: ModulationParameterLayer::Base,
        representation: ScriptParameterRepresentation::NormalizedDescriptor,
    };

    // Valid output ports, audio output ports, Script domain ports, static fields, and
    // Grid2x2-scoped matrix keys (`slot_1_amount..slot_4_amount`) succeed.
    let valid_table = ScriptBindingTable::new(vec![
        ScriptBinding {
            selector: selector("lfo", "out"),
            target: ScriptBindingTarget::Signal {
                node: lfo,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
        },
        ScriptBinding {
            selector: selector("osc", "out"),
            target: ScriptBindingTarget::AudioSignal {
                node: osc,
                port: PortKey::try_from("out".to_owned()).unwrap(),
                layout: ScriptAudioLayout::Mono,
                channel: ScriptAudioChannel::Mono,
            },
        },
        ScriptBinding {
            selector: selector("scr", "out_l"),
            target: ScriptBindingTarget::AudioSignal {
                node: audio_script,
                port: PortKey::try_from("out_l".to_owned()).unwrap(),
                layout: ScriptAudioLayout::Stereo,
                channel: ScriptAudioChannel::Left,
            },
        },
        ScriptBinding {
            selector: selector("flt", "cutoff"),
            target: param(filter, "cutoff"),
        },
        ScriptBinding {
            selector: selector("mm", "slot_4_amount"),
            target: param(matrix, "slot_4_amount"),
        },
        ScriptBinding {
            selector: selector("mm", "grid_size"),
            target: param(matrix, "grid_size"),
        },
    ])
    .unwrap();
    let accepted = f
        .core
        .execute(
            snap.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetScriptBindings {
                graph: GraphTarget::Existing(voice),
                node: NodeTarget::Existing(script),
                bindings: valid_table,
            }),
        )
        .unwrap();
    assert_eq!(accepted.effect(), OperationEffect::Complete);
    let current = f.core.snapshot();
    let missing_node = NodeId::try_from(999_999).unwrap();

    // Invalid ports, wrong Script domain ports, Native address on Script node, missing target
    // node, and ModMatrix slots outside Grid2x2 (`slot_0_amount`, `slot_5_amount`, `slot_17_amount`)
    // must all be refused cleanly.
    let invalid_cases = vec![
        bind_target(
            selector("lfo", "bogus"),
            ScriptBindingTarget::Signal {
                node: lfo,
                port: PortKey::try_from("bogus_port".to_owned()).unwrap(),
            },
        ),
        bind_target(
            selector("flt", "in"),
            ScriptBindingTarget::Signal {
                node: filter,
                port: PortKey::try_from("in".to_owned()).unwrap(),
            },
        ),
        bind_target(
            selector("lfo", "out"),
            ScriptBindingTarget::AudioSignal {
                node: lfo,
                port: PortKey::try_from("out".to_owned()).unwrap(),
                layout: ScriptAudioLayout::Mono,
                channel: ScriptAudioChannel::Mono,
            },
        ),
        bind_target(
            selector("scr", "out1"),
            ScriptBindingTarget::AudioSignal {
                node: script,
                port: PortKey::try_from("out1".to_owned()).unwrap(),
                layout: ScriptAudioLayout::Mono,
                channel: ScriptAudioChannel::Mono,
            },
        ),
        bind_target(
            selector("scr", "out1"),
            ScriptBindingTarget::Signal {
                node: audio_script,
                port: PortKey::try_from("out1".to_owned()).unwrap(),
            },
        ),
        bind_target(selector("scr", "cutoff"), param(script, "cutoff")),
        bind_target(
            selector("ghost", "out"),
            ScriptBindingTarget::Signal {
                node: missing_node,
                port: PortKey::try_from("out".to_owned()).unwrap(),
            },
        ),
        bind_target(selector("flt", "nonexistent"), param(filter, "nonexistent")),
        bind_target(
            selector("mm", "slot_0_amount"),
            param(matrix, "slot_0_amount"),
        ),
        bind_target(
            selector("mm", "slot_5_amount"),
            param(matrix, "slot_5_amount"),
        ),
        bind_target(
            selector("mm", "slot_17_amount"),
            param(matrix, "slot_17_amount"),
        ),
    ];
    for op in invalid_cases {
        let refused = f
            .core
            .execute(current.revision().expected(), AtomicEdit::single(op))
            .unwrap();
        assert_unchanged(&f.core, &current, &refused);
    }
}

#[test]
fn an_added_mod_matrix_starts_empty_and_its_routes_must_name_nodes_of_its_graph() {
    use synth_project_v2::authoring::{parameter_fields::FieldChange, presentation};
    let mut f = routed();
    let before = f.core.snapshot();
    let data = before.document().data();
    let voice = data.instruments[0].patch.graph.id;
    let elsewhere = data.master.effects.nodes[0].id;
    let add = |factory| ProjectOperation::AddNode {
        graph: GraphTarget::Existing(voice),
        draft: NodeDraft {
            description: String::new(),
            factory,
        },
    };
    let created = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                add(NativeNodeFactory::Lfo(
                    presentation::lfo::creation_preset().unwrap(),
                )),
                add(NativeNodeFactory::Filter(
                    presentation::filter::creation_preset().unwrap(),
                )),
                add(NativeNodeFactory::ModMatrix(
                    synth_project_v2::choices::ModMatrixGridSize::Grid2x2,
                )),
            ]),
        )
        .unwrap();
    assert_eq!(created.effect(), OperationEffect::Complete);
    let snapshot = f.core.snapshot();
    let nodes = &snapshot.document().data().instruments[0].patch.graph.nodes;
    let find =
        |wanted: fn(&NodeDefinition) -> bool| nodes.iter().find(|n| wanted(&n.definition)).unwrap();
    let lfo = find(|d| matches!(d, NodeDefinition::Lfo(_))).id;
    let filter = find(|d| matches!(d, NodeDefinition::Filter(_))).id;
    let matrix = find(|d| matches!(d, NodeDefinition::ModMatrix(_)));
    let NodeDefinition::ModMatrix(definition) = &matrix.definition else {
        unreachable!()
    };
    assert_eq!(
        definition.grid_size(),
        synth_project_v2::choices::ModMatrixGridSize::Grid2x2
    );
    for (index, slot) in definition.slots().iter().enumerate() {
        assert_eq!(usize::from(slot.position.as_u8()), index);
        assert!(slot.enabled && slot.source.is_none() && slot.destination.is_none());
        assert!(slot.script.is_none());
        assert_eq!(slot.amount.as_bipolar().as_f32(), 0.0);
    }
    let matrix = matrix.id;
    let write = |path: &str, token: String| ProjectOperation::SetParameterField {
        node: matrix,
        change: FieldChange::new(path, &token).unwrap(),
    };
    let source = |node: NodeId| {
        format!(
            r#"{{"signal":{{"node":"{}","port":"out"}}}}"#,
            node.as_u64()
        )
    };
    let destination = |node: NodeId| {
        format!(
            r#"{{"node":"{}","parameter":{{"native":"cutoff"}}}}"#,
            node.as_u64()
        )
    };
    let routed = f
        .core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::new(vec![
                write("/slots/3/source", source(lfo)),
                write("/slots/3/destination", destination(filter)),
            ]),
        )
        .unwrap();
    assert_eq!(routed.effect(), OperationEffect::Complete);
    // A node of another graph, or of none, refuses the whole edit.
    let current = f.core.snapshot();
    let missing =
        NodeId::try_from(current.document().data().allocation.high_water().as_u64() + 7).unwrap();
    for operation in [elsewhere, missing].into_iter().flat_map(|node| {
        [
            write("/slots/4/source", source(node)),
            write("/slots/4/destination", destination(node)),
        ]
    }) {
        let refused = f
            .core
            .execute(current.revision().expected(), AtomicEdit::single(operation))
            .unwrap();
        assert_unchanged(&f.core, &current, &refused);
    }
}
#[test]
fn script_factory_and_source_commit_preserve_invalid_text_state_and_reservation_history() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let graph = before.document().data().master.effects.id;
    let invalid = "syntax error { never compile";
    let first = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph),
                draft: NodeDraft {
                    description: "Script authoring".into(),
                    factory: NativeNodeFactory::Script {
                        domain: synth_project_v2::scripts::ScriptDomain::AudioMono,
                        source: invalid.to_owned().into(),
                        reserve_names: vec![key("alpha")],
                    },
                },
            }),
        )
        .unwrap();
    assert_eq!(first.effect(), OperationEffect::Complete);
    assert_eq!(first.created().len(), 2);
    let after = core.snapshot();
    let node = after
        .document()
        .data()
        .master
        .effects
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Script(_)))
        .unwrap();
    let id = node.id;
    let NodeDefinition::Script(original) = &node.definition else {
        panic!()
    };
    assert_eq!(original.source().as_str(), invalid);
    let changed = "also invalid source ???";
    let operation = ProjectOperation::SetScriptSource {
        graph: GraphTarget::Existing(graph),
        node: NodeTarget::Existing(id),
        source: changed.to_owned().into(),
        reserve_names: vec![key("beta")],
    };
    let result = core
        .execute(
            after.revision().expected(),
            AtomicEdit::single(operation.clone()),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.created().len(), 0);
    let snapshot = core.snapshot();
    let node = snapshot
        .document()
        .data()
        .master
        .effects
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap();
    let NodeDefinition::Script(actual) = &node.definition else {
        panic!()
    };
    assert_eq!(actual.source().as_str(), changed);
    assert_eq!(actual.state(), original.state());
    assert_eq!(actual.bindings(), original.bindings());
    assert_eq!(
        actual.parameters().get(&key("alpha")),
        original.parameters().get(&key("alpha"))
    );
    assert!(actual.parameters().get(&key("beta")).is_some());
    let noop = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::single(operation),
        )
        .unwrap();
    assert_unchanged(&core, &snapshot, &noop);
    assert!(noop.diagnostics().is_empty());
    let old_order = before.document().data().master.effect_order.clone();
    let deleted = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Graph(GraphEdit::SetEffectOrder {
                    graph,
                    order: old_order,
                }),
                ProjectOperation::Delete(DeleteEntity::Node { graph, node: id }),
            ]),
        )
        .unwrap();
    assert_eq!(deleted.effect(), OperationEffect::Complete);
    assert!(
        deleted
            .affected()
            .contains(&AffectedReference::Entity(EntityIdentity::of(
                actual.state()
            )))
    );
}

#[test]
fn local_node_outputs_connect_configure_and_publish_exact_configuration_atomically() {
    let (mut core, graph, first, second) = pair();
    let before = core.snapshot();
    let config = AmplifierDefinition {
        level: LinearGain::try_from(Gain::new(0.625).unwrap()).unwrap(),
        pan: Pan::try_from(0.375).unwrap(),
        cv_bipolar: true,
    };
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::AddNode {
                    graph: GraphTarget::Existing(graph),
                    draft: factory_graph(1).nodes.remove(0),
                },
                ProjectOperation::LocalGraph(LocalGraphEdit::Connect {
                    graph: GraphTarget::Existing(graph),
                    from: LocalEndpoint {
                        node: NodeTarget::Existing(first),
                        port: port("out"),
                    },
                    to: LocalEndpoint {
                        node: NodeTarget::AddedBy(OperationPosition::new(0)),
                        port: port("in"),
                    },
                }),
                ProjectOperation::SetNodeConfiguration {
                    graph: GraphTarget::Existing(graph),
                    node: NodeTarget::AddedBy(OperationPosition::new(0)),
                    configuration: NativeNodeFactory::Amplifier(config.clone()),
                },
                ProjectOperation::LocalGraph(LocalGraphEdit::SetOutput {
                    graph: GraphTarget::Existing(graph),
                    output: Some(LocalEndpoint {
                        node: NodeTarget::AddedBy(OperationPosition::new(0)),
                        port: port("out"),
                    }),
                }),
                ProjectOperation::LocalGraph(LocalGraphEdit::SetEffectOrder {
                    graph: GraphTarget::Existing(graph),
                    order: vec![
                        NodeTarget::Existing(second),
                        NodeTarget::AddedBy(OperationPosition::new(0)),
                        NodeTarget::Existing(first),
                    ],
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(core.history().len(), 1);
    let after = core.snapshot();
    let node = after.document().data().master.effects.nodes.last().unwrap();
    assert_eq!(node.definition, NodeDefinition::Amplifier(config));
    assert_eq!(
        after.document().data().master.effect_order,
        vec![second, node.id, first]
    );
    assert_eq!(
        after.document().data().master.effects.edges[0].to.node,
        node.id
    );
    let changed = core
        .execute(
            after.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNodeDescription {
                graph: GraphTarget::Existing(graph),
                node: NodeTarget::Existing(node.id),
                description: "Presentation only".into(),
            }),
        )
        .unwrap();
    assert_eq!(changed.effect(), OperationEffect::Complete);
    assert_eq!(changed.compile_impact(), CompileImpact::None);
}
#[test]
fn instrument_local_outputs_bind_existing_track_and_editor_focus_without_guessed_ids() {
    let mut f = routed();
    let before = f.core.snapshot();
    let track = before.document().data().tracks[0].id();
    let mut draft = instrument_factory(&f);
    draft.track = None;
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::CreateInstrument(Box::new(draft)),
                ProjectOperation::BindInstrument {
                    track: TrackTarget::Existing(track),
                    instrument: Some(InstrumentTarget::CreatedBy(OperationPosition::new(0))),
                },
                ProjectOperation::Editor(EditorEdit::SetFocusedInstrument(Some(
                    InstrumentTarget::CreatedBy(OperationPosition::new(0)),
                ))),
                ProjectOperation::SetNodeDescription {
                    graph: GraphTarget::Instrument {
                        operation: OperationPosition::new(0),
                        graph: InstrumentGraph::Patch,
                    },
                    node: NodeTarget::Instrument {
                        operation: OperationPosition::new(0),
                        graph: InstrumentGraph::Patch,
                        node: FactoryNodePosition::new(1),
                    },
                    description: "Qualified factory node".into(),
                },
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert!(
        result
            .affected()
            .contains(&AffectedReference::ProjectEditor)
    );
    let after = f.core.snapshot();
    let id = after.document().data().editor.focused_instrument.unwrap();
    let copy = after
        .document()
        .data()
        .instruments
        .iter()
        .find(|i| i.id == id)
        .unwrap();
    assert_eq!(
        copy.patch.graph.nodes[1].description,
        "Qualified factory node"
    );
    let Track::Instrument(bound) = &after.document().data().tracks[0] else {
        panic!()
    };
    assert_eq!(bound.instrument, Some(id));
    let refused = f
        .core
        .execute(
            after.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNodeDescription {
                graph: GraphTarget::Existing(copy.channel.inserts.id),
                node: NodeTarget::Existing(copy.patch.graph.nodes[0].id),
                description: "Wrong owner".into(),
            }),
        )
        .unwrap();
    assert_unchanged(&f.core, &after, &refused);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
}
#[test]
fn note_replacement_pattern_shortening_and_explicit_editor_cleanup_preserve_authored_data() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let pattern = before.document().data().patterns[0].id;
    let note = before.document().data().patterns[0].notes[0].id;
    let lane = synth_project_v2::editor::VoiceLaneIndex::new(1);
    let editor = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Editor(EditorEdit::SetNoteLane {
                note,
                lane: Some(lane),
            })),
        )
        .unwrap();
    assert_eq!(editor.effect(), OperationEffect::Complete);
    assert_eq!(editor.compile_impact(), CompileImpact::None);
    assert_eq!(editor.affected(), &[AffectedReference::ProjectEditor]);
    let snapshot = core.snapshot();
    let mut draft = note_factory(&snapshot.document().data().patterns[0].notes[0]);
    draft.start = synth_project_v2::notes::ClipTick::new(4000);
    draft.pitch = synth_core_v2::MidiNote::new(79_u8).unwrap();
    let edited = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Musical(MusicalEdit::ReplaceNote {
                    pattern: PatternTarget::Existing(pattern),
                    note,
                    draft: draft.clone(),
                }),
                ProjectOperation::Musical(MusicalEdit::SetPatternProperties {
                    pattern: PatternTarget::Existing(pattern),
                    properties: PatternProperties {
                        name: "Shortened".into(),
                        description: "Hidden onset retained".into(),
                        length: synth_project_v2::patterns::ClipLength::try_from(32).unwrap(),
                        note_graph: snapshot.document().data().patterns[0].note_graph,
                    },
                }),
            ]),
        )
        .unwrap();
    assert_eq!(edited.effect(), OperationEffect::Complete);
    let snapshot = core.snapshot();
    let actual = &snapshot.document().data().patterns[0].notes[0];
    assert_eq!(actual.start, draft.start);
    assert_eq!(actual.pitch, draft.pitch);
    assert_eq!(actual.glide, draft.glide);
    assert_eq!(actual.expression, draft.expression);
    assert_eq!(actual.ornament, draft.ornament);
    let denied = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Note {
                pattern,
                note,
            })),
        )
        .unwrap();
    assert_unchanged(&core, &snapshot, &denied);
    assert_eq!(denied.diagnostics()[0].code, DiagnosticCode::ReferenceInUse);
    let deleted = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Delete(DeleteEntity::Note { pattern, note }),
                ProjectOperation::Editor(EditorEdit::SetNoteLane { note, lane: None }),
            ]),
        )
        .unwrap();
    assert_eq!(deleted.effect(), OperationEffect::Complete);
    assert!(
        deleted
            .affected()
            .contains(&AffectedReference::ProjectEditor)
    );
    assert!(
        core.snapshot().document().data().patterns[0]
            .notes
            .is_empty()
    );
    assert!(
        core.snapshot().document().data().patterns[0]
            .note_order
            .is_empty()
    );
}
#[test]
fn instrument_deletion_refuses_editor_focus_until_explicit_clear() {
    let mut f = routed();
    let before = f.core.snapshot();
    let focused = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Editor(EditorEdit::SetFocusedInstrument(
                Some(InstrumentTarget::Existing(f.instrument)),
            ))),
        )
        .unwrap();
    assert_eq!(focused.effect(), OperationEffect::Complete);
    assert_eq!(focused.compile_impact(), CompileImpact::None);
    let snapshot = f.core.snapshot();
    let denied = f
        .core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Instrument(
                f.instrument,
            ))),
        )
        .unwrap();
    assert_unchanged(&f.core, &snapshot, &denied);
    assert_eq!(denied.diagnostics()[0].code, DiagnosticCode::ReferenceInUse);
    let deleted = f
        .core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Editor(EditorEdit::SetFocusedInstrument(None)),
                ProjectOperation::Delete(DeleteEntity::Instrument(f.instrument)),
            ]),
        )
        .unwrap();
    assert_eq!(deleted.effect(), OperationEffect::Complete);
    assert!(
        deleted
            .affected()
            .contains(&AffectedReference::ProjectEditor)
    );
    assert_eq!(f.core.snapshot().document().data().instruments.len(), 1);
}

#[test]
fn local_wrong_kind_forward_and_cross_graph_dependencies_refuse_the_entire_transaction() {
    let mut f = routed();
    let before = f.core.snapshot();
    let graph = before.document().data().master.effects.id;
    let denied = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::LocalGraph(LocalGraphEdit::SetOutput {
                    graph: GraphTarget::Existing(graph),
                    output: Some(LocalEndpoint {
                        node: NodeTarget::AddedBy(OperationPosition::new(1)),
                        port: port("out"),
                    }),
                }),
                ProjectOperation::AddNode {
                    graph: GraphTarget::Existing(graph),
                    draft: factory_graph(1).nodes.remove(0),
                },
            ]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &denied);
    let denied = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::CreateInstrument(Box::new(instrument_factory(&f))),
                ProjectOperation::LocalGraph(LocalGraphEdit::SetOutput {
                    graph: GraphTarget::Instrument {
                        operation: OperationPosition::new(0),
                        graph: InstrumentGraph::Channel,
                    },
                    output: Some(LocalEndpoint {
                        node: NodeTarget::Instrument {
                            operation: OperationPosition::new(0),
                            graph: InstrumentGraph::Patch,
                            node: FactoryNodePosition::new(0),
                        },
                        port: port("out"),
                    }),
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &denied);
    assert_eq!(
        denied.diagnostics()[0].code,
        DiagnosticCode::ReferenceMissing
    );
}
#[test]
fn named_script_values_require_explicit_reservations_and_never_replace_state_or_history() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let graph = before.document().data().master.effects.id;
    let value = synth_project_v2::script_parameters::ScriptKnobValue::try_from(0.625).unwrap();
    let create = ProjectOperation::AddNode {
        graph: GraphTarget::Existing(graph),
        draft: NodeDraft {
            description: "Named Script values".into(),
            factory: NativeNodeFactory::Script {
                domain: synth_project_v2::scripts::ScriptDomain::AudioMono,
                source: "invalid text retained".to_owned().into(),
                reserve_names: vec![key("gain")],
            },
        },
    };
    let denied = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                create.clone(),
                ProjectOperation::SetScriptValues {
                    graph: GraphTarget::Existing(graph),
                    node: NodeTarget::AddedBy(OperationPosition::new(0)),
                    values: vec![ScriptValue {
                        name: key("guessed"),
                        value,
                    }],
                },
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &denied);
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                create,
                ProjectOperation::SetScriptValues {
                    graph: GraphTarget::Existing(graph),
                    node: NodeTarget::AddedBy(OperationPosition::new(0)),
                    values: vec![ScriptValue {
                        name: key("gain"),
                        value,
                    }],
                },
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.created().len(), 2);
    let after = core.snapshot();
    let definition = after
        .document()
        .data()
        .master
        .effects
        .nodes
        .iter()
        .find_map(|n| {
            if let NodeDefinition::Script(s) = &n.definition {
                Some(s)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(definition.source().as_str(), "invalid text retained");
    assert_eq!(definition.parameters().entries().len(), 1);
    assert_eq!(definition.parameter_state().values()[0].value, value);
}
#[test]
fn pattern_deletion_requires_placement_cleanup_and_keeps_the_allocation_floor() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let pattern = before.document().data().patterns[0].id;
    let denied = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Delete(DeleteEntity::Pattern(pattern))),
        )
        .unwrap();
    assert_unchanged(&core, &before, &denied);
    assert_eq!(denied.diagnostics()[0].code, DiagnosticCode::ReferenceInUse);
    let placement = before.document().data().placements[0].id();
    let removed = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Delete(DeleteEntity::Placement(placement)),
                ProjectOperation::Delete(DeleteEntity::Pattern(pattern)),
            ]),
        )
        .unwrap();
    assert_eq!(removed.effect(), OperationEffect::Complete);
    assert!(core.snapshot().document().data().patterns.is_empty());
    assert_eq!(
        core.snapshot().document().data().allocation,
        before.document().data().allocation
    );
}

#[test]
fn incremental_instrument_graph_factory_uses_only_qualified_local_outputs() {
    let mut f = routed();
    let before = f.core.snapshot();
    let mut draft = instrument_factory(&f);
    draft.patch.graph = factory_graph(0);
    draft.channel.graph = factory_graph(0);
    draft.channel.order.clear();
    draft.track = None;
    let graph = GraphTarget::Instrument {
        operation: OperationPosition::new(0),
        graph: InstrumentGraph::Patch,
    };
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::CreateInstrument(Box::new(draft)),
                ProjectOperation::AddNode {
                    graph,
                    draft: factory_graph(1).nodes.remove(0),
                },
                ProjectOperation::AddNode {
                    graph,
                    draft: factory_graph(1).nodes.remove(0),
                },
                ProjectOperation::LocalGraph(LocalGraphEdit::Connect {
                    graph,
                    from: LocalEndpoint {
                        node: NodeTarget::AddedBy(OperationPosition::new(1)),
                        port: port("out"),
                    },
                    to: LocalEndpoint {
                        node: NodeTarget::AddedBy(OperationPosition::new(2)),
                        port: port("in"),
                    },
                }),
                ProjectOperation::LocalGraph(LocalGraphEdit::SetOutput {
                    graph,
                    output: Some(LocalEndpoint {
                        node: NodeTarget::AddedBy(OperationPosition::new(2)),
                        port: port("out"),
                    }),
                }),
            ]),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(f.core.history().len(), 1);
    let after = f.core.snapshot();
    let created = after.document().data().instruments.last().unwrap();
    assert_eq!(created.patch.graph.nodes.len(), 2);
    assert_eq!(created.patch.graph.edges.len(), 1);
    assert_eq!(
        created.patch.graph.output.as_ref().unwrap().node,
        created.patch.graph.nodes[1].id
    );
}

#[test]
fn recorded_note_replace_is_onset_only_and_preserves_crossing_notes_and_tie_order() {
    let (mut core, _, _) = core(limits());
    let initial = core.snapshot();
    let pattern = initial.document().data().patterns[0].id;
    let original = initial.document().data().patterns[0].notes[0].clone();
    let window = NoteCommitWindow::new(
        synth_project_v2::notes::ClipTick::new(0),
        synth_project_v2::notes::ClipTick::new(200),
    )
    .unwrap();
    let drafts = [0, 25, 50, 100]
        .into_iter()
        .map(|start| RecordedNoteDraft {
            start: synth_project_v2::notes::ClipTick::new(start),
            duration: synth_project_v2::notes::TickSpan::new(150),
            pitch: synth_core_v2::MidiNote::new(60_u8).unwrap(),
            velocity: original.velocity,
        })
        .collect();
    let inserted = core
        .execute(
            initial.revision().expected(),
            AtomicEdit::single(ProjectOperation::CommitNotes(NoteCommit {
                pattern,
                window,
                mode: NoteCommitMode::Overdub,
                notes: drafts,
            })),
        )
        .unwrap();
    assert_eq!(inserted.effect(), OperationEffect::Complete);
    assert_eq!(inserted.created().len(), 4);
    let before = core.snapshot();
    let keep: Vec<_> = before.document().data().patterns[0]
        .notes
        .iter()
        .filter(|n| n.start.as_u64() < 25 || n.start.as_u64() >= 100)
        .cloned()
        .collect();
    let mut expected_order = before.document().data().patterns[0].note_order.clone();
    let removed: BTreeSet<_> = before.document().data().patterns[0]
        .notes
        .iter()
        .filter(|n| n.start.as_u64() >= 25 && n.start.as_u64() < 100)
        .map(|n| n.id)
        .collect();
    expected_order.retain(|id| !removed.contains(id));
    let window = NoteCommitWindow::new(
        synth_project_v2::notes::ClipTick::new(25),
        synth_project_v2::notes::ClipTick::new(100),
    )
    .unwrap();
    let draft = RecordedNoteDraft {
        start: synth_project_v2::notes::ClipTick::new(50),
        duration: synth_project_v2::notes::TickSpan::new(200),
        pitch: synth_core_v2::MidiNote::new(72_u8).unwrap(),
        velocity: original.velocity,
    };
    let committed = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::CommitNotes(NoteCommit {
                pattern,
                window,
                mode: NoteCommitMode::Replace,
                notes: vec![draft.clone(), draft],
            })),
        )
        .unwrap();
    assert_eq!(committed.effect(), OperationEffect::Complete);
    assert_eq!(committed.created().len(), 2);
    let after = core.snapshot();
    let actual = &after.document().data().patterns[0];
    for note in keep {
        assert!(actual.notes.contains(&note));
    }
    assert!(actual.notes.iter().all(|n| !removed.contains(&n.id)));
    assert_eq!(&actual.note_order[..expected_order.len()], expected_order);
    assert_eq!(actual.note_order.len(), expected_order.len() + 2);
    assert!(
        actual
            .notes
            .iter()
            .filter(|n| n.pitch == synth_core_v2::MidiNote::new(72_u8).unwrap())
            .all(|n| !n.legato
                && n.glide.is_none()
                && n.expression.is_none()
                && n.ornament.is_none()
                && n.note_graph.is_none())
    );
}
#[test]
fn recorded_note_replace_retained_editor_references_and_invalid_insertions_refuse_atomically() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let pattern = before.document().data().patterns[0].id;
    let note = before.document().data().patterns[0].notes[0].clone();
    let pinned = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::Editor(EditorEdit::SetNoteLane {
                note: note.id,
                lane: Some(synth_project_v2::editor::VoiceLaneIndex::new(0)),
            })),
        )
        .unwrap();
    assert_eq!(pinned.effect(), OperationEffect::Complete);
    let before = core.snapshot();
    let window = NoteCommitWindow::new(
        note.start,
        synth_project_v2::notes::ClipTick::new(note.start.as_u64() + 10),
    )
    .unwrap();
    let commit = NoteCommit {
        pattern,
        window,
        mode: NoteCommitMode::Replace,
        notes: vec![RecordedNoteDraft {
            start: note.start,
            duration: synth_project_v2::notes::TickSpan::new(20),
            pitch: note.pitch,
            velocity: note.velocity,
        }],
    };
    let denied = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::CommitNotes(commit)),
        )
        .unwrap();
    assert_unchanged(&core, &before, &denied);
    assert_eq!(denied.diagnostics()[0].code, DiagnosticCode::ReferenceInUse);
    let denied = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::CommitNotes(NoteCommit {
                pattern,
                window,
                mode: NoteCommitMode::Overdub,
                notes: vec![RecordedNoteDraft {
                    start: window.end(),
                    duration: synth_project_v2::notes::TickSpan::new(0),
                    pitch: note.pitch,
                    velocity: note.velocity,
                }],
            })),
        )
        .unwrap();
    assert_unchanged(&core, &before, &denied);
    let empty = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(ProjectOperation::CommitNotes(NoteCommit {
                pattern,
                window,
                mode: NoteCommitMode::Overdub,
                notes: vec![],
            })),
        )
        .unwrap();
    assert_unchanged(&core, &before, &empty);
    assert!(empty.diagnostics().is_empty());
}

#[test]
fn recorded_replace_refuses_to_discard_a_same_transaction_creation_as_an_invalid_intent() {
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let pattern = &before.document().data().patterns[0];
    let note = &pattern.notes[0];
    let window = NoteCommitWindow::new(
        note.start,
        synth_project_v2::notes::ClipTick::new(note.start.as_u64() + 1),
    )
    .unwrap();
    let result = core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::AddNote {
                    pattern: PatternTarget::Existing(pattern.id),
                    draft: note_factory(note),
                },
                ProjectOperation::CommitNotes(NoteCommit {
                    pattern: pattern.id,
                    window,
                    mode: NoteCommitMode::Replace,
                    notes: vec![],
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&core, &before, &result);
    assert_eq!(
        result.diagnostics()[0].code,
        DiagnosticCode::InvalidOperation
    );
    assert!(core.history().is_empty());
}

#[test]
fn patch_replacement_preserves_owner_identities_and_refuses_dangling_references_atomically() {
    let mut f = routed();
    let draft = instrument_factory(&f).patch;
    let before = f.core.snapshot();
    let original = before.document().data().instruments[0].clone();
    let replace = || ProjectOperation::ReplaceInstrumentPatch {
        instrument: f.instrument,
        draft: Box::new(draft.clone()),
    };
    let result = f
        .core
        .execute(before.revision().expected(), AtomicEdit::single(replace()))
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
    assert_eq!(result.created().len(), 3); // two nodes and one edge; no phantom graph ID
    let after = f.core.snapshot();
    let current = &after.document().data().instruments[0];
    assert_eq!(current.id, original.id);
    assert_eq!(current.patch.id, original.patch.id);
    assert_eq!(current.patch.graph.id, original.patch.graph.id);
    assert_eq!(current.channel, original.channel);
    assert_eq!(current.performance, original.performance);
    let node = current.patch.graph.nodes[0].id;
    let graph = current.patch.graph.id;
    let lane = f
        .core
        .execute(
            after.revision().expected(),
            AtomicEdit::single(ProjectOperation::Automation(AutomationEdit::Create(
                AutomationLaneDraft::Project {
                    target: absolute(node),
                    points: points(),
                },
            ))),
        )
        .unwrap();
    assert_eq!(lane.effect(), OperationEffect::Complete);
    let referenced = f.core.snapshot();
    let denied = f
        .core
        .execute(
            referenced.revision().expected(),
            AtomicEdit::single(replace()),
        )
        .unwrap();
    assert_unchanged(&f.core, &referenced, &denied);
    assert!(
        denied
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ReferenceInUse)
    );
    let lane = referenced.document().data().automation[0].id;
    let accepted = f
        .core
        .execute(
            referenced.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::Delete(DeleteEntity::AutomationLane {
                    owner: AutomationLaneOwner::Project,
                    lane,
                }),
                replace(),
            ]),
        )
        .unwrap();
    assert_eq!(accepted.effect(), OperationEffect::Complete);
    assert_eq!(
        f.core.snapshot().document().data().instruments[0]
            .patch
            .graph
            .id,
        graph
    );
    assert!(
        !f.core.snapshot().document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .any(|n| n.id == node)
    );
    let current = f.core.snapshot();
    let stale = f
        .core
        .execute(before.revision().expected(), AtomicEdit::single(replace()))
        .unwrap();
    assert_unchanged(&f.core, &current, &stale);
}

fn song_reset(snapshot: &ProjectSnapshot) -> ProjectOperation {
    ProjectOperation::ResetSong(SongReset {
        name: "Replacement song".into(),
        tempo: synth_project_v2::transport::TempoBpm::try_from(137.0).unwrap(),
        meter: snapshot.document().data().transport.default_meter,
        master_volume: LinearGain::try_from(Gain::UNITY).unwrap(),
    })
}
#[test]
fn song_replacement_publishes_new_arrangement_and_clears_old_bus_chains_as_one_revision() {
    let mut f = routed();
    let before = f.core.snapshot();
    let pattern = pattern_factory(&before);
    let mut track = match create_track() {
        ProjectOperation::CreateTrack(draft) => draft,
        _ => unreachable!(),
    };
    if let CreateTrack::Instrument { instrument, .. } = &mut track {
        *instrument = Some(f.instrument);
    }
    let replacement = AtomicEdit::new(vec![
        song_reset(&before),
        ProjectOperation::CreatePattern(pattern),
        ProjectOperation::CreateTrack(track),
        ProjectOperation::PlaceClip(PlaceClip {
            source: ClipSource::LocalPattern {
                pattern: OperationPosition::new(1),
                transpose: Transpose::try_from(synth_core_v2::Semitones::ZERO).unwrap(),
                gain: LinearGain::try_from(Gain::UNITY).unwrap(),
            },
            track: TrackTarget::CreatedBy(OperationPosition::new(2)),
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Clip,
            node_bindings: vec![],
        }),
    ]);
    let result = f
        .core
        .execute(before.revision().expected(), replacement)
        .unwrap();
    assert_eq!(
        result.effect(),
        OperationEffect::Complete,
        "{:?}",
        result.diagnostics()
    );
    assert_eq!(f.core.history().len(), 1);
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
    assert!(result.affected().contains(&AffectedReference::Song));
    let after = f.core.snapshot();
    let data = after.document().data();
    assert_eq!(data.metadata.name, "Replacement song");
    assert_eq!(data.transport.default_tempo.as_f64(), 137.0);
    assert!(data.returns.is_empty());
    assert!(data.master.effects.nodes.is_empty());
    assert!(data.master.effect_order.is_empty());
    assert_eq!(data.master.id, before.document().data().master.id);
    assert_eq!(data.instruments, before.document().data().instruments);
    assert_eq!(data.sampling, before.document().data().sampling);
    assert_eq!(
        (
            data.patterns.len(),
            data.tracks.len(),
            data.placements.len()
        ),
        (1, 1, 1)
    );
    assert_ne!(data.patterns[0].id, before.document().data().patterns[0].id);
    assert_ne!(data.tracks[0].id(), before.document().data().tracks[0].id());
    assert!(data.automation_clips.is_empty());
    assert!(data.automation.is_empty());
    let stale = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(song_reset(&before)),
        )
        .unwrap();
    assert_unchanged(&f.core, &after, &stale);
    assert_compound_history_round_trip(&mut f.core, &before, &after);
}

#[test]
fn song_replacement_invalid_final_placement_rolls_back_reset_factories_and_identity_allocation() {
    let mut f = routed();
    let before = f.core.snapshot();
    let result = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![
                song_reset(&before),
                ProjectOperation::CreatePattern(pattern_factory(&before)),
                ProjectOperation::PlaceClip(PlaceClip {
                    source: ClipSource::LocalPattern {
                        pattern: OperationPosition::new(1),
                        transpose: Transpose::try_from(synth_core_v2::Semitones::ZERO).unwrap(),
                        gain: LinearGain::try_from(Gain::UNITY).unwrap(),
                    },
                    track: TrackTarget::Existing(before.document().data().tracks[0].id()),
                    start: SongTick::new(0),
                    length_override: None,
                    loop_mode: LoopMode::Clip,
                    node_bindings: vec![],
                }),
            ]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &result);
    let misplaced = f
        .core
        .execute(
            before.revision().expected(),
            AtomicEdit::new(vec![create_track(), song_reset(&before)]),
        )
        .unwrap();
    assert_unchanged(&f.core, &before, &misplaced);
}

#[test]
fn patch_replacement_refuses_staged_children_as_invalid_intent_without_publication() {
    let mut f = routed();
    let draft = instrument_factory(&f).patch;
    let instrument = f.instrument;
    let replace = || ProjectOperation::ReplaceInstrumentPatch {
        instrument,
        draft: Box::new(draft.clone()),
    };
    let seed = f
        .core
        .execute(
            f.core.snapshot().revision().expected(),
            AtomicEdit::single(replace()),
        )
        .unwrap();
    assert_eq!(seed.effect(), OperationEffect::Complete);
    let before = f.core.snapshot();
    let graph = &before.document().data().instruments[0].patch.graph;
    let history_units = f.core.history().len();
    let position = f.core.history_position();
    let cases = [
        vec![
            ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph.id),
                draft: draft.graph.nodes[0].clone(),
            },
            replace(),
        ],
        vec![replace(), replace()],
        vec![
            ProjectOperation::Graph(GraphEdit::Connect(GraphConnection {
                graph: graph.id,
                from: GraphEndpoint {
                    node: graph.nodes[1].id,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: graph.nodes[0].id,
                    port: port("in"),
                },
            })),
            replace(),
        ],
    ];
    for operations in cases {
        let denied = f
            .core
            .execute(before.revision().expected(), AtomicEdit::new(operations))
            .unwrap();
        assert_unchanged(&f.core, &before, &denied);
        assert_eq!(
            denied.diagnostics()[0].code,
            DiagnosticCode::InvalidOperation
        );
        assert_eq!(
            denied.diagnostics()[0].path,
            DiagnosticPath::Operation(OperationPosition::new(1))
        );
        assert_eq!(f.core.history().len(), history_units);
        assert_eq!(f.core.history_position(), position);
    }
    // Refusal does not consume persistent IDs or prevent an ordinary retry.
    let retry = f
        .core
        .execute(before.revision().expected(), AtomicEdit::single(replace()))
        .unwrap();
    assert_eq!(retry.effect(), OperationEffect::Complete);
    assert_eq!(
        retry.created()[0].ordinal().as_u64(),
        before.document().data().allocation.high_water().as_u64() + 1
    );
}

#[test]
fn placement_retiming_preserves_identity_and_refuses_overflow() {
    use synth_project_v2::timeline::Placement;
    let (mut core, _, _) = core(limits());
    let before = core.snapshot();
    let track = before.document().data().tracks[0].id();
    let initial = core
        .execute(
            before.revision().expected(),
            AtomicEdit::single(placement(&before, TrackTarget::Existing(track))),
        )
        .unwrap();
    assert_eq!(initial.effect(), OperationEffect::Complete);
    let placed = core.snapshot();
    let Placement::Pattern(p) = placed.document().data().placements.last().unwrap() else {
        panic!()
    };
    let edit = |start| {
        AtomicEdit::single(ProjectOperation::Musical(MusicalEdit::SetPlacement {
            placement: p.id,
            track,
            start: SongTick::new(start),
            length_override: Some(synth_project_v2::notes::TickSpan::new(1920)),
            loop_mode: LoopMode::Repeat,
            transpose: p.transpose,
            gain: p.gain,
        }))
    };
    let invalid = core
        .execute(placed.revision().expected(), edit(u64::MAX))
        .unwrap();
    assert_unchanged(&core, &placed, &invalid);
    let result = core
        .execute(placed.revision().expected(), edit(3840))
        .unwrap();
    assert_eq!(result.compile_impact(), CompileImpact::Plan);
    assert!(result.created().is_empty());
    let moved = core.snapshot();
    let Placement::Pattern(q) = moved.document().data().placements.last().unwrap() else {
        panic!()
    };
    assert_eq!(q.id, p.id);
    assert_eq!(q.pattern, p.pattern);
    assert_eq!(q.start, SongTick::new(3840));
    assert_eq!(q.loop_mode, LoopMode::Repeat);
}
