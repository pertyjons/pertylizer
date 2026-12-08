use super::*;
use crate::authoring::{
    application::{ApplicationReservation, ApplicationService},
    compilation::RuntimeDiagnostics,
    operations::{AtomicEdit, OperationReservation, OperationResult, ProjectOperation},
};

fn pitch(core: &ApplicationCore, value: u8) -> AtomicEdit {
    let snapshot = core.snapshot();
    let pattern = &snapshot.document().data().patterns[0];
    AtomicEdit::single(ProjectOperation::SetNotePitch {
        pattern: pattern.id,
        note: pattern.note_order[0],
        pitch: synth_core_v2::MidiNote::new(value).unwrap(),
    })
}
fn set_pitch(core: &mut ApplicationCore, value: u8) {
    let result = core
        .execute(core.snapshot().revision().expected(), pitch(core, value))
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
}
fn travel(core: &mut ApplicationCore, direction: HistoryDirection) -> OperationResult {
    let prepared = core
        .prepare_history(core.snapshot().revision().expected(), direction)
        .unwrap();
    core.finish_preparation(prepared).unwrap()
}

fn install_service_plan(service: &mut ApplicationService<()>) {
    let ticket = service.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        service.finish_compilation(ticket, Ok(())).unwrap(),
        crate::authoring::compilation::CompilationCompletion::Prepared
    ));
    let (_plan, token) = service.take_activation().unwrap().unwrap().into_parts();
    service.confirm_activation(token).unwrap();
    assert!(service.begin_compilation().unwrap().is_none());
}

#[test]
fn round_trip_restores_whole_transactions_as_fresh_revisions() {
    let mut core = super::super::tests::core();
    let initial = core.snapshot();
    let mut edit = pitch(&core, 62).0;
    edit.extend(pitch(&core, 63).0);
    // Both writes are one transaction; no intermediate undo state is exposed.
    let result = core
        .execute(initial.revision().expected(), AtomicEdit::new(edit))
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    let changed = core.snapshot();
    assert_eq!(core.history().len(), 1);
    let undone = travel(&mut core, HistoryDirection::Undo);
    assert_eq!(undone.effect(), OperationEffect::Complete);
    assert_eq!(undone.compile_impact(), CompileImpact::Plan);
    assert_eq!(core.snapshot().document(), initial.document());
    assert!(undone.result_revision().ordinal() > changed.revision().ordinal());
    assert_eq!(core.history_position().get(), 0);
    let redone = travel(&mut core, HistoryDirection::Redo);
    assert_eq!(redone.effect(), OperationEffect::Complete);
    assert_eq!(redone.compile_impact(), CompileImpact::Plan);
    assert_eq!(core.snapshot().document(), changed.document());
    assert!(redone.result_revision().ordinal() > undone.result_revision().ordinal());
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(core.history().len(), 1);
    assert_eq!(core.history()[0].operation(), result.id());
}

#[test]
fn only_successful_new_commits_discard_the_redo_branch() {
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    set_pitch(&mut core, 63);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    let noop = core
        .execute(
            core.snapshot().revision().expected(),
            AtomicEdit::new(vec![]),
        )
        .unwrap();
    assert_eq!(noop.effect(), OperationEffect::None);
    assert_eq!(core.history().len(), 2);
    assert_eq!(core.history_position().get(), 1);
    set_pitch(&mut core, 64);
    assert_eq!(core.history().len(), 2);
    assert_eq!(core.history_position().get(), 2);
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::None
    );
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(
        core.snapshot().document(),
        core.history()[0].after().document()
    );
}

#[test]
fn abandoned_stale_and_foreign_preparations_cannot_move_history() {
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    let expected = core.snapshot().revision().expected();
    drop(
        core.prepare_history(expected, HistoryDirection::Undo)
            .unwrap(),
    );
    assert_eq!(core.history_position().get(), 1);
    let prepared = core
        .prepare_history(expected, HistoryDirection::Undo)
        .unwrap();
    let mut other = super::super::tests::core();
    let OperationReservation::Foreign(prepared) = other.reserve(prepared) else {
        panic!("foreign history must retain its capability");
    };
    assert_eq!(other.history_position().get(), 0);
    set_pitch(&mut core, 63);
    let result = core.finish_preparation(prepared).unwrap();
    assert_eq!(result.effect(), OperationEffect::None);
    assert_eq!(result.diagnostics()[0].code, DiagnosticCode::StaleRevision);
    assert_eq!(core.history_position().get(), 2);
    assert_eq!(core.history().len(), 2);
}

