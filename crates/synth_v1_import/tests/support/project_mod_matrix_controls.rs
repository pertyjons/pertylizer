//! Hosted Matrix source-instance joins and immutable aggregate evidence.
use super::*;
use synth_core::{ModDestination, ModSource};
use synth_project_v2::{
    graph::NodeDefinition,
    json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
    mod_matrix::ModulationSource,
};
fn source(version: &str) -> Value {
    let mut data = input();
    data["version"] = json!(version);
    data["song"]["mod_graphs"][0]["nodes"] = json!({
        "2":{"Module":{"module_type":"lfo","params":{"depth":0.25}}},
        "10":{"Module":{"module_type":"lfo","params":{"depth":0.75}}},
        "20":{"Module":{"module_type":"mod_matrix","params":{
            "grid_size":2.75,"slot_1_source":ModSource::Lfo(1).index(),
            "slot_1_dest":ModDestination::FilterCutoff(0).index(),
            "slot_1_amount":-0.375,"slot_1_enabled":1
        },"seed":u64::MAX}},
        "21":{"Module":{"module_type":"filter","params":{}}}
    });
    data["song"]["mod_graphs"][0]["connections"] = json!([]);
    data
}
fn matrix(f: &Fixture) -> &synth_project_v2::mod_matrix::ModMatrixDefinition {
    f.candidate
        .mod_grids
        .iter()
        .flat_map(|grid| &grid.data().nodes)
        .find_map(|node| {
            if let ModGridConfig::Module { definition, .. } = &node.config
                && let NodeDefinition::ModMatrix(matrix) = definition.as_ref()
            {
                Some(matrix.as_ref())
            } else {
                None
            }
        })
        .unwrap()
}
fn roundtrip(f: &Fixture) {
    let native = f.native();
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
}
#[test]
fn numeric_source_order_keeps_second_lfo_and_first_filter_without_program_children() {
    for version in ["1.0", "1.1"] {
        let mut f = setup(source(version));
        let trace = install(&mut f);
        let grid = f.candidate.mod_grids[0].data();
        assert_eq!(grid.nodes.len(), 4);
        assert_eq!(
            matrix(&f).grid_size(),
            synth_project_v2::choices::ModMatrixGridSize::Grid3x3
        );
        let slot = &matrix(&f).slots()[0];
        assert!(
            matches!(&slot.source, Some(ModulationSource::Signal {node,port})
            if *node==grid.nodes[1].id && port.as_str()=="out")
        );
        assert_eq!(slot.destination.as_ref().unwrap().node, grid.nodes[3].id);
        assert_eq!(slot.amount.as_bipolar().as_f32(), -0.375);
        assert!(slot.enabled);
        assert!(matrix(&f).slots().iter().all(|slot| slot.script.is_none()));
        roundtrip(&f);
        let report = emit(&f, trace);
        assert!(
            report
                .export_json()
                .contains("v1_mod_grid_matrix_numeric_role_projection_v1")
        );
        assert!(
            !report
                .export_json()
                .contains("v1_matrix_raw_positional_upgrade_v1")
        );
    }
}
#[test]
fn a_factory_in_another_grid_never_fills_an_undeclared_local_matrix_endpoint() {
    for version in ["1.0", "1.1"] {
        let mut data = source(version);
        let mut other = data["song"]["mod_graphs"][0].clone();
        other["id"] = json!(1);
        other["nodes"] = json!({"2":{"Module":{"module_type":"lfo","params":{}}}});
        data["song"]["mod_graphs"]
            .as_array_mut()
            .unwrap()
            .insert(0, other);
        data["song"]["mod_graphs"][1]["nodes"]
            .as_object_mut()
            .unwrap()
            .remove("2");
        data["song"]["mod_graphs"][1]["nodes"]
            .as_object_mut()
            .unwrap()
            .remove("10");
        data["song"]["mod_graphs"][1]["nodes"]["20"]["Module"]["params"]["slot_1_source"] =
            json!(ModSource::Lfo(0).index());
        let mut f = setup(data);
        let trace = install(&mut f);
        assert!(f.candidate.mod_grids[0].data().nodes.iter().any(
            |node| matches!(&node.config, ModGridConfig::Module {definition,..}
                if matches!(definition.as_ref(), NodeDefinition::Lfo(_)))
        ));
        assert!(matrix(&f).slots()[0].source.is_none());
        assert!(matrix(&f).slots()[0].destination.is_some());
        roundtrip(&f);
        let report = emit(&f, trace);
        assert!(report.entries().any(
            |row| matches!(row.action(), ReportAction::Unqualified { capability,.. }
            if capability.as_str()=="v1_matrix_undeclared_reference_owner")
        ));
    }
}
#[test]
fn modified_matrix_candidates_old_reports_and_exact_row_budgets_poison_completion() {
    for case in 0..3 {
        let mut f = setup(source("1.1"));
        let trace = install(&mut f);
        let mut bounds = budget();
        let trace = if case == 2 {
            let count = emit(&f, trace).entries().count();
            f = setup(source("1.1"));
            bounds.entries = ReportEntries::new(count - 1);
            install(&mut f)
        } else {
            trace
        };
        if case == 0 {
            let mut grid = f.candidate.mod_grids.pop().unwrap().data().clone();
            let ModGridConfig::Module { definition, .. } = &mut grid.nodes[2].config else {
                panic!("module")
            };
            let NodeDefinition::ModMatrix(matrix) = definition.as_ref() else {
                panic!("matrix")
            };
            let mut slots = matrix.slots().to_vec();
            slots[0].source = None;
            **definition = NodeDefinition::ModMatrix(Box::new(
                synth_project_v2::mod_matrix::ModMatrixDefinition::new(matrix.grid_size(), slots)
                    .unwrap(),
            ));
            f.candidate
                .mod_grids
                .push(ModGridDefinition::try_from(grid).unwrap());
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = if case == 1 {
            ReportBuilder::new_v3(f.capture.clone(), &native, &catalogue, bounds).unwrap()
        } else {
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, bounds).unwrap()
        };
        let error = trace.emit_report(&mut report).unwrap_err();
        assert!(
            match case {
                0 => matches!(error, ReportError::Destination),
                1 => matches!(error, ReportError::Version),
                _ => matches!(error, ReportError::Budget),
            },
            "case {case}: {error:?}"
        );
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn both_envelope_follower_sources_retain_the_selected_native_signal() {
    for version in ["1.0", "1.1"] {
        for instance in [0, 1] {
            let mut data = source(version);
            let nodes = &mut data["song"]["mod_graphs"][0]["nodes"];
            for key in ["3", "4"] {
                nodes[key] = json!({"Module":{"module_type":"envelope_follower","params":{}}});
            }
            nodes["20"]["Module"]["params"]["slot_1_source"] =
                json!(ModSource::EnvFollower(instance).index());
            let mut f = setup(data);
            let trace = install(&mut f);
            let selected=f.candidate.mod_grids[0].data().nodes.iter().filter(|node| matches!(&node.config,
                ModGridConfig::Module{definition,..} if matches!(definition.as_ref(),NodeDefinition::EnvelopeFollower(_))
            )).nth(usize::from(instance)).unwrap().id;
            assert!(
                matches!(&matrix(&f).slots()[0].source,Some(ModulationSource::Signal{node,port}) if *node==selected && port.as_str()=="out")
            );
            roundtrip(&f);
            assert!(
                !emit(&f, trace)
                    .export_json()
                    .contains("v1_matrix_omitted_reference_owner")
            );
        }
    }
}

#[test]
fn kinetic_position_is_retained_and_unsupported_derivatives_are_reported() {
    for version in ["1.0", "1.1"] {
        for (selected, capability, reason) in [
            (ModSource::KineticPos, "", ""),
            (
                ModSource::KineticVel,
                "v1_matrix_unsupported_kinetic_output",
                "unsupported_kind",
            ),
            (
                ModSource::KineticAcc,
                "v1_matrix_unsupported_kinetic_output",
                "unsupported_kind",
            ),
        ] {
            let mut data = source(version);
            let nodes = &mut data["song"]["mod_graphs"][0]["nodes"];
            nodes["5"] = json!({"Module":{"module_type":"kinetic_modulator","params":{}}});
            nodes["20"]["Module"]["params"]["slot_1_source"] = json!(selected.index());
            let mut f = setup(data);
            let trace = install(&mut f);
            roundtrip(&f);
            if selected == ModSource::KineticPos {
                assert!(
                    matches!(&matrix(&f).slots()[0].source, Some(ModulationSource::Signal { port, .. }) if port.as_str()=="out")
                );
                assert!(
                    !emit(&f, trace)
                        .export_json()
                        .contains("v1_matrix_omitted_reference_owner")
                );
                continue;
            }
            assert!(matrix(&f).slots()[0].source.is_none());
            let report = emit(&f, trace);
            assert!(report.entries().any(
                |row| matches!(row.action(), ReportAction::Unqualified { capability: actual,.. }
                if actual.as_str()==capability)
            ));
            assert!(!report.entries().any(
                |row| matches!(row.action(), ReportAction::Unqualified { capability,.. }
                if capability.as_str()=="v1_matrix_undeclared_reference_owner")
            ));
            assert!(report.entries().any(|row| {
                row.path().as_str() == "/song/mod_graphs/0/nodes/20/Module/params/slot_1_source"
                    && serde_json::to_value(row).unwrap()["action"]["reason"] == json!(reason)
            }));
        }
    }
}
