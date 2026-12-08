//! Global exact-lookup node chains, independent of outer carrier/root assembly.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_core::ModuleType;
use synth_project_v2::{
    document::ProjectDocument,
    editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout},
};
use synth_v1_import::{
    authoring::saved_modules::SavedModuleCount,
    conversion::{
        catalogue::Catalogue,
        graph_parts::{ModuleResolution, effect_chain::*},
        project::SourceRecordFieldCount,
        report::*,
        source::*,
    },
};
fn input(effects: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":[],"patterns":[],"return_busses":[]},"global":{"master_effects":effects}})
}
fn fx(id: &str, parameters: Value) -> Value {
    json!({"id":id,"type":ModuleType::Delay,"description":"Intent","position":{"x":12.0,"y":-3.0},"parameters":parameters})
}
fn limits() -> EffectChainLimits {
    EffectChainLimits {
        modules: SavedModuleCount::new(100),
        fields: SourceRecordFieldCount::new(100),
    }
}
fn paths(count: usize) -> Vec<JsonPointer> {
    (0..count)
        .map(|index| JsonPointer::parse(format!("/global/master_effects/{index}")).unwrap())
        .collect()
}
fn prepare(f: &mut Fixture, count: usize) -> (EffectChainParts, EffectChainTrace) {
    convert_effect_chain(
        f.capture.primary().clone(),
        &paths(count),
        f.candidate.master.effects.id,
        &Catalogue::builtin().unwrap(),
        &mut f.allocation,
        limits(),
    )
    .unwrap()
}
fn install(f: &mut Fixture, parts: EffectChainParts) {
    let graph = parts.graph.id;
    f.candidate.master.effects = parts.graph;
    f.candidate.master.effect_order = parts.order;
    f.candidate.editor.layouts.push(GraphLayout {
        version: EditorLayoutVersion,
        id: f.allocation.allocate().unwrap(),
        scope: EditorLayoutScope::Graph { graph },
        nodes: parts.positions,
        groups: Vec::new(),
        viewport: None,
    });
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(2_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn emit(f: &Fixture, native: &ProjectDocument, trace: EffectChainTrace) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}

#[test]
fn spectral_normalizations_name_the_retained_master_and_return_fields() {
    for (bus, kind) in [
        (false, ModuleType::SpectralBlur),
        (true, ModuleType::PhaseVocoder),
    ] {
        let mut raw = fx(&format!("{}-1", kind.prefix()), json!({}));
        raw["type"] = json!(kind);
        let mut data = input(json!([]));
        let prefix = if bus {
            data["song"]["return_busses"] = json!([{"id":7}]);
            data["global"]["return_bus_effects"] = json!([{"id":7,"effects":[raw]}]);
            "/global/return_bus_effects/0/effects/0"
        } else {
            data["global"]["master_effects"] = json!([raw]);
            "/global/master_effects/0"
        };
        let mut fixture = Fixture::new(data, &[], if bus { &[7] } else { &[] });
        let graph = if bus {
            fixture.candidate.returns[0].effects.id
        } else {
            fixture.candidate.master.effects.id
        };
        let (parts, trace) = convert_effect_chain(
            fixture.capture.primary().clone(),
            &[JsonPointer::parse(prefix.into()).unwrap()],
            graph,
            &Catalogue::builtin().unwrap(),
            &mut fixture.allocation,
            limits(),
        )
        .unwrap();
        if bus {
            fixture.candidate.returns[0].effects = parts.graph;
            fixture.candidate.returns[0].effect_order = parts.order;
            fixture.candidate.editor.layouts.push(GraphLayout {
                version: EditorLayoutVersion,
                id: fixture.allocation.allocate().unwrap(),
                scope: EditorLayoutScope::Graph { graph },
                nodes: parts.positions,
                groups: Vec::new(),
                viewport: None,
            });
        } else {
            install(&mut fixture, parts);
        }
        let report = emit(&fixture, &fixture.native(), trace);
        assert!(report.entries().any(|entry|entry.path().as_str()==format!("{prefix}/type")&&matches!(entry.action(),ReportAction::Normalized{policy,destination:ReportDestination::SnapshotField{field},..}if policy.as_str().contains("retains_window_tails")&&field.as_str().ends_with("/definition"))));
    }
}
#[test]
fn global_chain_exact_lookup_retains_order_metadata_and_stale_prefix_with_explicit_ignored_parameters()
 {
    let mut f = Fixture::new(
        input(json!([
            fx(
                "osc-9",
                json!({"time_left":0.375,"TIME":true,"TIME_LEFT":true,"unknown":true,"bad":null})
            ),
            fx("dly-3", json!({"time":0.75,"time_right":0.625}))
        ])),
        &[],
        &[],
    );
    let (parts, trace) = prepare(&mut f, 2);
    assert_eq!(
        parts.order,
        parts
            .graph
            .nodes
            .iter()
            .map(|node| node.id)
            .collect::<Vec<_>>()
    );
    assert!(
        matches!(parts.bindings.resolve(f.capture.primary(), parts.graph.id,"osc-9").unwrap(), ModuleResolution::Retained(binding) if binding.kind()==ModuleType::Delay)
    );
    let value = serde_json::to_value(&parts.graph.nodes[0].definition).unwrap();
    assert_eq!(value["delay"]["time_left"], 0.375);
    assert_eq!(value["delay"]["time_right"], 0.5);
    assert_eq!(parts.graph.nodes[0].description, "Intent");
    let second = serde_json::to_value(&parts.graph.nodes[1].definition).unwrap();
    assert_eq!(second["delay"]["time_left"], 0.75);
    assert_eq!(second["delay"]["time_right"], 0.625);
    install(&mut f, parts);
    let native = f.native();
    let report = emit(&f, &native, trace);
    for key in ["TIME", "TIME_LEFT", "unknown"] {
        let path = format!("/global/master_effects/0/parameters/{key}");
        assert!(report.entries().any(|entry| entry.path().as_str() == path
            && matches!(
                entry.action(),
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored
                }
            )));
    }
    assert!(report.entries().any(|entry| entry.path().as_str()
        == "/global/master_effects/0/parameters/bad"
        && matches!(
            entry.action(),
            ReportAction::Omitted {
                reason: Omission::InvalidValue
            }
        )));
    assert!(report.entries().any(|entry|entry.path().as_str()=="/global/master_effects/0/id" && matches!(entry.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_id_prefix_type_disagreement")));
}
#[test]
fn all_canonical_identity_collisions_are_omitted_before_type_or_parameter_filtering() {
    let mut unsupported = fx("dly-01", json!({"time_left":"bad"}));
    unsupported["type"] = json!(ModuleType::Oscillator);
    let mut f = Fixture::new(
        input(json!([
            fx("dly-1", json!({})),
            unsupported,
            fx("dly-7", json!({})),
            125
        ])),
        &[],
        &[],
    );
    let (parts, trace) = prepare(&mut f, 4);
    assert_eq!(parts.order.len(), 1);
    assert_eq!(
        parts
            .bindings
            .resolve(f.capture.primary(), parts.graph.id, "dly-1")
            .unwrap(),
        ModuleResolution::Omitted
    );
    install(&mut f, parts);
    let native = f.native();
    let report = emit(&f, &native, trace);
    for index in [0, 1] {
        let path = format!("/global/master_effects/{index}");
        let rows: Vec<_> = report
            .entries()
            .filter(|entry| entry.path().as_str().starts_with(&path))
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
fn raw_count_and_record_bounds_and_repeated_paths_refuse_before_allocating() {
    let mut row = fx("bad", json!({}));
    row["extra"] = json!(1);
    let mut f = Fixture::new(input(json!([row])), &[], &[]);
    let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let graph = f.candidate.master.effects.id;
    for (entries, limits) in [
        (
            paths(1),
            EffectChainLimits {
                modules: SavedModuleCount::new(0),
                fields: SourceRecordFieldCount::new(100),
            },
        ),
        (
            paths(1),
            EffectChainLimits {
                modules: SavedModuleCount::new(100),
                fields: SourceRecordFieldCount::new(1),
            },
        ),
        (vec![paths(1)[0].clone(), paths(1)[0].clone()], limits()),
    ] {
        assert!(
            convert_effect_chain(
                f.capture.primary().clone(),
                &entries,
                graph,
                &catalogue,
                &mut f.allocation,
                limits
            )
            .is_err()
        );
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
    }
}
#[test]
fn final_graph_order_position_capture_and_budget_changes_poison_chain_report_completion() {
    for case in 0..5 {
        let data = input(json!([fx("dly-1", json!({})), fx("dly-2", json!({}))]));
        let mut f = Fixture::new(data.clone(), &[], &[]);
        let (parts, trace) = prepare(&mut f, 2);
        install(&mut f, parts);
        match case {
            0 => f.candidate.master.effects.nodes[0].description = "Changed".into(),
            1 => f.candidate.master.effect_order.reverse(),
            2 => {
                f.candidate.editor.layouts[0].nodes[0].position.x =
                    synth_project_v2::values::CanvasCoordinate::try_from(25.0).unwrap()
            }
            _ => (),
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 4 {
            limits.entries = ReportEntries::new(1);
        }
        let source = if case == 3 {
            Fixture::new(data, &[], &[]).capture
        } else {
            f.capture.clone()
        };
        let mut builder = ReportBuilder::new_v4(source, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}

#[test]
fn return_chain_bindings_are_graph_scoped_and_final_coordinates_follow_reordered_buses() {
    let mut data = input(json!([]));
    data["song"]["return_busses"] = json!([{"id":7},{"id":2}]);
    data["global"]["return_bus_effects"] = json!([{"id":7,"effects":[fx("dly-1",json!({}))]}]);
    let mut f = Fixture::new(data, &[], &[7, 2]);
    let bus = f.bus(7);
    let graph = f
        .candidate
        .returns
        .iter()
        .find(|row| row.id == bus)
        .unwrap()
        .effects
        .id;
    let records =
        vec![JsonPointer::parse("/global/return_bus_effects/0/effects/0".into()).unwrap()];
    let (parts, trace) = convert_effect_chain(
        f.capture.primary().clone(),
        &records,
        graph,
        &Catalogue::builtin().unwrap(),
        &mut f.allocation,
        limits(),
    )
    .unwrap();
    assert!(matches!(
        parts
            .bindings
            .resolve(f.capture.primary(), graph, "dly-1")
            .unwrap(),
        ModuleResolution::Retained(_)
    ));
    assert!(
        parts
            .bindings
            .resolve(f.capture.primary(), f.candidate.master.effects.id, "dly-1")
            .is_err()
    );
    let row = f
        .candidate
        .returns
        .iter_mut()
        .find(|row| row.id == bus)
        .unwrap();
    row.effects = parts.graph;
    row.effect_order = parts.order;
    f.candidate.editor.layouts.push(GraphLayout {
        version: EditorLayoutVersion,
        id: f.allocation.allocate().unwrap(),
        scope: EditorLayoutScope::Graph { graph },
        nodes: parts.positions,
        groups: Vec::new(),
        viewport: None,
    });
    f.candidate.returns.reverse();
    let native = f.native();
    let report = emit(&f, &native, trace);
    assert!(report.entries().any(|entry|entry.path().as_str()=="/global/return_bus_effects/0/effects/0/description" && matches!(entry.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()=="/returns/1/effects/nodes/0/description") && entry.native_json()==Some("\"Intent\"")));
}

#[test]
fn both_versions_and_record_shapes_distinguish_invalid_types_from_unsupported_effects() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let valid = if positional {
                json!(["dly-1",ModuleType::Delay,[12.0,-3.0],"Intent",{"time_left":0.375}])
            } else {
                fx("dly-1", json!({"time_left":0.375}))
            };
            let mut missing = fx("dly-2", json!({}));
            missing.as_object_mut().unwrap().remove("type");
            let mut malformed = fx("dly-3", json!({}));
            malformed["type"] = json!(false);
            let mut future = fx("dly-4", json!({}));
            future["type"] = json!("FutureEffect");
            let mut voice = fx("osc-5", json!({}));
            voice["type"] = json!(ModuleType::Oscillator);
            let mut convolver = fx(&format!("{}-6", ModuleType::Convolver.prefix()), json!({}));
            convolver["type"] = json!(ModuleType::Convolver);
            assert!(
                Catalogue::builtin()
                    .unwrap()
                    .module(
                        synth_project_v2::format::LegacyProjectVersion::V1_1,
                        ModuleType::Convolver
                    )
                    .is_some()
            );
            let mut data = input(json!([valid, missing, malformed, future, voice, convolver]));
            data["version"] = json!(version);
            let mut f = Fixture::new(data, &[], &[]);
            let (parts, trace) = prepare(&mut f, 6);
            assert_eq!(parts.order.len(), 2);
            install(&mut f, parts);
            let native = f.native();
            let report = emit(&f, &native, trace);
            for (index, reason) in [
                (1, Omission::InvalidTopology),
                (2, Omission::InvalidTopology),
                (3, Omission::UnsupportedKind),
                (4, Omission::UnsupportedKind),
            ] {
                let path = format!("/global/master_effects/{index}");
                assert!(report.entries().any(|entry|entry.path().as_str()==path && matches!(entry.action(),ReportAction::Omitted{reason:actual} if std::mem::discriminant(actual)==std::mem::discriminant(&reason))));
            }
        }
    }
}

#[test]
fn ignored_global_parameters_follow_the_actual_untagged_v1_shape_without_native_float_admission() {
    for (raw, accepted) in [
        ("[5]", false),
        (r#"{"sample_id":5,"x":1}"#, true),
        ("null", false),
    ] {
        let text = format!(
            r#"{{"file_type":"project","version":"1.1","instruments":[],"song":{{"tracks":[],"patterns":[],"return_busses":[]}},"global":{{"master_effects":[{{"id":"dly-1","type":"delay","position":{{"x":0.0,"y":0.0}},"parameters":{{"future":{raw}}}}}]}}}}"#
        );
        let mut f = Fixture::from_text(&text, &[], &[]);
        let (parts, trace) = prepare(&mut f, 1);
        install(&mut f, parts);
        let native = f.native();
        let report = emit(&f, &native, trace);
        let rows: Vec<_> = report
            .entries()
            .filter(|entry| entry.path().as_str() == "/global/master_effects/0/parameters/future")
            .collect();
        assert_eq!(rows.len(), 1);
        assert!(
            match rows[0].action() {
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored,
                } => accepted,
                ReportAction::Omitted {
                    reason: Omission::InvalidValue,
                } => !accepted,
                _ => false,
            },
            "{raw}"
        );
    }
}
#[test]
fn a_wrongly_scoped_chain_layout_is_rejected_before_a_report_can_be_created() {
    let mut data = input(json!([fx("dly-1", json!({}))]));
    data["song"]["return_busses"] = json!([{"id":7}]);
    let mut f = Fixture::new(data, &[], &[7]);
    let (parts, _trace) = prepare(&mut f, 1);
    install(&mut f, parts);
    f.candidate.editor.layouts[0].scope = EditorLayoutScope::Graph {
        graph: f.candidate.returns[0].effects.id,
    };
    let mut candidate = f.candidate.clone();
    candidate.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    assert!(candidate.validate(&f.assets).is_err());
}

#[test]
fn active_global_wire_rejection_is_explicit_recovery_without_losing_a_valid_authored_value() {
    // The application oracle independently qualifies this source shape.
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum FrozenV1Value {
        Bool(bool),
        Int(i32),
        Float(f32),
        Choice(String),
        SampleId { sample_id: u64 },
    }
    let accepted = match serde_json::from_str::<FrozenV1Value>("0.875") {
        Ok(FrozenV1Value::Float(value)) => {
            assert_eq!(value, 0.875);
            true
        }
        Ok(FrozenV1Value::Bool(value)) => panic!("unexpected bool: {value}"),
        Ok(FrozenV1Value::Int(value)) => panic!("unexpected integer: {value}"),
        Ok(FrozenV1Value::Choice(value)) => panic!("unexpected choice: {value}"),
        Ok(FrozenV1Value::SampleId { sample_id }) => panic!("unexpected sample: {sample_id}"),
        Err(_) => false,
    };
    let mut f = Fixture::new(
        input(json!([fx("dly-1", json!({"time_left":0.875}))])),
        &[],
        &[],
    );
    let (parts, trace) = prepare(&mut f, 1);
    install(&mut f, parts);
    let native = f.native();
    let report = emit(&f, &native, trace);
    let path = "/global/master_effects/0/parameters/time_left";
    let rows: Vec<_> = report
        .entries()
        .filter(|entry| entry.path().as_str() == path)
        .collect();
    let repaired=rows.iter().any(|entry|matches!(entry.action(),ReportAction::Normalized{reason:Normalization::SourceRepair,policy,..} if policy.as_str()=="v1_global_wire_rejection_native_authored_recovery_v1"));
    assert_eq!(
        repaired, !accepted,
        "wire rejection must produce SourceRepair"
    );
    assert!(
        rows.iter()
            .all(|entry| entry.native_json() == Some("0.875"))
    );
    if repaired {
        assert!(
            !rows
                .iter()
                .any(|entry| matches!(entry.action(), ReportAction::Exact { .. }))
        );
    } else {
        assert!(
            rows.iter()
                .any(|entry| matches!(entry.action(), ReportAction::Exact { .. }))
        );
    }
}