#[test]
fn empty_history_still_checks_revision_and_exhaustion_is_atomic() {
    let mut core = super::super::tests::core();
    let initial = core.snapshot();
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::None
    );
    assert_eq!(core.snapshot().revision(), initial.revision());
    set_pitch(&mut core, 62);
    let prepared = core
        .prepare_history(initial.revision().expected(), HistoryDirection::Redo)
        .unwrap();
    let result = core.finish_preparation(prepared).unwrap();
    assert_eq!(result.diagnostics()[0].code, DiagnosticCode::StaleRevision);
    core.owner.exhaust_revision_for_test();
    let before = core.snapshot();
    let result = travel(&mut core, HistoryDirection::Undo);
    assert_eq!(result.effect(), OperationEffect::None);
    assert_eq!(
        result.diagnostics()[0].code,
        DiagnosticCode::CounterExhausted
    );
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.snapshot().document(), before.document());
}

#[test]
fn a_full_history_allows_restoration_and_branch_replacement() {
    let mut core = super::super::tests::core();
    core.limits.history_units = super::super::HistoryUnitCount::new(1);
    set_pitch(&mut core, 62);
    let refused = core
        .execute(core.snapshot().revision().expected(), pitch(&core, 63))
        .unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    set_pitch(&mut core, 64);
    assert_eq!(core.history().len(), 1);
}

#[test]
fn runtime_compile_failure_does_not_block_undo_or_rewrite_canonical_history() {
    let mut core = super::super::tests::core();
    let initial = core.snapshot();
    set_pitch(&mut core, 62);
    let mut service = ApplicationService::<()>::new(core);
    install_service_plan(&mut service);
    let audible = service.read().snapshot().revision();
    let prepared = service
        .prepare_history(
            service.read().snapshot().revision().expected(),
            HistoryDirection::Undo,
        )
        .unwrap();
    let ApplicationReservation::Ready(reserved) = service.reserve(prepared) else {
        panic!("undo refused");
    };
    let outcome = reserved.publish().schedule();
    assert_eq!(outcome.operation().effect(), OperationEffect::Complete);
    assert_eq!(outcome.operation().compile_impact(), CompileImpact::Plan);
    let ticket = service.begin_compilation().unwrap().unwrap();
    assert_eq!(
        ticket.snapshot().revision(),
        outcome.operation().result_revision()
    );
    assert_eq!(ticket.compile_impact(), CompileImpact::Plan);
    let _completion = service
        .finish_compilation(
            ticket,
            Err(
                RuntimeDiagnostics::new(vec![crate::authoring::compilation::RuntimeDiagnostic {
                    code: crate::authoring::compilation::RuntimeDiagnosticCode::CompilationFailed,
                    message: "history compile test".into(),
                }])
                .unwrap(),
            ),
        )
        .unwrap();
    assert_eq!(service.read().snapshot().document(), initial.document());
    assert_eq!(service.read().runtime().audible(), Some(audible));
    assert_eq!(service.history_position().get(), 0);
    assert_eq!(service.history().len(), 1);
    let prepared = service
        .prepare_history(
            service.read().snapshot().revision().expected(),
            HistoryDirection::Redo,
        )
        .unwrap();
    let ApplicationReservation::Ready(reserved) = service.reserve(prepared) else {
        panic!("redo refused");
    };
    assert_eq!(
        reserved.publish().schedule().operation().effect(),
        OperationEffect::Complete
    );
    assert_eq!(service.history_position().get(), 1);
}

