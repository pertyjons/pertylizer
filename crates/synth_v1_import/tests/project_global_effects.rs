//! Complete source carrier binding, append order and final candidate controls.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_core::ModuleType;
use synth_project_v2::{
    document::ProjectDocument, editor::EditorLayoutScope, values::CanvasCoordinate,
};
use synth_v1_import::{
    authoring::saved_modules::SavedModuleCount,
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn fx(id: &str, time: f32) -> Value {
    json!({"id":id,"type":ModuleType::Delay,"position":{"x":12.0,"y":-3.0},"description":id,"parameters":{"time_left":time}})
}
fn input(global: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":[],"patterns":[],"return_busses":[{"id":7},{"id":2}]},"global":global})
}
fn limits() -> GlobalEffectLimits {
    GlobalEffectLimits {
        carriers: GlobalEffectCarrierCount::new(100),
        modules: SavedModuleCount::new(100),
        fields: SourceRecordFieldCount::new(100),
    }
}
fn prepare(
    f: &mut Fixture,
    limits: GlobalEffectLimits,
) -> Result<ConvertedGlobalEffects, GlobalEffectError> {
    prepare_global_effects(
        GlobalEffectContext {
            owners: &f.owners,
            authority: &f.authority,
            master: &f.candidate.master,
            returns: &f.candidate.returns,
            catalogue: &Catalogue::builtin().unwrap(),
            limits,
        },
        &mut f.allocation,
    )
}
fn apply(f: &mut Fixture, converted: &ConvertedGlobalEffects) {
    let data = &mut f.candidate;
    converted
        .apply_to(&mut data.master, &mut data.returns, &mut data.editor)
        .unwrap();
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(5000),
        encoded_bytes: ReportBytes::new(5_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn emit(
    f: &Fixture,
    native: &ProjectDocument,
    converted: ConvertedGlobalEffects,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
#[test]
fn repeated_carriers_append_in_source_order_and_bus_reordering_preserves_report_coordinates() {
    let mut f = Fixture::new(
        input(
            json!({"master_effects":[fx("dly-9",0.5)],"return_bus_effects":[{"id":7,"effects":[fx("dly-9",0.25)]},{"id":2,"effects":[fx("dly-9",0.5)]},{"id":7,"effects":[fx("dly-3",0.75)],"extra":true}]}),
        ),
        &[],
        &[7, 2],
    );
    let converted = prepare(&mut f, limits()).unwrap();
    let bus = f.bus(7);
    let graph = f.candidate.returns[0].effects.id;
    let bindings = converted.bindings(bus).unwrap();
    let first = bindings
        .resolve(f.capture.primary(), graph, "dly-9")
        .unwrap();
    let last = bindings
        .resolve(f.capture.primary(), graph, "dly-3")
        .unwrap();
    let synth_v1_import::conversion::graph_parts::ModuleResolution::Retained(first) = first else {
        panic!("first")
    };
    let synth_v1_import::conversion::graph_parts::ModuleResolution::Retained(last) = last else {
        panic!("last")
    };
    let metadata = f.candidate.returns[0].metadata.clone();
    let mix = f.candidate.returns[0].mix.clone();
    apply(&mut f, &converted);
    assert_eq!(
        f.candidate.returns[0].effect_order,
        [first.node(), last.node()]
    );
    assert_eq!(f.candidate.returns[0].metadata, metadata);
    assert_eq!(f.candidate.returns[0].mix, mix);
    assert_eq!(f.candidate.master.effect_order.len(), 1);
    assert_eq!(f.candidate.returns[1].effect_order.len(), 1);
    f.candidate.returns.reverse();
    let native = f.native();
    let order = serde_json::to_string(&native.data().returns[1].effect_order).unwrap();
    let report = emit(&f, &native, converted);
    for source in [
        "/global/return_bus_effects/0/effects",
        "/global/return_bus_effects/2/effects",
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==source && matches!(entry.action(),ReportAction::Normalized{destination:ReportDestination::SnapshotField{field},reason:Normalization::SourceType,..} if field.as_str()=="/returns/1/effect_order") && entry.native_json()==Some(order.as_str())));
    }
    assert!(report.entries().any(|entry| entry.path().as_str()
        == "/global/return_bus_effects/2/extra"
        && matches!(
            entry.action(),
            ReportAction::Omitted {
                reason: Omission::UnknownField
            }
        )));
}
#[test]
fn duplicate_module_addresses_across_repeated_carriers_are_all_omitted_without_cross_bus_collisions()
 {
    let mut f = Fixture::new(
        input(
            json!({"master_effects":[fx("dly-1",0.5)],"return_bus_effects":[{"id":7,"effects":[fx("dly-1",0.25)]},{"id":2,"effects":[fx("dly-1",0.5)]},{"id":7,"effects":[fx("dly-01",0.75),fx("dly-3",0.625)]}]}),
        ),
        &[],
        &[7, 2],
    );
    let converted = prepare(&mut f, limits()).unwrap();
    apply(&mut f, &converted);
    assert_eq!(f.candidate.master.effect_order.len(), 1);
    assert_eq!(f.candidate.returns[0].effect_order.len(), 1);
    assert_eq!(f.candidate.returns[1].effect_order.len(), 1);
    let native = f.native();
    let report = emit(&f, &native, converted);
    for path in [
        "/global/return_bus_effects/0/effects/0",
        "/global/return_bus_effects/2/effects/0",
    ] {
        let rows: Vec<_> = report
            .entries()
            .filter(|entry| {
                entry.path().as_str() == path
                    || entry.path().as_str().starts_with(&format!("{path}/"))
            })
            .collect();
        assert_eq!(rows.len(), 1);
        assert!(matches!(
            rows[0].action(),
            ReportAction::Omitted {
                reason: Omission::InvalidIdentity
            }
        ));
    }
}
#[test]
fn missing_empty_invalid_and_positional_carriers_have_explicit_default_and_omission_dispositions() {
    for case in 0..5 {
        let mut data = input(json!({}));
        match case {
            0 => {
                data.as_object_mut().unwrap().remove("global");
            }
            1 => (),
            2 => data["global"] = Value::Null,
            3 => data["global"] = json!({"master_effects":[],"return_bus_effects":[]}),
            _ => data["global"] = json!([0.8, 0, 0.0, [[7]], []]),
        }
        let mut f = Fixture::new(data, &[], &[7]);
        let converted = prepare(&mut f, limits()).unwrap();
        apply(&mut f, &converted);
        let native = f.native();
        let report = emit(&f, &native, converted);
        let source = match case {
            0 | 2 => "/global",
            1 => "/global/master_effects",
            3 => "/global/master_effects",
            _ => "/global/3/0",
        };
        let destination = if case == 4 {
            "/returns/0/effect_order"
        } else {
            "/master/effect_order"
        };
        assert!(report.entries().any(|entry| entry.path().as_str() == source
            && match entry.action() {
                ReportAction::Exact {
                    destination: ReportDestination::SnapshotField { field },
                } => case == 3 && field.as_str() == destination,
                ReportAction::Normalized {
                    destination: ReportDestination::SnapshotField { field },
                    reason,
                    ..
                } =>
                    field.as_str() == destination
                        && match case {
                            0 | 1 => matches!(reason, Normalization::SourceDefault),
                            2 | 4 => matches!(reason, Normalization::NativeDefault),
                            _ => false,
                        },
                _ => false,
            }));
    }
    let global = json!({"return_bus_effects":[{"id":null,"effects":[]},{"id":99,"effects":[]},{"id":2,"effects":[]},125]});
    let mut f = Fixture::new(input(global), &[], &[7]);
    let converted = prepare(&mut f, limits()).unwrap();
    apply(&mut f, &converted);
    let native = f.native();
    let report = emit(&f, &native, converted);
    for (index, reason) in [
        (0, Omission::InvalidValue),
        (1, Omission::InvalidIdentity),
        (2, Omission::DependentOmission),
        (3, Omission::InvalidTopology),
    ] {
        let path = format!("/global/return_bus_effects/{index}");
        assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Omitted{reason:actual} if std::mem::discriminant(actual)==std::mem::discriminant(&reason))));
    }
}
#[test]
fn raw_limits_and_foreign_empty_batches_refuse_before_allocating_and_wrong_roles_apply_atomically()
{
    let mut wide = fx("invalid", 0.5);
    for key in ["a", "b", "c", "d"] {
        wide[key] = json!(true);
    }
    for (global, limits) in [
        (
            json!({"return_bus_effects":[{"id":99,"effects":[fx("dly-1",0.5)]}]}),
            GlobalEffectLimits {
                carriers: GlobalEffectCarrierCount::new(0),
                ..limits()
            },
        ),
        (
            json!({"master_effects":[fx("dly-1",0.5)],"return_bus_effects":[{"id":99,"effects":[fx("dly-2",0.5)]}]}),
            GlobalEffectLimits {
                modules: SavedModuleCount::new(1),
                ..limits()
            },
        ),
        (
            json!({"return_bus_effects":[{"id":99,"effects":[wide]}]}),
            GlobalEffectLimits {
                fields: SourceRecordFieldCount::new(8),
                ..limits()
            },
        ),
    ] {
        let mut f = Fixture::new(input(global), &[], &[7]);
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        assert!(prepare(&mut f, limits).is_err());
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
    for graph_collision in [false, true] {
        let mut f = Fixture::new(input(json!({})), &[], &[7, 2]);
        let omitted = f.candidate.returns.pop().unwrap();
        if graph_collision {
            f.candidate.master.effects.id = omitted.effects.id;
        } else {
            f.candidate.master.id = omitted.id;
        }
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        assert!(matches!(
            prepare(&mut f, limits()),
            Err(GlobalEffectError::Context)
        ));
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
    {
        let mut f = Fixture::new(input(json!({})), &[], &[7]);
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        f.candidate.master.id =
            synth_project_v2::identity::BusId::try_from(before.high_water().as_u64() + 1).unwrap();
        assert!(matches!(
            prepare(&mut f, limits()),
            Err(GlobalEffectError::Allocation(_))
        ));
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
    {
        let mut data = input(json!({}));
        data["song"]["tracks"] = json!([{"id":9}]);
        let mut f = Fixture::new(data, &[9], &[]);
        f.candidate.master.id =
            synth_project_v2::identity::BusId::try_from(f.candidate.tracks[0].id().as_u64())
                .unwrap();
        assert!(matches!(
            prepare(&mut f, limits()),
            Err(GlobalEffectError::Context)
        ));
    }
    {
        let mut f = Fixture::new(input(json!({})), &[], &[]);
        f.candidate.master.effects.id =
            synth_project_v2::identity::GraphId::try_from(f.candidate.master.id.as_u64()).unwrap();
        assert!(matches!(
            prepare(&mut f, limits()),
            Err(GlobalEffectError::Context)
        ));
    }
    let mut f = Fixture::new(input(json!({})), &[], &[]);
    let mut foreign = f.authority.begin();
    assert!(matches!(
        prepare_global_effects(
            GlobalEffectContext {
                owners: &f.owners,
                authority: &f.authority,
                master: &f.candidate.master,
                returns: &f.candidate.returns,
                catalogue: &Catalogue::builtin().unwrap(),
                limits: limits()
            },
            &mut foreign
        ),
        Err(GlobalEffectError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let converted = prepare(&mut f, limits()).unwrap();
    f.candidate.master.effects.id = f.allocation.allocate().unwrap();
    let before = f.candidate.clone();
    let data = &mut f.candidate;
    assert!(matches!(
        converted.apply_to(&mut data.master, &mut data.returns, &mut data.editor),
        Err(GlobalEffectError::Context)
    ));
    assert_eq!(f.candidate, before);
}
#[test]
fn final_order_layout_retained_set_capture_budget_and_owner_changes_poison_report_completion() {
    for case in 0..6 {
        let data = input(
            json!({"master_effects":[fx("dly-1",0.5),fx("dly-2",0.75)],"return_bus_effects":[{"id":7,"effects":[fx("dly-3",0.5)]}]}),
        );
        let mut f = Fixture::new(data.clone(), &[], &[7, 2]);
        let omitted = f.candidate.returns.pop().unwrap();
        let converted = prepare(&mut f, limits()).unwrap();
        apply(&mut f, &converted);
        match case {
            0 => f.candidate.master.effect_order.reverse(),
            1 => {
                f.candidate.editor.layouts[0].nodes[0].position.x =
                    CanvasCoordinate::try_from(25.0).unwrap()
            }
            2 => f.candidate.returns.push(omitted),
            5 => f.candidate.master.id = f.allocation.allocate().unwrap(),
            _ => (),
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 4 {
            limits.entries = ReportEntries::new(1);
        }
        let capture = if case == 3 {
            Fixture::new(data, &[], &[]).capture
        } else {
            f.capture.clone()
        };
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(converted.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}
#[test]
fn both_versions_with_positional_global_records_keep_fresh_chain_layouts_and_default_unmentioned_returns()
 {
    for version in ["1.0", "1.1"] {
        let mut data = input(json!([
            0.8,
            0,
            0.0,
            [[7, [fx("dly-1", 0.5)]]],
            [fx("dly-1", 0.5)]
        ]));
        data["version"] = json!(version);
        let mut f = Fixture::new(data, &[], &[7, 2]);
        let converted = prepare(&mut f, limits()).unwrap();
        apply(&mut f, &converted);
        assert_eq!(f.candidate.editor.layouts.len(), 2);
        assert!(
            f.candidate
                .editor
                .layouts
                .iter()
                .all(|layout| matches!(layout.scope, EditorLayoutScope::Graph { .. }))
        );
        let native = f.native();
        let report = emit(&f, &native, converted);
        assert!(report.entries().any(|entry|entry.path().as_str()=="/global/3" && matches!(entry.action(),ReportAction::Normalized{reason:Normalization::SourceDefault,destination:ReportDestination::SnapshotField{field},..} if field.as_str()=="/returns/1/effect_order")));
    }
}

#[test]
fn repeated_empty_invalid_and_missing_carrier_contributions_never_claim_the_combined_order_is_exact_or_a_native_default()
 {
    for kind in 0..3 {
        for first in [true, false] {
            let mut empty = json!({"id":7,"effects":[]});
            if kind == 1 {
                empty["effects"] = Value::Null;
            }
            if kind == 2 {
                empty.as_object_mut().unwrap().remove("effects");
            }
            let active = json!({"id":7,"effects":[fx("dly-1",0.5)]});
            let carriers = if first {
                json!([empty, active])
            } else {
                json!([active, empty])
            };
            let mut f = Fixture::new(input(json!({"return_bus_effects":carriers})), &[], &[7]);
            let converted = prepare(&mut f, limits()).unwrap();
            apply(&mut f, &converted);
            let native = f.native();
            assert_eq!(native.data().returns[0].effect_order.len(), 1);
            let order = serde_json::to_string(&native.data().returns[0].effect_order).unwrap();
            let report = emit(&f, &native, converted);
            let index = usize::from(!first);
            let anchor = format!("/global/return_bus_effects/{index}");
            let path = if kind == 2 {
                anchor
            } else {
                format!("{anchor}/effects")
            };
            let policy = if kind == 0 {
                "v1_global_effect_carrier_contribution_append_v1"
            } else {
                "v1_global_effect_carrier_native_empty_then_append_v1"
            };
            let rows: Vec<_> = report
                .entries()
                .filter(|entry| entry.path().as_str() == path)
                .collect();
            assert_eq!(rows.len(), 1);
            assert!(
                matches!(rows[0].action(),ReportAction::Normalized{reason:Normalization::SourceType,policy:actual,destination:ReportDestination::SnapshotField{field},..} if actual.as_str()==policy && field.as_str()=="/returns/0/effect_order")
            );
            assert_eq!(rows[0].native_json(), Some(order.as_str()));
        }
    }
}
