//! Catalogue-law interpretation is distinct from source grid instantiation.
use super::*;
use synth_project_v2::{
    graph::NodeDefinition,
    json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
};
#[path = "mod_grid_unhosted_source.rs"]
mod unhosted_source;
fn source(version: &str) -> Value {
    let mut data = input();
    data["version"] = json!(version);
    for (key, value) in unhosted_source::fields().as_object().unwrap() {
        data["song"]["mod_graphs"][0][key] = value.clone();
    }
    data
}
#[test]
fn unhosted_effects_and_visualizers_keep_data_with_exact_and_explicit_catalogue_law_rows() {
    for version in ["1.0", "1.1"] {
        let mut f = setup(source(version));
        let trace = install(&mut f);
        let native = f.native();
        let grid = native.data().mod_grids[0].data();
        assert_eq!(grid.nodes.len(), 8);
        assert_eq!(grid.edges.len(), 2);
        let compressor = grid.nodes.iter().find(|node|matches!(&node.config,
            ModGridConfig::Module {definition,..} if matches!(definition.as_ref(),NodeDefinition::Compressor(_)))).unwrap();
        assert!(
            grid.edges
                .iter()
                .any(|edge| edge.to.node == compressor.id && edge.to.port.as_str() == "in_l")
        );
        assert!(
            grid.edges
                .iter()
                .any(|edge| edge.from.node == compressor.id && edge.from.port.as_str() == "out_l")
        );
        assert_eq!(grid.nodes[1].description, "Stored chorus intent");
        for index in [1, 2, 3, 4] {
            let ModGridConfig::Module { seed, .. } = &grid.nodes[index].config else {
                panic!("module")
            };
            assert_eq!(
                serde_json::to_value(seed).unwrap(),
                json!(u64::MAX.to_string())
            );
        }
        let ModGridConfig::Module { definition, .. } = &grid.nodes[1].config else {
            panic!("chorus")
        };
        let value = serde_json::to_value(definition).unwrap();
        assert_eq!(value["chorus"]["rate"], json!(0.1f32));
        assert_eq!(value["chorus"]["voices"], json!(4));
        assert_eq!(value["chorus"]["mix"], json!(0.375));
        let encoded = serde_json::to_string(&native).unwrap();
        let decoded = synth_project_v2::document::ProjectDocument::decode_json(
            &encoded,
            &f.assets,
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(encoded.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(decoded.data(), native.data());
        let report = emit(&f, trace);
        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/nodes/2/Module/params/mix"
            && matches!(row.action(), ReportAction::Exact { .. })));
        for (leaf, reason, policy) in [
            (
                "rate",
                "source_setter",
                "v1_mod_grid_unhosted_catalogue_setter_laws_v1",
            ),
            (
                "voices",
                "source_type",
                "v1_mod_grid_unhosted_catalogue_type_v1",
            ),
        ] {
            assert!(report.entries().any(|row| row.path().as_str()
                == format!("/song/mod_graphs/0/nodes/2/Module/params/{leaf}")
                && serde_json::to_value(row).unwrap()["action"]["reason"] == json!(reason)
                && serde_json::to_value(row).unwrap()["action"]["policy"] == json!(policy)));
        }
        assert!(report.entries().any(|row| matches!(row.action(),ReportAction::Normalized {reason:Normalization::NativeDefault,policy,..}
            if policy.as_str()=="v1_mod_grid_unhosted_missing_parameter_native_defaults_v1")));
        for node in [
            &grid.nodes[1],
            &grid.nodes[2],
            &grid.nodes[3],
            &grid.nodes[4],
        ] {
            for code in [
                "v1_mod_grid_factory_unhosted_stored_intent",
                "v1_mod_grid_unhosted_seed_not_applied",
            ] {
                assert!(report.entries().any(
                    |row| matches!(row.action(),ReportAction::Unqualified {owner,capability}
                    if *owner==ReportOwner::entity(node.id) && capability.as_str()==code)
                ));
            }
        }
        assert_eq!(
            report
                .entries()
                .filter(
                    |row| matches!(row.action(),ReportAction::Unqualified {capability,..}
            if capability.as_str()=="v1_mod_grid_audio_script_domain_unrepresented")
                )
                .count(),
            1
        );
        for key in [7, 8] {
            assert!(report.entries().any(|row| row.path().as_str()
                == format!("/song/mod_graphs/0/nodes/{key}/Module")
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnsupportedKind
                    }
                )));
        }
        for key in 0..5 {
            assert!(report.entries().any(|row| row.path().as_str()
                == format!("/song/mod_graphs/0/connections/{key}")
                && matches!(row.action(), ReportAction::Omitted { .. })));
        }
        for key in [5, 6] {
            assert!(report.entries().any(|row| row.path().as_str()
                == format!("/song/mod_graphs/0/connections/{key}/from_port")
                && matches!(row.action(), ReportAction::Exact { .. })));
            assert!(!report.entries().any(|row| row.path().as_str()
                == format!("/song/mod_graphs/0/connections/{key}")
                && matches!(row.action(), ReportAction::Omitted { .. })));
        }
        assert!(!report.entries().any(|row| matches!(row.action(),ReportAction::Normalized {
            destination:ReportDestination::SnapshotField {field},reason:Normalization::SourceDefault,..}
            if ["/chorus/","/delay/","/level_meter/"].iter().any(|kind|field.as_str().contains(kind)))));
        assert!(native.data().editor.layouts.iter().any(|layout| {
            layout
                .nodes
                .iter()
                .any(|node| node.node == grid.nodes[1].id)
        }));
    }
}
#[test]
fn unhosted_invalid_and_positional_parameters_use_native_defaults_at_real_source_coordinates() {
    for (case, body) in [
        json!(["chorus"]),
        json!({"module_type":"chorus","params":null}),
        json!({"module_type":"chorus","params":{"mix":false,"voices":"4"}}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut data = source("1.1");
        data["song"]["mod_graphs"][0]["nodes"]["2"]["Module"] = body;
        let mut f = setup(data);
        let trace = install(&mut f);
        let report = emit(&f, trace);
        let base = "/song/mod_graphs/0/nodes/2/Module";
        if case == 0 {
            assert!(report.entries().any(|row|row.path().as_str()==base
                && matches!(row.action(),ReportAction::Normalized {reason:Normalization::NativeDefault,policy,..}
                    if policy.as_str()=="v1_mod_grid_unhosted_missing_parameter_native_defaults_v1")));
            assert!(
                !report
                    .entries()
                    .any(|row| row.path().as_str().starts_with(&format!("{base}/1")))
            );
        } else {
            for suffix in if case == 1 {
                vec!["/params"]
            } else {
                vec!["/params/mix", "/params/voices"]
            } {
                let path = format!("{base}{suffix}");
                assert!(report.entries().any(|row| row.path().as_str() == path
                    && matches!(
                        row.action(),
                        ReportAction::ValueChange {
                            reason: ValueChangeReason::NativeDefault,
                            ..
                        }
                    )));
                assert!(report.entries().any(|row| row.path().as_str() == path
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    )));
            }
        }
    }
}
#[test]
fn final_unhosted_values_and_raw_limits_refuse_without_unexplained_partial_publication() {
    let mut f = setup(source("1.1"));
    let mut bounds = limits();
    bounds.parameters = LegacyModParameterCount::new(0);
    let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
    assert!(matches!(
        prepare(&mut f, bounds),
        Err(ProjectModGridError::Limit)
    ));
    assert_eq!(
        f.allocation.candidate_snapshot(&f.authority).unwrap(),
        before
    );
    let trace = install(&mut f);
    let mut grid = f.candidate.mod_grids.pop().unwrap().data().clone();
    let ModGridConfig::Module { definition, .. } = &mut grid.nodes[1].config else {
        panic!("module")
    };
    let NodeDefinition::Chorus(chorus) = definition.as_mut() else {
        panic!("chorus")
    };
    chorus.mix = serde_json::from_value(json!(0.25)).unwrap();
    f.candidate
        .mod_grids
        .push(ModGridDefinition::try_from(grid).unwrap());
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut report),
        Err(ReportError::Destination)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}