#[test]
fn undo_keeps_allocation_floors_and_branch_creation_mints_fresh_ids() {
    use crate::{
        authoring::operations::{CreateTrack, TrackMetadata, TrackPerformanceMix},
        sampling::UnitValue,
        values::{Pan, ProjectColor},
    };
    fn creation() -> AtomicEdit {
        AtomicEdit::single(ProjectOperation::CreateTrack(CreateTrack::Instrument {
            metadata: TrackMetadata {
                name: "History creation".into(),
                description: String::new(),
                color: ProjectColor::new([0; 4]),
            },
            instrument: None,
            mix: TrackPerformanceMix {
                volume: UnitValue::try_from(1.0).unwrap(),
                pan: Pan::try_from(0.0).unwrap(),
                mute: false,
            },
            sends: vec![],
        }))
    }
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    let initial = core.snapshot();
    let original_limits = core.limits;
    core.limits.history_bytes = super::super::HistoryByteCount::new(0);
    let refused = core
        .execute(initial.revision().expected(), creation())
        .unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().document(), initial.document());
    core.limits = original_limits;
    let first = core
        .execute(initial.revision().expected(), creation())
        .unwrap();
    assert_eq!(first.effect(), OperationEffect::Complete);
    let high_water = core.snapshot().document().data().allocation.high_water();
    let created = first.created().to_vec();
    assert!(!created.is_empty());
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    let restored = core.snapshot();
    assert_eq!(
        restored.document().data().tracks,
        initial.document().data().tracks
    );
    assert_eq!(
        restored.document().data().allocation.high_water(),
        high_water
    );
    let restored_ids = travel(&mut core, HistoryDirection::Redo);
    assert_eq!(restored_ids.effect(), OperationEffect::Complete);
    assert!(restored_ids.created().is_empty());
    assert!(created.iter().all(|id| {
        restored_ids
            .affected()
            .contains(&super::super::AffectedReference::Entity(*id))
    }));
    assert_eq!(
        core.snapshot().document().data().tracks,
        core.history()[1].after().document().data().tracks
    );
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    let _trim = core
        .trim_history(super::super::HistoryUnitCount::new(1))
        .unwrap();
    assert_eq!(
        core.snapshot().document().data().allocation.high_water(),
        high_water
    );
    let next = core
        .execute(core.snapshot().revision().expected(), creation())
        .unwrap();
    assert_eq!(next.effect(), OperationEffect::Complete);
    assert!(next.created().iter().all(|id| !created.contains(id)));
    assert!(core.snapshot().document().data().allocation.high_water() > high_water);
}

#[test]
fn restoration_budget_refusal_preserves_document_and_position() {
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    let before = core.snapshot();
    let limits = core.limits;
    for document_limit in [false, true] {
        core.limits = limits;
        if document_limit {
            core.limits.document_bytes = super::super::DocumentByteCount::new(0);
        } else {
            core.limits.preparation_bytes = super::super::PreparationByteCount::new(0);
        }
        let result = travel(&mut core, HistoryDirection::Undo);
        assert_eq!(result.effect(), OperationEffect::None);
        assert_eq!(result.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
        assert_eq!(core.history_position().get(), 1);
        assert_eq!(core.snapshot().revision(), before.revision());
        assert_eq!(core.history().len(), 1);
    }
}

#[test]
fn history_publication_needs_no_allocation_and_pins_original_assets() {
    let mut core = super::super::tests::core();
    use crate::{
        assets::{
            CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate,
        },
        authoring::operations::{PcmSampleImport, SampleImportMetadata},
        sampling::{SampleDefaults, SampleOrigin, SampleSource},
    };
    let pcm = CanonicalAsset::from_pcm(
        PcmShape::new(
            SourceSampleRate::try_from(synth_core_v2::DeviceSampleRate::CD_QUALITY).unwrap(),
            SourceChannelCount::try_from(1).unwrap(),
            SourceFrameCount::try_from(65_536).unwrap(),
        ),
        &vec![0.25; 65_536],
    )
    .unwrap();
    let import = PcmSampleImport::new(
        pcm,
        None,
        SampleImportMetadata {
            name: "Pinned history PCM".into(),
            description: String::new(),
            defaults: SampleDefaults::new(None, None, None).unwrap(),
            source: SampleSource::new(SampleOrigin::Imported { path_hint: None }, None),
        },
        None,
    )
    .unwrap();
    let imported = core
        .execute(
            core.snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::ImportPcmSample(import)),
        )
        .unwrap();
    assert_eq!(imported.effect(), OperationEffect::Complete);
    let initial = core.snapshot();
    let assets = initial
        .assets()
        .iter()
        .map(|asset| asset.bytes().as_ptr())
        .collect::<Vec<_>>();
    assert!(!assets.is_empty());
    set_pitch(&mut core, 62);
    let prepared = core
        .prepare_history(
            core.snapshot().revision().expected(),
            HistoryDirection::Undo,
        )
        .unwrap();
    let OperationReservation::Ready(reserved) = core.reserve(prepared) else {
        panic!("undo reservation refused");
    };
    let mut result = None;
    let allocation = allocation_counter::measure(|| {
        result = Some(reserved.publish());
    });
    assert_eq!(allocation.count_total, 0);
    assert_eq!(result.unwrap().effect(), OperationEffect::Complete);
    assert_eq!(
        core.snapshot()
            .assets()
            .iter()
            .map(|asset| asset.bytes().as_ptr())
            .collect::<Vec<_>>(),
        assets
    );
    assert_eq!(
        core.history()[1]
            .before()
            .assets()
            .iter()
            .map(|asset| asset.bytes().as_ptr())
            .collect::<Vec<_>>(),
        assets
    );
    // The import itself disappears from current content, while its redo capture
    // pins the same blob. Restoring it must not copy or replace the payload.
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert!(core.snapshot().assets().iter().next().is_none());
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(
        core.snapshot()
            .assets()
            .iter()
            .map(|asset| asset.bytes().as_ptr())
            .collect::<Vec<_>>(),
        assets
    );
    let before = core.snapshot();
    core.limits.retained_asset_bytes = super::super::RetainedAssetByteCount::new(0);
    let refused = travel(&mut core, HistoryDirection::Undo);
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(core.snapshot().revision(), before.revision());
}

#[test]
fn script_name_reservations_survive_undo_absence_and_identical_content_restoration() {
    use crate::{
        authoring::operations::{GraphTarget, NativeNodeFactory, NodeDraft, NodeTarget},
        graph::NodeDefinition,
        scripts::ScriptDomain,
        values::ParameterKey,
    };
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    let graph = core.snapshot().document().data().master.effects.id;
    let alpha = ParameterKey::try_from("alpha".to_owned()).unwrap();
    let beta = ParameterKey::try_from("beta".to_owned()).unwrap();
    let created = core
        .execute(
            core.snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph),
                draft: NodeDraft {
                    description: "History Script".into(),
                    factory: NativeNodeFactory::Script {
                        domain: ScriptDomain::AudioMono,
                        source: "invalid text".to_owned().into(),
                        reserve_names: vec![alpha.clone()],
                    },
                },
            }),
        )
        .unwrap();
    assert_eq!(created.effect(), OperationEffect::Complete);
    let snapshot = core.snapshot();
    let node = snapshot
        .document()
        .data()
        .master
        .effects
        .nodes
        .iter()
        .find(|node| matches!(node.definition, NodeDefinition::Script(_)))
        .unwrap();
    let id = node.id;
    let original_limits = core.limits;
    core.limits.history_bytes = super::super::HistoryByteCount::new(0);
    let refused = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetScriptSource {
                graph: GraphTarget::Existing(graph),
                node: NodeTarget::Existing(id),
                source: "invalid text".to_owned().into(),
                reserve_names: vec![ParameterKey::try_from("refused_name".to_owned()).unwrap()],
            }),
        )
        .unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().document(), snapshot.document());
    core.limits = original_limits;
    let commit = core
        .execute(
            snapshot.revision().expected(),
            AtomicEdit::single(ProjectOperation::SetScriptSource {
                graph: GraphTarget::Existing(graph),
                node: NodeTarget::Existing(id),
                source: "invalid text".to_owned().into(),
                reserve_names: vec![beta],
            }),
        )
        .unwrap();
    assert_eq!(commit.effect(), OperationEffect::Complete);
    let with_names = core.snapshot();
    let NodeDefinition::Script(script) = &with_names
        .document()
        .data()
        .master
        .effects
        .nodes
        .iter()
        .find(|node| node.id == id)
        .unwrap()
        .definition
    else {
        panic!("Script expected")
    };
    assert_eq!(script.parameters().entries().len(), 2);
    assert!(
        script
            .parameters()
            .get(&ParameterKey::try_from("refused_name".to_owned()).unwrap())
            .is_none()
    );
    // Script-name floors add a reservation to the alpha-only target. Charge
    // the actual reconciled capture; spare capacities can differ between pins.
    let prepared = core
        .prepare_history(with_names.revision().expected(), HistoryDirection::Undo)
        .unwrap();
    let target = core.history()[2]
        .before()
        .document()
        .data()
        .master
        .effects
        .nodes
        .iter()
        .find(|node| node.id == id)
        .unwrap();
    let NodeDefinition::Script(target_script) = &target.definition else {
        panic!("Script expected")
    };
    assert_eq!(target_script.parameters().entries().len(), 1);
    let reconciled_quote = prepared
        .change
        .as_ref()
        .unwrap()
        .history
        .after
        .retained_storage_bytes()
        .unwrap()
        .as_u64();
    let restoration_limit = core.limits.restoration_bytes;
    core.limits.restoration_bytes = super::super::HistoryByteCount::new(reconciled_quote - 1);
    let refused = core.finish_preparation(prepared).unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().revision(), with_names.revision());
    core.limits.restoration_bytes = super::super::HistoryByteCount::new(reconciled_quote);
    // Undo only the reservation: floor reconciliation keeps both names, so the
    // document can be identical while the history position and revision change.
    let position_only = travel(&mut core, HistoryDirection::Undo);
    assert_eq!(position_only.effect(), OperationEffect::Complete);
    assert!(position_only.affected().is_empty());
    assert!(position_only.created().is_empty());
    assert_eq!(position_only.compile_impact(), CompileImpact::None);
    assert_eq!(core.snapshot().document(), with_names.document());
    assert!(core.snapshot().revision().ordinal() > with_names.revision().ordinal());
    assert_eq!(core.history_position().get(), 2);
    core.limits.restoration_bytes = restoration_limit;
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert!(
        core.snapshot()
            .document()
            .data()
            .master
            .effects
            .nodes
            .iter()
            .all(|node| node.id != id)
    );
    let _trim = core
        .trim_history(super::super::HistoryUnitCount::new(1))
        .unwrap();
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.snapshot().document(), with_names.document());
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.snapshot().document(), with_names.document());
    assert_eq!(core.history_position().get(), 2);
}