#[test]
fn unhosted_numeric_width_foreign_batch_and_late_budget_have_explicit_boundaries() {
    for version in ["1.0", "1.1"] {
        let mut data = source(version);
        data["song"]["mod_graphs"][0]["nodes"]["2"]["Module"]["params"]["mix"] =
            json!(0.10000000000000002);
        let mut f = setup(data.clone());
        let mut foreign = f.authority.begin();
        let before = foreign.candidate_snapshot(&f.authority).unwrap();
        let error = prepare_project_mod_grids(
            ProjectModGridContext {
                owners: &f.owners,
                authority: &f.authority,
                catalogue: &Catalogue::builtin().unwrap(),
                candidate: &f.candidate,
                bindings: &BTreeMap::new(),
                resources: None,
                limits: limits(),
            },
            &mut foreign,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            ProjectModGridError::Reservation(ProjectReservationError::BatchContext)
        ));
        assert_eq!(foreign.candidate_snapshot(&f.authority).unwrap(), before);
        let trace = install(&mut f);
        let report = emit(&f, trace);
        assert!(report.entries().any(|row| row.path().as_str()=="/song/mod_graphs/0/nodes/2/Module/params/mix"
            && matches!(row.action(),ReportAction::Normalized {reason:Normalization::SourceNumeric,policy,..}
                if policy.as_str()=="v1_mod_grid_direct_f32_decode_v1")));
        let count = report.entries().count();
        let mut f = setup(data);
        let trace = install(&mut f);
        let native = f.native();
        let mut bounds = budget();
        bounds.entries = ReportEntries::new(count - 1);
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, bounds).unwrap();
        assert!(matches!(
            trace.emit_report(&mut report),
            Err(ReportError::Budget)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}