#[test]
fn editor_history_reports_actual_effects_without_requesting_compilation() {
    use crate::{
        authoring::operations::{AffectedReference, EditorEdit},
        editor::EditorRowCount,
    };
    let core = super::super::tests::core();
    let initial = core.snapshot();
    let mut grid = initial.document().data().editor.row_grid;
    grid.rows = EditorRowCount::try_from(32).unwrap();
    let mut service = ApplicationService::<()>::new(core);
    install_service_plan(&mut service);
    let edited = service
        .execute(
            initial.revision().expected(),
            AtomicEdit::single(ProjectOperation::Editor(EditorEdit::SetRowGrid(grid))),
        )
        .unwrap();
    assert_eq!(edited.operation().effect(), OperationEffect::Complete);
    assert_eq!(edited.operation().compile_impact(), CompileImpact::None);
    assert!(service.begin_compilation().unwrap().is_none());
    for direction in [HistoryDirection::Undo, HistoryDirection::Redo] {
        let prepared = service
            .prepare_history(service.read().snapshot().revision().expected(), direction)
            .unwrap();
        let ApplicationReservation::Ready(reserved) = service.reserve(prepared) else {
            panic!("editor history refused");
        };
        let result = reserved.publish().schedule();
        assert_eq!(result.operation().effect(), OperationEffect::Complete);
        assert_eq!(result.operation().compile_impact(), CompileImpact::None);
        assert_eq!(
            result.operation().affected(),
            &[AffectedReference::ProjectEditor]
        );
        assert!(service.begin_compilation().unwrap().is_none());
        if direction == HistoryDirection::Undo {
            assert_eq!(service.read().snapshot().document(), initial.document());
        } else {
            assert_eq!(
                service.read().snapshot().document().data().editor.row_grid,
                grid
            );
        }
    }
}

#[test]
fn retained_byte_refusal_preserves_redo_and_document() {
    use super::super::HistoryByteCount;
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    set_pitch(&mut core, 63);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    let before = core.snapshot();
    let retained = core.retained_history_bytes().unwrap();
    core.limits.history_bytes = HistoryByteCount::new(capacity_bytes(&core.history).unwrap());
    let refused = core
        .execute(before.revision().expected(), pitch(&core, 64))
        .unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.snapshot().document(), before.document());
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(core.history().len(), 2);
    assert_eq!(core.retained_history_bytes(), Some(retained));
    core.limits.history_bytes = retained;
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
}

#[test]
fn exact_retained_byte_limit_allows_full_history_restoration() {
    use super::super::HistoryByteCount;
    let mut core = super::super::tests::core();
    for index in 0..core.history.capacity() {
        set_pitch(&mut core, if index % 2 == 0 { 62 } else { 63 });
    }
    assert_eq!(core.history.len(), core.history.capacity());
    core.limits.history_bytes = core.retained_history_bytes().unwrap();
    for direction in [HistoryDirection::Undo, HistoryDirection::Redo] {
        let before = core.snapshot();
        let prepared = core
            .prepare_history(before.revision().expected(), direction)
            .unwrap();
        let quote = prepared
            .change
            .as_ref()
            .unwrap()
            .history
            .after
            .retained_storage_bytes()
            .unwrap()
            .as_u64();
        core.limits.restoration_bytes = HistoryByteCount::new(quote - 1);
        let result = core.finish_preparation(prepared).unwrap();
        assert_eq!(result.effect(), OperationEffect::None);
        assert_eq!(result.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
        assert_eq!(core.snapshot().revision(), before.revision());
        core.limits.restoration_bytes = HistoryByteCount::new(quote);
        assert_eq!(
            travel(&mut core, direction).effect(),
            OperationEffect::Complete
        );
    }
}

#[test]
fn reservation_rechecks_retention_without_publishing_or_losing_redo() {
    use super::super::HistoryByteCount;
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    set_pitch(&mut core, 63);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    let before = core.snapshot();
    let prepared = core
        .prepare(before.revision().expected(), pitch(&core, 64))
        .unwrap();
    core.limits.history_bytes = HistoryByteCount::new(0);
    let OperationReservation::Refused(result) = core.reserve(prepared) else {
        panic!("byte grant must be rechecked");
    };
    assert_eq!(result.effect(), OperationEffect::None);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(core.history().len(), 2);
    assert_eq!(result.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
}

#[test]
fn initial_history_capacity_and_current_snapshot_are_admitted() {
    use super::super::HistoryByteCount;
    let core = super::super::tests::core();
    let mut limits = core.limits;
    limits.history_bytes = HistoryByteCount::new(0);
    let owner = core.owner;
    assert!(matches!(
        ApplicationCore::new(owner, limits),
        Err(super::super::OperationAdmissionError::InitialHistoryLimit)
    ));
    let core = super::super::tests::core();
    limits = core.limits;
    limits.restoration_bytes = HistoryByteCount::new(0);
    assert!(matches!(
        ApplicationCore::new(core.owner, limits),
        Err(super::super::OperationAdmissionError::InitialHistoryLimit)
    ));
}

#[test]
fn replacement_at_physical_capacity_keeps_the_reserved_array() {
    let mut core = super::super::tests::core();
    let capacity = core.history.capacity();
    for index in 0..capacity {
        set_pitch(&mut core, if index % 2 == 0 { 62 } else { 63 });
    }
    assert_eq!(core.history.len(), capacity);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    set_pitch(&mut core, 64);
    assert_eq!(core.history.len(), capacity);
    assert_eq!(core.history.capacity(), capacity);
}

#[test]
fn forward_history_admission_is_exact_and_one_byte_under_refuses() {
    use super::super::HistoryByteCount;
    let mut core = super::super::tests::core();
    let before = core.snapshot();
    let prepared = core
        .prepare(before.revision().expected(), pitch(&core, 62))
        .unwrap();
    let quote = capacity_bytes(&core.history).unwrap()
        + entry_storage_bytes(&prepared.change.as_ref().unwrap().history).unwrap();
    core.limits.history_bytes = HistoryByteCount::new(quote - 1);
    let result = core
        .execute(before.revision().expected(), pitch(&core, 62))
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::None);
    assert_eq!(result.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert!(core.history().is_empty());
    core.limits.history_bytes = HistoryByteCount::new(quote);
    let result = core.finish_preparation(prepared).unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    assert_eq!(core.retained_history_bytes().unwrap().as_u64(), quote);
}

#[test]
fn initial_capacity_and_current_capture_accept_exact_grants() {
    use super::super::HistoryByteCount;
    let core = super::super::tests::core();
    let mut limits = core.limits;
    limits.history_bytes = core.retained_history_bytes().unwrap();
    limits.restoration_bytes =
        HistoryByteCount::new(core.snapshot().retained_storage_bytes().unwrap().as_u64());
    let core = ApplicationCore::new(core.owner, limits).unwrap();
    assert_eq!(core.retained_history_bytes(), Some(limits.history_bytes));
    let mut insufficient = limits;
    insufficient.history_bytes = HistoryByteCount::new(limits.history_bytes.as_u64() - 1);
    assert!(matches!(
        ApplicationCore::new(core.owner, insufficient),
        Err(super::super::OperationAdmissionError::InitialHistoryLimit)
    ));
}

#[test]
fn forward_reservation_rechecks_current_capture_grant() {
    use super::super::HistoryByteCount;
    let mut core = super::super::tests::core();
    let before = core.snapshot();
    let prepared = core
        .prepare(before.revision().expected(), pitch(&core, 62))
        .unwrap();
    core.limits.restoration_bytes = HistoryByteCount::new(0);
    let result = core.finish_preparation(prepared).unwrap();
    assert_eq!(result.effect(), OperationEffect::None);
    assert_eq!(result.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert!(core.history().is_empty());
}

#[test]
fn exact_branch_grant_counts_the_prefix_and_replacement_but_not_redo() {
    use super::super::HistoryByteCount;
    let mut core = super::super::tests::core();
    for pitch_value in [62, 63, 64] {
        set_pitch(&mut core, pitch_value);
    }
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.history_position().get(), 2);
    let before = core.snapshot();
    let prepared = core
        .prepare(before.revision().expected(), pitch(&core, 65))
        .unwrap();
    let quote = core
        .history
        .iter()
        .take(2)
        .fold(capacity_bytes(&core.history).unwrap(), |total, entry| {
            total + entry_storage_bytes(entry).unwrap()
        })
        + entry_storage_bytes(&prepared.change.as_ref().unwrap().history).unwrap();
    core.limits.history_bytes = HistoryByteCount::new(quote - 1);
    let refused = core
        .execute(before.revision().expected(), pitch(&core, 65))
        .unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.history_position().get(), 2);
    assert_eq!(core.history().len(), 3);
    core.limits.history_bytes = HistoryByteCount::new(quote);
    assert_eq!(
        core.finish_preparation(prepared).unwrap().effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.retained_history_bytes().unwrap().as_u64(), quote);
    assert_eq!(core.history_position().get(), 3);
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::None
    );
}

#[test]
fn explicit_trim_preserves_current_identity_floors_revision_capacity_and_redo() {
    let mut core = super::super::tests::core();
    let root = core.history_state().unwrap();
    assert_eq!(root.operation_ordinal().as_u64(), 0);
    set_pitch(&mut core, 62);
    let first = core.snapshot();
    let first_state = core.history_state().unwrap();
    set_pitch(&mut core, 63);
    let second = core.snapshot();
    let second_state = core.history_state().unwrap();
    set_pitch(&mut core, 64);
    let third = core.snapshot();
    let third_state = core.history_state().unwrap();
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.history_state().unwrap(), second_state);
    let before = core.snapshot();
    let capacity = core.history.capacity();
    let report = core
        .trim_history(super::super::HistoryUnitCount::new(1))
        .unwrap();
    assert_eq!(report.removed().get(), 1);
    assert_eq!(report.base(), first_state);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.snapshot().document(), before.document());
    assert_eq!(core.history_state().unwrap(), second_state);
    assert_eq!(core.history.capacity(), capacity);
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(core.history().len(), 2);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.snapshot().document(), first.document());
    assert_eq!(core.history_state().unwrap(), first_state);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::None
    );
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.snapshot().document(), second.document());
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
    assert_eq!(core.snapshot().document(), third.document());
    assert_eq!(core.history_state().unwrap(), third_state);
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    set_pitch(&mut core, 65);
    assert_ne!(core.history_state().unwrap(), third_state);
    assert_eq!(core.history_position().get(), 2);
}

#[test]
fn trim_fences_old_forward_noop_undo_and_redo_preparations() {
    let mut core = super::super::tests::core();
    for value in [62, 63, 64] {
        set_pitch(&mut core, value);
    }
    assert_eq!(
        travel(&mut core, HistoryDirection::Undo).effect(),
        OperationEffect::Complete
    );
    let before = core.snapshot();
    let expected = before.revision().expected();
    let undo = core
        .prepare_history(expected, HistoryDirection::Undo)
        .unwrap();
    let redo = core
        .prepare_history(expected, HistoryDirection::Redo)
        .unwrap();
    let edit = core.prepare(expected, pitch(&core, 65)).unwrap();
    let noop = core.prepare(expected, AtomicEdit::new(vec![])).unwrap();
    let _report = core
        .trim_history(super::super::HistoryUnitCount::new(1))
        .unwrap();
    for prepared in [undo, redo, edit, noop] {
        let result = core.finish_preparation(prepared).unwrap();
        assert_eq!(result.effect(), OperationEffect::None);
        assert_eq!(
            result.diagnostics()[0].code,
            DiagnosticCode::StalePreparation
        );
        assert_eq!(core.snapshot().revision(), before.revision());
        assert_eq!(core.snapshot().document(), before.document());
        assert_eq!(core.history_position().get(), 1);
        assert_eq!(core.history().len(), 2);
    }
    assert_eq!(
        travel(&mut core, HistoryDirection::Redo).effect(),
        OperationEffect::Complete
    );
}

#[test]
fn zero_trim_and_refused_trim_preserve_epoch_and_outstanding_work() {
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    let before = core.snapshot();
    let prepared = core
        .prepare(before.revision().expected(), pitch(&core, 63))
        .unwrap();
    let epoch = core.preparation_epoch;
    assert_eq!(
        core.trim_history(super::super::HistoryUnitCount::new(2))
            .unwrap_err(),
        HistoryControlError::BeyondAppliedPrefix
    );
    let report = core
        .trim_history(super::super::HistoryUnitCount::new(0))
        .unwrap();
    assert_eq!(report.removed().get(), 0);
    assert_eq!(core.preparation_epoch, epoch);
    assert_eq!(
        core.finish_preparation(prepared).unwrap().effect(),
        OperationEffect::Complete
    );
}

#[test]
fn exhausted_epoch_refuses_trim_without_losing_history_or_invalidating_work() {
    let mut core = super::super::tests::core();
    set_pitch(&mut core, 62);
    core.preparation_epoch = PreparationEpoch(u64::MAX);
    let before = core.snapshot();
    let prepared = core
        .prepare(before.revision().expected(), pitch(&core, 63))
        .unwrap();
    let state = core.history_state().unwrap();
    assert_eq!(
        core.trim_history(super::super::HistoryUnitCount::new(1))
            .unwrap_err(),
        HistoryControlError::EpochExhausted
    );
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.history_state().unwrap(), state);
    assert_eq!(core.history().len(), 1);
    assert_eq!(core.history_position().get(), 1);
    assert_eq!(
        core.finish_preparation(prepared).unwrap().effect(),
        OperationEffect::Complete
    );
}

#[test]
fn foreign_owner_precedes_a_different_receiving_preparation_epoch() {
    let mut source = super::super::tests::core();
    let prepared = source
        .prepare(source.snapshot().revision().expected(), pitch(&source, 64))
        .unwrap();
    let mut receiving = super::super::tests::core();
    set_pitch(&mut receiving, 62);
    let _trim = receiving
        .trim_history(super::super::HistoryUnitCount::new(1))
        .unwrap();
    assert_ne!(source.preparation_epoch, receiving.preparation_epoch);
    let counter = receiving.last_operation;
    let before = receiving.snapshot();
    let OperationReservation::Foreign(prepared) = receiving.reserve(prepared) else {
        panic!("a foreign capability must survive even when its epoch differs");
    };
    assert_eq!(receiving.last_operation, counter);
    assert_eq!(receiving.snapshot().revision(), before.revision());
    assert_eq!(
        source.finish_preparation(prepared).unwrap().effect(),
        OperationEffect::Complete
    );
}
